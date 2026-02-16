#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_interpolate_timestamp_exact_match() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, 1000000);
        sampled.insert(2000, 2000000);
        sampled.insert(3000, 3000000);

        // Test exact matches
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1000, &sampled),
            1000000
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(2000, &sampled),
            2000000
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(3000, &sampled),
            3000000
        );
    }

    #[test]
    fn test_interpolate_timestamp_between_points() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, 1000000);
        sampled.insert(2000, 2000000);

        // Test interpolation between points
        // Block 1500 should be exactly in the middle
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1500, &sampled),
            1500000
        );

        // Block 1250 should be 25% from the start
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1250, &sampled),
            1250000
        );

        // Block 1750 should be 75% from the start
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1750, &sampled),
            1750000
        );
    }

    #[test]
    fn test_interpolate_timestamp_outside_range() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, 1000000);
        sampled.insert(2000, 2000000);

        // Test before range (should use first point)
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(500, &sampled),
            1000000
        );

        // Test after range (should use last point)
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(2500, &sampled),
            2000000
        );
    }

    #[test]
    fn test_interpolate_timestamp_empty_sampled() {
        let sampled = HashMap::new();

        // Test with empty sampled data
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1000, &sampled),
            0
        );
    }

    #[test]
    fn test_interpolate_timestamp_single_point() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, 1000000);

        // Test with single point
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(500, &sampled),
            1000000
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1000, &sampled),
            1000000
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1500, &sampled),
            1000000
        );
    }

    #[test]
    fn test_interpolate_timestamp_uneven_spacing() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, 1000000);
        sampled.insert(1500, 1800000); // Not evenly spaced
        sampled.insert(3000, 3000000);

        // Test interpolation between uneven points
        // Block 1250 is 50% between 1000 and 1500
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1250, &sampled),
            1400000
        );

        // Block 2250 is 50% between 1500 and 3000
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(2250, &sampled),
            2400000
        );
    }

    #[test]
    fn test_alloy_blockchain_repository_new_success() {
        let mut rpc_urls = HashMap::new();
        rpc_urls.insert(
            Chain::Ethereum,
            "https://mainnet.infura.io/v3/test".to_string(),
        );
        rpc_urls.insert(
            Chain::Bsc,
            "https://bsc-mainnet.infura.io/v3/test".to_string(),
        );

        let logger = Arc::new(crate::infrastructure::logging::TracingLogger);
        
        let result = AlloyBlockchainRepository::new(rpc_urls, logger, 10, 100);
        
        // Should succeed with valid URLs
        assert!(result.is_ok());
    }

    #[test]
    fn test_alloy_blockchain_repository_new_invalid_url() {
        let mut rpc_urls = HashMap::new();
        rpc_urls.insert(
            Chain::Ethereum,
            "invalid-url".to_string(),
        );

        let logger = Arc::new(crate::infrastructure::logging::TracingLogger);
        
        let result = AlloyBlockchainRepository::new(rpc_urls, logger, 10, 100);
        
        // Should fail with invalid URL
        assert!(result.is_err());
        match result.unwrap_err() {
            DomainError::UnsupportedChain { chain } => {
                assert!(chain.contains("Invalid RPC URL"));
            }
            _ => panic!("Expected UnsupportedChain error"),
        }
    }

    #[test]
    fn test_alloy_blockchain_repository_get_provider() {
        let mut rpc_urls = HashMap::new();
        rpc_urls.insert(
            Chain::Ethereum,
            "https://mainnet.infura.io/v3/test".to_string(),
        );

        let logger = Arc::new(crate::infrastructure::logging::TracingLogger);
        
        let repo = AlloyBlockchainRepository::new(rpc_urls, logger, 10, 100).unwrap();
        
        // Should return provider for configured chain
        assert!(repo.get_provider(&Chain::Ethereum).is_ok());
        
        // Should return error for unconfigured chain
        assert!(repo.get_provider(&Chain::Bsc).is_err());
        match repo.get_provider(&Chain::Bsc).unwrap_err() {
            DomainError::UnsupportedChain { chain } => {
                assert!(chain.contains("No provider configured"));
            }
            _ => panic!("Expected UnsupportedChain error"),
        }
    }

    #[tokio::test]
    async fn test_alloy_blockchain_repository_get_latest_block_number() {
        let mut rpc_urls = HashMap::new();
        rpc_urls.insert(
            Chain::Ethereum,
            "https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f".to_string(),
        );

        let logger = Arc::new(crate::infrastructure::logging::TracingLogger);
        
        let repo = AlloyBlockchainRepository::new(rpc_urls, logger, 10, 100).unwrap();
        
        // This test requires a real network connection, so we'll just test the error case
        // for unconfigured chain
        let result = repo.get_latest_block_number(Chain::Bsc).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_timestamp_interpolation_edge_cases() {
        let mut sampled = HashMap::new();
        sampled.insert(0, 0);
        sampled.insert(100, 1000);

        // Test at the boundaries
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(0, &sampled),
            0
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(100, &sampled),
            1000
        );

        // Test just outside boundaries
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(-1, &sampled),
            0
        );
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(101, &sampled),
            1000
        );
    }

    #[test]
    fn test_timestamp_interpolation_large_values() {
        let mut sampled = HashMap::new();
        sampled.insert(1000000, 1600000000); // Large block number, Unix timestamp
        sampled.insert(2000000, 1700000000);

        // Test with large values
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1500000, &sampled),
            1650000000
        );
    }

    #[test]
    fn test_timestamp_interpolation_negative_values() {
        let mut sampled = HashMap::new();
        sampled.insert(1000, -1000);
        sampled.insert(2000, 1000);

        // Test with negative timestamp values
        assert_eq!(
            AlloyBlockchainRepository::interpolate_timestamp_static(1500, &sampled),
            0
        );
    }
}
