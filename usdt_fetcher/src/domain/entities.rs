use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a blockchain network
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chain {
    Ethereum,
    Bsc,
}

impl std::str::FromStr for Chain {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "ethereum" => Ok(Chain::Ethereum),
            "bsc" => Ok(Chain::Bsc),
            _ => Err(format!("Unsupported chain: {s}")),
        }
    }
}

impl Chain {
    pub fn as_str(&self) -> &'static str {
        match self {
            Chain::Ethereum => "ethereum",
            Chain::Bsc => "bsc",
        }
    }
}

/// Represents a time range for queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRange {
    pub start_time: i64,
    pub end_time: i64,
}

impl TimeRange {
    pub fn new(start_time: i64, end_time: i64) -> Result<Self, DomainError> {
        if start_time >= end_time {
            return Err(DomainError::InvalidTimeRange {
                start_time,
                end_time,
            });
        }
        Ok(Self {
            start_time,
            end_time,
        })
    }

    pub fn duration(&self) -> i64 {
        self.end_time - self.start_time
    }
}

/// Represents a USDT transfer event
#[derive(Debug, Clone)]
pub struct TransferEvent {
    pub from_address: String,
    pub to_address: String,
    pub amount: f64,
    pub block_number: u64,
    pub timestamp: i64,
}

impl TransferEvent {
    pub fn new(
        from_address: String,
        to_address: String,
        amount: f64,
        block_number: u64,
        timestamp: i64,
    ) -> Result<Self, DomainError> {
        if amount < 0.0 {
            return Err(DomainError::InvalidAmount(amount));
        }
        if from_address.is_empty() || to_address.is_empty() {
            return Err(DomainError::InvalidAddress);
        }

        Ok(Self {
            from_address,
            to_address,
            amount,
            block_number,
            timestamp,
        })
    }
}

/// Represents aggregated volume data for a time slot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSlot {
    pub timestamp: i64,
    pub volume: f64,
}

impl TimeSlot {
    pub fn new(timestamp: i64, volume: f64) -> Self {
        Self { timestamp, volume }
    }
}

/// Represents sender statistics for the top senders analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenderStats {
    pub address: String,
    pub volume: f64,
    pub percentage: f64,
}

impl SenderStats {
    pub fn new(address: String, volume: f64, percentage: f64) -> Self {
        Self {
            address,
            volume,
            percentage,
        }
    }
}

/// Represents the complete analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeAnalysis {
    pub time_series: Vec<TimeSlot>,
    pub top_senders: Vec<SenderStats>,
    pub total_volume: f64,
    pub total_transfers: usize,
}

impl VolumeAnalysis {
    pub fn new(
        time_series: Vec<TimeSlot>,
        top_senders: Vec<SenderStats>,
        total_volume: f64,
        total_transfers: usize,
    ) -> Self {
        Self {
            time_series,
            top_senders,
            total_volume,
            total_transfers,
        }
    }
}

/// Configuration for analysis parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisConfig {
    pub chain: Chain,
    pub time_range: TimeRange,
    pub interval_seconds: i64,
    pub percentile_threshold: f64,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            chain: Chain::Ethereum,
            time_range: TimeRange::new(1763337600, 1763424000).expect("Invalid default time range"),
            interval_seconds: 1800,    // 30 minutes
            percentile_threshold: 0.9, // 90th percentile
        }
    }
}

/// Domain-specific errors
#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("Invalid time range: start_time {start_time} >= end_time {end_time}")]
    InvalidTimeRange { start_time: i64, end_time: i64 },

    #[error("Invalid amount: {0}. Amount must be non-negative")]
    InvalidAmount(f64),

    #[error("Invalid address: address cannot be empty")]
    InvalidAddress,

    #[error("Chain not supported: {chain}")]
    UnsupportedChain { chain: String },

    #[error("Invalid interval: {interval}. Must be positive")]
    InvalidInterval { interval: i64 },

    #[error("Invalid percentile threshold: {threshold}. Must be between 0.0 and 1.0")]
    InvalidPercentile { threshold: f64 },
}

/// Block timestamp mapping
pub type BlockTimestamps = HashMap<u64, i64>;

/// Volume aggregation by time slot
pub type VolumeByTimeSlot = HashMap<i64, f64>;

/// Volume aggregation by sender
pub type VolumeBySender = HashMap<String, f64>;
