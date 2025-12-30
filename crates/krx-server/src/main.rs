//! KRX Backtest Server - REST API for Korean stock backtesting.
//!
//! Provides endpoints for strategy analysis, stock data, and custom backtests.
//!
//! # Running
//!
//! ```bash
//! cargo run -p krx-server
//! ```
//!
//! # Environment Variables
//!
//! | Variable | Default | Description |
//! |----------|---------|-------------|
//! | `DATA_DIR` | `./data/ohlcv` | Path to OHLCV parquet files |
//! | `API_PORT` | `3001` | Server port |
//! | `DATABASE_URL` | `./data/backtest.db` | SQLite database path |
//! | `FRONTEND_ORIGIN` | `http://localhost:3000` | CORS origin |
//! | `RUST_LOG` | `info` | Log level |

mod config;
mod db;
mod error;
mod routes;
mod services;
mod state;

use axum::{
    http::{header, Method},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

pub use config::Config;
pub use error::{AppError, AppResult};
pub use state::AppState;

/// Metadata structure from _sync_metadata.json
#[derive(Debug, Deserialize)]
struct SymbolMeta {
    name: String,
}

#[derive(Debug, Deserialize)]
struct SyncMetadata {
    symbols: HashMap<String, SymbolMeta>,
}

/// Loads stock symbol to name mapping from metadata file.
fn load_stock_names(data_dir: &std::path::Path) -> HashMap<String, String> {
    let metadata_path = data_dir.join("_sync_metadata.json");
    
    match fs::read_to_string(&metadata_path) {
        Ok(content) => match serde_json::from_str::<SyncMetadata>(&content) {
            Ok(metadata) => {
                let names: HashMap<String, String> = metadata
                    .symbols
                    .into_iter()
                    .map(|(k, v)| (k, v.name))
                    .collect();
                tracing::info!("Loaded {} stock names from metadata", names.len());
                names
            }
            Err(e) => {
                tracing::warn!("Failed to parse metadata JSON: {}", e);
                HashMap::new()
            }
        },
        Err(e) => {
            tracing::warn!("Failed to read metadata file {:?}: {}", metadata_path, e);
            HashMap::new()
        }
    }
}

/// Health check response.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(serde::Deserialize))]
struct HealthResponse {
    status: String,
    version: String,
    stock_count: usize,
}

/// Health check endpoint.
///
/// Returns server status and basic info.
///
/// # Example Response
///
/// ```json
/// {
///   "status": "ok",
///   "version": "0.1.0",
///   "stock_count": 2789
/// }
/// ```
async fn health_check(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        stock_count: state.stock_count(),
    })
}

/// Creates the main application router with all routes and middleware.
fn create_router(state: AppState, config: &Config) -> Router {
    // Parse CORS origins
    let cors = CorsLayer::new()
        .allow_origin(
            config
                .frontend_origin
                .parse::<header::HeaderValue>()
                .unwrap_or_else(|_| "http://localhost:3000".parse().unwrap()),
        )
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);

    Router::new()
        .route("/api/health", get(health_check))
        .merge(routes::create_router())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=debug".into()),
        )
        .init();

    // Load configuration
    let config = Config::from_env();
    tracing::info!("Starting KRX Server v{}", env!("CARGO_PKG_VERSION"));
    tracing::info!("Data directory: {:?}", config.data_dir);
    tracing::info!("Database: {}", config.database_url);
    tracing::info!("CORS origin: {}", config.frontend_origin);

    // Create database connection pool
    let pool = db::create_pool(&config.sqlite_url()).await?;
    
    // Run database migrations
    db::run_migrations(&pool).await?;

    // Load stock names from metadata
    let stock_names = load_stock_names(&config.data_dir);

    let data_provider = krx_data::ParquetDataProvider::new(&config.data_dir);

    // Create application state
    let state = AppState::new(pool, stock_names, data_provider);
    tracing::info!("Loaded {} stocks", state.stock_count());

    // Create router
    let app = create_router(state, &config);

    // Start server
    let addr: SocketAddr = config.bind_addr().parse()?;
    tracing::info!("Server listening on http://{}", addr);
    tracing::info!("Health check: http://{}/api/health", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    async fn create_test_app() -> Router {
        let pool = db::create_pool("sqlite::memory:").await.unwrap();
        db::run_migrations(&pool).await.unwrap();
        
        let mut names = HashMap::new();
        names.insert("005930".to_string(), "삼성전자".to_string());
        
        let data_provider = krx_data::ParquetDataProvider::new("./data/ohlcv");
        let state = AppState::new(pool, names, data_provider);
        let config = Config::default();
        create_router(state, &config)
    }

    #[tokio::test]
    async fn test_health_endpoint() {
        let app = create_test_app().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let health: HealthResponse = serde_json::from_slice(&body).unwrap();

        assert_eq!(health.status, "ok");
        assert_eq!(health.stock_count, 1);
    }

    #[tokio::test]
    async fn test_not_found() {
        let app = create_test_app().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/nonexistent")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn test_load_stock_names_nonexistent() {
        let names = load_stock_names(std::path::Path::new("/nonexistent/path"));
        assert!(names.is_empty());
    }

    #[tokio::test]
    async fn test_strategies_list_empty() {
        let app = create_test_app().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/strategies")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let strategies: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
        assert!(strategies.is_empty());
    }

    #[tokio::test]
    async fn test_strategies_list_with_filters() {
        let app = create_test_app().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/strategies?sort_by=total_return&sort_order=desc&market=kospi")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_strategies_get_not_found() {
        let app = create_test_app().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/strategies/nonexistent-id")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
