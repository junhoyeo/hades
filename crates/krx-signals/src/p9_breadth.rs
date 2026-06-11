//! P9 — breadth: the 시총 5천억 & +15% screen.
//!
//! Provenance: his daily "#시총 5천억 이상 & 15% 이상 상승률" field —
//! "개수: 10개 / 종목: … / 합산: 40조". Count and combined mcap of large
//! caps up big = the market-heat / speculative-breadth gauge feeding the
//! R1 market dial.

use krx_view::MarketView;

#[derive(Clone, Debug)]
pub struct P9Config {
    /// Market-cap floor in KRW (default ₩500B = 5천억).
    pub min_market_cap: i64,
    /// Daily change floor in percent (default +15%).
    pub min_change_pct: f64,
}

impl Default for P9Config {
    fn default() -> Self {
        Self { min_market_cap: 500_000_000_000, min_change_pct: 15.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Breadth {
    pub count: usize,
    /// Combined market cap of qualifying names (his "합산"), KRW.
    pub combined_market_cap: i64,
    pub symbols: Vec<String>,
}

/// Breadth on the view's anchor date.
pub fn breadth(view: &dyn MarketView, cfg: &P9Config) -> Breadth {
    let Some(&today) = view.trading_days(1).first() else {
        return Breadth { count: 0, combined_market_cap: 0, symbols: vec![] };
    };
    let Ok(snap) = view.snapshot(today) else {
        return Breadth { count: 0, combined_market_cap: 0, symbols: vec![] };
    };
    let mut hits: Vec<_> = snap
        .values()
        .filter(|r| r.market_cap >= cfg.min_market_cap && r.change_ratio >= cfg.min_change_pct)
        .collect();
    hits.sort_by_key(|r| std::cmp::Reverse(r.market_cap));
    Breadth {
        count: hits.len(),
        combined_market_cap: hits.iter().map(|r| r.market_cap).sum(),
        symbols: hits.iter().map(|r| r.symbol.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, MemoryView};
    use std::collections::BTreeMap;

    #[test]
    fn screen_filters_both_axes() {
        let mut snap = BTreeMap::new();
        // qualifies: big + hot
        snap.insert("HOT".into(), row("HOT", 100, 18.0, 1, 600_000_000_000));
        // too small
        snap.insert("SMALLHOT".into(), row("SMALLHOT", 100, 25.0, 1, 100_000_000_000));
        // big but cold
        snap.insert("COLD".into(), row("COLD", 100, 3.0, 1, 900_000_000_000));
        let mut days = BTreeMap::new();
        days.insert(20260101, snap);
        let v = MemoryView::new(20260101, days);

        let b = breadth(&v, &P9Config::default());
        assert_eq!(b.count, 1);
        assert_eq!(b.symbols, vec!["HOT"]);
        assert_eq!(b.combined_market_cap, 600_000_000_000);
    }
}
