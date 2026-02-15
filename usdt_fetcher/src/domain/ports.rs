use async_trait::async_trait;

use crate::domain::entities::{
    AnalysisConfig, BlockTimestamps, Chain, DomainError, TransferEvent, VolumeAnalysis,
};

/// Repository port for blockchain data access
#[async_trait]
pub trait BlockchainRepository: Send + Sync {
    /// Find the block number that corresponds to a given timestamp
    async fn find_block_by_timestamp(
        &self,
        chain: Chain,
        timestamp: i64,
    ) -> Result<u64, DomainError>;

    /// Fetch transfer events within a block range
    async fn fetch_transfer_events(
        &self,
        chain: Chain,
        token_address: &str,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<TransferEvent>, DomainError>;

    /// Fetch timestamps for a range of blocks
    async fn fetch_block_timestamps(
        &self,
        chain: Chain,
        from_block: u64,
        to_block: u64,
    ) -> Result<BlockTimestamps, DomainError>;

    /// Get the latest block number
    async fn get_latest_block_number(&self, chain: Chain) -> Result<u64, DomainError>;
}

/// Service port for volume analysis
#[async_trait]
pub trait VolumeAnalysisService: Send + Sync {
    /// Analyze USDT transfer volume for the given configuration
    async fn analyze_volume(&self, config: AnalysisConfig) -> Result<VolumeAnalysis, DomainError>;
}

/// Repository port for configuration data
#[async_trait]
pub trait ConfigurationRepository: Send + Sync {
    /// Get token address for a specific chain
    fn get_token_address(&self, chain: Chain) -> Result<String, DomainError>;

    /// Get RPC URL for a specific chain
    fn get_rpc_url(&self, chain: Chain) -> Result<String, DomainError>;

    /// Get maximum concurrent requests allowed
    fn get_max_concurrent_requests(&self) -> usize;

    /// Get chunk size for block processing
    fn get_chunk_size(&self) -> u64;
}

/// Logger port for dependency injection
pub trait Logger: Send + Sync {
    fn info(&self, message: &str);
    fn warn(&self, message: &str);
    fn error(&self, message: &str);
    fn debug(&self, message: &str);
}

/// Metrics port for monitoring
pub trait Metrics: Send + Sync {
    fn record_processing_time(&self, duration_ms: u64);
    fn record_events_processed(&self, count: usize);
    fn record_api_request(&self, endpoint: &str, chain: &str);
}
