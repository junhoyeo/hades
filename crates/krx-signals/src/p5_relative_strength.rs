//! P5 — relative strength vs the market.
//!
//! Provenance: "시장보다 상대강도가 강한 종목의 돌파에는 큰 점수를 준다";
//! stocks rising on market-down days get extra weight.
//!
//! Benchmark: mcap-weighted market return over the same window, computed
//! from universe snapshots over the symbols present on BOTH endpoints —
//! membership changes (IPOs/delistings) must not masquerade as returns.

use krx_view::MarketView;

/// Mcap-weighted market return over the last `lookback` trading days.
/// Returns `None` when fewer than 2 snapshots are available.
pub fn market_return(view: &dyn MarketView, lookback: usize) -> Option<f64> {
    let days = view.trading_days(lookback + 1);
    let (&first, &last) = (days.first()?, days.last()?);
    if first == last {
        return None;
    }
    let s0 = view.snapshot(first).ok()?;
    let s1 = view.snapshot(last).ok()?;
    let (mut w_then, mut w_now) = (0f64, 0f64);
    for (sym, r1) in s1 {
        if let Some(r0) = s0.get(sym) {
            if r0.close > 0 && r0.shares > 0 {
                // weight by THEN-mcap; use share-adjusted closes implicitly by
                // valuing the same then-shares at both closes
                w_then += (r0.shares as f64) * (r0.close as f64);
                w_now += (r0.shares as f64) * (r1.close as f64);
            }
        }
    }
    (w_then > 0.0).then(|| w_now / w_then - 1.0)
}

/// Stock return minus market return over `lookback` days. `None` when the
/// symbol lacks bars at the window edges (young listing, halts).
pub fn relative_strength(view: &dyn MarketView, symbol: &str, lookback: usize) -> Option<f64> {
    let bars = view.bars(symbol, lookback + 1);
    let (first, last) = (bars.first()?, bars.last()?);
    if first.date == last.date || first.close <= 0 {
        return None;
    }
    let stock_ret = last.close as f64 / first.close as f64 - 1.0;
    Some(stock_ret - market_return(view, lookback)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, DayRow, MemoryView};
    use std::collections::BTreeMap;

    fn mk(symbol: &str, close: i64, shares: i64) -> DayRow {
        let mut r = row(symbol, close, 0.0, 1, close * shares);
        r.shares = shares;
        r
    }

    fn fixture() -> MemoryView {
        let mut days = BTreeMap::new();
        for (d, big, small) in [(20260101, 100, 100), (20260102, 100, 110), (20260103, 90, 120)] {
            let mut snap = BTreeMap::new();
            snap.insert("BIG".into(), mk("BIG", big, 1000)); // dominates the index
            snap.insert("SML".into(), mk("SML", small, 10));
            days.insert(d, snap);
        }
        MemoryView::new(20260103, days)
    }

    #[test]
    fn rs_positive_when_market_falls() {
        let v = fixture();
        let m = market_return(&v, 2).unwrap();
        assert!(m < 0.0, "mcap-weighted market fell: {m}");
        let rs = relative_strength(&v, "SML", 2).unwrap();
        assert!(rs > 0.20, "SML +20% vs falling market: {rs}");
    }

    #[test]
    fn membership_changes_do_not_distort() {
        let mut v = fixture();
        // an IPO appears only on the last day with a huge mcap — must be ignored
        v.days
            .get_mut(&20260103)
            .unwrap()
            .insert("IPO".into(), mk("IPO", 1_000_000, 1_000_000));
        let m = market_return(&v, 2).unwrap();
        assert!(m < 0.0, "IPO must not lift the benchmark: {m}");
    }
}
