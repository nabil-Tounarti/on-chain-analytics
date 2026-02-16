use futures::StreamExt;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};

use alloy::{
    primitives::Address,
    providers::{Provider, ProviderBuilder, RootProvider},
    rpc::types::{
        eth::{Filter, Log},
        BlockTransactionsKind,
    },
    sol,
    sol_types::SolEvent,
    transports::http::{Client, Http},
};

use crate::domain::entities::{BlockTimestamps, Chain, DomainError, TransferEvent};
use crate::domain::ports::{BlockchainRepository, Logger};
use crate::infrastructure::logging::TracingLogger;

sol! {
    #[sol(abi)]
    event Transfer(address indexed from, address indexed to, uint256 value);
}

/// Alloy-based blockchain repository implementation
pub struct AlloyBlockchainRepository {
    providers: HashMap<Chain, Arc<RootProvider<Http<Client>>>>,
    logger: Arc<TracingLogger>,
    max_concurrent: usize,
    chunk_size: u64,
}

impl AlloyBlockchainRepository {
    pub fn new(
        rpc_urls: HashMap<Chain, String>,
        logger: Arc<TracingLogger>,
        max_concurrent: usize,
        chunk_size: u64,
    ) -> Result<Self, DomainError> {
        let mut providers = HashMap::new();

        for (chain, url) in rpc_urls {
            let provider = ProviderBuilder::new().on_http(url.parse().map_err(|e| {
                DomainError::UnsupportedChain {
                    chain: format!("Invalid RPC URL for {chain:?}: {e}"),
                }
            })?);
            providers.insert(chain, Arc::new(provider));
        }

        Ok(Self {
            providers,
            logger,
            max_concurrent,
            chunk_size,
        })
    }

    fn get_provider(&self, chain: &Chain) -> Result<Arc<RootProvider<Http<Client>>>, DomainError> {
        self.providers
            .get(chain)
            .cloned()
            .ok_or_else(|| DomainError::UnsupportedChain {
                chain: format!("No provider configured for {chain:?}"),
            })
    }

    /// Interpolate timestamp between sampled blocks
    fn interpolate_timestamp(&self, block: u64, sampled: &HashMap<u64, i64>) -> i64 {
        let mut before: Option<(u64, i64)> = None;
        let mut after: Option<(u64, i64)> = None;

        for (&sample_block, &sample_ts) in sampled {
            if sample_block <= block && (before.is_none() || sample_block > before.unwrap().0) {
                before = Some((sample_block, sample_ts));
            }
            if sample_block >= block && (after.is_none() || sample_block < after.unwrap().0) {
                after = Some((sample_block, sample_ts));
            }
        }

        match (before, after) {
            (Some((b_block, b_ts)), Some((a_block, a_ts))) if b_block != a_block => {
                let ratio = (block - b_block) as f64 / (a_block - b_block) as f64;
                b_ts + ((a_ts - b_ts) as f64 * ratio) as i64
            }
            (Some((_, ts)), _) | (_, Some((_, ts))) => ts,
            _ => 0,
        }
    }

    /// Fetch timestamps with optimized sampling for performance
    async fn fetch_timestamps_minimal(
        &self,
        provider: &Arc<RootProvider<Http<Client>>>,
        start_block: u64,
        end_block: u64,
    ) -> Result<BlockTimestamps, DomainError> {
        // Use fewer samples for better performance - just 3 points for interpolation
        let sample_blocks = [
            start_block,
            start_block + (end_block - start_block) / 2,
            end_block,
        ];

        // Fetch all samples in parallel
        let futures: Vec<_> = sample_blocks
            .iter()
            .map(|&block_num| {
                let provider = Arc::clone(provider);
                async move {
                    let block = provider
                        .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                        .await
                        .map_err(|e| DomainError::UnsupportedChain {
                            chain: format!("Failed to fetch block {block_num}: {e}"),
                        })?
                        .ok_or_else(|| DomainError::UnsupportedChain {
                            chain: format!("Block {block_num} not found"),
                        })?;

                    Ok::<_, DomainError>((block_num, block.header.timestamp as i64))
                }
            })
            .collect();

        let results = futures::future::try_join_all(futures).await?;

        let mut sampled = HashMap::new();
        for (block_num, ts) in results {
            sampled.insert(block_num, ts);
        }

        // Interpolate all blocks in range
        let mut all_timestamps = HashMap::with_capacity((end_block - start_block) as usize + 1);
        for block in start_block..=end_block {
            all_timestamps.insert(block, self.interpolate_timestamp(block, &sampled));
        }

        Ok(all_timestamps)
    }

