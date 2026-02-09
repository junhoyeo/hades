//! Rolling Sharpe ratio visualization
//!
//! Line chart showing rolling risk-adjusted returns over time. The rolling Sharpe
//! ratio measures the average excess return per unit of volatility over a sliding window.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::charts::rolling_sharpe::{calculate_rolling_sharpe, RollingPoint, draw_rolling_sharpe_png};
//!
//! // Daily returns
//! let returns = vec![0.01, -0.005, 0.02, 0.003, -0.01, 0.015, ...];
//!
//! // Calculate rolling Sharpe with 20-day window
//! let rolling = calculate_rolling_sharpe(&returns, 20, 0.03)?;  // 3% annual risk-free rate
//!
//! // Convert to RollingPoint for charting (need dates)
//! let dates = vec![20250102, 20250103, 20250106, ...];
//! let points: Vec<RollingPoint> = dates.iter()
//!     .zip(rolling.iter())
//!     .filter_map(|(&date, &value)| value.map(|v| RollingPoint { date, value: v }))
//!     .collect();
//!
//! draw_rolling_sharpe_png(&points, None, "rolling_sharpe.png")?;
//! ```
//!
//! # NaN/Inf Handling Policy
//! NaN/Inf in input data is an error, not silently filtered.
//! All transforms return `VizError::InvalidData` if NaN/Inf detected.
//! This is the recommended approach for financial data where invalid
//! values indicate upstream calculation errors that must be fixed.

use crate::colors::*;
use crate::config::{ChartConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use crate::format::format_date_iso;
use crate::render::{axis_font, is_font_unavailable_error, label_font, title_font};
use plotters::prelude::*;

// ============================================================================
// Types
// ============================================================================

/// Rolling metric data point
///
/// Represents a single point in a rolling metrics time series,
/// such as rolling Sharpe ratio or rolling volatility.
///
/// # Example
///
/// ```
/// use krx_viz::charts::rolling_sharpe::RollingPoint;
///
/// let point = RollingPoint::new(20250102, 1.5);
/// assert_eq!(point.date, 20250102);
/// assert!((point.value - 1.5).abs() < 1e-10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollingPoint {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Metric value (e.g., Sharpe ratio, volatility)
    pub value: f64,
}

impl RollingPoint {
    /// Creates a new rolling point
    #[inline]
    pub fn new(date: i32, value: f64) -> Self {
        Self { date, value }
    }
}

// ============================================================================
// Calculation Functions
// ============================================================================

/// Calculates rolling Sharpe ratio with Option<f64> for date alignment
///
/// The rolling Sharpe ratio measures the average excess return per unit of
/// volatility over a sliding window. Results are annualized using sqrt(252).
///
/// # Arguments
/// * `returns` - Daily returns (must not contain NaN/Inf)
/// * `window` - Rolling window size (default: 252 for 1 year)
/// * `risk_free_rate` - Annual risk-free rate (default: 0.0)
///
/// # Returns
/// * `VizResult<Vec<Option<f64>>>` - Rolling Sharpe values with None padding for first (window-1) values
///   to maintain alignment with input dates
///
/// # Errors
/// * `VizError::InvalidData` - if returns contain NaN or Inf values
///
/// # Note
/// The output length equals input length. First (window-1) values are None.
/// This ensures that rolling[i] corresponds to returns[i].
///
/// # Example
///
/// ```
/// use krx_viz::charts::rolling_sharpe::calculate_rolling_sharpe;
///
/// let returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];
/// let result = calculate_rolling_sharpe(&returns, 3, 0.0).unwrap();
///
/// // First (window-1) = 2 values are None
/// assert!(result[0].is_none());
/// assert!(result[1].is_none());
///
/// // Remaining values have Sharpe calculations
/// assert!(result[2].is_some());
/// assert!(result[3].is_some());
/// assert!(result[4].is_some());
///
/// // Output length equals input length
/// assert_eq!(result.len(), returns.len());
/// ```
pub fn calculate_rolling_sharpe(
    returns: &[f64],
    window: usize,
    risk_free_rate: f64,
) -> VizResult<Vec<Option<f64>>> {
    // Validate: no NaN/Inf allowed
    if returns.iter().any(|&v| !v.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Returns contain NaN or Inf - fix upstream calculation".to_string(),
        });
    }

    // Handle edge case: window larger than data
    if returns.len() < window {
        return Ok(vec![None; returns.len()]);
    }

    // Handle edge case: window size 0
    if window == 0 {
        return Ok(vec![None; returns.len()]);
    }

    let daily_rf = risk_free_rate / 252.0;
    let annualization = (252.0_f64).sqrt();

    // Pad with None for first (window - 1) values
    let mut result: Vec<Option<f64>> = vec![None; window - 1];

    // Calculate rolling values
    let rolling: Vec<Option<f64>> = returns
        .windows(window)
        .map(|w| {
            let excess: Vec<f64> = w.iter().map(|&r| r - daily_rf).collect();
            let mean = excess.iter().sum::<f64>() / window as f64;
            let variance = excess.iter().map(|&r| (r - mean).powi(2)).sum::<f64>() / window as f64;
            let std = variance.sqrt();
            let sharpe = if std == 0.0 {
                0.0
            } else {
                (mean / std) * annualization
            };
            Some(sharpe)
        })
        .collect();

    result.extend(rolling);
    Ok(result)
}

