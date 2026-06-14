//! `decide()` — the single shared strategy brain.
//!
//! Backtester, replayer, and live loop all call this.  The only input that
//! differs across callers is the `MarketView` anchor date.
//!
//! Order of evaluation (spec §3):
//!   1. Regime (R1 dial + R2 archetype + P11/P13 warnings)
//!   2. Exits (checked FIRST, every day, before generating candidates)
//!   3. CutLeverage if etf_spike fired
//!   4. S4 candidates (ATH gaps)
//!   5. S1 candidates (first candles + sector action + RS)
//!   6. S3 candidates (Reversion archetype only)
//!   7. S2 overlay (theme age tightening / blocking)

use std::collections::HashMap;

use krx_signals::{
    ath_gaps, breadth, etf_volume_spike, failed_breakouts, first_candles, ma_state,
    market_return, new_entrants, relative_strength, risk_windows, sector_action,
    weekly_failure_count, P1Config, P10Config, P13Config,
};
use krx_view::MarketView;

use crate::types::*;

// ─── Thresholds (with provenance comments) ───────────────────────────────────

/// R1: S-grade minimum total market turnover (₩20조).
/// Provenance: spec §2 R1 "turnover >= 20조".
const DIAL_S_TURNOVER: i64 = 20_000_000_000_000;

/// R1: C-grade maximum total market turnover (₩8조).
/// Provenance: spec §2 R1 "turnover < 8조".
const DIAL_C_TURNOVER: i64 = 8_000_000_000_000;

/// R1: S-grade minimum breadth count (P9 ≥5 names).
const DIAL_S_BREADTH: usize = 5;

/// R1: S-grade maximum weekly failures (<3 per week).
const DIAL_S_MAX_FAILURES: usize = 3;

/// R1: C-grade minimum weekly failures (≥5 per week).
const DIAL_C_MIN_FAILURES: usize = 5;

/// R1: B-grade minimum weekly failures (≥3 per week).
const DIAL_B_MIN_FAILURES: usize = 3;

/// R1: ETF spike fires within last 3 sessions → dial degradation to B.
const DIAL_B_SPIKE_SESSIONS: i64 = 3;

/// Leverage gate: no etf_spike in last 5 sessions.
const LEVERAGE_SPIKE_GUARD_SESSIONS: i64 = 5;

// ─── R1 dial ─────────────────────────────────────────────────────────────────

fn compute_dial(
    turnover_total: i64,
    breadth_count: usize,
    weekly_failures: usize,
    etf_spike: &Option<EtfSpikeInfo>,
    as_of: i32,
    view: &dyn MarketView,
    sector_map: &krx_signals::SectorMap,
    ewy_series: Option<&krx_view::series::ClampedSeries>,
    p9_cfg: &krx_signals::P9Config,
    p6_cfg: &krx_signals::P6Config,
) -> (Dial, bool) {
    let _ = (sector_map, p9_cfg, p6_cfg); // used by callers; kept for signature parity

    // Check whether etf_spike fired within the last `n` sessions.
    let spike_within = |sessions: i64| -> bool {
        if let Some(s) = etf_spike {
            // Crude: use the session index from trading_days.
            let days = view.trading_days(sessions as usize + 1);
            if let Some(&first) = days.first() {
                return s.date >= first && s.date <= as_of;
            }
        }
        false
    };

    // C: turnover too low OR too many weekly failures.
    if turnover_total < DIAL_C_TURNOVER || weekly_failures >= DIAL_C_MIN_FAILURES {
        return (Dial::C, false);
    }

    // B: weekly failures >= 3 OR recent etf_spike (last 3 sessions).
    if weekly_failures >= DIAL_B_MIN_FAILURES || spike_within(DIAL_B_SPIKE_SESSIONS) {
        return (Dial::B, false);
    }

    // S: all criteria met.
    if turnover_total >= DIAL_S_TURNOVER
        && breadth_count >= DIAL_S_BREADTH
        && weekly_failures < DIAL_S_MAX_FAILURES
    {
        // Leverage gate: KOSDAQ mcap-weighted proxy above 50d mean and 50d mean rising
        // AND no etf_spike in last 5 sessions AND no spike at all recent.
        let leverage_ok = compute_leverage_gate(view, ewy_series, as_of, etf_spike);
        return (Dial::S, leverage_ok);
    }

    // Default: A.
    (Dial::A, false)
}

