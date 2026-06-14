//! Agent-driven backtest binary (Option 2 / G2-D).
//!
//! Reads per-day target books from `--books-dir`, diffs them against the
//! current portfolio, and executes via the parity execution model in
//! `backtest.rs`.
//!
//! Usage:
//!   agent-backtest [--books-dir PATH] [--data-dir PATH]
//!                  [--sector-map PATH] [--init-cash N] [--out PATH]

use std::path::PathBuf;

use krx_strategy::agent_backtest::{run_agent_backtest, AgentBacktestConfig};
use krx_strategy::backtest::{run_backtest, BacktestConfig};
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
        parse_arg(&args, "--sector-map")
            .unwrap_or_else(|| {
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

    // Check whether books exist.
    let n_books = books_dir
        .read_dir()
        .ok()
        .map(|rd| rd.flatten().filter(|e| {
            e.file_name().to_string_lossy().ends_with(".json")
        }).count())
        .unwrap_or(0);

    if n_books < 2 {
        println!(
            "no books yet (found {n_books} in {books_dir:?}); pipeline ready, awaiting books"
        );
        return;
    }

    // ── Run both timing variants ──────────────────────────────────────────────

    eprintln!("Running AGENT @ T+1 open ...");
    let cfg_open = AgentBacktestConfig {
        books_dir: books_dir.clone(),
        data_dir: data_dir.clone(),
        sector_map_path: sector_map_path.clone(),
        initial_equity,
        fill_close: false,
    };
    let (res_open, n_used, n_skipped) = match run_agent_backtest(&cfg_open) {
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
    };
    let (res_close, _, _) = match run_agent_backtest(&cfg_close) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ERROR (T close): {e}");
            return;
        }
    };

    // ── Machine baseline over the same date window ────────────────────────────

    eprintln!("Running MACHINE baseline over same window ...");
    let ewy_path = data_dir.join("overseas/EWY.parquet");
    let ewy_path_opt = if ewy_path.exists() { Some(ewy_path.as_path()) } else { None };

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

    // ── Print table to stdout ─────────────────────────────────────────────────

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
        "-".repeat(30), "-".repeat(12), "-".repeat(6), "-".repeat(6), "-".repeat(6), "-".repeat(9), "-".repeat(6)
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

    // ── Write markdown ────────────────────────────────────────────────────────

    let md = build_markdown(
        &res_open, &res_close,
        machine_open.as_ref().ok(),
        machine_close.as_ref().ok(),
        n_used, n_skipped,
    );

    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(&out_path, &md) {
        Ok(_) => println!("\nMarkdown written to {out_path:?}"),
        Err(e) => eprintln!("Failed to write markdown: {e}"),
    }
}

fn print_row(label: &str, r: &krx_strategy::backtest::BacktestResult) {
    println!(
        "| {:30} | {:>11.1}% | {:>5.1}% | {:>6.2} | {:>6} | {:>8.1}% | {:>5.1}% |",
        label,
        r.total_return_pct,
        r.max_drawdown_pct,
        r.sharpe,
        r.num_trades,
        r.win_rate_pct,
        r.benchmark_return_pct,
    );
}

fn build_markdown(
    open: &krx_strategy::backtest::BacktestResult,
    close: &krx_strategy::backtest::BacktestResult,
    machine_open: Option<&krx_strategy::backtest::BacktestResult>,
    machine_close: Option<&krx_strategy::backtest::BacktestResult>,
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
         single regime, small sample — interpret with caution.\n".to_string(),
    );
    lines.push("\n## 3-Way Comparison\n".to_string());
    lines.push(
        "| Book | Total Return | MDD | Sharpe | Trades | Win rate | Benchmark |\n".to_string(),
    );
    lines.push("|------|-------------|-----|--------|--------|----------|-----------|\n".to_string());

    let fmt_row = |label: &str, r: &krx_strategy::backtest::BacktestResult| {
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
         0.05% commission + 0.15% sell tax, limit-up skip.\n".to_string(),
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
