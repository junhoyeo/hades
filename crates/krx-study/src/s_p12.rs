//! S-P12: Crowding episodes — first day sector crosses crowded (abs>=10% share).
//! Sector equal-weight return vs market over next 20d.
//!
//! Pre-registered criterion: −3%p vs market at D+20, n >= 10 episodes.

use crate::{
    forward::{fwd_market_return, fwd_mean_return},
    labels::{regime_bucket, LabelMap},
    sweep::sweep_dates,
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{crowding, P12Config, SectorMap};
use krx_view::{clamp, MarketView};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
struct Episode {
    date: i32,
    sector: String,
    sector_ret20: Option<f64>,
    mkt_ret20: Option<f64>,
    excess20: Option<f64>,
    regime: String,
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p12: open_parent failed: {e}");
            return StudyHeadline {
                name: "P12",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "−3%p vs market D+20, n>=10 episodes",
            };
        }
    };

    let sector_map_path = paths.corpus_dir.join("sector_map.json");
    let sector_map = match SectorMap::from_json_file(&sector_map_path) {
        Ok(sm) => sm,
        Err(e) => {
            eprintln!("s_p12: sector_map load failed: {e}");
            return StudyHeadline {
                name: "P12",
                n: 0,
                primary_metric: "no sector map".to_string(),
                verdict: Verdict::Conditional,
                criterion: "−3%p vs market D+20, n>=10 episodes",
            };
        }
    };

    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let cfg = P12Config::default();

    // Track which sectors we've already seen cross the threshold
    // (only the FIRST crossing per sector is an episode)
    let mut sector_first_seen: HashSet<String> = HashSet::new();
    let mut episodes: Vec<Episode> = Vec::new();

    for &anchor in &all_days {
        let Ok(clamped) = clamp(&parent as &dyn MarketView, anchor) else {
            continue;
        };

        // SIGNAL SIDE: crowding on clamped view
        let crowdings = crowding(&clamped as &dyn MarketView, &sector_map, &cfg);
        for c in crowdings {
            if !c.crowded {
                continue;
            }
            // Only record first crossing
            if sector_first_seen.contains(&c.sector) {
                continue;
            }
            sector_first_seen.insert(c.sector.clone());

            let members: Vec<String> = sector_map.members(&c.sector).to_vec();

            // EVALUATION SIDE: sector equal-weight return vs market over next 20d
            let sector_ret20 = fwd_mean_return(
                &parent as &dyn MarketView,
                &members,
                anchor,
                20,
                &all_days,
            );
            let mkt_ret20 = fwd_market_return(&parent as &dyn MarketView, anchor, 20, &all_days);
            let excess20 = match (sector_ret20, mkt_ret20) {
                (Some(s), Some(m)) => Some(s - m),
                _ => None,
            };

            episodes.push(Episode {
                date: anchor,
                sector: c.sector.clone(),
                sector_ret20,
                mkt_ret20,
                excess20,
                regime: regime_bucket(anchor, labels),
            });
        }
    }

    let exc20: Vec<f64> = episodes.iter().filter_map(|e| e.excess20).collect();
    let n = exc20.len();
    let mean = if n > 0 { exc20.iter().sum::<f64>() / n as f64 } else { 0.0 };

    // Criterion: excess <= -3%p, n >= 10
    let verdict = evaluate(mean, -0.03, n, 10, true);

    // Regime decomposition
    let mut by_regime: HashMap<String, Vec<f64>> = HashMap::new();
    for e in &episodes {
        if let Some(exc) = e.excess20 {
            by_regime.entry(e.regime.clone()).or_default().push(exc);
        }
    }

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P12 Crowding Episodes → Sector Return vs Market D+20\n\n\
         **Pre-registered criterion**: −3%p vs market at D+20, n >= 10 episodes\n\
         > Only the FIRST day a sector crosses the crowded threshold counts as an episode.\n\n\
         ## Results\n\n\
         n={n} crowding episodes\n\
         mean sector excess20={:.2}%\n\n\
         **VERDICT: {verdict}** (criterion: −3%p exc D+20, n>=10)\n\n",
        mean * 100.0,
    );

    md.push_str("## Episodes\n\n");
    md.push_str("| Date | Sector | sector_ret20 | mkt_ret20 | excess20 |\n");
    md.push_str("|---|---|---|---|---|\n");
    for e in &episodes {
        md.push_str(&format!(
            "| {} | {} | {:.2}% | {:.2}% | {:.2}% |\n",
            e.date,
            e.sector,
            e.sector_ret20.unwrap_or(f64::NAN) * 100.0,
            e.mkt_ret20.unwrap_or(f64::NAN) * 100.0,
            e.excess20.unwrap_or(f64::NAN) * 100.0,
        ));
    }

    md.push_str("\n## Regime Decomposition\n\n");
    md.push_str("| Regime | n | mean excess20 |\n");
    md.push_str("|---|---|---|\n");
    let mut keys: Vec<&String> = by_regime.keys().collect();
    keys.sort();
    for k in keys {
        let vals = &by_regime[k];
        let m = vals.iter().sum::<f64>() / vals.len() as f64;
        md.push_str(&format!("| {} | {} | {:.2}% |\n", k, vals.len(), m * 100.0));
    }

    let path = paths.out_dir.join("p12_crowding.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P12",
        n,
        primary_metric: format!("excess D+20={:.2}%", mean * 100.0),
        verdict,
        criterion: "−3%p vs market D+20, n>=10 episodes",
    }
}
