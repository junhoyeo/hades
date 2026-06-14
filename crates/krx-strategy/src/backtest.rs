//! Portfolio backtester.
//!
//! Iterates trading days from `start` to `end` using a clamped view per day.
//! Each day T: run decide(T) → execute actions/entries at T+1 open.
//!
//! Execution realism (spec §5.3):
//!   - Limit-up skip: if T+1 open == T+1 high == T+1 low AND change >= +29%,
//!     the stock is locked limit-up — the fill is unfillable; skip the entry.
//!   - Slippage: +0.3% on buys, -0.3% on sells.
//!   - Commission: 0.05% per side (round-trip 0.10%).
//!   - Tax: 0.15% on sells only.
//!   - All costs are applied to the fill price.

use std::collections::HashMap;
use std::path::Path;

use krx_signals::SectorMap;
use krx_view::{calendar::CalendarView, clamp, series::ClampedSeries, MarketView, ParquetMarketView};
use serde::Serialize;

use crate::{
    decide, Action, ActionKind, Aux, Candidate, Portfolio, Position, StrategyConfig,
};

// ─── Execution constants (with provenance comments) ──────────────────────────

/// Buy slippage: +0.3% on top of the open price.
/// Provenance: spec §5.3 "fills at or worse than the open".
const SLIPPAGE_BUY: f64 = 0.003;

/// Sell slippage: -0.3% below the open price.
const SLIPPAGE_SELL: f64 = 0.003;

/// Commission per side: 0.05%.
/// Provenance: spec §5.3 "0.05% + tax 0.15% on sells".
const COMMISSION: f64 = 0.0005;

/// Securities transaction tax on sells: 0.15%.
const TAX_SELL: f64 = 0.0015;

/// Limit-up proxy threshold: change_ratio >= +29% with open==high==low.
/// Provenance: spec §5.3 "open == high == low AND change >= +29%".
const LIMIT_UP_CHANGE: f64 = 29.0;

// ─── Trade record ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct Trade {
    pub date: i32,
    pub symbol: String,
    pub side: String, // "buy" | "sell"
    pub shares: i64,
    pub fill_price: i64,
    pub gross: i64,
    pub cost: i64,
    pub net: i64,
    pub pnl: Option<i64>, // only for sells (vs entry_price)
}

// ─── Daily snapshot ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct DailyMark {
    pub date: i32,
    pub equity: i64,
    pub cash: i64,
    pub dial: String,
}

// ─── Backtest result ──────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct BacktestResult {
    pub start: i32,
    pub end: i32,
    pub initial_equity: i64,
    pub final_equity: i64,
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe: f64,
    pub win_rate_pct: f64,
    pub num_trades: usize,
    pub benchmark_return_pct: f64,
    /// Breakdown by regime dial.
    pub by_dial: HashMap<String, DialStats>,
    /// Breakdown by year.
    pub by_year: HashMap<i32, YearStats>,
    pub equity_curve: Vec<DailyMark>,
    pub trades: Vec<Trade>,
}

