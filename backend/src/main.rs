use usdt_fetcher::presentation::{init_tracing, ServerConfig, UsdtFetcherServer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing for structured logging
    init_tracing();

    // Configure server with optimized settings for performance
    let server_config = ServerConfig {
        host: "0.0.0.0".to_string(),
        port: 3000,
        max_concurrent_requests: 20, // Balanced for performance
        chunk_size: 100,             // Optimal size to avoid 10k limit
    };

    // Create and run the server
    let server = UsdtFetcherServer::new(server_config);

    tracing::info!("Starting USDT Fetcher server with hexagonal architecture");
    tracing::info!("Clean code principles applied: SOLID, DDD, proper error handling");

    server.run().await
}
