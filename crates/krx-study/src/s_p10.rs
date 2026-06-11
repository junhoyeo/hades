//! S-P10: Mega-cap ATH gap → forward excess vs market.
//!
//! Pre-registered criterion: +1.5%p vs market at D+10, n >= 10.
//! CONDITIONAL ceiling if n < 10.

use crate::{
    forward::{fwd_market_return, fwd_return},
    labels::{regime_bucket, LabelMap},
    sweep::{ipo_guard, sweep_dates},
    verdict::{evaluate_thin, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{ath_gaps, P10Config};
use krx_view::{clamp, MarketView};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct Event {
    date: i32,
    symbol: String,
    ret10: Option<f64>,
    mkt10: Option<f64>,
    excess10: Option<f64>,
    regime: String,
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p10: open_parent failed: {e}");
            return StudyHeadline {
                name: "P10",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "+1.5%p vs market D+10, n>=10 (CONDITIONAL ceiling if n<10)",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let cfg = P10Config::default();

    let mut events: Vec<Event> = Vec::new();

    for &anchor in &all_days {
        let Ok(clamped) = clamp(&parent as &dyn MarketView, anchor) else {
            continue;
        };

        // SIGNAL SIDE: ATH gaps on clamped view
        let gaps = ath_gaps(&clamped as &dyn MarketView, &cfg);
        if gaps.is_empty() {
            continue;
        }

        let regime = regime_bucket(anchor, labels);

        for gap in &gaps {
            if !ipo_guard(&parent as &dyn MarketView, &gap.symbol, anchor, &all_days) {
                continue;
            }

            // EVALUATION SIDE: forward returns from parent view
            let ret10 = fwd_return(&parent as &dyn MarketView, &gap.symbol, anchor, 10, &all_days);
            let mkt10 = fwd_market_return(&parent as &dyn MarketView, anchor, 10, &all_days);
            let excess10 = match (ret10, mkt10) {
                (Some(r), Some(m)) => Some(r - m),
                _ => None,
            };

            events.push(Event {
                date: anchor,
                symbol: gap.symbol.clone(),
                ret10,
                mkt10,
                excess10,
                regime: regime.clone(),
            });
        }
    }

    let exc10: Vec<f64> = events.iter().filter_map(|e| e.excess10).collect();
    let n = exc10.len();
    let mean = if n > 0 { exc10.iter().sum::<f64>() / n as f64 } else { 0.0 };

    // CONDITIONAL ceiling if n < 10
    let verdict = evaluate_thin(mean, 0.015, n, 10);

    // Regime decomposition
    let mut by_regime: HashMap<String, Vec<f64>> = HashMap::new();
    for e in &events {
        if let Some(exc) = e.excess10 {
            by_regime.entry(e.regime.clone()).or_default().push(exc);
        }
    }

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P10 Mega-Cap ATH Gap → Forward Excess vs Market\n\n\
         **Pre-registered criterion**: +1.5%p vs market at D+10, n >= 10\n\
         > CONDITIONAL is the realistic ceiling if n < 10 (this signal is rare).\n\n\
         ## Results\n\n\
         n={n} events, mean_exc10={:.2}%\n\n\
         **VERDICT: {verdict}** (criterion: +1.5%p exc D+10, n>=10; CONDITIONAL ceiling if n<10)\n\n",
        mean * 100.0,
    );

    md.push_str("## Events\n\n");
    md.push_str("| Date | Symbol | ret10 | mkt10 | exc10 |\n");
    md.push_str("|---|---|---|---|---|\n");
    for e in &events {
        md.push_str(&format!(
            "| {} | {} | {:.2}% | {:.2}% | {:.2}% |\n",
            e.date,
            e.symbol,
            e.ret10.unwrap_or(f64::NAN) * 100.0,
            e.mkt10.unwrap_or(f64::NAN) * 100.0,
            e.excess10.unwrap_or(f64::NAN) * 100.0,
        ));
    }

    md.push_str("\n## Regime Decomposition\n\n");
    md.push_str("| Regime | n | mean exc10 |\n");
    md.push_str("|---|---|---|\n");
    let mut keys: Vec<&String> = by_regime.keys().collect();
    keys.sort();
    for k in keys {
        let vals = &by_regime[k];
        let m = vals.iter().sum::<f64>() / vals.len() as f64;
        md.push_str(&format!("| {} | {} | {:.2}% |\n", k, vals.len(), m * 100.0));
    }

    let path = paths.out_dir.join("p10_ath_gap.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P10",
        n,
        primary_metric: format!("exc D+10={:.2}%", mean * 100.0),
        verdict,
        criterion: "+1.5%p vs market D+10, n>=10 (CONDITIONAL ceiling if n<10)",
    }
}
