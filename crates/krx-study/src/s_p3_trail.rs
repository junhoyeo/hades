//! S-P3-Trail: Trailing-stop comparison on P4 first-candle events.
//!
//! For every P4 first-candle event, simulate holding from next close with four exit rules:
//!   1. close < sma5
//!   2. close < sma10
//!   3. close < sma20
//!   4. fixed −8% from entry
//! Exit at the close that triggers (cap holding at 60 trading days).
//!
//! Pre-registered criterion: 10d-trail best or within −1%p of best, n >= 50 trades.
//!
//! SIGNAL SIDE: entry decision uses bars from clamped view only.
//! EVALUATION SIDE: simulation walks forward day by day from the parent view.
//! This is clearly marked — the simulation is the measurement, not the signal.

use crate::{
    labels::{regime_bucket, LabelMap},
    sweep::{ipo_guard, sweep_dates},
    verdict::Verdict,
    StudyHeadline, StudyPaths,
};
use krx_signals::P4Config;
use krx_view::{clamp, MarketView, ParquetMarketView};

const MAX_HOLD: usize = 60;

#[derive(Clone, Debug)]
struct TradeResult {
    date: i32,
    symbol: String,
    entry_close: f64,
    pnl_sma5: Option<f64>,
    pnl_sma10: Option<f64>,
    pnl_sma20: Option<f64>,
    pnl_fixed8: Option<f64>,
    regime: String,
}

/// Compute SMA of last n bars from a slice.
fn sma_n(bars: &[i64], n: usize) -> Option<f64> {
    if bars.len() < n {
        return None;
    }
    let slice = &bars[bars.len() - n..];
    Some(slice.iter().sum::<i64>() as f64 / n as f64)
}

