//! Agent-driven backtest (Option 2 / G2-D).
//!
//! Reads per-day target books from `books_dir/<YYYYMMDD>.json`, diffs them
//! against the current portfolio, and reuses the parity execution model from
//! `backtest.rs` (execute_exits / execute_entries, same slippage/cost/tax).
//!
//! See spec in trading-bot README and the task brief for full algorithm.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use arrow::array::{Int32Array, Int64Array, StringArray};
use krx_view::{clamp, MarketView, ParquetMarketView};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::Deserialize;

use crate::{
    backtest::{
        benchmark_return, execute_entries, execute_entries_at, execute_exits, BacktestResult,
        DailyMark, DialStats, Trade, YearStats,
    },
    Action, ActionKind, Candidate, EntryPlan, Portfolio, TrailLine,
};

// ─── Chotbong map ────────────────────────────────────────────────────────────

/// Load chotbong.parquet → BTreeMap<(date, symbol), price>.
///
/// Schema: date int32, symbol string, chotbong int64.
/// Keyed as BTreeMap for deterministic iteration.
///
/// Thin wrapper over [`load_fill_map`] with the "chotbong" price column, kept
/// byte-identical for the `--chotbong` path.
pub fn load_chotbong(path: &Path) -> Result<BTreeMap<(i32, String), i64>, String> {
    load_fill_map(path, &["chotbong"])
}

/// Load a generic fill-price parquet → BTreeMap<(date, symbol), price>.
///
/// Schema: date int32 (YYYYMMDD = the FILL day T+1), symbol utf8, price int64.
/// The price column is resolved from `col_candidates` in order (first match
/// wins), so e.g. `&["price", "chotbong"]` tries "price" then falls back to
/// "chotbong". Keyed as BTreeMap for deterministic iteration (no HashMap in any
/// fill path).
pub fn load_fill_map(
    path: &Path,
    col_candidates: &[&str],
) -> Result<BTreeMap<(i32, String), i64>, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("open fill-map {path:?}: {e}"))?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .map_err(|e| format!("fill-map parquet builder: {e}"))?
        .build()
        .map_err(|e| format!("fill-map parquet reader: {e}"))?;

    let mut map: BTreeMap<(i32, String), i64> = BTreeMap::new();
    for batch in reader {
        let batch = batch.map_err(|e| format!("fill-map batch: {e}"))?;
        let date_col = batch
            .column_by_name("date")
            .and_then(|c: &std::sync::Arc<dyn arrow::array::Array>| {
                c.as_any().downcast_ref::<Int32Array>()
            })
            .ok_or("fill-map: missing/wrong-type 'date' column")?;
        let sym_col = batch
            .column_by_name("symbol")
            .and_then(|c: &std::sync::Arc<dyn arrow::array::Array>| {
                c.as_any().downcast_ref::<StringArray>()
            })
            .ok_or("fill-map: missing/wrong-type 'symbol' column")?;
        let px_col = col_candidates
            .iter()
            .find_map(|name| {
                batch.column_by_name(name).and_then(
                    |c: &std::sync::Arc<dyn arrow::array::Array>| {
                        c.as_any().downcast_ref::<Int64Array>()
                    },
                )
            })
            .ok_or_else(|| {
                format!(
                    "fill-map: none of price columns {col_candidates:?} present as int64"
                )
            })?;
        for i in 0..batch.num_rows() {
            let date = date_col.value(i);
            let sym = sym_col.value(i).to_string();
            let px = px_col.value(i);
            map.insert((date, sym), px);
        }
    }
    Ok(map)
}

/// For a given exec date, extract the slice of chotbong prices keyed by symbol.
pub fn chotbong_slice(
    map: &BTreeMap<(i32, String), i64>,
    date: i32,
) -> BTreeMap<String, i64> {
    map.range((date, String::new())..)
        .take_while(|((d, _), _)| *d == date)
        .map(|((_, sym), &px)| (sym.clone(), px))
        .collect()
}

