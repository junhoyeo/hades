//! P12 — group crowding.
//!
//! Provenance: "한화 3사 합계 2.78조 = 양시장 22.2조의 12.5%"
//! vs 에코프로 10.4% in 2023.
//!
//! When a sector's trading-value share of the whole market exceeds an
//! absolute threshold (abs_share_alert ≥ 10%) **or** its share has inflated
//! ≥ 3× relative to a rolling baseline (rel_alert), the group is crowded —
//! a signal to reduce or rotate (S3 / R2 rock-paper-scissors).

use crate::sector_map::SectorMap;
use krx_view::MarketView;

/// Configuration for P12.
#[derive(Clone, Debug)]
pub struct P12Config {
    /// Number of prior trading days to compute the baseline median (default 60).
    pub baseline_days: usize,
    /// Absolute share alert: share_today >= this → crowded (default 0.10 = 10%).
    pub abs_share_alert: f64,
    /// Relative alert: share_today / baseline_median >= this → crowded (default 3.0).
    pub rel_alert: f64,
}

impl Default for P12Config {
    fn default() -> Self {
        Self { baseline_days: 60, abs_share_alert: 0.10, rel_alert: 3.0 }
    }
}

/// Crowding status for one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Crowding {
    pub sector: String,
    pub share_today: f64,
    /// Median of daily share over the baseline window.
    pub share_baseline: f64,
    /// share_today / share_baseline (0.0 when baseline == 0).
    pub crowding_ratio: f64,
    pub crowded: bool,
}

/// Compute market amount for a sector on a given snapshot.
fn sector_market_share(
    view: &dyn MarketView,
    date: i32,
    members: &[String],
) -> Option<(f64, i64)> {
    let snap = view.snapshot(date).ok()?;
    let market_amount: i64 = snap.values().map(|r| r.amount).sum();
    if market_amount == 0 {
        return None;
    }
    let sector_amount: i64 =
        members.iter().filter_map(|s| snap.get(s.as_str())).map(|r| r.amount).sum();
    Some((sector_amount as f64 / market_amount as f64, market_amount))
}

fn median(mut vals: Vec<f64>) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = vals.len();
    if n.is_multiple_of(2) {
        (vals[n / 2 - 1] + vals[n / 2]) / 2.0
    } else {
        vals[n / 2]
    }
}

/// Crowding status for every sector in `sector_map`, sorted by share_today desc.
pub fn crowding(
    view: &dyn MarketView,
    sector_map: &SectorMap,
    cfg: &P12Config,
) -> Vec<Crowding> {
    let Some(&today) = view.trading_days(1).first() else {
        return Vec::new();
    };

    // Baseline days (excluding today).
    let baseline_dates = {
        let all = view.trading_days(cfg.baseline_days + 1);
        // Exclude today (last element).
        if all.last() == Some(&today) {
            all[..all.len() - 1].to_vec()
        } else {
            all
        }
    };

    let mut results = Vec::new();

    for sector in sector_map.sectors() {
        let members = sector_map.members(sector);

        let Some((share_today, _)) = sector_market_share(view, today, members) else {
            continue;
        };

        // Compute baseline shares over the prior baseline_days.
        let baseline_shares: Vec<f64> = baseline_dates
            .iter()
            .filter_map(|&d| sector_market_share(view, d, members).map(|(s, _)| s))
            .collect();

        let share_baseline = median(baseline_shares);

        let crowding_ratio = if share_baseline > 0.0 {
            share_today / share_baseline
        } else {
            0.0
        };

        let crowded =
            share_today >= cfg.abs_share_alert || crowding_ratio >= cfg.rel_alert;

        results.push(Crowding {
            sector: sector.to_string(),
            share_today,
            share_baseline,
            crowding_ratio,
            crowded,
        });
    }

    results.sort_by(|a, b| b.share_today.partial_cmp(&a.share_today).unwrap());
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

    /// Build a view where a sector has `baseline_days` of ~2% share then
    /// today jumps to `today_share_pct`% of a market of 100B.
    fn build_view(baseline_share: f64, today_share: f64, baseline_days: usize) -> MemoryView {
        let mut days: BTreeMap<i32, BTreeMap<String, DayRow>> = BTreeMap::new();
        let market_amount = 100_000_000_000i64; // 100B reference

        for i in 0..baseline_days as i32 {
            let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
            let sector_amt = (market_amount as f64 * baseline_share) as i64;
            let other_amt = market_amount - sector_amt;

            let mut s = row("SEC", 100, 0.0, sector_amt, 1_000_000_000_000);
            s.amount = sector_amt;
            snap.insert("SEC".into(), s);

            let mut o = row("OTHER", 100, 0.0, other_amt, 5_000_000_000_000);
            o.amount = other_amt;
            snap.insert("OTHER".into(), o);

            days.insert(20260101 + i, snap);
        }

        // Today.
        let today = 20260101 + baseline_days as i32;
        let mut snap: BTreeMap<String, DayRow> = BTreeMap::new();
        let sector_amt = (market_amount as f64 * today_share) as i64;
        let other_amt = market_amount - sector_amt;
        let mut s = row("SEC", 100, 0.0, sector_amt, 1_000_000_000_000);
        s.amount = sector_amt;
        snap.insert("SEC".into(), s);
        let mut o = row("OTHER", 100, 0.0, other_amt, 5_000_000_000_000);
        o.amount = other_amt;
        snap.insert("OTHER".into(), o);
        days.insert(today, snap);

        MemoryView::new(today, days)
    }

    #[test]
    fn absolute_flag_fires_when_share_over_10_pct() {
        // Sector ramps from ~2% to 12%.
        let view = build_view(0.02, 0.12, 60);
        let sm = make_sector_map(HashMap::from([("한화", vec!["SEC"])]));
        let cfg = P12Config::default();
        let results = crowding(&view, &sm, &cfg);
        let han = results.iter().find(|c| c.sector == "한화").unwrap();
        assert!(han.crowded, "12% share must trigger abs alert: {han:?}");
        assert!(
            han.share_today >= cfg.abs_share_alert,
            "share_today={} < abs_alert",
            han.share_today
        );
    }

    #[test]
    fn relative_flag_fires_when_ratio_over_3x() {
        // Sector: baseline ~1%, today ~4% → ratio ~4× >= 3.0.
        let view = build_view(0.01, 0.04, 60);
        let sm = make_sector_map(HashMap::from([("에코프로", vec!["SEC"])]));
        let cfg = P12Config::default();
        let results = crowding(&view, &sm, &cfg);
        let eco = results.iter().find(|c| c.sector == "에코프로").unwrap();
        assert!(eco.crowded, "4×baseline must trigger rel alert: {eco:?}");
        assert!(
            eco.crowding_ratio >= cfg.rel_alert,
            "crowding_ratio={} < rel_alert",
            eco.crowding_ratio
        );
    }

    #[test]
    fn flat_sector_does_not_flag() {
        // Flat at 3% — below abs(10%) and ratio≈1.0 < 3.0.
        let view = build_view(0.03, 0.03, 60);
        let sm = make_sector_map(HashMap::from([("조선", vec!["SEC"])]));
        let results = crowding(&view, &sm, &P12Config::default());
        let ship = results.iter().find(|c| c.sector == "조선").unwrap();
        assert!(!ship.crowded, "flat sector should not be flagged: {ship:?}");
    }
}
