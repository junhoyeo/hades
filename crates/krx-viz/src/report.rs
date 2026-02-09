//! Backtest report generation
//!
//! Combines multiple chart types into a cohesive report output.
//! The report builder pattern allows customization of which charts
//! to include and where to output them.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::report::{BacktestReport, ReportConfig, ReportCharts};
//! use krx_backtest_core::BacktestMetrics;
//!
//! let metrics = BacktestMetrics::default();
//!
//! // Generate default report
//! let report = BacktestReport::new(&metrics)
//!     .generate()?;
//! println!("Generated {} files", report.file_count());
//!
//! // Or with cross-sectional result for additional charts
//! let report = BacktestReport::new(&metrics)
//!     .with_cross_sectional(&cs_result)
//!     .with_config(ReportConfig {
//!         output_dir: "./my_reports".into(),
//!         prefix: "strategy_v1".into(),
//!         ..Default::default()
//!     })
//!     .generate()?;
//! ```

use crate::adapters::{
    cross_sectional_to_equity_curve, cross_sectional_to_monthly_returns,
    cross_sectional_to_rolling_sharpe,
};
use crate::charts::{
    drawdown::{calculate_drawdowns, draw_drawdown_png},
    equity_curve::{draw_equity_curve_png, EquityPointNAV},
    metrics_table::print_metrics_table,
    monthly_heatmap::{draw_monthly_heatmap_default, MonthlyReturns},
    rolling_sharpe::{draw_rolling_sharpe_png, RollingPoint},
    trade_markers::draw_trade_markers_ohlcv,
};
use crate::config::ChartConfig;
use crate::error::VizResult;
use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_data::OHLCV;
use std::path::Path;

// ============================================================================
// Configuration Types
// ============================================================================

/// Report output options
///
/// Controls where and how the report is generated.
///
/// # Example
///
/// ```
/// use krx_viz::report::ReportConfig;
///
/// let config = ReportConfig {
///     output_dir: "./reports/2025".into(),
///     prefix: "momentum_strategy".into(),
///     generate_png: true,
///     generate_svg: false,
///     print_terminal: true,
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone)]
pub struct ReportConfig {
    /// Output directory for generated files
    pub output_dir: String,
    /// Base filename prefix (e.g., "backtest" → "backtest_equity.png")
    pub prefix: String,
    /// Generate PNG charts
    pub generate_png: bool,
    /// Generate SVG charts (requires svg feature)
    pub generate_svg: bool,
    /// Print metrics table to terminal
    pub print_terminal: bool,
    /// Charts to include in report
    pub include: ReportCharts,
}

impl Default for ReportConfig {
    fn default() -> Self {
        Self {
            output_dir: "./reports".into(),
            prefix: "backtest".into(),
            generate_png: true,
            generate_svg: false,
            print_terminal: true,
            include: ReportCharts::all(),
        }
    }
}

/// Which charts to include in report
///
/// Use `all()` for comprehensive reports or `essential()` for minimal output.
///
/// # Example
///
/// ```
/// use krx_viz::report::ReportCharts;
///
/// // All charts
/// let all = ReportCharts::all();
/// assert!(all.equity_curve);
/// assert!(all.rolling_sharpe);
///
/// // Essential charts only
/// let essential = ReportCharts::essential();
/// assert!(essential.equity_curve);
/// assert!(!essential.rolling_sharpe);
/// ```
#[derive(Debug, Clone, Default)]
pub struct ReportCharts {
    /// Equity curve (portfolio value over time)
    pub equity_curve: bool,
    /// Drawdown chart (underwater equity)
    pub drawdown: bool,
    /// Monthly returns heatmap
    pub monthly_heatmap: bool,
    /// Rolling Sharpe ratio line chart
    pub rolling_sharpe: bool,
    /// Trade markers on price chart (requires OHLCV data)
    pub trade_markers: bool,
    /// Metrics summary table (terminal output)
    pub metrics_table: bool,
}

impl ReportCharts {
    /// Include all charts
    ///
    /// Enables every chart type for comprehensive reporting.
    pub fn all() -> Self {
        Self {
            equity_curve: true,
            drawdown: true,
            monthly_heatmap: true,
            rolling_sharpe: true,
            trade_markers: true,
            metrics_table: true,
        }
    }

    /// Include only essential charts
    ///
    /// Minimal set: equity curve, drawdown, and metrics table.
    pub fn essential() -> Self {
        Self {
            equity_curve: true,
            drawdown: true,
            monthly_heatmap: false,
            rolling_sharpe: false,
            trade_markers: false,
            metrics_table: true,
        }
    }