/// Calculates rolling volatility (annualized)
///
/// Rolling volatility measures the standard deviation of returns over a sliding
/// window, annualized by multiplying by sqrt(252).
///
/// # Arguments
/// * `returns` - Daily returns (must not contain NaN/Inf)
/// * `window` - Rolling window size
///
/// # Returns
/// * `VizResult<Vec<f64>>` - Rolling volatility values (length = returns.len() - window + 1)
///
/// # Errors
/// * `VizError::InvalidData` - if returns contain NaN or Inf values
///
/// # Example
///
/// ```
/// use krx_viz::charts::rolling_sharpe::calculate_rolling_volatility;
///
/// let returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];
/// let result = calculate_rolling_volatility(&returns, 3).unwrap();
///
/// // Output length = input length - window + 1
/// assert_eq!(result.len(), 3);
///
/// // All values are positive (volatility is always non-negative)
/// assert!(result.iter().all(|&v| v >= 0.0));
/// ```
pub fn calculate_rolling_volatility(returns: &[f64], window: usize) -> VizResult<Vec<f64>> {
    // Validate: no NaN/Inf allowed
    if returns.iter().any(|&v| !v.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Returns contain NaN or Inf - fix upstream calculation".to_string(),
        });
    }

    // Handle edge case: window larger than data or zero
    if window == 0 || returns.len() < window {
        return Ok(vec![]);
    }

    let annualization = (252.0_f64).sqrt();

    let result = returns
        .windows(window)
        .map(|w| {
            let mean = w.iter().sum::<f64>() / window as f64;
            let variance = w.iter().map(|&r| (r - mean).powi(2)).sum::<f64>() / window as f64;
            variance.sqrt() * annualization
        })
        .collect();

    Ok(result)
}

// ============================================================================
// Validation
// ============================================================================

