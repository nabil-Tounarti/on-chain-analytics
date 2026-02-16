use backend::application::{VolumeAggregationService, VolumeAnalysisOrchestrator};
use backend::domain::entities::{Chain, TimeRange, TransferEvent};
use backend::domain::ports::{BlockchainRepository, ConfigurationRepository, Logger, Metrics};
use backend::infrastructure::config::FileConfigurationRepository;
use backend::infrastructure::logging::TracingLogger;
use async_trait::async_trait;
use mockall::mock;
use std::collections::HashMap;
use std::sync::Arc;

mock! {
    BlockchainRepo {}
    #[async_trait]
    impl BlockchainRepository for BlockchainRepo {
        async fn find_block_by_timestamp(
            &self,
            chain: Chain,
            timestamp: i64,
        ) -> Result<u64, backend::domain::entities::DomainError>;

        async fn fetch_transfer_events(
            &self,
            chain: Chain,
            token_address: &str,
            from_block: u64,
            to_block: u64,
        ) -> Result<Vec<TransferEvent>, backend::domain::entities::DomainError>;

        async fn fetch_block_timestamps(
            &self,
            chain: Chain,
            from_block: u64,
            to_block: u64,
        ) -> Result<HashMap<u64, i64>, backend::domain::entities::DomainError>;

        async fn get_latest_block_number(&self, chain: Chain) -> Result<u64, backend::domain::entities::DomainError>;
    }
}

mock! {
    MetricsImpl {}
    impl Metrics for MetricsImpl {
        fn record_processing_time(&self, duration_ms: u64);
        fn record_events_processed(&self, count: usize);
        fn record_api_request(&self, endpoint: &str, chain: &str);
    }
}

#[tokio::test]
async fn test_volume_analysis_orchestrator_complete_flow() {
    let mut mock_blockchain = MockBlockchainRepo::new();
    let mut mock_metrics = MockMetricsImpl::new();
    let logger = Arc::new(TracingLogger);
    let config_repo = Arc::new(FileConfigurationRepository::new());

    mock_blockchain
        .expect_find_block_by_timestamp()
        .times(2)
        .returning(|_chain, timestamp| {
            Ok(timestamp as u64)
        });

    mock_blockchain
        .expect_fetch_transfer_events()
        .times(1)
        .returning(|_chain, _token_address, _from_block, _to_block| {
            Ok(vec![
                TransferEvent::new(
                    "0x123".to_string(),
                    "0x456".to_string(),
                    100.0,
                    1000,
                    1763337600,
                ).unwrap(),
                TransferEvent::new(
                    "0x789".to_string(),
                    "0x123".to_string(),
                    200.0,
                    1001,
                    1763341400,
                ).unwrap(),
            ])
        });

    mock_metrics.expect_record_processing_time().times(1).return_const(());
    mock_metrics.expect_record_api_request().times(1).return_const(());

    let mut aggregation_metrics = MockMetricsImpl::new();
    aggregation_metrics.expect_record_events_processed().times(1).return_const(());

    let aggregation_service = Arc::new(VolumeAggregationService::new(
        logger.clone(),
        Arc::new(aggregation_metrics),
    ));

    let orchestrator = VolumeAnalysisOrchestrator::new(
        Arc::new(mock_blockchain),
        config_repo,
        aggregation_service,
        logger,
        Arc::new(mock_metrics),
    );

    let time_range = TimeRange::new(1763337600, 1763424000).unwrap();
    let result = orchestrator
        .analyze_volume(Chain::Ethereum, time_range, 1800, 0.9)
        .await;

    assert!(result.is_ok());
    let analysis = result.unwrap();
    assert_eq!(analysis.total_volume, 300.0);
    assert_eq!(analysis.total_transfers, 2);
    assert_eq!(analysis.time_series.len(), 2);
    assert_eq!(analysis.top_senders.len(), 2); // 0x789 and 0x123
}

