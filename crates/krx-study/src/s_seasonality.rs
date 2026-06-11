//! S-Seasonality: Per calendar month P9 breadth count and P4-event count (2023–2026).
//! Reports Nov–Jan claim (rank of those months).
//! Informational table for the named-pattern section.

use crate::{
    sweep::sweep_dates,
    StudyHeadline, StudyPaths,
};
use krx_signals::{breadth, first_candles, P4Config, P9Config};
use krx_view::{clamp, MarketView};
use std::collections::HashMap;

#[derive(Default)]
struct MonthStats {
    breadth_sum: f64,
    breadth_n: usize,
    p4_count: usize,
    day_count: usize,
}

fn month_of(date: i32) -> u32 {
    ((date / 100) % 100) as u32
}

pub fn run(paths: &StudyPaths, _labels: &crate::labels::LabelMap) -> StudyHeadline {
    let parent = match crate::sweep::open_parent(&paths.data_dir) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("s_seasonality: open_parent failed: {e}");
            return StudyHeadline {
                name: "Seasonality",
                n: 0,
                primary_metric: "error".to_string(),
                verdict: crate::verdict::Verdict::Conditional,
                criterion: "Nov–Jan rank-1 or rank-2 for breadth/P4-activity (informational)",
            };
        }
    };
    let all_days = sweep_dates(&parent as &dyn MarketView, crate::SWEEP_START);

    // Sample every 2nd day for P4 (performance)
    let anchor_days: Vec<i32> = if all_days.len() > 600 {
        all_days.iter().step_by(2).copied().collect()
    } else {
        all_days.clone()
    };

    let p9_cfg = P9Config::default();
    let p4_cfg = P4Config::default();

    let mut monthly: HashMap<u32, MonthStats> = HashMap::new();

    for &anchor in &anchor_days {
        let Ok(clamped) = clamp(&parent as &dyn MarketView, anchor) else {
            continue;
        };
        let m = month_of(anchor);
        let entry = monthly.entry(m).or_default();
        entry.day_count += 1;

        // P9 breadth on clamped view (signal side)
        let b = breadth(&clamped as &dyn MarketView, &p9_cfg);
        entry.breadth_sum += b.count as f64;
        entry.breadth_n += 1;

        // P4 count on clamped view (signal side)
        let candles = first_candles(&clamped as &dyn MarketView, &p4_cfg);
        entry.p4_count += candles.len();
    }

    // Build sorted monthly table
    let months: Vec<u32> = (1..=12).collect();

    // Mean daily breadth per month
    let breadth_by_month: Vec<(u32, f64)> = months
        .iter()
        .map(|&m| {
            let stats = monthly.get(&m);
            let mean = stats
                .filter(|s| s.breadth_n > 0)
                .map(|s| s.breadth_sum / s.breadth_n as f64)
                .unwrap_or(0.0);
            (m, mean)
        })
        .collect();

    // Mean daily P4 count per month
    let p4_by_month: Vec<(u32, f64)> = months
        .iter()
        .map(|&m| {
            let stats = monthly.get(&m);
            let mean = stats
                .filter(|s| s.day_count > 0)
                .map(|s| s.p4_count as f64 / s.day_count as f64)
                .unwrap_or(0.0);
            (m, mean)
        })
        .collect();

    // Rank months by breadth (descending)
    let mut breadth_ranked = breadth_by_month.clone();
    breadth_ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let breadth_rank: HashMap<u32, usize> = breadth_ranked
        .iter()
        .enumerate()
        .map(|(i, (m, _))| (*m, i + 1))
        .collect();

    let mut p4_ranked = p4_by_month.clone();
    p4_ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let p4_rank: HashMap<u32, usize> = p4_ranked
        .iter()
        .enumerate()
        .map(|(i, (m, _))| (*m, i + 1))
        .collect();

    let month_names = [
        "", "Jan", "Feb", "Mar", "Apr", "May", "Jun",
        "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    std::fs::create_dir_all(&paths.out_dir).ok();

    let mut md = String::from(
        "# Seasonality: Monthly P9 Breadth and P4 Activity (2023–2026)\n\n\
         > **Informational table** — named-pattern section (strategy-spec §5.2).\n\
         > Claim: Nov–Jan KOSDAQ theme season; breadth & theme-activity peak rank-1 or rank-2.\n\n\
         ## Monthly Averages\n\n\
         | Month | Mean daily breadth (count) | Breadth rank | Mean daily P4 events | P4 rank |\n\
         |---|---|---|---|---|\n",
    );

    for m in 1u32..=12 {
        let bm = breadth_by_month.iter().find(|(mm, _)| *mm == m).map(|(_, v)| *v).unwrap_or(0.0);
        let pm = p4_by_month.iter().find(|(mm, _)| *mm == m).map(|(_, v)| *v).unwrap_or(0.0);
        let br = breadth_rank.get(&m).copied().unwrap_or(99);
        let pr = p4_rank.get(&m).copied().unwrap_or(99);
        md.push_str(&format!(
            "| {} | {:.2} | {} | {:.3} | {} |\n",
            month_names[m as usize], bm, br, pm, pr
        ));
    }

    // Nov-Jan claim check
    let nov_b_rank = breadth_rank.get(&11).copied().unwrap_or(99);
    let dec_b_rank = breadth_rank.get(&12).copied().unwrap_or(99);
    let jan_b_rank = breadth_rank.get(&1).copied().unwrap_or(99);
    let nov_p4_rank = p4_rank.get(&11).copied().unwrap_or(99);
    let dec_p4_rank = p4_rank.get(&12).copied().unwrap_or(99);
    let jan_p4_rank = p4_rank.get(&1).copied().unwrap_or(99);

    let nov_jan_in_top2_breadth = [nov_b_rank, dec_b_rank, jan_b_rank].iter().any(|&r| r <= 2);
    let nov_jan_in_top2_p4 = [nov_p4_rank, dec_p4_rank, jan_p4_rank].iter().any(|&r| r <= 2);

    md.push_str(&format!(
        "\n## Nov–Jan Claim\n\n\
         Nov breadth rank={nov_b_rank}, Dec={dec_b_rank}, Jan={jan_b_rank}\n\
         Nov P4 rank={nov_p4_rank}, Dec={dec_p4_rank}, Jan={jan_p4_rank}\n\n\
         Nov–Jan in top-2 breadth months: **{}**\n\
         Nov–Jan in top-2 P4-activity months: **{}**\n\n\
         > This is an informational study only — no pre-registered verdict threshold.\n",
        if nov_jan_in_top2_breadth { "YES" } else { "NO" },
        if nov_jan_in_top2_p4 { "YES" } else { "NO" },
    ));

    let path = paths.out_dir.join("seasonality.md");
    std::fs::write(&path, md).ok();

    let total_days = monthly.values().map(|s| s.day_count).sum::<usize>();
    StudyHeadline {
        name: "Seasonality",
        n: total_days,
        primary_metric: format!(
            "Nov breadth_rank={nov_b_rank}, Dec={dec_b_rank}, Jan={jan_b_rank}"
        ),
        verdict: crate::verdict::Verdict::Conditional, // informational
        criterion: "Nov–Jan rank-1 or rank-2 for breadth/P4-activity (informational)",
    }
}
