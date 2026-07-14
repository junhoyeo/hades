//! Signal-driven backtest + data-coverage endpoints.
//!
//! These power the external "chat-driven backtest" integration: an upstream service
//! (e.g. a research pipeline) posts a list of (date, symbol) entry signals plus exit
//! rules, and this server simulates the portfolio against its local OHLCV.
//!
//! # Auth
//!
//! When the `HADES_API_TOKEN` env var is set, both routes require
//! `Authorization: Bearer <token>`. When unset (local dev), auth is skipped.

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use krx_backtest_core::{
    EntryTiming, SignalBacktestConfig, SignalBacktestResult, SignalEntry, run_signal_backtest,
};
use krx_data::{DataProvider, OHLCV, Symbol};
use serde::{Deserialize, Serialize};

use crate::{error::AppError, state::AppState};

/// KODEX200 ETF — default benchmark proxy (tradeable, stable history).
pub(crate) const DEFAULT_BENCHMARK: &str = "069500";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/backtest/signals", post(backtest_signals))
        .route("/api/data/coverage", get(data_coverage))
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------

pub(crate) fn check_auth(headers: &HeaderMap) -> Result<(), AppError> {
    let Ok(expected) = std::env::var("HADES_API_TOKEN") else {
        return Ok(()); // no token configured -> open (dev)
    };
    if expected.is_empty() {
        return Ok(());
    }
    let provided = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if provided == expected {
        Ok(())
    } else {
        Err(AppError::unauthorized("unauthorized"))
    }
}

// ---------------------------------------------------------------------------
// /api/backtest/signals
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct SignalEntryInput {
    /// Signal date as YYYYMMDD integer.
    pub date: i32,
    /// 6-char stock symbol.
    pub symbol: String,
    #[serde(default)]
    pub weight: Option<f64>,
    /// Optional scheduled exit date YYYYMMDD (rebalance); overrides hold_days.
    #[serde(default)]
    pub exit_date: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct SignalBacktestRequest {
    pub entries: Vec<SignalEntryInput>,
    #[serde(default = "default_hold_days")]
    pub hold_days: i32,
    #[serde(default)]
    pub stop_loss_pct: Option<f64>,
    #[serde(default)]
    pub take_profit_pct: Option<f64>,
    #[serde(default)]
    pub entry_timing: EntryTiming,
    #[serde(default = "default_capital")]
    pub initial_capital: i64,
    #[serde(default = "default_max_positions")]
    pub max_positions: usize,
    #[serde(default)]
    pub slippage_bps: f64,
    #[serde(default = "default_commission_bps")]
    pub commission_bps: f64,
    #[serde(default = "default_sell_tax_bps")]
    pub sell_tax_bps: f64,
    /// Benchmark symbol; defaults to KODEX200 (069500).
    #[serde(default)]
    pub benchmark: Option<String>,
}

pub(crate) fn default_hold_days() -> i32 {
    20
}
pub(crate) fn default_capital() -> i64 {
    100_000_000
}
pub(crate) fn default_max_positions() -> usize {
    10
}
pub(crate) fn default_commission_bps() -> f64 {
    1.5
}
pub(crate) fn default_sell_tax_bps() -> f64 {
    18.0
}


// KRX short codes are 6 alphanumeric chars — preferred/new shares use letters
// (e.g. 0042A0), so digit-only validation would 400 an entire valid batch.
// Codes with no price data are skipped gracefully downstream.
pub(crate) fn is_valid_symbol(sym: &str) -> bool {
    sym.len() == 6 && sym.chars().all(|c| c.is_ascii_alphanumeric())
}

fn validate_request(req: &SignalBacktestRequest) -> Result<(), AppError> {
    if req.entries.is_empty() {
        return Err(AppError::bad_request("entries must not be empty"));
    }
    if req.hold_days <= 0 || req.max_positions == 0 || req.initial_capital <= 0 {
        return Err(AppError::bad_request(
            "hold_days, max_positions, initial_capital must be positive",
        ));
    }
    if req.entries.len() > 20_000 {
        return Err(AppError::bad_request("too many entries (max 20000)"));
    }

    if req.slippage_bps < 0.0 || req.commission_bps < 0.0 || req.sell_tax_bps < 0.0 {
        return Err(AppError::bad_request("slippage_bps, commission_bps, sell_tax_bps must be >= 0"));
    }

    if let Some(v) = req.stop_loss_pct
        && !(0.0..100.0).contains(&v)
    {
        return Err(AppError::bad_request("stop_loss_pct must be in [0, 100)"));
    }
    if let Some(v) = req.take_profit_pct
        && v <= 0.0
    {
        return Err(AppError::bad_request("take_profit_pct must be > 0"));
    }

    for e in &req.entries {
        if !is_valid_symbol(&e.symbol) {
            return Err(AppError::bad_request("symbol must be a 6-char KRX code"));
        }
    }

    Ok(())
}

async fn backtest_signals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SignalBacktestRequest>,
) -> Result<Json<SignalBacktestResult>, AppError> {
    check_auth(&headers)?;

    validate_request(&req)?;

    let benchmark_sym = req
        .benchmark
        .clone()
        .unwrap_or_else(|| DEFAULT_BENCHMARK.to_string());

    let entries: Vec<SignalEntry> = req
        .entries
        .iter()
        .map(|e| SignalEntry {
            date: e.date,
            asset: e.symbol.clone(),
            weight: e.weight.unwrap_or(1.0),
            exit_date: e.exit_date,
        })
        .collect();

    let cfg = SignalBacktestConfig {
        hold_days: req.hold_days,
        stop_loss_pct: req.stop_loss_pct,
        take_profit_pct: req.take_profit_pct,
        entry_timing: req.entry_timing,
        initial_capital: req.initial_capital,
        max_positions: req.max_positions,
        slippage_bps: req.slippage_bps,
        commission_bps: req.commission_bps,
        sell_tax_bps: req.sell_tax_bps,
    };

    let result = simulate_entries(&state, &entries, &cfg, &benchmark_sym).await;
    Ok(Json(result))
}

