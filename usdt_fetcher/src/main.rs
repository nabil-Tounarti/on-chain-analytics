use axum::{Router, Json, extract::Query, http::Method};
use alloy::{
    primitives::Address,
    providers::{Provider, ProviderBuilder, RootProvider},
    rpc::types::{BlockTransactionsKind, eth::{Filter, Log}},
    transports::http::{Client, Http},
    sol,
    sol_types::SolEvent,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};
use futures::StreamExt;
use tokio::sync::Semaphore;
use tower_http::cors::{CorsLayer, Any};

sol! {
    #[sol(abi)]
    event Transfer(address indexed from, address indexed to, uint256 value);
}

#[derive(Deserialize)]
struct VolumeQuery {
    start_time: i64,
    end_time: i64,
    chain: String,
    #[serde(default = "default_interval")]
    interval: i64,
}

fn default_interval() -> i64 { 1800 }

#[derive(Serialize)]
struct VolumeResponse {
    time_series: Vec<TimeSlot>,
    top_senders: Vec<SenderStats>,
    processing_time_ms: u64,
    total_logs: usize,
}

#[derive(Serialize)]
struct TimeSlot {
    timestamp: i64,
    volume: f64,
}

#[derive(Serialize)]
struct SenderStats {
    address: String,
    volume: f64,
    percentage: f64,
}

type HttpProvider = RootProvider<Http<Client>>;

async fn get_usdt_stats(Query(params): Query<VolumeQuery>) -> Json<VolumeResponse> {
    let timer = std::time::Instant::now();
    
    let (rpc_url, token_address) = match params.chain.as_str() {
        "ethereum" => (
            "https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f",
            "0xdac17f958d2ee523a2206206994597c13d831ec7"
        ),
        "bsc" => (
            "https://bsc-mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f",
            "0x55d398326f99059ff775485246999027b3197955"
        ),
        _ => {
            return Json(VolumeResponse {
                time_series: vec![],
                top_senders: vec![],
                processing_time_ms: 0,
                total_logs: 0,
            });
        }
    };
    
    let provider = Arc::new(ProviderBuilder::new().on_http(rpc_url.parse().unwrap()));
    let token_addr: Address = token_address.parse().unwrap();
    
    println!("⚡ Starting fetch for chain: {}", params.chain);
    
    // Step 1: Find block range
    let (start_block, end_block) = match find_block_range(
        &provider, 
        params.start_time, 
        params.end_time
    ).await {
        Ok(range) => range,
        Err(e) => {
            eprintln!("Error finding block range: {}", e);
            return Json(VolumeResponse {
                time_series: vec![],
                top_senders: vec![],
                processing_time_ms: timer.elapsed().as_millis() as u64,
                total_logs: 0,
            });
        }
    };
    
    println!("📦 Block range: {} to {} ({} blocks)", start_block, end_block, end_block - start_block);
    
    // Step 2: Fetch logs with automatic retry on 10k limit
    let all_logs = match fetch_logs_with_retry(
        &provider,
        token_addr,
        start_block,
        end_block
    ).await {
        Ok(logs) => logs,
        Err(e) => {
            eprintln!("Error fetching logs: {}", e);
            return Json(VolumeResponse {
                time_series: vec![],
                top_senders: vec![],
                processing_time_ms: timer.elapsed().as_millis() as u64,
                total_logs: 0,
            });
        }
    };
    
    println!("📊 Fetched {} logs", all_logs.len());
    
    if all_logs.is_empty() {
        return Json(VolumeResponse {
            time_series: vec![],
            top_senders: vec![],
            processing_time_ms: timer.elapsed().as_millis() as u64,
            total_logs: 0,
        });
    }
    
    // Step 3: Get timestamps
    let block_timestamps = match fetch_block_timestamps(
        &provider,
        &all_logs,
        start_block,
        end_block
    ).await {
        Ok(ts) => ts,
        Err(e) => {
            eprintln!("Error fetching timestamps: {}", e);
            return Json(VolumeResponse {
                time_series: vec![],
                top_senders: vec![],
                processing_time_ms: timer.elapsed().as_millis() as u64,
                total_logs: all_logs.len(),
            });
        }
    };
    
    // Step 4: Aggregate
    let (time_series, top_senders) = aggregate_data(
        &all_logs,
        &block_timestamps,
        params.start_time,
        params.interval
    );
    
    println!("✅ Completed in {:?}", timer.elapsed());
    
    Json(VolumeResponse {
        time_series,
        top_senders,
        processing_time_ms: timer.elapsed().as_millis() as u64,
        total_logs: all_logs.len(),
    })
}

