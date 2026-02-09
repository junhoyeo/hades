//! Integration tests for krx-viz
//!
//! Comprehensive end-to-end tests covering:
//! - Smoke render tests per backend (PNG, SVG)
//! - NaN/Inf handling tests
//! - Empty input transform tests
//! - Full report generation
//! - Large dataset performance
//! - Edge cases (empty, single point, all negative)
//! - Adapter conversion accuracy
//! - Output format verification

#![allow(clippy::field_reassign_with_default, clippy::needless_range_loop)]

use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_data::OHLCV;
use krx_viz::adapters::{
    cross_sectional_to_drawdowns, cross_sectional_to_equity_curve, metrics_to_table_rows,
    ohlcv_to_price_points, validate_date_order,
};
use krx_viz::charts::{
    drawdown::{calculate_drawdowns, draw_drawdown_png, DrawdownPoint},
    equity_curve::{draw_equity_curve_png, draw_equity_curve_svg, EquityPointNAV},
    metrics_table::print_metrics_table,
    monthly_heatmap::{draw_monthly_heatmap_default, MonthlyReturns},
    rolling_sharpe::{calculate_rolling_sharpe, draw_rolling_sharpe_png, RollingPoint},
    trade_markers::{draw_trade_markers_ohlcv, TradeMarker, TradeType},
};
use krx_viz::config::ChartConfig;
use krx_viz::error::VizError;
use krx_viz::report::{BacktestReport, ReportCharts, ReportConfig};
use std::fs;
use tempfile::tempdir;

// =============================================================================
// Test Data Generators
// =============================================================================

/// Creates sample equity curve data for testing
fn sample_equity_nav(n: usize) -> Vec<EquityPointNAV> {
    let mut points = Vec::with_capacity(n);
    let mut nav = 1.0;
    let base_date = 20250102;

    for i in 0..n {
        // Simulate daily returns with some volatility
        let daily_return = 0.0005 + 0.001 * ((i as f64 * 0.1).sin());
        nav *= 1.0 + daily_return;

        // Skip weekends (simplified)
        let date = base_date + (i as i32) + ((i as i32) / 5) * 2;
        points.push(EquityPointNAV::new(date, nav));
    }
    points
}

/// Creates sample drawdown data for testing
fn sample_drawdowns(n: usize) -> Vec<DrawdownPoint> {
    let equity = sample_equity_nav(n);
    calculate_drawdowns(&equity).expect("Should calculate drawdowns")
}

/// Creates sample rolling Sharpe points for testing
fn sample_rolling_sharpe(n: usize) -> Vec<RollingPoint> {
    (0..n)
        .map(|i| {
            let date = 20250102 + i as i32;
            let value = 1.0 + 0.5 * ((i as f64 * 0.05).sin());
            RollingPoint::new(date, value)
        })
        .collect()
}

/// Creates sample OHLCV data for testing
fn sample_ohlcv(n: usize) -> Vec<OHLCV> {
    (0..n)
        .map(|i| {
            let date = 20250102 + i as i32;
            let base_price = 70_000 + (i as i64 * 100);
            OHLCV::new(
                date,
                base_price,
                base_price + 1000,
                base_price - 500,
                base_price + 500,
                10_000_000,
            )
        })
        .collect()
}

/// Creates sample MonthlyReturns for testing
fn sample_monthly_returns() -> MonthlyReturns {
    MonthlyReturns {
        years: vec![2024, 2025],
        returns: vec![
            [
                Some(0.05),
                Some(-0.03),
                Some(0.02),
                Some(0.04),
                Some(-0.01),
                Some(0.03),
                Some(0.02),
                Some(-0.02),
                Some(0.01),
                Some(0.04),
                Some(-0.01),
                Some(0.06),
            ],
            [
                Some(0.03),
                Some(0.02),
                Some(-0.01),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ],
        ],
    }
}

// =============================================================================
// Smoke Render Tests - PNG
// =============================================================================