// ─── No-churn band ───────────────────────────────────────────────────────────

/// Weight drift smaller than this (absolute) is ignored to avoid micro-churn.
const NO_CHURN_BAND: f64 = 0.05;

// ─── Agent book schema ───────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct AgentBook {
    pub grade: Option<String>,
    pub catalyst: Option<String>,
    pub exposure: f64,
    pub leverage: bool,
    #[serde(default)]
    pub target_book: Vec<BookEntry>,
    #[serde(default)]
    pub avoid: Vec<String>,
    pub rationale: Option<String>,
    #[serde(default)]
    pub _meta: BookMeta,
}

#[derive(Debug, Deserialize, Default)]
pub struct BookMeta {
    pub date: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct BookEntry {
    pub symbol: String,
    pub weight_frac: f64,
    #[serde(default = "default_stop")]
    pub stop: StopStr,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub enum StopStr {
    Sma5,
    Sma10,
    Sma20,
}

fn default_stop() -> StopStr {
    StopStr::Sma20
}

impl From<StopStr> for TrailLine {
    fn from(s: StopStr) -> Self {
        match s {
            StopStr::Sma5 => TrailLine::Sma5,
            StopStr::Sma10 => TrailLine::Sma10,
            StopStr::Sma20 => TrailLine::Sma20,
        }
    }
}

// ─── Load book for a date ────────────────────────────────────────────────────

pub fn load_book(books_dir: &Path, date: i32) -> Option<AgentBook> {
    let path = books_dir.join(format!("{date}.json"));
    let data = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&data).ok()
}

// ─── Compute target absolute weights from a book ────────────────────────────

/// Returns `(symbol → abs_weight)` after normalization and cap.
pub fn book_to_weights(book: &AgentBook) -> HashMap<String, f64> {
    if book.target_book.is_empty() {
        return HashMap::new();
    }

    let norm: f64 = book.target_book.iter().map(|e| e.weight_frac).sum();
    if norm <= 0.0 {
        return HashMap::new();
    }

    // Raw absolute weights: exposure × (weight_frac / norm).
    let mut w_abs: HashMap<String, f64> = book
        .target_book
        .iter()
        .map(|e| (e.symbol.clone(), book.exposure * (e.weight_frac / norm)))
        .collect();

    // Cap: sum <= min(exposure, 1.3), and if leverage==false cap sum <= 1.0.
    let max_sum = if book.leverage {
        book.exposure.min(1.3)
    } else {
        book.exposure.min(1.0)
    };

    let current_sum: f64 = w_abs.values().sum();
    if current_sum > max_sum && current_sum > 0.0 {
        let scale = max_sum / current_sum;
        for v in w_abs.values_mut() {
            *v *= scale;
        }
    }

    w_abs
}

// ─── Diff portfolio vs target ────────────────────────────────────────────────

/// Given held weights and target weights, produce exits and candidates.
///
/// `held_weights`: symbol → current weight (shares×close / equity_t).
/// `target_weights`: symbol → target abs weight from book_to_weights().
/// `book`: the full book (for stop/reason lookup).
///
/// Returns (actions, candidates).
pub fn diff_to_orders(
    held_weights: &HashMap<String, f64>,
    target_weights: &HashMap<String, f64>,
    book: &AgentBook,
) -> (Vec<Action>, Vec<Candidate>) {
    let mut actions: Vec<Action> = Vec::new();
    let mut candidates: Vec<Candidate> = Vec::new();

    // Held & not in target → Exit. Sort for determinism (HashMap key order
    // varies run-to-run → fills under cash constraints would too).
    let mut exit_syms: Vec<&String> = held_weights
        .keys()
        .filter(|s| !target_weights.contains_key(s.as_str()))
        .collect();
    exit_syms.sort();
    for sym in exit_syms {
        actions.push(Action {
            symbol: sym.clone(),
            kind: ActionKind::Exit,
            reason: "타깃 북 제외".to_string(),
        });
    }

    // In target → either new entry or adjust existing. Iterate in a stable
    // (symbol-sorted) order so cash-constrained entry fills are deterministic.
    let mut targets: Vec<(&String, f64)> =
        target_weights.iter().map(|(s, &w)| (s, w)).collect();
    targets.sort_by(|a, b| a.0.cmp(b.0));
    for (sym, w_target) in targets {
        let held_w = held_weights.get(sym.as_str()).copied().unwrap_or(0.0);
        let drift = w_target - held_w;

        // Find book entry for stop/reason.
        let entry = book.target_book.iter().find(|e| &e.symbol == sym);
        let stop = entry
            .map(|e| TrailLine::from(e.stop.clone()))
            .unwrap_or(TrailLine::Sma20);
        let reason = entry
            .and_then(|e| e.reason.clone())
            .unwrap_or_default();

        if held_w == 0.0 {
            // Not held → new entry.
            candidates.push(Candidate {
                symbol: sym.clone(),
                score: 0.0,
                weight: w_target,
                entry: EntryPlan { at_next_open: true },
                stop,
                reasons: vec![reason],
            });
        } else if drift.abs() <= NO_CHURN_BAND {
            // Within band → no action.
        } else if drift < -NO_CHURN_BAND {
            // Over-weight → Reduce to target.
            actions.push(Action {
                symbol: sym.clone(),
                kind: ActionKind::Reduce { to_weight: w_target },
                reason: "타깃 북 비중 축소".to_string(),
            });
        } else {
            // Under-weight → top-up buy.
            // Weight passed = drift (the increment), because execute_entries
            // sizes as weight × equity_before and adds to existing position.
            // Since the existing position already holds held_w × equity in
            // market value, buying drift × equity brings the total to
            // (held_w + drift) × equity ≈ w_target × equity.
            candidates.push(Candidate {
                symbol: sym.clone(),
                score: 0.0,
                weight: drift,
                entry: EntryPlan { at_next_open: true },
                stop,
                reasons: vec![reason],
            });
        }
    }

    (actions, candidates)
}

// ─── Agent backtest config ────────────────────────────────────────────────────

pub struct AgentBacktestConfig {
    pub books_dir: std::path::PathBuf,
    pub data_dir: std::path::PathBuf,
    pub sector_map_path: std::path::PathBuf,
    pub initial_equity: i64,
    /// If true, entries fill at T close (intraday proxy); else T+1 open.
    pub fill_close: bool,
    /// When set, entries fill at the 첫봉 (09:30 first-candle close) price for
    /// T+1. Uses the pre-loaded chotbong map. Overrides fill_close.
    pub chotbong: Option<std::collections::BTreeMap<(i32, String), i64>>,
    /// When set, restrict the backtest to book dates within [window_start, window_end].
    pub window_start: Option<i32>,
    pub window_end: Option<i32>,
}

// ─── Main agent backtest runner ───────────────────────────────────────────────

/// Run the agent-driven backtest.
///
/// Returns `(result, n_used, n_skipped, chotbong_fallbacks)` where `n_used` is
/// the number of book-days actually processed, `n_skipped` is days with no/empty
/// book, and `chotbong_fallbacks` counts entries that fell back to T+1 open
/// because the 첫봉 price was absent (always 0 unless `cfg.chotbong` is set).
pub fn run_agent_backtest(
    cfg: &AgentBacktestConfig,
) -> Result<(BacktestResult, usize, usize, usize), String> {
    // Collect all available book dates.
    let mut book_dates: Vec<i32> = collect_book_dates(&cfg.books_dir)?;
    book_dates.sort_unstable();

    // Apply optional window restriction (used for chotbong overlap comparison).
    if let Some(ws) = cfg.window_start {
        book_dates.retain(|&d| d >= ws);
    }
    if let Some(we) = cfg.window_end {
        book_dates.retain(|&d| d <= we);
    }

    if book_dates.len() < 2 {
        return Err(format!(
            "fewer than 2 book files in {:?}; pipeline ready but cannot run",
            cfg.books_dir
        ));
    }

    let start = *book_dates.first().unwrap();
    let end = *book_dates.last().unwrap();

    // Open market view anchored at `end`.
    let view = ParquetMarketView::open(&cfg.data_dir, end)
        .map_err(|e| format!("open view: {e}"))?;

    // All trading days in [start, end].
    let all_days: Vec<i32> = view
        .trading_days(usize::MAX)
        .into_iter()
        .filter(|&d| d >= start && d <= end)
        .collect();

    if all_days.is_empty() {
        return Err("no trading days in book window".to_string());
    }

    let initial_equity = cfg.initial_equity;
    let mut portfolio = Portfolio::new(initial_equity);
    let mut equity_curve: Vec<DailyMark> = Vec::with_capacity(all_days.len());
    let mut trades: Vec<Trade> = Vec::new();
    let mut by_dial: HashMap<String, DialStats> = HashMap::new();
    let mut by_year: HashMap<i32, YearStats> = HashMap::new();

    let mut peak_equity = initial_equity as f64;
    let mut max_drawdown = 0.0f64;
    let mut daily_returns: Vec<f64> = Vec::new();
    let mut prev_equity = initial_equity as f64;

    let mut n_used: usize = 0;
    let mut n_skipped: usize = 0;
    let mut chotbong_fallbacks: usize = 0;

    for (day_idx, &t) in all_days.iter().enumerate() {
        // Build clamped view for T (PIT).
        let clamped = clamp(&view, t).map_err(|e| format!("clamp({t}): {e}"))?;

        // Mark-to-market equity at T close.
        let snap_t = clamped.snapshot(t).ok();
        let price_of_t = |sym: &str| snap_t.and_then(|s| s.get(sym)).map(|r| r.close);
        let equity_t = portfolio.equity(price_of_t);

        // Compute held weights at T close prices.
        let held_weights: HashMap<String, f64> = if equity_t > 0 {
            portfolio
                .positions
                .iter()
                .filter_map(|p| {
                    price_of_t(&p.symbol).map(|px| {
                        let w = (p.shares * px) as f64 / equity_t as f64;
                        (p.symbol.clone(), w)
                    })
                })
                .collect()
        } else {
            HashMap::new()
        };

        // Load target book for T.
        let (actions, candidates) = if let Some(book) = load_book(&cfg.books_dir, t) {
            n_used += 1;
            let target_weights = book_to_weights(&book);
            diff_to_orders(&held_weights, &target_weights, &book)
        } else {
            // No book for this day → go to cash (exit everything).
            n_skipped += 1;
            let exit_actions: Vec<Action> = portfolio
                .positions
                .iter()
                .map(|p| Action {
                    symbol: p.symbol.clone(),
                    kind: ActionKind::Exit,
                    reason: "북 없음 — 현금".to_string(),
                })
                .collect();
            (exit_actions, vec![])
        };

        // Daily return.
        let daily_ret = (equity_t as f64 / prev_equity) - 1.0;
        daily_returns.push(daily_ret);
        prev_equity = equity_t as f64;

        // Drawdown.
        if equity_t as f64 > peak_equity {
            peak_equity = equity_t as f64;
        }
        let dd = (peak_equity - equity_t as f64) / peak_equity;
        if dd > max_drawdown {
            max_drawdown = dd;
        }

        // Dial/year stats (use "AGENT" as dial key for agent backtest).
        let dial_key = "AGENT".to_string();
        let ds = by_dial.entry(dial_key.clone()).or_default();
        ds.days += 1;

        let year = t / 10000;
        let ys = by_year.entry(year).or_default();
        if ys.start_equity == 0 {
            ys.start_equity = equity_t;
        }
        ys.end_equity = equity_t;

        equity_curve.push(DailyMark {
            date: t,
            equity: equity_t,
            cash: portfolio.cash,
            dial: dial_key.clone(),
        });

        // Entry-timing ablation: fill entries at T close (same-day proxy).
        if cfg.fill_close && cfg.chotbong.is_none() && let Ok(snap_tc) = clamped.snapshot(t) {
            execute_entries(
                &mut portfolio,
                &candidates,
                snap_tc,
                &mut trades,
                t,
                equity_t,
                true,  // fill_close
                true,  // allow_topup (agent target-weight rebalance)
            );
        }

        // Execute at T+1 open.
        if day_idx + 1 < all_days.len() {
            let t1 = all_days[day_idx + 1];
            if let Ok(snap_t1) = view.snapshot(t1) {
                let trades_before = trades.len();
                if let Some(cb_map) = &cfg.chotbong {
                    // Chotbong variant: exits at T+1 open, entries at T+1 첫봉.
                    execute_exits(
                        &mut portfolio,
                        &actions,
                        snap_t1,
                        &mut trades,
                        t1,
                        equity_t,
                    );
                    let price_overrides = chotbong_slice(cb_map, t1);
                    execute_entries_at(
                        &mut portfolio,
                        &candidates,
                        snap_t1,
                        &price_overrides,
                        &mut chotbong_fallbacks,
                        &mut trades,
                        t1,
                        equity_t,
                        true, // allow_topup
                    );
                } else if cfg.fill_close {
                    // Entries already filled at T close; only exits at T+1 open.
                    execute_exits(
                        &mut portfolio,
                        &actions,
                        snap_t1,
                        &mut trades,
                        t1,
                        equity_t,
                    );
                } else {
                    execute_exits(
                        &mut portfolio,
                        &actions,
                        snap_t1,
                        &mut trades,
                        t1,
                        equity_t,
                    );
                    execute_entries(
                        &mut portfolio,
                        &candidates,
                        snap_t1,
                        &mut trades,
                        t1,
                        equity_t,
                        false, // fill_close
                        true,  // allow_topup (agent target-weight rebalance)
                    );
                }
                let new_trades = trades.len() - trades_before;
                let new_pnl: i64 = trades[trades_before..].iter().filter_map(|t| t.pnl).sum();
                if let Some(ds) = by_dial.get_mut(&dial_key) {
                    ds.trades += new_trades;
                    ds.total_pnl += new_pnl;
                }
                if let Some(ys) = by_year.get_mut(&year) {
                    ys.trades += new_trades;
                }
            }
        }
    }

    // Final equity.
    let last_day = *all_days.last().unwrap();
    let snap_last = view.snapshot(last_day).ok();
    let price_of_last = |sym: &str| snap_last.and_then(|s| s.get(sym)).map(|r| r.close);
    let final_equity = portfolio.equity(price_of_last);

    // Performance metrics.
    let trading_years = {
        let start_d = all_days[0];
        let end_d = *all_days.last().unwrap();
        let start_year = start_d / 10000;
        let start_month = (start_d / 100) % 100;
        let start_day_of_month = start_d % 100;
        let end_year = end_d / 10000;
        let end_month = (end_d / 100) % 100;
        let end_day_of_month = end_d % 100;
        let years = (end_year - start_year) as f64
            + (end_month - start_month) as f64 / 12.0
            + (end_day_of_month - start_day_of_month) as f64 / 365.0;
        years.max(0.01)
    };

    let total_return_pct = (final_equity as f64 / initial_equity as f64 - 1.0) * 100.0;
    let cagr_pct =
        ((final_equity as f64 / initial_equity as f64).powf(1.0 / trading_years) - 1.0) * 100.0;

    // Sharpe (annualised, 252 trading days, rf=0).
    let sharpe = {
        let n = daily_returns.len() as f64;
        if n < 2.0 {
            0.0
        } else {
            let mean = daily_returns.iter().sum::<f64>() / n;
            let variance =
                daily_returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0);
            let std_dev = variance.sqrt();
            if std_dev > 0.0 { mean / std_dev * 252.0_f64.sqrt() } else { 0.0 }
        }
    };

