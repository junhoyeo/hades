//! P6 — failed-breakout detector.
//!
//! Provenance: "가야할 자리에서 못가고 밑으로 깨버리는... 최악의 차트";
//! "다수의 종목에서 목격되면 시장을 안좋게 보자"
//! (≥ 3 failures / week = downgrade input for the R1 market dial).
//!
//! A P4-style breakout on day B is "failed" when, within `fail_within`
//! trading days of B, the symbol closes below the low of day B.
//! `weekly_failure_count` scans over the trailing 5 trading sessions anchored
//! at `as_of` — it uses only bars already visible through the view (no future
//! anchoring).

use crate::p4_first_candle::{check_breakout, P4Config};
use krx_view::MarketView;

/// Configuration for P6.
#[derive(Clone, Debug)]
pub struct P6Config {
    /// P4 sub-config for identifying breakout days.
    pub p4: P4Config,
    /// Maximum trading days after the breakout day in which a failure is detected (default 2).
    pub fail_within: usize,
}

impl Default for P6Config {
    fn default() -> Self {
        Self { p4: P4Config::default(), fail_within: 2 }
    }
}

/// A detected failed-breakout event.
#[derive(Clone, Debug, PartialEq)]
pub struct FailedBreakout {
    pub symbol: String,
    /// The P4 breakout day.
    pub breakout_date: i32,
    /// The day the close broke below the breakout-day low.
    pub fail_date: i32,
}

/// Detect failed breakouts whose `fail_date == as_of`.
///
/// Algorithm (all lookback, no future anchoring):
/// For each symbol, walk the bars available up to `as_of`.  For every
/// bar B at position i that looks like a P4 breakout (using bars 0..i as
/// the base), check if any of the next `fail_within` bars j ∈ (i, i+fail_within]
/// has close < low(B).  Only report events whose fail_date == as_of.
pub fn failed_breakouts(view: &dyn MarketView, cfg: &P6Config) -> Vec<FailedBreakout> {
    let Some(&today) = view.trading_days(1).first() else {
        return Vec::new();
    };

    // We need enough history to see a breakout + fail_within days after.
    // lookback = base_days + 1 (breakout day) + fail_within days.
    let lookback = cfg.p4.base_days + 1 + cfg.fail_within;

    let mut results = Vec::new();

    for symbol in view.universe() {
        let bars = view.bars(&symbol, lookback);
        if bars.len() < cfg.p4.base_days + 2 {
            continue; // not enough history
        }

        // Candidate breakout positions: any bar that could be "day B" and still
        // leave room for fail_within bars up to as_of.
        // bars[i] = breakout candidate; bars[i+1..=i+fail_within] = failure window.
        let n = bars.len();
        // i ranges from base_days..(n - 1) — must have at least one bar after.
        let max_i = n.saturating_sub(2); // bars[i+1] must exist
        for i in cfg.p4.base_days..=max_i {
            let base = &bars[..i];
            let candidate = &bars[i];

            if check_breakout(&symbol, candidate.date, base, candidate, &cfg.p4).is_none() {
                continue;
            }

            let breakout_low = candidate.low;

            // Check the fail_within bars after i.
            let end = std::cmp::min(i + 1 + cfg.fail_within, n);
            for bar_j in bars[i + 1..end].iter() {
                if bar_j.date > today {
                    break; // should not happen (view is PIT), but be safe
                }
                if bar_j.close < breakout_low && bar_j.date == today {
                    results.push(FailedBreakout {
                        symbol: symbol.clone(),
                        breakout_date: candidate.date,
                        fail_date: bar_j.date,
                    });
                    break; // first failure per breakout is enough
                }
            }
        }
    }

    results
}

