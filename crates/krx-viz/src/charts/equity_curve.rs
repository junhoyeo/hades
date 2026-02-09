//! Equity curve visualization
//!
//! Line chart showing portfolio value over time. Supports optional benchmark
//! comparison and Korean-localized axis labels.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::charts::equity_curve::{EquityPointNAV, draw_equity_curve_png};
//!
//! let data = vec![
//!     EquityPointNAV { date: 20250102, value: 1.0 },
//!     EquityPointNAV { date: 20250103, value: 1.05 },
//!     EquityPointNAV { date: 20250106, value: 1.03 },
//! ];
//!
//! draw_equity_curve_png(&data, None, "equity.png")?;
//! ```

use crate::colors::*;
use crate::config::{EquityCurveConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use crate::format::format_date_iso;
use crate::render::{axis_font, is_font_unavailable_error, label_font, title_font};
use plotters::prelude::*;

// ============================================================================
// Types
// ============================================================================

/// Normalized NAV equity point (1.0 = initial capital)
///
/// Use this type for internal calculations and chart rendering.
/// Charts accept EquityPointNAV exclusively - no mixed units.
///
/// # Example
///
/// ```
/// use krx_viz::charts::equity_curve::EquityPointNAV;
///
/// let point = EquityPointNAV::new(20250102, 1.05);
/// assert_eq!(point.date, 20250102);
/// assert!((point.value - 1.05).abs() < 1e-10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquityPointNAV {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Normalized portfolio NAV (1.0 = initial capital)
    pub value: f64,
}

impl EquityPointNAV {
    /// Creates a new equity point
    #[inline]
    pub fn new(date: i32, value: f64) -> Self {
        Self { date, value }
    }

    /// Returns the return percentage from initial capital
    ///
    /// # Example
    ///
    /// ```
    /// use krx_viz::charts::equity_curve::EquityPointNAV;
    ///
    /// let point = EquityPointNAV::new(20250102, 1.15);
    /// assert!((point.return_pct() - 15.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn return_pct(&self) -> f64 {
        (self.value - 1.0) * 100.0
    }
}

/// Absolute KRW equity point
///
/// Use this type for display purposes when absolute values are needed.
/// Convert from NAV using `nav_to_krw()`.
///
/// # Example
///
/// ```
/// use krx_viz::charts::equity_curve::EquityPointKRW;
///
/// let point = EquityPointKRW::new(20250102, 105_000_000);
/// assert_eq!(point.date, 20250102);
/// assert_eq!(point.value, 105_000_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquityPointKRW {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Portfolio value in KRW (absolute)
    pub value: i64,
}

impl EquityPointKRW {
    /// Creates a new KRW equity point
    #[inline]
    pub fn new(date: i32, value: i64) -> Self {
        Self { date, value }
    }
}

// ============================================================================
// Conversion Functions
// ============================================================================

/// Converts NAV points to KRW points
///
/// # Arguments
/// * `points` - Normalized NAV points (1.0 = initial capital)
/// * `initial_capital` - Initial capital in KRW
///
/// # Returns
/// * `Vec<EquityPointKRW>` - Absolute KRW values
///
/// # Example
///
/// ```
/// use krx_viz::charts::equity_curve::{EquityPointNAV, nav_to_krw};
///
/// let nav_points = vec![
///     EquityPointNAV::new(20250102, 1.0),
///     EquityPointNAV::new(20250103, 1.10),
/// ];
/// let krw_points = nav_to_krw(&nav_points, 100_000_000);
///
/// assert_eq!(krw_points[0].value, 100_000_000);
/// assert_eq!(krw_points[1].value, 110_000_000);
/// ```
pub fn nav_to_krw(points: &[EquityPointNAV], initial_capital: i64) -> Vec<EquityPointKRW> {
    points
        .iter()
        .map(|p| EquityPointKRW {
            date: p.date,
            value: (p.value * initial_capital as f64).round() as i64,
        })
        .collect()
}

