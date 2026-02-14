use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferData {
    pub from: String,
    pub to: String,
    pub value: u128,
    pub timestamp: i64,
    pub block_number: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeriesData {
    pub timestamp: i64,
    pub volume: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopSenderData {
    pub address: String,
    pub volume: String,
    pub percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainInfo {
    pub name: String,
    pub usdt_address: String,
}

#[derive(Debug, Serialize)]
pub struct TransfersResponse {
    pub transfers: Vec<TransferData>,
}

#[derive(Debug, Serialize)]
pub struct TimeSeriesResponse {
    pub data: Vec<TimeSeriesData>,
}

#[derive(Debug, Serialize)]
pub struct TopSendersResponse {
    pub data: Vec<TopSenderData>,
}

#[derive(Debug, Serialize)]
pub struct ChainsResponse {
    pub chains: Vec<String>,
    pub chain_info: HashMap<String, ChainInfo>,
}

#[derive(Debug, Clone)]
pub struct ChainConfig {
    pub name: String,
    pub rpc_url: String,
    pub usdt_address: String,
}
