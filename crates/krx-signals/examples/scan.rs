//! Smoke-scan: run the implemented P-codes against real universe data.
//!
//! Usage: cargo run -p krx-signals --example scan -- 20260511 [data_dir]

use krx_signals::{
    ath_gaps, breadth, crowding, etf_volume_spike, failed_breakouts, first_candles, ma_state,
    new_entrants, relative_strength, risk_windows, sector_action, weekly_failure_count,
    P1Config, P10Config, P11Config, P12Config, P13Config, P2Config, P4Config, P6Config,
    P9Config, SectorMap,
};
use krx_view::{calendar::CalendarView, series::ClampedSeries, MarketView, ParquetMarketView};
use std::path::Path;

fn main() {
    let mut args = std::env::args().skip(1);
    let as_of: i32 = args.next().expect("usage: scan <YYYYMMDD> [data_dir]").parse().unwrap();
    let data_dir = args.next().unwrap_or_else(|| {
        format!("{}/hades/data", std::env::var("HOME").unwrap())
    });
    let view = ParquetMarketView::open(&data_dir, as_of).expect("open view");
    let today = *view.trading_days(1).first().expect("has data");
    println!("as_of {} (last trading day {})", as_of, today);

    // ── P9 breadth ────────────────────────────────────────────────────────────
    let b = breadth(&view, &P9Config::default());
    println!(
        "\nP9 breadth (mcap>=5000억 & +15%): count={} 합산={:.1}조",
        b.count,
        b.combined_market_cap as f64 / 1e12
    );
    let snap = view.snapshot(today).unwrap();
    for s in b.symbols.iter().take(12) {
        let r = &snap[s];
        println!("  {} {} {:+.1}% mcap {:.1}조", s, r.name, r.change_ratio, r.market_cap as f64 / 1e12);
    }

    // ── P1 new entrants ───────────────────────────────────────────────────────
    for market in [None, Some("KOSDAQ".to_string())] {
        let cfg = P1Config { top_n: 5, window: 20, market: market.clone() };
        let hits = new_entrants(&view, &cfg);
        println!(
            "\nP1 new entrants (top-5 turnover, {}):",
            market.as_deref().unwrap_or("combined")
        );
        for h in &hits {
            if let Some(r) = snap.get(&h.symbol) {
                println!(
                    "  #{} {} {} amount {:.2}조 {:+.1}%",
                    h.rank, h.symbol, r.name, h.amount as f64 / 1e12, r.change_ratio
                );
            }
        }
        if hits.is_empty() {
            println!("  (none)");
        }
    }

    // ── P3 / P5 spot checks ───────────────────────────────────────────────────
    println!("\nP3/P5 spot checks:");
    for sym in ["005930", "000660", "036930", "277810"] {
        let st = ma_state(&view, sym);
        let rs = relative_strength(&view, sym, 20);
        match (st, snap.get(sym)) {
            (Some(st), Some(r)) => println!(
                "  {} {}: close {} sma10 {:.0} broke10={} aligned={} RS20={:+.1}%",
                sym, r.name, st.close,
                st.sma10.unwrap_or(f64::NAN),
                st.broke10, st.aligned,
                rs.map(|x| x * 100.0).unwrap_or(f64::NAN)
            ),
            _ => println!("  {} not trading on {}", sym, today),
        }
    }

    // ── P4 first candles ──────────────────────────────────────────────────────
    println!("\nP4 first candles (top 10 by volume_ratio):");
    let candles = first_candles(&view, &P4Config::default());
    if candles.is_empty() {
        println!("  (none)");
    }
    for fc in candles.iter().take(10) {
        let name = snap.get(&fc.symbol).map(|r| r.name.as_str()).unwrap_or("?");
        println!(
            "  {} {} base_high={} close={} vol_ratio={:.1}x",
            fc.symbol, name, fc.base_high, fc.close, fc.volume_ratio
        );
    }

    // ── P6 failed breakouts / weekly count ───────────────────────────────────
    let p6_cfg = P6Config::default();
    let failures = failed_breakouts(&view, &p6_cfg);
    println!("\nP6 failed breakouts today ({}): {}", today, failures.len());
    for fb in &failures {
        println!("  {} breakout={} fail={}", fb.symbol, fb.breakout_date, fb.fail_date);
    }
    let wfc = weekly_failure_count(&view, &p6_cfg);
    println!("P6 weekly failure count (trailing 5 sessions): {}", wfc);
    if wfc >= 3 {
        println!("  ⚠ market downgrade input (≥3/week)");
    }

    // ── P10 mega-cap ATH gaps ─────────────────────────────────────────────────
    println!("\nP10 mega-cap ATH gaps:");
    let gaps = ath_gaps(&view, &P10Config::default());
    if gaps.is_empty() {
        println!("  (none)");
    }
    for g in &gaps {
        let name = snap.get(&g.symbol).map(|r| r.name.as_str()).unwrap_or("?");
        println!(
            "  {} {} open={} close={} prev_high={}",
            g.symbol, name, g.open, g.close, g.prev_high
        );
    }

    // ── P2 sector action + P12 crowding (optional: needs sector_map.json) ─────
    let sector_map_path = Path::new("/Users/junhoyeo/trading-bot/corpus/sector_map.json");
    if sector_map_path.exists() {
        match SectorMap::from_json_file(sector_map_path) {
            Ok(sm) => {
                // P2
                let actions = sector_action(&view, &sm, &P2Config::default());
                println!("\nP2 sector actions (top 5 by amount_share):");
                if actions.is_empty() {
                    println!("  (none)");
                }
                for a in actions.iter().take(5) {
                    println!(
                        "  {} co_rising={} limit_ups={} share={:.1}%",
                        a.sector, a.co_rising, a.limit_ups, a.amount_share * 100.0
                    );
                }

                // P12
                let crowd = crowding(&view, &sm, &P12Config::default());
                let flagged: Vec<_> = crowd.iter().filter(|c| c.crowded).collect();
                println!("\nP12 crowding flags: {}/{} sectors crowded", flagged.len(), crowd.len());
                for c in &flagged {
                    println!(
                        "  {} share={:.1}% baseline={:.1}% ratio={:.1}x",
                        c.sector,
                        c.share_today * 100.0,
                        c.share_baseline * 100.0,
                        c.crowding_ratio
                    );
                }
            }
            Err(e) => eprintln!("sector_map load error: {e}"),
        }
    } else {
        println!("\nP2/P12: sector_map.json not found at {sector_map_path:?} (skip)");
    }

    // ── P11 ETF volume spike (optional: needs EWY.parquet) ───────────────────
    let ewy_path = Path::new("/Users/junhoyeo/hades/data/overseas/EWY.parquet");
    if ewy_path.exists() {
        match ClampedSeries::open(ewy_path, as_of) {
            Ok(series) => {
                let cfg = P11Config::default();
                match etf_volume_spike(&series, &cfg) {
                    Some(spike) => println!(
                        "\nP11 EWY volume spike: date={} vol={} avg={:.0} ratio={:.2}x — CUT LEVERAGE",
                        spike.date, spike.volume, spike.avg_volume, spike.ratio
                    ),
                    None => println!("\nP11 EWY: no spike (ratio < {:.1}x or short history)", cfg.mult),
                }
            }
            Err(e) => eprintln!("P11 EWY load error: {e}"),
        }
    } else {
        println!("\nP11: EWY.parquet not found at {ewy_path:?} (skip)");
    }

    // ── P13 calendar risk windows (optional: needs calendar/events.parquet) ───
    let cal_path = Path::new(&data_dir).join("calendar").join("events.parquet");
    if cal_path.exists() {
        match CalendarView::open(Path::new(&data_dir), as_of) {
            Ok(cal) => {
                let windows = risk_windows(&cal, &P13Config::default());
                println!("\nP13 risk windows (next {} calendar days):", P13Config::default().horizon_days);
                if windows.is_empty() {
                    println!("  (none)");
                }
                for w in &windows {
                    println!(
                        "  D+{} {} {} ({}{})",
                        w.days_until, w.date, w.kind, w.label,
                        if w.days_until == 0 { " — TODAY" } else { "" }
                    );
                }
            }
            Err(e) => eprintln!("P13 calendar load error: {e}"),
        }
    } else {
        println!("\nP13: calendar/events.parquet not found at {cal_path:?} (skip)");
    }
}
