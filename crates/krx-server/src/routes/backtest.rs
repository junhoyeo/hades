use axum::{
    extract::{Path, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::AppError, state::AppState, services::BacktestService};

#[derive(Debug, Clone, Deserialize)]
pub struct BacktestRequest {
    pub market: String,
    pub filter_preset: String,
    pub rotation: String,
    pub selection: String,
    pub entry: String,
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

async fn run_backtest(
    State(state): State<AppState>,
    Json(req): Json<BacktestRequest>,
) -> Result<Json<BacktestJobResponse>, AppError> {
    let job_id = Uuid::new_v4().to_string();
    
    let config_json = serde_json::json!({
        "market": req.market,
        "filter_preset": req.filter_preset,
        "rotation": req.rotation,
        "selection": req.selection,
        "entry": req.entry,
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
    
    tracing::info!("Created backtest job {} with params: market={}, filter={}, rotation={}, selection={}, entry={}",
        job_id, req.market, req.filter_preset, req.rotation, req.selection, req.entry);
    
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
}
