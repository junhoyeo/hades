use crate::{error::AppError, state::AppState};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use krx_data::DataProvider;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct StockInfo {
    pub symbol: String,
    pub name: String,
    pub market: String,
}

#[derive(Debug, Serialize)]
pub struct OhlcvBar {
    pub date: i32,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: i64,
}

#[derive(Debug, Deserialize)]
pub struct OhlcvQuery {
    pub start_date: Option<i32>,
    pub end_date: Option<i32>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/stocks", get(list_stocks))
        .route("/api/stocks/:symbol/ohlcv", get(get_ohlcv))
}

async fn list_stocks(State(state): State<AppState>) -> Result<Json<Vec<StockInfo>>, AppError> {
    let stocks: Vec<StockInfo> = state
        .stock_names
        .iter()
        .map(|(symbol, name)| StockInfo {
            symbol: symbol.clone(),
            name: name.clone(),
            market: if symbol.starts_with('0') || symbol.starts_with('1') || symbol.starts_with('2')
            {
                "kospi".to_string()
            } else {
                "kosdaq".to_string()
            },
        })
        .collect();

    Ok(Json(stocks))
}

async fn get_ohlcv(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
    Query(query): Query<OhlcvQuery>,
) -> Result<Json<Vec<OhlcvBar>>, AppError> {
    let start = query.start_date.unwrap_or(20200101);
    let end = query.end_date.unwrap_or(20251231);

    if symbol.len() != 6 || !symbol.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::bad_request(format!(
            "Invalid symbol format: {}",
            symbol
        )));
    }

    let sym = krx_data::Symbol::new(&symbol);
    let mut provider = state.data_provider.write().await;

    if !provider.is_cached(&sym) {
        provider
            .load_symbol(&sym)
            .await
            .map_err(|e| AppError::not_found(format!("Symbol {} not found: {}", symbol, e)))?;
    }

    let bars = provider
        .get_ohlcv(&sym, start, end)
        .await
        .map_err(|e| AppError::data_error(format!("Failed to get OHLCV for {}: {}", symbol, e)))?;

    let result: Vec<OhlcvBar> = bars
        .iter()
        .map(|b| OhlcvBar {
            date: b.date,
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
        })
        .collect();

    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stock_info_serialization() {
        let stock = StockInfo {
            symbol: "005930".to_string(),
            name: "삼성전자".to_string(),
            market: "kospi".to_string(),
        };
        let json = serde_json::to_string(&stock).unwrap();
        assert!(json.contains("005930"));
        assert!(json.contains("삼성전자"));
        assert!(json.contains("kospi"));
    }

    #[test]
    fn test_ohlcv_bar_serialization() {
        let bar = OhlcvBar {
            date: 20250102,
            open: 70000,
            high: 72500,
            low: 69500,
            close: 71000,
            volume: 15000000,
        };
        let json = serde_json::to_string(&bar).unwrap();
        assert!(json.contains("20250102"));
        assert!(json.contains("70000"));
    }

    #[test]
    fn test_ohlcv_query_defaults() {
        let query: OhlcvQuery = serde_json::from_str("{}").unwrap();
        assert!(query.start_date.is_none());
        assert!(query.end_date.is_none());
    }

    #[test]
    fn test_ohlcv_query_with_dates() {
        let query: OhlcvQuery =
            serde_json::from_str(r#"{"start_date": 20250101, "end_date": 20250131}"#).unwrap();
        assert_eq!(query.start_date, Some(20250101));
        assert_eq!(query.end_date, Some(20250131));
    }
}
