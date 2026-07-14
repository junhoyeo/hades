//! Technical-indicator strategy backtest endpoint.
//!
//! Where [`crate::routes::signals`] expects the caller to supply an explicit
//! list of `(date, symbol)` entry signals, this route *generates* those signals
//! from price action using a technical strategy (e.g. a moving-average golden
//! cross), then feeds them into the exact same simulation engine
//! ([`krx_backtest_core::run_signal_backtest`], via
//! [`super::signals::simulate_entries`]).
//!
//! # Pipeline
//!
//! 1. Resolve the universe (an explicit symbol list, or every symbol the
//!    Parquet provider knows via `all: true`).
//! 2. For each symbol, load its daily bars — including whatever history exists
//!    *before* `from_date` so the indicator can warm up — and emit an entry
//!    signal on each day the strategy fires, but only for signal dates inside
//!    `[from_date, to_date]`.
//! 3. Convert the signals to `SignalEntry` events and run the portfolio sim.
//!
//! Indicators are causal (each value depends only on data up to that day), so
//! capping the signal-generation load at `to_date` avoids look-ahead while the
//! simulation itself still sees post-`to_date` bars (from the same cache) to
//! close positions after `hold_days`.
//!
//! # Auth
//!
//! Same as [`crate::routes::signals`]: `Authorization: Bearer <HADES_API_TOKEN>`
//! when the env var is set, open otherwise.

use axum::{Json, Router, extract::State, http::HeaderMap, routing::post};
use krx_backtest_core::indicators::{rsi, sma};
use krx_backtest_core::{
    EntryTiming, SignalBacktestConfig, SignalBacktestResult, SignalEntry,
};
use krx_data::{DataProvider, OHLCV, Symbol};
use serde::{Deserialize, Serialize};

use super::signals::{
    DEFAULT_BENCHMARK, check_auth, default_capital, default_commission_bps, default_hold_days,
    default_max_positions, default_sell_tax_bps, is_valid_symbol, simulate_entries,
};
use crate::{error::AppError, state::AppState};

/// Hard cap on generated entries; matches the `/api/backtest/signals` limit.
/// Over the cap we truncate (date-ordered) rather than error, so a broad
/// `all: true` sweep degrades gracefully instead of 400-ing.
const MAX_ENTRIES: usize = 20_000;

/// Cap on an explicit `universe.symbols` list. Mirrors the `/api/backtest/signals`
/// entries limit style (reject over-large input up front). Use `all: true` to
/// scan the full known universe instead of passing a huge list.
const MAX_INPUT_SYMBOLS: usize = 3_000;

/// Cap on the echoed `entries` array (see `include_entries`). This bounds only
/// the response payload — the *full* generated set still drives the backtest.
const MAX_ENTRIES_LIST: usize = 2_000;

/// Earliest date to pull for indicator warm-up (well before any coverage).
const WARMUP_FLOOR_DATE: i32 = 19_900_101;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/backtest/technical", post(backtest_technical))
}

// ---------------------------------------------------------------------------
// Strategy
// ---------------------------------------------------------------------------

/// A technical entry strategy. Tagged by `kind` for forward-compatible growth.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Strategy {
    /// Enter when the short SMA crosses **above** the long SMA (골든크로스):
    /// `sma(short)` was `<= sma(long)` yesterday and is `> sma(long)` today.
    GoldenCross {
        #[serde(default = "default_gc_short")]
        short: usize,
        #[serde(default = "default_gc_long")]
        long: usize,
    },
    /// Enter when RSI recovers **up through** `threshold` after being oversold:
    /// `rsi(period)` was `< threshold` yesterday and is `>= threshold` today.
    RsiOversold {
        #[serde(default = "default_rsi_period")]
        period: usize,
        #[serde(default = "default_rsi_threshold")]
        threshold: f64,
    },
}

fn default_gc_short() -> usize {
    5
}
fn default_gc_long() -> usize {
    20
}
fn default_rsi_period() -> usize {
    14
}
fn default_rsi_threshold() -> f64 {
    30.0
}

impl Strategy {
    /// Validates strategy parameters, returning a human-readable reason on error.
    fn validate(&self) -> Result<(), String> {
        match self {
            Strategy::GoldenCross { short, long } => {
                if *short == 0 || *long == 0 {
                    return Err("short and long must be >= 1".to_string());
                }
                if short >= long {
                    return Err("short must be < long".to_string());
                }
                Ok(())
            }
            Strategy::RsiOversold { period, threshold } => {
                if *period == 0 {
                    return Err("period must be >= 1".to_string());
                }
                if !threshold.is_finite() || *threshold <= 0.0 || *threshold >= 100.0 {
                    return Err("threshold must be in (0, 100)".to_string());
                }
                Ok(())
            }
        }
    }

    /// Minimum bar count for the indicator to yield any crossover.
    ///
    /// A cross needs the indicator valid on two consecutive days, and the two
    /// indicators warm up differently:
    /// - `sma(period)` is first valid at index `period - 1`, so a golden cross
    ///   needs indices `long - 1` and `long` valid -> `long + 1` bars.
    /// - `rsi(period)` is first valid at index `period` (Wilder seed needs
    ///   `period + 1` prices), so a recovery cross needs indices `period` and
    ///   `period + 1` valid -> `period + 2` bars.
    ///
    /// Below this floor a symbol can never fire and is skipped with a warning.
    fn min_bars(&self) -> usize {
        match self {
            Strategy::GoldenCross { long, .. } => *long + 1,
            Strategy::RsiOversold { period, .. } => *period + 2,
        }
    }