#[derive(Debug, Default, Serialize)]
pub struct DialStats {
    pub days: usize,
    pub trades: usize,
    pub total_pnl: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct YearStats {
    pub start_equity: i64,
    pub end_equity: i64,
    pub trades: usize,
    pub return_pct: f64,
}

// ─── Check limit-up ──────────────────────────────────────────────────────────

/// Returns true if the bar looks like a locked limit-up (unfillable).
/// Provenance: spec §5.3 skip condition.
fn is_limit_up(open: i64, high: i64, low: i64, change_ratio: f64) -> bool {
    open == high && open == low && change_ratio >= LIMIT_UP_CHANGE
}

// ─── Execute one day's fills at T+1 open ─────────────────────────────────────

fn execute_day(
    portfolio: &mut Portfolio,
    actions: &[Action],
    candidates: &[Candidate],
    entry_snap: &std::collections::BTreeMap<String, krx_view::DayRow>,
    trades: &mut Vec<Trade>,
    exec_date: i32,
    equity_before: i64,
) {
    execute_exits(portfolio, actions, entry_snap, trades, exec_date, equity_before);
    execute_entries(portfolio, candidates, entry_snap, trades, exec_date, equity_before, false, false);
}

/// Exit / reduce / cut-leverage fills (at the snapshot open).
pub(crate) fn execute_exits(
    portfolio: &mut Portfolio,
    actions: &[Action],
    entry_snap: &std::collections::BTreeMap<String, krx_view::DayRow>,
    trades: &mut Vec<Trade>,
    exec_date: i32,
    equity_before: i64,
) {
    let mut exited: HashMap<String, i64> = HashMap::new(); // symbol → entry_price

    for action in actions {
        match &action.kind {
            ActionKind::Exit => {
                let sym = &action.symbol;
                if let Some(pos_idx) =
                    portfolio.positions.iter().position(|p| &p.symbol == sym)
                {
                    let pos = portfolio.positions.remove(pos_idx);
                    if let Some(row) = entry_snap.get(sym.as_str()) {
                        // Skip limit-up sells? (rare; we still allow exits on limit-up).
                        let fill_raw = row.open as f64 * (1.0 - SLIPPAGE_SELL);
                        let fill = fill_raw.round() as i64;
                        let gross = pos.shares * fill;
                        let cost = ((gross as f64) * (COMMISSION + TAX_SELL)).round() as i64;
                        let net = gross - cost;
                        let pnl = (fill - pos.entry_price) * pos.shares - cost;
                        portfolio.cash += net;
                        trades.push(Trade {
                            date: exec_date,
                            symbol: sym.clone(),
                            side: "sell".to_string(),
                            shares: pos.shares,
                            fill_price: fill,
                            gross,
                            cost,
                            net,
                            pnl: Some(pnl),
                        });
                        exited.insert(sym.clone(), pos.entry_price);
                    }
                }
            }
            ActionKind::Reduce { to_weight } => {
                let sym = &action.symbol;
                if let Some(pos) = portfolio.positions.iter_mut().find(|p| &p.symbol == sym) {
                    if let Some(row) = entry_snap.get(sym.as_str()) {
                        let current_value = pos.shares * row.open;
                        let target_value =
                            (equity_before as f64 * to_weight).round() as i64;
                        if target_value < current_value {
                            let sell_value = current_value - target_value;
                            let fill_raw = row.open as f64 * (1.0 - SLIPPAGE_SELL);
                            let fill = fill_raw.round() as i64;
                            let shares_to_sell = (sell_value / fill).max(0);
                            if shares_to_sell > 0 {
                                let gross = shares_to_sell * fill;
                                let cost =
                                    ((gross as f64) * (COMMISSION + TAX_SELL)).round() as i64;
                                let net = gross - cost;
                                let pnl = (fill - pos.entry_price) * shares_to_sell - cost;
                                pos.shares -= shares_to_sell;
                                portfolio.cash += net;
                                trades.push(Trade {
                                    date: exec_date,
                                    symbol: sym.clone(),
                                    side: "sell-reduce".to_string(),
                                    shares: shares_to_sell,
                                    fill_price: fill,
                                    gross,
                                    cost,
                                    net,
                                    pnl: Some(pnl),
                                });
                            }
                        }
                    }
                }
            }
            ActionKind::CutLeverage => {
                portfolio.leverage_on = false;
            }
        }
    }

}

/// Entry fills with an explicit per-symbol price override map.
///
/// `price_override`: symbol → fill price (e.g. 첫봉 price). When a symbol is
/// absent from the map, falls back to `row.open`. Limit-up skip, slippage,
/// and commission are identical to `execute_entries`. Exits always stay at
/// T+1 open regardless of which entry variant is used.
///
/// `fallback_count`: incremented for each symbol that falls back to open.
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_entries_at(
    portfolio: &mut Portfolio,
    candidates: &[Candidate],
    entry_snap: &std::collections::BTreeMap<String, krx_view::DayRow>,
    price_override: &std::collections::BTreeMap<String, i64>,
    fallback_count: &mut usize,
    trades: &mut Vec<Trade>,
    exec_date: i32,
    equity_before: i64,
    allow_topup: bool,
) {
    for cand in candidates {
        if !cand.entry.at_next_open {
            continue;
        }
        let sym = &cand.symbol;

        let held = portfolio.positions.iter().any(|p| &p.symbol == sym);
        if held && !allow_topup {
            continue;
        }

        let Some(row) = entry_snap.get(sym.as_str()) else { continue };

        // Limit-up skip — UNFILLABLE.
        if is_limit_up(row.open, row.high, row.low, row.change_ratio) {
            continue;
        }

        // Use override price if present; else fall back to open and count it.
        let entry_px = if let Some(&px) = price_override.get(sym.as_str()) {
            px
        } else {
            *fallback_count += 1;
            row.open
        };

        let fill_raw = entry_px as f64 * (1.0 + SLIPPAGE_BUY);
        let fill = fill_raw.round() as i64;
        if fill <= 0 {
            continue;
        }

        let target_value = (equity_before as f64 * cand.weight).round() as i64;
        let target_value = target_value.min(portfolio.cash);
        if target_value < fill {
            continue;
        }

        let shares = target_value / fill;
        if shares <= 0 {
            continue;
        }

        let gross = shares * fill;
        let cost = ((gross as f64) * COMMISSION).round() as i64;
        let net_cost = gross + cost;

        if net_cost > portfolio.cash {
            continue;
        }

        portfolio.cash -= net_cost;
        if let Some(pos) = portfolio.positions.iter_mut().find(|p| &p.symbol == sym) {
            let basis = pos.entry_price * pos.shares + fill * shares;
            pos.shares += shares;
            pos.entry_price = (basis as f64 / pos.shares as f64).round() as i64;
        } else {
            let theme = krx_signals::SectorMap::default().sector_of(sym).map(|s| s.to_string());
            portfolio.positions.push(Position {
                symbol: sym.clone(),
                shares,
                entry_price: fill,
                entry_date: exec_date,
                trail: cand.stop.clone(),
                theme,
            });
        }
        trades.push(Trade {
            date: exec_date,
            symbol: sym.clone(),
            side: "buy".to_string(),
            shares,
            fill_price: fill,
            gross,
            cost,
            net: -(net_cost),
            pnl: None,
        });
    }
}

/// Entry fills. `fill_close=true` fills at the snapshot CLOSE (same-day
/// intraday-entry proxy for the ablation); false fills at the OPEN (next day).
pub(crate) fn execute_entries(
    portfolio: &mut Portfolio,
    candidates: &[Candidate],
    entry_snap: &std::collections::BTreeMap<String, krx_view::DayRow>,
    trades: &mut Vec<Trade>,
    exec_date: i32,
    equity_before: i64,
    fill_close: bool,
    allow_topup: bool,
) {
    for cand in candidates {
        if !cand.entry.at_next_open {
            continue;
        }
        let sym = &cand.symbol;

        // A held symbol here means either (a) the agent target-weight rebalance
        // wants a TOP-UP (allow_topup=true → add below), or (b) the main
        // backtest re-proposed a held name (e.g. S4 re-emits an ATH-gap leader
        // it doesn't filter). The main backtest must stay byte-identical to the
        // validated baseline, so it SKIPS held re-entries (allow_topup=false).
        let held = portfolio.positions.iter().any(|p| &p.symbol == sym);
        if held && !allow_topup {
            continue;
        }

        let Some(row) = entry_snap.get(sym.as_str()) else { continue };

        // Limit-up skip — UNFILLABLE.
        // Provenance: spec §5.3 locked limit-up proxy.
        if is_limit_up(row.open, row.high, row.low, row.change_ratio) {
            continue;
        }

        let entry_px = if fill_close { row.close } else { row.open };
        let fill_raw = entry_px as f64 * (1.0 + SLIPPAGE_BUY);
        let fill = fill_raw.round() as i64;
        if fill <= 0 {
            continue;
        }

        // Position sizing: weight × current equity.
        let target_value = (equity_before as f64 * cand.weight).round() as i64;
        let target_value = target_value.min(portfolio.cash); // can't spend more than cash
        if target_value < fill {
            continue; // not enough cash for even one share
        }

        let shares = target_value / fill;
        if shares <= 0 {
            continue;
        }

        let gross = shares * fill;
        let cost = ((gross as f64) * COMMISSION).round() as i64;
        let net_cost = gross + cost;

        if net_cost > portfolio.cash {
            continue; // not enough cash after commission
        }

        portfolio.cash -= net_cost;
        if let Some(pos) = portfolio.positions.iter_mut().find(|p| &p.symbol == sym) {
            // Top-up: weighted-average the entry price, add shares, keep the
            // original trail/theme/entry_date.
            let basis = pos.entry_price * pos.shares + fill * shares;
            pos.shares += shares;
            pos.entry_price = (basis as f64 / pos.shares as f64).round() as i64;
        } else {
            let theme = krx_signals::SectorMap::default().sector_of(sym).map(|s| s.to_string());
            portfolio.positions.push(Position {
                symbol: sym.clone(),
                shares,
                entry_price: fill,
                entry_date: exec_date,
                trail: cand.stop.clone(),
                theme,
            });
        }
        trades.push(Trade {
            date: exec_date,
            symbol: sym.clone(),
            side: "buy".to_string(),
            shares,
            fill_price: fill,
            gross,
            cost,
            net: -(net_cost),
            pnl: None,
        });
    }
}

// ─── Benchmark ───────────────────────────────────────────────────────────────

/// Compute mcap-weighted buy-and-hold return over the same date window.
pub(crate) fn benchmark_return(
    view: &ParquetMarketView,
    start: i32,
    end: i32,
) -> f64 {
    // Find the first trading day >= start and last <= end.
    let days = view.trading_days(usize::MAX);
    let start_day = days.iter().find(|&&d| d >= start).copied();
    let end_day = days.iter().rev().find(|&&d| d <= end).copied();
    let (Some(s), Some(e)) = (start_day, end_day) else { return 0.0 };
    if s == e {
        return 0.0;
    }
    let Ok(snap0) = view.snapshot(s) else { return 0.0 };
    let Ok(snap1) = view.snapshot(e) else { return 0.0 };
    let mut w_then = 0f64;
    let mut w_now = 0f64;
    for (sym, r1) in snap1 {
        if let Some(r0) = snap0.get(sym.as_str()) {
            if r0.close > 0 && r0.shares > 0 {
                let wt = (r0.shares as f64) * (r0.close as f64);
                w_then += wt;
                w_now += (r0.shares as f64) * (r1.close as f64);
            }
        }
    }
    if w_then > 0.0 { (w_now / w_then - 1.0) * 100.0 } else { 0.0 }
}

// ─── Main backtest runner ─────────────────────────────────────────────────────

pub struct BacktestConfig {
    pub start: i32,
    pub end: i32,
    pub initial_equity: i64,
    pub strategy: StrategyConfig,
    /// Entry-timing ablation: true = fill entries at T CLOSE (same-day,
    /// intraday-entry proxy); false = T+1 OPEN (baseline). Exits always T+1 open.
    pub entry_at_close: bool,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            start: 20230701,
            end: 20251231,
            initial_equity: 100_000_000, // ₩1억
            strategy: StrategyConfig::default(),
            entry_at_close: false,
        }
    }
}