async fn find_block_range(
    provider: &Arc<HttpProvider>,
    start_ts: i64,
    end_ts: i64,
) -> eyre::Result<(u64, u64)> {
    let latest = provider.get_block_number().await?;
    
    let start_block = binary_search_block(provider, start_ts, 0, latest).await?;
    let end_block = binary_search_block(provider, end_ts, start_block, latest).await?;
    
    Ok((start_block, end_block))
}

async fn binary_search_block(
    provider: &Arc<HttpProvider>,
    target_ts: i64,
    mut low: u64,
    mut high: u64,
) -> eyre::Result<u64> {
    while low < high {
        let mid = (low + high) / 2;
        let block = provider
            .get_block_by_number(mid.into(), BlockTransactionsKind::Hashes)
            .await?
            .ok_or_else(|| eyre::eyre!("Block {} not found", mid))?;
        
        let block_ts = block.header.timestamp as i64;
        
        if block_ts < target_ts {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    Ok(low)
}

// NEW: Adaptive fetching with retry on 10k limit
async fn fetch_logs_with_retry(
    provider: &Arc<HttpProvider>,
    token_addr: Address,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<Vec<Log>> {
    let mut all_logs = Vec::new();
    let mut chunks = vec![(start_block, end_block)];
    let mut processed_chunks = Vec::new();
    
    while !chunks.is_empty() {
        let current_chunks = chunks.clone();
        chunks.clear();
        
        println!("📦 Processing {} chunk(s)", current_chunks.len());
        
        for (from, to) in current_chunks {
            match try_fetch_chunk(provider, token_addr, from, to).await {
                Ok(logs) => {
                    println!("✓ Chunk [{}, {}]: {} logs", from, to, logs.len());
                    all_logs.extend(logs);
                    processed_chunks.push((from, to));
                }
                Err(e) => {
                    let err_msg = e.to_string();
                    
                    // Check if it's the 10k limit error
                    if err_msg.contains("query returned more than 10000 results") 
                        || err_msg.contains("10000") {
                        
                        println!("⚠️  Chunk [{}, {}] exceeded 10k limit, splitting...", from, to);
                        
                        // Split the chunk in half
                        let mid = (from + to) / 2;
                        if mid > from {
                            chunks.push((from, mid));
                            chunks.push((mid + 1, to));
                        } else {
                            // Can't split further, fetch single block
                            match try_fetch_chunk(provider, token_addr, from, from).await {
                                Ok(logs) => {
                                    println!("✓ Single block {}: {} logs", from, logs.len());
                                    all_logs.extend(logs);
                                }
                                Err(e) => {
                                    eprintln!("❌ Failed to fetch block {}: {}", from, e);
                                }
                            }
                        }
                    } else {
                        return Err(e);
                    }
                }
            }
        }
    }
    
    println!("✅ Fetched {} total logs from {} chunks", all_logs.len(), processed_chunks.len());
    Ok(all_logs)
}

async fn try_fetch_chunk(
    provider: &Arc<HttpProvider>,
    token_addr: Address,
    from: u64,
    to: u64,
) -> eyre::Result<Vec<Log>> {
    let filter = Filter::new()
        .address(token_addr)
        .event_signature(Transfer::SIGNATURE_HASH)
        .from_block(from)
        .to_block(to);
    
    Ok(provider.get_logs(&filter).await?)
}

async fn fetch_block_timestamps(
    provider: &Arc<HttpProvider>,
    logs: &[Log],
    start_block: u64,
    end_block: u64,
) -> eyre::Result<HashMap<u64, i64>> {
    let unique_blocks: HashSet<u64> = logs.iter()
        .filter_map(|log| log.block_number)
        .collect();
    
    println!("🔍 Unique blocks in logs: {}", unique_blocks.len());
    
    // Use sparse sampling for large ranges
    if unique_blocks.len() > 100 || (end_block - start_block) > 5000 {
        println!("📊 Using sparse sampling + interpolation");
        return fetch_timestamps_interpolated(provider, start_block, end_block).await;
    }
    
    println!("📊 Fetching exact timestamps for {} blocks", unique_blocks.len());
    let mut timestamps = HashMap::new();
    
    // Batch fetch in groups to avoid overwhelming the RPC
    let batch_size = 50;
    for chunk in unique_blocks.iter().collect::<Vec<_>>().chunks(batch_size) {
        let futures: Vec<_> = chunk.iter().map(|&&block_num| {
            let p = Arc::clone(provider);
            async move {
                let block = p
                    .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                    .await?;
                Ok::<_, eyre::Error>((
                    block_num,
                    block.ok_or_else(|| eyre::eyre!("Block {} not found", block_num))?.header.timestamp as i64
                ))
            }
        }).collect();
        
        let results = futures::future::join_all(futures).await;
        
        for result in results {
            let (block_num, ts) = result?;
            timestamps.insert(block_num, ts);
        }
    }
    
    Ok(timestamps)
}

async fn fetch_timestamps_interpolated(
    provider: &Arc<HttpProvider>,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<HashMap<u64, i64>> {
    let sample_interval = ((end_block - start_block) / 50).max(1);
    let mut sample_blocks: Vec<u64> = (start_block..=end_block)
        .step_by(sample_interval as usize)
        .collect();
    
    if sample_blocks.first() != Some(&start_block) {
        sample_blocks.insert(0, start_block);
    }
    if sample_blocks.last() != Some(&end_block) {
        sample_blocks.push(end_block);
    }
    
    println!("📊 Sampling {} blocks for interpolation", sample_blocks.len());
    
    let mut sampled_timestamps = HashMap::new();
    
    for &block_num in &sample_blocks {
        let block = provider
            .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
            .await?
            .ok_or_else(|| eyre::eyre!("Block {} not found", block_num))?;
        sampled_timestamps.insert(block_num, block.header.timestamp as i64);
    }
    
    let mut all_timestamps = HashMap::new();
    for block in start_block..=end_block {
        let ts = interpolate_timestamp(block, &sampled_timestamps);
        all_timestamps.insert(block, ts);
    }
    
    Ok(all_timestamps)
}

fn interpolate_timestamp(block: u64, sampled: &HashMap<u64, i64>) -> i64 {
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

fn aggregate_data(
    logs: &[Log],
    timestamps: &HashMap<u64, i64>,
    start_ts: i64,
    interval: i64,
) -> (Vec<TimeSlot>, Vec<SenderStats>) {
    let mut time_buckets: HashMap<i64, f64> = HashMap::new();
    let mut sender_volumes: HashMap<Address, f64> = HashMap::new();
    let mut total_volume = 0.0;
    
    for log in logs {
        if let Ok(decoded_log) = log.log_decode::<Transfer>() {
            let transfer_data = decoded_log.inner.data;
            let block_num = log.block_number.unwrap_or(0);
            let timestamp = timestamps.get(&block_num).copied().unwrap_or(0);
            
            if timestamp < start_ts {
                continue;
            }
            
            let time_slot = (timestamp / interval) * interval;
            let value = transfer_data.value.to_string().parse::<f64>().unwrap_or(0.0) / 1_000_000.0;
            
            *time_buckets.entry(time_slot).or_insert(0.0) += value;
            *sender_volumes.entry(transfer_data.from).or_insert(0.0) += value;
            total_volume += value;
        }
    }
    
    let mut time_series: Vec<TimeSlot> = time_buckets.into_iter()
        .map(|(ts, vol)| TimeSlot { timestamp: ts, volume: vol })
        .collect();
    time_series.sort_by_key(|s| s.timestamp);
    
    let mut sender_list: Vec<_> = sender_volumes.into_iter().collect();
    sender_list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    
    let target_volume = total_volume * 0.9;
    let mut accumulated = 0.0;
    let mut top_senders = Vec::new();
    let mut others_volume = 0.0;
    
    for (addr, vol) in sender_list {
        if accumulated < target_volume {
            top_senders.push(SenderStats {
                address: format!("{:?}", addr),
                volume: vol,
                percentage: (vol / total_volume) * 100.0,
            });
            accumulated += vol;
        } else {
            others_volume += vol;
        }
    }
    
    if others_volume > 0.0 {
        top_senders.push(SenderStats {
            address: "Others".to_string(),
            volume: others_volume,
            percentage: (others_volume / total_volume) * 100.0,
        });
    }
    
    (time_series, top_senders)
}

#[tokio::main]
async fn main() {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET])
        .allow_headers(Any);
    
    let app = Router::new()
        .route("/api/stats", axum::routing::get(get_usdt_stats))
        .layer(cors);
    
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .unwrap();
    
    println!("🚀 Server running on http://localhost:3000");
    println!("📊 API endpoint: GET /api/stats?start_time=<ts>&end_time=<ts>&chain=<ethereum|bsc>");
    
    axum::serve(listener, app).await.unwrap();
}