    /// Fetch a single chunk of logs with adaptive retry
    async fn try_fetch_chunk(
        provider: &Arc<RootProvider<Http<Client>>>,
        token_address: Address,
        from: u64,
        to: u64,
    ) -> Result<Vec<Log>, DomainError> {
        let filter = Filter::new()
            .address(token_address)
            .event_signature(Transfer::SIGNATURE_HASH)
            .from_block(from)
            .to_block(to);

        let result = provider.get_logs(&filter).await;

        match &result {
            Ok(logs) => {
                tracing::debug!(
                    "Successfully fetched {} logs from {} to {}",
                    logs.len(),
                    from,
                    to
                );
            }
            Err(e) => {
                // If we hit the 10k limit, try with smaller chunks
                if e.to_string().contains("more than 10000 results") {
                    tracing::warn!(
                        "Hit 10k limit for chunk {} to {}, splitting further",
                        from,
                        to
                    );
                    return Err(DomainError::UnsupportedChain {
                        chain: format!("Chunk too large: {from} to {to}"),
                    });
                }
                tracing::error!("Failed to fetch logs from {} to {}: {}", from, to, e);
            }
        }

        result.map_err(|e| DomainError::UnsupportedChain {
            chain: format!("Failed to fetch logs from {from} to {to}: {e}"),
        })
    }
}

#[async_trait::async_trait]
impl BlockchainRepository for AlloyBlockchainRepository {
    async fn find_block_by_timestamp(
        &self,
        chain: Chain,
        timestamp: i64,
    ) -> Result<u64, DomainError> {
        let provider = self.get_provider(&chain)?;
        let latest =
            provider
                .get_block_number()
                .await
                .map_err(|e| DomainError::UnsupportedChain {
                    chain: format!("Failed to get latest block: {e}"),
                })?;

        self.binary_search_block(&provider, timestamp, 0, latest)
            .await
    }

    async fn fetch_transfer_events(
        &self,
        chain: Chain,
        token_address: &str,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<TransferEvent>, DomainError> {
        let provider = self.get_provider(&chain)?;
        let _token_addr: Address =
            token_address
                .parse()
                .map_err(|_| DomainError::UnsupportedChain {
                    chain: format!("Invalid token address: {token_address}"),
                })?;

        self.logger.info(&format!(
            "Fetching transfer events for {chain:?} from block {from_block} to {to_block}"
        ));

        // Fetch logs and timestamps in parallel
        let provider_logs = Arc::clone(&provider);
        let token_addr_parsed: Address =
            token_address
                .parse()
                .map_err(|_| DomainError::UnsupportedChain {
                    chain: format!("Invalid token address: {token_address}"),
                })?;
        let logger_clone = self.logger.clone();
        let max_concurrent = self.max_concurrent;
        let _chunk_size = self.chunk_size;

        let logs_task = tokio::spawn(async move {
            Self::fetch_logs_streaming_static(
                provider_logs,
                token_addr_parsed,
                from_block,
                to_block,
                logger_clone,
                max_concurrent,
                _chunk_size,
            )
            .await
        });

        let provider_ts = Arc::clone(&provider);
        let _logger_clone_ts = self.logger.clone();
        let timestamps_task = tokio::spawn(async move {
            Self::fetch_timestamps_minimal_static(
                &provider_ts,
                from_block,
                to_block,
                _logger_clone_ts,
            )
            .await
        });

        let (logs, timestamps) = tokio::try_join!(logs_task, timestamps_task).map_err(|e| {
            DomainError::UnsupportedChain {
                chain: format!("Failed to join tasks: {e}"),
            }
        })?;

        let logs = logs.map_err(|e| DomainError::UnsupportedChain {
            chain: format!("Failed to fetch logs: {e}"),
        })?;

        let timestamps = timestamps.map_err(|e| DomainError::UnsupportedChain {
            chain: format!("Failed to fetch timestamps: {e}"),
        })?;

        self.logger
            .info(&format!("Fetched {} logs for processing", logs.len()));

        // Convert logs to transfer events
        let mut events = Vec::with_capacity(logs.len());
        let mut decode_failures = 0;
        for log in logs {
            if let Ok(decoded_log) = log.log_decode::<Transfer>() {
                let transfer_data = decoded_log.inner.data;
                let block_num = log
                    .block_number
                    .ok_or_else(|| DomainError::UnsupportedChain {
                        chain: "Log missing block number".to_string(),
                    })?;

                let timestamp =
                    *timestamps
                        .get(&block_num)
                        .ok_or_else(|| DomainError::UnsupportedChain {
                            chain: format!("Timestamp not found for block {block_num}"),
                        })?;

                let amount = transfer_data
                    .value
                    .to_string()
                    .parse::<f64>()
                    .map_err(|_| DomainError::UnsupportedChain {
                        chain: "Failed to parse transfer amount".to_string(),
                    })?
                    / 1_000_000.0; // USDT has 6 decimals

                let event = TransferEvent::new(
                    format!("{:?}", transfer_data.from),
                    format!("{:?}", transfer_data.to),
                    amount,
                    block_num,
                    timestamp,
                )?;

                events.push(event);
            } else {
                decode_failures += 1;
                if decode_failures <= 5 {
                    self.logger.warn(&format!(
                        "Failed to decode log: topics={:?}, data={:?}",
                        log.topics(),
                        log.data()
                    ));
                }
            }
        }

        self.logger.info(&format!(
            "Converted {} logs to transfer events",
            events.len()
        ));
        Ok(events)
    }

    async fn fetch_block_timestamps(
        &self,
        chain: Chain,
        from_block: u64,
        to_block: u64,
    ) -> Result<BlockTimestamps, DomainError> {
        let provider = self.get_provider(&chain)?;
        self.fetch_timestamps_minimal(&provider, from_block, to_block)
            .await
    }

    async fn get_latest_block_number(&self, chain: Chain) -> Result<u64, DomainError> {
        let provider = self.get_provider(&chain)?;
        provider
            .get_block_number()
            .await
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Failed to get latest block number: {e}"),
            })
    }
}

