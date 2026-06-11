//! S-P11: EWY volume spike (>=2×) → market return D+2..D+5 vs unconditional 3-day mean.
//!
//! Pre-registered criterion: −1.5%p vs unconditional 3-day mean; CONDITIONAL ceiling (n>=5).

use crate::{
    labels::{regime_bucket, LabelMap},
    stats::bootstrap_ci_mean,
    sweep::sweep_dates,
    verdict::{evaluate_thin, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{etf_volume_spike, P11Config};
use krx_view::{series::ClampedSeries, MarketView};

#[derive(Clone, Debug)]
struct Event {
    spike_date: i32,
    ret_d2_d5: Option<f64>, // market return from D+2 to D+5 (3-day window)
    regime: String,
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p11: open_parent failed: {e}");
            return StudyHeadline {
                name: "P11",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "−1.5%p D+2..D+5 vs unconditional 3-day mean; CONDITIONAL ceiling n>=5",
            };
        }
    };

    // Load EWY series
    let ewy_path = paths.data_dir.join("overseas").join("EWY.parquet");
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let cfg = P11Config::default();

    let mut events: Vec<Event> = Vec::new();

    for &anchor in &all_days {
        // SIGNAL SIDE: ClampedSeries at anchor
        let series = match ClampedSeries::open(&ewy_path, anchor) {
            Ok(s) => s,
            Err(_) => continue,
        };

        if etf_volume_spike(&series, &cfg).is_none() {
            continue;
        }

        // EVALUATION SIDE: market return D+2..D+5 from parent view
        // "D+2..D+5" = 3 trading days starting at D+2
        let t_idx = all_days.iter().position(|&d| d == anchor);
        let ret_d2_d5 = t_idx.and_then(|i| {
            let d2_idx = i + 2;
            let d5_idx = i + 5;
            if d5_idx >= all_days.len() {
                return None;
            }
            let d2 = all_days[d2_idx];
            let d5 = all_days[d5_idx];
            // EVALUATION SIDE: close(D+2) → close(D+5), 3-day mcap-weighted return
            let snap_d2 = parent.snapshot(d2).ok()?;
            let snap_d5 = parent.snapshot(d5).ok()?;
            let (mut wt, mut wn) = (0f64, 0f64);
            for (sym, r5) in snap_d5 {
                if let Some(r2) = snap_d2.get(sym) {
                    if r2.close > 0 && r2.shares > 0 {
                        wt += r2.shares as f64 * r2.close as f64;
                        wn += r2.shares as f64 * r5.close as f64;
                    }
                }
            }
            if wt > 0.0 { Some(wn / wt - 1.0) } else { None }
        });

        events.push(Event {
            spike_date: anchor,
            ret_d2_d5,
            regime: regime_bucket(anchor, labels),
        });
    }

    // Unconditional 3-day (D+2..D+5) market returns over all anchor days
    let mut unconditional: Vec<f64> = Vec::new();
    for &anchor in &all_days {
        let t_idx = all_days.iter().position(|&d| d == anchor);
        if let Some(i) = t_idx {
            let d2_idx = i + 2;
            let d5_idx = i + 5;
            if d5_idx < all_days.len() {
                let d2 = all_days[d2_idx];
                let d5 = all_days[d5_idx];
                if let (Ok(snap_d2), Ok(snap_d5)) =
                    (parent.snapshot(d2), parent.snapshot(d5))
                {
                    let (mut wt, mut wn) = (0f64, 0f64);
                    for (sym, r5) in snap_d5 {
                        if let Some(r2) = snap_d2.get(sym) {
                            if r2.close > 0 && r2.shares > 0 {
                                wt += r2.shares as f64 * r2.close as f64;
                                wn += r2.shares as f64 * r5.close as f64;
                            }
                        }
                    }
                    if wt > 0.0 {
                        unconditional.push(wn / wt - 1.0);
                    }
                }
            }
        }
    }

    let signal_rets: Vec<f64> = events.iter().filter_map(|e| e.ret_d2_d5).collect();
    let n = signal_rets.len();
    let signal_mean = if n > 0 { signal_rets.iter().sum::<f64>() / n as f64 } else { 0.0 };
    let uncond_mean = if !unconditional.is_empty() {
        unconditional.iter().sum::<f64>() / unconditional.len() as f64
    } else {
        0.0
    };
    let excess = signal_mean - uncond_mean;

    let (ci_lo, ci_hi) = bootstrap_ci_mean(&signal_rets, 1000);

    // CONDITIONAL ceiling (n >= 5 for CONDITIONAL; requires n >= 5 and direction right for non-Rejected)
    let verdict = evaluate_thin(excess, -0.015, n, 5);

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P11 Korea ETF Volume Spike → Market D+2..D+5\n\n\
         **Pre-registered criterion**: −1.5%p vs unconditional 3-day mean; \
         CONDITIONAL is the realistic ceiling (n>=5); report n and CI\n\n\
         ## Results\n\n\
         n={n} spike events\n\
         Signal mean D+2..D+5 return: {:.2}%\n\
         Unconditional mean D+2..D+5 return: {:.2}%\n\
         Excess: {:.2}%\n\
         Bootstrap 95% CI (signal mean): [{:.2}%, {:.2}%]\n\n\
         **VERDICT: {verdict}** (criterion: −1.5%p, n>=5; CONDITIONAL ceiling)\n\n",
        signal_mean * 100.0,
        uncond_mean * 100.0,
        excess * 100.0,
        ci_lo * 100.0,
        ci_hi * 100.0,
    );

    md.push_str("## Spike Events\n\n");
    md.push_str("| Spike Date | D+2..D+5 market ret | regime |\n");
    md.push_str("|---|---|---|\n");
    for e in &events {
        md.push_str(&format!(
            "| {} | {:.2}% | {} |\n",
            e.spike_date,
            e.ret_d2_d5.unwrap_or(f64::NAN) * 100.0,
            e.regime,
        ));
    }

    let path = paths.out_dir.join("p11_etf_spike.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P11",
        n,
        primary_metric: format!("excess D+2..D+5={:.2}%, CI=[{:.2}%,{:.2}%]",
            excess * 100.0, ci_lo * 100.0, ci_hi * 100.0),
        verdict,
        criterion: "−1.5%p D+2..D+5 vs unconditional 3-day mean; CONDITIONAL ceiling n>=5",
    }
}
