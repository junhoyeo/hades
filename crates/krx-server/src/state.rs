//! Application state shared across all handlers.
//!
//! Contains database pool, stock names cache, and WebSocket broadcast channel.

use krx_data::ParquetDataProvider;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};

/// Shared application state.
///
/// This struct is cloned for each request handler via Axum's `State` extractor.
/// All fields use `Arc` for cheap cloning.
#[derive(Clone)]
pub struct AppState {
    /// SQLite connection pool for backtest results storage.
    pub db: SqlitePool,

    /// Stock symbol to Korean name mapping.
    /// Loaded from `_sync_metadata.json` at startup.
    pub stock_names: Arc<HashMap<String, String>>,

    /// Broadcast channel for WebSocket progress updates.
    /// Each backtest job sends progress events through this channel.
    pub ws_sender: broadcast::Sender<WsMessage>,

    pub data_provider: Arc<RwLock<ParquetDataProvider>>,
}

/// WebSocket message for backtest progress updates.
#[derive(Debug, Clone)]
pub struct WsMessage {
    /// Job ID (UUID)
    pub job_id: String,

    /// Message type: "progress", "complete", "error"
    pub msg_type: String,

    /// JSON payload
    pub payload: String,
}

impl AppState {
    pub fn new(
        db: SqlitePool,
        stock_names: HashMap<String, String>,
        data_provider: ParquetDataProvider,
    ) -> Self {
        let (ws_sender, _) = broadcast::channel(256);

        Self {
            db,
            stock_names: Arc::new(stock_names),
            ws_sender,
            data_provider: Arc::new(RwLock::new(data_provider)),
        }
    }

    /// Returns the number of stocks in the cache.
    pub fn stock_count(&self) -> usize {
        self.stock_names.len()
    }

    /// Looks up a stock name by symbol.
    ///
    /// # Arguments
    ///
    /// * `symbol` - Stock symbol (e.g., "005930")
    ///
    /// # Returns
    ///
    /// The Korean stock name if found, or None.
    pub fn get_stock_name(&self, symbol: &str) -> Option<&String> {
        self.stock_names.get(symbol)
    }

    /// Broadcasts a progress message to all WebSocket subscribers.
    ///
    /// # Arguments
    ///
    /// * `job_id` - The backtest job ID
    /// * `progress` - Progress percentage (0-100)
    /// * `message` - Human-readable progress message
    pub fn broadcast_progress(&self, job_id: &str, progress: u8, message: &str) {
        let payload = serde_json::json!({
            "progress": progress,
            "message": message,
        })
        .to_string();

        let msg = WsMessage {
            job_id: job_id.to_string(),
            msg_type: "progress".to_string(),
            payload,
        };

        // Ignore error if no subscribers
        let _ = self.ws_sender.send(msg);
    }

    /// Broadcasts a completion message to all WebSocket subscribers.
    ///
    /// # Arguments
    ///
    /// * `job_id` - The backtest job ID
    /// * `result` - JSON-serializable result data
    pub fn broadcast_complete<T: serde::Serialize>(&self, job_id: &str, result: &T) {
        let payload = serde_json::to_string(result).unwrap_or_else(|_| "{}".to_string());

        let msg = WsMessage {
            job_id: job_id.to_string(),
            msg_type: "complete".to_string(),
            payload,
        };

        let _ = self.ws_sender.send(msg);
    }

    /// Broadcasts an error message to all WebSocket subscribers.
    ///
    /// # Arguments
    ///
    /// * `job_id` - The backtest job ID
    /// * `error` - Error message
    pub fn broadcast_error(&self, job_id: &str, error: &str) {
        let payload = serde_json::json!({
            "error": error,
        })
        .to_string();

        let msg = WsMessage {
            job_id: job_id.to_string(),
            msg_type: "error".to_string(),
            payload,
        };

        let _ = self.ws_sender.send(msg);
    }

    /// Subscribes to WebSocket messages.
    ///
    /// Returns a receiver that will receive all broadcast messages.
    pub fn subscribe(&self) -> broadcast::Receiver<WsMessage> {
        self.ws_sender.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn create_test_state() -> AppState {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mut names = HashMap::new();
        names.insert("005930".to_string(), "삼성전자".to_string());
        names.insert("000660".to_string(), "SK하이닉스".to_string());
        let data_provider = ParquetDataProvider::new("./data/ohlcv");
        AppState::new(db, names, data_provider)
    }

    #[tokio::test]
    async fn test_stock_count() {
        let state = create_test_state().await;
        assert_eq!(state.stock_count(), 2);
    }

    #[tokio::test]
    async fn test_get_stock_name() {
        let state = create_test_state().await;
        assert_eq!(
            state.get_stock_name("005930"),
            Some(&"삼성전자".to_string())
        );
        assert_eq!(state.get_stock_name("999999"), None);
    }

    #[tokio::test]
    async fn test_broadcast_progress() {
        let state = create_test_state().await;
        let mut rx = state.subscribe();

        state.broadcast_progress("test-job", 50, "Halfway done");

        let msg = rx.recv().await.unwrap();
        assert_eq!(msg.job_id, "test-job");
        assert_eq!(msg.msg_type, "progress");
        assert!(msg.payload.contains("50"));
    }

    #[tokio::test]
    async fn test_broadcast_complete() {
        let state = create_test_state().await;
        let mut rx = state.subscribe();

        #[derive(serde::Serialize)]
        struct Result {
            total_return: f64,
        }

        state.broadcast_complete("test-job", &Result { total_return: 0.15 });

        let msg = rx.recv().await.unwrap();
        assert_eq!(msg.job_id, "test-job");
        assert_eq!(msg.msg_type, "complete");
        assert!(msg.payload.contains("0.15"));
    }

    #[tokio::test]
    async fn test_broadcast_error() {
        let state = create_test_state().await;
        let mut rx = state.subscribe();

        state.broadcast_error("test-job", "Something went wrong");

        let msg = rx.recv().await.unwrap();
        assert_eq!(msg.job_id, "test-job");
        assert_eq!(msg.msg_type, "error");
        assert!(msg.payload.contains("Something went wrong"));
    }

    #[tokio::test]
    async fn test_broadcast_without_subscribers() {
        let state = create_test_state().await;
        // Should not panic even without subscribers
        state.broadcast_progress("test-job", 50, "Test");
    }
}
