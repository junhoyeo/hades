//! P3 — moving-average state machine.
//!
//! Provenance: "A급 이상의 실적 퍼포먼스는 10일선 이탈까지 팔 이유가 없다"
//! (May-25 review); "로직은 그냥 10일선 종가로 깨면 매도" (한화오션, Feb-25);
//! 20일선 = sector death line.
//!
//! The 5/10/20-day SMAs gate holding decisions: a leader's trail line is the
//! 10-day close, small themes get the 5-day, and a 20-day break marks theme
//! death. `MaState` reports the trio plus break/alignment flags.

use krx_view::{Bar, MarketView};

#[derive(Clone, Debug, PartialEq)]
pub struct MaState {
    pub close: i64,
    pub sma5: Option<f64>,
    pub sma10: Option<f64>,
    pub sma20: Option<f64>,
    /// close < sma5/10/20 (the trail-break / death conditions)
    pub broke5: bool,
    pub broke10: bool,
    pub broke20: bool,
    /// sma5 > sma10 > sma20 (정배열)
    pub aligned: bool,
}

/// Simple moving average of the last `n` closes. `None` if fewer than `n`
/// bars exist (do NOT silently compute on partial windows — a young listing
/// has no 20-day line, and pretending otherwise creates phantom signals).
pub fn sma(bars: &[Bar], n: usize) -> Option<f64> {
    if bars.len() < n || n == 0 {
        return None;
    }
    let s: i64 = bars[bars.len() - n..].iter().map(|b| b.close).sum();
    Some(s as f64 / n as f64)
}

/// MA state for `symbol` as of the view's anchor date.
pub fn ma_state(view: &dyn MarketView, symbol: &str) -> Option<MaState> {
    let bars = view.bars(symbol, 20);
    let last = bars.last()?;
    if last.date != *view.trading_days(1).first()? {
        // symbol did not trade today (halt/delisted) — no state
        return None;
    }
    let close = last.close;
    let (sma5, sma10, sma20) = (sma(&bars, 5), sma(&bars, 10), sma(&bars, 20));
    let below = |m: Option<f64>| m.map(|v| (close as f64) < v).unwrap_or(false);
    let aligned = match (sma5, sma10, sma20) {
        (Some(a), Some(b), Some(c)) => a > b && b > c,
        _ => false,
    };
    Some(MaState {
        close,
        sma5,
        sma10,
        sma20,
        broke5: below(sma5),
        broke10: below(sma10),
        broke20: below(sma20),
        aligned,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, MemoryView};
    use std::collections::BTreeMap;

    fn view_from_closes(closes: &[i64]) -> MemoryView {
        let mut days = BTreeMap::new();
        for (i, c) in closes.iter().enumerate() {
            let mut snap = BTreeMap::new();
            snap.insert("L".to_string(), row("L", *c, 0.0, 1, 1));
            days.insert(20260101 + i as i32, snap);
        }
        let as_of = 20260101 + closes.len() as i32 - 1;
        MemoryView::new(as_of, days)
    }

    #[test]
    fn ten_day_trail_break_fires() {
        // 10 closes at 100, then a drop to 80: close < sma10 → broke10
        let mut closes = vec![100; 10];
        closes.push(80);
        let v = view_from_closes(&closes);
        let st = ma_state(&v, "L").unwrap();
        assert!(st.broke10, "{st:?}");
        assert!(st.broke5);
    }

    #[test]
    fn rising_leader_does_not_break() {
        let closes: Vec<i64> = (1..=25).map(|i| 100 + i).collect();
        let v = view_from_closes(&closes);
        let st = ma_state(&v, "L").unwrap();
        assert!(!st.broke10);
        assert!(st.aligned, "uptrend must be 정배열: {st:?}");
    }

    #[test]
    fn young_listing_has_no_20d_line() {
        let v = view_from_closes(&[100, 101, 102]);
        let st = ma_state(&v, "L").unwrap();
        assert_eq!(st.sma20, None);
        assert!(!st.broke20, "no line → no phantom break");
    }
}