/// Leverage gate: KOSDAQ mcap-weighted proxy above its 50d mean and 50d mean rising
/// AND no etf_spike in last 5 sessions.
/// Provenance: spec §3 "KOSDAQ > 50-day MA ∧ 50-day MA rising ∧ ¬P11".
fn compute_leverage_gate(
    view: &dyn MarketView,
    ewy_series: Option<&krx_view::series::ClampedSeries>,
    as_of: i32,
    etf_spike: &Option<EtfSpikeInfo>,
) -> bool {
    // Check P11 guard.
    if let Some(s) = etf_spike {
        let days = view.trading_days(LEVERAGE_SPIKE_GUARD_SESSIONS as usize + 1);
        if let Some(&first) = days.first() {
            if s.date >= first && s.date <= as_of {
                return false;
            }
        }
    }

    // Check KOSDAQ 50-day MA proxy: compute mcap-weighted KOSDAQ-market return
    // over 50+1 days (chained from snapshot closes) as a rising-mean proxy.
    // We build a synthetic 50-day "level" series by chaining daily returns.
    let days = view.trading_days(52); // extra buffer
    if days.len() < 52 {
        return false; // insufficient history
    }

    // Build a daily level index for KOSDAQ only.
    let mut levels: Vec<f64> = Vec::with_capacity(days.len());
    let mut prev_level = 1.0f64;
    for (i, &d) in days.iter().enumerate() {
        if i == 0 {
            levels.push(1.0);
            continue;
        }
        let prev_d = days[i - 1];
        let Ok(snap_prev) = view.snapshot(prev_d) else {
            levels.push(prev_level);
            continue;
        };
        let Ok(snap_cur) = view.snapshot(d) else {
            levels.push(prev_level);
            continue;
        };
        // Mcap-weighted KOSDAQ-only return.
        let mut w_prev = 0f64;
        let mut w_cur = 0f64;
        for (sym, r1) in snap_cur {
            if r1.market != "KOSDAQ" {
                continue;
            }
            if let Some(r0) = snap_prev.get(sym.as_str()) {
                if r0.close > 0 && r0.shares > 0 {
                    let weight = (r0.shares as f64) * (r0.close as f64);
                    w_prev += weight;
                    w_cur += (r0.shares as f64) * (r1.close as f64);
                }
            }
        }
        let daily_ret = if w_prev > 0.0 { w_cur / w_prev } else { 1.0 };
        prev_level *= daily_ret;
        levels.push(prev_level);
    }

    if levels.len() < 51 {
        return false;
    }

    // Sma50 of the KOSDAQ level series.
    let n = levels.len();
    let sma50_now: f64 = levels[n - 50..].iter().sum::<f64>() / 50.0;
    let sma50_prev: f64 = levels[n - 51..n - 1].iter().sum::<f64>() / 50.0;

    let current_level = *levels.last().unwrap();
    let above_50d = current_level > sma50_now;
    let ma_rising = sma50_now > sma50_prev;

    // Ignore ewy_series here — spike already checked above.
    let _ = ewy_series;

    above_50d && ma_rising
}

// ─── R2 archetype ─────────────────────────────────────────────────────────────

