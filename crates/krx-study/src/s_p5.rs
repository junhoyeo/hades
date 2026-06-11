//! S-P5: Relative strength decile portfolios.
//!
//! Each day rank universe by RS20; top decile vs bottom decile mean next-20d return.
//! Overlapping 20d windows (noted: t-statistics are inflated by overlapping windows).
//!
//! Pre-registered criterion: +3%p spread, n >= 250 days.

use crate::{
    forward::fwd_mean_return,
    labels::{regime_bucket, LabelMap},
    sweep::sweep_dates,
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::relative_strength;
use krx_view::{clamp, MarketView};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct DayObs {
    date: i32,
    top_ret20: Option<f64>,
    bot_ret20: Option<f64>,
    spread20: Option<f64>,
    regime: String,
}

fn regime_table(obs: &[DayObs]) -> String {
    let mut by_regime: HashMap<String, Vec<f64>> = HashMap::new();
    for o in obs {
        if let Some(sp) = o.spread20 {
            by_regime.entry(o.regime.clone()).or_default().push(sp);
        }
    }
    let mut out = String::new();
    out.push_str("| Regime | n days | mean spread20 |\n");
    out.push_str("|---|---|---|\n");
    let mut keys: Vec<&String> = by_regime.keys().collect();
    keys.sort();
    for k in keys {
        let vals = &by_regime[k];
        let mean = vals.iter().sum::<f64>() / vals.len() as f64;
        out.push_str(&format!("| {} | {} | {:.2}% |\n", k, vals.len(), mean * 100.0));
    }
    out
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p5: open_parent failed: {e}");
            return StudyHeadline {
                name: "P5",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "+3%p decile spread, n>=250 days",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let mut observations: Vec<DayObs> = Vec::new();

    for &anchor in &all_days {
        let Ok(clamped) = clamp(&parent as &dyn MarketView, anchor) else {
            continue;
        };

        // Rank universe by RS20 using the CLAMPED view (signal side)
        let universe = clamped.universe();
        let mut rs_scores: Vec<(String, f64)> = universe
            .iter()
            .filter_map(|sym| {
                relative_strength(&clamped as &dyn MarketView, sym, 20)
                    .map(|rs| (sym.clone(), rs))
            })
            .collect();

        if rs_scores.len() < 20 {
            continue; // not enough stocks to form meaningful deciles
        }

        rs_scores.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let n = rs_scores.len();
        let decile = (n / 10).max(1);

        let bottom: Vec<String> = rs_scores[..decile].iter().map(|(s, _)| s.clone()).collect();
        let top: Vec<String> = rs_scores[n - decile..].iter().map(|(s, _)| s.clone()).collect();

        // EVALUATION SIDE: forward returns from parent view
        let top_ret = fwd_mean_return(&parent as &dyn MarketView, &top, anchor, 20, &all_days);
        let bot_ret = fwd_mean_return(&parent as &dyn MarketView, &bottom, anchor, 20, &all_days);

        let spread = match (top_ret, bot_ret) {
            (Some(t), Some(b)) => Some(t - b),
            _ => None,
        };

        observations.push(DayObs {
            date: anchor,
            top_ret20: top_ret,
            bot_ret20: bot_ret,
            spread20: spread,
            regime: regime_bucket(anchor, labels),
        });
    }

    let spreads: Vec<f64> = observations.iter().filter_map(|o| o.spread20).collect();
    let stats = crate::StudyStats::compute(&spreads);
    let (mean, _med, _std, _wr, t_stat, n) = stats
        .map(|s| (s.mean, s.median, s.std, s.win_rate, s.t_stat, s.n))
        .unwrap_or_default();

    let verdict = evaluate(mean, 0.03, n, 250, true);

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P5 Relative Strength — Top vs Bottom Decile\n\n\
         **Pre-registered criterion**: +3%p top-vs-bottom decile spread D+20, n >= 250 days\n\n\
         > **Overlapping windows note**: anchor dates are daily (overlapping 20-day return windows). \
         t-statistics are inflated by autocorrelation. Treat t-stat as indicative only; \
         use spread magnitude and direction as primary verdict inputs.\n\n\
         ## Results\n\n\
         n={n} days, mean spread20={:.2}%, t={:.2} (inflated)\n\n\
         **VERDICT: {verdict}** (criterion: +3%p spread, n>=250 days)\n\n",
        mean * 100.0,
        t_stat,
    );

    md.push_str("## Daily Spread Sample (first 100 days)\n\n");
    md.push_str("| Date | top_ret20 | bot_ret20 | spread20 |\n");
    md.push_str("|---|---|---|---|\n");
    for o in observations.iter().take(100) {
        md.push_str(&format!(
            "| {} | {:.2}% | {:.2}% | {:.2}% |\n",
            o.date,
            o.top_ret20.unwrap_or(f64::NAN) * 100.0,
            o.bot_ret20.unwrap_or(f64::NAN) * 100.0,
            o.spread20.unwrap_or(f64::NAN) * 100.0,
        ));
    }
    if observations.len() > 100 {
        md.push_str(&format!("… ({} total days)\n", observations.len()));
    }

    md.push_str("\n## Regime Decomposition\n\n");
    md.push_str(&regime_table(&observations));

    let path = paths.out_dir.join("p5_relative_strength.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P5",
        n,
        primary_metric: format!("spread D+20={:.2}%", mean * 100.0),
        verdict,
        criterion: "+3%p decile spread, n>=250 days",
    }
}