#[tokio::test]
async fn test_volume_aggregation_service_integration() {
    let mut mock_logger = MockLogger::new();
    let mut mock_metrics = MockMetricsImpl::new();

    mock_logger.expect_info().times(2).return_const(());
    mock_metrics.expect_record_events_processed().times(1).return_const(());

    let service = VolumeAggregationService::new(
        Arc::new(mock_logger),
        Arc::new(mock_metrics),
    );

    let events = vec![
        TransferEvent::new(
            "0x123".to_string(),
            "0x456".to_string(),
            100.0,
            1000,
            1763337600, // 00:00
        ).unwrap(),
        TransferEvent::new(
            "0x123".to_string(),
            "0x789".to_string(),
            200.0,
            1001,
            1763338900, // 00:15
        ).unwrap(),
        TransferEvent::new(
            "0x456".to_string(),
            "0x123".to_string(),
            150.0,
            1002,
            1763340200, // 00:30
        ).unwrap(),
        TransferEvent::new(
            "0x789".to_string(),
            "0x123".to_string(),
            50.0,
            1003,
            1763341500, // 00:45
        ).unwrap(),
        TransferEvent::new(
            "0x123".to_string(),
            "0x456".to_string(),
            300.0,
            1004,
            1763342800, // 01:00
        ).unwrap(),
    ];

    let result = service.aggregate_volume(&events, 1800, 0.8); // 30-minute intervals, 80th percentile

    assert!(result.is_ok());
    let analysis = result.unwrap();

    assert_eq!(analysis.total_volume, 800.0);
    assert_eq!(analysis.total_transfers, 5);

    assert_eq!(analysis.time_series.len(), 3);
    
    assert_eq!(analysis.time_series[0].timestamp, 1763337600);
    assert_eq!(analysis.time_series[0].volume, 300.0);
    
    assert_eq!(analysis.time_series[1].timestamp, 1763339400);
    assert_eq!(analysis.time_series[1].volume, 150.0);
    
    assert_eq!(analysis.time_series[2].timestamp, 1763341200);
    assert_eq!(analysis.time_series[2].volume, 350.0);

    assert_eq!(analysis.top_senders.len(), 3);
    
    let top_sender = &analysis.top_senders[0];
    assert_eq!(top_sender.address, "0x123");
    assert_eq!(top_sender.volume, 600.0);
    assert_eq!(top_sender.percentage, 75.0);
    
    let others = &analysis.top_senders[1];
    assert_eq!(others.address, "0x456");
    assert_eq!(others.volume, 150.0);
    assert_eq!(others.percentage, 18.75);
    
    let others2 = &analysis.top_senders[2];
    assert_eq!(others2.address, "Others");
    assert_eq!(others2.volume, 50.0);
    assert_eq!(others2.percentage, 6.25);
}

#[test]
fn test_configuration_repository_integration() {
    let config_repo = FileConfigurationRepository::new();

    let eth_address = config_repo.get_token_address(Chain::Ethereum).unwrap();
    assert_eq!(eth_address, "0xdac17f958d2ee523a2206206994597c13d831ec7");

    let eth_rpc = config_repo.get_rpc_url(Chain::Ethereum).unwrap();
    assert!(eth_rpc.contains("infura.io"));

    let bsc_address = config_repo.get_token_address(Chain::Bsc).unwrap();
    assert_eq!(bsc_address, "0x55d398326f99059ff775485246999027b3197955");

    let bsc_rpc = config_repo.get_rpc_url(Chain::Bsc).unwrap();
    assert!(bsc_rpc.contains("infura.io"));

    assert_eq!(config_repo.get_max_concurrent_requests(), 10);
    assert_eq!(config_repo.get_chunk_size(), 300);
}

#[test]
fn test_domain_entities_integration() {
    let config = backend::domain::entities::AnalysisConfig::default();
    
    // Verify default configuration
    assert_eq!(config.chain, Chain::Ethereum);
    assert_eq!(config.time_range.start_time, 1763337600);
    assert_eq!(config.time_range.end_time, 1763424000);
    assert_eq!(config.interval_seconds, 1800);
    assert_eq!(config.percentile_threshold, 0.9);

    let _events = vec![
        TransferEvent::new(
            "0x123".to_string(),
            "0x456".to_string(),
            100.0,
            1000,
            1763337600,
        ).unwrap(),
        TransferEvent::new(
            "0x789".to_string(),
            "0x123".to_string(),
            200.0,
            1001,
            1763341400,
        ).unwrap(),
    ];

    let time_slots = vec![
        backend::domain::entities::TimeSlot::new(1763337600, 100.0),
        backend::domain::entities::TimeSlot::new(1763341200, 200.0),
    ];

    let top_senders = vec![
        backend::domain::entities::SenderStats::new("0x789".to_string(), 200.0, 66.67),
        backend::domain::entities::SenderStats::new("0x123".to_string(), 100.0, 33.33),
    ];

    let analysis = backend::domain::entities::VolumeAnalysis::new(
        time_slots,
        top_senders,
        300.0,
        2,
    );

    assert_eq!(analysis.total_volume, 300.0);
    assert_eq!(analysis.total_transfers, 2);
    assert_eq!(analysis.time_series.len(), 2);
    assert_eq!(analysis.top_senders.len(), 2);
}

mock! {
    Logger {}
    impl Logger for Logger {
        fn info(&self, message: &str);
        fn warn(&self, message: &str);
        fn error(&self, message: &str);
        fn debug(&self, message: &str);
    }
}
