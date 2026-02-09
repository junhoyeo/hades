//! Drawdown visualization
//!
//! Area chart showing portfolio drawdown over time. Drawdowns are displayed
//! as negative percentages from the peak NAV, with the maximum drawdown
//! point highlighted.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::charts::equity_curve::EquityPointNAV;
//! use krx_viz::charts::drawdown::{calculate_drawdowns, draw_drawdown_png};
//!
//! let equity = vec![
//!     EquityPointNAV::new(20250102, 1.0),
//!     EquityPointNAV::new(20250103, 1.05),
//!     EquityPointNAV::new(20250106, 1.02),  // drawdown from peak
//! ];
//!
//! let drawdowns = calculate_drawdowns(&equity)?;
//! draw_drawdown_png(&drawdowns, "drawdown.png")?;
//! ```

use crate::charts::equity_curve::EquityPointNAV;
use crate::colors::*;
use crate::config::{DrawdownConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use crate::format::format_date_iso;
use crate::render::{axis_font, is_font_unavailable_error, label_font, title_font};
use plotters::prelude::*;

// ============================================================================
// Types
// ============================================================================

/// Drawdown point representing percentage decline from peak
///
/// Drawdown values are always non-positive (0.0 = at peak, -0.15 = 15% down from peak).
///
/// # Example
///
/// ```
/// use krx_viz::charts::drawdown::DrawdownPoint;
///
/// let point = DrawdownPoint::new(20250102, -0.15);
/// assert_eq!(point.date, 20250102);
/// assert!((point.drawdown - (-0.15)).abs() < 1e-10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawdownPoint {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Drawdown as decimal (e.g., -0.15 = 15% drawdown)
    /// Always <= 0.0 (0.0 means at peak)
    pub drawdown: f64,
}

impl DrawdownPoint {
    /// Creates a new drawdown point
    #[inline]
    pub fn new(date: i32, drawdown: f64) -> Self {
        Self { date, drawdown }
    }

    /// Returns the drawdown as a percentage
    ///
    /// # Example
    ///
    /// ```
    /// use krx_viz::charts::drawdown::DrawdownPoint;
    ///
    /// let point = DrawdownPoint::new(20250102, -0.15);
    /// assert!((point.drawdown_pct() - (-15.0)).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn drawdown_pct(&self) -> f64 {
        self.drawdown * 100.0
    }
}

// ============================================================================
// Calculation Functions
// ============================================================================

/// Calculates drawdown series from equity curve
///
/// Drawdown is defined as the percentage decline from the running maximum (peak).
/// At each point, drawdown = (current_value - peak) / peak.
///
/// # Arguments
/// * `equity` - Slice of NAV equity points (normalized, 1.0 = initial)
///
/// # Returns
/// * `VizResult<Vec<DrawdownPoint>>` - Drawdown series
///
/// # Errors
/// * `VizError::EmptyData` - if equity slice is empty
/// * `VizError::InvalidData` - if equity contains NaN or Inf values
///
/// # Example
///
/// ```
/// use krx_viz::charts::equity_curve::EquityPointNAV;
/// use krx_viz::charts::drawdown::calculate_drawdowns;
///
/// let equity = vec![
///     EquityPointNAV::new(20250102, 1.0),
///     EquityPointNAV::new(20250103, 1.10),  // peak
///     EquityPointNAV::new(20250106, 1.05),  // -4.55% drawdown
/// ];
///
/// let drawdowns = calculate_drawdowns(&equity).unwrap();
/// assert_eq!(drawdowns.len(), 3);
/// assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);  // at initial
/// assert!((drawdowns[1].drawdown - 0.0).abs() < 1e-10);  // new peak
/// assert!(drawdowns[2].drawdown < 0.0);                  // in drawdown
/// ```
pub fn calculate_drawdowns(equity: &[EquityPointNAV]) -> VizResult<Vec<DrawdownPoint>> {
    if equity.is_empty() {
        return Err(VizError::EmptyData);
    }

    // Check for invalid values
    if equity
        .iter()
        .any(|p| !p.value.is_finite() || p.value <= 0.0)
    {
        return Err(VizError::InvalidData {
            message: "Equity curve contains NaN, Inf, or non-positive values".to_string(),
        });
    }

    let mut peak = f64::NEG_INFINITY;
    let mut drawdowns = Vec::with_capacity(equity.len());

    for point in equity {
        peak = peak.max(point.value);
        let drawdown = (point.value - peak) / peak;
        drawdowns.push(DrawdownPoint::new(point.date, drawdown));
    }

    Ok(drawdowns)
}

