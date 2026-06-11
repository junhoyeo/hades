//! P4 — first candle / base breakout (첫봉).
//!
//! Provenance: "재료+차트+첫봉"; chart matters for 손익비.
//!
//! After a period of volatility compression (the "base"), a name breaks out
//! to a new high on heavy volume in a strong candle.  This is the archetypal
//! entry signal — the first tradeable bar after a catalyst confirms the move.
//!
//! Young listings (fewer than `base_days` prior bars) yield `None` and are
//! silently skipped — do NOT compute on partial windows.

use krx_view::{Bar, MarketView};

/// Configuration for P4.
#[derive(Clone, Debug)]
pub struct P4Config {
    /// Prior bars (excluding today) to use as the base window (default 20).
    pub base_days: usize,
    /// Maximum base range: (max_high - min_low) / min_low (default 0.25 = 25%).
    pub max_base_range: f64,
    /// Candle close position: (high-close)/(high-low) <= this value (default 0.25 = top 25%).
    pub close_pos: f64,
    /// Volume multiple vs base-window mean (default 3.0).
    pub vol_mult: f64,
    /// Minimum daily trading amount in KRW (default 10_000_000_000 = 100억).
    pub min_amount: i64,
}

impl Default for P4Config {
    fn default() -> Self {
        Self {
            base_days: 20,
            max_base_range: 0.25,
            close_pos: 0.25,
            vol_mult: 3.0,
            min_amount: 10_000_000_000,
        }
    }
}

/// A confirmed first-candle breakout.
#[derive(Clone, Debug, PartialEq)]
pub struct FirstCandle {
    pub symbol: String,
    pub date: i32,
    /// Maximum high of the base window (the breakout level).
    pub base_high: i64,
    pub close: i64,
    /// volume / mean(base window volume).
    pub volume_ratio: f64,
}

/// Check whether a today-bar breaks out over `base` bars with the given config.
/// Returns `Some(FirstCandle)` on a valid breakout, `None` otherwise.
/// `today` must NOT be included in `base`.
///
/// This helper is also used by P6 to identify breakout days in history.
pub(crate) fn check_breakout(
    symbol: &str,
    date: i32,
    base: &[Bar],
    today: &Bar,
    cfg: &P4Config,
) -> Option<FirstCandle> {
    if base.len() < cfg.base_days {
        return None; // young listing — skip
    }

    let base = &base[base.len() - cfg.base_days..];

    let max_high = base.iter().map(|b| b.high).max()?;
    let min_low = base.iter().map(|b| b.low).min()?;

    if min_low <= 0 {
        return None;
    }

    // Base range must be tight.
    let base_range = (max_high - min_low) as f64 / min_low as f64;
    if base_range > cfg.max_base_range {
        return None;
    }

    // Today must close above the base high (breakout).
    if today.close <= max_high {
        return None;
    }

    // Close must be in the top `close_pos` fraction of today's range.
    let range = today.high - today.low;
    if range > 0 {
        let tail_ratio = (today.high - today.close) as f64 / range as f64;
        if tail_ratio > cfg.close_pos {
            return None;
        }
    }
    // If high == low (flat bar) we treat it as passing (rare; halt re-open).

    // Volume must be >= vol_mult × base mean volume.
    let mean_vol = base.iter().map(|b| b.volume).sum::<i64>() as f64 / base.len() as f64;
    if mean_vol <= 0.0 {
        return None;
    }
    let volume_ratio = today.volume as f64 / mean_vol;
    if volume_ratio < cfg.vol_mult {
        return None;
    }

    // Amount floor.
    if today.amount < cfg.min_amount {
        return None;
    }

    Some(FirstCandle {
        symbol: symbol.to_string(),
        date,
        base_high: max_high,
        close: today.close,
        volume_ratio,
    })
}

