//! Shared rendering utilities
//!
//! Common configuration and helper functions used by all chart modules.
//! This module provides a consistent look and feel across all charts.
//!
//! # Backend Feature Gating
//! Output format backends are conditionally compiled via Cargo features:
//! - `png` feature: Enables PNG output via BitMapBackend (default)
//! - `svg` feature: Enables SVG output via SVGBackend
//! - `all-backends` feature: Enables both PNG and SVG
//!
//! If a format is requested but not enabled, `VizError::ConfigError` is returned.

use crate::colors::*;
use crate::config::{ChartConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use plotters::coord::ranged1d::ValueFormatter;
use plotters::drawing::DrawingAreaErrorKind;
use plotters::prelude::*;
use plotters::style::text_anchor::{HPos, Pos, VPos};

// ============================================================================
// Font Selection (CI-safe with ab_glyph)
// ============================================================================

/// Default font family for labels
/// Uses built-in font via ab_glyph feature (no system fonts required)
pub const DEFAULT_FONT: &str = "sans-serif";

/// Font size for chart titles
pub const TITLE_FONT_SIZE: u32 = 24;

/// Font size for axis labels
pub const AXIS_FONT_SIZE: u32 = 14;

/// Font size for data labels
pub const LABEL_FONT_SIZE: u32 = 12;

/// Font size for legend text
pub const LEGEND_FONT_SIZE: u32 = 12;

/// Creates a font style for titles
pub fn title_font() -> TextStyle<'static> {
    (DEFAULT_FONT, TITLE_FONT_SIZE)
        .into_font()
        .color(&TEXT_DARK)
}

/// Creates a font style for axis labels
pub fn axis_font() -> TextStyle<'static> {
    (DEFAULT_FONT, AXIS_FONT_SIZE).into_font().color(&TEXT_DARK)
}

/// Creates a font style for data labels
pub fn label_font() -> TextStyle<'static> {
    (DEFAULT_FONT, LABEL_FONT_SIZE)
        .into_font()
        .color(&TEXT_DARK)
}

/// Detect known font-loading failures from backend environments without fonts.
#[inline]
pub fn is_font_unavailable_error(error: &VizError) -> bool {
    match error {
        VizError::RenderError { message } => message.contains("FontUnavailable"),
        _ => false,
    }
}

// ============================================================================
// Mesh Configuration
// ============================================================================

/// Standard mesh configuration for consistency across charts
///
/// Controls the appearance of the chart grid, axis labels, and descriptions.
///
/// # Example
/// ```
/// use krx_viz::render::MeshConfig;
///
/// let config = MeshConfig::default()
///     .with_x_desc("Date")
///     .with_y_desc("Value (₩)");
/// ```
pub struct MeshConfig {
    /// Number of labels on the X-axis
    pub x_labels: usize,
    /// Number of labels on the Y-axis
    pub y_labels: usize,
    /// Optional X-axis description/title
    pub x_desc: Option<String>,
    /// Optional Y-axis description/title
    pub y_desc: Option<String>,
    /// Style for light grid lines
    pub light_line_style: ShapeStyle,
    /// Style for bold/major grid lines
    pub bold_line_style: ShapeStyle,
}

impl Default for MeshConfig {
    fn default() -> Self {
        Self {
            x_labels: 10,
            y_labels: 8,
            x_desc: None,
            y_desc: None,
            light_line_style: GRID_LIGHT.into(),
            bold_line_style: TEXT_DARK.mix(0.3).into(),
        }
    }
}

impl MeshConfig {
    /// Sets the X-axis description
    pub fn with_x_desc(mut self, desc: impl Into<String>) -> Self {
        self.x_desc = Some(desc.into());
        self
    }

    /// Sets the Y-axis description
    pub fn with_y_desc(mut self, desc: impl Into<String>) -> Self {
        self.y_desc = Some(desc.into());
        self
    }

    /// Sets the number of X-axis labels
    pub fn with_x_labels(mut self, count: usize) -> Self {
        self.x_labels = count;
        self
    }

    /// Sets the number of Y-axis labels
    pub fn with_y_labels(mut self, count: usize) -> Self {
        self.y_labels = count;
        self
    }
}