/// Simulate one trade with all four exit rules.
/// Returns (pnl_sma5, pnl_sma10, pnl_sma20, pnl_fixed8).
///
/// # EVALUATION SIDE
/// This function reads FUTURE bars from the parent view (post-entry days).
/// It must only be called after the signal has been evaluated on the clamped view.
fn simulate_trade(
    parent: &ParquetMarketView,
    symbol: &str,
    entry_date: i32,
    all_days: &[i32],
) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    let entry_idx = match all_days.iter().position(|&d| d == entry_date) {
        Some(i) => i,
        None => return (None, None, None, None),
    };

    // Entry: next close after signal day (T+1)
    let entry_bar_idx = entry_idx + 1;
    if entry_bar_idx >= all_days.len() {
        return (None, None, None, None);
    }
    let entry_close_date = all_days[entry_bar_idx];
    // EVALUATION SIDE: read entry price from parent view
    let entry_close = match parent.snapshot(entry_close_date)
        .ok()
        .and_then(|snap| snap.get(symbol).map(|r| r.close as f64))
    {
        Some(c) if c > 0.0 => c,
        _ => return (None, None, None, None),
    };

    let fixed_stop = entry_close * 0.92; // −8%

    let mut pnl_sma5 = None;
    let mut pnl_sma10 = None;
    let mut pnl_sma20 = None;
    let mut pnl_fixed8 = None;

    // Walk forward up to MAX_HOLD days
    // EVALUATION SIDE: reading future closes from parent view
    let mut close_history: Vec<i64> = Vec::with_capacity(MAX_HOLD + 20);

    // Pre-seed history with 20 bars before entry for SMA computation
    let hist_start = entry_bar_idx.saturating_sub(20);
    for &d in &all_days[hist_start..entry_bar_idx] {
        if let Ok(snap) = parent.snapshot(d) {
            if let Some(r) = snap.get(symbol) {
                close_history.push(r.close);
            }
        }
    }

    for hold_day in 1..=MAX_HOLD {
        let day_idx = entry_bar_idx + hold_day;
        if day_idx >= all_days.len() {
            // Cap reached without exit — exit at last available price
            if let Some(&last_c) = close_history.last() {
                let pnl = last_c as f64 / entry_close - 1.0;
                if pnl_sma5.is_none() { pnl_sma5 = Some(pnl); }
                if pnl_sma10.is_none() { pnl_sma10 = Some(pnl); }
                if pnl_sma20.is_none() { pnl_sma20 = Some(pnl); }
                if pnl_fixed8.is_none() { pnl_fixed8 = Some(pnl); }
            }
            break;
        }

        let day_date = all_days[day_idx];
        // EVALUATION SIDE
        let close = match parent.snapshot(day_date)
            .ok()
            .and_then(|snap| snap.get(symbol).map(|r| r.close))
        {
            Some(c) if c > 0 => c,
            _ => {
                // Symbol not trading (halt/delist) — exit
                if let Some(&last_c) = close_history.last() {
                    let pnl = last_c as f64 / entry_close - 1.0;
                    if pnl_sma5.is_none() { pnl_sma5 = Some(pnl); }
                    if pnl_sma10.is_none() { pnl_sma10 = Some(pnl); }
                    if pnl_sma20.is_none() { pnl_sma20 = Some(pnl); }
                    if pnl_fixed8.is_none() { pnl_fixed8 = Some(pnl); }
                }
                break;
            }
        };
        close_history.push(close);
        let close_f = close as f64;
        let pnl = close_f / entry_close - 1.0;

        if pnl_sma5.is_none() {
            if let Some(s5) = sma_n(&close_history, 5) {
                if close_f < s5 {
                    pnl_sma5 = Some(pnl);
                }
            }
        }
        if pnl_sma10.is_none() {
            if let Some(s10) = sma_n(&close_history, 10) {
                if close_f < s10 {
                    pnl_sma10 = Some(pnl);
                }
            }
        }
        if pnl_sma20.is_none() {
            if let Some(s20) = sma_n(&close_history, 20) {
                if close_f < s20 {
                    pnl_sma20 = Some(pnl);
                }
            }
        }
        if pnl_fixed8.is_none() && close_f <= fixed_stop {
            pnl_fixed8 = Some(pnl);
        }

        // If cap hit, fill remaining exits
        if hold_day == MAX_HOLD {
            if pnl_sma5.is_none() { pnl_sma5 = Some(pnl); }
            if pnl_sma10.is_none() { pnl_sma10 = Some(pnl); }
            if pnl_sma20.is_none() { pnl_sma20 = Some(pnl); }
            if pnl_fixed8.is_none() { pnl_fixed8 = Some(pnl); }
        }
    }

    (pnl_sma5, pnl_sma10, pnl_sma20, pnl_fixed8)
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p3_trail: open_parent failed: {e}");
            return StudyHeadline {
                name: "P3-trail",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "10d-trail best or within −1%p of best, n>=50 trades",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let cfg = P4Config::default();

    let mut trades: Vec<TradeResult> = Vec::new();

    // Sample every 2nd anchor day for P4 sweep (matches s_p4 sampling)
    let anchor_days: Vec<i32> = if all_days.len() > 600 {
        all_days.iter().step_by(2).copied().collect()
    } else {
        all_days.clone()
    };

    for &anchor in &anchor_days {
        let Ok(clamped) = clamp(&parent as &dyn MarketView, anchor) else {
            continue;
        };

        // SIGNAL SIDE: first candles on clamped view
        let candles = krx_signals::first_candles(&clamped as &dyn MarketView, &cfg);
        if candles.is_empty() {
            continue;
        }

        let regime = regime_bucket(anchor, labels);

        for candle in &candles {
            if !ipo_guard(&parent as &dyn MarketView, &candle.symbol, anchor, &all_days) {
                continue;
            }

            // EVALUATION SIDE: simulation walks forward from parent view
            let (pnl_sma5, pnl_sma10, pnl_sma20, pnl_fixed8) =
                simulate_trade(&parent, &candle.symbol, anchor, &all_days);

            trades.push(TradeResult {
                date: anchor,
                symbol: candle.symbol.clone(),
                entry_close: candle.close as f64,
                pnl_sma5,
                pnl_sma10,
                pnl_sma20,
                pnl_fixed8,
                regime: regime.clone(),
            });
        }
    }

    let n = trades.len();

    fn mean_pnl(trades: &[TradeResult], f: fn(&TradeResult) -> Option<f64>) -> Option<f64> {
        let vals: Vec<f64> = trades.iter().filter_map(f).collect();
        if vals.is_empty() { None } else { Some(vals.iter().sum::<f64>() / vals.len() as f64) }
    }

    let mean_sma5 = mean_pnl(&trades, |t| t.pnl_sma5).unwrap_or(0.0);
    let mean_sma10 = mean_pnl(&trades, |t| t.pnl_sma10).unwrap_or(0.0);
    let mean_sma20 = mean_pnl(&trades, |t| t.pnl_sma20).unwrap_or(0.0);
    let mean_fixed8 = mean_pnl(&trades, |t| t.pnl_fixed8).unwrap_or(0.0);

    let best = mean_sma5.max(mean_sma10).max(mean_sma20).max(mean_fixed8);
    let sma10_within_1pp_of_best = mean_sma10 >= best - 0.01;

    // Criterion: 10d-trail is best or within −1%p of best, n >= 50.
    // NB: generic evaluate() cannot express this — its negative-min branch
    // means "expected NEGATIVE effect", but −1%p here is a FLOOR relative to
    // the best alternative (caught: it stamped VALIDATED on a 1.21%p gap).
    let verdict = if n >= 50 && sma10_within_1pp_of_best {
        Verdict::Validated
    } else {
        Verdict::Rejected
    };

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P3-Trail: Trailing-Stop Comparison on P4 Events\n\n\
         **Pre-registered criterion**: 10d-trail PnL >= 5d-trail AND >= 20d-trail AND >= fixed −8% \
         (within −1%p per trade vs best), n >= 50 trades\n\n\
         > **Evaluation side note**: entry decision uses P4 signal on clamped view. \
         Simulation walks forward day by day from the parent view — this is measurement, not lookahead.\n\n\
         ## Results\n\n\
         n={n} trades\n\
         | Exit Rule | Mean PnL/trade |\n\
         |---|---|\n\
         | SMA5 | {:.2}% |\n\
         | SMA10 | {:.2}% |\n\
         | SMA20 | {:.2}% |\n\
         | Fixed −8% | {:.2}% |\n\n\
         Best: {:.2}%, SMA10 within −1%p of best: {}\n\n\
         **VERDICT: {verdict}** (criterion: SMA10 best or within −1%p, n>=50)\n\n",
        mean_sma5 * 100.0,
        mean_sma10 * 100.0,
        mean_sma20 * 100.0,
        mean_fixed8 * 100.0,
        best * 100.0,
        sma10_within_1pp_of_best,
    );

    md.push_str("## Trade Sample (first 100)\n\n");
    md.push_str("| Date | Symbol | SMA5 | SMA10 | SMA20 | Fixed8 |\n");
    md.push_str("|---|---|---|---|---|---|\n");
    for t in trades.iter().take(100) {
        md.push_str(&format!(
            "| {} | {} | {:.2}% | {:.2}% | {:.2}% | {:.2}% |\n",
            t.date,
            t.symbol,
            t.pnl_sma5.unwrap_or(f64::NAN) * 100.0,
            t.pnl_sma10.unwrap_or(f64::NAN) * 100.0,
            t.pnl_sma20.unwrap_or(f64::NAN) * 100.0,
            t.pnl_fixed8.unwrap_or(f64::NAN) * 100.0,
        ));
    }
    if trades.len() > 100 {
        md.push_str(&format!("… ({} total trades)\n", trades.len()));
    }

    let path = paths.out_dir.join("p3_trail.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P3-trail",
        n,
        primary_metric: format!(
            "SMA5={:.2}%, SMA10={:.2}%, SMA20={:.2}%, Fixed8={:.2}%",
            mean_sma5 * 100.0, mean_sma10 * 100.0, mean_sma20 * 100.0, mean_fixed8 * 100.0
        ),
        verdict,
        criterion: "10d-trail best or within −1%p of best, n>=50 trades",
    }
}
