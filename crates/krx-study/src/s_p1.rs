//! S-P1: New entrants into turnover top-3 → forward excess return.
//!
//! Pre-registered criterion: +3%p excess at D+20, win rate > 50%, n >= 30.
//! Two variants: all-market and KOSDAQ-only.

use crate::{
    controls::control_excess,
    forward::fwd_return,
    labels::{regime_bucket, LabelMap},
    sweep::{ipo_guard, sweep_dates},
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{new_entrants, P1Config};
use krx_view::{clamp, MarketView, ParquetMarketView};
use std::collections::HashMap;

const HORIZONS: &[usize] = &[1, 5, 10, 20];

#[derive(Clone, Debug)]
struct Event {
    date: i32,
    symbol: String,
    ret1: Option<f64>,
    ret5: Option<f64>,
    ret10: Option<f64>,
    ret20: Option<f64>,
    exc1: Option<f64>,
    exc5: Option<f64>,
    exc10: Option<f64>,
    exc20: Option<f64>,
    regime: String,
}

fn run_variant(
    parent: &ParquetMarketView,
    all_days: &[i32],
    cfg: &P1Config,
    labels: &LabelMap,
) -> Vec<Event> {
    let mut events = Vec::new();

    for &anchor in all_days {
        let Ok(clamped) = clamp(parent as &dyn MarketView, anchor) else {
            continue;
        };
        let entrants = new_entrants(&clamped as &dyn MarketView, cfg);
        if entrants.is_empty() {
            continue;
        }

        // IPO guard: filter out symbols not in universe on T-1
        let signals: Vec<String> = entrants
            .iter()
            .filter(|e| ipo_guard(parent as &dyn MarketView, &e.symbol, anchor, all_days))
            .map(|e| e.symbol.clone())
            .collect();
        if signals.is_empty() {
            continue;
        }

        // EVALUATION SIDE: forward returns from parent view
        let excesses = control_excess(
            parent as &dyn MarketView,
            &signals,
            anchor,
            all_days,
            HORIZONS,
        );

        let regime = regime_bucket(anchor, labels);

        for sym in &signals {
            let event = Event {
                date: anchor,
                symbol: sym.clone(),
                // EVALUATION SIDE
                ret1: fwd_return(parent as &dyn MarketView, sym, anchor, 1, all_days),
                ret5: fwd_return(parent as &dyn MarketView, sym, anchor, 5, all_days),
                ret10: fwd_return(parent as &dyn MarketView, sym, anchor, 10, all_days),
                ret20: fwd_return(parent as &dyn MarketView, sym, anchor, 20, all_days),
                exc1: excesses[0],
                exc5: excesses[1],
                exc10: excesses[2],
                exc20: excesses[3],
                regime: regime.clone(),
            };
            events.push(event);
        }
    }
    events
}

fn format_table(events: &[Event]) -> String {
    let mut out = String::new();
    out.push_str("| Date | Symbol | ret1 | ret5 | ret10 | ret20 | exc20 |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for e in events.iter().take(100) {
        out.push_str(&format!(
            "| {} | {} | {:.2}% | {:.2}% | {:.2}% | {:.2}% | {:.2}% |\n",
            e.date,
            e.symbol,
            e.ret1.unwrap_or(f64::NAN) * 100.0,
            e.ret5.unwrap_or(f64::NAN) * 100.0,
            e.ret10.unwrap_or(f64::NAN) * 100.0,
            e.ret20.unwrap_or(f64::NAN) * 100.0,
            e.exc20.unwrap_or(f64::NAN) * 100.0,
        ));
    }
    if events.len() > 100 {
        out.push_str(&format!("… ({} total events)\n", events.len()));
    }
    out
}

fn aggregate_stats(events: &[Event]) -> Option<(f64, f64, f64, f64, f64, usize)> {
    // Returns (mean_exc20, median_exc20, std_exc20, win_rate, t_stat, n)
    let exc20: Vec<f64> = events.iter().filter_map(|e| e.exc20).collect();
    let s = crate::StudyStats::compute(&exc20)?;
    Some((s.mean, s.median, s.std, s.win_rate, s.t_stat, s.n))
}

fn regime_table(events: &[Event]) -> String {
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

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p1: open_parent failed: {e}");
            return StudyHeadline {
                name: "P1",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "+3%p exc D+20, win>50%, n>=30",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);

    // Variant A: all markets
    let cfg_all = P1Config { top_n: 3, window: 20, market: None };
    let events_all = run_variant(&parent, &all_days, &cfg_all, labels);

    // Variant B: KOSDAQ only
    let cfg_kq = P1Config { top_n: 3, window: 20, market: Some("KOSDAQ".to_string()) };
    let events_kq = run_variant(&parent, &all_days, &cfg_kq, labels);

    std::fs::create_dir_all(&paths.out_dir).ok();

    // Write all-market report
    {
        let stats_all = aggregate_stats(&events_all);
        let (mean_exc20, _med, _std, win_rate, t_stat, n) =
            stats_all.unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0, 0));
        let verdict = evaluate(mean_exc20, 0.03, n, 30, win_rate > 0.5);

        let mut md = format!(
            "# P1 New Entrant — All Markets\n\n\
             **Pre-registered criterion**: +3%p excess at D+20, win rate > 50%, n >= 30\n\n\
             ## Results\n\nn={n} events, mean_exc20={:.2}%, win_rate={:.1}%, t={:.2}\n\n",
            mean_exc20 * 100.0,
            win_rate * 100.0,
            t_stat
        );
        md.push_str(&format!("**VERDICT: {verdict}** (criterion: +3%p exc D+20, win>50%, n>=30)\n\n"));
        md.push_str("## Event Table (first 100)\n\n");
        md.push_str(&format_table(&events_all));
        md.push_str("\n## Regime Decomposition\n\n");
        md.push_str(&regime_table(&events_all));

        let path = paths.out_dir.join("p1_all.md");
        std::fs::write(&path, md).ok();
    }

    // Write KOSDAQ report
    {
        let stats_kq = aggregate_stats(&events_kq);
        let (mean_exc20_kq, _med, _std, win_rate_kq, t_stat_kq, n_kq) =
            stats_kq.unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0, 0));
        let verdict_kq = evaluate(mean_exc20_kq, 0.03, n_kq, 30, win_rate_kq > 0.5);

        let mut md = format!(
            "# P1 New Entrant — KOSDAQ Only\n\n\
             **Pre-registered criterion**: +3%p excess at D+20, win rate > 50%, n >= 30\n\n\
             ## Results\n\nn={n_kq} events, mean_exc20={:.2}%, win_rate={:.1}%, t={:.2}\n\n",
            mean_exc20_kq * 100.0,
            win_rate_kq * 100.0,
            t_stat_kq
        );
        md.push_str(&format!("**VERDICT: {verdict_kq}** (criterion: +3%p exc D+20, win>50%, n>=30)\n\n"));
        md.push_str("## Event Table (first 100)\n\n");
        md.push_str(&format_table(&events_kq));
        md.push_str("\n## Regime Decomposition\n\n");
        md.push_str(&regime_table(&events_kq));

        let path = paths.out_dir.join("p1_kosdaq.md");
        std::fs::write(&path, md).ok();
    }

    // Headline uses all-market variant
    let (mean_exc20, _med, _std, win_rate, _t, n) =
        aggregate_stats(&events_all).unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0, 0));
    let verdict = evaluate(mean_exc20, 0.03, n, 30, win_rate > 0.5);

    StudyHeadline {
        name: "P1",
        n,
        primary_metric: format!("exc D+20={:.2}%, win={:.1}%", mean_exc20 * 100.0, win_rate * 100.0),
        verdict,
        criterion: "+3%p exc D+20, win>50%, n>=30",
    }
}