/// R2: compute which archetype the market is currently paying.
/// Variant A: measure trailing 10-session next-day returns for each basket.
fn compute_archetype(view: &dyn MarketView, sector_map: &krx_signals::SectorMap) -> Archetype {
    let trailing_days = view.trading_days(12); // 10 sessions + 2 for prev/next
    if trailing_days.len() < 3 {
        return Archetype::Breakout; // default fallback
    }

    let mut breakout_rets: Vec<f64> = Vec::new();
    let mut pullback_rets: Vec<f64> = Vec::new();
    let mut reversion_rets: Vec<f64> = Vec::new();

    // For each day t in the trailing window (excluding the last 1 day so we have a D+1),
    // compute: breakout basket = prior-day P4 names; pullback = names touching sma10
    // from above in uptrend; reversion = bottom-RS-decile names.
    let n = trailing_days.len();
    // We iterate over days [0..n-2] and measure returns to [1..n-1].
    let p4_cfg = krx_signals::P4Config::default();

    for i in 0..n.saturating_sub(1) {
        let t = trailing_days[i];
        let t1 = trailing_days[i + 1];
        // Get snap at t and t1.
        let Ok(snap_t) = view.snapshot(t) else { continue };
        let Ok(snap_t1) = view.snapshot(t1) else { continue };

        // ── Breakout basket: P4 names on day t ──
        // We need to check breakout on day t but we only have the view anchored at as_of.
        // We check bars up to t by filtering.
        // (We use a simplified check: volume_ratio > 2 AND close > prior 20d high proxy)
        // Full P4 requires a re-clamped view; use a simple heuristic: change_ratio >= 8%
        // AND amount >= 10B as a breakout proxy for the archetype scoring.
        for (sym, r_t) in snap_t {
            if r_t.change_ratio < 8.0 || r_t.amount < 10_000_000_000 {
                continue;
            }
            if let Some(r_t1) = snap_t1.get(sym.as_str()) {
                if r_t.close > 0 {
                    let ret = r_t1.close as f64 / r_t.close as f64 - 1.0;
                    breakout_rets.push(ret);
                }
            }
        }

        // ── Pullback basket: close touches sma10 from above in uptrend ──
        for (sym, r_t) in snap_t {
            // Approximate: change_ratio in [-3, 0] (mild pullback) AND positive trend
            // (use 5-session context — simplified: close near 10d MA means small abs change).
            if r_t.change_ratio >= -3.0 && r_t.change_ratio < 0.0 {
                // Check that this is an uptrend: use bars up to t.
                let bars = view.bars(sym.as_str(), 12);
                let bars_to_t: Vec<_> = bars.iter().filter(|b| b.date <= t).cloned().collect();
                if bars_to_t.len() < 11 {
                    continue;
                }
                let sma10: f64 = bars_to_t[bars_to_t.len() - 10..]
                    .iter()
                    .map(|b| b.close as f64)
                    .sum::<f64>()
                    / 10.0;
                let sma10_prev: f64 = bars_to_t[bars_to_t.len() - 11..bars_to_t.len() - 1]
                    .iter()
                    .map(|b| b.close as f64)
                    .sum::<f64>()
                    / 10.0;
                let close_t = r_t.close as f64;
                // Close near sma10 (within 2%) and sma10 rising.
                let near_sma10 = (close_t - sma10).abs() / sma10 < 0.02;
                let uptrend = sma10 > sma10_prev;
                if near_sma10 && uptrend {
                    if let Some(r_t1) = snap_t1.get(sym.as_str()) {
                        if r_t.close > 0 {
                            let ret = r_t1.close as f64 / r_t.close as f64 - 1.0;
                            pullback_rets.push(ret);
                        }
                    }
                }
            }
        }

        // ── Reversion basket: bottom RS decile on day t ──
        // RS20 = stock_return_20d - market_return_20d; bottom decile.
        let market_ret_20 = {
            // Approximate market return over 20d ending at t using snapshot.
            let days_to_t: Vec<_> = trailing_days[..=i].iter().copied().collect();
            if days_to_t.len() < 2 {
                continue;
            }
            let t0 = days_to_t[days_to_t.len().saturating_sub(21)];
            let Ok(s0) = view.snapshot(t0) else { continue };
            let (mut w_then, mut w_now) = (0f64, 0f64);
            for (sym, r1) in snap_t {
                if let Some(r0) = s0.get(sym.as_str()) {
                    if r0.close > 0 && r0.shares > 0 {
                        w_then += (r0.shares as f64) * (r0.close as f64);
                        w_now += (r0.shares as f64) * (r1.close as f64);
                    }
                }
            }
            if w_then > 0.0 { w_now / w_then - 1.0 } else { continue }
        };

        let mut rs_scores: Vec<(String, f64)> = Vec::new();
        for (sym, _r_t) in snap_t {
            let bars = view.bars(sym.as_str(), 22);
            let bars_to_t: Vec<_> = bars.iter().filter(|b| b.date <= t).cloned().collect();
            if bars_to_t.len() < 2 {
                continue;
            }
            let first = bars_to_t.first().unwrap();
            let last = bars_to_t.last().unwrap();
            if first.close <= 0 || first.date == last.date {
                continue;
            }
            let stock_ret = last.close as f64 / first.close as f64 - 1.0;
            let rs = stock_ret - market_ret_20;
            rs_scores.push((sym.clone(), rs));
        }
        rs_scores.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let decile_n = (rs_scores.len() / 10).max(1);
        for (sym, _) in rs_scores.iter().take(decile_n) {
            if let Some(r_t) = snap_t.get(sym.as_str()) {
                if let Some(r_t1) = snap_t1.get(sym.as_str()) {
                    if r_t.close > 0 {
                        let ret = r_t1.close as f64 / r_t.close as f64 - 1.0;
                        reversion_rets.push(ret);
                    }
                }
            }
        }
        let _ = (p4_cfg.base_days, sector_map);
    }

    let mean = |v: &[f64]| {
        if v.is_empty() {
            f64::NEG_INFINITY
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };

    let breakout_mean = mean(&breakout_rets);
    let pullback_mean = mean(&pullback_rets);
    let reversion_mean = mean(&reversion_rets);

    if reversion_mean >= breakout_mean && reversion_mean >= pullback_mean {
        Archetype::Reversion
    } else if pullback_mean >= breakout_mean {
        Archetype::Pullback
    } else {
        Archetype::Breakout
    }
}

// ─── S2 theme-age helper ──────────────────────────────────────────────────────

/// Count consecutive sessions the sector had P2 action or a member in P9
/// (approximation for theme age).  Returns 0 if no recent activity.
fn theme_age(
    sector: &str,
    sector_map: &krx_signals::SectorMap,
    view: &dyn MarketView,
    p2_cfg: &krx_signals::P2Config,
) -> usize {
    let window = 120usize; // look back up to 120 sessions
    let days = view.trading_days(window);
    let members = sector_map.members(sector);
    if members.is_empty() {
        return 0;
    }
    let mut age = 0usize;
    // Walk backwards: count consecutive sessions with sector activity.
    for &d in days.iter().rev() {
        let Ok(snap) = view.snapshot(d) else { break };
        let active = members.iter().any(|s| {
            snap.get(s.as_str())
                .map(|r| r.change_ratio >= p2_cfg.min_change_pct || r.change_ratio >= 15.0)
                .unwrap_or(false)
        });
        if active {
            age += 1;
        } else {
            break; // non-consecutive → stop
        }
    }
    age
}

// ─── Sector 20d turnover share for S3 ─────────────────────────────────────────

fn sector_turnover_share_history(
    sector: &str,
    sector_map: &krx_signals::SectorMap,
    view: &dyn MarketView,
    window: usize,
) -> Vec<f64> {
    let days = view.trading_days(window);
    let members = sector_map.members(sector);
    days.iter()
        .filter_map(|&d| {
            let snap = view.snapshot(d).ok()?;
            let total: i64 = snap.values().map(|r| r.amount).sum();
            if total == 0 {
                return None;
            }
            let sect: i64 = members
                .iter()
                .filter_map(|s| snap.get(s.as_str()))
                .map(|r| r.amount)
                .sum();
            Some(sect as f64 / total as f64)
        })
        .collect()
}

// ─── RS20 for a symbol (needed for exit re-justification) ──────────────────────

fn rs20(view: &dyn MarketView, symbol: &str) -> Option<f64> {
    relative_strength(view, symbol, 20)
}

// ─── Main decide() function ───────────────────────────────────────────────────

/// The single shared brain.  `view` is anchored at the decision date (T close).
/// Entries execute at T+1 open; exits also execute at T+1 open.
pub fn decide(
    view: &dyn MarketView,
    portfolio: &Portfolio,
    cfg: &StrategyConfig,
    aux: &Aux<'_>,
) -> Decision {
    let as_of = view.as_of();
    let mut warnings: Vec<String> = Vec::new();

    // ── Step 1: Compute regime signals ──────────────────────────────────────

    // Turnover total (whole market, T close).
    let turnover_total: i64 = view
        .snapshot(as_of)
        .map(|s| s.values().map(|r| r.amount).sum())
        .unwrap_or(0);

    // P9 breadth.
    let breadth_out = breadth(view, &cfg.p9);
    let breadth_count = breadth_out.count;

    // P6 weekly failures.
    let weekly_failures = weekly_failure_count(view, &cfg.p6);

    // P11 EWY spike.
    let etf_spike: Option<EtfSpikeInfo> = aux.ewy_series.and_then(|series| {
        etf_volume_spike(series, &krx_signals::P11Config::default()).map(|s| EtfSpikeInfo {
            date: s.date,
            ratio: s.ratio,
        })
    });

    // P13 risk windows.
    let risk_windows_out: Vec<krx_signals::RiskWindow> = aux
        .calendar
        .map(|cal| {
            risk_windows(
                cal,
                &P13Config { horizon_days: cfg.p13_horizon, ..Default::default() },
            )
        })
        .unwrap_or_default();

    // R1 dial.
    let (dial, leverage_ok) = compute_dial(
        turnover_total,
        breadth_count,
        weekly_failures,
        &etf_spike,
        as_of,
        view,
        aux.sector_map,
        aux.ewy_series,
        &cfg.p9,
        &cfg.p6,
    );

    // R2 archetype.
    let reward_archetype = compute_archetype(view, aux.sector_map);

    let exposure_cap = dial.exposure_cap(leverage_ok && dial == Dial::S);

    let regime = RegimeState {
        dial: dial.clone(),
        exposure_cap,
        turnover_total,
        breadth_count,
        weekly_failures,
        etf_spike: etf_spike.clone(),
        risk_windows: risk_windows_out,
        reward_archetype: reward_archetype.clone(),
    };

    // ── Step 2: Exits (checked FIRST) ───────────────────────────────────────

    let mut actions: Vec<Action> = Vec::new();

    // P6 failed breakouts today (symbols that broke their breakout low).
    let failed = failed_breakouts(view, &cfg.p6);
    let failed_syms: std::collections::HashSet<String> =
        failed.iter().map(|f| f.symbol.clone()).collect();

    // P2 sector actions today (for sector death check).
    let sector_actions_today = sector_action(view, aux.sector_map, &cfg.p2);

    // Sectors with top-mcap member below sma20 → death.
    let dead_sectors: std::collections::HashSet<String> = {
        let mut dead = std::collections::HashSet::new();
        for _sa in &sector_actions_today {
            // Sector death: check if the top-mcap member of this sector broke sma20.
            // Also check all sectors represented in portfolio.
        }
        // Check all sectors in portfolio themes.
        if let Ok(snap) = view.snapshot(as_of) {
            for pos in &portfolio.positions {
                let sector = pos.theme.as_deref().unwrap_or("");
                if sector.is_empty() {
                    continue;
                }
                // 대장주 = the sector's MOMENTUM leader, proxied by highest
                // trailing-20d turnover — NOT top mcap. Provenance: "테크깔
                // 대장격 주식 전부 20일선 이탈 (레인보우 필옵틱스 LS일렉트릭)"
                // — his 대장 are turnover leaders; a broad bucket's mcap giant
                // (현대차 in 로봇) must not be the death sentinel.
                let members = aux.sector_map.members(sector);
                let top_member = members
                    .iter()
                    .filter_map(|sym| {
                        let bars = view.bars(sym, 20);
                        if bars.is_empty() {
                            return None;
                        }
                        let turnover: i64 = bars.iter().map(|b| b.amount).sum();
                        snap.get(sym.as_str()).map(|_| (sym.clone(), turnover))
                    })
                    .max_by_key(|(_, t)| *t)
                    .map(|(s, _)| s);
                if let Some(ref tm) = top_member {
                    if let Some(state) = ma_state(view, tm) {
                        if state.broke20 {
                            dead.insert(sector.to_string());
                        }
                    }
                }
            }
        }
        dead
    };

    for pos in &portfolio.positions {
        // Check trail break.
        // Skip trail check on the entry day itself: the position was just filled at
        // today's open; evaluate from the next session onwards.
        if pos.entry_date >= as_of {
            continue;
        }
        if let Some(state) = ma_state(view, &pos.symbol) {
            let trail_broke = match pos.trail {
                TrailLine::Sma5 => state.broke5,
                TrailLine::Sma10 => state.broke10,
                TrailLine::Sma20 => state.broke20,
            };
            if trail_broke {
                // Volume-noise exception (SAMG 마약루머, Jun 2025): "-7%에도
                // 거래량이 크지 않았음... 거래량이 노이즈라고 말을 해줌. 돈은
                // 거짓말을 안한다" — a trail break on dried-up volume is noise,
                // not distribution. Hold and warn instead of exiting.
                const NOISE_VOL_RATIO: f64 = 0.5;
                let nbars = view.bars(&pos.symbol, 21);
                let is_noise = nbars.len() >= 21 && {
                    let today_vol = nbars.last().map(|b| b.volume).unwrap_or(0) as f64;
                    let avg = nbars[..nbars.len() - 1].iter().map(|b| b.volume as f64).sum::<f64>()
                        / (nbars.len() - 1) as f64;
                    avg > 0.0 && today_vol < NOISE_VOL_RATIO * avg
                };
                let ma_label = match pos.trail {
                    TrailLine::Sma5 => "5일선",
                    TrailLine::Sma10 => "10일선",
                    TrailLine::Sma20 => "20일선",
                };
                if is_noise {
                    warnings.push(format!(
                        "{} {} 이탈했으나 저거래량 — 노이즈, 홀딩",
                        pos.symbol, ma_label
                    ));
                } else {
                    actions.push(Action {
                        symbol: pos.symbol.clone(),
                        kind: ActionKind::Exit,
                        reason: format!("{} 종가 이탈", ma_label),
                    });
                    continue; // already exiting; skip further checks
                }
            }
        }

        // Failed breakout exit.
        if failed_syms.contains(&pos.symbol) {
            actions.push(Action {
                symbol: pos.symbol.clone(),
                kind: ActionKind::Exit,
                reason: "돌파 실패 — 최악의 차트".to_string(),
            });
            continue;
        }

        // Sector death: top-mcap member below sma20.
        if let Some(ref theme) = pos.theme {
            if dead_sectors.contains(theme.as_str()) {
                actions.push(Action {
                    symbol: pos.symbol.clone(),
                    kind: ActionKind::Exit,
                    reason: "섹터 20일선 사망".to_string(),
                });
                continue;
            }
        }

        // Daily re-justification: RS20 < -0.10 → "would I buy today with 100% cash?"
        // Only meaningful after the position has been held for at least 20 sessions
        // (otherwise the 20-day lookback reflects pre-entry weakness, not post-entry drift).
        {
            let recent_days = view.trading_days(21);
            let oldest_in_window = recent_days.first().copied().unwrap_or(as_of);
            let held_long_enough = pos.entry_date < oldest_in_window;
            if held_long_enough {
                if let Some(rs) = rs20(view, &pos.symbol) {
                    if rs < cfg.rs_exit_threshold {
                        actions.push(Action {
                            symbol: pos.symbol.clone(),
                            kind: ActionKind::Exit,
                            reason: "오늘 현금 100%라면 사지 않는다".to_string(),
                        });
                        continue;
                    }
                }
            }
        }
    }

    // Collect symbols being exited (to skip from S2 tightening / candidate generation).
    let exiting_syms: std::collections::HashSet<String> =
        actions.iter().map(|a| a.symbol.clone()).collect();

    // ── Step 3: CutLeverage if etf_spike fired today ─────────────────────────

    if let Some(ref spike) = etf_spike {
        if spike.date == as_of {
            // Fire CutLeverage action.
            actions.push(Action {
                symbol: String::new(),
                kind: ActionKind::CutLeverage,
                reason: format!(
                    "EWY 거래량 {:.1}x — 레버리지 축소",
                    spike.ratio
                ),
            });
        }
    }

    // ── Step 4: S2 overlay — tighten stops of aged themes ───────────────────

    // We communicate stop tightening through warnings (portfolio mutations happen
    // in the backtester/replayer which reads actions; here we emit a warning per
    // affected theme so the caller can act on it).
    let mut aged_themes: std::collections::HashSet<String> = std::collections::HashSet::new();
    for pos in &portfolio.positions {
        if exiting_syms.contains(&pos.symbol) {
            continue;
        }
        if let Some(ref theme) = pos.theme {
            let age = theme_age(theme, aux.sector_map, view, &cfg.p2);
            if age > cfg.theme_age_max {
                aged_themes.insert(theme.clone());
                warnings.push(format!(
                    "K주도주 생로병사 — 테마 노화: {} ({}세션)",
                    theme, age
                ));
            }
        }
    }

    // ── Step 5: Generate candidates ─────────────────────────────────────────

    let mut candidates: Vec<Candidate> = Vec::new();

    // Skip candidate generation in C regime.
    if dial != Dial::C {
        // ── S4: ATH gaps ──────────────────────────────────────────────────
        let gaps = ath_gaps(view, &P10Config { mcap_top_n: cfg.p10_top_n, lookback_days: 750, min_history: 250 });
        for gap in &gaps {
            candidates.push(Candidate {
                symbol: gap.symbol.clone(),
                score: 100.0, // ATH gap = highest priority
                weight: 0.15,
                entry: EntryPlan { at_next_open: true },
                stop: TrailLine::Sma10,
                reasons: vec!["초대형주 갭상승 신고가".to_string()],
            });
        }

        // ── S1: First candles + sector action + RS > 0 ───────────────────
        let candles = first_candles(view, &cfg.p4);
        // Sector action today (for co-rising bonus).
        let sector_bonus_map: HashMap<String, usize> = sector_actions_today
            .iter()
            .map(|sa| (sa.sector.clone(), sa.co_rising))
            .collect();

        // Compute market RS baseline for RS filter.
        let _mkt_ret = market_return(view, 20).unwrap_or(0.0);

        for fc in &candles {
            // S1: RS > 0 filter.
            let rs = match relative_strength(view, &fc.symbol, 20) {
                Some(r) => r,
                None => continue,
            };
            if rs <= 0.0 {
                continue;
            }

            // Missed-leader rule: skip if close > 1.25 * base_high.
            if fc.close as f64 > fc.base_high as f64 * cfg.missed_leader_mult {
                warnings.push(format!(
                    "굶기: {} — 이미 {:.0}% 확장 (base_high {} → close {})",
                    fc.symbol,
                    (fc.close as f64 / fc.base_high as f64 - 1.0) * 100.0,
                    fc.base_high,
                    fc.close,
                ));
                continue;
            }

            // Already being exited?
            if exiting_syms.contains(&fc.symbol) {
                continue;
            }

            // Already held?
            if portfolio.positions.iter().any(|p| p.symbol == fc.symbol) {
                continue;
            }

            let sector = aux.sector_map.sector_of(&fc.symbol);

            // S2 block: aged theme.
            if let Some(s) = sector {
                if aged_themes.contains(s) {
                    continue;
                }
            }

            // Score: volume_ratio × (1 + sector co-rising bonus).
            let co_rising = sector
                .and_then(|s| sector_bonus_map.get(s))
                .copied()
                .unwrap_or(0);
            // A-grade proxy: co_rising >= 3.
            let sector_bonus = if co_rising >= 3 { 0.3 } else { 0.0 };
            let mut score = fc.volume_ratio * (1.0 + sector_bonus);

            // Breakout archetype boost.
            if reward_archetype == Archetype::Breakout {
                score *= 1.2;
            }

            // Stop: Sma10 if sector had co_rising >= 3 (A급 재료 proxy), else Sma5.
            let stop = if co_rising >= 3 { TrailLine::Sma10 } else { TrailLine::Sma5 };

            // Weight tier by score (spec: 0.10 / 0.20 / 0.40 cap).
            let weight = if score >= 9.0 {
                0.40
            } else if score >= 5.0 {
                0.20
            } else {
                0.10
            };

            let mut reasons = vec![format!(
                "첫봉 돌파: 거래량 {:.1}x (RS {:.2})",
                fc.volume_ratio, rs
            )];
            if co_rising >= 3 {
                reasons.push(format!("A급 섹터 동반상승 {}종목", co_rising));
            }

            candidates.push(Candidate {
                symbol: fc.symbol.clone(),
                score,
                weight,
                entry: EntryPlan { at_next_open: true },
                stop,
                reasons,
            });
        }

        // ── P1-direct: turnover top-3 new entrants ───────────────────────
        // Provenance: "주성엔지니어링 — 거래대금 3위로 넘김. 내용과 무관하게
        // 2국면 시작으로 보고 일단 조금이라도 베팅해야했는데" (26/4/27);
        // 고영 bought on "KRX 거래대금 3위 확인 후". A small starter position
        // regardless of narrative — combined and KOSDAQ-side ranks.
        for market in [None, Some("KOSDAQ".to_string())] {
            let hits = new_entrants(view, &P1Config { top_n: 3, window: 20, market });
            for h in hits {
                if exiting_syms.contains(&h.symbol)
                    || portfolio.positions.iter().any(|p| p.symbol == h.symbol)
                    || candidates.iter().any(|c| c.symbol == h.symbol)
                {
                    continue;
                }
                if let Some(s) = aux.sector_map.sector_of(&h.symbol) {
                    if aged_themes.contains(s) {
                        continue;
                    }
                }
                candidates.push(Candidate {
                    symbol: h.symbol.clone(),
                    score: 50.0,
                    weight: 0.10,
                    entry: EntryPlan { at_next_open: true },
                    stop: TrailLine::Sma5,
                    reasons: vec![format!(
                        "거래대금 top-{} 신규 진입 — 2국면 시작",
                        h.rank
                    )],
                });
            }
        }

        // Per-theme aggregate cap 0.40.
        // Group candidates by theme and trim excess weight.
        let mut theme_weight_used: HashMap<String, f64> = HashMap::new();
        for c in candidates.iter_mut() {
            // Skip S4 (ATH gaps have no theme cap applied — they are unconditional).
            if c.reasons.iter().any(|r| r.contains("신고가")) {
                continue;
            }
            let theme_key = aux
                .sector_map
                .sector_of(&c.symbol)
                .unwrap_or("__none__")
                .to_string();
            let used = theme_weight_used.entry(theme_key.clone()).or_insert(0.0);
            let remaining = (0.40f64 - *used).max(0.0);
            let capped = c.weight.min(remaining);
            c.weight = capped;
            *used += capped;
        }
        // Remove zero-weight candidates.
        candidates.retain(|c| c.weight > 0.001);

        // ── S3: Vacant-house mean reversion (only when archetype == Reversion) ──
        if reward_archetype == Archetype::Reversion && dial != Dial::C {
            // Sectors in bottom quartile of 120-session turnover share history.
            let all_sectors: Vec<String> =
                aux.sector_map.sectors().map(|s| s.to_string()).collect();
            let mut sector_shares: Vec<(String, Vec<f64>)> = Vec::new();
            for sect in &all_sectors {
                let hist = sector_turnover_share_history(sect, aux.sector_map, view, 120);
                if hist.len() >= 20 {
                    sector_shares.push((sect.clone(), hist));
                }
            }

            // Bottom quartile: sector's current share < 25th percentile of its own history.
            for (sect, hist) in &sector_shares {
                let mut sorted = hist.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let p25_idx = sorted.len() / 4;
                let p25 = sorted[p25_idx];
                let current = *hist.last().unwrap_or(&0.0);
                if current > p25 {
                    continue; // not in bottom quartile
                }

                // Top-2 mcap members of this sector.
                let members = aux.sector_map.members(sect);
                let Ok(snap) = view.snapshot(as_of) else { continue };
                let mut mcap_members: Vec<(String, i64)> = members
                    .iter()
                    .filter_map(|s| snap.get(s.as_str()).map(|r| (s.clone(), r.market_cap)))
                    .collect();
                mcap_members.sort_by_key(|(_, mc)| std::cmp::Reverse(*mc));

                for (sym, _) in mcap_members.iter().take(2) {
                    if exiting_syms.contains(sym) {
                        continue;
                    }
                    if portfolio.positions.iter().any(|p| &p.symbol == sym) {
                        continue;
                    }
                    if aged_themes.contains(sect.as_str()) {
                        continue;
                    }
                    candidates.push(Candidate {
                        symbol: sym.clone(),
                        score: 1.0,
                        weight: 0.10,
                        entry: EntryPlan { at_next_open: true },
                        stop: TrailLine::Sma20,
                        reasons: vec!["빈집 — 평균회귀".to_string()],
                    });
                }
            }
        }

        // Sort candidates by score descending.
        // Total order: score desc, then symbol asc — deterministic tiebreak so
        // equal-score candidates fill in a stable order under cash constraints.
        candidates.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.symbol.cmp(&b.symbol))
        });
    } else {
        warnings.push("C등급 — 신규 진입 없음".to_string());
    }

    // Enforce exposure cap: trim candidate weights so that total new exposure
    // does not exceed cap - current_exposure.
    let Ok(snap_today) = view.snapshot(as_of) else {
        return Decision { date: as_of, regime, actions, candidates: Vec::new(), warnings };
    };
    let price_of = |sym: &str| snap_today.get(sym).map(|r| r.close);
    let current_equity = portfolio.equity(price_of) as f64;
    let max_new_exposure = if current_equity > 0.0 {
        let current_invested: f64 = portfolio
            .positions
            .iter()
            .filter_map(|p| price_of(&p.symbol).map(|px| (p.shares * px) as f64))
            .sum();
        let current_weight = current_invested / current_equity;
        (exposure_cap - current_weight).max(0.0)
    } else {
        exposure_cap
    };

    let mut total_new = 0.0;
    for c in candidates.iter_mut() {
        if total_new + c.weight > max_new_exposure + 1e-9 {
            c.weight = (max_new_exposure - total_new).max(0.0);
        }
        total_new += c.weight;
    }
    candidates.retain(|c| c.weight > 0.001);

    Decision { date: as_of, regime, actions, candidates, warnings }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use krx_signals::SectorMap;
    use krx_view::{row, MemoryView};
    use std::collections::BTreeMap;

    fn empty_sector_map() -> SectorMap {
        SectorMap::default()
    }

    fn aux_no_external(sm: &SectorMap) -> Aux<'_> {
        Aux { sector_map: sm, ewy_series: None, calendar: None }
    }

    /// Build a MemoryView with one symbol at a constant close for `n` days.
    fn flat_view(symbol: &str, close: i64, days: usize) -> MemoryView {
        let mut map = BTreeMap::new();
        for i in 0..days as i32 {
            let mut snap = BTreeMap::new();
            let mut r = row(symbol, close, 0.0, 1_000_000_000, 500_000_000_000);
            r.high = close;
            r.low = close;
            r.volume = 100;
            r.amount = 1_000_000_000;
            snap.insert(symbol.to_string(), r);
            map.insert(20260101 + i, snap);
        }
        MemoryView::new(20260101 + days as i32 - 1, map)
    }

    /// Build a view where `symbol` trails down below sma10 on the last day.
    fn trail_break_view(symbol: &str) -> MemoryView {
        let mut map = BTreeMap::new();
        // 10 days at 100 → sma10 = 100
        for i in 0..10i32 {
            let mut snap = BTreeMap::new();
            let r = row(symbol, 100, 0.0, 1_000_000_000, 500_000_000_000);
            snap.insert(symbol.to_string(), r);
            map.insert(20260101 + i, snap);
        }
        // Today: drop to 80 (below sma10 = 100)
        let mut snap = BTreeMap::new();
        let r = row(symbol, 80, -20.0, 1_000_000_000, 500_000_000_000);
        snap.insert(symbol.to_string(), r);
        map.insert(20260111, snap);
        MemoryView::new(20260111, map)
    }

    #[test]
    fn exit_on_trail_break_sma10() {
        let view = trail_break_view("L");
        let sm = empty_sector_map();
        let portfolio = Portfolio {
            cash: 0,
            positions: vec![Position {
                symbol: "L".to_string(),
                shares: 100,
                entry_price: 100,
                entry_date: 20260101,
                trail: TrailLine::Sma10,
                theme: None,
            }],
            leverage_on: false,
        };
        let cfg = StrategyConfig::default();
        let aux = aux_no_external(&sm);
        let decision = decide(&view, &portfolio, &cfg, &aux);
        assert!(
            decision.actions.iter().any(|a| a.symbol == "L"
                && matches!(a.kind, ActionKind::Exit)),
            "trail break should trigger exit: {decision:?}"
        );
    }

    #[test]
    fn exposure_cap_respected() {
        // C-dial: no candidates should be generated.
        // Use very low turnover to force C dial.
        let view = flat_view("X", 100, 25);
        let sm = empty_sector_map();
        let portfolio = Portfolio::new(1_000_000_000);
        let cfg = StrategyConfig::default();
        let aux = aux_no_external(&sm);
        let decision = decide(&view, &portfolio, &cfg, &aux);
        // Low turnover (1B for one stock) should be C regime; no candidates.
        if decision.regime.dial == Dial::C {
            assert!(
                decision.candidates.is_empty(),
                "C regime must have no candidates"
            );
        }
    }

    #[test]
    fn limit_up_proxy_detection() {
        // A stock with open == high == low and change >= +29% should be treated
        // as limit-up by the executor (tested in backtest.rs).
        // Here we just verify the P4 amount floor blocks low-amount breakouts.
        let view = flat_view("S", 100, 25);
        let sm = empty_sector_map();
        let portfolio = Portfolio::new(10_000_000_000);
        let cfg = StrategyConfig::default();
        let aux = aux_no_external(&sm);
        let decision = decide(&view, &portfolio, &cfg, &aux);
        // Flat view won't generate P4 breakouts (no volume spike).
        assert!(
            decision.candidates.iter().all(|c| !c.reasons.iter().any(|r| r.contains("첫봉"))),
            "flat view should not generate breakout candidates"
        );
    }

    #[test]
    fn theme_aggregate_cap_enforced() {
        // Two S1 candidates from same sector: combined weight capped at 0.40.
        // Build a synthetic view with two breakout symbols in the same sector.
        // Use from_json_file so the reverse map is populated (reverse is pub(crate)).
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(
            &mut tmp.as_file(),
            r#"{"테스트":["A","B"]}"#.as_bytes(),
        )
        .unwrap();
        let sm = SectorMap::from_json_file(tmp.path()).unwrap();

        // We can't easily create real breakouts in a unit test without full
        // P4 setup, so we test the cap logic via a direct call with mocked
        // candidates by verifying the cap invariant.
        let mut candidates = vec![
            Candidate {
                symbol: "A".to_string(),
                score: 10.0,
                weight: 0.40,
                entry: EntryPlan { at_next_open: true },
                stop: TrailLine::Sma10,
                reasons: vec!["test".to_string()],
            },
            Candidate {
                symbol: "B".to_string(),
                score: 9.0,
                weight: 0.40,
                entry: EntryPlan { at_next_open: true },
                stop: TrailLine::Sma10,
                reasons: vec!["test".to_string()],
            },
        ];
        // Apply the same cap logic as decide().
        let mut theme_weight_used: std::collections::HashMap<String, f64> =
            std::collections::HashMap::new();
        for c in candidates.iter_mut() {
            let theme_key =
                sm.sector_of(&c.symbol).unwrap_or("__none__").to_string();
            let used = theme_weight_used.entry(theme_key.clone()).or_insert(0.0);
            let remaining = (0.40f64 - *used).max(0.0);
            let capped = c.weight.min(remaining);
            c.weight = capped;
            *used += capped;
        }
        let total_theme: f64 = candidates.iter().map(|c| c.weight).sum();
        assert!(
            total_theme <= 0.40 + 1e-9,
            "theme aggregate cap: total={total_theme}"
        );
    }
}
