//! S-P6: Weekly failure count >= 3 → next-week market return vs unconditional.
//!
//! Pre-registered criterion: −1%p vs unconditional weekly mean, n >= 15 weeks.

use crate::{
    forward::fwd_market_return,
    labels::{regime_bucket, LabelMap},
    sweep::sweep_dates,
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_signals::{weekly_failure_count, P6Config};
use krx_view::{clamp, MarketView};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct WeekObs {
    friday: i32,
    failure_count: usize,
    next_week_ret: Option<f64>,
    regime: String,
}

/// Find last trading day of each ISO week in the anchor date list.
fn week_ends(all_days: &[i32]) -> Vec<i32> {
    if all_days.is_empty() {
        return Vec::new();
    }
    // Group by (year, week_of_year). We use a simple approach: the last trading
    // day before the next Monday (or end of list).
    // We detect week boundaries by checking if the next date is in a different
    // "week" — approximated by: diff to next date > 2 days (Fri→Mon = 3 days).
    let mut ends = Vec::new();
    for i in 0..all_days.len() {
        let is_last = if i + 1 < all_days.len() {
            // If next trading day is more than 2 calendar days away, this is the week end
            // Convert YYYYMMDD difference to approximate day diff
            let d0 = yyyymmdd_to_approx_days(all_days[i]);
            let d1 = yyyymmdd_to_approx_days(all_days[i + 1]);
            d1 - d0 > 2
        } else {
            true
        };
        if is_last {
            ends.push(all_days[i]);
        }
    }
    ends
}

fn yyyymmdd_to_approx_days(d: i32) -> i32 {
    let y = d / 10000;
    let m = (d / 100) % 100;
    let day = d % 100;
    let yy = y - 1;
    let days_y = 365 * yy + yy / 4 - yy / 100 + yy / 400;
    let days_m = [0i32, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 1 } else { 0 };
    let extra = if m > 2 { leap } else { 0 };
    days_y + days_m[(m as usize) - 1] + extra + day
}

pub fn run(paths: &StudyPaths, labels: &LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p6: open_parent failed: {e}");
            return StudyHeadline {
                name: "P6",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "−1%p vs unconditional weekly mean, n>=15 weeks",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);
    let cfg = P6Config::default();

    let fridays = week_ends(&all_days);
    let mut observations: Vec<WeekObs> = Vec::new();

    // Unconditional weekly returns (all weeks)
    let mut all_weekly_rets: Vec<f64> = Vec::new();
    for &friday in &fridays {
        let friday_idx = all_days.iter().position(|&d| d == friday);
        // Find the start of this week (5 trading days back)
        let week_start_idx = friday_idx.and_then(|i| i.checked_sub(4));
        let week_start = week_start_idx.map(|i| all_days[i]);

        // EVALUATION SIDE: next-week return
        let next_week_start_idx = friday_idx.map(|i| i + 1);
        let next_week_end_idx = friday_idx.map(|i| i + 5);
        let next_week_ret = if let (Some(ns), Some(ne)) = (next_week_start_idx, next_week_end_idx) {
            if ne < all_days.len() {
                let ns_date = all_days[ns];
                let ne_date = all_days[ne];
                // EVALUATION SIDE: market return from parent view
                fwd_market_return(&parent as &dyn MarketView, ns_date, ne - ns, &all_days)
                    .or_else(|| {
                        // Fallback: compute as close(friday) → close(ne_date)
                        let snap_f = parent.snapshot(friday).ok()?;
                        let snap_ne = parent.snapshot(ne_date).ok()?;
                        let (mut wt, mut wn) = (0f64, 0f64);
                        for (sym, r1) in snap_ne {
                            if let Some(r0) = snap_f.get(sym) {
                                if r0.close > 0 && r0.shares > 0 {
                                    wt += r0.shares as f64 * r0.close as f64;
                                    wn += r0.shares as f64 * r1.close as f64;
                                }
                            }
                        }
                        if wt > 0.0 { Some(wn / wt - 1.0) } else { None }
                    })
            } else {
                None
            }
        } else {
            None
        };
        if let Some(r) = next_week_ret {
            all_weekly_rets.push(r);
        }

        // Count failures using clamped view at friday
        let failure_count = if let Ok(clamped) = clamp(&parent as &dyn MarketView, friday) {
            weekly_failure_count(&clamped as &dyn MarketView, &cfg)
        } else {
            0
        };

        let _ = week_start; // used implicitly
        observations.push(WeekObs {
            friday,
            failure_count,
            next_week_ret,
            regime: regime_bucket(friday, labels),
        });
    }

    // Signal weeks: failure_count >= 3
    let signal_obs: Vec<&WeekObs> =
        observations.iter().filter(|o| o.failure_count >= 3).collect();

    let signal_rets: Vec<f64> = signal_obs.iter().filter_map(|o| o.next_week_ret).collect();
    let n = signal_rets.len();
    let signal_mean = if n > 0 {
        signal_rets.iter().sum::<f64>() / n as f64
    } else {
        0.0
    };

    let unconditional_mean = if !all_weekly_rets.is_empty() {
        all_weekly_rets.iter().sum::<f64>() / all_weekly_rets.len() as f64
    } else {
        0.0
    };

    let excess = signal_mean - unconditional_mean;

    // Verdict: excess <= -1%p, n >= 15
    let verdict = evaluate(excess, -0.01, n, 15, true);

    // Regime decomposition for signal weeks
    let mut by_regime: HashMap<String, Vec<f64>> = HashMap::new();
    for o in &signal_obs {
        if let Some(r) = o.next_week_ret {
            by_regime.entry(o.regime.clone()).or_default().push(r);
        }
    }

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P6 Weekly Failure Count ≥ 3 → Next-Week Market Return\n\n\
         **Pre-registered criterion**: −1%p vs unconditional weekly mean, n >= 15 weeks\n\n\
         ## Results\n\n\
         Total weeks: {}, signal weeks (≥3 failures): {n}\n\
         Signal mean next-week ret: {:.2}%\n\
         Unconditional mean next-week ret: {:.2}%\n\
         Excess: {:.2}%\n\n\
         **VERDICT: {verdict}** (criterion: −1%p vs unconditional, n>=15)\n\n",
        observations.len(),
        signal_mean * 100.0,
        unconditional_mean * 100.0,
        excess * 100.0,
    );

    md.push_str("## Signal Weeks\n\n");
    md.push_str("| Friday | Failures | next_week_ret |\n");
    md.push_str("|---|---|---|\n");
    for o in &signal_obs {
        md.push_str(&format!(
            "| {} | {} | {:.2}% |\n",
            o.friday,
            o.failure_count,
            o.next_week_ret.unwrap_or(f64::NAN) * 100.0,
        ));
    }

    md.push_str("\n## Regime Decomposition (signal weeks)\n\n");
    md.push_str("| Regime | n | mean next_week_ret |\n");
    md.push_str("|---|---|---|\n");
    let mut keys: Vec<&String> = by_regime.keys().collect();
    keys.sort();
    for k in keys {
        let vals = &by_regime[k];
        let mean = vals.iter().sum::<f64>() / vals.len() as f64;
        md.push_str(&format!("| {} | {} | {:.2}% |\n", k, vals.len(), mean * 100.0));
    }

    let path = paths.out_dir.join("p6_failure_count.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P6",
        n,
        primary_metric: format!("excess={:.2}% (signal={:.2}%, uncond={:.2}%)", excess * 100.0, signal_mean * 100.0, unconditional_mean * 100.0),
        verdict,
        criterion: "−1%p vs unconditional weekly mean, n>=15 weeks",
    }
}
