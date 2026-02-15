use std::collections::HashMap;
use std::sync::Arc;
use rayon::prelude::*;

use crate::domain::entities::{
    TransferEvent, TimeSlot, SenderStats, VolumeAnalysis, VolumeByTimeSlot, VolumeBySender,
    DomainError,
};
use crate::domain::ports::{BlockchainRepository, ConfigurationRepository, Logger, Metrics};

/// Service for aggregating volume data from transfer events
pub struct VolumeAggregationService {
    logger: Arc<dyn Logger>,
    metrics: Arc<dyn Metrics>,
}

impl VolumeAggregationService {
    pub fn new(logger: Arc<dyn Logger>, metrics: Arc<dyn Metrics>) -> Self {
        Self { logger, metrics }
    }

    /// Aggregate transfer events into time slots and sender statistics
    pub fn aggregate_volume(
        &self,
        events: &[TransferEvent],
        interval_seconds: i64,
        percentile_threshold: f64,
    ) -> Result<VolumeAnalysis, DomainError> {
        if interval_seconds <= 0 {
            return Err(DomainError::InvalidInterval { interval: interval_seconds });
        }

        if !(0.0..=1.0).contains(&percentile_threshold) {
            return Err(DomainError::InvalidPercentile { threshold: percentile_threshold });
        }

        self.logger.info(&format!(
            "Aggregating {} events with interval {}s",
            events.len(),
            interval_seconds
        ));

        let (time_buckets, sender_volumes, total_volume) = self
            .parallel_aggregate_events(events, interval_seconds);

        let time_series = self.create_time_series(time_buckets);
        let top_senders = self.create_top_senders(sender_volumes, total_volume, percentile_threshold);

        let analysis = VolumeAnalysis::new(
            time_series,
            top_senders,
            total_volume,
            events.len(),
        );

        self.logger.info(&format!(
            "Analysis complete: total_volume={}, transfers={}, time_slots={}, top_senders={}",
            analysis.total_volume,
            analysis.total_transfers,
            analysis.time_series.len(),
            analysis.top_senders.len()
        ));

        self.metrics.record_events_processed(events.len());

        Ok(analysis)
    }

    /// Parallel aggregation of events using Rayon
    fn parallel_aggregate_events(
        &self,
        events: &[TransferEvent],
        interval_seconds: i64,
    ) -> (VolumeByTimeSlot, VolumeBySender, f64) {
        events
            .par_iter()
            .fold(
                || (HashMap::new(), HashMap::new(), 0.0),
                |(mut time_map, mut sender_map, mut total), event| {
                    let time_slot = (event.timestamp / interval_seconds) * interval_seconds;
                    *time_map.entry(time_slot).or_insert(0.0) += event.amount;
                    *sender_map.entry(event.from_address.clone()).or_insert(0.0) += event.amount;
                    total += event.amount;
                    (time_map, sender_map, total)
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
            )
    }

    /// Create sorted time series from volume buckets
    fn create_time_series(&self, time_buckets: VolumeByTimeSlot) -> Vec<TimeSlot> {
        let mut time_series: Vec<TimeSlot> = time_buckets
            .into_iter()
            .map(|(timestamp, volume)| TimeSlot::new(timestamp, volume))
            .collect();

        time_series.sort_unstable_by_key(|slot| slot.timestamp);
        time_series
    }

    /// Create top senders list based on percentile threshold
    fn create_top_senders(
        &self,
        sender_volumes: VolumeBySender,
        total_volume: f64,
        percentile_threshold: f64,
    ) -> Vec<SenderStats> {
        let mut sender_list: Vec<_> = sender_volumes.into_iter().collect();
        sender_list.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        let target_volume = total_volume * percentile_threshold;
        let mut accumulated = 0.0;
        let mut top_senders = Vec::new();
        let mut others_volume = 0.0;

        for (address, volume) in sender_list {
            if accumulated < target_volume {
                let percentage = if total_volume > 0.0 {
                    (volume / total_volume) * 100.0
                } else {
                    0.0
                };

                top_senders.push(SenderStats::new(
                    address,
                    volume,
                    percentage,
                ));
                accumulated += volume;
            } else {
                others_volume += volume;
            }
        }

        // Add "Others" category if there's remaining volume
        if others_volume > 0.0 && total_volume > 0.0 {
            let others_percentage = (others_volume / total_volume) * 100.0;
            top_senders.push(SenderStats::new(
                "Others".to_string(),
                others_volume,
                others_percentage,
            ));
        }

        top_senders
    }
}

/// Service for orchestrating the complete volume analysis workflow
pub struct VolumeAnalysisOrchestrator {
    blockchain_repo: Arc<dyn BlockchainRepository>,
    config_repo: Arc<dyn ConfigurationRepository>,
    aggregation_service: Arc<VolumeAggregationService>,
    logger: Arc<dyn Logger>,
    metrics: Arc<dyn Metrics>,
}

impl VolumeAnalysisOrchestrator {
    pub fn new(
        blockchain_repo: Arc<dyn BlockchainRepository>,
        config_repo: Arc<dyn ConfigurationRepository>,
        aggregation_service: Arc<VolumeAggregationService>,
        logger: Arc<dyn Logger>,
        metrics: Arc<dyn Metrics>,
    ) -> Self {
        Self {
            blockchain_repo,
            config_repo,
            aggregation_service,
            logger,
            metrics,
        }
    }

    /// Execute the complete volume analysis workflow
    pub async fn analyze_volume(
        &self,
        chain: crate::domain::entities::Chain,
        time_range: crate::domain::entities::TimeRange,
        interval_seconds: i64,
        percentile_threshold: f64,
    ) -> Result<VolumeAnalysis, DomainError> {
        let start_time = std::time::Instant::now();
        
        self.logger.info(&format!(
            "Starting volume analysis for {:?} from {} to {}",
            chain, time_range.start_time, time_range.end_time
        ));

        // Get token address
        let token_address = self.config_repo.get_token_address(chain.clone())?;

        // Find block range
        let (start_block, end_block) = tokio::try_join!(
            self.blockchain_repo.find_block_by_timestamp(chain.clone(), time_range.start_time),
            self.blockchain_repo.find_block_by_timestamp(chain.clone(), time_range.end_time)
        )?;

        self.logger.debug(&format!(
            "Block range: {} to {}",
            start_block, end_block
        ));

        // Fetch transfer events
        let events = self
            .blockchain_repo
            .fetch_transfer_events(chain.clone(), &token_address, start_block, end_block)
            .await?;

        self.logger.info(&format!("Fetched {} transfer events", events.len()));

        // Aggregate volume data
        let analysis = self.aggregation_service.aggregate_volume(
            &events,
            interval_seconds,
            percentile_threshold,
        )?;

        // Record metrics
        let elapsed = start_time.elapsed();
        self.metrics.record_processing_time(elapsed.as_millis() as u64);
        self.metrics.record_api_request("/api/stats", chain.as_str());

        self.logger.info(&format!(
            "Volume analysis completed in {:?}",
            elapsed
        ));

        Ok(analysis)
    }
}
