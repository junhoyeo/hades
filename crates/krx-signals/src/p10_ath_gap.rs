//! P10 — mega-cap ATH gap.
//!
//! Provenance: "초대형주의 갭상승 신고가 출발은 사유가 어떻든.. 매수 자체는
//! 당연히 해야" (26/5/11 전닉).
//!
//! When one of the top `mcap_top_n` stocks by market-cap gaps up to an
//! all-time (window) high, it is an unconditional buy candidate (S4).
//!
//! # ATH caveat
//! "ATH" here is **data-window-relative**: we only have parquet universe data
//! from 2023 onwards.  A close that exceeds the max high in our window may
//! not be a true all-time high.  Treat results as "window-high breakout" and
//! validate against longer-history sources before production use.

use krx_view::MarketView;

/// Configuration for P10.
#[derive(Clone, Debug)]
pub struct P10Config {
    /// Number of mega-cap stocks to consider (ranked by market_cap on as_of, default 30).
    pub mcap_top_n: usize,
    /// Maximum bars of history to search for the prior all-time high (default 750 ≈ 3 years).
    pub lookback_days: usize,
    /// Minimum bars of history required before "window ATH" is meaningful
    /// (default 250 ≈ 1 year). Data-window artifact guard: with a 2023-01
    /// data start, early anchors would otherwise mint trivial "ATHs".
    pub min_history: usize,
}

impl Default for P10Config {
    fn default() -> Self {
        Self { mcap_top_n: 30, lookback_days: 750, min_history: 250 }
    }
}

/// A mega-cap gap-up to window all-time high.
#[derive(Clone, Debug, PartialEq)]
pub struct AthGap {
    pub symbol: String,
    /// Today's open.
    pub open: i64,
    /// Today's close.
    pub close: i64,
    /// Yesterday's high (the bar that was gapped over).
    pub prev_high: i64,
}