fn validate_data(data: &[RollingPoint]) -> VizResult<()> {
    if data.is_empty() {
        return Err(VizError::EmptyData);
    }

    if data.iter().any(|p| !p.value.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Rolling data contains NaN or Inf values".to_string(),
        });
    }

    Ok(())
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Renders rolling Sharpe ratio chart
///
/// Creates a line chart showing rolling Sharpe ratio over time. Supports
/// optional benchmark comparison and configurable styling.
///
/// # Arguments
/// * `data` - Slice of rolling Sharpe points for the strategy
/// * `benchmark` - Optional benchmark rolling Sharpe for comparison
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
///
/// # Returns
/// * `VizResult<()>` - Ok if successful
///
/// # Errors
/// * `VizError::EmptyData` - if data slice is empty
/// * `VizError::InvalidData` - if data contains NaN or Inf values
/// * `VizError::ConfigError` - if output format feature is not enabled
pub fn draw_rolling_sharpe(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<()> {
    validate_data(data)?;
    if let Some(bench) = benchmark {
        validate_data(bench)?;
    }

    // Calculate date range
    let (date_min, date_max) = data
        .iter()
        .map(|p| p.date)
        .fold((i32::MAX, i32::MIN), |(min, max), d| {
            (min.min(d), max.max(d))
        });

    // Calculate value range
    let mut value_min = data.iter().map(|p| p.value).fold(f64::INFINITY, f64::min);
    let mut value_max = data
        .iter()
        .map(|p| p.value)
        .fold(f64::NEG_INFINITY, f64::max);

    if let Some(bench) = benchmark {
        let bench_min = bench.iter().map(|p| p.value).fold(f64::INFINITY, f64::min);
        let bench_max = bench
            .iter()
            .map(|p| p.value)
            .fold(f64::NEG_INFINITY, f64::max);
        value_min = value_min.min(bench_min);
        value_max = value_max.max(bench_max);
    }

    // Add padding to value range
    let value_range = value_max - value_min;
    let padding = if value_range > 0.0 {
        value_range * 0.05
    } else {
        0.5 // Default padding when all values are same
    };
    value_min -= padding;
    value_max += padding;

    match config.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                draw_rolling_sharpe_bitmap(
                    data,
                    benchmark,
                    output_path,
                    config,
                    date_min,
                    date_max,
                    value_min,
                    value_max,
                )?;
            }
            #[cfg(not(feature = "png"))]
            {
                return Err(VizError::ConfigError {
                    message: "PNG format not enabled. Enable 'png' feature.".into(),
                });
            }
        }
        OutputFormat::Svg => {
            #[cfg(feature = "svg")]
            {
                draw_rolling_sharpe_svg_impl(
                    data,
                    benchmark,
                    output_path,
                    config,
                    date_min,
                    date_max,
                    value_min,
                    value_max,
                )?;
            }
            #[cfg(not(feature = "svg"))]
            {
                return Err(VizError::ConfigError {
                    message: "SVG format not enabled. Enable 'svg' feature.".into(),
                });
            }
        }
    }

    Ok(())
}