    // Win rate on sells.
    let sell_trades: Vec<_> = trades
        .iter()
        .filter(|t| t.side == "sell" || t.side == "sell-reduce")
        .collect();
    let wins = sell_trades.iter().filter(|t| t.pnl.unwrap_or(0) > 0).count();
    let win_rate_pct = if sell_trades.is_empty() {
        0.0
    } else {
        (wins as f64 / sell_trades.len() as f64) * 100.0
    };

    // Per-year returns.
    for (_, ys) in by_year.iter_mut() {
        if ys.start_equity > 0 {
            ys.return_pct = (ys.end_equity as f64 / ys.start_equity as f64 - 1.0) * 100.0;
        }
    }

    let benchmark_return_pct = benchmark_return(&view, start, end);

    Ok((
        BacktestResult {
            start,
            end,
            initial_equity,
            final_equity,
            total_return_pct,
            cagr_pct,
            max_drawdown_pct: max_drawdown * 100.0,
            sharpe,
            win_rate_pct,
            num_trades: trades.len(),
            benchmark_return_pct,
            by_dial,
            by_year,
            equity_curve,
            trades,
        },
        n_used,
        n_skipped,
        chotbong_fallbacks,
    ))
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn collect_book_dates(books_dir: &Path) -> Result<Vec<i32>, String> {
    let entries =
        std::fs::read_dir(books_dir).map_err(|e| format!("read books_dir: {e}"))?;

    let mut dates = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".json") && let Ok(date) = name.trim_end_matches(".json").parse::<i32>() {
            dates.push(date);
        }
    }
    Ok(dates)
}