/// Count how many distinct failed-breakout events have a fail_date in the
/// trailing 5 trading sessions (including as_of), by re-evaluating at each
/// past anchor date using only bars visible at that date.
///
/// This is the "≥ 3 per week" aggregate used to downgrade the R1 market dial.
pub fn weekly_failure_count(view: &dyn MarketView, cfg: &P6Config) -> usize {
    let trailing_days = view.trading_days(5);
    let mut count = 0usize;

    for &anchor in &trailing_days {
        // Build a sub-view anchored at `anchor` using the same MemoryView data.
        // We don't have a re-anchoring API; instead we directly compute breakouts
        // visible at `anchor` by walking each symbol's bars up to `anchor`.
        let lookback = cfg.p4.base_days + 1 + cfg.fail_within;

        for symbol in view.universe() {
            let bars = view.bars(&symbol, lookback + 5); // grab extra history
            // Retain only bars with date <= anchor.
            let bars_at: Vec<_> = bars.iter().filter(|b| b.date <= anchor).cloned().collect();
            if bars_at.len() < cfg.p4.base_days + 2 {
                continue;
            }

            let n = bars_at.len();
            let max_i = n.saturating_sub(2);
            for i in cfg.p4.base_days..=max_i {
                let base = &bars_at[..i];
                let candidate = &bars_at[i];
                if check_breakout(&symbol, candidate.date, base, candidate, &cfg.p4).is_none() {
                    continue;
                }
                let breakout_low = candidate.low;
                let end = std::cmp::min(i + 1 + cfg.fail_within, n);
                for bar_j in bars_at[i + 1..end].iter() {
                    if bar_j.close < breakout_low && bar_j.date == anchor {
                        count += 1;
                        break;
                    }
                }
            }
        }
    }

    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, DayRow, MemoryView};
    use std::collections::BTreeMap;

    /// Constructs a view with a textbook breakout on day 21 (index 20) and a
    /// failure on day 22 (index 21 = as_of).
    fn failed_view() -> MemoryView {
        let mut days = BTreeMap::new();
        let base_close = 100i64;
        // 20 base bars at 100.
        for i in 0..20i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", base_close, 0.0, 5_000_000_000, 1_000_000_000_000);
            r.high = base_close;
            r.low = base_close;
            r.volume = 100;
            r.amount = 5_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260101 + i, snap);
        }
        // Breakout bar: day 21 (i=20). close=108, vol=4× mean, amount=50B.
        {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", 108, 8.0, 50_000_000_000, 1_000_000_000_000);
            r.open = 101;
            r.high = 109;
            r.low = 100; // breakout_low = 100
            r.close = 108;
            r.volume = 400; // 4× mean(100)
            r.amount = 50_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260121, snap);
        }
        // Failure bar: day 22 (i=21, as_of). close=99 < low(B)=100.
        {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", 99, -8.0, 20_000_000_000, 1_000_000_000_000);
            r.close = 99;
            snap.insert("S".into(), r);
            days.insert(20260122, snap);
        }
        MemoryView::new(20260122, days)
    }

    #[test]
    fn breakout_then_fail_fires_on_right_date() {
        let view = failed_view();
        let cfg = P6Config { p4: P4Config::default(), fail_within: 2 };
        let hits = failed_breakouts(&view, &cfg);
        assert_eq!(hits.len(), 1, "should detect one failed breakout: {hits:?}");
        assert_eq!(hits[0].symbol, "S");
        assert_eq!(hits[0].breakout_date, 20260121);
        assert_eq!(hits[0].fail_date, 20260122);
    }

    #[test]
    fn breakout_that_holds_does_not_fire() {
        let mut days = BTreeMap::new();
        let base_close = 100i64;
        for i in 0..20i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", base_close, 0.0, 5_000_000_000, 1_000_000_000_000);
            r.high = base_close;
            r.low = base_close;
            r.volume = 100;
            r.amount = 5_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260101 + i, snap);
        }
        // Breakout bar.
        {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", 108, 8.0, 50_000_000_000, 1_000_000_000_000);
            r.high = 109;
            r.low = 100;
            r.close = 108;
            r.volume = 400;
            r.amount = 50_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260121, snap);
        }
        // Bar 22: holds above breakout low.
        {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", 105, -2.0, 20_000_000_000, 1_000_000_000_000);
            r.close = 105; // above low(B)=100
            snap.insert("S".into(), r);
            days.insert(20260122, snap);
        }
        let view = MemoryView::new(20260122, days);
        let hits = failed_breakouts(&view, &P6Config::default());
        assert!(hits.is_empty(), "held above breakout low — should not fire");
    }

    #[test]
    fn weekly_count_aggregates_multiple_failures() {
        // Create 2 symbols, each failing on different days in the trailing window.
        let mut days: BTreeMap<i32, BTreeMap<String, DayRow>> = BTreeMap::new();
        let base_close = 100i64;

        // 20 base bars for both symbols.
        for i in 0..20i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            for sym in ["S1", "S2"] {
                let mut r = row(sym, base_close, 0.0, 5_000_000_000, 1_000_000_000_000);
                r.high = base_close;
                r.low = base_close;
                r.volume = 100;
                r.amount = 5_000_000_000;
                snap.insert(sym.into(), r);
            }
            days.insert(20260101 + i, snap);
        }

        // S1 breakout day 21; S2 breakout day 22.
        for (sym, bo_day) in [("S1", 20260121i32), ("S2", 20260122i32)] {
            // Insert breakout bar.
            let snap = days.entry(bo_day).or_default();
            let mut r = row(sym, 108, 8.0, 50_000_000_000, 1_000_000_000_000);
            r.high = 109;
            r.low = 100;
            r.close = 108;
            r.volume = 400;
            r.amount = 50_000_000_000;
            snap.insert(sym.into(), r);
        }

        // S1 fails on day 22; S2 fails on day 23.
        for (sym, fail_day) in [("S1", 20260122i32), ("S2", 20260123i32)] {
            let snap = days.entry(fail_day).or_default();
            let mut r = row(sym, 99, -8.0, 20_000_000_000, 1_000_000_000_000);
            r.close = 99;
            snap.insert(sym.into(), r);
        }

        // Ensure all symbols appear on as_of so universe() returns them.
        let as_of = 20260123i32;
        let snap = days.entry(as_of).or_default();
        for sym in ["S1", "S2"] {
            snap.entry(sym.into()).or_insert_with(|| {
                row(sym, 105, 0.0, 5_000_000_000, 1_000_000_000_000)
            });
        }

        let view = MemoryView::new(as_of, days);
        let count = weekly_failure_count(&view, &P6Config::default());
        assert!(count >= 2, "expected ≥ 2 failures in the trailing window, got {count}");
    }
}
