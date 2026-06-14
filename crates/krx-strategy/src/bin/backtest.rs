//! Backtest binary — runs the full strategy sweep over real data.
//!
//! Usage: cargo run -p krx-strategy --bin backtest --release
//!
//! Output:
//!   - Headline metrics to stdout
//!   - JSON + markdown summary to docs/research/backtests/v0.md

use std::path::PathBuf;

use krx_strategy::backtest::{run_backtest, BacktestConfig};
use krx_strategy::StrategyConfig;

fn main() {
    // Paths.
    let data_dir = PathBuf::from("/Users/junhoyeo/hades/data");
    let sector_map_path =
        PathBuf::from("/Users/junhoyeo/trading-bot/corpus/sector_map.json");
    let ewy_path = data_dir.join("overseas/EWY.parquet");
    let ewy_path = if ewy_path.exists() { Some(ewy_path.as_path()) } else { None };

    let out_dir = PathBuf::from("/Users/junhoyeo/trading-bot/docs/research/backtests");
    std::fs::create_dir_all(&out_dir).expect("create output dir");

    // Run config variants. Entry-timing ablation: same `full` config under
    // both fill timings — T+1 open (baseline) vs T close (intraday-entry proxy).
    let variants: Vec<(&str, StrategyConfig, bool)> = vec![
        ("full @ T+1 open", StrategyConfig::default(), false),
        ("full @ T close (intraday proxy)", StrategyConfig::default(), true),
    ];

    let mut summary_lines: Vec<String> = Vec::new();
    summary_lines.push("# Backtest Results v0\n".to_string());
    summary_lines.push("## Variants\n".to_string());
    summary_lines.push(
        "| Variant | Total Return | CAGR | MDD | Sharpe | Trades | Win Rate | Benchmark |\n"
            .to_string(),
    );
    summary_lines.push(
        "|---------|-------------|------|-----|--------|--------|----------|-----------|\n"
            .to_string(),
    );

    for (name, strategy, entry_at_close) in &variants {
        eprintln!("Running variant: {name}");
        let start = std::time::Instant::now();

        let bt_cfg = BacktestConfig {
            start: 20230701,
            end: 20260609,
            initial_equity: 100_000_000,
            strategy: strategy.clone(),
            entry_at_close: *entry_at_close,
        };

        match run_backtest(
            &data_dir,
            &sector_map_path,
            ewy_path.map(|p| p),
            bt_cfg,
        ) {
            Ok(result) => {
                let elapsed = start.elapsed();
                println!("=== Variant: {name} (elapsed: {:.1}s) ===", elapsed.as_secs_f64());
                println!(
                    "  Total return:   {:.1}%",
                    result.total_return_pct
                );
                println!("  CAGR:           {:.1}%", result.cagr_pct);
                println!("  Max drawdown:   {:.1}%", result.max_drawdown_pct);
                println!("  Sharpe:         {:.2}", result.sharpe);
                println!("  Trades:         {}", result.num_trades);
                println!("  Win rate:       {:.1}%", result.win_rate_pct);
                println!("  Benchmark:      {:.1}%", result.benchmark_return_pct);

                // Per-year breakdown.
                let mut years: Vec<_> =
                    result.by_year.iter().map(|(&y, s)| (y, s)).collect();
                years.sort_by_key(|(y, _)| *y);
                for (year, stats) in &years {
                    println!(
                        "    {:4}: {:.1}% ({} trades)",
                        year, stats.return_pct, stats.trades
                    );
                }

                // Per-dial breakdown.
                let mut dials: Vec<_> =
                    result.by_dial.iter().map(|(k, v)| (k.clone(), v)).collect();
                dials.sort_by_key(|(k, _)| k.clone());
                println!("  By dial:");
                for (dial, stats) in &dials {
                    println!(
                        "    {}: {} days, {} trades, PnL ₩{}",
                        dial, stats.days, stats.trades, stats.total_pnl
                    );
                }

                summary_lines.push(format!(
                    "| {name} | {:.1}% | {:.1}% | {:.1}% | {:.2} | {} | {:.1}% | {:.1}% |\n",
                    result.total_return_pct,
                    result.cagr_pct,
                    result.max_drawdown_pct,
                    result.sharpe,
                    result.num_trades,
                    result.win_rate_pct,
                    result.benchmark_return_pct,
                ));

                // Write JSON.
                let json_path = out_dir.join(format!("v0_{name}.json"));
                if let Ok(json) = serde_json::to_string_pretty(&result) {
                    let _ = std::fs::write(&json_path, &json);
                    eprintln!("  JSON: {json_path:?}");
                }
            }
            Err(e) => {
                eprintln!("ERROR running variant {name}: {e}");
                summary_lines.push(format!("| {name} | ERROR: {e} | | | | | | |\n"));
            }
        }
    }

    // Write markdown summary.
    summary_lines.push("\n## Notes\n".to_string());
    summary_lines.push("- Data: 2023-07-01 to 2026-06-09 (universe parquets + survivorship-correct per-date snapshots)\n".to_string());
    summary_lines.push("- Execution: T+1 open, +0.3% buy slippage / -0.3% sell slippage, 0.05% commission + 0.15% sell tax\n".to_string());
    summary_lines.push("- Benchmark: mcap-weighted buy-and-hold over the same window\n".to_string());

    let md_path = out_dir.join("v0.md");
    let md_content = summary_lines.join("");
    match std::fs::write(&md_path, &md_content) {
        Ok(_) => println!("\nMarkdown summary written to {md_path:?}"),
        Err(e) => eprintln!("Failed to write markdown: {e}"),
    }
}
