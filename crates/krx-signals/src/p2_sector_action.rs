//! P2 — sector action (catalyst-size meter).
//!
//! Provenance: "재료 사이즈의 증거 = 섹터액션";
//! "내가 어떻게 생각하던 일단 시장이 해당 이슈에 크게 동의했다고 봐야함".
//!
//! When multiple stocks in the same theme rise ≥ +10% together, the market
//! is confirming the catalyst's magnitude regardless of the analyst's prior
//! view.  The amount-share (sector 거래대금 / whole-market 거래대금) captures
//! how much capital endorsed the move.

use crate::sector_map::SectorMap;
use krx_view::MarketView;

/// Configuration for P2.
#[derive(Clone, Debug)]
pub struct P2Config {
    /// Minimum change_ratio (%) a member must reach to count as co-rising (default 10.0).
    pub min_change_pct: f64,
    /// Members at change_ratio >= 29.0 count as limit-up.
    /// (Threshold is fixed by KRX rules; not configurable.)
    pub limit_up_pct: f64,
    /// Minimum co-rising member count for a sector to be returned (default 2).
    pub min_co_rising: usize,
}

impl Default for P2Config {
    fn default() -> Self {
        Self { min_change_pct: 10.0, limit_up_pct: 29.0, min_co_rising: 2 }
    }
}

/// One sector's action on the anchor date.
#[derive(Clone, Debug, PartialEq)]
pub struct SectorAction {
    pub sector: String,
    /// Members with change_ratio >= cfg.min_change_pct.
    pub co_rising: usize,
    /// Members with change_ratio >= 29.0 (limit-up by KRX rules).
    pub limit_ups: usize,
    /// sector amount sum / whole-market amount sum.
    pub amount_share: f64,
    /// Absolute sector amount (KRW).
    pub sector_amount: i64,
}

/// Sector actions on the view's anchor date.
///
/// Returns only sectors with co_rising >= cfg.min_co_rising,
/// sorted by amount_share descending.
/// amount_share is computed over the WHOLE snapshot (all symbols), not just
/// the symbols present in the SectorMap.
pub fn sector_action(
    view: &dyn MarketView,
    sector_map: &SectorMap,
    cfg: &P2Config,
) -> Vec<SectorAction> {
    let Some(&today) = view.trading_days(1).first() else {
        return Vec::new();
    };
    let Ok(snap) = view.snapshot(today) else {
        return Vec::new();
    };

    // Whole-market amount sum (denominator for amount_share).
    let market_amount: i64 = snap.values().map(|r| r.amount).sum();

    let mut results = Vec::new();

    for sector in sector_map.sectors() {
        let members = sector_map.members(sector);
        let mut co_rising = 0usize;
        let mut limit_ups = 0usize;
        let mut sector_amount = 0i64;

        for sym in members {
            if let Some(r) = snap.get(sym.as_str()) {
                sector_amount += r.amount;
                if r.change_ratio >= cfg.min_change_pct {
                    co_rising += 1;
                }
                if r.change_ratio >= cfg.limit_up_pct {
                    limit_ups += 1;
                }
            }
        }

        if co_rising < cfg.min_co_rising {
            continue;
        }

        let amount_share = if market_amount > 0 {
            sector_amount as f64 / market_amount as f64
        } else {
            0.0
        };

        results.push(SectorAction {
            sector: sector.to_string(),
            co_rising,
            limit_ups,
            amount_share,
            sector_amount,
        });
    }

    results.sort_by(|a, b| b.amount_share.partial_cmp(&a.amount_share).unwrap());
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sector_map::SectorMap;
    use krx_view::{row, DayRow, MemoryView};
    use std::collections::{BTreeMap, HashMap};

    fn make_sector_map(map: HashMap<&str, Vec<&str>>) -> SectorMap {
        let mut sm = SectorMap::default();
        for (sector, syms) in map {
            let syms_owned: Vec<String> = syms.iter().map(|s| s.to_string()).collect();
            for sym in &syms_owned {
                sm.reverse.insert(sym.clone(), sector.to_string());
            }
            sm.map.insert(sector.to_string(), syms_owned);
        }
        sm
    }

    /// 4-member sector where 3 are up ≥ 12%.
    fn rising_fixture() -> (MemoryView, SectorMap) {
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        // Sector members: A up 12%, B up 12%, C up 12%, D flat.
        snap.insert("A".into(), {
            let mut r = row("A", 112, 12.0, 2_000_000_000, 1_000_000_000_000);
            r.amount = 2_000_000_000;
            r
        });
        snap.insert("B".into(), {
            let mut r = row("B", 112, 12.0, 2_000_000_000, 1_000_000_000_000);
            r.amount = 2_000_000_000;
            r
        });
        snap.insert("C".into(), {
            let mut r = row("C", 112, 12.0, 2_000_000_000, 1_000_000_000_000);
            r.amount = 2_000_000_000;
            r
        });
        snap.insert("D".into(), {
            let mut r = row("D", 100, 0.0, 1_000_000_000, 1_000_000_000_000);
            r.amount = 1_000_000_000;
            r
        });
        // Non-sector market participant.
        snap.insert("MKT".into(), {
            let mut r = row("MKT", 100, 0.0, 3_000_000_000, 5_000_000_000_000);
            r.amount = 3_000_000_000;
            r
        });
        let mut days = BTreeMap::new();
        days.insert(20260101, snap);
        let view = MemoryView::new(20260101, days);
        let sm = make_sector_map(HashMap::from([("방산", vec!["A", "B", "C", "D"])]));
        (view, sm)
    }

    #[test]
    fn sector_with_three_co_rising_fires() {
        let (view, sm) = rising_fixture();
        let actions = sector_action(&view, &sm, &P2Config::default());
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].co_rising, 3);
        assert_eq!(actions[0].limit_ups, 0);
        // sector amount = A+B+C+D = 7B; market = 7B + 3B = 10B
        assert!((actions[0].amount_share - 0.7).abs() < 1e-9);
    }

    #[test]
    fn sector_with_one_rising_does_not_fire() {
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        snap.insert("A".into(), {
            let mut r = row("A", 112, 12.0, 1_000_000_000, 1_000_000_000_000);
            r.amount = 1_000_000_000;
            r
        });
        snap.insert("B".into(), {
            let mut r = row("B", 100, 1.0, 1_000_000_000, 1_000_000_000_000);
            r.amount = 1_000_000_000;
            r
        });
        let mut days = BTreeMap::new();
        days.insert(20260101, snap);
        let view = MemoryView::new(20260101, days);
        let sm = make_sector_map(HashMap::from([("반도체", vec!["A", "B"])]));
        let actions = sector_action(&view, &sm, &P2Config::default());
        assert!(actions.is_empty(), "1 co-rising < min_co_rising=2 should not fire");
    }

    #[test]
    fn amount_share_denominator_is_whole_market() {
        // Verify: denominator includes non-sector symbols.
        let (view, sm) = rising_fixture();
        let actions = sector_action(&view, &sm, &P2Config::default());
        // Total market = 2B+2B+2B+1B (sector) + 3B (MKT) = 10B.
        // sector_amount (A+B+C+D) = 7B.  share = 0.70.
        assert!((actions[0].amount_share - 0.70).abs() < 1e-9);
    }
}
