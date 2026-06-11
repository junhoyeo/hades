//! Episode replayer.
//!
//! Loads episodes.json; for each episode runs decide() across its window dates
//! (clamped views) and evaluates kind-specific pass/fail checks.
//!
//! Output: markdown table episode | kind | PASS/FAIL/SKIP | evidence.

use std::path::Path;

use krx_signals::SectorMap;
use krx_view::{calendar::CalendarView, clamp, series::ClampedSeries, MarketView, ParquetMarketView};
use serde::Deserialize;

use crate::{
    decide, Action, ActionKind, Aux, Candidate, Portfolio, StrategyConfig, TrailLine,
};

// ─── Episode schema ───────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct EpisodeFile {
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Deserialize)]
pub struct Episode {
    pub id: String,
    pub title: String,
    pub symbols: Vec<String>,
    pub window: [String; 2],
    pub expected: String,
    pub kind: String,
    #[serde(default)]
    pub note: String,
}

// ─── Replay result ────────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum Verdict {
    Pass,
    Fail,
    Skip,
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Pass => write!(f, "PASS"),
            Verdict::Fail => write!(f, "FAIL"),
            Verdict::Skip => write!(f, "SKIP"),
        }
    }
}

#[derive(Debug)]
pub struct EpisodeResult {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub verdict: Verdict,
    pub evidence: String,
}

// ─── Date helper: parse "YYYY-MM-DD" → YYYYMMDD i32 ──────────────────────────

fn parse_date(s: &str) -> i32 {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return 0;
    }
    let y: i32 = parts[0].parse().unwrap_or(0);
    let m: i32 = parts[1].parse().unwrap_or(0);
    let d: i32 = parts[2].parse().unwrap_or(0);
    y * 10000 + m * 100 + d
}

// ─── Run a window of decide() calls, collecting decisions ────────────────────

struct WindowDecisions {
    /// (date, candidates, actions) for each day in the window.
    days: Vec<(i32, Vec<Candidate>, Vec<Action>)>,
}

fn run_window(
    view: &ParquetMarketView,
    window_days: &[i32],
    sector_map: &SectorMap,
    ewy_path: Option<&Path>,
    data_dir: &Path,
    cfg: &StrategyConfig,
) -> WindowDecisions {
    let portfolio = Portfolio::new(100_000_000);
    let mut days = Vec::new();

    for &t in window_days {
        let Ok(clamped) = clamp(view, t) else { continue };

        let ewy_clamped: Option<ClampedSeries> = ewy_path
            .and_then(|p| ClampedSeries::open(p, t).ok());

        let cal_t: Option<CalendarView> = CalendarView::open(data_dir, t).ok();

        let aux = Aux {
            sector_map,
            ewy_series: ewy_clamped.as_ref(),
            calendar: cal_t.as_ref(),
        };

        let decision = decide(&clamped, &portfolio, cfg, &aux);
        days.push((t, decision.candidates, decision.actions));
    }

    WindowDecisions { days }
}

// ─── Hold simulation: does a position get Exit-actioned during the window? ───

fn simulate_hold(
    symbol: &str,
    trail: TrailLine,
    view: &ParquetMarketView,
    window_days: &[i32],
    sector_map: &SectorMap,
    ewy_path: Option<&Path>,
    data_dir: &Path,
    cfg: &StrategyConfig,
) -> (bool, Vec<String>) {
    // Simulate holding `symbol` from day 0 of the window with the given trail.
    // Return (no_exit, evidence_lines).
    let entry_price = window_days
        .first()
        .and_then(|&d| {
            clamp(view, d)
                .ok()
                .and_then(|v| v.snapshot(d).ok().and_then(|s| s.get(symbol).map(|r| r.close)))
        })
        .unwrap_or(10000);

    let mut portfolio = Portfolio {
        cash: 0,
        positions: vec![crate::Position {
            symbol: symbol.to_string(),
            shares: 100,
            entry_price,
            entry_date: *window_days.first().unwrap_or(&0),
            trail: trail.clone(),
            theme: sector_map.sector_of(symbol).map(|s| s.to_string()),
        }],
        leverage_on: false,
    };

    let mut evidence = Vec::new();
    let mut got_exit = false;

    for &t in window_days {
        let Ok(clamped) = clamp(view, t) else { continue };

        let ewy_clamped: Option<ClampedSeries> = ewy_path
            .and_then(|p| ClampedSeries::open(p, t).ok());

        let cal_t: Option<CalendarView> = CalendarView::open(data_dir, t).ok();

        let aux = Aux {
            sector_map,
            ewy_series: ewy_clamped.as_ref(),
            calendar: cal_t.as_ref(),
        };

        let decision = decide(&clamped, &portfolio, cfg, &aux);

        for action in &decision.actions {
            if action.symbol == symbol {
                if let ActionKind::Exit = action.kind {
                    got_exit = true;
                    evidence.push(format!("{}: Exit fired — {}", t, action.reason));
                    // Remove from portfolio so we don't keep checking after exit.
                    portfolio.positions.retain(|p| p.symbol != symbol);
                    break;
                }
            }
        }
    }

    (!got_exit, evidence)
}

