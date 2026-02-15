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
use tokio::sync::{Semaphore, mpsc};
use tower_http::cors::{CorsLayer, Any};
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
    
    // Step 1: Find block range (parallel)
    let (start_block, end_block) = match find_block_range(
        &provider, 
        params.start_time, 
        params.end_time
    ).await {
        Ok(range) => range,
        Err(e) => {
            eprintln!("Error: {}", e);
            return Json(VolumeResponse {
                time_series: vec![],
                top_senders: vec![],
                processing_time_ms: timer.elapsed().as_millis() as u64,
                total_logs: 0,
            });
        }
    };
    
    // OPTIMIZATION: Stream-based processing with prefetching
    let (all_logs, block_timestamps) = fetch_and_process_streaming(
        provider,
        token_addr,
        start_block,
        end_block,
    ).await.unwrap_or((vec![], HashMap::new()));
    
    if all_logs.is_empty() {
        return Json(VolumeResponse {
            time_series: vec![],
            top_senders: vec![],
            processing_time_ms: timer.elapsed().as_millis() as u64,
            total_logs: 0,
        });
    }
    
    // Parallel aggregation
    let (time_series, top_senders) = aggregate_data_parallel(
        &all_logs,
        &block_timestamps,
        params.start_time,
        params.interval
    );
    
    let elapsed = timer.elapsed();
    println!("✅ Total: {:?} ({} logs, {} logs/sec)", 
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

// EXTREME OPTIMIZATION: Streaming with prefetching timestamps
async fn fetch_and_process_streaming(
    provider: Arc<HttpProvider>,
    token_addr: Address,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<(Vec<Log>, HashMap<u64, i64>)> {
    // Create channels for streaming results
    let (log_tx, mut log_rx) = mpsc::channel::<Vec<Log>>(100);
    
    // STRATEGY: Smaller chunks (300 blocks) for better parallelism
    // 300 blocks × 17 logs/block ≈ 5,100 logs (safe under 10k limit)
    let chunk_size = 300u64;
    let chunks: Vec<(u64, u64)> = (start_block..=end_block)
        .step_by(chunk_size as usize)
        .map(|from| (from, std::cmp::min(from + chunk_size - 1, end_block)))
        .collect();
    
    // Start timestamp fetching IMMEDIATELY (don't wait for logs)
    let provider_ts = Arc::clone(&provider);
    let timestamp_task = tokio::spawn(async move {
        fetch_timestamps_minimal(&provider_ts, start_block, end_block).await
    });
    
    // Fetch logs with MAXIMUM concurrency (50 requests in flight)
    let max_concurrent = 50;
    let semaphore = Arc::new(Semaphore::new(max_concurrent));
    
    let provider_logs = Arc::clone(&provider);
    let fetch_task = tokio::spawn(async move {
        let mut stream = futures::stream::iter(chunks)
            .map(|(from, to)| {
                let p = Arc::clone(&provider_logs);
                let sem = Arc::clone(&semaphore);
                let tx = log_tx.clone();
                async move {
                    let _permit = sem.acquire().await.unwrap();
                    if let Ok(logs) = try_fetch_chunk(&p, token_addr, from, to).await {
                        let _ = tx.send(logs).await;
                    }
                }
            })
            .buffer_unordered(max_concurrent);
        
        while stream.next().await.is_some() {}
    });
    
    // Collect logs as they stream in
    let mut all_logs = Vec::with_capacity(150000); // Pre-allocate
    
    while let Some(logs) = log_rx.recv().await {
        all_logs.extend(logs);
    }
    
    // Wait for both tasks
    fetch_task.await?;
    let timestamps = timestamp_task.await??;
    
    println!("✅ Fetched {} logs", all_logs.len());
    Ok((all_logs, timestamps))
}

async fn find_block_range(
    provider: &Arc<HttpProvider>,
    start_ts: i64,
    end_ts: i64,
) -> eyre::Result<(u64, u64)> {
    let latest = provider.get_block_number().await?;
    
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
            .ok_or_else(|| eyre::eyre!("Block not found"))?;
        
        let block_ts = block.header.timestamp as i64;
        
        if block_ts < target_ts {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    Ok(low)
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

// MINIMAL timestamp fetching - only 6 samples needed
async fn fetch_timestamps_minimal(
    provider: &Arc<HttpProvider>,
    start_block: u64,
    end_block: u64,
) -> eyre::Result<HashMap<u64, i64>> {
    // Only 6 samples - Ethereum block time is VERY consistent
    let sample_blocks = vec![
        start_block,
        start_block + (end_block - start_block) / 5,
        start_block + 2 * (end_block - start_block) / 5,
        start_block + 3 * (end_block - start_block) / 5,
        start_block + 4 * (end_block - start_block) / 5,
        end_block,
    ];
    
    // Fetch all in parallel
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
    
    let mut sampled = HashMap::new();
    for result in results {
        let (block_num, ts) = result?;
        sampled.insert(block_num, ts);
    }
    
    // Interpolate all blocks
    let mut all_timestamps = HashMap::with_capacity((end_block - start_block) as usize + 1);
    for block in start_block..=end_block {
        all_timestamps.insert(block, interpolate_timestamp(block, &sampled));
    }
    
    Ok(all_timestamps)
}

#[inline]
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

fn aggregate_data_parallel(
    logs: &[Log],
    timestamps: &HashMap<u64, i64>,
    start_ts: i64,
    interval: i64,
) -> (Vec<TimeSlot>, Vec<SenderStats>) {
    let (time_buckets, sender_volumes, total_volume) = logs
        .par_iter()
        .filter_map(|log| {
            if let Ok(decoded_log) = log.log_decode::<Transfer>() {
                let transfer_data = decoded_log.inner.data;
                let block_num = log.block_number?;
                let timestamp = *timestamps.get(&block_num)?;
                
                if timestamp < start_ts {
                    return None;
                }
                
                let time_slot = (timestamp / interval) * interval;
                let value = transfer_data.value.to_string().parse::<f64>().ok()? / 1_000_000.0;
                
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
    time_series.sort_unstable_by_key(|s| s.timestamp);
    
    let mut sender_list: Vec<_> = sender_volumes.into_iter().collect();
    sender_list.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    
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
    println!("⚡ EXTREME MODE: 50 concurrent + streaming + prefetch");
    
    axum::serve(listener, app).await.unwrap();
}
