use crate::domain::ports::Logger;

/// Tracing-based logger implementation
pub struct TracingLogger;

impl TracingLogger {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TracingLogger {
    fn default() -> Self {
        Self::new()
    }
}

impl Logger for TracingLogger {
    fn info(&self, message: &str) {
        tracing::info!("{}", message);
    }

    fn warn(&self, message: &str) {
        tracing::warn!("{}", message);
    }

    fn error(&self, message: &str) {
        tracing::error!("{}", message);
    }

    fn debug(&self, message: &str) {
        tracing::debug!("{}", message);
    }
}

/// Simple metrics collector for monitoring
pub struct SimpleMetrics {
    // In a real implementation, this would connect to a metrics system
    // like Prometheus, DataDog, etc.
}

impl SimpleMetrics {
    pub fn new() -> Self {
        Self { }
    }
}

impl Default for SimpleMetrics {
    fn default() -> Self {
        Self { }
    }
}

impl crate::domain::ports::Metrics for SimpleMetrics {
    fn record_processing_time(&self, duration_ms: u64) {
        tracing::info!("Processing time: {}ms", duration_ms);
    }

    fn record_events_processed(&self, count: usize) {
        tracing::info!("Events processed: {}", count);
    }

    fn record_api_request(&self, endpoint: &str, chain: &str) {
        tracing::info!("API request: {} for chain {}", endpoint, chain);
    }
}
