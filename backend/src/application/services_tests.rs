#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{Chain, TransferEvent};
    use mockall::mock;

    mock! {
        Logger {}
        impl crate::domain::ports::Logger for Logger {
            fn info(&self, message: &str);
            fn warn(&self, message: &str);
            fn error(&self, message: &str);
            fn debug(&self, message: &str);
        }
    }

    mock! {
        Metrics {}
        impl crate::domain::ports::Metrics for Metrics {
            fn record_processing_time(&self, duration_ms: u64);
            fn record_events_processed(&self, count: usize);
            fn record_api_request(&self, endpoint: &str, chain: &str);
        }
    }

    fn create_test_events() -> Vec<TransferEvent> {
        vec![
            TransferEvent::new(
                "0x123".to_string(),
                "0x456".to_string(),
                100.0,
                1000,
                1763337600, // Nov 17, 2024 00:00:00 UTC
            ).unwrap(),
            TransferEvent::new(
                "0x123".to_string(),
                "0x789".to_string(),
                200.0,
                1001,
                1763338900, // Nov 17, 2024 00:15:00 UTC
            ).unwrap(),
            TransferEvent::new(
                "0x456".to_string(),
                "0x123".to_string(),
                150.0,
                1002,
                1763340200, // Nov 17, 2024 00:30:00 UTC
            ).unwrap(),
            TransferEvent::new(
                "0x789".to_string(),
                "0x123".to_string(),
                50.0,
                1003,
                1763341500, // Nov 17, 2024 00:45:00 UTC
            ).unwrap(),
        ]
    }

    #[test]
    fn test_volume_aggregation_service_aggregate_volume_success() {
        let mut mock_logger = MockLogger::new();
        mock_logger.expect_info().times(2).return_const(());
        
        let mut mock_metrics = MockMetrics::new();
        mock_metrics.expect_record_events_processed().times(1).return_const(());

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events = create_test_events();
        let result = service.aggregate_volume(&events, 1800, 0.9);

        assert!(result.is_ok());
        let analysis = result.unwrap();
        
        assert_eq!(analysis.total_volume, 500.0);
        assert_eq!(analysis.total_transfers, 4);
        assert_eq!(analysis.time_series.len(), 2); // Two 30-minute slots
        assert_eq!(analysis.top_senders.len(), 3); // 0x123, 0x456, Others
    }

    #[test]
    fn test_volume_aggregation_service_invalid_interval() {
        let mock_logger = MockLogger::new();
        let mock_metrics = MockMetrics::new();

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events = create_test_events();
        let result = service.aggregate_volume(&events, 0, 0.9);

        assert!(result.is_err());
        match result.unwrap_err() {
            DomainError::InvalidInterval { interval } => {
                assert_eq!(interval, 0);
            }
            _ => panic!("Expected InvalidInterval error"),
        }
    }

    #[test]
    fn test_volume_aggregation_service_invalid_percentile() {
        let mock_logger = MockLogger::new();
        let mock_metrics = MockMetrics::new();

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events = create_test_events();
        let result = service.aggregate_volume(&events, 1800, 1.5);

        assert!(result.is_err());
        match result.unwrap_err() {
            DomainError::InvalidPercentile { threshold } => {
                assert_eq!(threshold, 1.5);
            }
            _ => panic!("Expected InvalidPercentile error"),
        }
    }

    #[test]
    fn test_volume_aggregation_service_time_slot_creation() {
        let mut mock_logger = MockLogger::new();
        mock_logger.expect_info().times(2).return_const(());
        
        let mut mock_metrics = MockMetrics::new();
        mock_metrics.expect_record_events_processed().times(1).return_const(());

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events = create_test_events();
        let result = service.aggregate_volume(&events, 1800, 0.9);

        assert!(result.is_ok());
        let analysis = result.unwrap();
        
        // Check time slots are sorted
        let mut timestamps: Vec<_> = analysis.time_series.iter().map(|slot| slot.timestamp).collect();
        timestamps.sort_unstable();
        assert_eq!(
            timestamps,
            analysis.time_series.iter().map(|slot| slot.timestamp).collect::<Vec<_>>()
        );
        
        // First slot (00:00-00:30): 100 + 200 = 300
        assert_eq!(analysis.time_series[0].timestamp, 1763337600);
        assert_eq!(analysis.time_series[0].volume, 300.0);
        
        // Second slot (00:30-01:00): 150 + 50 = 200
        assert_eq!(analysis.time_series[1].timestamp, 1763341200);
        assert_eq!(analysis.time_series[1].volume, 200.0);
    }

    #[test]
    fn test_volume_aggregation_service_top_senders_creation() {
        let mut mock_logger = MockLogger::new();
        mock_logger.expect_info().times(2).return_const(());
        
        let mut mock_metrics = MockMetrics::new();
        mock_metrics.expect_record_events_processed().times(1).return_const(());

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events = create_test_events();
        let result = service.aggregate_volume(&events, 1800, 0.8); // 80th percentile

        assert!(result.is_ok());
        let analysis = result.unwrap();
        
        // 0x123: 100 + 200 = 300 (60%)
        // 0x456: 150 (30%)
        // 0x789: 50 (10%)
        // With 80% threshold, 0x123 and 0x456 should be included, 0x789 should be in "Others"
        
        assert_eq!(analysis.top_senders.len(), 3);
        
        let top_sender = &analysis.top_senders[0];
        assert_eq!(top_sender.address, "0x123");
        assert_eq!(top_sender.volume, 300.0);
        assert_eq!(top_sender.percentage, 60.0);
        
        let second_sender = &analysis.top_senders[1];
        assert_eq!(second_sender.address, "0x456");
        assert_eq!(second_sender.volume, 150.0);
        assert_eq!(second_sender.percentage, 30.0);
        
        let others = &analysis.top_senders[2];
        assert_eq!(others.address, "Others");
        assert_eq!(others.volume, 50.0);
        assert_eq!(others.percentage, 10.0);
    }

    #[test]
    fn test_volume_aggregation_service_empty_events() {
        let mut mock_logger = MockLogger::new();
        mock_logger.expect_info().times(2).return_const(());
        
        let mut mock_metrics = MockMetrics::new();
        mock_metrics.expect_record_events_processed().times(1).return_const(());

        let service = VolumeAggregationService::new(
            Arc::new(mock_logger),
            Arc::new(mock_metrics),
        );

        let events: Vec<TransferEvent> = vec![];
        let result = service.aggregate_volume(&events, 1800, 0.9);

        assert!(result.is_ok());
        let analysis = result.unwrap();
        
        assert_eq!(analysis.total_volume, 0.0);
        assert_eq!(analysis.total_transfers, 0);
        assert_eq!(analysis.time_series.len(), 0);
        assert_eq!(analysis.top_senders.len(), 0);
    }

    #[test]
    fn test_volume_aggregation_service_single_event() {
        let mut mock_logger = MockLogger::new();
        mock_logger.expect_info().times(2).return_const(());
        
        let mut mock_metrics = MockMetrics::new();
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
                1763337600,
            ).unwrap(),
        ];
        
        let result = service.aggregate_volume(&events, 1800, 0.9);

        assert!(result.is_ok());
        let analysis = result.unwrap();
        
        assert_eq!(analysis.total_volume, 100.0);
        assert_eq!(analysis.total_transfers, 1);
        assert_eq!(analysis.time_series.len(), 1);
        assert_eq!(analysis.top_senders.len(), 1);
        
        assert_eq!(analysis.top_senders[0].address, "0x123");
        assert_eq!(analysis.top_senders[0].volume, 100.0);
        assert_eq!(analysis.top_senders[0].percentage, 100.0);
    }
}
