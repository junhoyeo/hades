//! Signal-driven backtest engine for externally-supplied entry events.
//!
//! Unlike the strategy engines in [`crate::strategy`] (which *generate* their own
//! signals from price/volume), this engine takes an **arbitrary list of (date, symbol)
//! entry events** produced by an external system — e.g. analyst target-price upgrades,
//! consensus shifts, or any other discretionary signal — and simulates a cash-constrained
//! Korean spot-trading portfolio over them using daily OHLCV.
//!
//! This is the execution side of the "chat-driven backtest" feature: the caller decides
//! *which stocks to enter and when*; this engine decides *what that would have returned*,
//! applying slippage, commission and KRX transaction tax via [`KrwPortfolio`].
//!
//! # Semantics (v1)
//!
//! - **Entry timing**: a signal dated `D` enters on the *next* trading day after `D`
//!   (no look-ahead), at that day's open or close ([`EntryTiming`]).
//! - **Sizing**: available cash split equally across remaining open slots — gains and
//!   losses are reinvested, which is correct for sequential rebalancing as well as the
//!   initial basket.
//! - **One position per symbol**: a new signal for a symbol that already has an open
//!   position is skipped (recorded in `warnings`).
//! - **Exits** (checked the day *after* entry onward): intraday stop-loss / take-profit
//!   against the daily low/high; then a per-entry scheduled `exit_date` (rebalance) if
//!   set, otherwise a time-based exit after `hold_days`, both at the close.
//! - **Costs**: slippage (bps, both sides) + commission (bps, both sides) + sell tax
//!   (bps, sell side only), folded into [`KrwPortfolio::execute_entry`] / `execute_exit`.
//!
//! # Caveats (surfaced to callers — do not overstate results)
//!
//! - Daily bars only: intraday fills are approximated (stop/take fill at the trigger
//!   price, or the open on a gap).
//! - Survivorship: delisted symbols simply have no bars and their entries are skipped.
//! - Corporate actions: relies on the upstream OHLCV being adjusted.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::metrics::{DEFAULT_RISK_FREE_RATE_KOREA, calculate_sharpe_ratio, compute_returns};
use crate::portfolio::KrwPortfolio;
use krx_data::OHLCV;

/// When, relative to the next trading day, an entry order fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EntryTiming {
    /// Buy at the next trading day's open (default).
    #[default]
    NextOpen,
    /// Buy at the next trading day's close.
    NextClose,
}

fn default_weight() -> f64 {
    1.0
}

/// A single externally-supplied entry signal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalEntry {
    /// Date the signal was generated, `YYYYMMDD`. Execution is the next trading day.
    pub date: i32,
    /// Stock symbol, e.g. `"005930"`.
    pub asset: String,
    /// Relative priority when capacity is constrained (higher fills first). Default `1.0`.
    #[serde(default = "default_weight")]
    pub weight: f64,
    /// Optional scheduled exit date `YYYYMMDD`. When set, the position is closed on
    /// the first trading day on/after this date (a "rebalance" exit), overriding
    /// `hold_days`. Stop-loss / take-profit can still fire earlier. `None` falls back
    /// to `hold_days`. This is what makes arbitrary, explicit rebalancing expressible.
    #[serde(default)]
    pub exit_date: Option<i32>,
}

fn default_commission_bps() -> f64 {
    1.5 // ~0.015% per side (broker dependent)
}

fn default_sell_tax_bps() -> f64 {
    18.0 // KRX 거래세 ~0.18% (sell side); adjust per current rate
}

/// Configuration for [`run_signal_backtest`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalBacktestConfig {
    /// Trading days to hold before a time-based exit.
    pub hold_days: i32,
    /// Optional stop-loss as a positive percent (e.g. `3.0` = exit at -3%).
    #[serde(default)]
    pub stop_loss_pct: Option<f64>,
    /// Optional take-profit as a positive percent (e.g. `10.0` = exit at +10%).
    #[serde(default)]
    pub take_profit_pct: Option<f64>,
    /// Fill timing for entries.
    #[serde(default)]
    pub entry_timing: EntryTiming,
    /// Starting cash in KRW.
    pub initial_capital: i64,
    /// Maximum concurrent positions (also sets per-trade notional).
    pub max_positions: usize,
    /// Slippage in basis points, applied to both buys and sells.
    #[serde(default)]
    pub slippage_bps: f64,
    /// Commission in basis points, applied to both buys and sells.
    #[serde(default = "default_commission_bps")]
    pub commission_bps: f64,
    /// Transaction tax in basis points, applied to sells only.
    #[serde(default = "default_sell_tax_bps")]
    pub sell_tax_bps: f64,
}