// ─── Kind-specific checks ─────────────────────────────────────────────────────

fn check_entry(episode: &Episode, wd: &WindowDecisions) -> (Verdict, String) {
    // Any day in window has the symbol in candidates.
    for (t, cands, _) in &wd.days {
        for sym in &episode.symbols {
            if cands.iter().any(|c| &c.symbol == sym) {
                return (
                    Verdict::Pass,
                    format!("{}: {} appeared in candidates", t, sym),
                );
            }
        }
    }
    (
        Verdict::Fail,
        format!(
            "None of {:?} appeared in candidates over {} days",
            episode.symbols,
            wd.days.len()
        ),
    )
}

fn check_must_beat_him(episode: &Episode, wd: &WindowDecisions) -> (Verdict, String) {
    // Same as entry: system must take the trade the human skipped.
    check_entry(episode, wd)
}

fn check_hold_through_noise(
    episode: &Episode,
    view: &ParquetMarketView,
    sector_map: &SectorMap,
    ewy_path: Option<&Path>,
    data_dir: &Path,
    cfg: &StrategyConfig,
    window_days: &[i32],
) -> (Verdict, String) {
    // Simulate holding from window start; PASS if no Exit action fires.
    for sym in &episode.symbols {
        let (held, evidence) = simulate_hold(
            sym,
            TrailLine::Sma10, // default trail for hold-through checks
            view,
            window_days,
            sector_map,
            ewy_path,
            data_dir,
            cfg,
        );
        if !held {
            return (
                Verdict::Fail,
                format!("Exit fired during window: {}", evidence.join("; ")),
            );
        }
    }
    (Verdict::Pass, "No Exit action fired during window — hold intact".to_string())
}

fn check_rotation(_episode: &Episode, wd: &WindowDecisions) -> (Verdict, String) {
    // 010620 appears as candidate in window (rotation target).
    // 329180 = position being rotated out of.
    let target = "010620";
    for (t, cands, _) in &wd.days {
        if cands.iter().any(|c| c.symbol == target) {
            return (
                Verdict::Pass,
                format!("{}: {} appeared as rotation candidate", t, target),
            );
        }
    }
    (
        Verdict::Fail,
        format!(
            "{} never appeared as candidate in window ({} days checked)",
            target,
            wd.days.len()
        ),
    )
}

fn check_no_chase(
    _episode: &Episode,
    wd: &WindowDecisions,
    sector_map: &SectorMap,
) -> (Verdict, String) {
    // For sectors 원전/전고체: no candidate from those sectors after the first 2 days.
    let target_sectors = ["원전", "전고체"];

    // Check if these sectors exist in the map.
    let sectors_present: Vec<&str> = target_sectors
        .iter()
        .filter(|&&s| !sector_map.members(s).is_empty())
        .copied()
        .collect();

    if sectors_present.is_empty() {
        return (
            Verdict::Skip,
            "Sectors 원전/전고체 not found in SectorMap — cannot verify no-chase".to_string(),
        );
    }

    if wd.days.len() <= 2 {
        return (Verdict::Skip, "Window too short to check no-chase".to_string());
    }

    // After the first 2 days, no candidates from these sectors.
    for (t, cands, _) in &wd.days[2..] {
        for cand in cands {
            let sym_sector = sector_map.sector_of(&cand.symbol).unwrap_or("");
            if target_sectors.contains(&sym_sector) {
                return (
                    Verdict::Fail,
                    format!(
                        "{}: late entry candidate {} from sector {} after day 2",
                        t, cand.symbol, sym_sector
                    ),
                );
            }
        }
    }

    (
        Verdict::Pass,
        format!(
            "No candidates from {:?} sectors after day 2 of window",
            sectors_present
        ),
    )
}