/// Test 1: test_equity_curve_png_smoke - renders valid PNG
#[test]
fn test_equity_curve_png_smoke() {
    let data = sample_equity_nav(30);
    let dir = tempdir().unwrap();
    let path = dir.path().join("equity_curve.png");

    let result = draw_equity_curve_png(&data, None, path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "PNG render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        // Verify PNG header (magic bytes: 89 50 4E 47 0D 0A 1A 0A)
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 8, "PNG file too small");
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 2: test_drawdown_png_smoke - renders valid PNG
#[test]
fn test_drawdown_png_smoke() {
    let data = sample_drawdowns(30);
    let dir = tempdir().unwrap();
    let path = dir.path().join("drawdown.png");

    let result = draw_drawdown_png(&data, path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "PNG render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 1000, "PNG file seems too small");
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 3: test_rolling_sharpe_png_smoke - renders valid PNG
#[test]
fn test_rolling_sharpe_png_smoke() {
    let data = sample_rolling_sharpe(30);
    let dir = tempdir().unwrap();
    let path = dir.path().join("rolling_sharpe.png");

    let result = draw_rolling_sharpe_png(&data, None, path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "PNG render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 4: test_monthly_heatmap_png_smoke - renders valid PNG
#[test]
fn test_monthly_heatmap_png_smoke() {
    let data = sample_monthly_returns();
    let dir = tempdir().unwrap();
    let path = dir.path().join("monthly_heatmap.png");

    let result = draw_monthly_heatmap_default(&data, path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "PNG render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 5: test_trade_markers_png_smoke - renders valid PNG
#[test]
fn test_trade_markers_png_smoke() {
    let ohlcv = sample_ohlcv(20);
    let trades = vec![
        TradeMarker::new(20250102, 70_500, TradeType::Buy),
        TradeMarker::new(20250110, 71_500, TradeType::Sell),
    ];
    let dir = tempdir().unwrap();
    let path = dir.path().join("trade_markers.png");

    let result = draw_trade_markers_ohlcv(
        &ohlcv,
        &trades,
        path.to_str().unwrap(),
        &ChartConfig::default(),
    );

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "PNG render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

// =============================================================================
// Smoke Render Tests - SVG
// =============================================================================

/// Test 6: test_equity_curve_svg_smoke - renders valid SVG
#[test]
fn test_equity_curve_svg_smoke() {
    let data = sample_equity_nav(30);
    let dir = tempdir().unwrap();
    let path = dir.path().join("equity_curve.svg");

    let result = draw_equity_curve_svg(&data, None, path.to_str().unwrap());

    #[cfg(feature = "svg")]
    {
        assert!(result.is_ok(), "SVG render failed: {:?}", result);
        assert!(path.exists(), "SVG file was not created");

        let content = fs::read_to_string(&path).unwrap();
        assert!(
            content.contains("<svg"),
            "Not a valid SVG: missing <svg tag"
        );
        assert!(
            content.contains("</svg>"),
            "Not a valid SVG: missing closing tag"
        );
    }

    #[cfg(not(feature = "svg"))]
    {
        assert!(result.is_err());
    }
}

/// Test 7: test_drawdown_svg_smoke - renders valid SVG
#[test]
fn test_drawdown_svg_smoke() {
    let equity = sample_equity_nav(30);
    let drawdowns = calculate_drawdowns(&equity).unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().join("drawdown.svg");

    let result = krx_viz::charts::drawdown::draw_drawdown_svg(&drawdowns, path.to_str().unwrap());

    #[cfg(feature = "svg")]
    {
        assert!(result.is_ok(), "SVG render failed: {:?}", result);
        assert!(path.exists(), "SVG file was not created");

        let content = fs::read_to_string(&path).unwrap();
        assert!(
            content.contains("<svg"),
            "Not a valid SVG: missing <svg tag"
        );
    }

    #[cfg(not(feature = "svg"))]
    {
        assert!(result.is_err());
    }
}

// =============================================================================
// NaN/Inf Handling Tests - Must REJECT, not filter silently
// =============================================================================

/// Test 8: test_calculate_drawdowns_with_nan - rejects NaN with VizError::InvalidData
#[test]
fn test_calculate_drawdowns_with_nan() {
    let equity_with_nan = vec![
        EquityPointNAV::new(20250102, 1.0),
        EquityPointNAV::new(20250103, f64::NAN),
        EquityPointNAV::new(20250106, 1.05),
    ];

    let result = calculate_drawdowns(&equity_with_nan);

    assert!(result.is_err(), "Should reject NaN values");
    match result {
        Err(VizError::InvalidData { message }) => {
            assert!(
                message.contains("NaN") || message.contains("Inf") || message.contains("invalid"),
                "Error message should mention invalid data: {}",
                message
            );
        }
        other => panic!("Expected InvalidData error, got: {:?}", other),
    }
}

/// Test 9: test_calculate_drawdowns_with_inf - rejects Inf with VizError::InvalidData
#[test]
fn test_calculate_drawdowns_with_inf() {
    let equity_with_inf = vec![
        EquityPointNAV::new(20250102, 1.0),
        EquityPointNAV::new(20250103, f64::INFINITY),
        EquityPointNAV::new(20250106, 1.05),
    ];

    let result = calculate_drawdowns(&equity_with_inf);

    assert!(result.is_err(), "Should reject Inf values");
    match result {
        Err(VizError::InvalidData { .. }) => {}
        other => panic!("Expected InvalidData error, got: {:?}", other),
    }
}

/// Test 10: test_rolling_sharpe_with_nan - rejects NaN in returns
#[test]
fn test_rolling_sharpe_with_nan() {
    let returns_with_nan = vec![0.01, 0.02, f64::NAN, 0.015, 0.005];

    let result = calculate_rolling_sharpe(&returns_with_nan, 3, 0.0);

    assert!(result.is_err(), "Should reject NaN values");
    match result {
        Err(VizError::InvalidData { message }) => {
            assert!(
                message.contains("NaN") || message.contains("Inf"),
                "Error message should mention NaN/Inf: {}",
                message
            );
        }
        other => panic!("Expected InvalidData error, got: {:?}", other),
    }
}

/// Test 11: test_rolling_sharpe_with_inf - rejects Inf in returns
#[test]
fn test_rolling_sharpe_with_inf() {
    let returns_with_inf = vec![0.01, 0.02, f64::INFINITY, 0.015, 0.005];

    let result = calculate_rolling_sharpe(&returns_with_inf, 3, 0.0);

    assert!(result.is_err(), "Should reject Inf values");
    match result {
        Err(VizError::InvalidData { .. }) => {}
        other => panic!("Expected InvalidData error, got: {:?}", other),
    }
}

/// Test 12: test_equity_curve_with_nan - draw function rejects NaN
#[test]
fn test_equity_curve_with_nan() {
    let data_with_nan = vec![
        EquityPointNAV::new(20250102, 1.0),
        EquityPointNAV::new(20250103, f64::NAN),
    ];
    let dir = tempdir().unwrap();
    let path = dir.path().join("nan_equity.png");

    let result = draw_equity_curve_png(&data_with_nan, None, path.to_str().unwrap());

    assert!(result.is_err(), "Should reject NaN values");
    match result {
        Err(VizError::InvalidData { .. }) => {}
        other => panic!("Expected InvalidData error, got: {:?}", other),
    }
}

// =============================================================================
// Empty Input Transform Tests - Must return error, NOT panic
// =============================================================================

/// Test 13: test_calculate_drawdowns_empty - returns VizError::EmptyData
#[test]
fn test_calculate_drawdowns_empty() {
    let empty: Vec<EquityPointNAV> = vec![];

    let result = calculate_drawdowns(&empty);

    assert!(result.is_err(), "Should return error for empty input");
    match result {
        Err(VizError::EmptyData) => {}
        other => panic!("Expected EmptyData error, got: {:?}", other),
    }
}

/// Test 14: test_rolling_sharpe_empty - returns empty Vec (not error)
#[test]
fn test_rolling_sharpe_empty() {
    let empty: Vec<f64> = vec![];

    let result = calculate_rolling_sharpe(&empty, 5, 0.0);

    assert!(result.is_ok(), "Empty returns should not cause error");
    assert!(result.unwrap().is_empty(), "Should return empty Vec");
}

/// Test 15: test_monthly_returns_empty - handles gracefully
#[test]
fn test_monthly_returns_empty() {
    let dates: Vec<i32> = vec![];
    let values: Vec<f64> = vec![];

    let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

    assert!(monthly.years.is_empty());
    assert!(monthly.returns.is_empty());
}

/// Test 16: test_cross_sectional_to_equity_curve_empty - handles empty result
#[test]
fn test_cross_sectional_to_equity_curve_empty() {
    let result = CrossSectionalResult::default();

    let equity = cross_sectional_to_equity_curve(&result, None);

    // Default CrossSectionalResult has empty daily_returns,
    // but equity_curve() returns [1.0] for the starting point
    assert!(!equity.is_empty(), "Should have at least starting point");
}

/// Test 17: test_ohlcv_to_price_points_empty - returns empty Vec
#[test]
fn test_ohlcv_to_price_points_empty() {
    let empty: Vec<OHLCV> = vec![];

    let points = ohlcv_to_price_points(&empty);

    assert!(points.is_empty(), "Should return empty Vec");
}

/// Test 18: test_draw_equity_curve_empty - returns VizError::EmptyData
#[test]
fn test_draw_equity_curve_empty() {
    let empty: Vec<EquityPointNAV> = vec![];
    let dir = tempdir().unwrap();
    let path = dir.path().join("empty_equity.png");

    let result = draw_equity_curve_png(&empty, None, path.to_str().unwrap());

    assert!(result.is_err());
    match result {
        Err(VizError::EmptyData) => {}
        other => panic!("Expected EmptyData error, got: {:?}", other),
    }
}

/// Test 19: test_draw_drawdown_empty - returns VizError::EmptyData
#[test]
fn test_draw_drawdown_empty() {
    let empty: Vec<DrawdownPoint> = vec![];
    let dir = tempdir().unwrap();
    let path = dir.path().join("empty_drawdown.png");

    let result = draw_drawdown_png(&empty, path.to_str().unwrap());

    assert!(result.is_err());
    match result {
        Err(VizError::EmptyData) => {}
        other => panic!("Expected EmptyData error, got: {:?}", other),
    }
}

/// Test 20: test_draw_rolling_sharpe_empty - returns VizError::EmptyData
#[test]
fn test_draw_rolling_sharpe_empty() {
    let empty: Vec<RollingPoint> = vec![];
    let dir = tempdir().unwrap();
    let path = dir.path().join("empty_rolling.png");

    let result = draw_rolling_sharpe_png(&empty, None, path.to_str().unwrap());

    assert!(result.is_err());
    match result {
        Err(VizError::EmptyData) => {}
        other => panic!("Expected EmptyData error, got: {:?}", other),
    }
}

/// Test 21: test_draw_monthly_heatmap_empty - returns VizError::EmptyData
#[test]
fn test_draw_monthly_heatmap_empty() {
    let empty = MonthlyReturns {
        years: vec![],
        returns: vec![],
    };
    let dir = tempdir().unwrap();
    let path = dir.path().join("empty_heatmap.png");

    let result = draw_monthly_heatmap_default(&empty, path.to_str().unwrap());

    assert!(result.is_err());
    match result {
        Err(VizError::EmptyData) => {}
        other => panic!("Expected EmptyData error, got: {:?}", other),
    }
}

// =============================================================================
// Full Report Generation Tests
// =============================================================================

/// Test 22: test_full_report_generation - generates all charts from sample data
#[test]
fn test_full_report_generation() {
    let metrics = BacktestMetrics {
        total_return: 0.25,
        cagr: 0.12,
        sharpe_ratio: 1.5,
        sortino_ratio: 2.0,
        max_drawdown: -0.15,
        calmar_ratio: 0.80,
        win_rate: 0.55,
        profit_factor: 1.8,
        num_trades: 50,
        avg_trade_return: 0.005,
    };

    let mut cs_result = CrossSectionalResult::default();
    cs_result.daily_returns = (0..100)
        .map(|i| 0.001 + 0.002 * ((i as f64 * 0.1).sin()))
        .collect();

    let dir = tempdir().unwrap();

    let config = ReportConfig {
        output_dir: dir.path().to_string_lossy().into(),
        prefix: "test_report".into(),
        generate_png: true,
        generate_svg: false,
        print_terminal: false,
        include: ReportCharts {
            equity_curve: true,
            drawdown: true,
            monthly_heatmap: false, // Skip - needs more data for meaningful heatmap
            rolling_sharpe: false,  // Skip - needs 252+ days for rolling window
            trade_markers: false,
            metrics_table: false,
        },
    };

    let result = BacktestReport::new(&metrics)
        .with_cross_sectional(&cs_result)
        .with_config(config)
        .generate();

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Report generation failed: {:?}", result);
        let report = result.unwrap();

        // Should have generated 2 charts (equity + drawdown)
        assert_eq!(report.file_count(), 2, "Expected 2 files");

        // Verify files exist
        let equity_path = dir.path().join("test_report_equity.png");
        let drawdown_path = dir.path().join("test_report_drawdown.png");

        assert!(equity_path.exists(), "Equity chart not created");
        assert!(drawdown_path.exists(), "Drawdown chart not created");

        // Verify file sizes
        let equity_size = fs::metadata(&equity_path).unwrap().len();
        let drawdown_size = fs::metadata(&drawdown_path).unwrap().len();

        assert!(
            equity_size > 1000,
            "Equity chart too small: {}",
            equity_size
        );
        assert!(
            drawdown_size > 1000,
            "Drawdown chart too small: {}",
            drawdown_size
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_ok());
        let report = result.unwrap();
        assert_eq!(report.file_count(), 0);
    }
}

/// Test 23: test_report_without_cross_sectional - generates minimal report
#[test]
fn test_report_without_cross_sectional() {
    let metrics = BacktestMetrics::default();
    let dir = tempdir().unwrap();

    let config = ReportConfig {
        output_dir: dir.path().to_string_lossy().into(),
        prefix: "minimal".into(),
        generate_png: true,
        generate_svg: false,
        print_terminal: false,
        include: ReportCharts::all(),
    };

    let result = BacktestReport::new(&metrics).with_config(config).generate();

    // Without cross_sectional, should succeed but generate no chart files
    assert!(result.is_ok());
    let report = result.unwrap();
    assert_eq!(report.file_count(), 0);
}

// =============================================================================
// Large Dataset Performance Tests
// =============================================================================

/// Test 24: test_large_dataset_equity_curve - handles 10,000+ points
#[test]
fn test_large_dataset_equity_curve() {
    let large_data = sample_equity_nav(10_000);
    let dir = tempdir().unwrap();
    let path = dir.path().join("large_equity.png");

    let start = std::time::Instant::now();
    let result = draw_equity_curve_png(&large_data, None, path.to_str().unwrap());
    let duration = start.elapsed();

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Large dataset render failed: {:?}", result);
        assert!(path.exists(), "PNG file was not created");

        // Should complete in reasonable time (< 10 seconds)
        assert!(
            duration.as_secs() < 10,
            "Rendering took too long: {:?}",
            duration
        );

        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 5000, "Large chart file seems too small");
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 25: test_large_dataset_drawdown - handles 10,000+ points
#[test]
fn test_large_dataset_drawdown() {
    let large_equity = sample_equity_nav(10_000);
    let large_drawdowns = calculate_drawdowns(&large_equity).expect("Should calculate");

    let dir = tempdir().unwrap();
    let path = dir.path().join("large_drawdown.png");

    let start = std::time::Instant::now();
    let result = draw_drawdown_png(&large_drawdowns, path.to_str().unwrap());
    let duration = start.elapsed();

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Large dataset render failed: {:?}", result);

        // Should complete in reasonable time
        assert!(
            duration.as_secs() < 10,
            "Rendering took too long: {:?}",
            duration
        );
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 26: test_large_dataset_rolling_sharpe_calculation - handles 10,000+ points
#[test]
fn test_large_dataset_rolling_sharpe_calculation() {
    let large_returns: Vec<f64> = (0..10_000)
        .map(|i| 0.0005 + 0.001 * ((i as f64 * 0.01).sin()))
        .collect();

    let start = std::time::Instant::now();
    let result = calculate_rolling_sharpe(&large_returns, 252, 0.03);
    let duration = start.elapsed();

    assert!(result.is_ok(), "Large calculation failed: {:?}", result);
    let rolling = result.unwrap();

    // Should have same length as input
    assert_eq!(rolling.len(), large_returns.len());

    // Should complete in reasonable time (< 5 seconds)
    assert!(
        duration.as_secs() < 5,
        "Calculation took too long: {:?}",
        duration
    );

    // First 251 values should be None (window-1)
    assert!(rolling[250].is_none());
    assert!(rolling[251].is_some());
}

// =============================================================================
// Edge Cases Tests
// =============================================================================

/// Test 27: test_single_point_equity - handles single data point
#[test]
fn test_single_point_equity() {
    let single = vec![EquityPointNAV::new(20250102, 1.0)];
    let dir = tempdir().unwrap();
    let path = dir.path().join("single_equity.png");

    let result = draw_equity_curve_png(&single, None, path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Single point render failed: {:?}", result);
        assert!(path.exists());
    }

    #[cfg(not(feature = "png"))]
    {
        assert!(result.is_err());
    }
}

/// Test 28: test_single_point_drawdown - handles single data point
#[test]
fn test_single_point_drawdown() {
    let single = vec![EquityPointNAV::new(20250102, 1.0)];
    let drawdowns = calculate_drawdowns(&single).expect("Should succeed");

    assert_eq!(drawdowns.len(), 1);
    assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
}

/// Test 29: test_all_negative_returns - handles all negative returns
#[test]
fn test_all_negative_returns() {
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![-0.01, -0.02, -0.01, -0.03, -0.02];

    let equity = cross_sectional_to_equity_curve(&result, None);
    let drawdowns = cross_sectional_to_drawdowns(&result);

    // Equity should be monotonically decreasing
    for window in equity.windows(2) {
        assert!(
            window[1].value <= window[0].value,
            "Equity should decrease with all negative returns"
        );
    }

    // After first point, all drawdowns should be negative
    for i in 1..drawdowns.len() {
        assert!(
            drawdowns[i].drawdown <= 0.0,
            "Drawdown should be negative after initial point"
        );
    }
}

/// Test 30: test_all_positive_returns - handles all positive returns
#[test]
fn test_all_positive_returns() {
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![0.01, 0.02, 0.01, 0.03, 0.02];

    let equity = cross_sectional_to_equity_curve(&result, None);
    let drawdowns = cross_sectional_to_drawdowns(&result);

    // Equity should be monotonically increasing
    for window in equity.windows(2) {
        assert!(
            window[1].value >= window[0].value,
            "Equity should increase with all positive returns"
        );
    }

    // All drawdowns should be 0.0 (always at peak)
    for dd in &drawdowns {
        assert!(
            (dd.drawdown - 0.0).abs() < 1e-10,
            "Drawdown should be 0 with monotonic increase"
        );
    }
}

/// Test 31: test_constant_returns - handles all zero returns
#[test]
fn test_constant_returns() {
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![0.0, 0.0, 0.0, 0.0, 0.0];

    let equity = cross_sectional_to_equity_curve(&result, None);
    let drawdowns = cross_sectional_to_drawdowns(&result);

    // Equity should be constant at 1.0
    for point in &equity {
        assert!(
            (point.value - 1.0).abs() < 1e-10,
            "Equity should stay at 1.0"
        );
    }

    // All drawdowns should be 0.0
    for dd in &drawdowns {
        assert!((dd.drawdown - 0.0).abs() < 1e-10);
    }
}

/// Test 32: test_extreme_values - handles extreme but valid values
#[test]
fn test_extreme_values() {
    // Very large positive return
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![0.99, -0.5, 0.5]; // 99% gain, 50% loss, 50% gain

    let equity = cross_sectional_to_equity_curve(&result, None);
    let drawdowns = cross_sectional_to_drawdowns(&result);

    // Verify calculations don't overflow or produce NaN
    for point in &equity {
        assert!(point.value.is_finite(), "Equity should be finite");
        assert!(point.value > 0.0, "Equity should be positive");
    }

    for dd in &drawdowns {
        assert!(dd.drawdown.is_finite(), "Drawdown should be finite");
        assert!(dd.drawdown <= 0.0, "Drawdown should be <= 0");
    }
}

// =============================================================================
// Adapter Conversion Accuracy Tests
// =============================================================================

/// Test 33: test_metrics_to_table_rows_accuracy - all metrics present and formatted
#[test]
fn test_metrics_to_table_rows_accuracy() {
    let metrics = BacktestMetrics {
        total_return: 0.2534,
        cagr: 0.1256,
        sharpe_ratio: 1.52,
        sortino_ratio: 2.03,
        max_drawdown: -0.1567,
        calmar_ratio: 0.802,
        win_rate: 0.5523,
        profit_factor: 1.78,
        num_trades: 47,
        avg_trade_return: 0.0054,
    };

    let rows = metrics_to_table_rows(&metrics);

    // Verify all expected metrics are present
    let row_names: Vec<&str> = rows.iter().map(|(name, _)| *name).collect();
    assert!(row_names.contains(&"Total Return"));
    assert!(row_names.contains(&"CAGR"));
    assert!(row_names.contains(&"Sharpe Ratio"));
    assert!(row_names.contains(&"Sortino Ratio"));
    assert!(row_names.contains(&"Calmar Ratio"));
    assert!(row_names.contains(&"Max Drawdown"));
    assert!(row_names.contains(&"Win Rate"));
    assert!(row_names.contains(&"Total Trades"));

    // Verify specific values are formatted correctly
    assert!(rows
        .iter()
        .any(|(n, v)| *n == "Total Return" && v == "25.34%"));
    assert!(rows
        .iter()
        .any(|(n, v)| *n == "Sharpe Ratio" && v == "1.52"));
    assert!(rows.iter().any(|(n, v)| *n == "Total Trades" && v == "47"));
}

/// Test 34: test_cross_sectional_equity_curve_accuracy - values match expected
#[test]
fn test_cross_sectional_equity_curve_accuracy() {
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![0.10, -0.05, 0.08]; // +10%, -5%, +8%

    let equity = cross_sectional_to_equity_curve(&result, None);

    // Expected: [1.0, 1.10, 1.045, 1.1286]
    assert_eq!(equity.len(), 4);
    assert!((equity[0].value - 1.0).abs() < 1e-10);
    assert!((equity[1].value - 1.10).abs() < 1e-10);
    assert!((equity[2].value - 1.045).abs() < 1e-10);
    assert!((equity[3].value - 1.1286).abs() < 1e-4);
}

/// Test 35: test_cross_sectional_drawdowns_accuracy - values match expected
#[test]
fn test_cross_sectional_drawdowns_accuracy() {
    let mut result = CrossSectionalResult::default();
    result.daily_returns = vec![0.10, -0.15, 0.05];

    let drawdowns = cross_sectional_to_drawdowns(&result);

    // equity_curve: [1.0, 1.10, 0.935, 0.98175]
    // Peak progression: 1.0 -> 1.10 -> 1.10 -> 1.10
    // Drawdowns: 0, 0, (0.935-1.10)/1.10, (0.98175-1.10)/1.10

    assert_eq!(drawdowns.len(), 4);
    assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
    assert!((drawdowns[1].drawdown - 0.0).abs() < 1e-10);
    assert!((drawdowns[2].drawdown - (-0.15)).abs() < 1e-10);
}

/// Test 36: test_ohlcv_conversion_accuracy - all fields preserved
#[test]
fn test_ohlcv_conversion_accuracy() {
    let ohlcv = vec![
        OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000),
        OHLCV::new(20250103, 71_000, 73_000, 70_000, 72_500, 12_000_000),
    ];

    let points = ohlcv_to_price_points(&ohlcv);

    assert_eq!(points.len(), 2);

    // First point
    assert_eq!(points[0].date, 20250102);
    assert_eq!(points[0].open, 70_000);
    assert_eq!(points[0].high, 72_500);
    assert_eq!(points[0].low, 69_500);
    assert_eq!(points[0].close, 71_000);

    // Second point
    assert_eq!(points[1].date, 20250103);
    assert_eq!(points[1].open, 71_000);
    assert_eq!(points[1].high, 73_000);
    assert_eq!(points[1].low, 70_000);
    assert_eq!(points[1].close, 72_500);
}

/// Test 37: test_validate_date_order - correct validation
#[test]
fn test_validate_date_order() {
    // Valid: ascending order
    assert!(validate_date_order(&[20250101, 20250102, 20250103]).is_ok());

    // Valid: empty
    assert!(validate_date_order(&[]).is_ok());

    // Valid: single element
    assert!(validate_date_order(&[20250101]).is_ok());

    // Invalid: descending
    assert!(validate_date_order(&[20250103, 20250102]).is_err());

    // Invalid: duplicate
    assert!(validate_date_order(&[20250101, 20250101]).is_err());
}

// =============================================================================
// Output Format Verification Tests
// =============================================================================

/// Test 38: test_png_header_verification - PNG magic bytes correct
#[test]
fn test_png_header_verification() {
    let data = sample_equity_nav(20);
    let dir = tempdir().unwrap();
    let path = dir.path().join("verify_header.png");

    #[cfg(feature = "png")]
    {
        draw_equity_curve_png(&data, None, path.to_str().unwrap()).unwrap();

        let bytes = fs::read(&path).unwrap();

        // PNG signature: 89 50 4E 47 0D 0A 1A 0A
        let png_signature = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        assert_eq!(&bytes[0..8], &png_signature, "Invalid PNG header");

        // Should also have IHDR chunk after signature
        // IHDR chunk starts at byte 8: length (4) + "IHDR" (4)
        assert!(bytes.len() > 16, "PNG too small for valid structure");
        assert_eq!(&bytes[12..16], b"IHDR", "Missing IHDR chunk");
    }
}

/// Test 39: test_svg_structure_verification - SVG has proper structure
#[test]
fn test_svg_structure_verification() {
    let data = sample_equity_nav(20);
    let dir = tempdir().unwrap();
    let path = dir.path().join("verify_structure.svg");

    #[cfg(feature = "svg")]
    {
        draw_equity_curve_svg(&data, None, path.to_str().unwrap()).unwrap();

        let content = fs::read_to_string(&path).unwrap();

        // Basic SVG structure checks
        assert!(content.contains("<svg"), "Missing <svg opening tag");
        assert!(content.contains("</svg>"), "Missing </svg closing tag");
        assert!(
            content.contains("xmlns") || content.contains("viewBox"),
            "Missing SVG namespace or viewBox"
        );

        // Should contain some path elements (for line charts)
        assert!(
            content.contains("<path") || content.contains("<line") || content.contains("<polyline"),
            "SVG should contain drawing elements"
        );
    }
}

/// Test 40: test_file_permissions - output files are readable
#[test]
fn test_file_permissions() {
    let data = sample_equity_nav(20);
    let dir = tempdir().unwrap();
    let path = dir.path().join("permissions_test.png");

    #[cfg(feature = "png")]
    {
        draw_equity_curve_png(&data, None, path.to_str().unwrap()).unwrap();

        // File should be readable
        let metadata = fs::metadata(&path).unwrap();
        assert!(metadata.is_file(), "Should be a regular file");
        assert!(metadata.len() > 0, "File should not be empty");

        // Should be able to read the file
        let content = fs::read(&path);
        assert!(content.is_ok(), "File should be readable");
    }
}

// =============================================================================
// Metrics Table Terminal Output Tests
// =============================================================================

/// Test 41: test_metrics_table_prints - terminal output doesn't panic
#[test]
fn test_metrics_table_prints() {
    let metrics = BacktestMetrics {
        total_return: 0.25,
        cagr: 0.12,
        sharpe_ratio: 1.5,
        sortino_ratio: 2.0,
        max_drawdown: -0.15,
        calmar_ratio: 0.80,
        win_rate: 0.55,
        profit_factor: 1.8,
        num_trades: 50,
        avg_trade_return: 0.005,
    };

    // Should not panic
    print_metrics_table(&metrics);
}

/// Test 42: test_metrics_table_default_values - handles zero/default metrics
#[test]
fn test_metrics_table_default_values() {
    let metrics = BacktestMetrics::default();

    // Should not panic with all zeros
    print_metrics_table(&metrics);

    let rows = metrics_to_table_rows(&metrics);
    assert!(!rows.is_empty());
}

// =============================================================================
// Cross-platform Consistency Tests
// =============================================================================

/// Test 43: test_deterministic_output - same input produces same output
#[test]
fn test_deterministic_output() {
    let data = sample_equity_nav(20);
    let dir = tempdir().unwrap();
    let path1 = dir.path().join("deterministic1.png");
    let path2 = dir.path().join("deterministic2.png");

    #[cfg(feature = "png")]
    {
        draw_equity_curve_png(&data, None, path1.to_str().unwrap()).unwrap();
        draw_equity_curve_png(&data, None, path2.to_str().unwrap()).unwrap();

        let bytes1 = fs::read(&path1).unwrap();
        let bytes2 = fs::read(&path2).unwrap();

        // Files should be identical (deterministic rendering)
        assert_eq!(bytes1.len(), bytes2.len(), "File sizes should match");
        assert_eq!(bytes1, bytes2, "File contents should be identical");
    }
}

// =============================================================================
// Benchmark Comparison Tests
// =============================================================================

/// Test 44: test_equity_curve_with_benchmark - renders both strategy and benchmark
#[test]
fn test_equity_curve_with_benchmark() {
    let strategy = sample_equity_nav(30);
    let benchmark: Vec<EquityPointNAV> = (0..30)
        .map(|i| {
            let date = 20250102 + i + (i / 5) * 2;
            let nav = 1.0 + (i as f64 * 0.002); // Linear benchmark
            EquityPointNAV::new(date, nav)
        })
        .collect();

    let dir = tempdir().unwrap();
    let path = dir.path().join("with_benchmark.png");

    let result = draw_equity_curve_png(&strategy, Some(&benchmark), path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Benchmark render failed: {:?}", result);
        assert!(path.exists());

        // File should be larger with benchmark (more data)
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 5000, "File with benchmark seems too small");
    }
}

/// Test 45: test_rolling_sharpe_with_benchmark - renders both lines
#[test]
fn test_rolling_sharpe_with_benchmark() {
    let strategy = sample_rolling_sharpe(30);
    let benchmark: Vec<RollingPoint> = (0..30)
        .map(|i| {
            let date = 20250102 + i;
            let value = 0.8 + 0.2 * ((i as f64 * 0.1).cos());
            RollingPoint::new(date, value)
        })
        .collect();

    let dir = tempdir().unwrap();
    let path = dir.path().join("rolling_with_benchmark.png");

    let result = draw_rolling_sharpe_png(&strategy, Some(&benchmark), path.to_str().unwrap());

    #[cfg(feature = "png")]
    {
        assert!(result.is_ok(), "Benchmark render failed: {:?}", result);
        assert!(path.exists());
    }
}
