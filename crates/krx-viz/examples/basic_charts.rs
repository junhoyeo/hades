//! Basic Charts Example
//!
//! This example demonstrates basic chart rendering capabilities of krx-viz:
//! - Equity curve chart (수익률 곡선)
//! - Drawdown chart (낙폭)
//! - Metrics table (성과 지표)
//!
//! Run with:
//! ```bash
//! cargo run -p krx-viz --example basic_charts
//! ```

use krx_backtest_core::BacktestMetrics;
use krx_viz::charts::{
    drawdown::{calculate_drawdowns, draw_drawdown_png, DrawdownPoint},
    equity_curve::{draw_equity_curve_png, EquityPointNAV},
    metrics_table::print_metrics_table,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // =========================================================================
    // Sample Data
    // =========================================================================
    
    // Create sample equity curve data (NAV-based, 1.0 = initial capital)
    let equity_data = vec![
        EquityPointNAV::new(20250102, 1.000),
        EquityPointNAV::new(20250103, 1.025),
        EquityPointNAV::new(20250106, 1.050),
        EquityPointNAV::new(20250107, 1.030),  // Small drawdown
        EquityPointNAV::new(20250108, 1.080),
        EquityPointNAV::new(20250109, 1.120),  // New peak
        EquityPointNAV::new(20250110, 1.090),  // Drawdown
        EquityPointNAV::new(20250113, 1.150),
        EquityPointNAV::new(20250114, 1.180),
        EquityPointNAV::new(20250115, 1.200),
    ];
    
    // Optional: benchmark data for comparison
    let benchmark_data = vec![
        EquityPointNAV::new(20250102, 1.000),
        EquityPointNAV::new(20250103, 1.010),
        EquityPointNAV::new(20250106, 1.020),
        EquityPointNAV::new(20250107, 1.015),
        EquityPointNAV::new(20250108, 1.030),
        EquityPointNAV::new(20250109, 1.045),
        EquityPointNAV::new(20250110, 1.040),
        EquityPointNAV::new(20250113, 1.055),
        EquityPointNAV::new(20250114, 1.070),
        EquityPointNAV::new(20250115, 1.080),
    ];

    // =========================================================================
    // 1. Equity Curve Chart (수익률 곡선)
    // =========================================================================
    
    println!("=== Drawing Equity Curve Chart ===\n");
    
    // Without benchmark
    draw_equity_curve_png(&equity_data, None, "equity_curve.png")?;
    println!("Created: equity_curve.png");
    
    // With benchmark comparison
    draw_equity_curve_png(
        &equity_data, 
        Some(&benchmark_data), 
        "equity_curve_with_benchmark.png"
    )?;
    println!("Created: equity_curve_with_benchmark.png\n");

    // =========================================================================
    // 2. Drawdown Chart (낙폭)
    // =========================================================================
    
    println!("=== Drawing Drawdown Chart ===\n");
    
    // Calculate drawdowns from equity curve
    let drawdowns: Vec<DrawdownPoint> = calculate_drawdowns(&equity_data)?;
    
    // Find maximum drawdown for display
    let max_dd = drawdowns
        .iter()
        .map(|d| d.drawdown)
        .fold(0.0_f64, |a, b| a.min(b));
    println!("Maximum Drawdown: {:.2}%", max_dd * 100.0);
    
    // Draw drawdown chart
    draw_drawdown_png(&drawdowns, "drawdown.png")?;
    println!("Created: drawdown.png\n");

    // =========================================================================
    // 3. Metrics Table (성과 지표)
    // =========================================================================
    
    println!("=== Printing Metrics Table ===\n");
    
    // Create sample BacktestMetrics
    let metrics = BacktestMetrics {
        total_return: 0.20,        // 20% total return
        cagr: 0.15,                // 15% CAGR
        sharpe_ratio: 1.8,         // Good Sharpe
        sortino_ratio: 2.5,        // Excellent Sortino
        max_drawdown: -0.08,       // 8% max drawdown
        calmar_ratio: 1.88,        // CAGR / MDD
        win_rate: 0.62,            // 62% win rate
        profit_factor: 2.1,        // Good profit factor
        num_trades: 45,            // 45 trades
        avg_trade_return: 0.0044,  // 0.44% avg trade
    };
    
    // Print metrics table to terminal with color coding
    print_metrics_table(&metrics);

    // =========================================================================
    // Summary
    // =========================================================================
    
    println!("\n=== Summary ===");
    println!("Generated charts:");
    println!("  - equity_curve.png");
    println!("  - equity_curve_with_benchmark.png");
    println!("  - drawdown.png");
    println!("\nAll charts saved to current directory.");

    Ok(())
}
