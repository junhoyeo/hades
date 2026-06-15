//! Agent-driven backtest binary (Option 2 / G2-D).
//!
//! Reads per-day target books from `--books-dir`, diffs them against the
//! current portfolio, and executes via the parity execution model in
//! `backtest.rs`.
//!
//! Usage:
//!   agent-backtest [--books-dir PATH] [--data-dir PATH]
//!                  [--sector-map PATH] [--init-cash N] [--out PATH]
//!                  [--chotbong PATH]
//!
//! When `--chotbong PATH` is given, loads the 첫봉 (09:30 first-candle price)
//! parquet and runs ALL five comparison variants over the overlap window
//! (book dates ∩ chotbong dates). When absent, behaves exactly as before.

use std::path::PathBuf;

use krx_strategy::agent_backtest::{load_fill_map, run_agent_backtest, AgentBacktestConfig};
use krx_strategy::backtest::{run_backtest, BacktestConfig, BacktestResult};
use krx_strategy::StrategyConfig;

fn parse_arg(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let books_dir = PathBuf::from(
        parse_arg(&args, "--books-dir")
            .unwrap_or_else(|| "/Users/junhoyeo/trading-bot/decisions/agent/books".to_string()),
    );
    let data_dir = PathBuf::from(
        parse_arg(&args, "--data-dir")
            .unwrap_or_else(|| "/Users/junhoyeo/hades/data".to_string()),
    );
    let sector_map_path = PathBuf::from(
        parse_arg(&args, "--sector-map").unwrap_or_else(|| {
            "/Users/junhoyeo/trading-bot/corpus/sector_map.json".to_string()
        }),
    );
    let initial_equity: i64 = parse_arg(&args, "--init-cash")
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000_000);
    let out_path = PathBuf::from(
        parse_arg(&args, "--out").unwrap_or_else(|| {
            "/Users/junhoyeo/trading-bot/docs/research/backtests/agent-v0.md".to_string()
        }),
    );
    let chotbong_path = parse_arg(&args, "--chotbong").map(PathBuf::from);
    let fill_map_path = parse_arg(&args, "--fill-map").map(PathBuf::from);
    let fill_label = parse_arg(&args, "--fill-label").unwrap_or_else(|| "trigger".to_string());

    // Check whether books exist.
    let n_books = books_dir
        .read_dir()
        .ok()
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                .count()
        })
        .unwrap_or(0);

    if n_books < 2 {
        println!(
            "no books yet (found {n_books} in {books_dir:?}); pipeline ready, awaiting books"
        );
        return;
    }

    let ewy_path = data_dir.join("overseas/EWY.parquet");
    let ewy_path_opt = if ewy_path.exists() { Some(ewy_path.as_path()) } else { None };

    // Resolve the intraday fill source. `--chotbong` takes precedence and uses
    // the fixed "첫봉" label + "chotbong" column. `--fill-map` is the general
    // form: tries "price" then falls back to "chotbong", labelled by --fill-label.
    let fill_source: Option<(PathBuf, String, Vec<&'static str>)> = match (chotbong_path, fill_map_path) {
        (Some(p), _) => Some((p, "첫봉".to_string(), vec!["chotbong"])),
        (None, Some(p)) => Some((p, fill_label.clone(), vec!["price", "chotbong"])),
        (None, None) => None,
    };

    if let Some((cb_path, arm_label, col_candidates)) = fill_source {
        // ── Intraday fill mode: 5-way comparison over overlap window ─────────
        let agent_arm_label = format!("AGENT @ T+1 {arm_label}");

        eprintln!("Loading fill-map data from {cb_path:?} (cols {col_candidates:?}) ...");
        let cb_map = match load_fill_map(&cb_path, &col_candidates) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("ERROR loading fill-map: {e}");
                return;
            }
        };

        // Determine overlap window: chotbong date range.
        let cb_dates: Vec<i32> = {
            let mut dates: Vec<i32> = cb_map.keys().map(|(d, _)| *d).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            dates.sort_unstable();
            dates
        };
        let cb_start = *cb_dates.first().unwrap();
        let cb_end = *cb_dates.last().unwrap();

        eprintln!(
            "Chotbong window: {} – {} ({} dates)",
            cb_start, cb_end, cb_dates.len()
        );
        eprintln!("Restricting all variants to overlap window ...");

        // Run AGENT @ T+1 open (overlap window).
        eprintln!("Running AGENT @ T+1 open (overlap) ...");
        let cfg_open = AgentBacktestConfig {
            books_dir: books_dir.clone(),
            data_dir: data_dir.clone(),
            sector_map_path: sector_map_path.clone(),
            initial_equity,
            fill_close: false,
            chotbong: None,
            window_start: Some(cb_start),
            window_end: Some(cb_end),
        };
        let (res_open, n_used, n_skipped, _) = match run_agent_backtest(&cfg_open) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ERROR (T+1 open): {e}");
                return;
            }
        };
        let overlap_start = res_open.start;
        let overlap_end = res_open.end;

        // Run AGENT @ T+1 첫봉 (chotbong fill).
        eprintln!("Running AGENT @ T+1 첫봉 ...");
        let cfg_cb = AgentBacktestConfig {
            books_dir: books_dir.clone(),
            data_dir: data_dir.clone(),
            sector_map_path: sector_map_path.clone(),
            initial_equity,
            fill_close: false,
            chotbong: Some(cb_map.clone()),
            window_start: Some(cb_start),
            window_end: Some(cb_end),
        };
        let (res_cb, _, _, cb_fallbacks) = match run_agent_backtest(&cfg_cb) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ERROR (T+1 첫봉): {e}");
                return;
            }
        };

        // Run AGENT @ T close (overlap window).
        eprintln!("Running AGENT @ T close (overlap) ...");
        let cfg_close = AgentBacktestConfig {
            books_dir: books_dir.clone(),
            data_dir: data_dir.clone(),
            sector_map_path: sector_map_path.clone(),
            initial_equity,
            fill_close: true,
            chotbong: None,
            window_start: Some(cb_start),
            window_end: Some(cb_end),
        };
        let (res_close, _, _, _) = match run_agent_backtest(&cfg_close) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ERROR (T close): {e}");
                return;
            }
        };

        // Run MACHINE @ T+1 open (overlap window).
        eprintln!("Running MACHINE @ T+1 open (overlap) ...");
        let machine_open = run_backtest(
            &data_dir,
            &sector_map_path,
            ewy_path_opt,
            BacktestConfig {
                start: overlap_start,
                end: overlap_end,
                initial_equity,
                strategy: StrategyConfig::default(),
                entry_at_close: false,
            },
        );

        // ── Print 5-row table ─────────────────────────────────────────────────

        println!(
            "\n=== Chotbong Overlap Comparison (book window: {} – {}) ===",
            overlap_start, overlap_end
        );
        println!(
            "Books used: {n_used}, skipped/empty: {n_skipped} | Chotbong fallbacks (→ T+1 open): {cb_fallbacks}"
        );
        println!(
            "Overlap window: {} – {} ({} chotbong dates)\n",
            cb_start, cb_end, cb_dates.len()
        );

        println!(
            "| {:32} | {:12} | {:6} | {:6} | {:6} | {:9} | {:6} |",
            "Variant", "Total Return", "MDD", "Sharpe", "Trades", "Win rate", "Benchmark"
        );
        println!(
            "| {:32} | {:12} | {:6} | {:6} | {:6} | {:9} | {:6} |",
            "-".repeat(32),
            "-".repeat(12),
            "-".repeat(6),
            "-".repeat(6),
            "-".repeat(6),
            "-".repeat(9),
            "-".repeat(6)
        );

        print_row("AGENT @ T+1 open", &res_open);
        print_row(&agent_arm_label, &res_cb);
        print_row("AGENT @ T close", &res_close);

        match &machine_open {
            Ok(r) => print_row("MACHINE @ T+1 open", r),
            Err(e) => println!("| {:32} | ERROR: {e:<60} |", "MACHINE @ T+1 open"),
        }

        // Benchmark row (same number for all — use open run's benchmark).
        println!(
            "| {:32} | {:>11.1}% | {:>5} | {:>6} | {:>6} | {:>9} | {:>5.1}% |",
            "benchmark (KRX mcap-wt B&H)",
            res_open.benchmark_return_pct,
            "—",
            "—",
            "—",
            "—",
            res_open.benchmark_return_pct,
        );

        // Decision note.
        println!();
        let open_ret = res_open.total_return_pct;
        let cb_ret = res_cb.total_return_pct;
        let close_ret = res_close.total_return_pct;
        if (cb_ret - open_ret).abs() < 0.5 && close_ret > open_ret + 1.0 {
            println!(
                "VERDICT: {arm_label} ≈ T+1 open ({:+.1}% vs {:+.1}%) ≪ T close ({:+.1}%). \
                 Next-day intraday entry does NOT capture the edge — \
                 confirms this is a decision-cadence effect, not an intraday timing effect.",
                cb_ret, open_ret, close_ret
            );
        } else {
            println!(
                "NOTE: {arm_label}={:+.1}%  T+1 open={:+.1}%  T close={:+.1}% — \
                 inspect manually.",
                cb_ret, open_ret, close_ret
            );
        }

        // Write markdown.
        let md = build_markdown_chotbong(
            &arm_label,
            &res_open,
            &res_cb,
            &res_close,
            machine_open.as_ref().ok(),
            n_used,
            n_skipped,
            cb_fallbacks,
            overlap_start,
            overlap_end,
            cb_dates.len(),
        );
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&out_path, &md) {
            Ok(_) => println!("\nMarkdown written to {out_path:?}"),
            Err(e) => eprintln!("Failed to write markdown: {e}"),
        }
    } else {
        // ── Standard mode (no chotbong): behave exactly as before ────────────

        eprintln!("Running AGENT @ T+1 open ...");
        let cfg_open = AgentBacktestConfig {
            books_dir: books_dir.clone(),
            data_dir: data_dir.clone(),
            sector_map_path: sector_map_path.clone(),
            initial_equity,
            fill_close: false,
            chotbong: None,
            window_start: None,
            window_end: None,
        };
        let (res_open, n_used, n_skipped, _) = match run_agent_backtest(&cfg_open) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ERROR (T+1 open): {e}");
                return;
            }
        };

        eprintln!("Running AGENT @ T close ...");
        let cfg_close = AgentBacktestConfig {
            books_dir: books_dir.clone(),
            data_dir: data_dir.clone(),
            sector_map_path: sector_map_path.clone(),
            initial_equity,
            fill_close: true,
            chotbong: None,
            window_start: None,
            window_end: None,
        };
        let (res_close, _, _, _) = match run_agent_backtest(&cfg_close) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ERROR (T close): {e}");
                return;
            }
        };

        eprintln!("Running MACHINE baseline over same window ...");
        let machine_open = run_backtest(
            &data_dir,
            &sector_map_path,
            ewy_path_opt,
            BacktestConfig {
                start: res_open.start,
                end: res_open.end,
                initial_equity,
                strategy: StrategyConfig::default(),
                entry_at_close: false,
            },
        );
        let machine_close = run_backtest(
            &data_dir,
            &sector_map_path,
            ewy_path_opt,
            BacktestConfig {
                start: res_open.start,
                end: res_open.end,
                initial_equity,
                strategy: StrategyConfig::default(),
                entry_at_close: true,
            },
        );

        // JSON sidecar for the frontend (equity curves + metrics per variant).
        let equity_json = serde_json::json!({
            "window": { "start": res_open.start, "end": res_open.end },
            "books_used": n_used,
            "benchmark_return_pct": res_open.benchmark_return_pct,
            "variants": {
                "agent_close":   &res_close,
                "agent_open":    &res_open,
                "machine_close": machine_close.as_ref().ok(),
                "machine_open":  machine_open.as_ref().ok(),
            },
        });
        let json_path = out_path.with_extension("json");
        match std::fs::write(&json_path, serde_json::to_string(&equity_json).unwrap()) {
            Ok(_) => eprintln!("Equity JSON written to {json_path:?}"),
            Err(e) => eprintln!("Failed to write equity JSON: {e}"),
        }

        let header = format!(
            "\n=== Agent Backtest Results (book window: {} – {}) ===\n\
             Books used: {n_used}, skipped/empty: {n_skipped}\n\
             NOTE: clean post-cutoff window (2026-02+), uncontaminated agent number, single regime, small sample.\n",
            res_open.start, res_open.end,
        );
        println!("{header}");

        println!(
            "| {:30} | {:12} | {:6} | {:6} | {:6} | {:9} | {:6} |",
            "Book", "Total Return", "MDD", "Sharpe", "Trades", "Win rate", "Benchmark"
        );
        println!(
            "| {:30} | {:12} | {:6} | {:6} | {:6} | {:9} | {:6} |",
            "-".repeat(30),
            "-".repeat(12),
            "-".repeat(6),
            "-".repeat(6),
            "-".repeat(6),
            "-".repeat(9),
            "-".repeat(6)
        );

        print_row("AGENT @ T+1 open", &res_open);
        print_row("AGENT @ T close", &res_close);

        match &machine_open {
            Ok(r) => print_row("MACHINE @ T+1 open", r),
            Err(e) => println!("| {:30} | ERROR: {e:<60} |", "MACHINE @ T+1 open"),
        }
        match &machine_close {
            Ok(r) => print_row("MACHINE @ T close", r),
            Err(e) => println!("| {:30} | ERROR: {e:<60} |", "MACHINE @ T close"),
        }

        let md = build_markdown(
            &res_open,
            &res_close,
            machine_open.as_ref().ok(),
            machine_close.as_ref().ok(),
            n_used,
            n_skipped,
        );

        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&out_path, &md) {
            Ok(_) => println!("\nMarkdown written to {out_path:?}"),
            Err(e) => eprintln!("Failed to write markdown: {e}"),
        }
    }
}

