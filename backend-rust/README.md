# Rust Backend - USDT Transfer Analytics

A Rust implementation of the Express.js backend for USDT transfer analytics across Ethereum and BSC chains.

## Features

- **Blockchain Integration**: Supports Ethereum and Binance Smart Chain
- **Transfer Analytics**: Fetch USDT transfers, time series data, and top senders
- **REST API**: Clean JSON endpoints with proper error handling
- **CORS Support**: Cross-origin requests enabled
- **Async Performance**: Built on Tokio for high concurrency

## API Endpoints

- `GET /` - Health check
- `GET /api/chains` - List supported chains
- `GET /api/transfers/:chainId` - Get transfer data for a chain
- `GET /api/timeseries/:chainId` - Get 30-minute aggregated volume data
- `GET /api/top-senders/:chainId` - Get top senders by volume

## Prerequisites

- Rust 1.70+ 
- Cargo (included with Rust)

## Installation & Running

```bash
# Navigate to the Rust backend directory
cd backend-rust

# Build the project
cargo build --release

# Run in development mode
cargo run

# Or run the release binary
./target/release/backend-rust
```

The server will start on `http://localhost:3001`

## Architecture

### Modules

- **`main.rs`**: Application entry point and HTTP routes
- **`models.rs`**: Data structures and API response types
- **`blockchain.rs`**: Blockchain client and data fetching
- **`services.rs`**: Business logic for analytics calculations

### Key Technologies

- **Axum**: Modern web framework built on Tokio
- **Ethers.rs**: Ethereum library for blockchain interactions
- **Serde**: JSON serialization/deserialization
- **Tower-HTTP**: CORS and middleware support
- **Tracing**: Structured logging

## Development

### Running Tests

```bash
cargo test
```

### Development Mode with Auto-reload

```bash
cargo install cargo-watch
cargo watch -x run
```

### Environment Variables

The application uses hardcoded Infura RPC URLs. For production, consider using environment variables:

```rust
// In blockchain.rs, replace hardcoded URLs with:
let ethereum_rpc = std::env::var("ETHEREUM_RPC_URL")
    .unwrap_or_else(|_| "https://mainnet.infura.io/v3/YOUR_KEY".to_string());
```

## Differences from Express Version

| Feature | Express.js | Rust |
|---------|------------|------|
| Runtime | Node.js | Tokio (native) |
| Web Framework | Express | Axum |
| Blockchain Client | Viem | Ethers.rs |
| Type Safety | TypeScript | Full compile-time safety |
| Performance | Single-threaded | Multi-threaded async |
| Memory | Garbage collected | Zero-cost abstractions |

## Sample Response

```json
{
  "data": [
    {
      "timestamp": 1640995200,
      "volume": "1234.56"
    }
  ]
}
```

## License

MIT License - same as original Express backend