// ─── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_book(entries: Vec<(&str, f64, &str)>, exposure: f64, leverage: bool) -> AgentBook {
        AgentBook {
            grade: None,
            catalyst: None,
            exposure,
            leverage,
            target_book: entries
                .into_iter()
                .map(|(sym, frac, stop)| BookEntry {
                    symbol: sym.to_string(),
                    weight_frac: frac,
                    stop: match stop {
                        "Sma5" => StopStr::Sma5,
                        "Sma10" => StopStr::Sma10,
                        _ => StopStr::Sma20,
                    },
                    reason: Some("test".to_string()),
                })
                .collect(),
            avoid: vec![],
            rationale: None,
            _meta: BookMeta { date: Some(20260101) },
        }
    }

    #[test]
    fn test_diff_to_orders_new_entry() {
        // Nothing held, one target → one new Candidate.
        let held: HashMap<String, f64> = HashMap::new();
        let book = make_book(vec![("005930", 1.0, "Sma20")], 0.8, false);
        let target = book_to_weights(&book);
        assert!((target["005930"] - 0.8).abs() < 1e-9);

        let (actions, candidates) = diff_to_orders(&held, &target, &book);
        assert!(actions.is_empty());
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].symbol, "005930");
        assert!((candidates[0].weight - 0.8).abs() < 1e-9);
    }

    #[test]
    fn test_diff_to_orders_exit_dropped() {
        // Holding A, target has only B → A exits, B is new entry.
        let mut held: HashMap<String, f64> = HashMap::new();
        held.insert("000000".to_string(), 0.5);

        let book = make_book(vec![("999999", 1.0, "Sma10")], 0.6, false);
        let target = book_to_weights(&book);

        let (actions, candidates) = diff_to_orders(&held, &target, &book);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].symbol, "000000");
        assert!(matches!(actions[0].kind, ActionKind::Exit));
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].symbol, "999999");
    }

    #[test]
    fn test_diff_to_orders_no_churn_within_band() {
        // Held 0.50, target 0.52 → drift 0.02 < 0.05 → no action.
        let mut held: HashMap<String, f64> = HashMap::new();
        held.insert("005930".to_string(), 0.50);

        let book = make_book(vec![("005930", 1.0, "Sma20")], 0.52, false);
        let target = book_to_weights(&book);
        // target["005930"] = 0.52

        let (actions, candidates) = diff_to_orders(&held, &target, &book);
        assert!(actions.is_empty(), "no action within churn band");
        assert!(candidates.is_empty(), "no candidate within churn band");
    }

    #[test]
    fn test_diff_to_orders_reduce() {
        // Held 0.70, target 0.40 → drift -0.30 < -0.05 → Reduce.
        let mut held: HashMap<String, f64> = HashMap::new();
        held.insert("005930".to_string(), 0.70);

        let book = make_book(vec![("005930", 1.0, "Sma20")], 0.40, false);
        let target = book_to_weights(&book);

        let (actions, candidates) = diff_to_orders(&held, &target, &book);
        assert_eq!(actions.len(), 1);
        assert!(matches!(actions[0].kind, ActionKind::Reduce { to_weight } if (to_weight - 0.40).abs() < 1e-9));
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_diff_to_orders_topup() {
        // Held 0.30, target 0.70 → drift 0.40 > 0.05 → Candidate with weight=drift.
        let mut held: HashMap<String, f64> = HashMap::new();
        held.insert("005930".to_string(), 0.30);

        let book = make_book(vec![("005930", 1.0, "Sma20")], 0.70, false);
        let target = book_to_weights(&book);

        let (actions, candidates) = diff_to_orders(&held, &target, &book);
        assert!(actions.is_empty());
        assert_eq!(candidates.len(), 1);
        let drift = 0.70 - 0.30;
        assert!((candidates[0].weight - drift).abs() < 1e-9, "top-up weight = drift");
    }

    #[test]
    fn test_book_to_weights_cap_no_leverage() {
        // exposure=1.5, leverage=false → sum capped at 1.0.
        let book = make_book(
            vec![("A", 0.6, "Sma20"), ("B", 0.4, "Sma20")],
            1.5,
            false,
        );
        let w = book_to_weights(&book);
        let sum: f64 = w.values().sum();
        assert!(sum <= 1.0 + 1e-9, "sum={sum} should be <= 1.0");
    }

    #[test]
    fn test_book_to_weights_cap_with_leverage() {
        // exposure=1.5, leverage=true → sum capped at min(1.5, 1.3) = 1.3.
        let book = make_book(
            vec![("A", 0.6, "Sma20"), ("B", 0.4, "Sma20")],
            1.5,
            true,
        );
        let w = book_to_weights(&book);
        let sum: f64 = w.values().sum();
        assert!(sum <= 1.3 + 1e-9, "sum={sum} should be <= 1.3");
    }

    // ─── Chotbong tests ───────────────────────────────────────────────────────

    /// Build a minimal chotbong parquet in a temp dir and verify load_chotbong
    /// returns the expected price for a known (date, symbol).
    #[test]
    fn test_load_chotbong_roundtrip() {
        use arrow::array::{Int32Array, Int64Array, StringArray};
        use arrow::datatypes::{DataType, Field, Schema};
        use arrow::record_batch::RecordBatch;
        use parquet::arrow::ArrowWriter;
        use std::sync::Arc;

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("chotbong.parquet");

        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("symbol", DataType::Utf8, false),
            Field::new("chotbong", DataType::Int64, false),
        ]));
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int32Array::from(vec![20260317_i32, 20260317_i32, 20260318_i32])),
                Arc::new(StringArray::from(vec!["001720", "005930", "001720"])),
                Arc::new(Int64Array::from(vec![202000_i64, 85000_i64, 203500_i64])),
            ],
        )
        .unwrap();
        let file = std::fs::File::create(&path).unwrap();
        let mut w = ArrowWriter::try_new(file, schema, None).unwrap();
        w.write(&batch).unwrap();
        w.close().unwrap();

        let map = load_chotbong(&path).expect("load_chotbong should succeed");
        assert_eq!(map.len(), 3);
        assert_eq!(
            map.get(&(20260317, "001720".to_string())),
            Some(&202000),
            "known price must match"
        );
        assert_eq!(
            map.get(&(20260317, "005930".to_string())),
            Some(&85000),
        );
        assert_eq!(
            map.get(&(20260318, "001720".to_string())),
            Some(&203500),
        );
        // Unknown key returns None.
        assert!(map.get(&(20260319, "001720".to_string())).is_none());
    }

    /// Verify that execute_entries_at uses the override price, not row.open,
    /// and that a missing symbol falls back to open and increments fallback_count.
    #[test]
    fn test_execute_entries_at_uses_override_price() {
        use std::collections::BTreeMap;
        use krx_view::DayRow;
        use crate::backtest::{execute_entries_at, Trade};
        use crate::{Candidate, EntryPlan, Portfolio, TrailLine};

        // Build a minimal snap with one symbol, open=100_000, close=110_000.
        let row = DayRow {
            symbol: "001720".to_string(),
            name: "Test".to_string(),
            market: "KOSPI".to_string(),
            open: 100_000,
            high: 110_000,
            low:  90_000,
            close: 110_000,
            change_ratio: 5.0,
            volume: 1000,
            amount: 100_000_000,
            market_cap: 1_000_000_000,
            shares: 10_000,
            rank: 1,
        };
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        snap.insert("001720".to_string(), row);

        // Override price for 001720: 95_000 (the 첫봉 price, below open).
        let mut price_override: BTreeMap<String, i64> = BTreeMap::new();
        price_override.insert("001720".to_string(), 95_000);

        let candidates = vec![Candidate {
            symbol: "001720".to_string(),
            score: 0.0,
            weight: 0.5,
            entry: EntryPlan { at_next_open: true },
            stop: TrailLine::Sma20,
            reasons: vec![],
        }];

        let mut portfolio = Portfolio::new(100_000_000);
        let mut trades: Vec<Trade> = Vec::new();
        let mut fallbacks: usize = 0;

        execute_entries_at(
            &mut portfolio,
            &candidates,
            &snap,
            &price_override,
            &mut fallbacks,
            &mut trades,
            20260318,
            100_000_000,
            false, // allow_topup=false (fresh entry)
        );

        assert_eq!(fallbacks, 0, "001720 had an override; no fallback expected");
        assert_eq!(trades.len(), 1, "one buy trade expected");
        let trade = &trades[0];
        // Fill price = 95_000 * 1.003 = 95_285 (rounded).
        let expected_fill = (95_000_f64 * 1.003).round() as i64;
        assert_eq!(trade.fill_price, expected_fill, "fill must use override price");

        // Now test fallback: a symbol NOT in price_override → falls back to open.
        let candidates2 = vec![Candidate {
            symbol: "005930".to_string(),
            score: 0.0,
            weight: 0.1,
            entry: EntryPlan { at_next_open: true },
            stop: TrailLine::Sma20,
            reasons: vec![],
        }];
        // Add the row to snap.
        let row2 = DayRow {
            symbol: "005930".to_string(),
            name: "Samsung".to_string(),
            market: "KOSPI".to_string(),
            open: 80_000,
            high: 82_000,
            low: 79_000,
            close: 81_000,
            change_ratio: 1.0,
            volume: 5000,
            amount: 400_000_000,
            market_cap: 500_000_000_000,
            shares: 6_000_000,
            rank: 1,
        };
        snap.insert("005930".to_string(), row2);

        let mut fallbacks2: usize = 0;
        execute_entries_at(
            &mut portfolio,
            &candidates2,
            &snap,
            &price_override, // 005930 not in this map
            &mut fallbacks2,
            &mut trades,
            20260318,
            100_000_000,
            false,
        );
        assert_eq!(fallbacks2, 1, "005930 missing from override → fallback to open");
        let trade2 = &trades[1];
        let expected_fill2 = (80_000_f64 * 1.003).round() as i64;
        assert_eq!(trade2.fill_price, expected_fill2, "fallback fill must use row.open");
    }
}
