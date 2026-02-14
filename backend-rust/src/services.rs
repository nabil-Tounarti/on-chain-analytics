use crate::blockchain::BlockchainClient;
use crate::models::{TimeSeriesData, TopSenderData, TransferData};
use anyhow::Result;
use std::collections::HashMap;

pub struct AnalyticsService {
    blockchain_client: BlockchainClient,
}

impl AnalyticsService {
    pub fn new(blockchain_client: BlockchainClient) -> Self {
        Self { blockchain_client }
    }

    pub async fn get_transfers(&self, chain_id: &str) -> Result<Vec<TransferData>> {
        self.blockchain_client.get_transfers(chain_id).await
    }

    pub async fn get_timeseries_data(&self, chain_id: &str) -> Result<Vec<TimeSeriesData>> {
        let transfers = self.get_transfers(chain_id).await?;
        Ok(self.aggregate_time_series_data(transfers))
    }

    pub async fn get_top_senders(&self, chain_id: &str) -> Result<Vec<TopSenderData>> {
        let transfers = self.get_transfers(chain_id).await?;
        Ok(self.calculate_top_senders(transfers))
    }

    fn aggregate_time_series_data(&self, transfers: Vec<TransferData>) -> Vec<TimeSeriesData> {
        let mut time_slots: HashMap<i64, u128> = HashMap::new();

        for transfer in transfers {
            // Round down to nearest 30-minute interval (1800 seconds)
            let time_slot = (transfer.timestamp / 1800) * 1800;
            let current_volume = time_slots.get(&time_slot).unwrap_or(&0);
            time_slots.insert(time_slot, current_volume + transfer.value);
        }

        let mut result: Vec<TimeSeriesData> = time_slots
            .into_iter()
            .map(|(timestamp, volume)| TimeSeriesData {
                timestamp,
                volume: (volume / 1_000_000).to_string(), // Convert from wei (6 decimals for USDT)
            })
            .collect();

        // Sort by timestamp
        result.sort_by_key(|d| d.timestamp);
        result
    }

    fn calculate_top_senders(&self, transfers: Vec<TransferData>) -> Vec<TopSenderData> {
        let mut sender_volumes: HashMap<String, u128> = HashMap::new();

        // Calculate total volume per sender
        for transfer in transfers {
            let current_volume = sender_volumes.get(&transfer.from).unwrap_or(&0);
            sender_volumes.insert(transfer.from.clone(), current_volume + transfer.value);
        }

        // Calculate total volume
        let total_volume: u128 = sender_volumes.values().sum();

        // Sort senders by volume (descending)
        let mut sorted_senders: Vec<TopSenderData> = sender_volumes
            .into_iter()
            .map(|(address, volume)| TopSenderData {
                address,
                volume: (volume / 1_000_000).to_string(), // Convert from wei
                percentage: (volume * 10000 / total_volume) as f64 / 100.0, // Percentage with 2 decimal places
            })
            .collect();

        sorted_senders.sort_by(|a, b| b.volume.partial_cmp(&a.volume).unwrap());

        // Find top senders that account for 90th percentile
        let mut cumulative_percentage = 0.0;
        let mut top_senders = Vec::new();

        for sender in &sorted_senders {
            if cumulative_percentage < 90.0 {
                cumulative_percentage += sender.percentage;
                top_senders.push(sender.clone());
            } else {
                break;
            }
        }

        // Add "Others" if needed
        if cumulative_percentage < 90.0 && !sorted_senders.is_empty() {
            let remaining_percentage = 100.0 - cumulative_percentage;
            let others_volume = sorted_senders
                .iter()
                .skip(top_senders.len())
                .map(|s| s.volume.parse::<f64>().unwrap_or(0.0))
                .sum::<f64>();

            top_senders.push(TopSenderData {
                address: "Others".to_string(),
                volume: others_volume.to_string(),
                percentage: remaining_percentage,
            });
        }

        top_senders
    }
}