#[cfg(feature = "png")]
#[allow(clippy::too_many_arguments)]
fn draw_rolling_sharpe_bitmap(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()> {
    let root = BitMapBackend::new(output_path, (config.size.width, config.size.height))
        .into_drawing_area();

    root.fill(&config.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_rolling_sharpe_impl(
        &root, data, benchmark, config, date_min, date_max, value_min, value_max,
    ) {
        if !is_font_unavailable_error(&err) {
            return Err(err);
        }
    }

    root.present().map_err(|e| VizError::RenderError {
        message: format!("Failed to present chart: {}", e),
    })?;

    Ok(())
}

#[cfg(feature = "svg")]
#[allow(clippy::too_many_arguments)]
fn draw_rolling_sharpe_svg_impl(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()> {
    let root =
        SVGBackend::new(output_path, (config.size.width, config.size.height)).into_drawing_area();

    root.fill(&config.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_rolling_sharpe_impl(
        &root, data, benchmark, config, date_min, date_max, value_min, value_max,
    ) {
        if !is_font_unavailable_error(&err) {
            return Err(err);
        }
    }

    root.present().map_err(|e| VizError::RenderError {
        message: format!("Failed to present chart: {}", e),
    })?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_rolling_sharpe_impl<DB: DrawingBackend>(
    root: &DrawingArea<DB, plotters::coord::Shift>,
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()>
where
    DB::ErrorType: std::error::Error + Send + Sync + 'static,
{
    let title = config
        .title
        .clone()
        .unwrap_or_else(|| "롤링 샤프 비율 (Rolling Sharpe Ratio)".to_string());

    let mut chart = ChartBuilder::on(root)
        .margin(config.margin)
        .x_label_area_size(config.label_area_size)
        .y_label_area_size(config.label_area_size + 20)
        .caption(&title, title_font())
        .build_cartesian_2d(date_min..date_max, value_min..value_max)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to build chart: {}", e),
        })?;

    // Configure mesh
    if config.show_grid {
        chart
            .configure_mesh()
            .x_labels(10)
            .y_labels(8)
            .x_label_formatter(&|d| format_date_iso(*d))
            .y_label_formatter(&|v| format!("{:.2}", v))
            .axis_style(TEXT_DARK)
            .label_style(axis_font())
            .light_line_style(GRID_LIGHT)
            .bold_line_style(TEXT_DARK.mix(0.3))
            .draw()
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw mesh: {}", e),
            })?;
    }

    // Draw zero line for reference
    chart
        .draw_series(LineSeries::new(
            vec![(date_min, 0.0), (date_max, 0.0)],
            NEUTRAL_YELLOW.stroke_width(1),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw zero line: {}", e),
        })?;

    // Draw benchmark line if provided
    if let Some(bench) = benchmark {
        chart
            .draw_series(LineSeries::new(
                bench.iter().map(|p| (p.date, p.value)),
                BENCHMARK_BLUE.stroke_width(2),
            ))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw benchmark: {}", e),
            })?
            .label("벤치마크 (Benchmark)")
            .legend(|(x, y)| {
                PathElement::new(vec![(x, y), (x + 20, y)], BENCHMARK_BLUE.stroke_width(2))
            });
    }

    // Draw strategy line
    chart
        .draw_series(LineSeries::new(
            data.iter().map(|p| (p.date, p.value)),
            STRATEGY_ORANGE.stroke_width(2),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw strategy: {}", e),
        })?
        .label("전략 (Strategy)")
        .legend(|(x, y)| {
            PathElement::new(vec![(x, y), (x + 20, y)], STRATEGY_ORANGE.stroke_width(2))
        });

    // Draw legend
    if config.show_legend {
        chart
            .configure_series_labels()
            .position(SeriesLabelPosition::UpperRight)
            .background_style(BACKGROUND.filled())
            .border_style(GRID_LIGHT)
            .label_font(label_font())
            .margin(10)
            .draw()
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw legend: {}", e),
            })?;
    }

    Ok(())
}

/// Renders rolling Sharpe chart to PNG with default configuration
///
/// # Arguments
/// * `data` - Slice of rolling Sharpe points
/// * `benchmark` - Optional benchmark for comparison
/// * `output_path` - Path to save the PNG file
pub fn draw_rolling_sharpe_png(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
) -> VizResult<()> {
    let config = ChartConfig::default().with_title("롤링 샤프 비율 (Rolling Sharpe Ratio)");
    draw_rolling_sharpe(data, benchmark, output_path, &config)
}

