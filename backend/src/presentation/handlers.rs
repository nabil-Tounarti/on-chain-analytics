use axum::{extract::Query, http::StatusCode, response::IntoResponse, Json};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::Arc;

use crate::application::VolumeAnalysisOrchestrator;
use crate::domain::entities::{AnalysisConfig, Chain, TimeRange};
use crate::domain::ports::Logger;
use crate::infrastructure::logging::TracingLogger;

/// Query parameters for the volume analysis endpoint
#[derive(Debug, Deserialize)]
pub struct VolumeQuery {
    pub start_time: i64,
    pub end_time: i64,
    pub chain: String,
    #[serde(default = "default_interval")]
    pub interval: i64,
    #[serde(default = "default_percentile")]
    pub percentile: f64,
}

fn default_interval() -> i64 {
    1800 // 30 minutes
}

fn default_percentile() -> f64 {
    0.9 // 90th percentile
}

/// Response structure for the volume analysis endpoint
#[derive(Debug, Serialize)]
pub struct VolumeResponse {
    pub time_series: Vec<TimeSlotDto>,
    pub top_senders: Vec<SenderStatsDto>,
    pub processing_time_ms: u64,
    pub total_logs: usize,
    pub total_volume: f64,
}

/// DTO for time slot data
#[derive(Debug, Serialize)]
pub struct TimeSlotDto {
    pub timestamp: i64,
    pub volume: f64,
}

impl From<crate::domain::entities::TimeSlot> for TimeSlotDto {
    fn from(time_slot: crate::domain::entities::TimeSlot) -> Self {
        Self {
            timestamp: time_slot.timestamp,
            volume: time_slot.volume,
        }
    }
}

/// DTO for sender statistics
#[derive(Debug, Serialize)]
pub struct SenderStatsDto {
    pub address: String,
    pub volume: f64,
    pub percentage: f64,
}

impl From<crate::domain::entities::SenderStats> for SenderStatsDto {
    fn from(stats: crate::domain::entities::SenderStats) -> Self {
        Self {
            address: stats.address,
            volume: stats.volume,
            percentage: stats.percentage,
        }
    }
}

/// Error response structure
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
    pub message: String,
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> axum::response::Response {
        let status = StatusCode::INTERNAL_SERVER_ERROR;
        (status, Json(self)).into_response()
    }
}

/// HTTP handler for volume analysis
pub struct VolumeHandler {
    orchestrator: Arc<VolumeAnalysisOrchestrator>,
    logger: Arc<TracingLogger>,
}

impl VolumeHandler {
    pub fn new(orchestrator: Arc<VolumeAnalysisOrchestrator>, logger: Arc<TracingLogger>) -> Self {
        Self {
            orchestrator,
            logger,
        }
    }

    /// Handle volume analysis requests
    pub async fn get_volume_stats(
        &self,
        query: VolumeQuery,
    ) -> Result<Json<VolumeResponse>, ErrorResponse> {
        let start_time = std::time::Instant::now();

        self.logger.info(&format!(
            "Received volume analysis request: chain={}, start_time={}, end_time={}, interval={}s",
            query.chain, query.start_time, query.end_time, query.interval
        ));

        // Validate and parse chain
        let chain = Chain::from_str(&query.chain).map_err(|_| ErrorResponse {
            error: "invalid_chain".to_string(),
            message: format!("Unsupported chain: {}", query.chain),
        })?;

        // Validate and create time range
        let time_range =
            TimeRange::new(query.start_time, query.end_time).map_err(|e| ErrorResponse {
                error: "invalid_time_range".to_string(),
                message: e.to_string(),
            })?;

        // Create analysis configuration
        let config = AnalysisConfig {
            chain: chain.clone(),
            time_range,
            interval_seconds: query.interval,
            percentile_threshold: query.percentile,
        };

        // Execute analysis
        let analysis = self
            .orchestrator
            .analyze_volume(
                config.chain,
                config.time_range,
                config.interval_seconds,
                config.percentile_threshold,
            )
            .await
            .map_err(|e| {
                self.logger.error(&format!("Analysis failed: {e}"));
                ErrorResponse {
                    error: "analysis_failed".to_string(),
                    message: e.to_string(),
                }
            })?;

        let processing_time = start_time.elapsed().as_millis() as u64;

        let response = VolumeResponse {
            time_series: analysis
                .time_series
                .into_iter()
                .map(TimeSlotDto::from)
                .collect(),
            top_senders: analysis
                .top_senders
                .into_iter()
                .map(SenderStatsDto::from)
                .collect(),
            processing_time_ms: processing_time,
            total_logs: analysis.total_transfers,
            total_volume: analysis.total_volume,
        };

        self.logger.info(&format!(
            "Successfully processed request: {} events in {}ms",
            response.total_logs, processing_time
        ));

        Ok(Json(response))
    }
}

/// Health check handler
pub async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "healthy",
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "service": "usdt-fetcher"
    }))
}

/// Convert handler to Axum function
pub async fn get_usdt_stats(
    axum::extract::State(state): axum::extract::State<Arc<VolumeHandler>>,
    Query(query): Query<VolumeQuery>,
) -> Result<Json<VolumeResponse>, ErrorResponse> {
    state.get_volume_stats(query).await
}
