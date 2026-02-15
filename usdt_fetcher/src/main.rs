use alloy::{
    primitives::{Address},
    providers::{Provider, ProviderBuilder},
    rpc::types::eth::Filter,
    sol,
    sol_types::SolEvent,
};
use chrono::{DateTime, Utc};
use futures::StreamExt;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

// Define the Transfer event
sol! {
    #[sol(abi)]
    event Transfer(address indexed from, address indexed to, uint256 value);
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    // Using manual parse to avoid macro ASCII issues
    let usdt_addr: Address = "0xdAC17F958D2ee523a2206206994597C13D831ec7".parse()?;
    let rpc_url = "https://ethereum-rpc.publicnode.com".parse()?;
    
    let start_block = 21000000;
    let end_block = 21005000;
    let chunk_size = 1000;
    let concurrency = 10;
    let interval = 1800; // 30 mins
    let start_ts: i64 = 1730000000; // Reference timestamp

    let provider = Arc::new(ProviderBuilder::new().on_http(rpc_url));

    println!("⚡ Initializing High-Performance Fetcher...");
    let timer = std::time::Instant::now();

    // 1. Parallel Fetching Phase
    let chunks: Vec<_> = (start_block..=end_block)
        .step_by(chunk_size as usize)
        .map(|from| (from, std::cmp::min(from + chunk_size - 1, end_block)))
        .collect();

    let mut all_logs = Vec::new();
    let mut stream = futures::stream::iter(chunks)
        .map(|(from, to)| {
            let p = Arc::clone(&provider);
            let addr = usdt_addr;
            async move {
                let filter = Filter::new()
                    .address(addr)
                    .event_signature(Transfer::SIGNATURE_HASH)
                    .from_block(from)
                    .to_block(to);
                p.get_logs(&filter).await
            }
        })
        .buffer_unordered(concurrency);

    while let Some(res) = stream.next().await {
        all_logs.extend(res?);
    }

    // 2. Metadata Phase (Fixed the .flatten() issue)
    let (b_s_res, b_e_res) = tokio::try_join!(
        provider.get_block_by_number(start_block.into(), false),
        provider.get_block_by_number(end_block.into(), false)
    )?;
    
    let b_s = b_s_res.ok_or_else(|| eyre::eyre!("Start block {} not found", start_block))?;
    let b_e = b_e_res.ok_or_else(|| eyre::eyre!("End block {} not found", end_block))?;

    let t_s = b_s.header.timestamp as i64;
    let t_e = b_e.header.timestamp as i64;
    let time_mult = (t_e - t_s) as f64 / (end_block - start_block) as f64;

    println!("📊 Processing {} logs across all CPU cores...", all_logs.len());

    // 3. Multi-threaded Aggregation Phase (Fixed Log structure access)
    let (ts_data, sender_data): (HashMap<i64, f64>, HashMap<Address, f64>) = all_logs
        .par_iter()
        .filter_map(|log| {
            // log_decode returns a Result<Log<Transfer>>
            // The actual Transfer data is in .inner.data
            if let Ok(decoded_log) = log.log_decode::<Transfer>() {
                let transfer_data = decoded_log.inner.data;
                let block_num = log.block_number.unwrap_or(0);
                let est_ts = t_s + ((block_num - start_block) as f64 * time_mult) as i64;
                let slot = ((est_ts - start_ts) / interval) * interval + start_ts;
                let val = transfer_data.value.to_string().parse::<f64>().unwrap_or(0.0) / 1_000_000.0;
                Some((slot, transfer_data.from, val))
            } else {
                None
            }
        })
        .fold(
            || (HashMap::new(), HashMap::new()),
            |(mut t_map, mut s_map), (slot, from, val)| {
                *t_map.entry(slot).or_insert(0.0) += val;
                *s_map.entry(from).or_insert(0.0) += val;
                (t_map, s_map)
            },
        )
        .reduce(
            || (HashMap::new(), HashMap::new()),
            |(mut t1, mut s1), (t2, s2)| {
                for (k, v) in t2 { *t1.entry(k).or_insert(0.0) += v; }
                for (k, v) in s2 { *s1.entry(k).or_insert(0.0) += v; }
                (t1, s1)
            },
        );

    // 4. Output Results
    let mut sorted_ts: Vec<_> = ts_data.into_iter().collect();
    sorted_ts.sort_by_key(|x| x.0);
    
    println!("\n--- USDT VOLUME BY TIME ---");
    for (ts, vol) in sorted_ts.iter().take(10) {
        let dt = DateTime::<Utc>::from_timestamp(*ts, 0).unwrap_or_default();
        println!("{}: {:>12.2} USDT", dt.format("%Y-%m-%d %H:%M"), vol);
    }

    println!("\n✅ Total Processing Time: {:?}", timer.elapsed());
    Ok(())
}