/// Scan the universe on the view's anchor date and return all first-candle
/// breakouts, sorted by volume_ratio descending.
pub fn first_candles(view: &dyn MarketView, cfg: &P4Config) -> Vec<FirstCandle> {
    let Some(&today_date) = view.trading_days(1).first() else {
        return Vec::new();
    };

    // Need base_days prior bars + today = base_days+1 total.
    let lookback = cfg.base_days + 1;
    let mut results = Vec::new();

    for symbol in view.universe() {
        let bars = view.bars(&symbol, lookback);
        // Must have today's bar.
        let Some(today_bar) = bars.last() else { continue };
        if today_bar.date != today_date {
            continue; // did not trade today
        }
        // Base = all bars except today.
        let base = &bars[..bars.len() - 1];
        if let Some(fc) = check_breakout(&symbol, today_date, base, today_bar, cfg) {
            results.push(fc);
        }
    }

    results.sort_by(|a, b| b.volume_ratio.partial_cmp(&a.volume_ratio).unwrap());
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, DayRow, MemoryView};
    use std::collections::BTreeMap;

    /// Build a MemoryView with `n` base days all at `base_close` then a
    /// breakout today at `today_close` with the given volume multiple.
    fn breakout_view(
        base_close: i64,
        today_close: i64,
        vol_mult_today: f64,
        today_amount: i64,
    ) -> MemoryView {
        let mut days = BTreeMap::new();
        let base_days = 20usize;
        // 20 base days with tight range and unit volume.
        for i in 0..base_days as i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", base_close, 0.0, 5_000_000_000, 1_000_000_000_000);
            r.high = base_close;
            r.low = base_close;
            r.volume = 100;
            r.amount = 5_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260101 + i, snap);
        }
        // Today: breakout bar.
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        let vol_today = (100.0 * vol_mult_today) as i64;
        let mut r = row("S", today_close, 0.0, today_amount, 1_000_000_000_000);
        r.open = base_close + 1;
        r.high = today_close;
        r.low = today_close - 1; // small wick so close is in top 25%
        r.close = today_close;
        r.volume = vol_today;
        r.amount = today_amount;
        snap.insert("S".into(), r);
        days.insert(20260101 + base_days as i32, snap);
        MemoryView::new(20260101 + base_days as i32, days)
    }

    #[test]
    fn textbook_breakout_fires() {
        // base high = 100; today close = 105 (above), vol = 3× mean, amount = 100억
        let view = breakout_view(100, 105, 3.5, 15_000_000_000);
        let hits = first_candles(&view, &P4Config::default());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].symbol, "S");
        assert_eq!(hits[0].base_high, 100);
        assert_eq!(hits[0].close, 105);
    }

    #[test]
    fn low_volume_does_not_fire() {
        // vol_mult = 2.0 < 3.0
        let view = breakout_view(100, 105, 2.0, 15_000_000_000);
        let hits = first_candles(&view, &P4Config::default());
        assert!(hits.is_empty(), "insufficient volume should not fire");
    }

    #[test]
    fn insufficient_history_does_not_fire() {
        // Only 5 days of history (< base_days=20).
        let mut days = BTreeMap::new();
        for i in 0..5i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            snap.insert("S".into(), row("S", 100, 0.0, 15_000_000_000, 1_000_000_000_000));
            days.insert(20260101 + i, snap);
        }
        let view = MemoryView::new(20260105, days);
        let hits = first_candles(&view, &P4Config::default());
        assert!(hits.is_empty(), "young listing should be skipped");
    }

    #[test]
    fn mid_range_close_does_not_fire() {
        // Today: high=110 close=105 low=100 → tail=(110-105)/(110-100)=0.5 > 0.25
        let mut days = BTreeMap::new();
        let base_days = 20usize;
        for i in 0..base_days as i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", 90, 0.0, 5_000_000_000, 1_000_000_000_000);
            r.high = 90;
            r.low = 90;
            r.volume = 100;
            r.amount = 5_000_000_000;
            snap.insert("S".into(), r);
            days.insert(20260101 + i, snap);
        }
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        let mut r = row("S", 105, 0.0, 15_000_000_000, 1_000_000_000_000);
        r.high = 110;
        r.low = 100;
        r.close = 105; // 50% of range — fails close_pos check
        r.volume = 400; // 4× mean
        r.amount = 15_000_000_000;
        snap.insert("S".into(), r);
        days.insert(20260101 + base_days as i32, snap);
        let view = MemoryView::new(20260101 + base_days as i32, days);
        let hits = first_candles(&view, &P4Config::default());
        assert!(hits.is_empty(), "close at 50% of range should not fire");
    }
}