/// A completed round-trip trade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosedTrade {
    pub asset: String,
    pub entry_date: i32,
    pub exit_date: i32,
    pub entry_price: i64,
    pub exit_price: i64,
    pub qty: i64,
    /// Net return after costs, percent.
    pub return_pct: f64,
    /// Net profit/loss after costs, KRW.
    pub pnl_krw: i64,
    /// One of `"stop"`, `"take"`, `"hold"`, `"eod"`.
    pub exit_reason: String,
    pub hold_days: i32,
}

/// A point on the daily equity curve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub date: i32,
    pub value: i64,
}

/// Result of a signal-driven backtest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalBacktestResult {
    pub initial_capital: i64,
    pub final_value: i64,
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe_ratio: f64,
    pub win_rate_pct: f64,
    pub num_trades: usize,
    pub num_entries_requested: usize,
    pub num_skipped: usize,
    pub avg_hold_days: f64,
    pub avg_trade_return_pct: f64,
    pub benchmark_return_pct: Option<f64>,
    pub excess_return_pct: Option<f64>,
    pub start_date: Option<i32>,
    pub end_date: Option<i32>,
    pub equity_curve: Vec<EquityPoint>,
    pub trades: Vec<ClosedTrade>,
    pub warnings: Vec<String>,
}

struct OpenPos {
    asset: String,
    asset_idx: usize,
    entry_date: i32,
    entry_cal_idx: usize,
    entry_price: i64,
    qty: i64,
    forced_exit_ci: Option<usize>,
}

#[inline]
fn eff_buy(price: i64, slippage_bps: f64) -> f64 {
    price as f64 * (1.0 + slippage_bps / 10_000.0)
}

#[inline]
fn eff_sell(price: i64, slippage_bps: f64) -> f64 {
    price as f64 * (1.0 - slippage_bps / 10_000.0)
}