    /// Emits the signal dates (YYYYMMDD) where the strategy fires within
    /// `[from_date, to_date]`. `bars` should include pre-`from_date` history so
    /// the indicator is already warm by the time the window opens.
    fn signal_dates(&self, bars: &[OHLCV], from_date: i32, to_date: i32) -> Vec<i32> {
        let closes: Vec<f64> = bars.iter().map(|b| b.close as f64).collect();
        let mut out = Vec::new();
        match self {
            Strategy::GoldenCross { short, long } => {
                let s = sma(&closes, *short);
                let l = sma(&closes, *long);
                for i in 1..bars.len() {
                    let (ps, pl, cs, cl) = (s[i - 1], l[i - 1], s[i], l[i]);
                    if ps.is_nan() || pl.is_nan() || cs.is_nan() || cl.is_nan() {
                        continue;
                    }
                    // Cross-up: below/equal yesterday, strictly above today.
                    if ps <= pl && cs > cl {
                        let d = bars[i].date;
                        if d >= from_date && d <= to_date {
                            out.push(d);
                        }
                    }
                }
            }
            Strategy::RsiOversold { period, threshold } => {
                let r = rsi(&closes, *period);
                for i in 1..bars.len() {
                    let (p, c) = (r[i - 1], r[i]);
                    if p.is_nan() || c.is_nan() {
                        continue;
                    }
                    // Recovery cross-up through the oversold threshold.
                    if p < *threshold && c >= *threshold {
                        let d = bars[i].date;
                        if d >= from_date && d <= to_date {
                            out.push(d);
                        }
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

/// Backtest universe: an explicit symbol list, or every known symbol.
#[derive(Debug, Clone, Deserialize)]
pub struct Universe {
    /// Explicit symbols to scan. Ignored when `all` is true.
    #[serde(default)]
    pub symbols: Option<Vec<String>>,
    /// When true, scan every symbol the Parquet provider exposes (includes
    /// ETFs/benchmarks such as `069500`; they are not filtered out).
    #[serde(default)]
    pub all: bool,
}

#[derive(Debug, Deserialize)]
pub struct TechnicalBacktestRequest {
    pub strategy: Strategy,
    pub universe: Universe,
    #[serde(default = "default_from_date")]
    pub from_date: i32,
    #[serde(default = "default_to_date")]
    pub to_date: i32,
    /// When true, generate signals only and return a summary (no simulation).
    #[serde(default)]
    pub preview_only: bool,
    /// When true, echo the generated signal dates in an `entries` array on both
    /// preview and full responses (so a caller can mark signal days on a chart
    /// without recomputing the indicator). Off by default; when off the field is
    /// omitted entirely, keeping responses byte-compatible.
    #[serde(default)]
    pub include_entries: bool,

    // --- Simulation rules (shared defaults with /api/backtest/signals) -----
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

fn default_from_date() -> i32 {
    20_200_101
}
fn default_to_date() -> i32 {
    20_991_231
}

/// True when `d` is a plausible `YYYYMMDD` (year 1990-2100, month 1-12, day 1-31).
/// A coarse structural check — not a full calendar validation.
fn is_valid_yyyymmdd(d: i32) -> bool {
    let year = d / 10_000;
    let month = (d / 100) % 100;
    let day = d % 100;
    (1990..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
}

fn validate_request(req: &TechnicalBacktestRequest) -> Result<(), AppError> {
    req.strategy.validate().map_err(AppError::bad_request)?;

    if !is_valid_yyyymmdd(req.from_date) || !is_valid_yyyymmdd(req.to_date) {
        return Err(AppError::bad_request(
            "from_date and to_date must be valid YYYYMMDD (year 1990-2100)",
        ));
    }
    if req.from_date > req.to_date {
        return Err(AppError::bad_request("from_date must be <= to_date"));
    }
    if req.hold_days <= 0 || req.max_positions == 0 || req.initial_capital <= 0 {
        return Err(AppError::bad_request(
            "hold_days, max_positions, initial_capital must be positive",
        ));
    }
    if req.slippage_bps < 0.0 || req.commission_bps < 0.0 || req.sell_tax_bps < 0.0 {
        return Err(AppError::bad_request(
            "slippage_bps, commission_bps, sell_tax_bps must be >= 0",
        ));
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

    if let Some(syms) = req.universe.symbols.as_ref()
        && syms.len() > MAX_INPUT_SYMBOLS
    {
        return Err(AppError::bad_request(
            "universe.symbols too large (max 3000); use `all: true` to scan the full universe",
        ));
    }
    let has_symbols = req.universe.symbols.as_ref().is_some_and(|s| !s.is_empty());
    if !req.universe.all && !has_symbols {
        return Err(AppError::bad_request(
            "universe must specify a non-empty `symbols` list or `all: true`",
        ));
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Signal generation
// ---------------------------------------------------------------------------

struct Generated {
    /// Entries after date-order sort and the [`MAX_ENTRIES`] truncation.
    entries: Vec<SignalEntry>,
    warnings: Vec<String>,
    truncated: bool,
    /// Total signals generated *before* truncation (>= `entries.len()`).
    generated_count: usize,
}

/// Resolves the universe to a concrete, deduplicated symbol list.
async fn resolve_universe(state: &AppState, universe: &Universe) -> Vec<String> {
    if universe.all {
        let provider = state.data_provider.read().await;
        return provider
            .list_symbols()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.as_str().to_string())
            .collect();
    }
    let mut seen = std::collections::HashSet::new();
    universe
        .symbols
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| seen.insert(s.clone()))
        .collect()
}

/// Loads each symbol, runs the strategy, and returns date-ordered entries
/// (capped at [`MAX_ENTRIES`]) plus per-symbol skip warnings.
///
/// # Locking
///
/// The provider lock is held only for I/O (loading an uncached symbol, then
/// copying its bars out), never while computing indicators. Invariant: no lock
/// is held longer than it takes to service one symbol's bars, so a broad
/// `all: true` scan cannot starve concurrent `/signals`, `/coverage` or
/// `/stocks` requests.
///
/// # Ordering / tie-breaks
///
/// Entries are sorted by `(date, symbol ascending)` and all carry equal weight.
/// So when more same-day signals fire than `max_positions` capacity, the
/// downstream engine (which fills equal-weight entries in slice order) breaks
/// the day's ties by ascending symbol code (e.g. `000660` before `005930`);
/// the alphabetically-later symbols are skipped that day (`capacity_full_skip`).
async fn generate_signals(
    state: &AppState,
    strategy: &Strategy,
    symbols: &[String],
    from_date: i32,
    to_date: i32,
) -> Generated {
    let min_bars = strategy.min_bars();
    let mut entries: Vec<SignalEntry> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    for sym_str in symbols {
        if !is_valid_symbol(sym_str) {
            warnings.push(format!("invalid_symbol:{sym_str}"));
            continue;
        }
        let sym = Symbol::new(sym_str.as_str());

        // Ensure the symbol is cached, taking the write lock only to load an
        // uncached one (re-checking under the lock so a symbol another request
        // just loaded is not reloaded redundantly).
        let cached = {
            let provider = state.data_provider.read().await;
            provider.is_cached(&sym)
        };
        if !cached {
            let mut provider = state.data_provider.write().await;
            if !provider.is_cached(&sym) && provider.load_symbol(&sym).await.is_err() {
                warnings.push(format!("no_price_data:{sym_str}"));
                continue;
            }
        }

        // Copy the warm-up window out under a short read lock, then drop it
        // before computing indicators. Indicators are causal, so bars after
        // to_date cannot affect in-window signals.
        let bars: Vec<OHLCV> = {
            let provider = state.data_provider.read().await;
            match provider.get_ohlcv(&sym, WARMUP_FLOOR_DATE, to_date).await {
                Ok(b) => b.into_iter().filter(|x| x.is_valid()).collect(),
                Err(_) => Vec::new(),
            }
        };
        if bars.is_empty() {
            warnings.push(format!("no_price_data:{sym_str}"));
            continue;
        }
        if bars.len() < min_bars {
            warnings.push(format!("insufficient_data:{sym_str}"));
            continue;
        }

        // Indicator math runs with no lock held.
        for d in strategy.signal_dates(&bars, from_date, to_date) {
            entries.push(SignalEntry {
                date: d,
                asset: sym_str.clone(),
                weight: 1.0,
                exit_date: None,
            });
        }
    }

    // Deterministic ordering: by date, then symbol.
    entries.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.asset.cmp(&b.asset)));

    let generated_count = entries.len();
    let truncated = generated_count > MAX_ENTRIES;
    if truncated {
        entries.truncate(MAX_ENTRIES);
        warnings.push(format!(
            "entries_truncated_to:{MAX_ENTRIES} — kept only the earliest signals by date; \
             {dropped} later-period signals were dropped, so the returns/win-rate reflect only \
             the start of the window and are biased, not representative of the full period",
            dropped = generated_count - MAX_ENTRIES
        ));
    }

    Generated {
        entries,
        warnings,
        truncated,
        generated_count,
    }
}

// ---------------------------------------------------------------------------
// Responses
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct SampleEntry {
    pub date: i32,
    pub symbol: String,
}

/// Preview response (`preview_only: true`) — signals summary, no simulation.
#[derive(Debug, Serialize)]
pub struct TechnicalPreviewResponse {
    pub ok: bool,
    pub preview_only: bool,
    pub strategy: Strategy,
    /// Signals actually carried forward (post-truncation) == `entries.len()`.
    pub entries_count: usize,
    /// Signals generated before the [`MAX_ENTRIES`] cap (>= `entries_count`).
    pub entries_generated: usize,
    pub distinct_symbols: usize,
    /// `[first, last]` signal date, or `None` when no signals were generated.
    pub date_span: Option<[i32; 2]>,
    pub truncated: bool,
    /// Up to 20 `(date, symbol)` samples in emission order.
    pub sample: Vec<SampleEntry>,
    /// Echo of the generated entries (date-ordered), present only when
    /// `include_entries` was set. Capped at [`MAX_ENTRIES_LIST`] — if more were
    /// generated the list is truncated and an `entries_list_truncated` warning is
    /// added (the full set still drives the backtest). Omitted when the flag is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<SampleEntry>>,
    pub warnings: Vec<String>,
}

/// Full response — echoes strategy + entries_count, then flattens the same
/// [`SignalBacktestResult`] shape returned by `/api/backtest/signals` so an
/// existing parser can be reused verbatim.
#[derive(Debug, Serialize)]
pub struct TechnicalFullResponse {
    pub ok: bool,
    pub strategy: Strategy,
    /// Signals actually simulated (post-truncation).
    pub entries_count: usize,
    /// Signals generated before the [`MAX_ENTRIES`] cap (>= `entries_count`).
    pub entries_generated: usize,
    /// Echo of the generated entries (date-ordered), present only when
    /// `include_entries` was set. Capped at [`MAX_ENTRIES_LIST`] — if more were
    /// generated the list is truncated and an `entries_list_truncated` warning is
    /// added (the full set still drives the backtest). Omitted when the flag is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<SampleEntry>>,
    #[serde(flatten)]
    pub result: SignalBacktestResult,
}

fn distinct_symbol_count(entries: &[SignalEntry]) -> usize {
    entries
        .iter()
        .map(|e| e.asset.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len()
}

fn date_span(entries: &[SignalEntry]) -> Option<[i32; 2]> {
    let first = entries.iter().map(|e| e.date).min()?;
    let last = entries.iter().map(|e| e.date).max()?;
    Some([first, last])
}

/// Builds the optional `entries` echo for a response.
///
/// Returns `None` when the caller did not set `include_entries`. When present,
/// the list is date-ordered (the caller's `entries` are already sorted) and
/// capped at [`MAX_ENTRIES_LIST`]; the second element is a warning to surface
/// if that cap kicked in — the *full* set still drives the backtest.
fn build_entries_view(
    include: bool,
    entries: &[SignalEntry],
) -> (Option<Vec<SampleEntry>>, Option<String>) {
    if !include {
        return (None, None);
    }
    let take = entries.len().min(MAX_ENTRIES_LIST);
    let view: Vec<SampleEntry> = entries[..take]
        .iter()
        .map(|e| SampleEntry {
            date: e.date,
            symbol: e.asset.clone(),
        })
        .collect();
    let warning = (entries.len() > MAX_ENTRIES_LIST).then(|| {
        format!(
            "entries_list_truncated: echoed entries capped at {MAX_ENTRIES_LIST} of {} simulated \
             (the full set still drives the backtest)",
            entries.len()
        )
    });
    (Some(view), warning)
}

/// Builds a zero-activity result for the "0 signals generated" case, so the
/// simulation is skipped but the response shape stays identical.
fn empty_result(initial_capital: i64, warnings: Vec<String>) -> SignalBacktestResult {
    SignalBacktestResult {
        initial_capital,
        final_value: initial_capital,
        total_return_pct: 0.0,
        cagr_pct: 0.0,
        max_drawdown_pct: 0.0,
        sharpe_ratio: 0.0,
        win_rate_pct: 0.0,
        num_trades: 0,
        num_entries_requested: 0,
        num_skipped: 0,
        avg_hold_days: 0.0,
        avg_trade_return_pct: 0.0,
        benchmark_return_pct: None,
        excess_return_pct: None,
        start_date: None,
        end_date: None,
        equity_curve: Vec::new(),
        trades: Vec::new(),
        warnings,
    }
}

// ---------------------------------------------------------------------------
// Handler
// ---------------------------------------------------------------------------

async fn backtest_technical(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TechnicalBacktestRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    check_auth(&headers)?;
    validate_request(&req)?;

    let symbols = resolve_universe(&state, &req.universe).await;
    let generated =
        generate_signals(&state, &req.strategy, &symbols, req.from_date, req.to_date).await;
    let entries_count = generated.entries.len();
    let entries_generated = generated.generated_count;

    if req.preview_only {
        let sample: Vec<SampleEntry> = generated
            .entries
            .iter()
            .take(20)
            .map(|e| SampleEntry {
                date: e.date,
                symbol: e.asset.clone(),
            })
            .collect();
        let (entries, list_warning) = build_entries_view(req.include_entries, &generated.entries);
        let distinct_symbols = distinct_symbol_count(&generated.entries);
        let span = date_span(&generated.entries);
        let mut warnings = generated.warnings;
        if let Some(w) = list_warning {
            warnings.push(w);
        }
        let resp = TechnicalPreviewResponse {
            ok: true,
            preview_only: true,
            strategy: req.strategy,
            entries_count,
            entries_generated,
            distinct_symbols,
            date_span: span,
            truncated: generated.truncated,
            sample,
            entries,
            warnings,
        };
        return Ok(Json(serde_json::to_value(resp)?));
    }

    // No signals: skip the simulation, return an empty (but shape-compatible) result.
    if generated.entries.is_empty() {
        let (entries, list_warning) = build_entries_view(req.include_entries, &generated.entries);
        let mut warnings = generated.warnings;
        if let Some(w) = list_warning {
            warnings.push(w);
        }
        let resp = TechnicalFullResponse {
            ok: true,
            strategy: req.strategy,
            entries_count: 0,
            entries_generated,
            entries,
            result: empty_result(req.initial_capital, warnings),
        };
        return Ok(Json(serde_json::to_value(resp)?));
    }

    let benchmark_sym = req
        .benchmark
        .clone()
        .unwrap_or_else(|| DEFAULT_BENCHMARK.to_string());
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

    let (entries, list_warning) = build_entries_view(req.include_entries, &generated.entries);
    let mut result = simulate_entries(&state, &generated.entries, &cfg, &benchmark_sym).await;
    // Surface generation warnings (skips/truncation) ahead of the sim's own,
    // then the entries-list cap warning (if any) last.
    let mut warnings = generated.warnings;
    warnings.extend(std::mem::take(&mut result.warnings));
    if let Some(w) = list_warning {
        warnings.push(w);
    }
    result.warnings = warnings;

    let resp = TechnicalFullResponse {
        ok: true,
        strategy: req.strategy,
        entries_count,
        entries_generated,
        entries,
        result,
    };
    Ok(Json(serde_json::to_value(resp)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(date: i32, close: i64) -> OHLCV {
        // Flat intraday bar at `close`; strategies only read the close series.
        OHLCV::new(date, close, close, close, close, 1_000)
    }

    /// Builds a bar series from (date, close) pairs.
    fn series(pairs: &[(i32, i64)]) -> Vec<OHLCV> {
        pairs.iter().map(|&(d, c)| bar(d, c)).collect()
    }

    // --- Deserialization ---------------------------------------------------

    #[test]
    fn test_strategy_deserialize_golden_cross() {
        let s: Strategy =
            serde_json::from_str(r#"{"kind":"golden_cross","short":5,"long":20}"#).unwrap();
        match s {
            Strategy::GoldenCross { short, long } => {
                assert_eq!(short, 5);
                assert_eq!(long, 20);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_strategy_deserialize_rsi_and_defaults() {
        // Missing fields fall back to serde defaults.
        let s: Strategy = serde_json::from_str(r#"{"kind":"rsi_oversold"}"#).unwrap();
        match s {
            Strategy::RsiOversold { period, threshold } => {
                assert_eq!(period, 14);
                assert_eq!(threshold, 30.0);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_request_defaults() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross"},"universe":{"all":true}}"#,
        )
        .unwrap();
        assert_eq!(req.hold_days, 20);
        assert_eq!(req.max_positions, 10);
        assert_eq!(req.initial_capital, 100_000_000);
        assert_eq!(req.entry_timing, EntryTiming::NextOpen);
        assert!(!req.preview_only);
        assert!(req.universe.all);
        // golden_cross field defaults applied
        match req.strategy {
            Strategy::GoldenCross { short, long } => {
                assert_eq!(short, 5);
                assert_eq!(long, 20);
            }
            _ => panic!("wrong variant"),
        }
    }

    // --- Validation --------------------------------------------------------

    #[test]
    fn test_validate_rejects_short_ge_long() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross","short":20,"long":20},"universe":{"symbols":["005930"]}}"#,
        )
        .unwrap();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn test_validate_rejects_bad_threshold() {
        for t in ["150.0", "-5.0", "0.0", "100.0"] {
            let json = format!(
                r#"{{"strategy":{{"kind":"rsi_oversold","period":14,"threshold":{t}}},"universe":{{"symbols":["005930"]}}}}"#
            );
            let req: TechnicalBacktestRequest = serde_json::from_str(&json).unwrap();
            assert!(validate_request(&req).is_err(), "threshold {t} should fail");
        }
    }

    #[test]
    fn test_validate_accepts_valid_threshold() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"rsi_oversold","period":14,"threshold":30.0},"universe":{"symbols":["005930"]}}"#,
        )
        .unwrap();
        assert!(validate_request(&req).is_ok());
    }

    #[test]
    fn test_validate_rejects_empty_universe() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross","short":5,"long":20},"universe":{}}"#,
        )
        .unwrap();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn test_validate_rejects_from_after_to() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross","short":5,"long":20},"universe":{"symbols":["005930"]},"from_date":20250201,"to_date":20250101}"#,
        )
        .unwrap();
        assert!(validate_request(&req).is_err());
    }

    // --- Golden-cross detection -------------------------------------------

    #[test]
    fn test_golden_cross_detects_single_crossover() {
        // Downtrend then uptrend: short SMA dips below the long SMA, then
        // crosses back above exactly once.
        let closes = [
            100, 99, 98, 97, 96, 95, 94, 93, 96, 100, 105, 110, 115, 120, 125, 130, 135, 140, 145,
            150,
        ];
        let bars = series(
            &closes
                .iter()
                .enumerate()
                .map(|(i, &c)| (20250100 + i as i32 + 1, c as i64))
                .collect::<Vec<_>>(),
        );
        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        let dates = strat.signal_dates(&bars, 20_250_101, 20_251_231);
        // Exactly one cross-up over the recovery.
        assert_eq!(dates.len(), 1, "expected one crossover, got {dates:?}");
        // And it must be a day where short crosses strictly above long.
        let d = dates[0];
        assert!((20_250_101..=20_251_231).contains(&d));
    }

    #[test]
    fn test_golden_cross_no_duplicate_on_sustained_trend() {
        // Monotonic uptrend from the very first bar: short stays above long
        // once warm, so there is no cross-up event to emit.
        let bars = series(
            &(0..30)
                .map(|i| (20_250_101 + i, (100 + i * 2) as i64))
                .collect::<Vec<_>>(),
        );
        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        let dates = strat.signal_dates(&bars, 20_250_101, 20_260_101);
        assert!(
            dates.is_empty(),
            "sustained uptrend should not repeat-fire, got {dates:?}"
        );
    }

    #[test]
    fn test_golden_cross_warmup_uses_pre_window_data() {
        // The crossover happens on the 10th bar. If from_date starts at that
        // bar, warm-up from earlier bars must still let the cross be detected.
        let closes = [
            100, 99, 98, 97, 96, 95, 94, 96, 101, 107, 113, 119, 125,
        ];
        let all: Vec<(i32, i64)> = closes
            .iter()
            .enumerate()
            .map(|(i, &c)| (20_250_101 + i as i32, c as i64))
            .collect();
        let bars = series(&all);
        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        // Full window: find the actual crossover date.
        let full = strat.signal_dates(&bars, 20_250_101, 20_260_101);
        assert_eq!(full.len(), 1);
        let cross_date = full[0];

        // Restrict emission to start exactly at the crossover date; warm-up
        // still comes from the earlier bars in the same slice.
        let windowed = strat.signal_dates(&bars, cross_date, 20_260_101);
        assert_eq!(
            windowed,
            vec![cross_date],
            "warm-up should preserve the crossover at the window boundary"
        );

        // A window that ends before the crossover emits nothing.
        let before = strat.signal_dates(&bars, 20_250_101, cross_date - 1);
        assert!(before.is_empty());
    }

    // --- RSI recovery detection -------------------------------------------

    #[test]
    fn test_rsi_oversold_fires_on_recovery() {
        // Sharp selloff drives RSI below 30, then a rally lifts it back above.
        let mut closes: Vec<i64> = vec![100];
        for _ in 0..10 {
            let last = *closes.last().unwrap();
            closes.push(last - 5); // steady decline -> RSI dives
        }
        for _ in 0..10 {
            let last = *closes.last().unwrap();
            closes.push(last + 6); // rebound -> RSI recovers up through 30
        }
        let bars = series(
            &closes
                .iter()
                .enumerate()
                .map(|(i, &c)| (20_250_101 + i as i32, c))
                .collect::<Vec<_>>(),
        );
        let strat = Strategy::RsiOversold {
            period: 5,
            threshold: 30.0,
        };
        let dates = strat.signal_dates(&bars, 20_250_101, 20_260_101);
        assert!(
            !dates.is_empty(),
            "expected an RSI recovery crossover, got none"
        );
    }

    #[test]
    fn test_rsi_no_signal_without_recovery() {
        // Pure monotonic decline: RSI never climbs back above the threshold.
        let bars = series(
            &(0..25)
                .map(|i| (20_250_101 + i, (200 - i * 3) as i64))
                .collect::<Vec<_>>(),
        );
        let strat = Strategy::RsiOversold {
            period: 5,
            threshold: 30.0,
        };
        let dates = strat.signal_dates(&bars, 20_250_101, 20_260_101);
        assert!(dates.is_empty(), "no recovery -> no signal, got {dates:?}");
    }

    // --- min_bars / boundaries --------------------------------------------

    #[test]
    fn test_min_bars() {
        // golden cross: long + 1 (SMA valid from index long-1).
        assert_eq!(Strategy::GoldenCross { short: 5, long: 20 }.min_bars(), 21);
        // rsi: period + 2 (RSI first valid at index period; a recovery cross
        // needs two consecutive valid RSI values, i.e. indices period, period+1).
        assert_eq!(
            Strategy::RsiOversold {
                period: 14,
                threshold: 30.0
            }
            .min_bars(),
            16
        );
    }

    // --- Request validation (M1) ------------------------------------------

    #[test]
    fn test_validate_rejects_too_many_symbols() {
        let syms: Vec<String> = (0..(MAX_INPUT_SYMBOLS + 1))
            .map(|i| format!("{i:06}"))
            .collect();
        let req = TechnicalBacktestRequest {
            strategy: Strategy::GoldenCross { short: 5, long: 20 },
            universe: Universe {
                symbols: Some(syms),
                all: false,
            },
            from_date: 20250101,
            to_date: 20260201,
            preview_only: false,
            include_entries: false,
            hold_days: 20,
            stop_loss_pct: None,
            take_profit_pct: None,
            entry_timing: EntryTiming::NextOpen,
            initial_capital: 100_000_000,
            max_positions: 10,
            slippage_bps: 0.0,
            commission_bps: 1.5,
            sell_tax_bps: 18.0,
            benchmark: None,
        };
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn test_validate_rejects_bad_yyyymmdd() {
        for (from, to) in [(20259999, 20260201), (20250101, 21000001), (19000101, 20250101)] {
            let json = format!(
                r#"{{"strategy":{{"kind":"golden_cross","short":5,"long":20}},"universe":{{"symbols":["005930"]}},"from_date":{from},"to_date":{to}}}"#
            );
            let req: TechnicalBacktestRequest = serde_json::from_str(&json).unwrap();
            assert!(validate_request(&req).is_err(), "dates {from}/{to} should fail");
        }
    }

    #[test]
    fn test_is_valid_yyyymmdd() {
        assert!(is_valid_yyyymmdd(20250101));
        assert!(is_valid_yyyymmdd(20991231));
        assert!(!is_valid_yyyymmdd(20251301)); // month 13
        assert!(!is_valid_yyyymmdd(20250132)); // day 32
        assert!(!is_valid_yyyymmdd(18000101)); // year < 1990
    }

    #[test]
    fn test_validate_accepts_defaults_with_all() {
        // The all:true + default-date request must pass validation.
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross"},"universe":{"all":true}}"#,
        )
        .unwrap();
        assert!(validate_request(&req).is_ok());
    }

    #[test]
    fn test_signal_dates_respects_window_bounds() {
        // Crossover exists but falls outside [from_date, to_date] -> excluded.
        let closes = [100, 99, 98, 97, 96, 95, 94, 96, 101, 107, 113, 119, 125];
        let bars = series(
            &closes
                .iter()
                .enumerate()
                .map(|(i, &c)| (20_250_101 + i as i32, c as i64))
                .collect::<Vec<_>>(),
        );
        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        // Window entirely in the future of all bars.
        let dates = strat.signal_dates(&bars, 20_300_101, 20_301_231);
        assert!(dates.is_empty());
    }

    // --- include_entries (echoed signal list) -----------------------------

    fn sig_entries(n: usize) -> Vec<SignalEntry> {
        (0..n)
            .map(|i| SignalEntry {
                date: 20_250_101 + i as i32,
                asset: "005930".to_string(),
                weight: 1.0,
                exit_date: None,
            })
            .collect()
    }

    #[test]
    fn test_include_entries_flag_default_and_parse() {
        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross"},"universe":{"all":true}}"#,
        )
        .unwrap();
        assert!(!req.include_entries, "must default to false");

        let req: TechnicalBacktestRequest = serde_json::from_str(
            r#"{"strategy":{"kind":"golden_cross"},"universe":{"all":true},"include_entries":true}"#,
        )
        .unwrap();
        assert!(req.include_entries);
    }

    #[test]
    fn test_build_entries_view_disabled() {
        let (view, warn) = build_entries_view(false, &sig_entries(5));
        assert!(view.is_none());
        assert!(warn.is_none());
    }

    #[test]
    fn test_build_entries_view_small_no_warning() {
        let (view, warn) = build_entries_view(true, &sig_entries(3));
        assert_eq!(view.unwrap().len(), 3);
        assert!(warn.is_none());
    }

    #[test]
    fn test_build_entries_view_truncates_over_cap() {
        let (view, warn) = build_entries_view(true, &sig_entries(MAX_ENTRIES_LIST + 1));
        assert_eq!(view.unwrap().len(), MAX_ENTRIES_LIST);
        let warn = warn.expect("truncation must warn");
        assert!(warn.contains("entries_list_truncated"), "got: {warn}");
    }

    #[test]
    fn test_preview_response_entries_optional() {
        let base = || TechnicalPreviewResponse {
            ok: true,
            preview_only: true,
            strategy: Strategy::GoldenCross { short: 5, long: 20 },
            entries_count: 0,
            entries_generated: 0,
            distinct_symbols: 0,
            date_span: None,
            truncated: false,
            sample: vec![],
            entries: None,
            warnings: vec![],
        };
        // None -> field omitted entirely (byte-compatible with old responses).
        let v = serde_json::to_value(base()).unwrap();
        assert!(v.get("entries").is_none(), "entries must be omitted when None");

        let mut with = base();
        with.entries = Some(vec![SampleEntry {
            date: 20_250_101,
            symbol: "005930".to_string(),
        }]);
        let v = serde_json::to_value(with).unwrap();
        assert!(v.get("entries").is_some());
        assert_eq!(v["entries"][0]["symbol"], "005930");
        assert_eq!(v["entries"][0]["date"], 20_250_101);
    }

    #[test]
    fn test_full_response_entries_optional() {
        let base = || TechnicalFullResponse {
            ok: true,
            strategy: Strategy::GoldenCross { short: 5, long: 20 },
            entries_count: 0,
            entries_generated: 0,
            entries: None,
            result: empty_result(100_000_000, vec![]),
        };
        let v = serde_json::to_value(base()).unwrap();
        assert!(v.get("entries").is_none(), "entries must be omitted when None");
        // flatten still exposes the SignalBacktestResult shape.
        assert!(v.get("equity_curve").is_some());
        assert!(v.get("trades").is_some());

        let mut with = base();
        with.entries = Some(vec![SampleEntry {
            date: 20_250_101,
            symbol: "005930".to_string(),
        }]);
        let v = serde_json::to_value(with).unwrap();
        assert!(v.get("entries").is_some());
        assert_eq!(v["entries"][0]["symbol"], "005930");
    }
}

/// End-to-end integration tests that exercise the real signal-generation +
/// simulation path against synthetic on-disk Parquet fixtures (M2).
#[cfg(test)]
mod integration {
    use super::*;

    use std::collections::HashMap;
    use std::fs::File;
    use std::sync::Arc;

    use arrow::array::{ArrayRef, Int32Array, Int64Array};
    use arrow::datatypes::{DataType, Field, Schema};
    use arrow::record_batch::RecordBatch;
    use krx_data::ParquetDataProvider;
    use parquet::arrow::ArrowWriter;
    use sqlx::SqlitePool;
    use tempfile::TempDir;

    /// Generates `n` strictly-increasing YYYYMMDD-shaped dates (day capped at 28
    /// so every value stays a plausible calendar date).
    fn seq_dates(n: usize) -> Vec<i32> {
        let mut out = Vec::with_capacity(n);
        let (mut y, mut m, mut d) = (2025i32, 1i32, 2i32);
        for _ in 0..n {
            out.push(y * 10_000 + m * 100 + d);
            d += 1;
            if d > 28 {
                d = 1;
                m += 1;
                if m > 12 {
                    m = 1;
                    y += 1;
                }
            }
        }
        out
    }

    /// Writes a flat-bar (`open==high==low==close`) Parquet file for `symbol`.
    fn write_parquet(dir: &TempDir, symbol: &str, dates: &[i32], closes: &[i64]) {
        assert_eq!(dates.len(), closes.len());
        let path = dir.path().join(format!("{symbol}.parquet"));
        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("volume", DataType::Int64, false),
        ]));
        let date_arr: ArrayRef = Arc::new(Int32Array::from(dates.to_vec()));
        let px_arr = || -> ArrayRef { Arc::new(Int64Array::from(closes.to_vec())) };
        let volume_arr: ArrayRef = Arc::new(Int64Array::from(vec![1_000_000i64; closes.len()]));
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![date_arr, px_arr(), px_arr(), px_arr(), px_arr(), volume_arr],
        )
        .unwrap();
        let file = File::create(&path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();
    }

    async fn state_with(dir: &TempDir) -> AppState {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        let provider = ParquetDataProvider::new(dir.path());
        AppState::new(db, HashMap::new(), provider)
    }

    /// Full path: synthetic golden-cross data -> generate_signals -> simulate ->
    /// flattened response exposes equity_curve/trades. Also covers the H1 lock
    /// refactor via the `all: true` universe path.
    #[tokio::test]
    async fn test_technical_full_path_golden_cross() {
        let dir = TempDir::new().unwrap();
        let dates = seq_dates(40);

        // 000660: decline (8 bars) then a steady rally -> one golden cross.
        let mut closes: Vec<i64> = vec![100, 99, 98, 97, 96, 95, 94, 93];
        while closes.len() < dates.len() {
            closes.push(closes.last().unwrap() + 5);
        }
        write_parquet(&dir, "000660", &dates, &closes);

        // 069500 benchmark: monotonic rise from bar 0 -> never a golden cross.
        let bench: Vec<i64> = (0..dates.len() as i64).map(|i| 1_000 + i * 10).collect();
        write_parquet(&dir, "069500", &dates, &bench);

        let state = state_with(&dir).await;
        let (from, to) = (dates[0], *dates.last().unwrap());

        // all:true resolves to both fixtures (H1 path).
        let resolved = resolve_universe(&state, &Universe { symbols: None, all: true }).await;
        assert!(resolved.contains(&"000660".to_string()));
        assert!(resolved.contains(&"069500".to_string()));

        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        let generated = generate_signals(&state, &strat, &resolved, from, to).await;
        assert!(!generated.entries.is_empty(), "golden cross should fire");
        // Monotonic benchmark must not fire; every entry is the declining stock.
        assert!(
            generated.entries.iter().all(|e| e.asset == "000660"),
            "unexpected signals: {:?}",
            generated.entries
        );
        assert_eq!(generated.generated_count, generated.entries.len());

        let cfg = SignalBacktestConfig {
            hold_days: 20,
            stop_loss_pct: None,
            take_profit_pct: None,
            entry_timing: EntryTiming::NextOpen,
            initial_capital: 100_000_000,
            max_positions: 10,
            slippage_bps: 0.0,
            commission_bps: 1.5,
            sell_tax_bps: 18.0,
        };
        let result = simulate_entries(&state, &generated.entries, &cfg, "069500").await;
        assert!(
            !result.equity_curve.is_empty(),
            "simulation must produce an equity curve"
        );
        assert!(result.num_trades >= 1, "expected at least one executed trade");
        assert!(!result.trades.is_empty());
        assert!(result.benchmark_return_pct.is_some(), "benchmark must resolve");

        // Full response flattens SignalBacktestResult -> equity_curve/trades are
        // top-level, so the /signals parser can be reused verbatim. With
        // include_entries the echoed signal list rides alongside it.
        let (entries_view, _warn) = build_entries_view(true, &generated.entries);
        let resp = TechnicalFullResponse {
            ok: true,
            strategy: strat,
            entries_count: generated.entries.len(),
            entries_generated: generated.generated_count,
            entries: entries_view,
            result,
        };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v.get("ok").and_then(|x| x.as_bool()), Some(true));
        assert!(v.get("equity_curve").is_some(), "flatten missing equity_curve");
        assert!(v.get("trades").is_some(), "flatten missing trades");
        assert!(v.get("num_entries_requested").is_some());
        assert!(v.get("entries_generated").is_some());
        // include_entries echo present and consistent with the generated set.
        let echoed = v.get("entries").expect("entries echo present");
        assert_eq!(echoed.as_array().unwrap().len(), generated.entries.len());
        assert_eq!(echoed[0]["symbol"], "000660");
    }

    /// Explicit-symbol universe with no crossover -> 0 signals, empty result
    /// path (simulation skipped) still returns a shape-compatible full response.
    #[tokio::test]
    async fn test_technical_no_signals_empty_result() {
        let dir = TempDir::new().unwrap();
        let dates = seq_dates(30);
        // Monotonic rise -> golden cross never fires.
        let closes: Vec<i64> = (0..dates.len() as i64).map(|i| 1_000 + i * 5).collect();
        write_parquet(&dir, "000660", &dates, &closes);

        let state = state_with(&dir).await;
        let (from, to) = (dates[0], *dates.last().unwrap());
        let strat = Strategy::GoldenCross { short: 3, long: 5 };
        let generated =
            generate_signals(&state, &strat, &["000660".to_string()], from, to).await;
        assert!(generated.entries.is_empty(), "monotonic rise must not fire");
        assert_eq!(generated.generated_count, 0);
    }
}
