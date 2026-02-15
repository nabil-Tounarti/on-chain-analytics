use std::collections::HashMap;
use std::sync::Arc;
use futures::StreamExt;
use tokio::sync::{Semaphore, mpsc};

use alloy::{
    primitives::Address,
    providers::{Provider, ProviderBuilder, RootProvider},
    rpc::types::{BlockTransactionsKind, eth::{Filter, Log}},
    transports::http::{Client, Http},
    sol,
    sol_types::SolEvent,
};

use crate::domain::entities::{Chain, TransferEvent, BlockTimestamps, DomainError};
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
            let provider = ProviderBuilder::new()
                .on_http(url.parse().map_err(|e| {
                    DomainError::UnsupportedChain {
                        chain: format!("Invalid RPC URL for {:?}: {}", chain, e),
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
                chain: format!("No provider configured for {:?}", chain),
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

    /// Fetch timestamps with minimal sampling for performance
    async fn fetch_timestamps_minimal(
        &self,
        provider: &Arc<RootProvider<Http<Client>>>,
        start_block: u64,
        end_block: u64,
    ) -> Result<BlockTimestamps, DomainError> {
        // Sample 6 blocks across the range for interpolation
        let sample_blocks = vec![
            start_block,
            start_block + (end_block - start_block) / 5,
            start_block + 2 * (end_block - start_block) / 5,
            start_block + 3 * (end_block - start_block) / 5,
            start_block + 4 * (end_block - start_block) / 5,
            end_block,
        ];

        // Fetch all samples in parallel
        let futures: Vec<_> = sample_blocks.iter().map(|&block_num| {
            let provider = Arc::clone(provider);
            async move {
                let block = provider
                    .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                    .await
                    .map_err(|e| {
                        DomainError::UnsupportedChain {
                            chain: format!("Failed to fetch block {}: {}", block_num, e),
                        }
                    })?
                    .ok_or_else(|| DomainError::UnsupportedChain {
                        chain: format!("Block {} not found", block_num),
                    })?;

                Ok::<_, DomainError>((block_num, block.header.timestamp as i64))
            }
        }).collect();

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

    /// Fetch logs in streaming fashion with controlled concurrency
    async fn fetch_logs_streaming(
        &self,
        provider: Arc<RootProvider<Http<Client>>>,
        token_address: Address,
        start_block: u64,
        end_block: u64,
    ) -> Result<Vec<Log>, DomainError> {
        let (log_tx, mut log_rx) = mpsc::channel::<Vec<Log>>(100);

        // Create chunks for processing
        let chunks: Vec<(u64, u64)> = (start_block..=end_block)
            .step_by(self.chunk_size as usize)
            .map(|from| (from, std::cmp::min(from + self.chunk_size - 1, end_block)))
            .collect();

        self.logger.debug(&format!(
            "Processing {} chunks with size {}",
            chunks.len(),
            self.chunk_size
        ));

        // Fetch logs with controlled concurrency
        let semaphore = Arc::new(Semaphore::new(self.max_concurrent));
        let max_concurrent = self.max_concurrent;
        let chunk_size = self.chunk_size;
        
        let fetch_task = tokio::spawn(async move {
            let mut stream = futures::stream::iter(chunks)
                .map(|(from, to)| {
                    let provider = Arc::clone(&provider);
                    let semaphore = Arc::clone(&semaphore);
                    let tx = log_tx.clone();
                    async move {
                        let _permit = semaphore.acquire().await.map_err(|e| {
                            DomainError::UnsupportedChain {
                                chain: format!("Semaphore error: {}", e),
                            }
                        })?;

                        if let Ok(logs) = Self::try_fetch_chunk(&provider, token_address, from, to).await {
                            if tx.send(logs).await.is_err() {
                                // Channel closed, stop processing
                                return Ok::<(), DomainError>(());
                            }
                        }
                        Ok::<(), DomainError>(())
                    }
                })
                .buffer_unordered(max_concurrent);

            while let Some(result) = stream.next().await {
                if let Err(e) = result {
                    tracing::warn!("Error in chunk processing: {}", e);
                }
            }
        });

        // Collect logs as they stream in
        let mut all_logs = Vec::with_capacity(150000);
        while let Some(logs) = log_rx.recv().await {
            all_logs.extend(logs);
        }

        fetch_task.await.map_err(|e| {
            DomainError::UnsupportedChain {
                chain: format!("Task join error: {}", e),
            }
        })?;

        Ok(all_logs)
    }

    /// Fetch a single chunk of logs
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

        provider
            .get_logs(&filter)
            .await
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Failed to fetch logs from {} to {}: {}", from, to, e),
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
        let latest = provider
            .get_block_number()
            .await
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Failed to get latest block: {}", e),
            })?;

        self.binary_search_block(&provider, timestamp, 0, latest).await
    }

    async fn fetch_transfer_events(
        &self,
        chain: Chain,
        token_address: &str,
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<TransferEvent>, DomainError> {
        let provider = self.get_provider(&chain)?;
        let token_addr: Address = token_address.parse().map_err(|_| {
            DomainError::UnsupportedChain {
                chain: format!("Invalid token address: {}", token_address),
            }
        })?;

        self.logger.info(&format!(
            "Fetching transfer events for {:?} from block {} to {}",
            chain, from_block, to_block
        ));

        // Fetch logs and timestamps in parallel
        let provider_logs = Arc::clone(&provider);
        let token_addr_parsed: Address = token_address.parse().map_err(|_| {
            DomainError::UnsupportedChain {
                chain: format!("Invalid token address: {}", token_address),
            }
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
            ).await
        });

        let provider_ts = Arc::clone(&provider);
        let _logger_clone_ts = self.logger.clone();
        let timestamps_task = tokio::spawn(async move {
            Self::fetch_timestamps_minimal_static(&provider_ts, from_block, to_block, _logger_clone_ts).await
        });

        let (logs, timestamps) = tokio::try_join!(logs_task, timestamps_task)
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Failed to join tasks: {}", e),
            })?;

        let logs = logs.map_err(|e| DomainError::UnsupportedChain {
            chain: format!("Failed to fetch logs: {}", e),
        })?;

        let timestamps = timestamps.map_err(|e| DomainError::UnsupportedChain {
            chain: format!("Failed to fetch timestamps: {}", e),
        })?;

        // Convert logs to transfer events
        let mut events = Vec::with_capacity(logs.len());
        for log in logs {
            if let Ok(decoded_log) = log.log_decode::<Transfer>() {
                let transfer_data = decoded_log.inner.data;
                let block_num = log.block_number.ok_or_else(|| {
                    DomainError::UnsupportedChain {
                        chain: "Log missing block number".to_string(),
                    }
                })?;

                let timestamp = *timestamps.get(&block_num).ok_or_else(|| {
                    DomainError::UnsupportedChain {
                        chain: format!("Timestamp not found for block {}", block_num),
                    }
                })?;

                let amount = transfer_data.value.to_string().parse::<f64>()
                    .map_err(|_| {
                        DomainError::UnsupportedChain {
                            chain: "Failed to parse transfer amount".to_string(),
                        }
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
            }
        }

        self.logger.info(&format!("Converted {} logs to transfer events", events.len()));
        Ok(events)
    }

    async fn fetch_block_timestamps(
        &self,
        chain: Chain,
        from_block: u64,
        to_block: u64,
    ) -> Result<BlockTimestamps, DomainError> {
        let provider = self.get_provider(&chain)?;
        self.fetch_timestamps_minimal(&provider, from_block, to_block).await
    }

    async fn get_latest_block_number(&self, chain: Chain) -> Result<u64, DomainError> {
        let provider = self.get_provider(&chain)?;
        provider
            .get_block_number()
            .await
            .map_err(|e| DomainError::UnsupportedChain {
                chain: format!("Failed to get latest block number: {}", e),
            })
    }
}

impl AlloyBlockchainRepository {
    /// Static version of fetch_logs_streaming for async tasks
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

        // Create chunks for processing
        let chunks: Vec<(u64, u64)> = (start_block..=end_block)
            .step_by(chunk_size as usize)
            .map(|from| (from, std::cmp::min(from + chunk_size - 1, end_block)))
            .collect();

        logger.debug(&format!(
            "Processing {} chunks with size {}",
            chunks.len(),
            chunk_size
        ));

        // Fetch logs with controlled concurrency
        let semaphore = Arc::new(Semaphore::new(max_concurrent));
        
        let fetch_task = tokio::spawn(async move {
            let mut stream = futures::stream::iter(chunks)
                .map(|(from, to)| {
                    let provider = Arc::clone(&provider);
                    let semaphore = Arc::clone(&semaphore);
                    let tx = log_tx.clone();
                    async move {
                        let _permit = semaphore.acquire().await.map_err(|e| {
                            DomainError::UnsupportedChain {
                                chain: format!("Semaphore error: {}", e),
                            }
                        })?;

                        if let Ok(logs) = Self::try_fetch_chunk(&provider, token_address, from, to).await {
                            if tx.send(logs).await.is_err() {
                                // Channel closed, stop processing
                                return Ok::<(), DomainError>(());
                                
                            }
                        }
                        Ok::<(), DomainError>(())
                    }
                })
                .buffer_unordered(max_concurrent);

            while let Some(result) = stream.next().await {
                if let Err(e) = result {
                    tracing::warn!("Error in chunk processing: {}", e);
                }
            }
        });

        // Collect logs as they stream in
        let mut all_logs = Vec::with_capacity(150000);
        while let Some(logs) = log_rx.recv().await {
            all_logs.extend(logs);
        }

        fetch_task.await.map_err(|e| {
            DomainError::UnsupportedChain {
                chain: format!("Task join error: {}", e),
            }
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
        // Sample 6 blocks across the range for interpolation
        let sample_blocks = vec![
            start_block,
            start_block + (end_block - start_block) / 5,
            start_block + 2 * (end_block - start_block) / 5,
            start_block + 3 * (end_block - start_block) / 5,
            start_block + 4 * (end_block - start_block) / 5,
            end_block,
        ];

        // Fetch all samples in parallel
        let futures: Vec<_> = sample_blocks.iter().map(|&block_num| {
            let provider = Arc::clone(provider);
            async move {
                let block = provider
                    .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                    .await
                    .map_err(|e| {
                        DomainError::UnsupportedChain {
                            chain: format!("Failed to fetch block {}: {}", block_num, e),
                        }
                    })?
                    .ok_or_else(|| DomainError::UnsupportedChain {
                        chain: format!("Block {} not found", block_num),
                    })?;

                Ok::<_, DomainError>((block_num, block.header.timestamp as i64))
            }
        }).collect();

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
                    chain: format!("Failed to get block {}: {}", mid, e),
                })?
                .ok_or_else(|| DomainError::UnsupportedChain {
                    chain: format!("Block {} not found", mid),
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