/// Runs a signal-driven portfolio backtest.
///
/// # Arguments
///
/// * `entries` - Externally-supplied entry signals (any order).
/// * `prices` - Per-symbol daily bars, each sorted ascending by date.
/// * `calendar` - The master trading calendar (ascending, unique `YYYYMMDD`); used to
///   resolve "the next trading day" and to advance the simulation. Typically the
///   benchmark's (KODEX200) trading days.
/// * `benchmark` - Optional benchmark bars (e.g. KODEX200) for buy-and-hold comparison.
/// * `cfg` - Backtest configuration.
pub fn run_signal_backtest(
    entries: &[SignalEntry],
    prices: &HashMap<String, Vec<OHLCV>>,
    calendar: &[i32],
    benchmark: Option<&[OHLCV]>,
    cfg: &SignalBacktestConfig,
) -> SignalBacktestResult {
    let mut warnings: Vec<String> = Vec::new();
    let mut num_executed_entries: usize = 0;
    let num_entries_requested = entries.len();

    // --- Guard rails -------------------------------------------------------
    if calendar.is_empty()
        || cfg.max_positions == 0
        || cfg.initial_capital <= 0
        || cfg.hold_days <= 0
    {
        warnings.push("invalid_config_or_empty_calendar".to_string());
        return empty_result(cfg.initial_capital, num_entries_requested, warnings);
    }

    // --- Per-symbol date -> bar index, and stable asset indices ------------
    let mut bar_index: HashMap<&str, HashMap<i32, usize>> = HashMap::new();
    for (sym, bars) in prices {
        let mut m = HashMap::with_capacity(bars.len());
        for (i, b) in bars.iter().enumerate() {
            m.insert(b.date, i);
        }
        bar_index.insert(sym.as_str(), m);
    }
    let mut asset_idx: HashMap<String, usize> = HashMap::new();
    let mut next_idx = 0usize;
    let idx_of = |asset: &str, asset_idx: &mut HashMap<String, usize>, next: &mut usize| -> usize {
        if let Some(&i) = asset_idx.get(asset) {
            i
        } else {
            let i = *next;
            *next += 1;
            asset_idx.insert(asset.to_string(), i);
            i
        }
    };

    // Calendar date -> position helper.
    let cal_pos: HashMap<i32, usize> = calendar.iter().enumerate().map(|(i, &d)| (d, i)).collect();

    // --- Resolve each signal to its execution calendar index ---------------
    // execution day = first calendar day strictly greater than the signal date.
    let mut entries_by_calidx: HashMap<usize, Vec<(String, f64, Option<usize>)>> = HashMap::new();
    for e in entries {
        if !prices.contains_key(&e.asset) {
            warnings.push(format!("no_price_data:{}", e.asset));
            continue;
        }
        // binary search for first calendar day > e.date
        let exec = match calendar.partition_point(|&d| d <= e.date) {
            p if p < calendar.len() => p,
            _ => {
                warnings.push(format!("signal_after_data_end:{}@{}", e.asset, e.date));
                continue;
            }
        };
        let exec_date = calendar[exec];
        // ensure the symbol actually traded on the execution day
        if bar_index
            .get(e.asset.as_str())
            .and_then(|m| m.get(&exec_date))
            .is_none()
        {
            warnings.push(format!("no_bar_on_exec_day:{}@{}", e.asset, exec_date));
            continue;
        }
        // Optional scheduled exit -> first calendar index on/after exit_date.
        // Must be strictly after the execution day, else the position would close
        // the same day it opens (handled by the entry_cal_idx < ci exit guard anyway).
        let forced_exit_ci = e.exit_date.and_then(|xd| {
            let p = calendar.partition_point(|&day| day < xd);
            if p < calendar.len() {
                Some(p.max(exec + 1))
            } else {
                None
            }
        });
        entries_by_calidx.entry(exec).or_default().push((
            e.asset.clone(),
            e.weight,
            forced_exit_ci,
        ));
    }
    // higher weight fills first within a day
    for v in entries_by_calidx.values_mut() {
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    }

    // --- Simulation --------------------------------------------------------
    let mut portfolio = KrwPortfolio::new(cfg.initial_capital);
    let mut open: HashMap<usize, OpenPos> = HashMap::new();
    let mut open_assets: HashSet<String> = HashSet::new();
    let mut last_close: HashMap<usize, i64> = HashMap::new();
    let mut trades: Vec<ClosedTrade> = Vec::new();
    let mut equity_curve: Vec<EquityPoint> = Vec::new();

    // Only simulate from the first execution day onward (skip leading idle days).
    let first_exec = entries_by_calidx.keys().copied().min();
    let Some(start_ci) = first_exec else {
        warnings.push("no_executable_entries".to_string());
        return empty_result(cfg.initial_capital, num_entries_requested, warnings);
    };

    for ci in start_ci..calendar.len() {
        let d = calendar[ci];

        // 1) EXITS — only for positions entered on an earlier day.
        let mut to_exit: Vec<(usize, i64, &'static str)> = Vec::new();
        for (&idx, pos) in open.iter() {
            if pos.entry_cal_idx >= ci {
                continue;
            }
            let Some(&bi) = bar_index.get(pos.asset.as_str()).and_then(|m| m.get(&d)) else {
                continue; // no bar today (halt); revisit next day
            };
            let bar = &prices[&pos.asset][bi];
            let stop_price = cfg
                .stop_loss_pct
                .map(|p| (pos.entry_price as f64 * (1.0 - p / 100.0)) as i64);
            let take_price = cfg
                .take_profit_pct
                .map(|p| (pos.entry_price as f64 * (1.0 + p / 100.0)) as i64);

            if let Some(sp) = stop_price {
                if bar.low <= sp {
                    let fill = if bar.open <= sp { bar.open } else { sp };
                    to_exit.push((idx, fill, "stop"));
                    continue;
                }
            }
            if let Some(tp) = take_price {
                if bar.high >= tp {
                    let fill = if bar.open >= tp { bar.open } else { tp };
                    to_exit.push((idx, fill, "take"));
                    continue;
                }
            }
            // Scheduled (rebalance) exit overrides hold_days; otherwise time-based.
            match pos.forced_exit_ci {
                Some(fci) => {
                    if ci >= fci {
                        to_exit.push((idx, bar.close, "rebal"));
                    }
                }
                None => {
                    if ci >= pos.entry_cal_idx + cfg.hold_days as usize {
                        to_exit.push((idx, bar.close, "hold"));
                    }
                }
            }
        }
        for (idx, exit_price, reason) in to_exit {
            let pos = open.remove(&idx).expect("present");
            open_assets.remove(&pos.asset);
            let sell_comm = (eff_sell(exit_price, cfg.slippage_bps)
                * pos.qty as f64
                * (cfg.commission_bps + cfg.sell_tax_bps)
                / 10_000.0)
                .round() as i64;
            portfolio.execute_exit(idx, exit_price, sell_comm, cfg.slippage_bps);
            record_trade(&mut trades, &pos, exit_price, d, reason, &cal_pos, cfg);
            last_close.insert(idx, exit_price);
        }

        // 2) ENTRIES scheduled for today.
        if let Some(list) = entries_by_calidx.get(&ci) {
            for (asset, _w, forced_exit_ci) in list {
                if open.len() >= cfg.max_positions {
                    warnings.push(format!("capacity_full_skip:{}@{}", asset, d));
                    continue;
                }
                if open_assets.contains(asset) {
                    warnings.push(format!("already_open_skip:{}@{}", asset, d));
                    continue;
                }
                let Some(&bi) = bar_index.get(asset.as_str()).and_then(|m| m.get(&d)) else {
                    continue;
                };
                let bar = &prices[asset][bi];
                let entry_price = match cfg.entry_timing {
                    EntryTiming::NextOpen => bar.open,
                    EntryTiming::NextClose => bar.close,
                };
                if entry_price <= 0 {
                    continue;
                }
                // Size off available cash split across the remaining open slots, so the
                // order never exceeds cash AND gains/losses are reinvested (correct for
                // sequential rebalancing, not just the initial basket). Effective buy
                // price (incl. slippage) + commission headroom keeps it affordable.
                let slots_left = cfg.max_positions.saturating_sub(open.len()).max(1);
                let budget = portfolio.cash / slots_left as i64;
                let unit_cost =
                    eff_buy(entry_price, cfg.slippage_bps) * (1.0 + cfg.commission_bps / 10_000.0);
                let qty = if unit_cost > 0.0 {
                    (budget as f64 / unit_cost).floor() as i64
                } else {
                    0
                };
                if qty <= 0 {
                    warnings.push(format!("notional_too_small:{}@{}", asset, d));
                    continue;
                }
                let idx = idx_of(asset, &mut asset_idx, &mut next_idx);
                let buy_comm =
                    (eff_buy(entry_price, cfg.slippage_bps) * qty as f64 * cfg.commission_bps
                        / 10_000.0)
                        .round() as i64;
                let ok = portfolio.execute_entry(idx, entry_price, qty, buy_comm, cfg.slippage_bps);
                if !ok {
                    warnings.push(format!("insufficient_cash_skip:{}@{}", asset, d));
                    continue;
                }
                last_close.insert(idx, entry_price);
                open_assets.insert(asset.clone());
                open.insert(
                    idx,
                    OpenPos {
                        asset: asset.clone(),
                        asset_idx: idx,
                        entry_date: d,
                        entry_cal_idx: ci,
                        entry_price,
                        qty,
                        forced_exit_ci: *forced_exit_ci,
                    },
                );
                num_executed_entries += 1;
            }
        }

        // 3) MARK TO MARKET (daily close, fallback to last known price).
        for (&idx, pos) in open.iter() {
            if let Some(&bi) = bar_index.get(pos.asset.as_str()).and_then(|m| m.get(&d)) {
                last_close.insert(idx, prices[&pos.asset][bi].close);
            }
        }
        let positions_value: i64 = open
            .values()
            .map(|p| p.qty * *last_close.get(&p.asset_idx).unwrap_or(&p.entry_price))
            .sum();
        equity_curve.push(EquityPoint {
            date: d,
            value: portfolio.cash + positions_value,
        });

        if open.is_empty() && ci >= *entries_by_calidx.keys().max().unwrap_or(&ci) {
            // all signals consumed and no open positions: stop early.
            break;
        }
    }

    // Force-close any positions still open at the last seen price.
    let last_date = equity_curve
        .last()
        .map(|p| p.date)
        .unwrap_or(calendar[start_ci]);
    let leftover: Vec<usize> = open.keys().copied().collect();
    for idx in leftover {
        let pos = open.remove(&idx).expect("present");
        let exit_price = *last_close.get(&idx).unwrap_or(&pos.entry_price);
        let sell_comm = (eff_sell(exit_price, cfg.slippage_bps)
            * pos.qty as f64
            * (cfg.commission_bps + cfg.sell_tax_bps)
            / 10_000.0)
            .round() as i64;
        portfolio.execute_exit(idx, exit_price, sell_comm, cfg.slippage_bps);
        record_trade(
            &mut trades,
            &pos,
            exit_price,
            last_date,
            "eod",
            &cal_pos,
            cfg,
        );
    }

    // reflect forced liquidation in final equity point/metrics
    if let Some(last_point) = equity_curve.last_mut() {
        last_point.value = portfolio.cash;
    }

    // --- Metrics -----------------------------------------------------------
    let equity_f64: Vec<f64> = equity_curve.iter().map(|p| p.value as f64).collect();
    let final_value = equity_curve
        .last()
        .map(|p| p.value)
        .unwrap_or(portfolio.cash);
    let total_return_pct =
        (final_value - cfg.initial_capital) as f64 / cfg.initial_capital as f64 * 100.0;

    let n_days = equity_curve.len().max(1);
    let years = n_days as f64 / 252.0;
    let cagr_pct = if years > 0.0 && final_value > 0 && cfg.initial_capital > 0 {
        ((final_value as f64 / cfg.initial_capital as f64).powf(1.0 / years) - 1.0) * 100.0
    } else {
        0.0
    };

    let max_drawdown_pct = max_drawdown(&equity_f64) * 100.0;
    let daily_returns = compute_returns(&equity_f64);
    let sharpe_ratio = calculate_sharpe_ratio(&daily_returns, DEFAULT_RISK_FREE_RATE_KOREA, 252);

    let num_trades = trades.len();
    let wins = trades.iter().filter(|t| t.return_pct > 0.0).count();
    let win_rate_pct = if num_trades > 0 {
        wins as f64 / num_trades as f64 * 100.0
    } else {
        0.0
    };
    let avg_hold_days = if num_trades > 0 {
        trades.iter().map(|t| t.hold_days as f64).sum::<f64>() / num_trades as f64
    } else {
        0.0
    };
    let avg_trade_return_pct = if num_trades > 0 {
        trades.iter().map(|t| t.return_pct).sum::<f64>() / num_trades as f64
    } else {
        0.0
    };

    let start_date = equity_curve.first().map(|p| p.date);
    let end_date = equity_curve.last().map(|p| p.date);

    let benchmark_return_pct = benchmark.and_then(|bars| match (start_date, end_date) {
        (Some(s), Some(e)) => benchmark_buy_hold(bars, s, e),
        _ => None,
    });
    let excess_return_pct = benchmark_return_pct.map(|b| total_return_pct - b);

    let num_skipped = num_entries_requested.saturating_sub(num_executed_entries);

    SignalBacktestResult {
        initial_capital: cfg.initial_capital,
        final_value,
        total_return_pct,
        cagr_pct,
        max_drawdown_pct,
        sharpe_ratio,
        win_rate_pct,
        num_trades,
        num_entries_requested,
        num_skipped,
        avg_hold_days,
        avg_trade_return_pct,
        benchmark_return_pct,
        excess_return_pct,
        start_date,
        end_date,
        equity_curve,
        trades,
        warnings,
    }
}

#[allow(clippy::too_many_arguments)]
fn record_trade(
    trades: &mut Vec<ClosedTrade>,
    pos: &OpenPos,
    exit_price: i64,
    exit_date: i32,
    reason: &str,
    cal_pos: &HashMap<i32, usize>,
    cfg: &SignalBacktestConfig,
) {
    let entry_eff = eff_buy(pos.entry_price, cfg.slippage_bps);
    let exit_eff = eff_sell(exit_price, cfg.slippage_bps);
    let buy_comm = (entry_eff * pos.qty as f64 * cfg.commission_bps / 10_000.0).round();
    let sell_comm =
        (exit_eff * pos.qty as f64 * (cfg.commission_bps + cfg.sell_tax_bps) / 10_000.0).round();
    let pnl = (exit_eff - entry_eff) * pos.qty as f64 - buy_comm - sell_comm;
    let cost_basis = entry_eff * pos.qty as f64 + buy_comm;
    let return_pct = if cost_basis > 0.0 {
        pnl / cost_basis * 100.0
    } else {
        0.0
    };
    let hold_days = match (cal_pos.get(&pos.entry_date), cal_pos.get(&exit_date)) {
        (Some(&a), Some(&b)) => (b as i32 - a as i32).max(0),
        _ => 0,
    };
    trades.push(ClosedTrade {
        asset: pos.asset.clone(),
        entry_date: pos.entry_date,
        exit_date,
        entry_price: pos.entry_price,
        exit_price,
        qty: pos.qty,
        return_pct,
        pnl_krw: pnl.round() as i64,
        exit_reason: reason.to_string(),
        hold_days,
    });
}

/// Builds a zero-activity result (used for guard-rail early returns).
fn empty_result(
    initial_capital: i64,
    num_entries_requested: usize,
    warnings: Vec<String>,
) -> SignalBacktestResult {
    SignalBacktestResult {
        initial_capital,
        final_value: initial_capital,
        total_return_pct: 0.0,
        cagr_pct: 0.0,
        max_drawdown_pct: 0.0,
        sharpe_ratio: 0.0,
        win_rate_pct: 0.0,
        num_trades: 0,
        num_entries_requested,
        num_skipped: num_entries_requested,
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

/// Maximum drawdown of an equity curve as a positive fraction (0.10 = -10%).
fn max_drawdown(equity: &[f64]) -> f64 {
    let mut peak = f64::MIN;
    let mut mdd = 0.0;
    for &v in equity {
        if v > peak {
            peak = v;
        }
        if peak > 0.0 {
            let dd = (peak - v) / peak;
            if dd > mdd {
                mdd = dd;
            }
        }
    }
    mdd
}

/// Buy-and-hold return (%) of `bars` from the first bar on/after `start` to the
/// last bar on/before `end`.
fn benchmark_buy_hold(bars: &[OHLCV], start: i32, end: i32) -> Option<f64> {
    let first = bars.iter().find(|b| b.date >= start)?;
    let last = bars.iter().rev().find(|b| b.date <= end)?;
    if first.close <= 0 {
        return None;
    }
    Some((last.close - first.close) as f64 / first.close as f64 * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(date: i32, o: i64, h: i64, l: i64, c: i64) -> OHLCV {
        OHLCV::new(date, o, h, l, c, 1_000_000)
    }

    /// Linear ramp: 100 -> 110 over 6 trading days; buy day 2 open, hold 3 days.
    fn ramp_prices() -> (HashMap<String, Vec<OHLCV>>, Vec<i32>) {
        let dates = [20240101, 20240102, 20240103, 20240104, 20240105, 20240108];
        let closes = [10_000, 10_200, 10_400, 10_600, 10_800, 11_000];
        let bars: Vec<OHLCV> = dates
            .iter()
            .zip(closes.iter())
            .map(|(&d, &c)| bar(d, c, c + 50, c - 50, c))
            .collect();
        let mut m = HashMap::new();
        m.insert("005930".to_string(), bars);
        (m, dates.to_vec())
    }

    fn base_cfg() -> SignalBacktestConfig {
        SignalBacktestConfig {
            hold_days: 3,
            stop_loss_pct: None,
            take_profit_pct: None,
            entry_timing: EntryTiming::NextOpen,
            initial_capital: 10_000_000,
            max_positions: 1,
            slippage_bps: 0.0,
            commission_bps: 0.0,
            sell_tax_bps: 0.0,
        }
    }

    #[test]
    fn test_hold_exit_profit_no_costs() {
        let (prices, cal) = ramp_prices();
        // signal on day0 (20240101) -> enters day1 open (10_200), holds 3 days -> exits day4 close (10_800)
        let entries = vec![SignalEntry {
            date: 20240101,
            asset: "005930".to_string(),
            weight: 1.0,
            exit_date: None,
        }];
        let res = run_signal_backtest(&entries, &prices, &cal, None, &base_cfg());
        assert_eq!(res.num_trades, 1);
        let t = &res.trades[0];
        assert_eq!(t.entry_date, 20240102);
        assert_eq!(t.entry_price, 10_200);
        assert_eq!(t.exit_reason, "hold");
        assert_eq!(t.exit_price, 10_800);
        // (10800 - 10200)/10200 ~= 5.88%
        assert!((t.return_pct - 5.882).abs() < 0.05);
        assert!(res.total_return_pct > 0.0);
    }

    #[test]
    fn test_stop_loss_triggers() {
        // falling series; stop at -3% should fire
        let dates = [20240101, 20240102, 20240103, 20240104];
        let closes = [10_000, 9_900, 9_000, 8_500];
        let bars: Vec<OHLCV> = dates
            .iter()
            .zip(closes.iter())
            .map(|(&d, &c)| bar(d, c, c + 50, c - 50, c))
            .collect();
        let mut prices = HashMap::new();
        prices.insert("005930".to_string(), bars);
        let mut cfg = base_cfg();
        cfg.hold_days = 10;
        cfg.stop_loss_pct = Some(3.0);
        let entries = vec![SignalEntry {
            date: 20240101,
            asset: "005930".to_string(),
            weight: 1.0,
            exit_date: None,
        }];
        let res = run_signal_backtest(&entries, &prices, &dates.to_vec(), None, &cfg);
        assert_eq!(res.num_trades, 1);
        assert_eq!(res.trades[0].exit_reason, "stop");
        assert!(res.trades[0].return_pct < 0.0);
    }

    #[test]
    fn test_costs_reduce_return() {
        let (prices, cal) = ramp_prices();
        let entries = vec![SignalEntry {
            date: 20240101,
            asset: "005930".to_string(),
            weight: 1.0,
            exit_date: None,
        }];
        let gross = run_signal_backtest(&entries, &prices, &cal, None, &base_cfg());
        let mut costly = base_cfg();
        costly.slippage_bps = 20.0;
        costly.commission_bps = 5.0;
        costly.sell_tax_bps = 18.0;
        let net = run_signal_backtest(&entries, &prices, &cal, None, &costly);
        assert!(net.trades[0].return_pct < gross.trades[0].return_pct);
    }

    #[test]
    fn test_empty_entries() {
        let (prices, cal) = ramp_prices();
        let res = run_signal_backtest(&[], &prices, &cal, None, &base_cfg());
        assert_eq!(res.num_trades, 0);
        assert_eq!(res.total_return_pct, 0.0);
    }

    #[test]
    fn test_benchmark_excess() {
        let (prices, cal) = ramp_prices();
        let bench = prices["005930"].clone(); // same series as benchmark
        let entries = vec![SignalEntry {
            date: 20240101,
            asset: "005930".to_string(),
            weight: 1.0,
            exit_date: None,
        }];
        let res = run_signal_backtest(&entries, &prices, &cal, Some(&bench), &base_cfg());
        assert!(res.benchmark_return_pct.is_some());
        assert!(res.excess_return_pct.is_some());
    }

    #[test]
    fn test_scheduled_exit_overrides_hold_days() {
        // hold_days is huge, but exit_date forces a rebalance exit early.
        let (prices, cal) = ramp_prices();
        let mut cfg = base_cfg();
        cfg.hold_days = 999;
        // enter day1 (20240102 open), scheduled exit on 20240104 -> exit at that close.
        let entries = vec![SignalEntry {
            date: 20240101,
            asset: "005930".to_string(),
            weight: 1.0,
            exit_date: Some(20240104),
        }];
        let res = run_signal_backtest(&entries, &prices, &cal, None, &cfg);
        assert_eq!(res.num_trades, 1);
        let t = &res.trades[0];
        assert_eq!(t.exit_reason, "rebal");
        assert_eq!(t.exit_date, 20240104);
        assert_eq!(t.exit_price, 10_600); // close on 20240104
    }

    #[test]
    fn test_rebalance_two_legs_sequential() {
        // Hold A for the first half, then rebalance into A again (or B) for the second.
        let (prices, cal) = ramp_prices();
        let mut cfg = base_cfg();
        cfg.hold_days = 999;
        cfg.max_positions = 1; // one position at a time
        let entries = vec![
            SignalEntry {
                date: 20240101,
                asset: "005930".to_string(),
                weight: 1.0,
                exit_date: Some(20240104),
            },
            SignalEntry {
                date: 20240104,
                asset: "005930".to_string(),
                weight: 1.0,
                exit_date: None,
            },
        ];
        let res = run_signal_backtest(&entries, &prices, &cal, None, &cfg);
        // first leg exits (rebal) on 20240104, second leg re-enters and rides to EOD.
        assert_eq!(res.num_trades, 2);
        assert!(res.trades.iter().any(|t| t.exit_reason == "rebal"));
        assert!(res.trades.iter().any(|t| t.exit_reason == "eod"));
    }
}
