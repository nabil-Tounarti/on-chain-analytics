use std::collections::HashMap;

use crate::domain::entities::Chain;
use crate::domain::ports::ConfigurationRepository;
use crate::domain::entities::DomainError;

/// Configuration repository implementation
pub struct FileConfigurationRepository {
    token_addresses: HashMap<Chain, String>,
    rpc_urls: HashMap<Chain, String>,
    max_concurrent_requests: usize,
    chunk_size: u64,
}

impl FileConfigurationRepository {
    pub fn new() -> Self {
        let mut token_addresses = HashMap::new();
        let mut rpc_urls = HashMap::new();

        // Ethereum configuration
        token_addresses.insert(
            Chain::Ethereum,
            "0xdac17f958d2ee523a2206206994597c13d831ec7".to_string(),
        );
        rpc_urls.insert(
            Chain::Ethereum,
            "https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f".to_string(),
        );

        // BSC configuration
        token_addresses.insert(
            Chain::Bsc,
            "0x55d398326f99059ff775485246999027b3197955".to_string(),
        );
        rpc_urls.insert(
            Chain::Bsc,
            "https://bsc-mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f".to_string(),
        );

        Self {
            token_addresses,
            rpc_urls,
            max_concurrent_requests: 10, // Conservative default
            chunk_size: 300,
        }
    }

    pub fn with_performance_settings(
        max_concurrent_requests: usize,
        chunk_size: u64,
    ) -> Self {
        let mut config = Self::new();
        config.max_concurrent_requests = max_concurrent_requests;
        config.chunk_size = chunk_size;
        config
    }
}

impl Default for FileConfigurationRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigurationRepository for FileConfigurationRepository {
    fn get_token_address(&self, chain: Chain) -> Result<String, DomainError> {
        self.token_addresses
            .get(&chain)
            .cloned()
            .ok_or_else(|| DomainError::UnsupportedChain {
                chain: format!("No token address configured for {:?}", chain),
            })
    }

    fn get_rpc_url(&self, chain: Chain) -> Result<String, DomainError> {
        self.rpc_urls
            .get(&chain)
            .cloned()
            .ok_or_else(|| DomainError::UnsupportedChain {
                chain: format!("No RPC URL configured for {:?}", chain),
            })
    }

    fn get_max_concurrent_requests(&self) -> usize {
        self.max_concurrent_requests
    }

    fn get_chunk_size(&self) -> u64 {
        self.chunk_size
    }
}