fn print_row(label: &str, r: &BacktestResult) {
    println!(
        "| {:32} | {:>11.1}% | {:>5.1}% | {:>6.2} | {:>6} | {:>8.1}% | {:>5.1}% |",
        label,
        r.total_return_pct,
        r.max_drawdown_pct,
        r.sharpe,
        r.num_trades,
        r.win_rate_pct,
        r.benchmark_return_pct,
    );
}

#[allow(clippy::too_many_arguments)]
fn build_markdown_chotbong(
    arm_label: &str,
    open: &BacktestResult,
    cb: &BacktestResult,
    close: &BacktestResult,
    machine_open: Option<&BacktestResult>,
    n_used: usize,
    n_skipped: usize,
    cb_fallbacks: usize,
    overlap_start: i32,
    overlap_end: i32,
    n_cb_dates: usize,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Agent Backtest — Chotbong Overlap Comparison\n".to_string());
    lines.push(format!(
        "Overlap window: **{}** – **{}** ({} chotbong dates) | Books used: **{n_used}** | Skipped/empty: **{n_skipped}** | {arm_label} fallbacks: **{cb_fallbacks}**\n",
        overlap_start, overlap_end, n_cb_dates,
    ));
    lines.push(
        "> All five variants run over the SAME overlap window for apples-to-apples comparison.\n"
            .to_string(),
    );
    lines.push("> Exits always at T+1 open across all variants.\n".to_string());
    lines.push("\n## 5-Way Comparison\n".to_string());
    lines.push(
        "| Variant | Total Return | MDD | Sharpe | Trades | Win rate | Benchmark |\n".to_string(),
    );
    lines.push("|---------|-------------|-----|--------|--------|----------|-----------|\n".to_string());

    let fmt = |label: &str, r: &BacktestResult| {
        format!(
            "| {} | {:.1}% | {:.1}% | {:.2} | {} | {:.1}% | {:.1}% |\n",
            label,
            r.total_return_pct,
            r.max_drawdown_pct,
            r.sharpe,
            r.num_trades,
            r.win_rate_pct,
            r.benchmark_return_pct,
        )
    };

    lines.push(fmt("AGENT @ T+1 open", open));
    lines.push(fmt(&format!("AGENT @ T+1 {arm_label}"), cb));
    lines.push(fmt("AGENT @ T close", close));

    match machine_open {
        Some(r) => lines.push(fmt("MACHINE @ T+1 open", r)),
        None => lines.push("| MACHINE @ T+1 open | ERROR | | | | | |\n".to_string()),
    }

    lines.push(format!(
        "| benchmark (KRX mcap-wt B&H) | {:.1}% | — | — | — | — | {:.1}% |\n",
        open.benchmark_return_pct, open.benchmark_return_pct
    ));

    lines.push("\n## Notes\n".to_string());
    lines.push(
        "- Execution parity: same slippage/commission/tax/limit-up-skip across all variants.\n"
            .to_string(),
    );
    lines.push(format!(
        "- {arm_label} fill: entries book at T close, fill at T+1 09:30 first-candle price. \
         Missing → fallback to T+1 open (counted above).\n"
    ));
    lines.push(
        "- Exits always at T+1 open for all variants (comparability).\n".to_string(),
    );
    lines.push(format!(
        "- Hypothesis: if {arm_label} ≈ T+1 open ≪ T close, the edge is a decision-cadence \
         effect, not intraday timing. {arm_label}={:.1}% vs T+1 open={:.1}% vs T close={:.1}%.\n",
        cb.total_return_pct, open.total_return_pct, close.total_return_pct,
    ));

    lines.join("")
}

