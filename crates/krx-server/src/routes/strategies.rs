//! Strategy endpoints for listing and viewing backtest results.

use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use crate::{error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct StrategyResult {
    pub id: String,
    pub filter_preset: String,
    #[sqlx(rename = "rotation_period")]
    pub rotation: String,
    #[sqlx(rename = "selection_method")]
    pub selection: String,
    #[sqlx(rename = "entry_method")]
    pub entry: String,
    #[sqlx(rename = "market_filter")]
    pub market: String,
    pub total_return: f64,
    #[sqlx(default)]
    pub final_value: Option<i64>,
    pub num_trades: i32,
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    #[sqlx(rename = "max_win")]
    pub best_trade: f64,
    #[sqlx(rename = "max_loss")]
    pub worst_trade: f64,
    // Advanced configuration stored as JSON
    #[sqlx(default)]
    custom_filter_json: Option<String>,
    #[sqlx(default)]
    selection_config_json: Option<String>,
}

/// For JSON serialization - includes parsed config objects
#[derive(Debug, Clone, Serialize)]
pub struct StrategyResultResponse {
    pub id: String,
    pub filter_preset: String,
    pub rotation: String,
    pub selection: String,
    pub entry: String,
    pub market: String,
    pub total_return: f64,
    pub final_value: Option<i64>,
    pub num_trades: i32,
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub best_trade: f64,
    pub worst_trade: f64,
    pub custom_filter: Option<serde_json::Value>,
    pub selection_config: Option<serde_json::Value>,
}

impl From<StrategyResult> for StrategyResultResponse {
    fn from(r: StrategyResult) -> Self {
        Self {
            id: r.id,
            filter_preset: r.filter_preset,
            rotation: r.rotation,
            selection: r.selection,
            entry: r.entry,
            market: r.market,
            total_return: r.total_return,
            final_value: r.final_value,
            num_trades: r.num_trades,
            win_rate: r.win_rate,
            avg_win: r.avg_win,
            avg_loss: r.avg_loss,
            best_trade: r.best_trade,
            worst_trade: r.worst_trade,
            custom_filter: r.custom_filter_json.and_then(|s| serde_json::from_str(&s).ok()),
            selection_config: r.selection_config_json.and_then(|s| serde_json::from_str(&s).ok()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct TradeLog {
    #[sqlx(default)]
    pub period_label: Option<String>,
    pub symbol: String,
    #[sqlx(default)]
    pub stock_name: Option<String>,
    #[sqlx(default)]
    pub signal: Option<f64>,
    pub entry_date: i32,
    #[sqlx(rename = "entry_price")]
    pub entry_price: f64,
    pub exit_date: i32,
    #[sqlx(rename = "exit_price")]
    pub exit_price: f64,
    pub shares: i64,
    #[sqlx(rename = "pnl_pct")]
    pub return_pct: f64,
}

#[derive(Debug, Deserialize)]
pub struct StrategiesQuery {
    pub sort_by: Option<String>,
    pub sort_order: Option<String>,
    pub market: Option<String>,
    pub filter_preset: Option<String>,
    pub rotation: Option<String>,
    pub selection: Option<String>,
    pub entry: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StrategyDetail {
    pub result: StrategyResultResponse,
    pub trades: Vec<TradeLog>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/strategies", get(list_strategies))
        .route("/api/strategies/:id", get(get_strategy))
}

async fn list_strategies(
    State(state): State<AppState>,
    Query(query): Query<StrategiesQuery>,
) -> Result<Json<Vec<StrategyResultResponse>>, AppError> {
    let pool = &state.db;
    
    let valid_sort_fields = [
        "total_return", "win_rate", "avg_win", "avg_loss", 
        "max_win", "max_loss", "num_trades"
    ];
    
    let sort_col = match query.sort_by.as_deref() {
        Some("best_trade") => "max_win",
        Some("worst_trade") => "max_loss",
        Some(col) if valid_sort_fields.contains(&col) => col,
        _ => "total_return",
    };
    
    let sort_ord = match query.sort_order.as_deref() {
        Some("asc") => "ASC",
        _ => "DESC",
    };
    
    let mut conditions = Vec::new();
    let mut params: Vec<String> = Vec::new();
    
    if let Some(market) = &query.market {
        if market != "all" {
            conditions.push("UPPER(market_filter) = UPPER(?)");
            params.push(market.clone());
        }
    }
    if let Some(fp) = &query.filter_preset {
        conditions.push("filter_preset = ?");
        params.push(fp.clone());
    }
    if let Some(rot) = &query.rotation {
        conditions.push("rotation_period = ?");
        params.push(rot.clone());
    }
    if let Some(sel) = &query.selection {
        conditions.push("selection_method = ?");
        params.push(sel.clone());
    }
    if let Some(ent) = &query.entry {
        conditions.push("entry_method = ?");
        params.push(ent.clone());
    }
    
    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };
    
    let sql = format!(
        r#"SELECT 
            id,
            filter_preset,
            rotation_period,
            selection_method,
            entry_method,
            market_filter,
            total_return,
            final_value,
            num_trades,
            win_rate,
            avg_win,
            avg_loss,
            max_win,
            max_loss,
            custom_filter AS custom_filter_json,
            selection_config AS selection_config_json
        FROM backtest_results{}
        ORDER BY {} {}"#,
        where_clause, sort_col, sort_ord
    );
    
    let mut sqlx_query = sqlx::query_as::<_, StrategyResult>(&sql);
    for param in params {
        sqlx_query = sqlx_query.bind(param);
    }
    
    let results: Vec<StrategyResult> = sqlx_query
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Database error: {}", e)))?;
    
    Ok(Json(results.into_iter().map(Into::into).collect()))
}

async fn get_strategy(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StrategyDetail>, AppError> {
    let pool = &state.db;
    
    let result = sqlx::query_as::<_, StrategyResult>(
        r#"SELECT 
            id,
            filter_preset,
            rotation_period,
            selection_method,
            entry_method,
            market_filter,
            total_return,
            final_value,
            num_trades,
            win_rate,
            avg_win,
            avg_loss,
            max_win,
            max_loss,
            custom_filter AS custom_filter_json,
            selection_config AS selection_config_json
        FROM backtest_results 
        WHERE id = ? OR job_id = ?"#
    )
    .bind(&id)
    .bind(&id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Database error: {}", e)))?
    .ok_or_else(|| AppError::NotFound(format!("Strategy {} not found", id)))?;
    
    let trades = sqlx::query_as::<_, TradeLog>(
        r#"SELECT 
            period_label,
            symbol,
            stock_name,
            signal,
            entry_date,
            entry_price,
            exit_date,
            exit_price,
            shares,
            pnl_pct
        FROM trade_logs 
        WHERE result_id = ? 
        ORDER BY entry_date"#
    )
    .bind(&result.id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Database error: {}", e)))?;
    
    Ok(Json(StrategyDetail { result: result.into(), trades }))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_strategy_result_serialization() {
        let result = StrategyResult {
            id: "test-123".to_string(),
            filter_preset: "momentum".to_string(),
            rotation: "monthly".to_string(),
            selection: "top_10".to_string(),
            entry: "market_open".to_string(),
            market: "kospi".to_string(),
            total_return: 0.25,
            final_value: Some(125_000_000),
            num_trades: 48,
            win_rate: 0.65,
            avg_win: 0.08,
            avg_loss: -0.04,
            best_trade: 0.35,
            worst_trade: -0.15,
            custom_filter_json: None,
            selection_config_json: None,
        };
        
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test-123"));
        assert!(json.contains("momentum"));
        assert!(json.contains("0.25"));
    }
    
    #[test]
    fn test_trade_log_serialization() {
        let trade = TradeLog {
            period_label: Some("2024-01".to_string()),
            symbol: "005930".to_string(),
            stock_name: Some("삼성전자".to_string()),
            signal: Some(0.95),
            entry_date: 20240102,
            entry_price: 70000.0,
            exit_date: 20240131,
            exit_price: 75000.0,
            shares: 100,
            return_pct: 0.0714,
        };
        
        let json = serde_json::to_string(&trade).unwrap();
        assert!(json.contains("005930"));
        assert!(json.contains("삼성전자"));
        assert!(json.contains("20240102"));
    }
    
    #[test]
    fn test_strategies_query_defaults() {
        let query: StrategiesQuery = serde_json::from_str("{}").unwrap();
        assert!(query.sort_by.is_none());
        assert!(query.sort_order.is_none());
        assert!(query.market.is_none());
    }
    
    #[test]
    fn test_strategies_query_with_params() {
        let query: StrategiesQuery = serde_json::from_str(
            r#"{"sort_by": "win_rate", "sort_order": "desc", "market": "kospi"}"#
        ).unwrap();
        assert_eq!(query.sort_by, Some("win_rate".to_string()));
        assert_eq!(query.sort_order, Some("desc".to_string()));
        assert_eq!(query.market, Some("kospi".to_string()));
    }
    
    #[test]
    fn test_strategy_detail_serialization() {
        let result = StrategyResult {
            id: "test-123".to_string(),
            filter_preset: "momentum".to_string(),
            rotation: "monthly".to_string(),
            selection: "top_10".to_string(),
            entry: "market_open".to_string(),
            market: "kospi".to_string(),
            total_return: 0.25,
            final_value: None,
            num_trades: 2,
            win_rate: 1.0,
            avg_win: 0.10,
            avg_loss: 0.0,
            best_trade: 0.12,
            worst_trade: 0.08,
            custom_filter_json: None,
            selection_config_json: None,
        };
        
        let trades = vec![
            TradeLog {
                period_label: Some("2024-01".to_string()),
                symbol: "005930".to_string(),
                stock_name: Some("삼성전자".to_string()),
                signal: Some(0.9),
                entry_date: 20240102,
                entry_price: 70000.0,
                exit_date: 20240131,
                exit_price: 77000.0,
                shares: 100,
                return_pct: 0.10,
            },
        ];
        
        let detail = StrategyDetail { result: result.into(), trades };
        let json = serde_json::to_string(&detail).unwrap();
        assert!(json.contains("test-123"));
        assert!(json.contains("trades"));
        assert!(json.contains("005930"));
    }
}
