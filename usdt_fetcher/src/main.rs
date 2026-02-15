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
use std::collections::HashMap;
use futures::StreamExt;
use tokio::sync::Semaphore;
use tower_http::cors::{CorsLayer, Any};
use std::pin::Pin;
use std::future::Future;
use rayon::prelude::*;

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
    
    // OPTIMIZATION: Fetch logs AND timestamps in PARALLEL
    let provider_clone = Arc::clone(&provider);
    let (logs_result, timestamps_result) = tokio::join!(
        fetch_logs_parallel(&provider, token_addr, start_block, end_block),
        fetch_block_timestamps_fast(&provider_clone, start_block, end_block)
    );
    
    let all_logs = match logs_result {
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
    
    let block_timestamps = match timestamps_result {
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
    
    println!("📊 Fetched {} logs in {:?}", all_logs.len(), timer.elapsed());
    
    if all_logs.is_empty() {
        return Json(VolumeResponse {
            time_series: vec![],
            top_senders: vec![],
            processing_time_ms: timer.elapsed().as_millis() as u64,
            total_logs: 0,
        });
    }
    
    // Step 4: Aggregate with PARALLEL processing (Rayon)
    let (time_series, top_senders) = aggregate_data_parallel(
        &all_logs,
        &block_timestamps,
        params.start_time,
        params.interval
    );
    
    let elapsed = timer.elapsed();
    println!("✅ Total time: {:?} ({} logs, {} logs/sec)", 
        elapsed, 
        all_logs.len(),
        (all_logs.len() as f64 / elapsed.as_secs_f64()) as u64
    );
    
    Json(VolumeResponse {
        time_series,
        top_senders,
        processing_time_ms: elapsed.as_millis() as u64,
        total_logs: all_logs.len(),
    })
}

async fn find_block_range(
    provider: &Arc<HttpProvider>,
    start_ts: i64,
    end_ts: i64,
) -> eyre::Result<(u64, u64)> {
    let latest = provider.get_block_number().await?;
    
    // Parallel binary search
    let (start_result, end_result) = tokio::join!(
        binary_search_block(provider, start_ts, 0, latest),
        binary_search_block(provider, end_ts, 0, latest)
    );
    
    Ok((start_result?, end_result?))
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

// ULTRA-OPTIMIZED: Higher concurrency + better error handling
async fn fetch_logs_parallel(
    provider: &Arc<HttpProvider>,
    token_addr: Address,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<Vec<Log>> {
    // Optimized chunk size based on USDT activity (~17 logs/block)
    // 500 blocks ≈ 8,500 logs (safe buffer under 10k)
    let initial_chunk_size = 500u64;
    
    let chunks: Vec<(u64, u64)> = (start_block..=end_block)
        .step_by(initial_chunk_size as usize)
        .map(|from| (from, std::cmp::min(from + initial_chunk_size - 1, end_block)))
        .collect();
    
    println!("📦 Starting with {} chunks of ~{} blocks", chunks.len(), initial_chunk_size);
    
    // OPTIMIZATION: Increase concurrency to 30 (tested safe limit for Infura)
    let max_concurrent = 30;
    let semaphore = Arc::new(Semaphore::new(max_concurrent));
    let mut all_logs = Vec::new();
    let mut failed_chunks = Vec::new();
    
    // Process all chunks in parallel
    let mut stream = futures::stream::iter(chunks)
        .map(|(from, to)| {
            let p = Arc::clone(provider);
            let sem = Arc::clone(&semaphore);
            async move {
                let _permit = sem.acquire().await.unwrap();
                match try_fetch_chunk(&p, token_addr, from, to).await {
                    Ok(logs) => Ok((from, to, logs)),
                    Err(e) => {
                        if e.to_string().contains("10000") {
                            Err((from, to))
                        } else {
                            Err((from, to))
                        }
                    }
                }
            }
        })
        .buffer_unordered(max_concurrent);
    
    while let Some(result) = stream.next().await {
        match result {
            Ok((from, to, logs)) => {
                all_logs.extend(logs);
            }
            Err((from, to)) => {
                failed_chunks.push((from, to));
            }
        }
    }
    
    // Re-process failed chunks
    if !failed_chunks.is_empty() {
        println!("⚠️  Re-processing {} failed chunks", failed_chunks.len());
        for (from, to) in failed_chunks {
            let logs = fetch_chunk_with_split(provider, token_addr, from, to).await?;
            all_logs.extend(logs);
        }
    }
    
    println!("✅ Total logs fetched: {}", all_logs.len());
    Ok(all_logs)
}

fn fetch_chunk_with_split(
    provider: &Arc<HttpProvider>,
    token_addr: Address,
    from: u64,
    to: u64,
) -> Pin<Box<dyn Future<Output = eyre::Result<Vec<Log>>> + Send + '_>> {
    Box::pin(async move {
        match try_fetch_chunk(provider, token_addr, from, to).await {
            Ok(logs) => Ok(logs),
            Err(e) => {
                if e.to_string().contains("10000") {
                    let mid = (from + to) / 2;
                    if mid > from {
                        let (left, right) = tokio::join!(
                            fetch_chunk_with_split(provider, token_addr, from, mid),
                            fetch_chunk_with_split(provider, token_addr, mid + 1, to)
                        );
                        let mut logs = left?;
                        logs.extend(right?);
                        Ok(logs)
                    } else {
                        try_fetch_chunk(provider, token_addr, from, from).await
                    }
                } else {
                    Err(e)
                }
            }
        }
    })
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

// OPTIMIZATION: Minimal sampling - just 10 blocks is enough for linear interpolation
async fn fetch_block_timestamps_fast(
    provider: &Arc<HttpProvider>,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<HashMap<u64, i64>> {
    // Minimal sampling - Ethereum has very consistent ~12s block time
    let sample_count = 10;
    let sample_interval = ((end_block - start_block) / sample_count).max(1);
    
    let mut sample_blocks: Vec<u64> = (start_block..=end_block)
        .step_by(sample_interval as usize)
        .collect();
    
    if sample_blocks.first() != Some(&start_block) {
        sample_blocks.insert(0, start_block);
    }
    if sample_blocks.last() != Some(&end_block) {
        sample_blocks.push(end_block);
    }
    
    // Fetch all samples in PARALLEL
    let futures: Vec<_> = sample_blocks.iter().map(|&block_num| {
        let p = Arc::clone(provider);
        async move {
            let block = p
                .get_block_by_number(block_num.into(), BlockTransactionsKind::Hashes)
                .await?;
            Ok::<_, eyre::Error>((
                block_num,
                block.ok_or_else(|| eyre::eyre!("Block not found"))?.header.timestamp as i64
            ))
        }
    }).collect();
    
    let results = futures::future::join_all(futures).await;
    
    let mut sampled_timestamps = HashMap::new();
    for result in results {
        let (block_num, ts) = result?;
        sampled_timestamps.insert(block_num, ts);
    }
    
    // Interpolate for all blocks in range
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

// OPTIMIZATION: Parallel aggregation using Rayon
fn aggregate_data_parallel(
    logs: &[Log],
    timestamps: &HashMap<u64, i64>,
    start_ts: i64,
    interval: i64,
) -> (Vec<TimeSlot>, Vec<SenderStats>) {
    // Use Rayon for parallel processing
    let (time_buckets, sender_volumes, total_volume) = logs
        .par_iter()
        .filter_map(|log| {
            if let Ok(decoded_log) = log.log_decode::<Transfer>() {
                let transfer_data = decoded_log.inner.data;
                let block_num = log.block_number.unwrap_or(0);
                let timestamp = timestamps.get(&block_num).copied().unwrap_or(0);
                
                if timestamp < start_ts {
                    return None;
                }
                
                let time_slot = (timestamp / interval) * interval;
                let value = transfer_data.value.to_string().parse::<f64>().unwrap_or(0.0) / 1_000_000.0;
                
                Some((time_slot, transfer_data.from, value))
            } else {
                None
            }
        })
        .fold(
            || (HashMap::new(), HashMap::new(), 0.0),
            |(mut t_map, mut s_map, mut total), (slot, from, val)| {
                *t_map.entry(slot).or_insert(0.0) += val;
                *s_map.entry(from).or_insert(0.0) += val;
                total += val;
                (t_map, s_map, total)
            },
        )
        .reduce(
            || (HashMap::new(), HashMap::new(), 0.0),
            |(mut t1, mut s1, total1), (t2, s2, total2)| {
                for (k, v) in t2 {
                    *t1.entry(k).or_insert(0.0) += v;
                }
                for (k, v) in s2 {
                    *s1.entry(k).or_insert(0.0) += v;
                }
                (t1, s1, total1 + total2)
            },
        );
    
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
    println!("⚡ Ultra-optimized: 30 concurrent, parallel aggregation");
    
    axum::serve(listener, app).await.unwrap();
}
