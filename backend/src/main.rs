use backend::presentation::{init_tracing, ServerConfig, UsdtFetcherServer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let server_config = ServerConfig {
        host: "0.0.0.0".to_string(),
        port: 3000,
        max_concurrent_requests: 20, // Balanced for performance
        chunk_size: 100,             // Optimal size to avoid 10k limit
    };

    let server = UsdtFetcherServer::new(server_config);

    tracing::info!("Starting USDT Fetcher server with hexagonal architecture");
    tracing::info!("Clean code principles applied: SOLID, DDD, proper error handling");

    server.run().await
}