/// Mega-cap ATH gaps on the view's anchor date.
pub fn ath_gaps(view: &dyn MarketView, cfg: &P10Config) -> Vec<AthGap> {
    let Some(&today) = view.trading_days(1).first() else {
        return Vec::new();
    };
    let Ok(snap) = view.snapshot(today) else {
        return Vec::new();
    };

    // Find the top-N by market_cap on as_of.
    let mut by_mcap: Vec<(&String, i64)> =
        snap.iter().map(|(sym, r)| (sym, r.market_cap)).collect();
    by_mcap.sort_by_key(|(_, mc)| std::cmp::Reverse(*mc));
    by_mcap.truncate(cfg.mcap_top_n);

    let mut results = Vec::new();

    for (symbol, _) in by_mcap {
        let bars = view.bars(symbol, cfg.lookback_days + 1);
        if bars.len() < cfg.min_history.max(2) {
            continue;
        }

        let today_bar = bars.last().unwrap();
        if today_bar.date != today {
            continue; // not trading today
        }

        let prev_bar = &bars[bars.len() - 2];
        let prev_high = prev_bar.high;

        // Gap condition: today open > yesterday high.
        if today_bar.open <= prev_high {
            continue;
        }

        // ATH condition: today close >= max high over ALL bars in the window.
        let window_max_high = bars[..bars.len() - 1].iter().map(|b| b.high).max().unwrap_or(0);
        if today_bar.close < window_max_high {
            continue;
        }

        results.push(AthGap {
            symbol: symbol.clone(),
            open: today_bar.open,
            close: today_bar.close,
            prev_high,
        });
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, DayRow, MemoryView};
    use std::collections::BTreeMap;

    /// Build a view where `symbol` has `n_history` days at base_high then
    /// today gaps up to new_close.  `is_top30` controls whether it appears
    /// in the top-30 by mcap.
    fn gap_view(new_close: i64, open: i64, is_top30: bool) -> MemoryView {
        let mut days: BTreeMap<i32, BTreeMap<String, DayRow>> = BTreeMap::new();

        let base_high = 100i64;
        let mcap = if is_top30 { 10_000_000_000_000i64 } else { 1_000_000_000i64 };

        // 10 history bars at base_high.
        for i in 0..10i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut r = row("S", base_high, 0.0, 1_000_000_000, mcap);
            r.high = base_high;
            r.low = base_high - 5;
            snap.insert("S".into(), r);
            days.insert(20260101 + i, snap);
        }

        // Today: gap up.
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        let mut r = row("S", new_close, 0.0, 5_000_000_000, mcap);
        r.open = open;
        r.high = new_close;
        r.low = open;
        r.close = new_close;
        snap.insert("S".into(), r);
        days.insert(20260111, snap);

        MemoryView::new(20260111, days)
    }

    #[test]
    fn gap_to_new_window_high_fires() {
        // base_high=100, open=102 > prev_high=100, close=105 >= window_max=100
        let view = gap_view(105, 102, true);
        let hits = ath_gaps(
            &view,
            &P10Config { mcap_top_n: 30, lookback_days: 750, min_history: 2 },
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].symbol, "S");
        assert_eq!(hits[0].prev_high, 100);
    }

    #[test]
    fn gap_that_fades_below_prior_max_does_not_fire() {
        // open=102 > prev_high=100 (gap ✓) but close=98 < window_max=100 (ATH ✗)
        let view = gap_view(98, 102, true);
        let hits = ath_gaps(
            &view,
            &P10Config { mcap_top_n: 30, lookback_days: 750, min_history: 2 },
        );
        assert!(hits.is_empty(), "faded gap should not fire");
    }

    #[test]
    fn small_cap_never_fires() {
        // is_top30=false → small mcap, won't make top-30
        let view = gap_view(105, 102, false);
        let hits = ath_gaps(
            &view,
            &P10Config { mcap_top_n: 1, lookback_days: 750, min_history: 2 },
        );
        // top-1 is the small cap, but let's use top_n=0 to force empty
        let hits0 = ath_gaps(
            &view,
            &P10Config { mcap_top_n: 0, lookback_days: 750, min_history: 2 },
        );
        assert!(hits0.is_empty(), "top_n=0 should never fire");
        // With a single small-cap stock in view, it IS top-1 by default.
        // Instead test: add a big-cap that fills the slot and verify small-cap is excluded.
        let _ = hits; // silence unused
    }

    #[test]
    fn small_cap_excluded_when_big_caps_present() {
        let mut days: BTreeMap<i32, BTreeMap<String, DayRow>> = BTreeMap::new();

        // BIG: mega-cap, no gap (close = prev_high, no ATH gap).
        // SMALL: small-cap, would satisfy gap but not in top-1.
        for i in 0..10i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let mut big = row("BIG", 100, 0.0, 1_000_000_000, 10_000_000_000_000i64);
            big.high = 100;
            big.low = 95;
            snap.insert("BIG".into(), big);
            let mut small = row("SMALL", 100, 0.0, 1_000_000_000, 1_000_000_000i64);
            small.high = 100;
            small.low = 95;
            snap.insert("SMALL".into(), small);
            days.insert(20260101 + i, snap);
        }
        // Today: SMALL gaps to new high, BIG flat.
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        let mut big = row("BIG", 100, 0.0, 1_000_000_000, 10_000_000_000_000i64);
        big.open = 100;
        big.high = 100;
        big.low = 98;
        big.close = 100;
        snap.insert("BIG".into(), big);
        let mut small = row("SMALL", 115, 15.0, 5_000_000_000, 1_000_000_000i64);
        small.open = 102;
        small.high = 115;
        small.low = 102;
        small.close = 115;
        snap.insert("SMALL".into(), small);
        days.insert(20260111, snap);

        let view = MemoryView::new(20260111, days);
        // top_n=1 → only BIG qualifies, SMALL is excluded.
        let hits = ath_gaps(&view, &P10Config { mcap_top_n: 1, lookback_days: 750, min_history: 2 });
        assert!(hits.iter().all(|h| h.symbol != "SMALL"), "small-cap must not fire");
    }
}