/// Renders rolling Sharpe chart to SVG with default configuration
///
/// # Arguments
/// * `data` - Slice of rolling Sharpe points
/// * `benchmark` - Optional benchmark for comparison
/// * `output_path` - Path to save the SVG file
pub fn draw_rolling_sharpe_svg(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
) -> VizResult<()> {
    let config = ChartConfig::default()
        .with_title("롤링 샤프 비율 (Rolling Sharpe Ratio)")
        .with_format(OutputFormat::Svg);
    draw_rolling_sharpe(data, benchmark, output_path, &config)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    // Test 1: test_calculate_rolling_sharpe - correct calculation
    #[test]
    fn test_calculate_rolling_sharpe() {
        // Create simple returns: [0.01, 0.02, 0.01, 0.02, 0.01]
        let returns = vec![0.01, 0.02, 0.01, 0.02, 0.01];
        let result = calculate_rolling_sharpe(&returns, 3, 0.0).unwrap();

        // Output length should equal input length
        assert_eq!(result.len(), returns.len());

        // First (window-1) = 2 values should be None
        assert!(result[0].is_none());
        assert!(result[1].is_none());

        // Remaining values should be Some
        assert!(result[2].is_some());
        assert!(result[3].is_some());
        assert!(result[4].is_some());

        // Sharpe values should be positive for positive returns
        let sharpe_values: Vec<f64> = result.iter().filter_map(|&x| x).collect();
        assert!(sharpe_values.iter().all(|&v| v > 0.0));
    }

    // Test 2: test_rolling_sharpe_with_risk_free - risk-free rate adjustment
    #[test]
    fn test_rolling_sharpe_with_risk_free() {
        let returns = vec![0.001, 0.002, 0.001, 0.002, 0.001]; // ~25% annualized
        let rf = 0.03; // 3% annual risk-free rate

        let result_no_rf = calculate_rolling_sharpe(&returns, 3, 0.0).unwrap();
        let result_with_rf = calculate_rolling_sharpe(&returns, 3, rf).unwrap();

        // With risk-free rate, Sharpe should be lower
        let sharpe_no_rf: Vec<f64> = result_no_rf.iter().filter_map(|&x| x).collect();
        let sharpe_with_rf: Vec<f64> = result_with_rf.iter().filter_map(|&x| x).collect();

        // Compare non-None values
        for (a, b) in sharpe_no_rf.iter().zip(sharpe_with_rf.iter()) {
            assert!(
                a > b,
                "Sharpe with rf ({}) should be lower than without rf ({})",
                b,
                a
            );
        }
    }

    // Test 3: test_calculate_rolling_volatility - correct volatility
    #[test]
    fn test_calculate_rolling_volatility() {
        let returns = vec![0.01, -0.01, 0.02, -0.02, 0.01];
        let result = calculate_rolling_volatility(&returns, 3).unwrap();

        // Output length = input length - window + 1 = 5 - 3 + 1 = 3
        assert_eq!(result.len(), 3);

        // All volatility values should be non-negative
        assert!(result.iter().all(|&v| v >= 0.0));

        // Volatility should be positive for varying returns
        assert!(result.iter().all(|&v| v > 0.0));
    }

    // Test 4: test_draw_rolling_sharpe - renders without error
    #[test]
    fn test_draw_rolling_sharpe() {
        let data = vec![
            RollingPoint::new(20250102, 1.5),
            RollingPoint::new(20250103, 1.6),
            RollingPoint::new(20250106, 1.4),
            RollingPoint::new(20250107, 1.7),
            RollingPoint::new(20250108, 1.5),
        ];

        let dir = tempdir().unwrap();
        let path = dir.path().join("rolling_sharpe.png");

        let result = draw_rolling_sharpe_png(&data, None, path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
            let metadata = fs::metadata(&path).unwrap();
            assert!(metadata.len() > 1000, "PNG file seems too small");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
            if let Err(VizError::ConfigError { message }) = result {
                assert!(message.contains("PNG"));
            }
        }
    }

    // Additional tests for edge cases and validation

    #[test]
    fn test_rolling_sharpe_nan_rejection() {
        let returns = vec![0.01, f64::NAN, 0.02];
        let result = calculate_rolling_sharpe(&returns, 2, 0.0);

        assert!(result.is_err());
        if let Err(VizError::InvalidData { message }) = result {
            assert!(message.contains("NaN") || message.contains("Inf"));
        }
    }

    #[test]
    fn test_rolling_sharpe_inf_rejection() {
        let returns = vec![0.01, f64::INFINITY, 0.02];
        let result = calculate_rolling_sharpe(&returns, 2, 0.0);

        assert!(result.is_err());
        if let Err(VizError::InvalidData { message }) = result {
            assert!(message.contains("NaN") || message.contains("Inf"));
        }
    }

    #[test]
    fn test_rolling_volatility_nan_rejection() {
        let returns = vec![0.01, f64::NAN, 0.02];
        let result = calculate_rolling_volatility(&returns, 2);

        assert!(result.is_err());
        if let Err(VizError::InvalidData { message }) = result {
            assert!(message.contains("NaN") || message.contains("Inf"));
        }
    }

    #[test]
    fn test_rolling_sharpe_window_larger_than_data() {
        let returns = vec![0.01, 0.02];
        let result = calculate_rolling_sharpe(&returns, 10, 0.0).unwrap();

        // All values should be None since window > data length
        assert_eq!(result.len(), returns.len());
        assert!(result.iter().all(|x| x.is_none()));
    }

    #[test]
    fn test_rolling_volatility_window_larger_than_data() {
        let returns = vec![0.01, 0.02];
        let result = calculate_rolling_volatility(&returns, 10).unwrap();

        // Should return empty vector
        assert!(result.is_empty());
    }

    #[test]
    fn test_rolling_sharpe_empty_input() {
        let returns: Vec<f64> = vec![];
        let result = calculate_rolling_sharpe(&returns, 5, 0.0).unwrap();

        assert!(result.is_empty());
    }

    #[test]
    fn test_rolling_volatility_empty_input() {
        let returns: Vec<f64> = vec![];
        let result = calculate_rolling_volatility(&returns, 5).unwrap();

        assert!(result.is_empty());
    }

    #[test]
    fn test_rolling_sharpe_zero_std() {
        // All same returns = zero standard deviation
        let returns = vec![0.01, 0.01, 0.01, 0.01, 0.01];
        let result = calculate_rolling_sharpe(&returns, 3, 0.0).unwrap();

        // When std is zero, Sharpe should be 0.0
        let sharpe_values: Vec<f64> = result.iter().filter_map(|&x| x).collect();
        assert!(sharpe_values.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn test_draw_rolling_sharpe_empty_data() {
        let data: Vec<RollingPoint> = vec![];
        let dir = tempdir().unwrap();
        let path = dir.path().join("empty.png");

        let result = draw_rolling_sharpe_png(&data, None, path.to_str().unwrap());

        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    #[test]
    fn test_draw_rolling_sharpe_with_benchmark() {
        let data = vec![
            RollingPoint::new(20250102, 1.5),
            RollingPoint::new(20250103, 1.6),
            RollingPoint::new(20250106, 1.4),
        ];
        let benchmark = vec![
            RollingPoint::new(20250102, 1.2),
            RollingPoint::new(20250103, 1.3),
            RollingPoint::new(20250106, 1.1),
        ];

        let dir = tempdir().unwrap();
        let path = dir.path().join("rolling_sharpe_with_benchmark.png");

        let result = draw_rolling_sharpe_png(&data, Some(&benchmark), path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
        }
    }

    #[test]
    fn test_draw_rolling_sharpe_svg() {
        let data = vec![
            RollingPoint::new(20250102, 1.5),
            RollingPoint::new(20250103, 1.6),
            RollingPoint::new(20250106, 1.4),
        ];

        let dir = tempdir().unwrap();
        let path = dir.path().join("rolling_sharpe.svg");

        let result = draw_rolling_sharpe_svg(&data, None, path.to_str().unwrap());

        #[cfg(feature = "svg")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists());
            let content = fs::read_to_string(&path).unwrap();
            assert!(content.contains("<svg"), "Not a valid SVG file");
        }

        #[cfg(not(feature = "svg"))]
        {
            assert!(result.is_err());
            if let Err(VizError::ConfigError { message }) = result {
                assert!(message.contains("SVG"));
            }
        }
    }

    #[test]
    fn test_rolling_point_new() {
        let point = RollingPoint::new(20250102, 1.5);
        assert_eq!(point.date, 20250102);
        assert!((point.value - 1.5).abs() < 1e-10);
    }

    #[test]
    fn test_rolling_sharpe_window_zero() {
        let returns = vec![0.01, 0.02, 0.03];
        let result = calculate_rolling_sharpe(&returns, 0, 0.0).unwrap();

        // Window size 0 should return all None
        assert_eq!(result.len(), returns.len());
        assert!(result.iter().all(|x| x.is_none()));
    }

    #[test]
    fn test_rolling_volatility_window_zero() {
        let returns = vec![0.01, 0.02, 0.03];
        let result = calculate_rolling_volatility(&returns, 0).unwrap();

        // Window size 0 should return empty
        assert!(result.is_empty());
    }
}
