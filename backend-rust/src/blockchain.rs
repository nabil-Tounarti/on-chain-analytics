use crate::models::{ChainConfig, TransferData};
use anyhow::Result;
use ethers::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::info;

pub struct BlockchainClient {
    ethereum_client: Arc<Provider<Http>>,
    bsc_client: Arc<Provider<Http>>,
    chain_configs: HashMap<String, ChainConfig>,
}

impl BlockchainClient {
    pub async fn new() -> Result<Self> {
        let ethereum_rpc = "https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f";
        let bsc_rpc = "https://bsc-mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f";

        let ethereum_client = Arc::new(Provider::<Http>::try_from(ethereum_rpc)?);
        let bsc_client = Arc::new(Provider::<Http>::try_from(bsc_rpc)?);

        let mut chain_configs = HashMap::new();
        
        chain_configs.insert(
            "ethereum".to_string(),
            ChainConfig {
                name: "Ethereum".to_string(),
                rpc_url: ethereum_rpc.to_string(),
                usdt_address: "0xdac17f958d2ee523a2206206994597c13d831ec7".to_string(),
            },
        );

        chain_configs.insert(
            "bsc".to_string(),
            ChainConfig {
                name: "Binance Smart Chain".to_string(),
                rpc_url: bsc_rpc.to_string(),
                usdt_address: "0x55d398326f99059ff775485246999027b3197955".to_string(),
            },
        );

        info!("Blockchain client initialized");

        Ok(Self {
            ethereum_client,
            bsc_client,
            chain_configs,
        })
    }

    pub async fn get_transfers(&self, chain_id: &str) -> Result<Vec<TransferData>> {
        let _config = self.chain_configs.get(chain_id)
            .ok_or_else(|| anyhow::anyhow!("Invalid chain ID: {}", chain_id))?;

        // For demo purposes, generate sample data like the original
        self.generate_sample_transfers().await
    }

    async fn generate_sample_transfers(&self) -> Result<Vec<TransferData>> {
        let now = chrono::Utc::now().timestamp();
        let mut transfers = Vec::new();

        // Generate 100 sample transfers for the last 24 hours
        for _i in 0..100 {
            let timestamp = now - (24 * 60 * 60) + (rand::random::<i64>() % (24 * 60 * 60));
            
            transfers.push(TransferData {
                from: format!("0x{:016x}{:016x}", rand::random::<u64>(), rand::random::<u64>()),
                to: format!("0x{:016x}{:016x}", rand::random::<u64>(), rand::random::<u64>()),
                value: (rand::random::<u64>() % 1_000_000) as u128 * 1_000_000, // Random USDT amount
                timestamp,
                block_number: rand::random::<u64>(),
            });
        }

        info!("Generated {} sample transfers", transfers.len());
        Ok(transfers)

        /* Real blockchain data fetching (commented out for demo)
        let client = match chain_id {
            "ethereum" => &self.ethereum_client,
            "bsc" => &self.bsc_client,
            _ => return Err(anyhow::anyhow!("Unsupported chain: {}", chain_id)),
        };

        let usdt_address = config.usdt_address.parse::<Address>()?;
        
        // USDT Transfer event signature
        let transfer_event = Event::from_str("Transfer(address,address,uint256)")?;
        
        let latest_block = client.get_block_number().await?;
        let blocks_per_day = match chain_id {
            "ethereum" => 7200u64,  // ~12s per block
            "bsc" => 28800u64,      // ~3s per block
            _ => 7200u64,
        };
        
        let start_block = latest_block.saturating_sub(blocks_per_day);
        let chunk_size = 1000u64;
        
        let mut transfers = Vec::new();
        
        for from_block in (start_block..latest_block).step_by(chunk_size as usize) {
            let to_block = std::cmp::min(from_block + chunk_size, latest_block);
            
            match self.get_transfer_events_in_range(
                client,
                usdt_address,
                from_block,
                to_block,
                &transfer_event,
            ).await {
                Ok(mut chunk_transfers) => {
                    transfers.append(&mut chunk_transfers);
                }
                Err(e) => {
                    error!("Error fetching chunk {}-{}: {:?}", from_block, to_block, e);
                    // Continue with next chunk
                }
            }
        }
        
        Ok(transfers)
        */
    }

    /*
    async fn get_transfer_events_in_range(
        &self,
        client: &Provider<Http>,
        usdt_address: Address,
        from_block: U64,
        to_block: U64,
        transfer_event: &Event,
    ) -> Result<Vec<TransferData>> {
        let filter = Filter::new()
            .address(usdt_address)
            .event(transfer_event)
            .from_block(from_block)
            .to_block(to_block);

        let logs = client.get_logs(&filter).await?;
        let mut transfers = Vec::new();

        for log in logs {
            if let Ok(decoded) = transfer_event.parse_log(&log) {
                let from_address: Address = decoded.params[0].value.clone().into_address()?;
                let to_address: Address = decoded.params[1].value.clone().into_address()?;
                let value: U256 = decoded.params[2].value.clone().into_uint()?;

                let block = client.get_block(log.block_number.unwrap()).await?;
                let timestamp = block.timestamp.as_u64() as i64;

                transfers.push(TransferData {
                    from: format!("{:?}", from_address),
                    to: format!("{:?}", to_address),
                    value: value.as_u128(),
                    timestamp,
                    block_number: log.block_number.unwrap().as_u64(),
                });
            }
        }

        Ok(transfers)
    }
    */
}