    /// Include no charts (empty report)
    pub fn none() -> Self {
        Self {
            equity_curve: false,
            drawdown: false,
            monthly_heatmap: false,
            rolling_sharpe: false,
            trade_markers: false,
            metrics_table: false,
        }
    }
}

// ============================================================================
// Report Builder
// ============================================================================

/// Backtest report builder
///
/// Fluent builder for generating comprehensive backtest reports.
/// Start with `BacktestReport::new(&metrics)` and chain configuration methods.
///
/// # Example
///
/// ```rust,ignore
/// use krx_viz::report::BacktestReport;
/// use krx_backtest_core::BacktestMetrics;
///
/// let metrics = BacktestMetrics::default();
///
/// let report = BacktestReport::new(&metrics)
///     .with_cross_sectional(&cs_result)  // Add for equity/drawdown charts
///     .with_ohlcv(&ohlcv_data)            // Add for trade markers
///     .with_benchmark(&benchmark)         // Add for comparison
///     .generate()?;
/// ```
pub struct BacktestReport<'a> {
    /// Core metrics (required)
    metrics: &'a BacktestMetrics,
    /// Cross-sectional result for derived charts (optional)
    cross_sectional: Option<&'a CrossSectionalResult>,
    /// OHLCV data for trade markers (optional)
    ohlcv: Option<&'a [OHLCV]>,
    /// Benchmark metrics for comparison (optional)
    benchmark_metrics: Option<&'a BacktestMetrics>,
    /// Report configuration
    config: ReportConfig,
}

impl<'a> BacktestReport<'a> {
    /// Create new report from BacktestMetrics
    ///
    /// The metrics are required; other data sources are optional.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&metrics);
    /// ```
    pub fn new(metrics: &'a BacktestMetrics) -> Self {
        Self {
            metrics,
            cross_sectional: None,
            ohlcv: None,
            benchmark_metrics: None,
            config: ReportConfig::default(),
        }
    }

    /// Add cross-sectional result for detailed charts
    ///
    /// Required for: equity curve, drawdown, monthly heatmap, rolling Sharpe.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&metrics)
    ///     .with_cross_sectional(&cs_result)
    ///     .generate()?;
    /// ```
    pub fn with_cross_sectional(mut self, result: &'a CrossSectionalResult) -> Self {
        self.cross_sectional = Some(result);
        self
    }

    /// Add OHLCV data for trade markers
    ///
    /// Required for: trade markers chart.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&metrics)
    ///     .with_ohlcv(&ohlcv_bars)
    ///     .generate()?;
    /// ```
    pub fn with_ohlcv(mut self, ohlcv: &'a [OHLCV]) -> Self {
        self.ohlcv = Some(ohlcv);
        self
    }

    /// Add benchmark for comparison
    ///
    /// When provided, metrics table shows comparison columns.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&strategy_metrics)
    ///     .with_benchmark(&benchmark_metrics)
    ///     .generate()?;
    /// ```
    pub fn with_benchmark(mut self, benchmark: &'a BacktestMetrics) -> Self {
        self.benchmark_metrics = Some(benchmark);
        self
    }

    /// Set custom config
    ///
    /// Override default report configuration.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let config = ReportConfig {
    ///     output_dir: "./custom_output".into(),
    ///     prefix: "my_strategy".into(),
    ///     ..Default::default()
    /// };
    /// let report = BacktestReport::new(&metrics)
    ///     .with_config(config)
    ///     .generate()?;
    /// ```
    pub fn with_config(mut self, config: ReportConfig) -> Self {
        self.config = config;
        self
    }

