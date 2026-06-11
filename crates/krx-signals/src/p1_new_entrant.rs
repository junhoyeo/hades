//! P1 — turnover-rank new entrant ("2국면 시작").
//!
//! Provenance: "주성엔지니어링 — 거래대금 3위로 넘김. 내용과 무관하게 2국면
//! 시작으로 보고 일단 조금이라도 베팅해야했는데" (26/4/27); 고영 bought on
//! "KRX 거래대금 3위 확인 후".
//!
//! A name entering the trading-value top-N that was absent from it over the
//! prior `window` sessions marks the start of a second phase. Ranks are
//! computed per market (his "3위" reads were KOSDAQ-side) or combined.

use krx_view::{Date, MarketView};

#[derive(Clone, Debug)]
pub struct P1Config {
    /// Top-N turnover rank that counts as "entered" (default 3).
    pub top_n: usize,
    /// Prior sessions the name must have been absent from the top-N (default 20).
    pub window: usize,
    /// Restrict ranking to one market ("KOSPI"/"KOSDAQ"); None = combined.
    pub market: Option<String>,
}

impl Default for P1Config {
    fn default() -> Self {
        Self { top_n: 3, window: 20, market: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewEntrant {
    pub symbol: String,
    pub date: Date,
    pub rank: usize,
    pub amount: i64,
}

fn top_by_amount(
    view: &dyn MarketView,
    date: Date,
    cfg: &P1Config,
) -> Vec<(String, i64)> {
    let Ok(snap) = view.snapshot(date) else {
        return Vec::new();
    };
    let mut rows: Vec<(String, i64)> = snap
        .values()
        .filter(|r| cfg.market.as_deref().is_none_or(|m| r.market == m))
        .map(|r| (r.symbol.clone(), r.amount))
        .collect();
    rows.sort_by_key(|(_, amt)| std::cmp::Reverse(*amt));
    rows.truncate(cfg.top_n);
    rows
}

/// New entrants into the turnover top-N on the view's anchor date.
pub fn new_entrants(view: &dyn MarketView, cfg: &P1Config) -> Vec<NewEntrant> {
    let days = view.trading_days(cfg.window + 1);
    let Some((&today, history)) = days.split_last() else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    for &d in history {
        for (sym, _) in top_by_amount(view, d, cfg) {
            seen.insert(sym);
        }
    }
    top_by_amount(view, today, cfg)
        .into_iter()
        .enumerate()
        .filter(|(_, (sym, _))| !seen.contains(sym))
        .map(|(i, (symbol, amount))| NewEntrant { symbol, date: today, rank: i + 1, amount })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_view::{row, MemoryView};
    use std::collections::BTreeMap;

    /// 5 days of A,B,C dominating turnover; on the last day X jumps to #2.
    fn fixture() -> MemoryView {
        let mut days = BTreeMap::new();
        for i in 0..5 {
            let mut snap = BTreeMap::new();
            snap.insert("A".into(), row("A", 100, 0.0, 1000, 1));
            snap.insert("B".into(), row("B", 100, 0.0, 900, 1));
            snap.insert("C".into(), row("C", 100, 0.0, 800, 1));
            snap.insert("X".into(), row("X", 100, 0.0, 10, 1));
            days.insert(20260101 + i, snap);
        }
        let mut last = BTreeMap::new();
        last.insert("A".into(), row("A", 100, 0.0, 1000, 1));
        last.insert("X".into(), row("X", 130, 30.0, 950, 1)); // the jump
        last.insert("B".into(), row("B", 100, 0.0, 900, 1));
        last.insert("C".into(), row("C", 100, 0.0, 800, 1));
        days.insert(20260108, last);
        MemoryView::new(20260108, days)
    }

    #[test]
    fn jusung_pattern_detected() {
        let v = fixture();
        let hits = new_entrants(&v, &P1Config { top_n: 3, window: 10, market: None });
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].symbol, "X");
        assert_eq!(hits[0].rank, 2);
    }

    #[test]
    fn incumbents_are_not_entrants() {
        let v = fixture();
        let hits = new_entrants(&v, &P1Config { top_n: 2, window: 10, market: None });
        // top-2 today = A, X; A is an incumbent
        assert_eq!(hits.iter().map(|h| h.symbol.as_str()).collect::<Vec<_>>(), vec!["X"]);
    }
}