pub fn run_backtest(
    data_dir: &Path,
    sector_map_path: &Path,
    ewy_path: Option<&Path>,
    cfg: BacktestConfig,
) -> Result<BacktestResult, String> {
    // Open the full view anchored at end.
    let view =
        ParquetMarketView::open(data_dir, cfg.end).map_err(|e| format!("open view: {e}"))?;

    let sector_map = SectorMap::from_json_file(sector_map_path)
        .map_err(|e| format!("sector map: {e}"))?;

    let _ewy_series: Option<ClampedSeries> = ewy_path
        .and_then(|p| ClampedSeries::open(p, cfg.end).ok());

    let calendar: Option<CalendarView> = CalendarView::open(data_dir, cfg.end).ok();

    // Trading days in [start, end].
    let all_days: Vec<i32> = view
        .trading_days(usize::MAX)
        .into_iter()
        .filter(|&d| d >= cfg.start && d <= cfg.end)
        .collect();

    if all_days.is_empty() {
        return Err("no trading days in range".to_string());
    }

    let mut portfolio = Portfolio::new(cfg.initial_equity);
    let mut equity_curve: Vec<DailyMark> = Vec::with_capacity(all_days.len());
    let mut trades: Vec<Trade> = Vec::new();
    let mut by_dial: HashMap<String, DialStats> = HashMap::new();
    let mut by_year: HashMap<i32, YearStats> = HashMap::new();

    let initial_equity = cfg.initial_equity;
    let mut peak_equity = initial_equity as f64;
    let mut max_drawdown = 0.0f64;
    let mut daily_returns: Vec<f64> = Vec::new();
    let mut prev_equity = initial_equity as f64;

    for (day_idx, &t) in all_days.iter().enumerate() {
        // Build clamped view for T.
        let clamped = clamp(&view, t).map_err(|e| format!("clamp({t}): {e}"))?;

        // Build EWY clamped series anchored at T.
        let ewy_clamped: Option<ClampedSeries> = ewy_path
            .and_then(|p| ClampedSeries::open(p, t).ok());

        // Build calendar clamped (it's not PIT-clamped by design, but we rebind as_of).
        // CalendarView::open reads all events regardless.
        let cal_t: Option<CalendarView> = calendar
            .as_ref()
            .and_then(|_| CalendarView::open(data_dir, t).ok());

        let aux = Aux {
            sector_map: &sector_map,
            ewy_series: ewy_clamped.as_ref(),
            calendar: cal_t.as_ref(),
        };

        // Current equity (mark-to-market at T close).
        let snap_t = clamped.snapshot(t).ok();
        let price_of_t = |sym: &str| {
            snap_t.and_then(|s| s.get(sym)).map(|r| r.close)
        };
        let equity_t = portfolio.equity(price_of_t) as i64;

        // Run decide() at T close.
        let decision = decide(&clamped, &portfolio, &cfg.strategy, &aux);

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

        // Regime stats.
        let dial_key = format!("{:?}", decision.regime.dial);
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
            dial: dial_key,
        });

        // Entry-timing ablation: fill entries at T close (same-day proxy).
        if cfg.entry_at_close {
            if let Ok(snap_tc) = clamped.snapshot(t) {
                execute_entries(&mut portfolio, &decision.candidates, snap_tc, &mut trades, t, equity_t, true, false);
            }
        }

        // Execute at T+1 open.
        if day_idx + 1 < all_days.len() {
            let t1 = all_days[day_idx + 1];
            if let Ok(snap_t1) = view.snapshot(t1) {
                let trades_before = trades.len();
                if cfg.entry_at_close {
                    // entries already filled at T close; only exits at T+1 open.
                    execute_exits(&mut portfolio, &decision.actions, snap_t1, &mut trades, t1, equity_t);
                } else {
                    execute_day(
                        &mut portfolio,
                        &decision.actions,
                        &decision.candidates,
                        snap_t1,
                        &mut trades,
                        t1,
                        equity_t,
                    );
                }
                let new_trades = trades.len() - trades_before;
                let new_pnl: i64 = trades[trades_before..]
                    .iter()
                    .filter_map(|t| t.pnl)
                    .sum();
                if let Some(ds) = by_dial.get_mut(&format!("{:?}", decision.regime.dial)) {
                    ds.trades += new_trades;
                    ds.total_pnl += new_pnl;
                }
                if let Some(ys) = by_year.get_mut(&year) {
                    ys.trades += new_trades;
                }
                // Update sectors on new positions (apply sector_map).
                for pos in portfolio.positions.iter_mut() {
                    if pos.theme.is_none() {
                        pos.theme = sector_map.sector_of(&pos.symbol).map(|s| s.to_string());
                    }
                }
            }
        }
    }

    // Final equity.
    let last_day = *all_days.last().unwrap();
    let snap_last = view.snapshot(last_day).ok();
    let price_of_last = |sym: &str| {
        snap_last.and_then(|s| s.get(sym)).map(|r| r.close)
    };
    let final_equity = portfolio.equity(price_of_last) as i64;

    // Performance metrics.
    let trading_years = {
        let start_d = all_days[0];
        let end_d = *all_days.last().unwrap();
        let _days_elapsed = (end_d - start_d) as f64; // crude calendar days
        // Convert YYYYMMDD difference to approximate years.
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

    let total_return_pct =
        (final_equity as f64 / initial_equity as f64 - 1.0) * 100.0;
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
    let year_equities: Vec<(i32, i64)> = {
        let mut v: Vec<_> = by_year.iter().map(|(&y, s)| (y, s.end_equity)).collect();
        v.sort_by_key(|(y, _)| *y);
        v
    };
    for (_, ys) in by_year.iter_mut() {
        if ys.start_equity > 0 {
            ys.return_pct =
                (ys.end_equity as f64 / ys.start_equity as f64 - 1.0) * 100.0;
        }
    }
    let _ = year_equities;

    // Benchmark.
    let benchmark_return_pct = benchmark_return(&view, cfg.start, cfg.end);

    Ok(BacktestResult {
        start: cfg.start,
        end: cfg.end,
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
    })
}
