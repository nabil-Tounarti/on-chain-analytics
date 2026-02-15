use axum::{Router, http::Method, routing::get};
use std::sync::Arc;
use tower_http::cors::{CorsLayer, Any};

use crate::application::{VolumeAnalysisOrchestrator, VolumeAggregationService};
use crate::domain::ports::{Logger, ConfigurationRepository};
use crate::infrastructure::{AlloyBlockchainRepository, FileConfigurationRepository, TracingLogger, SimpleMetrics};
use crate::presentation::handlers::{VolumeHandler, get_usdt_stats, health_check};

/// Application server configuration
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub max_concurrent_requests: usize,
    pub chunk_size: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 3000,
            max_concurrent_requests: 10, // Conservative default
            chunk_size: 300,
        }
    }
}

/// HTTP server for the USDT fetcher application
pub struct UsdtFetcherServer {
    config: ServerConfig,
}

impl UsdtFetcherServer {
    pub fn new(config: ServerConfig) -> Self {
        Self { config }
    }

    /// Build the application with all dependencies
    pub async fn build_app(&self) -> Result<Router, Box<dyn std::error::Error>> {
        // Initialize logging
        let logger = Arc::new(TracingLogger::new());
        let metrics = Arc::new(SimpleMetrics::new());

        // Initialize configuration
        let config_repo = Arc::new(
            FileConfigurationRepository::with_performance_settings(
                self.config.max_concurrent_requests,
                self.config.chunk_size,
            )
        );

        // Initialize blockchain repository
        let mut rpc_urls = std::collections::HashMap::new();
        rpc_urls.insert(
            crate::domain::entities::Chain::Ethereum,
            config_repo.get_rpc_url(crate::domain::entities::Chain::Ethereum)?,
        );
        rpc_urls.insert(
            crate::domain::entities::Chain::Bsc,
            config_repo.get_rpc_url(crate::domain::entities::Chain::Bsc)?,
        );

        let blockchain_repo = Arc::new(AlloyBlockchainRepository::new(
            rpc_urls,
            logger.clone(),
            self.config.max_concurrent_requests,
            self.config.chunk_size,
        )?);

        // Initialize services
        let aggregation_service = Arc::new(VolumeAggregationService::new(
            logger.clone(),
            metrics.clone(),
        ));

        let orchestrator = Arc::new(VolumeAnalysisOrchestrator::new(
            blockchain_repo,
            config_repo,
            aggregation_service,
            logger.clone(),
            metrics,
        ));

        // Initialize handlers
        let volume_handler = Arc::new(VolumeHandler::new(orchestrator, logger));

        // Build router
        let app = Router::new()
            .route("/api/stats", get(get_usdt_stats))
            .route("/health", get(health_check))
            .with_state(volume_handler)
            .layer(
                CorsLayer::new()
                    .allow_origin(Any)
                    .allow_methods([Method::GET])
                    .allow_headers(Any),
            );

        Ok(app)
    }

    /// Start the server
    pub async fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        let app = self.build_app().await?;

        let addr = format!("{}:{}", self.config.host, self.config.port);
        let listener = tokio::net::TcpListener::bind(&addr).await?;

        println!("🚀 Server running on http://{}", addr);
        println!("📊 Available endpoints:");
        println!("  GET /api/stats - USDT volume analysis");
        println!("  GET /health - Health check");
        println!("⚡ Performance settings: {} concurrent requests, {} block chunks",
            self.config.max_concurrent_requests, self.config.chunk_size);

        axum::serve(listener, app).await?;

        Ok(())
    }
}

/// Initialize tracing subscriber for logging
pub fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .init();
}