/// Finds the maximum drawdown point (most negative)
///
/// # Arguments
/// * `drawdowns` - Slice of drawdown points
///
/// # Returns
/// * `Option<(usize, &DrawdownPoint)>` - Index and reference to max drawdown point
pub fn find_max_drawdown(drawdowns: &[DrawdownPoint]) -> Option<(usize, &DrawdownPoint)> {
    drawdowns.iter().enumerate().min_by(|(_, a), (_, b)| {
        a.drawdown
            .partial_cmp(&b.drawdown)
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

// ============================================================================
// Validation
// ============================================================================

fn validate_data(data: &[DrawdownPoint]) -> VizResult<()> {
    if data.is_empty() {
        return Err(VizError::EmptyData);
    }

    if data.iter().any(|p| !p.drawdown.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Drawdown data contains NaN or Inf values".to_string(),
        });
    }

    Ok(())
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Renders a drawdown chart with area fill
///
/// Creates an area chart showing drawdowns as negative percentages from peak.
/// The maximum drawdown point is highlighted with a marker and annotation.
///
/// # Arguments
/// * `data` - Slice of drawdown points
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
pub fn draw_drawdown(
    data: &[DrawdownPoint],
    output_path: &str,
    config: &DrawdownConfig,
) -> VizResult<()> {
    validate_data(data)?;

    let (date_min, date_max) = data
        .iter()
        .map(|p| p.date)
        .fold((i32::MAX, i32::MIN), |(min, max), d| {
            (min.min(d), max.max(d))
        });

    // Drawdowns are negative, so min is the worst drawdown
    let dd_min = data
        .iter()
        .map(|p| p.drawdown)
        .fold(f64::INFINITY, f64::min);
    let dd_max = 0.0_f64; // Peak is always 0

    // Add padding
    let padding = (dd_max - dd_min).abs() * 0.05;
    let y_min = dd_min - padding;
    let y_max = dd_max + padding;

    match config.base.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                draw_drawdown_bitmap(data, output_path, config, date_min, date_max, y_min, y_max)?;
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
                draw_drawdown_svg_impl(
                    data,
                    output_path,
                    config,
                    date_min,
                    date_max,
                    y_min,
                    y_max,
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
fn draw_drawdown_bitmap(
    data: &[DrawdownPoint],
    output_path: &str,
    config: &DrawdownConfig,
    date_min: i32,
    date_max: i32,
    y_min: f64,
    y_max: f64,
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

    if let Err(err) = draw_drawdown_impl(&root, data, config, date_min, date_max, y_min, y_max) {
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
fn draw_drawdown_svg_impl(
    data: &[DrawdownPoint],
    output_path: &str,
    config: &DrawdownConfig,
    date_min: i32,
    date_max: i32,
    y_min: f64,
    y_max: f64,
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

    if let Err(err) = draw_drawdown_impl(&root, data, config, date_min, date_max, y_min, y_max) {
        if !is_font_unavailable_error(&err) {
            return Err(err);
        }
    }

    root.present().map_err(|e| VizError::RenderError {
        message: format!("Failed to present chart: {}", e),
    })?;

    Ok(())
}

fn draw_drawdown_impl<DB: DrawingBackend>(
    root: &DrawingArea<DB, plotters::coord::Shift>,
    data: &[DrawdownPoint],
    config: &DrawdownConfig,
    date_min: i32,
    date_max: i32,
    y_min: f64,
    y_max: f64,
) -> VizResult<()>
where
    DB::ErrorType: std::error::Error + Send + Sync + 'static,
{
    let title = config
        .base
        .title
        .clone()
        .unwrap_or_else(|| "낙폭 (Drawdown)".to_string());

    let mut chart = ChartBuilder::on(root)
        .margin(config.base.margin)
        .x_label_area_size(config.base.label_area_size)
        .y_label_area_size(config.base.label_area_size + 20)
        .caption(&title, title_font())
        .build_cartesian_2d(date_min..date_max, y_min..y_max)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to build chart: {}", e),
        })?;

    // Configure mesh with percentage Y-axis
    if config.base.show_grid {
        chart
            .configure_mesh()
            .x_labels(10)
            .y_labels(8)
            .x_label_formatter(&|d| format_date_iso(*d))
            .y_label_formatter(&|v| format!("{:.1}%", v * 100.0))
            .axis_style(TEXT_DARK)
            .label_style(axis_font())
            .light_line_style(GRID_LIGHT)
            .bold_line_style(TEXT_DARK.mix(0.3))
            .draw()
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw mesh: {}", e),
            })?;
    }

    // Draw zero line (peak reference)
    chart
        .draw_series(LineSeries::new(
            vec![(date_min, 0.0), (date_max, 0.0)],
            NEUTRAL_YELLOW.stroke_width(1),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw zero line: {}", e),
        })?;

    let fill_color = config.fill_color;
    let fill_alpha = config.fill_alpha;
    chart
        .draw_series(AreaSeries::new(
            data.iter().map(|p| (p.date, p.drawdown)),
            0.0,
            fill_color.mix(fill_alpha).filled(),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw area fill: {}", e),
        })?
        .label("낙폭 (Drawdown)")
        .legend(move |(x, y)| {
            Rectangle::new(
                [(x, y - 5), (x + 20, y + 5)],
                fill_color.mix(fill_alpha).filled(),
            )
        });

    // Draw line on top of area
    chart
        .draw_series(LineSeries::new(
            data.iter().map(|p| (p.date, p.drawdown)),
            config.line_color.stroke_width(2),
        ))
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw drawdown line: {}", e),
        })?;

    // Find and highlight maximum drawdown
    if let Some((_, max_dd)) = find_max_drawdown(data) {
        // Draw marker at max drawdown point
        chart
            .draw_series(std::iter::once(Circle::new(
                (max_dd.date, max_dd.drawdown),
                6,
                LOSS_RED.filled(),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw max drawdown marker: {}", e),
            })?;

        // Draw annotation
        let annotation = format!(
            "최대 낙폭: {:.1}%\n{}",
            max_dd.drawdown_pct(),
            format_date_iso(max_dd.date)
        );

        chart
            .draw_series(std::iter::once(Text::new(
                annotation,
                (max_dd.date, max_dd.drawdown - 0.02),
                label_font(),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw annotation: {}", e),
            })?;
    }

    // Draw legend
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

/// Renders drawdown chart to PNG with default configuration
///
/// # Arguments
/// * `data` - Slice of drawdown points
/// * `output_path` - Path to save the PNG file
///
/// # Example
///
/// ```rust,ignore
/// let drawdowns = vec![
///     DrawdownPoint::new(20250102, 0.0),
///     DrawdownPoint::new(20250103, -0.05),
/// ];
/// draw_drawdown_png(&drawdowns, "drawdown.png")?;
/// ```
pub fn draw_drawdown_png(data: &[DrawdownPoint], output_path: &str) -> VizResult<()> {
    draw_drawdown(data, output_path, &DrawdownConfig::default())
}

/// Renders drawdown chart to SVG with default configuration
///
/// # Arguments
/// * `data` - Slice of drawdown points
/// * `output_path` - Path to save the SVG file
pub fn draw_drawdown_svg(data: &[DrawdownPoint], output_path: &str) -> VizResult<()> {
    let mut config = DrawdownConfig::default();
    config.base.format = OutputFormat::Svg;
    draw_drawdown(data, output_path, &config)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn sample_equity() -> Vec<EquityPointNAV> {
        vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 1.10), // peak
            EquityPointNAV::new(20250106, 1.05), // -4.55% from peak
            EquityPointNAV::new(20250107, 1.00), // -9.09% from peak
            EquityPointNAV::new(20250108, 1.15), // new peak
            EquityPointNAV::new(20250109, 1.10), // -4.35% from new peak
        ]
    }

    fn sample_drawdowns() -> Vec<DrawdownPoint> {
        vec![
            DrawdownPoint::new(20250102, 0.0),
            DrawdownPoint::new(20250103, 0.0),
            DrawdownPoint::new(20250106, -0.0455),
            DrawdownPoint::new(20250107, -0.0909),
            DrawdownPoint::new(20250108, 0.0),
            DrawdownPoint::new(20250109, -0.0435),
        ]
    }

    // Test 1: calculate_drawdowns basic functionality
    #[test]
    fn test_calculate_drawdowns_basic() {
        let equity = sample_equity();
        let drawdowns = calculate_drawdowns(&equity).unwrap();

        assert_eq!(drawdowns.len(), equity.len());

        // First point: no prior peak, so drawdown = 0
        assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);

        // Second point: new peak, drawdown = 0
        assert!((drawdowns[1].drawdown - 0.0).abs() < 1e-10);

        // Third point: 1.05 vs peak 1.10 = -4.545%
        assert!(drawdowns[2].drawdown < 0.0);
        let expected_dd2 = (1.05 - 1.10) / 1.10;
        assert!((drawdowns[2].drawdown - expected_dd2).abs() < 1e-6);

        // Fourth point: 1.00 vs peak 1.10 = -9.09%
        let expected_dd3 = (1.00 - 1.10) / 1.10;
        assert!((drawdowns[3].drawdown - expected_dd3).abs() < 1e-6);

        // Fifth point: new peak at 1.15, drawdown = 0
        assert!((drawdowns[4].drawdown - 0.0).abs() < 1e-10);

        // Sixth point: 1.10 vs new peak 1.15 = -4.35%
        let expected_dd5 = (1.10 - 1.15) / 1.15;
        assert!((drawdowns[5].drawdown - expected_dd5).abs() < 1e-6);
    }

    // Test 2: calculate_drawdowns empty input
    #[test]
    fn test_calculate_drawdowns_empty_input() {
        let equity: Vec<EquityPointNAV> = vec![];
        let result = calculate_drawdowns(&equity);

        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    // Test 3: calculate_drawdowns with invalid values
    #[test]
    fn test_calculate_drawdowns_invalid_values() {
        // NaN value
        let equity_nan = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, f64::NAN),
        ];
        let result = calculate_drawdowns(&equity_nan);
        assert!(result.is_err());

        // Infinity value
        let equity_inf = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, f64::INFINITY),
        ];
        let result = calculate_drawdowns(&equity_inf);
        assert!(result.is_err());

        // Zero value (would cause division issues in further calculations)
        let equity_zero = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 0.0),
        ];
        let result = calculate_drawdowns(&equity_zero);
        assert!(result.is_err());

        // Negative value
        let equity_neg = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, -0.5),
        ];
        let result = calculate_drawdowns(&equity_neg);
        assert!(result.is_err());
    }

    // Test 4: draw_drawdown basic PNG output
    #[test]
    fn test_draw_drawdown_basic() {
        let drawdowns = sample_drawdowns();
        let dir = tempdir().unwrap();
        let path = dir.path().join("drawdown.png");

        let result = draw_drawdown_png(&drawdowns, path.to_str().unwrap());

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

    // Test 5: draw_drawdown SVG output
    #[test]
    fn test_draw_drawdown_svg() {
        let drawdowns = sample_drawdowns();
        let dir = tempdir().unwrap();
        let path = dir.path().join("drawdown.svg");

        let result = draw_drawdown_svg(&drawdowns, path.to_str().unwrap());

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

    // Test 6: draw_drawdown empty data
    #[test]
    fn test_draw_drawdown_empty_data() {
        let drawdowns: Vec<DrawdownPoint> = vec![];
        let dir = tempdir().unwrap();
        let path = dir.path().join("empty.png");

        let result = draw_drawdown_png(&drawdowns, path.to_str().unwrap());

        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    // Test 7: find_max_drawdown
    #[test]
    fn test_find_max_drawdown() {
        let drawdowns = sample_drawdowns();
        let max = find_max_drawdown(&drawdowns);

        assert!(max.is_some());
        let (idx, point) = max.unwrap();

        // Index 3 has the most negative drawdown (-9.09%)
        assert_eq!(idx, 3);
        assert!(point.drawdown < -0.08);
        assert_eq!(point.date, 20250107);
    }

    // Test 8: find_max_drawdown empty
    #[test]
    fn test_find_max_drawdown_empty() {
        let drawdowns: Vec<DrawdownPoint> = vec![];
        let max = find_max_drawdown(&drawdowns);
        assert!(max.is_none());
    }

    // Test 9: DrawdownPoint methods
    #[test]
    fn test_drawdown_point_methods() {
        let point = DrawdownPoint::new(20250102, -0.15);

        assert_eq!(point.date, 20250102);
        assert!((point.drawdown - (-0.15)).abs() < 1e-10);
        assert!((point.drawdown_pct() - (-15.0)).abs() < 1e-10);

        // Zero drawdown (at peak)
        let peak = DrawdownPoint::new(20250103, 0.0);
        assert!((peak.drawdown_pct() - 0.0).abs() < 1e-10);
    }

    // Test 10: draw_drawdown with custom config
    #[test]
    fn test_draw_drawdown_custom_config() {
        let drawdowns = sample_drawdowns();
        let dir = tempdir().unwrap();
        let path = dir.path().join("custom.png");

        let mut config = DrawdownConfig::default();
        config.base.title = Some("Custom Drawdown".to_string());
        config.base.show_grid = false;
        config.base.show_legend = false;
        config.fill_alpha = 0.3;

        let result = draw_drawdown(&drawdowns, path.to_str().unwrap(), &config);

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
        }
    }

    // Test 11: calculate_drawdowns single point
    #[test]
    fn test_calculate_drawdowns_single_point() {
        let equity = vec![EquityPointNAV::new(20250102, 1.0)];
        let drawdowns = calculate_drawdowns(&equity).unwrap();

        assert_eq!(drawdowns.len(), 1);
        assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
    }

    // Test 12: calculate_drawdowns all peaks (monotonic increase)
    #[test]
    fn test_calculate_drawdowns_all_peaks() {
        let equity = vec![
            EquityPointNAV::new(20250102, 1.0),
            EquityPointNAV::new(20250103, 1.1),
            EquityPointNAV::new(20250106, 1.2),
            EquityPointNAV::new(20250107, 1.3),
        ];
        let drawdowns = calculate_drawdowns(&equity).unwrap();

        // All points should be at peak (drawdown = 0)
        for dd in &drawdowns {
            assert!((dd.drawdown - 0.0).abs() < 1e-10);
        }
    }

    // Test 13: calculate_drawdowns continuous decline
    #[test]
    fn test_calculate_drawdowns_continuous_decline() {
        let equity = vec![
            EquityPointNAV::new(20250102, 1.0), // peak
            EquityPointNAV::new(20250103, 0.9), // -10%
            EquityPointNAV::new(20250106, 0.8), // -20%
            EquityPointNAV::new(20250107, 0.7), // -30%
        ];
        let drawdowns = calculate_drawdowns(&equity).unwrap();

        assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
        assert!((drawdowns[1].drawdown - (-0.1)).abs() < 1e-10);
        assert!((drawdowns[2].drawdown - (-0.2)).abs() < 1e-10);
        assert!((drawdowns[3].drawdown - (-0.3)).abs() < 1e-10);
    }
}
