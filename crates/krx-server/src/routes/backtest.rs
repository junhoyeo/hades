use axum::{
    extract::{Path, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::AppError, state::AppState, services::BacktestService};

// =============================================================================
// CUSTOM FILTER CONFIG
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomFilterConfig {
    /// Top N by market cap (e.g., 500 = top 500)
    #[serde(default)]
    pub market_cap_top_n: Option<u32>,

    /// Min 20-day avg trading value in 억원 (e.g., 10 = 10억원/day)
    #[serde(default)]
    pub min_avg_trading_value: Option<i64>,

    /// Min listing age in months (e.g., 13 = 13개월 이상)
    #[serde(default)]
    pub min_listing_months: Option<u32>,
}

// =============================================================================
// ENSEMBLE SELECTION CONFIG
// =============================================================================

/// Configuration for a single method in an ensemble.
///
/// Each method has a name, weight, and optional parameters.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnsembleMethodConfig {
    /// Method name: "momentum", "volume_breakout", "foreign_flow", "random"
    pub method: String,

    /// Weight for this method (0.0 to 1.0)
    /// Weights across all methods should sum to 1.0 (or will be auto-normalized)
    pub weight: f64,

    /// Optional parameters for the method (e.g., foreign_flow lookback_days, metric, top_n)
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

impl EnsembleMethodConfig {
    /// Create a new ensemble method configuration.
    pub fn new(method: impl Into<String>, weight: f64) -> Self {
        Self {
            method: method.into(),
            weight,
            params: None,
        }
    }

    /// Create with custom parameters.
    pub fn with_params(method: impl Into<String>, weight: f64, params: serde_json::Value) -> Self {
        Self {
            method: method.into(),
            weight,
            params: Some(params),
        }
    }
}

/// Selection configuration for backtest - either single method or ensemble.
///
/// # Examples
///
/// Single method (JSON):
/// ```json
/// {
///   "type": "single",
///   "method": "momentum"
/// }
/// ```
///
/// Ensemble method (JSON):
/// ```json
/// {
///   "type": "ensemble",
///   "methods": [
///     { "method": "momentum", "weight": 0.5 },
///     { "method": "volume_breakout", "weight": 0.3 },
///     { "method": "foreign_flow", "weight": 0.2, "params": { "lookback_days": 10 } }
///   ]
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SelectionConfig {
    /// Use a single selection method
    Single {
        /// Method name: "momentum", "volume_breakout", "foreign_flow", "random"
        method: String,
    },

    /// Use ensemble with multiple weighted methods
    Ensemble {
        /// List of methods with their weights
        methods: Vec<EnsembleMethodConfig>,
    },
}

impl Default for SelectionConfig {
    fn default() -> Self {
        SelectionConfig::Single {
            method: "momentum".to_string(),
        }
    }
}

impl SelectionConfig {
    /// Create a single method selection config.
    pub fn single(method: impl Into<String>) -> Self {
        SelectionConfig::Single {
            method: method.into(),
        }
    }

    /// Create an ensemble selection config.
    pub fn ensemble(methods: Vec<EnsembleMethodConfig>) -> Self {
        SelectionConfig::Ensemble { methods }
    }

    /// Normalize ensemble weights to sum to 1.0.
    ///
    /// For single selection, this is a no-op.
    /// For ensemble, divides each weight by the total sum.
    pub fn normalize(&mut self) {
        if let SelectionConfig::Ensemble { methods } = self {
            let total: f64 = methods.iter().map(|m| m.weight).sum();
            if total > 0.0 && (total - 1.0).abs() > 0.001 {
                for method in methods.iter_mut() {
                    method.weight /= total;
                }
            }
        }
    }

    /// Check if ensemble weights sum to approximately 1.0.
    ///
    /// Returns true for single selection or if ensemble weights sum to 1.0 (±1% tolerance).
    pub fn is_valid(&self) -> bool {
        match self {
            SelectionConfig::Single { method } => !method.is_empty(),
            SelectionConfig::Ensemble { methods } => {
                if methods.is_empty() {
                    return false;
                }
                // Check all weights are positive
                if methods.iter().any(|m| m.weight <= 0.0) {
                    return false;
                }
                // Check all method names are valid
                let valid_methods = ["momentum", "volume_breakout", "foreign_flow", "random"];
                if methods.iter().any(|m| !valid_methods.contains(&m.method.to_lowercase().as_str())) {
                    return false;
                }
                // Check weights sum to ~1.0
                let total: f64 = methods.iter().map(|m| m.weight).sum();
                (total - 1.0).abs() < 0.01 // Allow 1% tolerance
            }
        }
    }

    /// Get the method names involved in this selection config.
    pub fn method_names(&self) -> Vec<&str> {
        match self {
            SelectionConfig::Single { method } => vec![method.as_str()],
            SelectionConfig::Ensemble { methods } => {
                methods.iter().map(|m| m.method.as_str()).collect()
            }
        }
    }

    /// Check if this is an ensemble configuration.
    pub fn is_ensemble(&self) -> bool {
        matches!(self, SelectionConfig::Ensemble { .. })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct BacktestRequest {
    pub market: String,
    pub filter_preset: String,
    pub rotation: String,
    pub selection: String,
    pub entry: String,

    #[serde(default)]
    pub custom_filter: Option<CustomFilterConfig>,

    #[serde(default)]
    pub selection_config: Option<SelectionConfig>,
}

#[derive(Debug, Serialize)]
pub struct BacktestJobResponse {
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestProgress {
    pub job_id: String,
    pub status: String,
    pub progress: f64,
    pub message: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/backtest/run", post(run_backtest))
        .route("/api/backtest/status/:id", get(get_backtest_status))
        .route("/ws/backtest/:id", get(ws_handler))
}

/// Conversion factor: 1억원 = 100,000,000 KRW
const HUNDRED_MILLION_KRW: i64 = 100_000_000;

async fn run_backtest(
    State(state): State<AppState>,
    Json(mut req): Json<BacktestRequest>,
) -> Result<Json<BacktestJobResponse>, AppError> {
    let job_id = Uuid::new_v4().to_string();

    // Convert min_avg_trading_value from 억원 (frontend unit) to KRW (internal unit)
    // Frontend sends values like 10 (meaning 10억원/day = 1B KRW)
    // Backend filters expect raw KRW values (e.g., 1_000_000_000)
    if let Some(ref mut custom_filter) = req.custom_filter {
        if let Some(value_in_eok) = custom_filter.min_avg_trading_value {
            if value_in_eok < 0 {
                return Err(AppError::BadRequest(
                    "min_avg_trading_value cannot be negative".to_string()
                ));
            }
            custom_filter.min_avg_trading_value = Some(value_in_eok.saturating_mul(HUNDRED_MILLION_KRW));
        }
    }

    if let Some(ref mut selection_config) = req.selection_config {
        if !selection_config.is_valid() {
            selection_config.normalize();
            if !selection_config.is_valid() {
                return Err(AppError::BadRequest(
                    "Invalid selection_config: ensure methods are valid and weights are positive".to_string()
                ));
            }
        }
    }

    let config_json = serde_json::json!({
        "market": req.market,
        "filter_preset": req.filter_preset,
        "rotation": req.rotation,
        "selection": req.selection,
        "entry": req.entry,
        "custom_filter": req.custom_filter,
        "selection_config": req.selection_config,
    }).to_string();
    
    sqlx::query(
        r#"INSERT INTO backtest_jobs (id, status, config, market, filter_preset, rotation, selection, entry, progress) 
           VALUES (?, 'pending', ?, ?, ?, ?, ?, ?, 0)"#
    )
    .bind(&job_id)
    .bind(&config_json)
    .bind(&req.market)
    .bind(&req.filter_preset)
    .bind(&req.rotation)
    .bind(&req.selection)
    .bind(&req.entry)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to create backtest job: {}", e)))?;
    
    tracing::info!("Created backtest job {} with params: market={}, filter={}, rotation={}, selection={}, entry={}, custom_filter={:?}, selection_config={:?}",
        job_id, req.market, req.filter_preset, req.rotation, req.selection, req.entry, req.custom_filter, req.selection_config);
    
    let service = BacktestService::new(
        state.db.clone(),
        state.data_provider.clone(),
        state.stock_names.clone(),
        state.ws_sender.clone(),
    );
    
    let job_id_clone = job_id.clone();
    let req_clone = req.clone();
    
    tokio::spawn(async move {
        service.run_backtest(job_id_clone, req_clone).await;
    });
    
    Ok(Json(BacktestJobResponse { job_id }))
}

async fn get_backtest_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<BacktestProgress>, AppError> {
    let row = sqlx::query_as::<_, (String, String, f64)>(
        "SELECT id, status, progress FROM backtest_jobs WHERE id = ?"
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::Internal(format!("Database error: {}", e)))?
    .ok_or_else(|| AppError::NotFound(format!("Job {} not found", id)))?;
    
    Ok(Json(BacktestProgress {
        job_id: row.0,
        status: row.1,
        progress: row.2,
        message: None,
    }))
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state, id))
}

async fn handle_ws(mut socket: WebSocket, state: AppState, job_id: String) {
    let mut rx = state.subscribe();
    
    tracing::debug!("WebSocket connected for job {}", job_id);
    
    let init_msg = serde_json::json!({
        "type": "connected",
        "job_id": job_id,
    });
    if socket.send(Message::Text(init_msg.to_string().into())).await.is_err() {
        return;
    }
    
    while let Ok(msg) = rx.recv().await {
        if msg.job_id == job_id {
            let ws_msg = serde_json::json!({
                "type": msg.msg_type,
                "job_id": msg.job_id,
                "data": serde_json::from_str::<serde_json::Value>(&msg.payload).unwrap_or_default(),
            });
            
            if socket.send(Message::Text(ws_msg.to_string().into())).await.is_err() {
                tracing::debug!("WebSocket disconnected for job {}", job_id);
                break;
            }
            
            if msg.msg_type == "complete" || msg.msg_type == "error" {
                tracing::debug!("Job {} finished, closing WebSocket", job_id);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backtest_request_deserialization() {
        let json = r#"{
            "market": "kospi",
            "filter_preset": "conservative",
            "rotation": "monthly",
            "selection": "momentum",
            "entry": "day1"
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.market, "kospi");
        assert_eq!(req.filter_preset, "conservative");
        assert_eq!(req.rotation, "monthly");
        assert_eq!(req.selection, "momentum");
        assert_eq!(req.entry, "day1");
        assert!(req.custom_filter.is_none());
    }

    #[test]
    fn test_backtest_request_with_custom_filter() {
        let json = r#"{
            "market": "all",
            "filter_preset": "custom",
            "rotation": "monthly",
            "selection": "momentum",
            "entry": "day1",
            "custom_filter": {
                "market_cap_top_n": 500,
                "min_avg_trading_value": 10,
                "min_listing_months": 13
            }
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.filter_preset, "custom");
        
        let filter = req.custom_filter.unwrap();
        assert_eq!(filter.market_cap_top_n, Some(500));
        assert_eq!(filter.min_avg_trading_value, Some(10));
        assert_eq!(filter.min_listing_months, Some(13));
    }

    #[test]
    fn test_backtest_request_with_partial_custom_filter() {
        let json = r#"{
            "market": "kospi",
            "filter_preset": "custom",
            "rotation": "weekly",
            "selection": "volume_breakout",
            "entry": "gapdown",
            "custom_filter": {
                "market_cap_top_n": 200
            }
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        let filter = req.custom_filter.unwrap();
        assert_eq!(filter.market_cap_top_n, Some(200));
        assert!(filter.min_avg_trading_value.is_none());
        assert!(filter.min_listing_months.is_none());
    }

    #[test]
    fn test_custom_filter_config_serialization() {
        let filter = CustomFilterConfig {
            market_cap_top_n: Some(500),
            min_avg_trading_value: Some(10),
            min_listing_months: Some(13),
        };
        
        let json = serde_json::to_string(&filter).unwrap();
        assert!(json.contains("500"));
        assert!(json.contains("market_cap_top_n"));
    }

    #[test]
    fn test_backtest_job_response_serialization() {
        let resp = BacktestJobResponse {
            job_id: "test-123".to_string(),
        };
        
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("test-123"));
    }

    #[test]
    fn test_backtest_progress_serialization() {
        let progress = BacktestProgress {
            job_id: "test-123".to_string(),
            status: "running".to_string(),
            progress: 0.5,
            message: Some("Halfway done".to_string()),
        };
        
        let json = serde_json::to_string(&progress).unwrap();
        assert!(json.contains("test-123"));
        assert!(json.contains("running"));
        assert!(json.contains("0.5"));
        assert!(json.contains("Halfway done"));
    }

    #[test]
    fn test_backtest_progress_without_message() {
        let progress = BacktestProgress {
            job_id: "test-456".to_string(),
            status: "completed".to_string(),
            progress: 1.0,
            message: None,
        };
        
        let json = serde_json::to_string(&progress).unwrap();
        assert!(json.contains("test-456"));
        assert!(json.contains("completed"));
    }

    #[test]
    fn test_selection_config_single_serialization() {
        let config = SelectionConfig::Single {
            method: "momentum".to_string(),
        };
        
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"type\":\"single\""));
        assert!(json.contains("\"method\":\"momentum\""));
    }

    #[test]
    fn test_selection_config_single_deserialization() {
        let json = r#"{"type": "single", "method": "volume_breakout"}"#;
        let config: SelectionConfig = serde_json::from_str(json).unwrap();
        
        match config {
            SelectionConfig::Single { method } => assert_eq!(method, "volume_breakout"),
            _ => panic!("Expected Single variant"),
        }
    }

    #[test]
    fn test_selection_config_ensemble_serialization() {
        let config = SelectionConfig::Ensemble {
            methods: vec![
                EnsembleMethodConfig::new("momentum", 0.6),
                EnsembleMethodConfig::new("volume_breakout", 0.4),
            ],
        };
        
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"type\":\"ensemble\""));
        assert!(json.contains("\"methods\""));
        assert!(json.contains("momentum"));
        assert!(json.contains("0.6"));
    }

    #[test]
    fn test_selection_config_ensemble_deserialization() {
        let json = r#"{
            "type": "ensemble",
            "methods": [
                {"method": "momentum", "weight": 0.5},
                {"method": "volume_breakout", "weight": 0.3},
                {"method": "foreign_flow", "weight": 0.2, "params": {"lookback_days": 10}}
            ]
        }"#;
        
        let config: SelectionConfig = serde_json::from_str(json).unwrap();
        
        match config {
            SelectionConfig::Ensemble { methods } => {
                assert_eq!(methods.len(), 3);
                assert_eq!(methods[0].method, "momentum");
                assert!((methods[0].weight - 0.5).abs() < 0.001);
                assert_eq!(methods[1].method, "volume_breakout");
                assert!((methods[1].weight - 0.3).abs() < 0.001);
                assert_eq!(methods[2].method, "foreign_flow");
                assert!(methods[2].params.is_some());
            }
            _ => panic!("Expected Ensemble variant"),
        }
    }

    #[test]
    fn test_selection_config_default() {
        let config = SelectionConfig::default();
        match config {
            SelectionConfig::Single { method } => assert_eq!(method, "momentum"),
            _ => panic!("Expected Single variant"),
        }
    }

    #[test]
    fn test_selection_config_normalize_weights() {
        let mut config = SelectionConfig::Ensemble {
            methods: vec![
                EnsembleMethodConfig::new("momentum", 3.0),
                EnsembleMethodConfig::new("volume_breakout", 2.0),
            ],
        };
        
        config.normalize();
        
        if let SelectionConfig::Ensemble { methods } = config {
            assert!((methods[0].weight - 0.6).abs() < 0.001);
            assert!((methods[1].weight - 0.4).abs() < 0.001);
        }
    }

    #[test]
    fn test_selection_config_normalize_already_normalized() {
        let mut config = SelectionConfig::Ensemble {
            methods: vec![
                EnsembleMethodConfig::new("momentum", 0.7),
                EnsembleMethodConfig::new("volume_breakout", 0.3),
            ],
        };
        
        config.normalize();
        
        if let SelectionConfig::Ensemble { methods } = config {
            assert!((methods[0].weight - 0.7).abs() < 0.001);
            assert!((methods[1].weight - 0.3).abs() < 0.001);
        }
    }

    #[test]
    fn test_selection_config_is_valid_single() {
        let config = SelectionConfig::Single {
            method: "momentum".to_string(),
        };
        assert!(config.is_valid());
        
        let empty = SelectionConfig::Single {
            method: "".to_string(),
        };
        assert!(!empty.is_valid());
    }

    #[test]
    fn test_selection_config_is_valid_ensemble() {
        let valid = SelectionConfig::Ensemble {
            methods: vec![
                EnsembleMethodConfig::new("momentum", 0.6),
                EnsembleMethodConfig::new("volume_breakout", 0.4),
            ],
        };
        assert!(valid.is_valid());
        
        let empty_methods = SelectionConfig::Ensemble { methods: vec![] };
        assert!(!empty_methods.is_valid());
        
        let negative_weight = SelectionConfig::Ensemble {
            methods: vec![EnsembleMethodConfig::new("momentum", -0.5)],
        };
        assert!(!negative_weight.is_valid());
        
        let invalid_method = SelectionConfig::Ensemble {
            methods: vec![EnsembleMethodConfig::new("invalid_method", 1.0)],
        };
        assert!(!invalid_method.is_valid());
    }

    #[test]
    fn test_selection_config_is_valid_weights_not_summing() {
        let config = SelectionConfig::Ensemble {
            methods: vec![
                EnsembleMethodConfig::new("momentum", 0.3),
                EnsembleMethodConfig::new("volume_breakout", 0.3),
            ],
        };
        assert!(!config.is_valid());
    }

    #[test]
    fn test_selection_config_method_names() {
        let single = SelectionConfig::single("momentum");
        assert_eq!(single.method_names(), vec!["momentum"]);
        
        let ensemble = SelectionConfig::ensemble(vec![
            EnsembleMethodConfig::new("momentum", 0.5),
            EnsembleMethodConfig::new("foreign_flow", 0.5),
        ]);
        assert_eq!(ensemble.method_names(), vec!["momentum", "foreign_flow"]);
    }

    #[test]
    fn test_selection_config_is_ensemble() {
        let single = SelectionConfig::single("momentum");
        assert!(!single.is_ensemble());
        
        let ensemble = SelectionConfig::ensemble(vec![
            EnsembleMethodConfig::new("momentum", 1.0),
        ]);
        assert!(ensemble.is_ensemble());
    }

    #[test]
    fn test_ensemble_method_config_with_params() {
        let params = serde_json::json!({
            "lookback_days": 10,
            "metric": "net_buy_value",
            "top_n": 20
        });
        
        let config = EnsembleMethodConfig::with_params("foreign_flow", 0.5, params.clone());
        assert_eq!(config.method, "foreign_flow");
        assert!((config.weight - 0.5).abs() < 0.001);
        assert_eq!(config.params, Some(params));
    }

    #[test]
    fn test_backtest_request_with_selection_config_single() {
        let json = r#"{
            "market": "kospi",
            "filter_preset": "moderate",
            "rotation": "monthly",
            "selection": "momentum",
            "entry": "day1",
            "selection_config": {
                "type": "single",
                "method": "volume_breakout"
            }
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        assert!(req.selection_config.is_some());
        
        let config = req.selection_config.unwrap();
        match config {
            SelectionConfig::Single { method } => assert_eq!(method, "volume_breakout"),
            _ => panic!("Expected Single variant"),
        }
    }

    #[test]
    fn test_backtest_request_with_selection_config_ensemble() {
        let json = r#"{
            "market": "all",
            "filter_preset": "aggressive",
            "rotation": "weekly",
            "selection": "momentum",
            "entry": "gapdown",
            "selection_config": {
                "type": "ensemble",
                "methods": [
                    {"method": "momentum", "weight": 0.5},
                    {"method": "volume_breakout", "weight": 0.3},
                    {"method": "random", "weight": 0.2}
                ]
            }
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        assert!(req.selection_config.is_some());
        
        let config = req.selection_config.unwrap();
        assert!(config.is_valid());
        assert!(config.is_ensemble());
        assert_eq!(config.method_names(), vec!["momentum", "volume_breakout", "random"]);
    }

    #[test]
    fn test_backtest_request_backward_compatible_no_selection_config() {
        let json = r#"{
            "market": "kospi",
            "filter_preset": "conservative",
            "rotation": "monthly",
            "selection": "momentum",
            "entry": "day1"
        }"#;
        
        let req: BacktestRequest = serde_json::from_str(json).unwrap();
        assert!(req.selection_config.is_none());
        assert_eq!(req.selection, "momentum");
    }

    #[test]
    fn test_trading_value_unit_conversion_constant() {
        assert_eq!(HUNDRED_MILLION_KRW, 100_000_000);
        
        let ten_eok = 10_i64;
        let expected_krw = 1_000_000_000_i64;
        assert_eq!(ten_eok * HUNDRED_MILLION_KRW, expected_krw);
        
        let fifty_eok = 50_i64;
        let expected_krw_50 = 5_000_000_000_i64;
        assert_eq!(fifty_eok * HUNDRED_MILLION_KRW, expected_krw_50);
    }

    #[test]
    fn test_custom_filter_min_trading_value_in_eok_units() {
        let mut filter = CustomFilterConfig {
            market_cap_top_n: Some(500),
            min_avg_trading_value: Some(10),
            min_listing_months: Some(13),
        };
        
        assert_eq!(filter.min_avg_trading_value, Some(10));
        
        if let Some(value_in_eok) = filter.min_avg_trading_value {
            filter.min_avg_trading_value = Some(value_in_eok * HUNDRED_MILLION_KRW);
        }
        
        assert_eq!(filter.min_avg_trading_value, Some(1_000_000_000));
    }
}