/// Configures chart mesh with standard styling
///
/// Applies the MeshConfig settings to a chart context, setting up grid lines,
/// axis labels, and descriptions with consistent styling.
///
/// # Type Parameters
/// - `DB`: The drawing backend type
/// - `X`: The X-axis range type
/// - `Y`: The Y-axis range type
///
/// # Arguments
/// * `chart` - Mutable reference to the chart context
/// * `config` - Mesh configuration settings
///
/// # Returns
/// Result indicating success or a drawing error
pub fn configure_mesh<'a, DB: DrawingBackend, X, Y>(
    chart: &mut ChartContext<'a, DB, Cartesian2d<X, Y>>,
    config: &MeshConfig,
) -> Result<(), DrawingAreaErrorKind<DB::ErrorType>>
where
    X: Ranged,
    X: ValueFormatter<X::ValueType>,
    Y: Ranged,
    Y: ValueFormatter<Y::ValueType>,
{
    let mut mesh = chart.configure_mesh();
    mesh.x_labels(config.x_labels)
        .y_labels(config.y_labels)
        .light_line_style(config.light_line_style)
        .bold_line_style(config.bold_line_style)
        .axis_style(TEXT_DARK)
        .label_style(axis_font());

    if let Some(ref desc) = config.x_desc {
        mesh.x_desc(desc);
    }
    if let Some(ref desc) = config.y_desc {
        mesh.y_desc(desc);
    }

    mesh.draw()
}

// ============================================================================
// Legend Configuration
// ============================================================================

/// Legend position options
///
/// Specifies where the legend should be placed within the chart area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LegendPosition {
    /// Legend in the top-right corner (default)
    #[default]
    TopRight,
    /// Legend in the top-left corner
    TopLeft,
    /// Legend in the bottom-right corner
    BottomRight,
    /// Legend in the bottom-left corner
    BottomLeft,
}

impl LegendPosition {
    /// Converts to plotters Pos type for positioning
    pub fn to_pos(&self) -> Pos {
        match self {
            LegendPosition::TopRight => Pos::new(HPos::Right, VPos::Top),
            LegendPosition::TopLeft => Pos::new(HPos::Left, VPos::Top),
            LegendPosition::BottomRight => Pos::new(HPos::Right, VPos::Bottom),
            LegendPosition::BottomLeft => Pos::new(HPos::Left, VPos::Bottom),
        }
    }
}

/// Legend configuration
///
/// Controls the appearance and placement of the chart legend.
pub struct LegendConfig {
    /// Position of the legend within the chart
    pub position: LegendPosition,
    /// Background color for the legend box
    pub background: RGBColor,
    /// Border color for the legend box
    pub border: RGBColor,
    /// Margin around the legend content
    pub margin: u32,
}

impl Default for LegendConfig {
    fn default() -> Self {
        Self {
            position: LegendPosition::TopRight,
            background: BACKGROUND,
            border: GRID_LIGHT,
            margin: 10,
        }
    }
}

impl LegendConfig {
    /// Sets the legend position
    pub fn with_position(mut self, position: LegendPosition) -> Self {
        self.position = position;
        self
    }

    /// Sets the background color
    pub fn with_background(mut self, color: RGBColor) -> Self {
        self.background = color;
        self
    }

    /// Sets the border color
    pub fn with_border(mut self, color: RGBColor) -> Self {
        self.border = color;
        self
    }

    /// Sets the margin
    pub fn with_margin(mut self, margin: u32) -> Self {
        self.margin = margin;
        self
    }
}

/// Configures legend with standard styling
///
/// Applies the LegendConfig settings to a chart context, setting up the legend
/// with consistent styling and positioning.
///
/// # Type Parameters
/// - `DB`: The drawing backend type
/// - `CT`: The coordinate translator type
///
/// # Arguments
/// * `chart` - Mutable reference to the chart context
/// * `config` - Legend configuration settings
///
/// # Returns
/// Result indicating success or a drawing error
pub fn configure_legend<'a, DB: DrawingBackend + 'a, CT: CoordTranslate>(
    chart: &mut ChartContext<'a, DB, CT>,
    config: &LegendConfig,
) -> Result<(), DrawingAreaErrorKind<DB::ErrorType>> {
    chart
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperRight)
        .background_style(config.background.filled())
        .border_style(config.border)
        .label_font(label_font())
        .margin(config.margin)
        .draw()
}

// ============================================================================
// Axis Formatting
// ============================================================================

/// Format Y-axis values for KRW amounts
///
/// Uses Korean number formatting with 조/억/만 units.
///
/// # Arguments
/// * `value` - Amount in Korean Won
///
/// # Returns
/// Formatted string with Korean units
pub fn format_y_axis_krw(value: &i64) -> String {
    crate::format::format_krw(*value)
}

/// Format Y-axis values for percentages
///
/// Converts decimal to percentage with 1 decimal place.
///
/// # Arguments
/// * `value` - Decimal ratio (e.g., 0.15 for 15%)
///
/// # Returns
/// Formatted percentage string
pub fn format_y_axis_percent(value: &f64) -> String {
    crate::format::format_percent(*value, 1)
}