/// Loads OHLCV for the entry symbols + benchmark, derives the master trading
/// calendar from the benchmark, and runs [`run_signal_backtest`].
///
/// Shared by [`backtest_signals`] and the technical-indicator route so both
/// produce byte-identical [`SignalBacktestResult`] shapes. The symbol cache is
/// reused: symbols already loaded (e.g. during technical signal generation) are
/// not re-read from disk.
pub(crate) async fn simulate_entries(
    state: &AppState,
    entries: &[SignalEntry],
    cfg: &SignalBacktestConfig,
    benchmark_sym: &str,
) -> SignalBacktestResult {
    // Distinct symbols to load: entry symbols + benchmark.
    let mut symbols: Vec<String> = entries
        .iter()
        .map(|e| e.asset.clone())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    if !symbols.iter().any(|s| s == benchmark_sym) {
        symbols.push(benchmark_sym.to_string());
    }

    let min_date = entries.iter().map(|e| e.date).min().unwrap_or(20000101);

    // Load OHLCV for every symbol.
    let mut prices: HashMap<String, Vec<OHLCV>> = HashMap::new();
    {
        let mut provider = state.data_provider.write().await;
        for sym_str in &symbols {
            if !is_valid_symbol(sym_str) {
                continue;
            }
            let sym = Symbol::new(sym_str.as_str());
            if !provider.is_cached(&sym) && provider.load_symbol(&sym).await.is_err() {
                continue; // delisted / unknown -> simply absent (engine warns)
            }
            if let Ok(bars) = provider.get_ohlcv(&sym, min_date, 20_991_231).await {
                let valid: Vec<OHLCV> = bars.into_iter().filter(|b| b.is_valid()).collect();
                if !valid.is_empty() {
                    prices.insert(sym_str.clone(), valid);
                }
            }
        }
    }

    // Master trading calendar: prefer the benchmark's dates, else union of all.
    let calendar: Vec<i32> = match prices.get(benchmark_sym) {
        Some(b) => b.iter().map(|x| x.date).collect(),
        None => {
            let mut set: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
            for bars in prices.values() {
                for b in bars {
                    set.insert(b.date);
                }
            }
            set.into_iter().collect()
        }
    };

    let benchmark_bars = prices.get(benchmark_sym).map(|v| v.as_slice());
    run_signal_backtest(entries, &prices, &calendar, benchmark_bars, cfg)
}

// ---------------------------------------------------------------------------
// /api/data/coverage
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct CoverageResponse {
    pub symbol_count: usize,
    pub benchmark: String,
    pub benchmark_first_date: Option<i32>,
    pub benchmark_last_date: Option<i32>,
    pub default_commission_bps: f64,
    pub default_sell_tax_bps: f64,
}

async fn data_coverage(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<CoverageResponse>, AppError> {
    check_auth(&headers)?;

    let (first, last) = {
        let mut provider = state.data_provider.write().await;
        let sym = Symbol::new(DEFAULT_BENCHMARK);
        if !provider.is_cached(&sym) {
            let _ = provider.load_symbol(&sym).await;
        }
        match provider.get_ohlcv(&sym, 19900101, 20_991_231).await {
            Ok(bars) if !bars.is_empty() => (
                Some(bars.first().unwrap().date),
                Some(bars.last().unwrap().date),
            ),
            _ => (None, None),
        }
    };

    Ok(Json(CoverageResponse {
        symbol_count: state.stock_count(),
        benchmark: DEFAULT_BENCHMARK.to_string(),
        benchmark_first_date: first,
        benchmark_last_date: last,
        default_commission_bps: default_commission_bps(),
        default_sell_tax_bps: default_sell_tax_bps(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_defaults() {
        let req: SignalBacktestRequest =
            serde_json::from_str(r#"{"entries":[{"date":20240102,"symbol":"005930"}]}"#).unwrap();
        assert_eq!(req.hold_days, 20);
        assert_eq!(req.max_positions, 10);
        assert_eq!(req.initial_capital, 100_000_000);
        assert_eq!(req.entry_timing, EntryTiming::NextOpen);
        assert_eq!(req.entries[0].symbol, "005930");
    }

    #[test]
    fn test_validate_rejects_invalid_symbol() {
        // wrong length / non-alphanumeric are rejected
        let req: SignalBacktestRequest = serde_json::from_str(r#"{"entries":[{"date":20240102,"symbol":"00593"}]}"#).unwrap();
        assert!(validate_request(&req).is_err());
        let req: SignalBacktestRequest = serde_json::from_str(r#"{"entries":[{"date":20240102,"symbol":"00-593"}]}"#).unwrap();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn test_validate_accepts_alnum_symbol() {
        // KRX preferred/new-share short codes contain letters (e.g. 0042A0)
        let req: SignalBacktestRequest = serde_json::from_str(r#"{"entries":[{"date":20240102,"symbol":"0042A0"}]}"#).unwrap();
        assert!(validate_request(&req).is_ok());
    }

    #[test]
    fn test_validate_rejects_negative_costs() {
        let req: SignalBacktestRequest = serde_json::from_str(r#"{"entries":[{"date":20240102,"symbol":"005930"}],"slippage_bps":-1}"#).unwrap();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn test_auth_open_when_unset() {
        // Ensure no token is set for this assertion.
        unsafe {
            std::env::remove_var("HADES_API_TOKEN");
        }
        let headers = HeaderMap::new();
        assert!(check_auth(&headers).is_ok());
    }
}