impl AlloyBlockchainRepository {
    /// Static version of fetch_logs_streaming with adaptive chunk sizing for async tasks
    async fn fetch_logs_streaming_static(
        provider: Arc<RootProvider<Http<Client>>>,
        token_address: Address,
        start_block: u64,
        end_block: u64,
        logger: Arc<TracingLogger>,
        max_concurrent: usize,
        chunk_size: u64,
    ) -> Result<Vec<Log>, DomainError> {
        let (log_tx, mut log_rx) = mpsc::channel::<Vec<Log>>(100);

        // Start with larger chunks, adapt based on results
        let mut chunks: Vec<(u64, u64)> = Vec::new();
        let mut current = start_block;

        while current <= end_block {
            let to = std::cmp::min(current + chunk_size - 1, end_block);
            chunks.push((current, to));
            current = to + 1;
        }

        logger.debug(&format!(
            "Processing {} chunks with adaptive sizing from block {} to {}",
            chunks.len(),
            start_block,
            end_block
        ));

        // Fetch logs with controlled concurrency and adaptive retry
        let semaphore = Arc::new(Semaphore::new(max_concurrent));

        let fetch_task = tokio::spawn(async move {
            let mut stream = futures::stream::iter(chunks)
                .map(|(from, to)| {
                    let provider = Arc::clone(&provider);
                    let semaphore = Arc::clone(&semaphore);
                    let logger = Arc::clone(&logger);
                    let token_addr = token_address;
                    let tx = log_tx.clone();
                    async move {
                        let _permit = semaphore.acquire().await.map_err(|e| {
                            DomainError::UnsupportedChain {
                                chain: format!("Semaphore error: {e}"),
                            }
                        })?;

                        // Try with current chunk size, if it fails due to 10k limit, split it
                        match Self::try_fetch_chunk(&provider, token_addr, from, to).await {
                            Ok(logs) => {
                                if !logs.is_empty() {
                                    logger.debug(&format!(
                                        "Found {} logs in chunk {} to {}",
                                        logs.len(),
                                        from,
                                        to
                                    ));
                                }
                                if tx.send(logs).await.is_err() {
                                    return Ok::<(), DomainError>(());
                                }
                            }
                            Err(e) if e.to_string().contains("Chunk too large") => {
                                // Split chunk into smaller pieces and retry
                                let mid = from + (to - from) / 2;
                                logger.debug(&format!(
                                    "Splitting chunk {} to {} into two: {}-{} and {}-{}",
                                    from,
                                    to,
                                    from,
                                    mid,
                                    mid + 1,
                                    to
                                ));

                                // Retry first half
                                if let Ok(logs1) =
                                    Self::try_fetch_chunk(&provider, token_addr, from, mid).await
                                {
                                    if !logs1.is_empty() {
                                        logger.debug(&format!(
                                            "Found {} logs in split chunk {} to {}",
                                            logs1.len(),
                                            from,
                                            mid
                                        ));
                                    }
                                    if tx.send(logs1).await.is_err() {
                                        return Ok::<(), DomainError>(());
                                    }
                                }

                                // Retry second half
                                if let Ok(logs2) =
                                    Self::try_fetch_chunk(&provider, token_addr, mid + 1, to).await
                                {
                                    if !logs2.is_empty() {
                                        logger.debug(&format!(
                                            "Found {} logs in split chunk {} to {}",
                                            logs2.len(),
                                            mid + 1,
                                            to
                                        ));
                                    }
                                    if tx.send(logs2).await.is_err() {
                                        return Ok::<(), DomainError>(());
                                    }
                                }
                            }
                            Err(_) => {
                                logger.error(&format!(
                                    "Failed to fetch chunk {} to {}: {}",
                                    from, to, "Unknown error"
                                ));
                            }
                        }
                        Ok::<(), DomainError>(())
                    }
                })
                .buffer_unordered(max_concurrent);

            while let Some(result) = stream.next().await {
                if let Err(e) = result {
                    logger.error(&format!("Error in chunk processing: {}", e));
                    tracing::warn!("Error in chunk processing: {}", e);
                }
            }
        });

        // Collect logs as they stream in
        let mut all_logs = Vec::with_capacity(150000);
        while let Some(logs) = log_rx.recv().await {
            all_logs.extend(logs);
        }

        fetch_task
            .await
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Task join error: {e}"),
            })?;

        Ok(all_logs)
    }

    /// Static version of fetch_timestamps_minimal for async tasks
    async fn fetch_timestamps_minimal_static(
        provider: &Arc<RootProvider<Http<Client>>>,
        start_block: u64,
        end_block: u64,
        _logger: Arc<TracingLogger>,
    ) -> Result<BlockTimestamps, DomainError> {
        // Use fewer samples for better performance - just 3 points for interpolation
        let sample_blocks = [
            start_block,
            start_block + (end_block - start_block) / 2,
            end_block,
        ];

        // Fetch all samples in parallel
        let futures: Vec<_> = sample_blocks
            .iter()
            .map(|&block_num| {
                let provider = Arc::clone(provider);
                async move {
                    let block = provider
                        .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                        .await
                        .map_err(|e| DomainError::UnsupportedChain {
                            chain: format!("Failed to fetch block {block_num}: {e}"),
                        })?
                        .ok_or_else(|| DomainError::UnsupportedChain {
                            chain: format!("Block {block_num} not found"),
                        })?;

                    Ok::<_, DomainError>((block_num, block.header.timestamp as i64))
                }
            })
            .collect();

        let results = futures::future::try_join_all(futures).await?;

        let mut sampled = HashMap::new();
        for (block_num, ts) in results {
            sampled.insert(block_num, ts);
        }

        // Interpolate all blocks in range
        let mut all_timestamps = HashMap::with_capacity((end_block - start_block) as usize + 1);
        for block in start_block..=end_block {
            all_timestamps.insert(block, Self::interpolate_timestamp_static(block, &sampled));
        }

        Ok(all_timestamps)
    }

    /// Static version of interpolate_timestamp
    fn interpolate_timestamp_static(block: u64, sampled: &HashMap<u64, i64>) -> i64 {
        let mut before: Option<(u64, i64)> = None;
        let mut after: Option<(u64, i64)> = None;

        for (&sample_block, &sample_ts) in sampled {
            if sample_block <= block && (before.is_none() || sample_block > before.unwrap().0) {
                before = Some((sample_block, sample_ts));
            }
            if sample_block >= block && (after.is_none() || sample_block < after.unwrap().0) {
                after = Some((sample_block, sample_ts));
            }
        }

        match (before, after) {
            (Some((b_block, b_ts)), Some((a_block, a_ts))) if b_block != a_block => {
                let ratio = (block - b_block) as f64 / (a_block - b_block) as f64;
                b_ts + ((a_ts - b_ts) as f64 * ratio) as i64
            }
            (Some((_, ts)), _) | (_, Some((_, ts))) => ts,
            _ => 0,
        }
    }

    /// Binary search for block by timestamp
    async fn binary_search_block(
        &self,
        provider: &Arc<RootProvider<Http<Client>>>,
        target_ts: i64,
        mut low: u64,
        mut high: u64,
    ) -> Result<u64, DomainError> {
        while low < high {
            let mid = (low + high) / 2;
            let block = provider
                .get_block_by_number(mid.into(), BlockTransactionsKind::Hashes)
                .await
                .map_err(|e| DomainError::UnsupportedChain {
                    chain: format!("Failed to get block {mid}: {e}"),
                })?
                .ok_or_else(|| DomainError::UnsupportedChain {
                    chain: format!("Block {mid} not found"),
                })?;

            let block_ts = block.header.timestamp as i64;

            if block_ts < target_ts {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        Ok(low)
    }
}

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
        match result {
            Err(DomainError::UnsupportedChain { chain }) => {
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
        match repo.get_provider(&Chain::Bsc) {
            Err(DomainError::UnsupportedChain { chain }) => {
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
            AlloyBlockchainRepository::interpolate_timestamp_static(0, &sampled),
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