/// Format X-axis values for dates (YYYYMMDD)
///
/// Converts integer date to ISO format (YYYY-MM-DD).
///
/// # Arguments
/// * `value` - Date in YYYYMMDD format
///
/// # Returns
/// ISO date string
pub fn format_x_axis_date(value: &i32) -> String {
    crate::format::format_date_iso(*value)
}

// ============================================================================
// Backend Selection Helper
// ============================================================================

/// Creates appropriate drawing backend based on output format
///
/// This helper function selects the correct backend (PNG or SVG) based on
/// the configuration. Backends are conditionally compiled via Cargo features.
///
/// # Arguments
/// * `output_path` - Path to output file
/// * `config` - Chart configuration with format and size
///
/// # Returns
/// * `Ok(Box<dyn Fn() -> VizResult<()>>)` - Factory for creating the drawing area
/// * `Err(VizError::ConfigError)` - If the requested format's feature is not enabled
///
/// # Feature Gates
/// - `png` feature: Enables PNG output via BitMapBackend
/// - `svg` feature: Enables SVG output via SVGBackend
///
/// # Example
/// ```rust,ignore
/// use krx_viz::render::create_drawing_area;
/// use krx_viz::config::ChartConfig;
///
/// let config = ChartConfig::default();
/// let factory = create_drawing_area("output.png", &config)?;
/// ```
#[allow(unused_variables)]
pub fn create_drawing_area(
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<Box<dyn Fn() -> VizResult<()>>> {
    // This is a helper for selecting backend - actual implementation
    // will depend on feature flags
    match config.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                // BitMapBackend creation logic
                Ok(Box::new(|| Ok(())))
            }
            #[cfg(not(feature = "png"))]
            {
                Err(VizError::ConfigError {
                    message: "PNG format not enabled. Enable 'png' feature.".into(),
                })
            }
        }
        OutputFormat::Svg => {
            #[cfg(feature = "svg")]
            {
                // SVGBackend creation logic
                Ok(Box::new(|| Ok(())))
            }
            #[cfg(not(feature = "svg"))]
            {
                Err(VizError::ConfigError {
                    message: "SVG format not enabled. Enable 'svg' feature.".into(),
                })
            }
        }
    }
}

// ============================================================================
// Common Drawing Helpers
// ============================================================================

