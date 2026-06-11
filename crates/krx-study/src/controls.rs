//! Control group matching: same-day non-signal symbols in the same
//! market-cap quintile, equal-weighted.
//!
//! Quintiles are computed per day over the snapshot on T.
//! Excess return = signal mean − control mean.

use krx_view::MarketView;
use crate::forward::fwd_return;

/// Compute market-cap quintile (1=smallest, 5=largest) for each symbol
/// on a given snapshot, based on market_cap.
/// Returns a Vec of (symbol, quintile) sorted by symbol.
pub fn mcap_quintiles(view: &dyn MarketView, date: i32) -> Vec<(String, usize)> {
    let Ok(snap) = view.snapshot(date) else {
        return Vec::new();
    };
    let mut by_mcap: Vec<(String, i64)> =
        snap.values().map(|r| (r.symbol.clone(), r.market_cap)).collect();
    by_mcap.sort_by_key(|(_, mc)| *mc);
    let n = by_mcap.len();
    if n == 0 {
        return Vec::new();
    }
    by_mcap
        .into_iter()
        .enumerate()
        .map(|(i, (sym, _))| {
            // quintile 1..=5
            let q = (i * 5 / n).min(4) + 1;
            (sym, q)
        })
        .collect()
}

/// Control mean forward return for a set of signal symbols on date T.
///
/// For each signal symbol, find its mcap quintile, then take equal-weighted
/// mean return of all non-signal symbols in the same quintile.
///
/// Returns per-horizon excess: (exc1, exc5, exc10, exc20).
/// Any horizon where signal or control has no data returns None.
pub fn control_excess(
    view: &dyn MarketView,
    signal_symbols: &[String],
    t: i32,
    all_days: &[i32],
    horizons: &[usize],
) -> Vec<Option<f64>> {
    if signal_symbols.is_empty() {
        return horizons.iter().map(|_| None).collect();
    }

    // IPO guard: signal symbols must exist on T-1
    let t_idx = all_days.iter().position(|&d| d == t);
    let prev_date = t_idx
        .and_then(|i| if i > 0 { Some(all_days[i - 1]) } else { None });

    let signal_set: std::collections::HashSet<&str> =
        signal_symbols.iter().map(|s| s.as_str()).collect();

    let quintile_map: std::collections::HashMap<String, usize> =
        mcap_quintiles(view, t).into_iter().collect();

    horizons
        .iter()
        .map(|&n| {
            // Signal mean
            let sig_rets: Vec<f64> = signal_symbols
                .iter()
                .filter(|s| {
                    // IPO guard
                    if let Some(pd) = prev_date {
                        view.snapshot(pd).ok().map(|snap| snap.contains_key(s.as_str())).unwrap_or(false)
                    } else {
                        false
                    }
                })
                .filter_map(|s| fwd_return(view, s, t, n, all_days))
                .collect();

            if sig_rets.is_empty() {
                return None;
            }
            let sig_mean = sig_rets.iter().sum::<f64>() / sig_rets.len() as f64;

            // Get quintile for each signal symbol (use modal quintile if multiple)
            let sig_quintiles: Vec<usize> = signal_symbols
                .iter()
                .filter_map(|s| quintile_map.get(s.as_str()).copied())
                .collect();

            if sig_quintiles.is_empty() {
                return None;
            }
            // Use median quintile for control matching
            let mut sq = sig_quintiles.clone();
            sq.sort_unstable();
            let ctrl_quintile = sq[sq.len() / 2];

            // Control: non-signal symbols in the same quintile
            let ctrl_rets: Vec<f64> = quintile_map
                .iter()
                .filter(|(sym, q)| {
                    **q == ctrl_quintile && !signal_set.contains(sym.as_str())
                })
                .filter(|(sym, _)| {
                    // IPO guard on controls too
                    if let Some(pd) = prev_date {
                        view.snapshot(pd).ok().map(|snap| snap.contains_key(sym.as_str())).unwrap_or(false)
                    } else {
                        false
                    }
                })
                .filter_map(|(sym, _)| fwd_return(view, sym, t, n, all_days))
                .collect();

            if ctrl_rets.is_empty() {
                return None;
            }
            let ctrl_mean = ctrl_rets.iter().sum::<f64>() / ctrl_rets.len() as f64;
            Some(sig_mean - ctrl_mean)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{MemoryView, DayRow};
    use std::collections::BTreeMap;

    fn mk_row(sym: &str, close: i64, mcap: i64) -> DayRow {
        DayRow {
            symbol: sym.to_string(),
            name: sym.to_string(),
            market: "KOSPI".to_string(),
            open: close,
            high: close,
            low: close,
            close,
            change_ratio: 0.0,
            volume: 1,
            amount: 1_000_000,
            market_cap: mcap,
            shares: 1,
            rank: 0,
        }
    }

    #[test]
    fn quintile_assignment_5_symbols() {
        // 5 symbols with mcaps 1, 2, 3, 4, 5 → each in quintile 1..5
        let mut snap = BTreeMap::new();
        for (i, sym) in ["A", "B", "C", "D", "E"].iter().enumerate() {
            snap.insert(sym.to_string(), mk_row(sym, 100, (i as i64 + 1) * 1_000_000_000));
        }
        let mut days = BTreeMap::new();
        days.insert(20230101i32, snap);
        let view = MemoryView::new(20230101, days);

        let qs: std::collections::HashMap<String, usize> =
            mcap_quintiles(&view, 20230101).into_iter().collect();
        assert_eq!(qs.len(), 5);
        // All 5 quintiles should be represented
        let mut qvals: Vec<usize> = qs.values().copied().collect();
        qvals.sort();
        assert_eq!(qvals, vec![1, 2, 3, 4, 5]);
    }
}