#[allow(dead_code)]
fn check_risk_must_fire(episode: &Episode, wd: &WindowDecisions) -> (Verdict, String) {
    // CutLeverage or dial degradation (dial != S) fires in window.
    // For lg-jensen-overheat: also accept Reduce action.
    for (t, cands, actions) in &wd.days {
        for action in actions {
            if let ActionKind::CutLeverage = action.kind {
                return (
                    Verdict::Pass,
                    format!("{}: CutLeverage fired — {}", t, action.reason),
                );
            }
            // For overheat episode: accept Reduce as alternative.
            if episode.id == "lg-jensen-overheat" {
                if let ActionKind::Reduce { .. } = action.kind {
                    return (
                        Verdict::Pass,
                        format!("{}: Reduce fired for {} — {}", t, action.symbol, action.reason),
                    );
                }
            }
        }
        let _ = cands;
    }

    // Also check if any day had a non-S dial (regime degradation).
    // We can't easily check dial from WindowDecisions without extending it.
    // For now, CutLeverage is the primary check.
    (
        Verdict::Fail,
        format!(
            "No CutLeverage or Reduce action fired in {} days of window",
            wd.days.len()
        ),
    )
}

// ─── Extended window decisions with regime info ────────────────────────────────

#[allow(dead_code)]
struct ExtWindowDecision {
    date: i32,
    candidates: Vec<Candidate>,
    actions: Vec<Action>,
    dial: String,
}

fn run_window_with_regime(
    view: &ParquetMarketView,
    window_days: &[i32],
    sector_map: &SectorMap,
    ewy_path: Option<&Path>,
    data_dir: &Path,
    cfg: &StrategyConfig,
) -> Vec<ExtWindowDecision> {
    let portfolio = Portfolio::new(100_000_000);
    let mut result = Vec::new();

    for &t in window_days {
        let Ok(clamped) = clamp(view, t) else { continue };

        let ewy_clamped: Option<ClampedSeries> = ewy_path
            .and_then(|p| ClampedSeries::open(p, t).ok());

        let cal_t: Option<CalendarView> = CalendarView::open(data_dir, t).ok();

        let aux = Aux {
            sector_map,
            ewy_series: ewy_clamped.as_ref(),
            calendar: cal_t.as_ref(),
        };

        let decision = decide(&clamped, &portfolio, cfg, &aux);
        result.push(ExtWindowDecision {
            date: t,
            candidates: decision.candidates,
            actions: decision.actions,
            dial: format!("{:?}", decision.regime.dial),
        });
    }

    result
}

fn check_risk_must_fire_with_regime(
    episode: &Episode,
    days: &[ExtWindowDecision],
) -> (Verdict, String) {
    for d in days {
        for action in &d.actions {
            if let ActionKind::CutLeverage = action.kind {
                return (
                    Verdict::Pass,
                    format!("{}: CutLeverage fired — {}", d.date, action.reason),
                );
            }
            if episode.id == "lg-jensen-overheat" {
                if let ActionKind::Reduce { .. } = action.kind {
                    return (
                        Verdict::Pass,
                        format!("{}: Reduce fired — {}", d.date, action.reason),
                    );
                }
            }
        }
        // Dial degradation from S.
        if d.dial != "S" {
            return (
                Verdict::Pass,
                format!("{}: dial degraded to {} (not S)", d.date, d.dial),
            );
        }
    }
    (
        Verdict::Fail,
        format!(
            "No risk action or dial degradation in {} days",
            days.len()
        ),
    )
}

// ─── Main replay runner ────────────────────────────────────────────────────────

