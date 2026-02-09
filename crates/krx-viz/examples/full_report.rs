//! Full Report Example
//!
//! Demonstrates using BacktestReport builder to generate comprehensive reports:
//! - Multiple chart types in one output directory
//! - Custom configuration options
//! - Integration with BacktestMetrics and CrossSectionalResult
//!
//! Run with:
//! ```bash
//! cargo run -p krx-viz --example full_report
//! ```

#![allow(clippy::field_reassign_with_default, clippy::ptr_arg)]

use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_viz::report::{BacktestReport, ReportCharts, ReportConfig};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== krx-viz Full Report Generation ===\n");

    let metrics = create_sample_metrics();
    let cs_result = create_sample_cross_sectional_result();

    let output_dir = PathBuf::from("./reports");
    println!("Output directory: {}\n", output_dir.display());

    println!("--- Generating Essential Report ---");
    generate_essential_report(&metrics, &cs_result, &output_dir)?;

    println!("\n--- Generating Full Report ---");
    generate_full_report(&metrics, &cs_result, &output_dir)?;

    println!("\n=== Report Generation Complete ===");
    println!(
        "Check the '{}' directory for generated charts.",
        output_dir.display()
    );

    Ok(())
}

fn create_sample_metrics() -> BacktestMetrics {
    BacktestMetrics {
        total_return: 0.35,
        cagr: 0.18,
        sharpe_ratio: 1.65,
        sortino_ratio: 2.20,
        max_drawdown: -0.12,
        calmar_ratio: 1.50,
        win_rate: 0.58,
        profit_factor: 1.85,
        num_trades: 120,
        avg_trade_return: 0.0029,
    }
}

fn create_sample_cross_sectional_result() -> CrossSectionalResult {
    let daily_returns: Vec<f64> = generate_realistic_returns(252);

    let mut result = CrossSectionalResult::default();
    result.daily_returns = daily_returns;
    result.total_return = 0.35;
    result.sharpe_ratio = 1.65;
    result.sortino_ratio = 2.20;
    result.max_drawdown = -0.12;
    result.calmar_ratio = 1.50;
    result.win_rate = 0.58;
    result.profit_factor = 1.85;
    result.num_trades = 120;

    result
}

fn generate_realistic_returns(days: usize) -> Vec<f64> {
    let mut returns = Vec::with_capacity(days);
    let base_return = 0.0004;
    let volatility = 0.015;

    for i in 0..days {
        let cycle = ((i as f64) * 0.05).sin() * 0.002;
        let trend = if i < days / 2 { 0.0002 } else { -0.0001 };
        let daily_return =
            base_return + cycle + trend + (((i * 17 + 31) % 100) as f64 / 100.0 - 0.5) * volatility;
        returns.push(daily_return);
    }

    returns
}

fn generate_essential_report(
    metrics: &BacktestMetrics,
    cs_result: &CrossSectionalResult,
    output_dir: &PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = ReportConfig {
        output_dir: output_dir.join("essential").to_string_lossy().into(),
        prefix: "momentum".into(),
        generate_png: true,
        generate_svg: false,
        print_terminal: true,
        include: ReportCharts::essential(),
    };

    let report = BacktestReport::new(metrics)
        .with_cross_sectional(cs_result)
        .with_config(config)
        .generate()?;

    println!("Generated {} files:", report.file_count());
    for file in &report.files {
        println!("  - {}", file);
    }

    Ok(())
}

fn generate_full_report(
    metrics: &BacktestMetrics,
    cs_result: &CrossSectionalResult,
    output_dir: &PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = ReportConfig {
        output_dir: output_dir.join("full").to_string_lossy().into(),
        prefix: "strategy_v2".into(),
        generate_png: true,
        generate_svg: false,
        print_terminal: false,
        include: ReportCharts::all(),
    };

    let report = BacktestReport::new(metrics)
        .with_cross_sectional(cs_result)
        .with_config(config)
        .generate()?;

    println!("Generated {} files:", report.file_count());
    for file in &report.files {
        println!("  - {}", file);
    }

    Ok(())
}
