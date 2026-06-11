//! S-P13: |market return| on D-2..D windows around expiry/FOMC vs unconditional.
//!
//! Pre-registered criterion: |return| >= 1.25× unconditional mean (full window).

use crate::{
    sweep::sweep_dates,
    verdict::{evaluate, Verdict},
    StudyHeadline, StudyPaths,
};
use krx_view::{calendar::CalendarView, MarketView, ParquetMarketView};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct WindowObs {
    event_date: i32,
    kind: String,
    abs_ret: f64, // |market return| in the D-2..D window
}

/// Market return over a window of trading days.
fn window_abs_return(
    parent: &ParquetMarketView,
    all_days: &[i32],
    event_date: i32,
    lookback: usize, // number of prior trading days to include (2 = D-2..D window)
) -> Option<f64> {
    let idx = all_days.iter().position(|&d| d == event_date)?;
    if idx < lookback {
        return None;
    }
    let start_idx = idx - lookback;
    let start_date = all_days[start_idx];
    let end_date = event_date;

    // EVALUATION SIDE: market return from parent view
    let snap_start = parent.snapshot(start_date).ok()?;
    let snap_end = parent.snapshot(end_date).ok()?;

    let (mut wt, mut wn) = (0f64, 0f64);
    for (sym, r_end) in snap_end {
        if let Some(r_start) = snap_start.get(sym) {
            if r_start.close > 0 && r_start.shares > 0 {
                wt += r_start.shares as f64 * r_start.close as f64;
                wn += r_start.shares as f64 * r_end.close as f64;
            }
        }
    }
    if wt > 0.0 {
        Some((wn / wt - 1.0).abs())
    } else {
        None
    }
}

pub fn run(paths: &StudyPaths, _labels: &crate::labels::LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_p13: open_parent failed: {e}");
            return StudyHeadline {
                name: "P13",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: Verdict::Rejected,
                criterion: "|return| >= 1.25× unconditional mean",
            };
        }
    };

    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);

    // Load calendar
    let cal = match CalendarView::open(&paths.data_dir, *all_days.last().unwrap_or(&20260609)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("s_p13: calendar load failed: {e}");
            return StudyHeadline {
                name: "P13",
                n: 0,
                primary_metric: "no calendar".to_string(),
                verdict: Verdict::Conditional,
                criterion: "|return| >= 1.25× unconditional mean",
            };
        }
    };

    let target_kinds = ["krx_expiry", "fomc"];

    // Collect event-window absolute returns
    let mut event_obs: Vec<WindowObs> = Vec::new();
    let all_days_set: std::collections::HashSet<i32> = all_days.iter().copied().collect();

    for event in cal.events() {
        if !target_kinds.contains(&event.kind.as_str()) {
            continue;
        }
        // Event date must be a trading day in our window
        if !all_days_set.contains(&event.date) {
            continue;
        }
        if let Some(abs_ret) = window_abs_return(&parent, &all_days, event.date, 2) {
            event_obs.push(WindowObs {
                event_date: event.date,
                kind: event.kind.clone(),
                abs_ret,
            });
        }
    }

    // Unconditional: all trading days with 2 prior days available
    let mut unconditional_abs: Vec<f64> = Vec::new();
    for &d in &all_days {
        if let Some(abs) = window_abs_return(&parent, &all_days, d, 2) {
            unconditional_abs.push(abs);
        }
    }

    let n = event_obs.len();
    let event_mean_abs = if n > 0 {
        event_obs.iter().map(|o| o.abs_ret).sum::<f64>() / n as f64
    } else {
        0.0
    };
    let uncond_mean_abs = if !unconditional_abs.is_empty() {
        unconditional_abs.iter().sum::<f64>() / unconditional_abs.len() as f64
    } else {
        0.0
    };
    let ratio = if uncond_mean_abs > 0.0 { event_mean_abs / uncond_mean_abs } else { 0.0 };

    // Criterion: ratio >= 1.25
    // Map to excess-style: (ratio - 1.0) >= 0.25
    let verdict = evaluate(ratio - 1.0, 0.25, n, 1, true);

    // Per-kind breakdown
    let mut by_kind: HashMap<String, Vec<f64>> = HashMap::new();
    for o in &event_obs {
        by_kind.entry(o.kind.clone()).or_default().push(o.abs_ret);
    }

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = format!(
        "# P13 Expiry/FOMC Windows — Elevated Absolute Market Moves\n\n\
         **Pre-registered criterion**: |return| >= 1.25× unconditional mean (full window)\n\n\
         ## Results\n\n\
         n={n} event-window observations (krx_expiry + fomc)\n\
         Event-window mean |return| (D-2..D): {:.3}%\n\
         Unconditional mean |return| (D-2..D): {:.3}%\n\
         Ratio: {:.3}×\n\n\
         **VERDICT: {verdict}** (criterion: ratio >= 1.25×)\n\n",
        event_mean_abs * 100.0,
        uncond_mean_abs * 100.0,
        ratio,
    );

    md.push_str("## Per-Kind Breakdown\n\n");
    md.push_str("| Kind | n | mean |return| |\n");
    md.push_str("|---|---|---|\n");
    let mut kinds: Vec<&String> = by_kind.keys().collect();
    kinds.sort();
    for k in kinds {
        let vals = &by_kind[k];
        let m = vals.iter().sum::<f64>() / vals.len() as f64;
        md.push_str(&format!("| {} | {} | {:.3}% |\n", k, vals.len(), m * 100.0));
    }

    md.push_str("\n## Event Windows\n\n");
    md.push_str("| Event Date | Kind | |market ret D-2..D| |\n");
    md.push_str("|---|---|---|\n");
    for o in &event_obs {
        md.push_str(&format!("| {} | {} | {:.3}% |\n", o.event_date, o.kind, o.abs_ret * 100.0));
    }

    let path = paths.out_dir.join("p13_calendar.md");
    std::fs::write(&path, md).ok();

    StudyHeadline {
        name: "P13",
        n,
        primary_metric: format!("|ret| ratio={:.3}× (event={:.3}%, uncond={:.3}%)",
            ratio, event_mean_abs * 100.0, uncond_mean_abs * 100.0),
        verdict,
        criterion: "|return| >= 1.25× unconditional mean",
    }
}