/// Converts KRW points to NAV points (reverse conversion)
///
/// # Arguments
/// * `points` - Absolute KRW equity points
/// * `initial_capital` - Initial capital in KRW
///
/// # Returns
/// * `Vec<EquityPointNAV>` - Normalized NAV values
pub fn krw_to_nav(points: &[EquityPointKRW], initial_capital: i64) -> Vec<EquityPointNAV> {
    if initial_capital == 0 {
        return points
            .iter()
            .map(|p| EquityPointNAV::new(p.date, 0.0))
            .collect();
    }
    points
        .iter()
        .map(|p| EquityPointNAV {
            date: p.date,
            value: p.value as f64 / initial_capital as f64,
        })
        .collect()
}

// ============================================================================
// Validation
// ============================================================================

fn validate_data(data: &[EquityPointNAV]) -> VizResult<()> {
    if data.is_empty() {
        return Err(VizError::EmptyData);
    }

    if data.iter().any(|p| !p.value.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Equity curve contains NaN or Inf values".to_string(),
        });
    }

    Ok(())
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Renders an equity curve chart (accepts NAV only)
///
/// Creates a line chart showing portfolio NAV over time. The Y-axis displays
/// percentage return from initial capital (NAV-based).
///
/// # Arguments
/// * `data` - Slice of NAV equity points (normalized, 1.0 = initial)
/// * `benchmark` - Optional benchmark equity for comparison (also NAV)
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
///
/// # Note
/// Y-axis shows percentage gain/loss from initial (NAV-based).
/// For KRW axis labels, convert to KRW first and use `nav_to_krw()`.
pub fn draw_equity_curve(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
    config: &EquityCurveConfig,
) -> VizResult<()> {
    validate_data(data)?;
    if let Some(bench) = benchmark {
        validate_data(bench)?;
    }

    let (date_min, date_max) = data
        .iter()
        .map(|p| p.date)
        .fold((i32::MAX, i32::MIN), |(min, max), d| {
            (min.min(d), max.max(d))
        });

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

    let value_range = value_max - value_min;
    let padding = if value_range > 0.0 {
        value_range * 0.05
    } else {
        0.1
    };
    value_min -= padding;
    value_max += padding;

    match config.base.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                draw_equity_curve_bitmap(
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
                draw_equity_curve_svg_impl(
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
fn draw_equity_curve_bitmap(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
    config: &EquityCurveConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()> {
    let root = BitMapBackend::new(
        output_path,
        (config.base.size.width, config.base.size.height),
    )
    .into_drawing_area();

    root.fill(&config.base.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_equity_curve_impl(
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
fn draw_equity_curve_svg_impl(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
    config: &EquityCurveConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()> {
    let root = SVGBackend::new(
        output_path,
        (config.base.size.width, config.base.size.height),
    )
    .into_drawing_area();

    root.fill(&config.base.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_equity_curve_impl(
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
fn draw_equity_curve_impl<DB: DrawingBackend>(
    root: &DrawingArea<DB, plotters::coord::Shift>,
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    config: &EquityCurveConfig,
    date_min: i32,
    date_max: i32,
    value_min: f64,
    value_max: f64,
) -> VizResult<()>
where
    DB::ErrorType: std::error::Error + Send + Sync + 'static,
{
    let title = config
        .base
        .title
        .clone()
        .unwrap_or_else(|| "수익률 곡선 (Equity Curve)".to_string());

    let mut chart = ChartBuilder::on(root)
        .margin(config.base.margin)
        .x_label_area_size(config.base.label_area_size)
        .y_label_area_size(config.base.label_area_size + 20)
        .caption(&title, title_font())
        .build_cartesian_2d(date_min..date_max, value_min..value_max)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to build chart: {}", e),
        })?;

    if config.base.show_grid {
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

    if config.show_benchmark {
        if let Some(bench) = benchmark {
            chart
                .draw_series(LineSeries::new(
                    bench.iter().map(|p| (p.date, p.value)),
                    config.benchmark_color.stroke_width(config.line_width),
                ))
                .map_err(|e| VizError::RenderError {
                    message: format!("Failed to draw benchmark: {}", e),
                })?
                .label("벤치마크 (Benchmark)")
                .legend(|(x, y)| {
                    PathElement::new(
                        vec![(x, y), (x + 20, y)],
                        config.benchmark_color.stroke_width(2),
                    )
                });
        }
    }

    chart
        .draw_series(LineSeries::new(
            data.iter().map(|p| (p.date, p.value)),
            config.strategy_color.stroke_width(config.line_width),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw strategy: {}", e),
        })?
        .label("전략 (Strategy)")
        .legend(|(x, y)| {
            PathElement::new(
                vec![(x, y), (x + 20, y)],
                config.strategy_color.stroke_width(2),
            )
        });

    if config.base.show_legend {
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

/// Renders equity curve to PNG with default configuration
///
/// # Arguments
/// * `data` - Slice of NAV equity points
/// * `benchmark` - Optional benchmark for comparison
/// * `output_path` - Path to save the PNG file
///
/// # Example
///
/// ```rust,ignore
/// let data = vec![
///     EquityPointNAV::new(20250102, 1.0),
///     EquityPointNAV::new(20250103, 1.05),
/// ];
/// draw_equity_curve_png(&data, None, "equity.png")?;
/// ```
pub fn draw_equity_curve_png(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
) -> VizResult<()> {
    draw_equity_curve(data, benchmark, output_path, &EquityCurveConfig::default())
}

/// Renders equity curve to SVG with default configuration
///
/// # Arguments
/// * `data` - Slice of NAV equity points
/// * `benchmark` - Optional benchmark for comparison
/// * `output_path` - Path to save the SVG file
pub fn draw_equity_curve_svg(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
) -> VizResult<()> {
    let mut config = EquityCurveConfig::default();
    config.base.format = OutputFormat::Svg;
    draw_equity_curve(data, benchmark, output_path, &config)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn sample_data() -> Vec<EquityPointNAV> {
        vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 1.02),
            EquityPointNAV::new(20250106, 1.05),
            EquityPointNAV::new(20250107, 1.03),
            EquityPointNAV::new(20250108, 1.08),
            EquityPointNAV::new(20250109, 1.10),
            EquityPointNAV::new(20250110, 1.07),
        ]
    }

    fn sample_benchmark() -> Vec<EquityPointNAV> {
        vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 1.01),
            EquityPointNAV::new(20250106, 1.02),
            EquityPointNAV::new(20250107, 1.01),
            EquityPointNAV::new(20250108, 1.03),
            EquityPointNAV::new(20250109, 1.04),
            EquityPointNAV::new(20250110, 1.05),
        ]
    }

    #[test]
    fn test_draw_equity_curve_basic() {
        let data = sample_data();
        let dir = tempdir().unwrap();
        let path = dir.path().join("equity.png");

        let result = draw_equity_curve_png(&data, None, path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
            if let Err(VizError::ConfigError { message }) = result {
                assert!(message.contains("PNG"));
            }
        }
    }

    #[test]
    fn test_draw_equity_curve_with_benchmark() {
        let data = sample_data();
        let benchmark = sample_benchmark();
        let dir = tempdir().unwrap();
        let path = dir.path().join("equity_with_benchmark.png");

        let result = draw_equity_curve_png(&data, Some(&benchmark), path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
            let metadata = fs::metadata(&path).unwrap();
            assert!(metadata.len() > 0, "File is empty");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
        }
    }

    #[test]
    fn test_draw_equity_curve_empty_data() {
        let data: Vec<EquityPointNAV> = vec![];
        let dir = tempdir().unwrap();
        let path = dir.path().join("empty.png");

        let result = draw_equity_curve_png(&data, None, path.to_str().unwrap());

        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    #[test]
    fn test_draw_equity_curve_single_point() {
        let data = vec![EquityPointNAV::new(20250102, 1.0)];
        let dir = tempdir().unwrap();
        let path = dir.path().join("single.png");

        let result = draw_equity_curve_png(&data, None, path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
        }
    }

    #[test]
    fn test_equity_curve_png_output() {
        let data = sample_data();
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.png");

        #[cfg(feature = "png")]
        {
            let result = draw_equity_curve_png(&data, None, path.to_str().unwrap());
            assert!(result.is_ok());
            assert!(path.exists());
            let metadata = fs::metadata(&path).unwrap();
            assert!(metadata.len() > 1000, "PNG file seems too small");
        }
    }

    #[test]
    fn test_equity_curve_svg_output() {
        let data = sample_data();
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.svg");

        let result = draw_equity_curve_svg(&data, None, path.to_str().unwrap());

        #[cfg(feature = "svg")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists());
            let content = fs::read_to_string(&path).unwrap();
            assert!(content.contains("<svg"), "Not a valid SVG file");
            assert!(content.contains("path"), "SVG should contain path elements");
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
    fn test_equity_point_nav_new() {
        let point = EquityPointNAV::new(20250102, 1.15);
        assert_eq!(point.date, 20250102);
        assert!((point.value - 1.15).abs() < 1e-10);
    }

    #[test]
    fn test_equity_point_nav_return_pct() {
        let point = EquityPointNAV::new(20250102, 1.15);
        assert!((point.return_pct() - 15.0).abs() < 1e-10);

        let loss = EquityPointNAV::new(20250102, 0.85);
        assert!((loss.return_pct() - (-15.0)).abs() < 1e-10);
    }

    #[test]
    fn test_equity_point_krw_new() {
        let point = EquityPointKRW::new(20250102, 105_000_000);
        assert_eq!(point.date, 20250102);
        assert_eq!(point.value, 105_000_000);
    }

    #[test]
    fn test_nav_to_krw() {
        let nav_points = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 1.10),
            EquityPointNAV::new(20250106, 0.95),
        ];
        let initial_capital = 100_000_000;

        let krw_points = nav_to_krw(&nav_points, initial_capital);

        assert_eq!(krw_points.len(), 3);
        assert_eq!(krw_points[0].value, 100_000_000);
        assert_eq!(krw_points[1].value, 110_000_000);
        assert_eq!(krw_points[2].value, 95_000_000);
    }

    #[test]
    fn test_krw_to_nav() {
        let krw_points = vec![
            EquityPointKRW::new(20250102, 100_000_000),
            EquityPointKRW::new(20250103, 110_000_000),
        ];
        let initial_capital = 100_000_000;

        let nav_points = krw_to_nav(&krw_points, initial_capital);

        assert_eq!(nav_points.len(), 2);
        assert!((nav_points[0].value - 1.0).abs() < 1e-10);
        assert!((nav_points[1].value - 1.1).abs() < 1e-10);
    }

    #[test]
    fn test_krw_to_nav_zero_initial() {
        let krw_points = vec![EquityPointKRW::new(20250102, 100_000_000)];
        let nav_points = krw_to_nav(&krw_points, 0);

        assert_eq!(nav_points.len(), 1);
        assert!((nav_points[0].value - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_validate_data_nan() {
        let data = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, f64::NAN),
        ];

        let result = validate_data(&data);
        assert!(result.is_err());
        if let Err(VizError::InvalidData { message }) = result {
            assert!(message.contains("NaN") || message.contains("Inf"));
        }
    }

    #[test]
    fn test_validate_data_inf() {
        let data = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, f64::INFINITY),
        ];

        let result = validate_data(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_draw_equity_curve_with_custom_config() {
        let data = sample_data();
        let dir = tempdir().unwrap();
        let path = dir.path().join("custom.png");

        let mut config = EquityCurveConfig::default();
        config.base.title = Some("Custom Title".to_string());
        config.base.show_grid = false;
        config.base.show_legend = false;
        config.line_width = 3;

        let result = draw_equity_curve(&data, None, path.to_str().unwrap(), &config);

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
        }
    }
}