fn build_markdown(
    open: &BacktestResult,
    close: &BacktestResult,
    machine_open: Option<&BacktestResult>,
    machine_close: Option<&BacktestResult>,
    n_used: usize,
    n_skipped: usize,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Agent Backtest Results (v0)\n".to_string());
    lines.push(format!(
        "Book window: **{}** – **{}** | Books used: **{n_used}** | Skipped/empty: **{n_skipped}**\n",
        open.start, open.end,
    ));
    lines.push(
        "> Clean post-cutoff window (2026-02+): uncontaminated agent numbers, \
         single regime, small sample — interpret with caution.\n"
            .to_string(),
    );
    lines.push("\n## 3-Way Comparison\n".to_string());
    lines.push(
        "| Book | Total Return | MDD | Sharpe | Trades | Win rate | Benchmark |\n".to_string(),
    );
    lines.push("|------|-------------|-----|--------|--------|----------|-----------|\n".to_string());

    let fmt_row = |label: &str, r: &BacktestResult| {
        format!(
            "| {} | {:.1}% | {:.1}% | {:.2} | {} | {:.1}% | {:.1}% |\n",
            label,
            r.total_return_pct,
            r.max_drawdown_pct,
            r.sharpe,
            r.num_trades,
            r.win_rate_pct,
            r.benchmark_return_pct,
        )
    };

    lines.push(fmt_row("AGENT @ T+1 open", open));
    lines.push(fmt_row("AGENT @ T close", close));

    match machine_open {
        Some(r) => lines.push(fmt_row("MACHINE @ T+1 open", r)),
        None => lines.push("| MACHINE @ T+1 open | ERROR | | | | | |\n".to_string()),
    }
    match machine_close {
        Some(r) => lines.push(fmt_row("MACHINE @ T close", r)),
        None => lines.push("| MACHINE @ T close | ERROR | | | | | |\n".to_string()),
    }

    lines.push("\n## Notes\n".to_string());
    lines.push(
        "- Execution parity: T+1 open fills, +0.3% buy slippage / -0.3% sell slippage, \
         0.05% commission + 0.15% sell tax, limit-up skip.\n"
            .to_string(),
    );
    lines.push(
        "- No-churn band: |drift| <= 5% → no trade (avoids micro-rebalancing friction).\n"
            .to_string(),
    );
    lines.push(
        "- Top-up sizing: drift × equity_before (increment only), so post-trade weight ≈ target.\n"
            .to_string(),
    );
    lines.push(
        "- Benchmark: mcap-weighted buy-and-hold over same book-window dates.\n".to_string(),
    );

    lines.join("")
}
