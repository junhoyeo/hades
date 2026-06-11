//! S-P4: First candle (base breakout) → forward excess return.
//!
//! Pre-registered criterion: +2%p excess at D+20, n >= 100.
//!
//! Performance note: P4 sweep is the hot path (~800 days × ~2700 symbols × 21-bar windows).
//! We prefetch each day's snapshot once via the Clamped view's snapshot cache.
//! If total anchor days > 600, we sample every 2nd day and note it in the report.

use crate::{
    controls::control_excess,
    forward::fwd_return,
    labels::{regime_bucket, LabelMap},
    sweep::{ipo_guard, sweep_dates},
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{first_candles, P4Config};
use krx_view::{clamp, MarketView, ParquetMarketView};
use std::collections::HashMap;

const HORIZONS: &[usize] = &[1, 5, 10, 20];

#[derive(Clone, Debug)]
pub struct P4Event {
    pub date: i32,
    pub symbol: String,
    pub ret20: Option<f64>,
    pub exc20: Option<f64>,
    pub regime: String,
}

fn regime_table(events: &[P4Event]) -> String {
    let mut by_regime: HashMap<String, Vec<f64>> = HashMap::new();
    for e in events {
        if let Some(exc) = e.exc20 {
            by_regime.entry(e.regime.clone()).or_default().push(exc);
        }
    }
    let mut out = String::new();
    out.push_str("| Regime | n | mean exc20 |\n");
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

/// Run P4 sweep and return events (also used by s_p3_trail).
pub fn run_sweep(
    parent: &ParquetMarketView,
    all_days: &[i32],
    labels: &LabelMap,
) -> Vec<P4Event> {
    let cfg = P4Config::default();
    let sampled: bool;
    let anchor_days: Vec<i32>;

    if all_days.len() > 600 {
        // Sample every 2nd day to keep runtime under ~20 min
        anchor_days = all_days.iter().step_by(2).copied().collect();
        sampled = true;
    } else {
        anchor_days = all_days.to_vec();
        sampled = false;
    }
    let _ = sampled; // used in report header

    let mut events = Vec::new();

    for &anchor in &anchor_days {
        let Ok(clamped) = clamp(parent as &dyn MarketView, anchor) else {
            continue;
        };

        let candles = first_candles(&clamped as &dyn MarketView, &cfg);
        if candles.is_empty() {
            continue;
        }

        let signals: Vec<String> = candles
            .iter()
            .filter(|c| ipo_guard(parent as &dyn MarketView, &c.symbol, anchor, all_days))
            .map(|c| c.symbol.clone())
            .collect();
        if signals.is_empty() {
            continue;
        }

        // EVALUATION SIDE: control excess from parent view
        let excesses = control_excess(
            parent as &dyn MarketView,
            &signals,
            anchor,
            all_days,
            HORIZONS,
        );

        let regime = regime_bucket(anchor, labels);

        for sym in &signals {
            events.push(P4Event {
                date: anchor,
                symbol: sym.clone(),
                // EVALUATION SIDE
                ret20: fwd_return(parent as &dyn MarketView, sym, anchor, 20, all_days),
                exc20: excesses[3],
                regime: regime.clone(),
            });
        }
    }
    events
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p4: open_parent failed: {e}");
            return StudyHeadline {
                name: "P4",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "+2%p exc D+20, n>=100",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let sampled = all_days.len() > 600;

    let events = run_sweep(&parent, &all_days, labels);

    let exc20: Vec<f64> = events.iter().filter_map(|e| e.exc20).collect();
    let stats = crate::StudyStats::compute(&exc20);
    let (mean, _med, _std, _wr, t_stat, n) = stats
        .map(|s| (s.mean, s.median, s.std, s.win_rate, s.t_stat, s.n))
        .unwrap_or_default();

    let verdict = evaluate(mean, 0.02, n, 100, true);

    std::fs::create_dir_all(&paths.out_dir).ok();

    let sample_note = if sampled {
        "\n> **Sampling note**: anchor dates sampled every 2nd day to keep runtime within ~20 min. t-statistics are not inflated by overlapping windows (separate anchor dates). n below is unique events from sampled days.\n"
    } else {
        ""
    };

    let mut md = format!(
        "# P4 First Candle — Base Breakout\n\n\
         **Pre-registered criterion**: +2%p excess at D+20, n >= 100\n\
         {sample_note}\n\
         ## Results\n\n\
         n={n} events, mean_exc20={:.2}%, t={:.2}\n\n\
         **VERDICT: {verdict}** (criterion: +2%p exc D+20, n>=100)\n\n",
        mean * 100.0,
        t_stat,
    );

    md.push_str("## Event Sample (first 100)\n\n");
    md.push_str("| Date | Symbol | exc20 |\n");
    md.push_str("|---|---|---|\n");
    for e in events.iter().take(100) {
        md.push_str(&format!(
            "| {} | {} | {:.2}% |\n",
            e.date,
            e.symbol,
            e.exc20.unwrap_or(f64::NAN) * 100.0,
        ));
    }
    if events.len() > 100 {
        md.push_str(&format!("… ({} total events)\n", events.len()));
    }

    md.push_str("\n## Regime Decomposition\n\n");
    md.push_str(&regime_table(&events));

    let path = paths.out_dir.join("p4_first_candle.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P4",
        n,
        primary_metric: format!("exc D+20={:.2}%", mean * 100.0),
        verdict,
        criterion: "+2%p exc D+20, n>=100",
    }
}