pub fn run_replay(
    episodes_path: &Path,
    data_dir: &Path,
    sector_map_path: &Path,
    ewy_path: Option<&Path>,
    cfg: &StrategyConfig,
) -> Result<Vec<EpisodeResult>, String> {
    let episodes_json = std::fs::read_to_string(episodes_path)
        .map_err(|e| format!("read episodes: {e}"))?;
    let episode_file: EpisodeFile =
        serde_json::from_str(&episodes_json).map_err(|e| format!("parse episodes: {e}"))?;

    let sector_map =
        SectorMap::from_json_file(sector_map_path).map_err(|e| format!("sector map: {e}"))?;

    // Find the latest date across all episode windows to anchor the full view.
    let max_date = episode_file
        .episodes
        .iter()
        .map(|e| parse_date(&e.window[1]))
        .max()
        .unwrap_or(20261231);

    let view = ParquetMarketView::open(data_dir, max_date)
        .map_err(|e| format!("open view: {e}"))?;

    let mut results = Vec::new();

    for episode in &episode_file.episodes {
        let start = parse_date(&episode.window[0]);
        let end = parse_date(&episode.window[1]);

        // Get trading days in window.
        let window_days: Vec<i32> = view
            .trading_days(usize::MAX)
            .into_iter()
            .filter(|&d| d >= start && d <= end)
            .collect();

        if window_days.is_empty() {
            results.push(EpisodeResult {
                id: episode.id.clone(),
                title: episode.title.clone(),
                kind: episode.kind.clone(),
                verdict: Verdict::Skip,
                evidence: format!("No trading days found in window {start}–{end}"),
            });
            continue;
        }

        let (verdict, evidence) = match episode.kind.as_str() {
            "entry" | "must-beat-him" => {
                let wd = run_window(
                    &view,
                    &window_days,
                    &sector_map,
                    ewy_path,
                    data_dir,
                    cfg,
                );
                let wd_ref = WindowDecisions { days: wd.days };
                if episode.kind == "must-beat-him" {
                    check_must_beat_him(episode, &wd_ref)
                } else {
                    check_entry(episode, &wd_ref)
                }
            }
            "hold-through-noise" => check_hold_through_noise(
                episode,
                &view,
                &sector_map,
                ewy_path,
                data_dir,
                cfg,
                &window_days,
            ),
            "rotation" => {
                let wd = run_window(
                    &view,
                    &window_days,
                    &sector_map,
                    ewy_path,
                    data_dir,
                    cfg,
                );
                let wd_ref = WindowDecisions { days: wd.days };
                check_rotation(episode, &wd_ref)
            }
            "no-chase" => {
                let wd = run_window(
                    &view,
                    &window_days,
                    &sector_map,
                    ewy_path,
                    data_dir,
                    cfg,
                );
                let wd_ref = WindowDecisions { days: wd.days };
                check_no_chase(episode, &wd_ref, &sector_map)
            }
            "risk-must-fire" => {
                let days = run_window_with_regime(
                    &view,
                    &window_days,
                    &sector_map,
                    ewy_path,
                    data_dir,
                    cfg,
                );
                check_risk_must_fire_with_regime(episode, &days)
            }
            other => (
                Verdict::Skip,
                format!("Unknown episode kind: {other}"),
            ),
        };

        results.push(EpisodeResult {
            id: episode.id.clone(),
            title: episode.title.clone(),
            kind: episode.kind.clone(),
            verdict,
            evidence,
        });
    }

    Ok(results)
}

// ─── Markdown report ─────────────────────────────────────────────────────────

pub fn render_markdown(results: &[EpisodeResult]) -> String {
    let mut out = String::new();
    out.push_str("# Episode Replay Results\n\n");
    out.push_str("| # | Episode | Kind | Result | Evidence |\n");
    out.push_str("|---|---------|------|--------|----------|\n");

    let pass_count = results.iter().filter(|r| matches!(r.verdict, Verdict::Pass)).count();
    let total = results.len();

    for (i, r) in results.iter().enumerate() {
        out.push_str(&format!(
            "| {} | {} | {} | **{}** | {} |\n",
            i + 1,
            r.title.replace('|', "\\|"),
            r.kind,
            r.verdict,
            r.evidence.replace('|', "\\|").replace('\n', " "),
        ));
    }

    out.push_str(&format!("\n**Pass rate: {}/{} episodes**\n", pass_count, total));
    out
}
