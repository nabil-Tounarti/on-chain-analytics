# USDT Fetcher - Hexagonal Architecture Implementation

## Overview

This implementation follows **hexagonal architecture** (also known as ports and adapters pattern) with clean code principles, proper error handling, and maintainability in mind.

## Architecture Layers

### 🏛️ Domain Layer (`src/domain/`)
**Core business logic and entities - completely independent of external concerns**

- **`entities.rs`**: Core domain models
  - `Chain`: Represents blockchain networks (Ethereum, BSC)
  - `TimeRange`: Validated time ranges for queries
  - `TransferEvent`: USDT transfer events with validation
  - `VolumeAnalysis`: Complete analysis results
  - `AnalysisConfig`: Configuration for analysis parameters
  - `DomainError`: Domain-specific error types

- **`ports.rs`**: Abstract interfaces for external dependencies
  - `BlockchainRepository`: Abstract blockchain data access
  - `VolumeAnalysisService`: Business logic interface
  - `ConfigurationRepository`: Configuration management
  - `Logger`: Logging abstraction
  - `Metrics`: Monitoring abstraction

### 🎯 Application Layer (`src/application/`)
**Use cases and business logic orchestration**

- **`services.rs`**: Business logic implementation
  - `VolumeAggregationService`: Parallel aggregation of transfer events
  - `VolumeAnalysisOrchestrator`: Complete workflow orchestration

### 🔧 Infrastructure Layer (`src/infrastructure/`)
**External adapters and technical implementations**

- **`blockchain.rs`**: Alloy-based blockchain repository
  - `AlloyBlockchainRepository`: Concrete blockchain implementation
  - Streaming log fetching with controlled concurrency
  - Timestamp interpolation for performance
  - Binary search for block-to-timestamp mapping

- **`config.rs`**: Configuration management
  - `FileConfigurationRepository`: Chain configurations
  - Token addresses and RPC URLs
  - Performance settings

- **`logging.rs`**: Logging and metrics
  - `TracingLogger`: Structured logging implementation
  - `SimpleMetrics`: Basic metrics collection

### 🌐 Presentation Layer (`src/presentation/`)
**HTTP API and web server**

- **`handlers.rs`**: HTTP request handlers
  - `VolumeHandler`: Volume analysis endpoint
  - Proper DTOs for request/response
  - Error handling and validation

- **`server.rs`**: Web server setup
  - `UsdtFetcherServer`: Axum-based HTTP server
  - Dependency injection container
  - CORS configuration

## Key Improvements

### 🧹 Clean Code Principles

1. **Single Responsibility**: Each class has one reason to change
2. **Open/Closed**: Open for extension, closed for modification
3. **Liskov Substitution**: Interfaces can be substituted seamlessly
4. **Interface Segregation**: Small, focused interfaces
5. **Dependency Inversion**: Depend on abstractions, not concretions

### 🛡️ Error Handling

- **Domain-specific errors**: `DomainError` enum with detailed error types
- **Proper error propagation**: Using `Result` types throughout
- **Structured error responses**: Consistent API error format
- **Error context**: Meaningful error messages with context

### 📊 Logging & Monitoring

- **Structured logging**: Using `tracing` for contextual logs
- **Performance metrics**: Processing time and event counts
- **Dependency injection**: Logger and metrics are injectable
- **Log levels**: Appropriate use of info, warn, error, debug

### ⚡ Performance Optimizations

- **Conservative concurrency**: 10 concurrent requests (vs 50) to avoid rate limits
- **Streaming processing**: Async channels for log processing
- **Parallel aggregation**: Rayon for CPU-intensive operations
- **Timestamp interpolation**: 6 samples instead of full range

### 🔒 Maintainability

- **Clear separation of concerns**: Each layer has distinct responsibilities
- **Testable design**: All dependencies are abstracted
- **Configuration externalization**: Chain settings in configuration layer
- **Documentation**: Comprehensive inline documentation

## API Endpoints

### `GET /api/stats`
Query parameters:
- `start_time`: Unix timestamp (required)
- `end_time`: Unix timestamp (required)  
- `chain`: "ethereum" or "bsc" (required)
- `interval`: Time interval in seconds (default: 1800)
- `percentile`: Percentile threshold (default: 0.9)

Response:
```json
{
  "time_series": [
    {"timestamp": 1763337600, "volume": 1234567.89}
  ],
  "top_senders": [
    {"address": "0x...", "volume": 123456.78, "percentage": 45.2}
  ],
  "processing_time_ms": 1234,
  "total_logs": 137351,
  "total_volume": 1234567.89
}
```

### `GET /health`
Health check endpoint returning service status.

## Configuration

The application uses conservative defaults for production:
- **Max concurrent requests**: 10 (to avoid rate limits)
- **Block chunk size**: 300 blocks
- **Default interval**: 30 minutes (1800 seconds)
- **Default percentile**: 90th percentile (0.9)

## Running the Application

```bash
# Development
cargo run

# Production
cargo run --release

# With custom log level
RUST_LOG=debug cargo run --release
```

## Testing the Architecture

The hexagonal architecture makes testing straightforward:

1. **Unit tests**: Test domain entities and business logic
2. **Integration tests**: Test service orchestration with mock repositories
3. **End-to-end tests**: Test complete HTTP workflows
4. **Mock implementations**: All ports can be easily mocked

## Benefits Over Original Implementation

1. **Maintainability**: Clear separation makes code easier to understand and modify
2. **Testability**: All dependencies can be mocked for isolated testing
3. **Flexibility**: Easy to swap implementations (e.g., different blockchain providers)
4. **Error handling**: Comprehensive error types and proper propagation
5. **Performance**: Optimized concurrency settings to avoid rate limits
6. **Monitoring**: Built-in logging and metrics collection
7. **Documentation**: Self-documenting code with clear interfaces

## Future Enhancements

The architecture enables easy addition of:
- Multiple blockchain providers
- Database caching layer
- Advanced metrics (Prometheus, DataDog)
- Configuration from environment variables
- Circuit breakers and retry logic
- Event streaming for real-time updates
