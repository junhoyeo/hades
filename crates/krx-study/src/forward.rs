//! Forward return computation.
//!
//! EVALUATION SIDE: reads snapshots AFTER the signal date from the PARENT view.
//! This is intentional and correct — forward returns measure outcome, not signal input.
//! These functions must NEVER be called with the clamped sub-view used for signal computation.

use krx_view::MarketView;

/// Close-to-close forward return: close(T) → close(T+n).
///
/// # Evaluation side
/// `view` here is the PARENT (unclamped) view that can see future dates.
/// Call this AFTER computing the signal on the clamped view.
pub fn fwd_return(
    view: &dyn MarketView,
    symbol: &str,
    t: i32,
    n: usize,
    all_days: &[i32],
) -> Option<f64> {
    // Find T in the full trading day list.
    let t_idx = all_days.iter().position(|&d| d == t)?;
    let tn_idx = t_idx + n;
    if tn_idx >= all_days.len() {
        return None; // T+n beyond available data
    }
    let t_date = all_days[t_idx];
    let tn_date = all_days[tn_idx];

    // EVALUATION SIDE: read snapshots from future dates.
    let snap_t = view.snapshot(t_date).ok()?;
    let snap_tn = view.snapshot(tn_date).ok()?;

    let close_t = snap_t.get(symbol)?.close;
    let close_tn = snap_tn.get(symbol)?.close;

    if close_t <= 0 {
        return None;
    }
    Some(close_tn as f64 / close_t as f64 - 1.0)
}

/// Market-cap-weighted market forward return close(T) → close(T+n).
///
/// # Evaluation side — same caveat as `fwd_return`.
pub fn fwd_market_return(
    view: &dyn MarketView,
    t: i32,
    n: usize,
    all_days: &[i32],
) -> Option<f64> {
    let t_idx = all_days.iter().position(|&d| d == t)?;
    let tn_idx = t_idx + n;
    if tn_idx >= all_days.len() {
        return None;
    }
    let t_date = all_days[t_idx];
    let tn_date = all_days[tn_idx];

    // EVALUATION SIDE
    let snap_t = view.snapshot(t_date).ok()?;
    let snap_tn = view.snapshot(tn_date).ok()?;

    let (mut w_then, mut w_now) = (0f64, 0f64);
    for (sym, r1) in snap_tn {
        if let Some(r0) = snap_t.get(sym) {
            if r0.close > 0 && r0.shares > 0 {
                w_then += r0.shares as f64 * r0.close as f64;
                w_now += r0.shares as f64 * r1.close as f64;
            }
        }
    }
    if w_then <= 0.0 {
        return None;
    }
    Some(w_now / w_then - 1.0)
}

/// Equal-weighted mean return for a set of symbols.
///
/// # Evaluation side — same caveat as `fwd_return`.
pub fn fwd_mean_return(
    view: &dyn MarketView,
    symbols: &[String],
    t: i32,
    n: usize,
    all_days: &[i32],
) -> Option<f64> {
    let rets: Vec<f64> = symbols
        .iter()
        .filter_map(|s| fwd_return(view, s, t, n, all_days))
        .collect();
    if rets.is_empty() {
        return None;
    }
    Some(rets.iter().sum::<f64>() / rets.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{MemoryView, row};
    use std::collections::BTreeMap;

    /// Synthetic view: symbol "S" at close 100 on day 1, 105 on day 2, 110 on day 3.
    fn make_view() -> MemoryView {
        let mut days = BTreeMap::new();
        for (d, close) in [(20230101i32, 100i64), (20230102, 105), (20230103, 110)] {
            let mut snap = BTreeMap::new();
            snap.insert("S".to_string(), row("S", close, 0.0, 1_000_000, 1_000_000_000));
            days.insert(d, snap);
        }
        MemoryView::new(20230103, days)
    }

    #[test]
    fn fwd_return_t_plus_1() {
        let view = make_view();
        let all_days = vec![20230101i32, 20230102, 20230103];
        // T=20230101, n=1 → close(T)=100, close(T+1)=105 → 5%
        let r = fwd_return(&view, "S", 20230101, 1, &all_days).unwrap();
        assert!((r - 0.05).abs() < 1e-10, "expected 5%, got {r}");
    }

    #[test]
    fn fwd_return_t_plus_2() {
        let view = make_view();
        let all_days = vec![20230101i32, 20230102, 20230103];
        // T=20230101, n=2 → 100→110 → 10%
        let r = fwd_return(&view, "S", 20230101, 2, &all_days).unwrap();
        assert!((r - 0.10).abs() < 1e-10, "expected 10%, got {r}");
    }

    #[test]
    fn fwd_return_beyond_data_is_none() {
        let view = make_view();
        let all_days = vec![20230101i32, 20230102, 20230103];
        // T=20230102, n=2 → T+2=index 3 → out of bounds
        let r = fwd_return(&view, "S", 20230102, 2, &all_days);
        assert!(r.is_none(), "expected None for T+n beyond data");
    }

    #[test]
    fn fwd_return_missing_symbol_is_none() {
        let view = make_view();
        let all_days = vec![20230101i32, 20230102, 20230103];
        let r = fwd_return(&view, "MISSING", 20230101, 1, &all_days);
        assert!(r.is_none());
    }
}
