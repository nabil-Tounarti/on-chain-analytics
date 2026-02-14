use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
    routing::get,
    Router,
};
use std::collections::HashMap;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tracing::info;

mod blockchain;
mod models;
mod services;

use blockchain::BlockchainClient;
use models::*;
use services::AnalyticsService;

#[derive(Clone)]
struct AppState {
    analytics_service: Arc<AnalyticsService>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let blockchain_client = BlockchainClient::new().await?;
    let analytics_service = Arc::new(AnalyticsService::new(blockchain_client));

    let state = AppState { analytics_service };

    let app = Router::new()
        .route("/", get(health_check))
        .route("/api/chains", get(get_chains))
        .route("/api/transfers/:chain_id", get(get_transfers))
        .route("/api/timeseries/:chain_id", get(get_timeseries))
        .route("/api/top-senders/:chain_id", get(get_top_senders))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(":::3001").await?;
    info!("Server running on http://localhost:3001");

    axum::serve(listener, app).await?;
    Ok(())
}

async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "Server is running"}))
}

async fn get_chains() -> Json<ChainsResponse> {
    let chains = vec!["ethereum".to_string(), "bsc".to_string()];
    let mut chain_info = HashMap::new();
    
    chain_info.insert(
        "ethereum".to_string(),
        ChainInfo {
            name: "Ethereum".to_string(),
            usdt_address: "0xdac17f958d2ee523a2206206994597c13d831ec7".to_string(),
        },
    );
    
    chain_info.insert(
        "bsc".to_string(),
        ChainInfo {
            name: "Binance Smart Chain".to_string(),
            usdt_address: "0x55d398326f99059ff775485246999027b3197955".to_string(),
        },
    );

    Json(ChainsResponse { chains, chain_info })
}

async fn get_transfers(
    Path(chain_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<TransfersResponse>, AppError> {
    let transfers = state.analytics_service.get_transfers(&chain_id).await?;
    Ok(Json(TransfersResponse { transfers }))
}

async fn get_timeseries(
    Path(chain_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<TimeSeriesResponse>, AppError> {
    let data = state.analytics_service.get_timeseries_data(&chain_id).await?;
    Ok(Json(TimeSeriesResponse { data }))
}

async fn get_top_senders(
    Path(chain_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<TopSendersResponse>, AppError> {
    let data = state.analytics_service.get_top_senders(&chain_id).await?;
    Ok(Json(TopSendersResponse { data }))
}

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    InternalError(anyhow::Error),
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        AppError::InternalError(err)
    }
}

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, error_message) = match self {
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::InternalError(err) => {
                tracing::error!("Internal error: {:?}", err);
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error".to_string())
            }
        };

        let body = Json(serde_json::json!({ "error": error_message }));
        (status, body).into_response()
    }
}