    /// Generate the report
    ///
    /// Creates the output directory if needed and generates all enabled charts.
    /// Returns a `GeneratedReport` with the list of created files.
    ///
    /// # Errors
    ///
    /// - `VizError::IoError` if directory creation or file writing fails
    /// - `VizError::RenderError` if chart rendering fails
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&metrics)
    ///     .with_cross_sectional(&cs_result)
    ///     .generate()?;
    ///
    /// println!("Generated {} files in {}", report.file_count(), report.output_dir);
    /// for file in &report.files {
    ///     println!("  - {}", file);
    /// }
    /// ```
    pub fn generate(self) -> VizResult<GeneratedReport> {
        let output_dir = Path::new(&self.config.output_dir);
        std::fs::create_dir_all(output_dir)?;

        let mut generated = GeneratedReport {
            output_dir: self.config.output_dir.clone(),
            files: Vec::new(),
        };

        // Generate metrics table (terminal output)
        if self.config.include.metrics_table && self.config.print_terminal {
            print_metrics_table(self.metrics);
        }

        // Generate charts from cross-sectional result
        if let Some(cs) = self.cross_sectional {
            // Equity curve
            if self.config.include.equity_curve && self.config.generate_png {
                let path = output_dir.join(format!("{}_equity.png", self.config.prefix));
                let equity_points = cross_sectional_to_equity_curve(cs, None);
                // Convert adapter EquityPoint to chart EquityPointNAV
                let equity_nav: Vec<EquityPointNAV> = equity_points
                    .iter()
                    .map(|p| EquityPointNAV::new(p.date, p.value))
                    .collect();
                draw_equity_curve_png(&equity_nav, None, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }

            // Drawdown chart
            if self.config.include.drawdown && self.config.generate_png {
                let path = output_dir.join(format!("{}_drawdown.png", self.config.prefix));
                let equity_points = cross_sectional_to_equity_curve(cs, None);
                // Convert to EquityPointNAV for calculate_drawdowns
                let equity_nav: Vec<EquityPointNAV> = equity_points
                    .iter()
                    .map(|p| EquityPointNAV::new(p.date, p.value))
                    .collect();
                let drawdowns = calculate_drawdowns(&equity_nav)?;
                draw_drawdown_png(&drawdowns, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }

            // Monthly heatmap
            if self.config.include.monthly_heatmap && self.config.generate_png {
                let path = output_dir.join(format!("{}_monthly.png", self.config.prefix));
                let adapter_monthly = cross_sectional_to_monthly_returns(cs);
                // Convert adapter MonthlyReturns to chart MonthlyReturns
                let monthly = MonthlyReturns {
                    years: adapter_monthly.years,
                    returns: adapter_monthly.returns,
                };
                draw_monthly_heatmap_default(&monthly, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }

            // Rolling Sharpe
            if self.config.include.rolling_sharpe && self.config.generate_png {
                let path = output_dir.join(format!("{}_rolling_sharpe.png", self.config.prefix));
                let rolling = cross_sectional_to_rolling_sharpe(cs, 252);
                // Filter out None values and convert to chart RollingPoint
                let points: Vec<RollingPoint> = rolling
                    .into_iter()
                    .flatten()
                    .map(|p| RollingPoint::new(p.date, p.value))
                    .collect();
                if !points.is_empty() {
                    draw_rolling_sharpe_png(&points, None, path.to_str().unwrap())?;
                    generated.files.push(path.to_string_lossy().into());
                }
            }
        }

        // Trade markers (requires OHLCV data)
        if self.config.include.trade_markers && self.config.generate_png {
            if let Some(ohlcv) = self.ohlcv {
                if !ohlcv.is_empty() {
                    let path = output_dir.join(format!("{}_trades.png", self.config.prefix));
                    draw_trade_markers_ohlcv(
                        ohlcv,
                        &[],
                        path.to_str().unwrap(),
                        &ChartConfig::default(),
                    )?;
                    generated.files.push(path.to_string_lossy().into());
                }
            }
        }

        Ok(generated)
    }
}

// ============================================================================
// Result Types
// ============================================================================

/// Result of report generation
///
/// Contains information about what was generated and where.
#[derive(Debug)]
pub struct GeneratedReport {
    /// Output directory where files were created
    pub output_dir: String,
    /// List of generated file paths
    pub files: Vec<String>,
}

impl GeneratedReport {
    /// Get count of generated files
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let report = BacktestReport::new(&metrics).generate()?;
    /// println!("Generated {} files", report.file_count());
    /// ```
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Check if any files were generated
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    // Test 1: test_report_config_defaults - sensible defaults
    #[test]
    fn test_report_config_defaults() {
        let config = ReportConfig::default();

        assert_eq!(config.output_dir, "./reports");
        assert_eq!(config.prefix, "backtest");
        assert!(config.generate_png);
        assert!(!config.generate_svg);
        assert!(config.print_terminal);
        assert!(config.include.equity_curve);
        assert!(config.include.drawdown);
        assert!(config.include.metrics_table);
    }

    // Test 2: test_report_charts_all - all charts enabled
    #[test]
    fn test_report_charts_all() {
        let charts = ReportCharts::all();

        assert!(charts.equity_curve);
        assert!(charts.drawdown);
        assert!(charts.monthly_heatmap);
        assert!(charts.rolling_sharpe);
        assert!(charts.trade_markers);
        assert!(charts.metrics_table);
    }

    // Test 3: test_report_charts_essential - minimal set
    #[test]
    fn test_report_charts_essential() {
        let charts = ReportCharts::essential();

        assert!(charts.equity_curve);
        assert!(charts.drawdown);
        assert!(!charts.monthly_heatmap);
        assert!(!charts.rolling_sharpe);
        assert!(!charts.trade_markers);
        assert!(charts.metrics_table);
    }

    // Test 4: test_backtest_report_builder - builder pattern
    #[test]
    fn test_backtest_report_builder() {
        let metrics = BacktestMetrics::default();
        let benchmark = BacktestMetrics::default();

        let mut cs_result = CrossSectionalResult::default();
        cs_result.daily_returns = vec![0.01, 0.02, -0.01];

        let ohlcv = vec![OHLCV::new(20250102, 70000, 72000, 69000, 71000, 1000000)];

        let config = ReportConfig {
            output_dir: "./test_reports".into(),
            prefix: "test".into(),
            generate_png: false,
            generate_svg: false,
            print_terminal: false,
            include: ReportCharts::none(),
        };

        // Test builder chain
        let report = BacktestReport::new(&metrics)
            .with_cross_sectional(&cs_result)
            .with_ohlcv(&ohlcv)
            .with_benchmark(&benchmark)
            .with_config(config);

        // Verify builder state
        assert!(report.cross_sectional.is_some());
        assert!(report.ohlcv.is_some());
        assert!(report.benchmark_metrics.is_some());
        assert_eq!(report.config.output_dir, "./test_reports");
        assert_eq!(report.config.prefix, "test");
    }

    // Test 5: test_generate_report_creates_directory - output dir created
    #[test]
    fn test_generate_report_creates_directory() {
        let metrics = BacktestMetrics::default();
        let dir = tempdir().unwrap();
        let output_dir = dir.path().join("new_subdir");

        let config = ReportConfig {
            output_dir: output_dir.to_string_lossy().into(),
            prefix: "test".into(),
            generate_png: false,
            generate_svg: false,
            print_terminal: false,
            include: ReportCharts::none(),
        };

        let result = BacktestReport::new(&metrics).with_config(config).generate();

        assert!(result.is_ok());
        assert!(output_dir.exists());
    }

    // Test 6: test_generate_report_files - expected files created
    #[test]
    fn test_generate_report_files() {
        let metrics = BacktestMetrics::default();
        let mut cs_result = CrossSectionalResult::default();
        cs_result.daily_returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];

        let dir = tempdir().unwrap();

        let config = ReportConfig {
            output_dir: dir.path().to_string_lossy().into(),
            prefix: "test".into(),
            generate_png: true,
            generate_svg: false,
            print_terminal: false,
            include: ReportCharts {
                equity_curve: true,
                drawdown: true,
                monthly_heatmap: false, // Skip - needs more data
                rolling_sharpe: false,  // Skip - needs more data (252+ days)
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
            assert!(result.is_ok(), "Generate failed: {:?}", result);
            let report = result.unwrap();

            // Should have generated equity and drawdown charts
            assert_eq!(report.file_count(), 2);

            // Check files exist
            let equity_path = dir.path().join("test_equity.png");
            let drawdown_path = dir.path().join("test_drawdown.png");

            assert!(equity_path.exists(), "Equity chart not created");
            assert!(drawdown_path.exists(), "Drawdown chart not created");

            // Check file sizes are reasonable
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
            // Without PNG feature, should succeed but generate no files
            assert!(result.is_ok());
            let report = result.unwrap();
            assert_eq!(report.file_count(), 0);
        }
    }

    // Additional tests

    #[test]
    fn test_report_charts_none() {
        let charts = ReportCharts::none();

        assert!(!charts.equity_curve);
        assert!(!charts.drawdown);
        assert!(!charts.monthly_heatmap);
        assert!(!charts.rolling_sharpe);
        assert!(!charts.trade_markers);
        assert!(!charts.metrics_table);
    }

    #[test]
    fn test_generated_report_is_empty() {
        let report = GeneratedReport {
            output_dir: "./test".into(),
            files: vec![],
        };
        assert!(report.is_empty());
        assert_eq!(report.file_count(), 0);

        let report_with_files = GeneratedReport {
            output_dir: "./test".into(),
            files: vec!["file1.png".into(), "file2.png".into()],
        };
        assert!(!report_with_files.is_empty());
        assert_eq!(report_with_files.file_count(), 2);
    }

    #[test]
    fn test_report_without_cross_sectional() {
        let metrics = BacktestMetrics::default();
        let dir = tempdir().unwrap();

        let config = ReportConfig {
            output_dir: dir.path().to_string_lossy().into(),
            prefix: "test".into(),
            generate_png: true,
            generate_svg: false,
            print_terminal: false,
            include: ReportCharts::all(),
        };

        // Without cross_sectional, chart generation should be skipped
        let result = BacktestReport::new(&metrics).with_config(config).generate();

        assert!(result.is_ok());
        let report = result.unwrap();
        // No files generated (no cross_sectional data)
        assert_eq!(report.file_count(), 0);
    }
}
