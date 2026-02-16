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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_chain_from_str() {
        assert_eq!(Chain::from_str("ethereum").unwrap(), Chain::Ethereum);
        assert_eq!(Chain::from_str("ETHEREUM").unwrap(), Chain::Ethereum);
        assert_eq!(Chain::from_str("Ethereum").unwrap(), Chain::Ethereum);
        assert_eq!(Chain::from_str("bsc").unwrap(), Chain::Bsc);
        assert_eq!(Chain::from_str("BSC").unwrap(), Chain::Bsc);
        assert_eq!(Chain::from_str("Bsc").unwrap(), Chain::Bsc);

        assert!(Chain::from_str("polygon").is_err());
        assert!(Chain::from_str("invalid").is_err());
    }

    #[test]
    fn test_chain_as_str() {
        assert_eq!(Chain::Ethereum.as_str(), "ethereum");
        assert_eq!(Chain::Bsc.as_str(), "bsc");
    }

    #[test]
    fn test_time_range_new() {
        let valid_range = TimeRange::new(1000, 2000).unwrap();
        assert_eq!(valid_range.start_time, 1000);
        assert_eq!(valid_range.end_time, 2000);

        let invalid_range = TimeRange::new(2000, 1000);
        assert!(invalid_range.is_err());
        match invalid_range.unwrap_err() {
            DomainError::InvalidTimeRange {
                start_time,
                end_time,
            } => {
                assert_eq!(start_time, 2000);
                assert_eq!(end_time, 1000);
            }
            _ => panic!("Expected InvalidTimeRange error"),
        }

        let equal_range = TimeRange::new(1000, 1000);
        assert!(equal_range.is_err());
    }

    #[test]
    fn test_time_range_duration() {
        let range = TimeRange::new(1000, 2000).unwrap();
        assert_eq!(range.duration(), 1000);
    }

    #[test]
    fn test_transfer_event_new() {
        let valid_event = TransferEvent::new(
            "0x123".to_string(),
            "0x456".to_string(),
            100.0,
            12345,
            1763337600,
        )
        .unwrap();

        assert_eq!(valid_event.from_address, "0x123");
        assert_eq!(valid_event.to_address, "0x456");
        assert_eq!(valid_event.amount, 100.0);
        assert_eq!(valid_event.block_number, 12345);
        assert_eq!(valid_event.timestamp, 1763337600);
    }

    #[test]
    fn test_transfer_event_invalid_amount() {
        let invalid_event = TransferEvent::new(
            "0x123".to_string(),
            "0x456".to_string(),
            -50.0,
            12345,
            1763337600,
        );

        assert!(invalid_event.is_err());
        match invalid_event.unwrap_err() {
            DomainError::InvalidAmount(amount) => {
                assert_eq!(amount, -50.0);
            }
            _ => panic!("Expected InvalidAmount error"),
        }
    }

    #[test]
    fn test_transfer_event_empty_addresses() {
        let empty_from = TransferEvent::new(
            "".to_string(),
            "0x456".to_string(),
            100.0,
            12345,
            1763337600,
        );
        assert!(empty_from.is_err());

        let empty_to = TransferEvent::new(
            "0x123".to_string(),
            "".to_string(),
            100.0,
            12345,
            1763337600,
        );
        assert!(empty_to.is_err());

        match empty_from.unwrap_err() {
            DomainError::InvalidAddress => {}
            _ => panic!("Expected InvalidAddress error"),
        }
    }

    #[test]
    fn test_time_slot_new() {
        let slot = TimeSlot::new(1763337600, 1000.0);
        assert_eq!(slot.timestamp, 1763337600);
        assert_eq!(slot.volume, 1000.0);
    }

    #[test]
    fn test_sender_stats_new() {
        let stats = SenderStats::new("0x123".to_string(), 5000.0, 25.5);
        assert_eq!(stats.address, "0x123");
        assert_eq!(stats.volume, 5000.0);
        assert_eq!(stats.percentage, 25.5);
    }

    #[test]
    fn test_volume_analysis_new() {
        let time_series = vec![
            TimeSlot::new(1763337600, 1000.0),
            TimeSlot::new(1763341400, 1500.0),
        ];
        let top_senders = vec![
            SenderStats::new("0x123".to_string(), 5000.0, 50.0),
            SenderStats::new("0x456".to_string(), 3000.0, 30.0),
        ];

        let analysis = VolumeAnalysis::new(time_series.clone(), top_senders.clone(), 8000.0, 10);

        assert_eq!(analysis.time_series, time_series);
        assert_eq!(analysis.top_senders, top_senders);
        assert_eq!(analysis.total_volume, 8000.0);
        assert_eq!(analysis.total_transfers, 10);
    }

    #[test]
    fn test_analysis_config_default() {
        let config = AnalysisConfig::default();
        assert_eq!(config.chain, Chain::Ethereum);
        assert_eq!(config.time_range.start_time, 1763337600);
        assert_eq!(config.time_range.end_time, 1763424000);
        assert_eq!(config.interval_seconds, 1800);
        assert_eq!(config.percentile_threshold, 0.9);
    }
}