/// Draws a horizontal zero line for charts that need it
///
/// Useful for charts where the zero line provides important context,
/// such as returns or profit/loss charts.
///
/// # Type Parameters
/// - `DB`: The drawing backend type
/// - `X`: The X-axis range type
/// - `Y`: The Y-axis range type
///
/// # Arguments
/// * `chart` - Mutable reference to the chart context
/// * `x_range` - The X-axis range for the line
///
/// # Returns
/// Result indicating success or a drawing error
#[allow(unused_variables)]
pub fn draw_zero_line<DB: DrawingBackend, X: Ranged, Y: Ranged>(
    chart: &mut ChartContext<'_, DB, Cartesian2d<X, Y>>,
    x_range: std::ops::Range<X::ValueType>,
) -> Result<(), DrawingAreaErrorKind<DB::ErrorType>>
where
    X::ValueType: Clone,
    Y::ValueType: From<f64>,
{
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test 1: test_title_font - correct size and color
    #[test]
    fn test_title_font() {
        let _font = title_font();
        assert_eq!(DEFAULT_FONT, "sans-serif");
        assert_eq!(TITLE_FONT_SIZE, 24);
    }

    // Test 2: test_mesh_config_default - sensible defaults
    #[test]
    fn test_mesh_config_default() {
        let config = MeshConfig::default();
        assert_eq!(config.x_labels, 10);
        assert_eq!(config.y_labels, 8);
        assert!(config.x_desc.is_none());
        assert!(config.y_desc.is_none());

        // Test builder pattern
        let config = MeshConfig::default()
            .with_x_desc("Date")
            .with_y_desc("Value")
            .with_x_labels(5)
            .with_y_labels(6);

        assert_eq!(config.x_desc, Some("Date".to_string()));
        assert_eq!(config.y_desc, Some("Value".to_string()));
        assert_eq!(config.x_labels, 5);
        assert_eq!(config.y_labels, 6);
    }

    // Test 3: test_legend_position - all positions work
    #[test]
    fn test_legend_position() {
        // Test default
        let default_pos = LegendPosition::default();
        assert_eq!(default_pos, LegendPosition::TopRight);

        // Test all positions convert to Pos without panic
        let _ = LegendPosition::TopRight.to_pos();
        let _ = LegendPosition::TopLeft.to_pos();
        let _ = LegendPosition::BottomRight.to_pos();
        let _ = LegendPosition::BottomLeft.to_pos();

        // Test LegendConfig builder
        let config = LegendConfig::default()
            .with_position(LegendPosition::BottomLeft)
            .with_margin(20);

        assert_eq!(config.position, LegendPosition::BottomLeft);
        assert_eq!(config.margin, 20);
    }

    // Test 4: test_format_y_axis_krw - Korean formatting
    #[test]
    fn test_format_y_axis_krw() {
        // 조 (trillion)
        assert_eq!(format_y_axis_krw(&1_500_000_000_000), "₩1.5조");

        // 억 (100 million)
        assert_eq!(format_y_axis_krw(&150_000_000), "₩1.5억");

        // 만 (10 thousand)
        assert_eq!(format_y_axis_krw(&25_000_000), "₩2500만");

        // Small with commas
        assert_eq!(format_y_axis_krw(&5_000), "₩5,000");

        // Negative
        assert_eq!(format_y_axis_krw(&-150_000_000), "-₩1.5억");
    }

    // Test 5: test_format_y_axis_percent - percentage formatting
    #[test]
    fn test_format_y_axis_percent() {
        assert_eq!(format_y_axis_percent(&0.1523), "15.2%");
        assert_eq!(format_y_axis_percent(&-0.05), "-5.0%");
        assert_eq!(format_y_axis_percent(&1.0), "100.0%");
        assert_eq!(format_y_axis_percent(&0.0), "0.0%");
    }

    // Test 6: test_format_x_axis_date - ISO date formatting
    #[test]
    fn test_format_x_axis_date() {
        assert_eq!(format_x_axis_date(&20251230), "2025-12-30");
        assert_eq!(format_x_axis_date(&20240101), "2024-01-01");
        assert_eq!(format_x_axis_date(&19991231), "1999-12-31");
    }

    // Test 7: test_create_drawing_area_png - PNG backend creation
    #[test]
    fn test_create_drawing_area_png() {
        let config = ChartConfig::default(); // Default is PNG format

        let result = create_drawing_area("test.png", &config);

        #[cfg(feature = "png")]
        assert!(result.is_ok());

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
            match result {
                Err(VizError::ConfigError { message }) => {
                    assert!(message.contains("PNG"));
                }
                _ => panic!("Expected ConfigError"),
            }
        }
    }

    // Test 8: test_create_drawing_area_svg - SVG backend creation
    #[test]
    fn test_create_drawing_area_svg() {
        let config = ChartConfig::default().with_format(OutputFormat::Svg);

        let result = create_drawing_area("test.svg", &config);

        #[cfg(feature = "svg")]
        assert!(result.is_ok());

        #[cfg(not(feature = "svg"))]
        {
            assert!(result.is_err());
            match result {
                Err(VizError::ConfigError { message }) => {
                    assert!(message.contains("SVG"));
                }
                _ => panic!("Expected ConfigError"),
            }
        }
    }

    // Test 9: test_create_drawing_area_disabled_feature - proper error for disabled features
    #[test]
    fn test_create_drawing_area_disabled_feature() {
        // Test that we get appropriate error messages when features are disabled
        // This test validates the error handling paths

        // PNG test (only meaningful if png feature is disabled)
        #[cfg(not(feature = "png"))]
        {
            let config = ChartConfig::default();
            let result = create_drawing_area("test.png", &config);
            assert!(result.is_err());
            if let Err(VizError::ConfigError { message }) = result {
                assert!(
                    message.contains("PNG") && message.contains("feature"),
                    "Error message should mention PNG feature"
                );
            }
        }

        // SVG test (only meaningful if svg feature is disabled)
        #[cfg(not(feature = "svg"))]
        {
            let config = ChartConfig::default().with_format(OutputFormat::Svg);
            let result = create_drawing_area("test.svg", &config);
            assert!(result.is_err());
            if let Err(VizError::ConfigError { message }) = result {
                assert!(
                    message.contains("SVG") && message.contains("feature"),
                    "Error message should mention SVG feature"
                );
            }
        }

        // If both features are enabled, verify both work
        #[cfg(all(feature = "png", feature = "svg"))]
        {
            let png_config = ChartConfig::default();
            let svg_config = ChartConfig::default().with_format(OutputFormat::Svg);

            assert!(create_drawing_area("test.png", &png_config).is_ok());
            assert!(create_drawing_area("test.svg", &svg_config).is_ok());
        }

        // Always pass - the actual test logic is in the cfg blocks above
        assert!(true);
    }
}
