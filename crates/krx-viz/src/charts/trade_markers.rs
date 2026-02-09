//! Trade markers visualization
//!
//! Overlay chart showing buy/sell trade markers on a price chart background.
//! Uses `krx_data::OHLCV` directly for price data with convenient conversions.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::charts::trade_markers::{TradeMarker, TradeType, draw_trade_markers_ohlcv};
//! use krx_data::OHLCV;
//!
//! let ohlcv = vec![
//!     OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000),
//!     OHLCV::new(20250103, 71_000, 73_000, 70_000, 72_500, 12_000_000),
//! ];
//!
//! let trades = vec![
//!     TradeMarker::new(20250102, 70_500, TradeType::Buy),
//! ];
//!
//! draw_trade_markers_ohlcv(&ohlcv, &trades, "trades.png", &ChartConfig::default())?;
//! ```

use crate::colors::*;
use crate::config::{ChartConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use crate::format::format_date_iso;
use crate::render::{axis_font, is_font_unavailable_error, label_font, title_font};
use krx_data::OHLCV;
use plotters::prelude::*;

// ============================================================================
// Constants
// ============================================================================

/// Buy marker symbol (upward triangle)
pub const BUY_MARKER: char = '▲';

/// Sell marker symbol (downward triangle)
pub const SELL_MARKER: char = '▼';

// ============================================================================
// Types
// ============================================================================

/// Trade type - Buy or Sell
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeType {
    /// Buy (long entry) trade
    Buy,
    /// Sell (long exit) trade
    Sell,
}

impl TradeType {
    /// Returns the marker character for this trade type
    #[inline]
    pub fn marker(&self) -> char {
        match self {
            TradeType::Buy => BUY_MARKER,
            TradeType::Sell => SELL_MARKER,
        }
    }
}

/// Trade marker data for visualization
///
/// Represents a single trade execution to be displayed on the chart.
///
/// # Example
///
/// ```
/// use krx_viz::charts::trade_markers::{TradeMarker, TradeType};
///
/// let trade = TradeMarker::new(20250102, 70_500, TradeType::Buy)
///     .with_quantity(100)
///     .with_label("Entry".to_string());
///
/// assert_eq!(trade.date, 20250102);
/// assert_eq!(trade.price, 70_500);
/// assert_eq!(trade.trade_type, TradeType::Buy);
/// ```
#[derive(Debug, Clone)]
pub struct TradeMarker {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Trade execution price in KRW
    pub price: i64,
    /// Type of trade (Buy or Sell)
    pub trade_type: TradeType,
    /// Optional: quantity of shares traded
    pub quantity: Option<i64>,
    /// Optional: label for the marker
    pub label: Option<String>,
}

impl TradeMarker {
    /// Creates a new trade marker
    #[inline]
    pub fn new(date: i32, price: i64, trade_type: TradeType) -> Self {
        Self {
            date,
            price,
            trade_type,
            quantity: None,
            label: None,
        }
    }

    /// Sets the quantity for this trade marker
    #[inline]
    pub fn with_quantity(mut self, quantity: i64) -> Self {
        self.quantity = Some(quantity);
        self
    }

    /// Sets the label for this trade marker
    #[inline]
    pub fn with_label(mut self, label: String) -> Self {
        self.label = Some(label);
        self
    }
}

/// Price data for background chart (internal representation)
///
/// Represents OHLC price data for a single day. Use the `From<&OHLCV>`
/// conversion to create from `krx_data::OHLCV` type.
///
/// # Example
///
/// ```
/// use krx_viz::charts::trade_markers::PricePoint;
/// use krx_data::OHLCV;
///
/// let ohlcv = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
/// let price_point: PricePoint = (&ohlcv).into();
///
/// assert_eq!(price_point.date, 20250102);
/// assert_eq!(price_point.close, 71_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PricePoint {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Opening price in KRW
    pub open: i64,
    /// Highest price in KRW
    pub high: i64,
    /// Lowest price in KRW
    pub low: i64,
    /// Closing price in KRW
    pub close: i64,
}

impl PricePoint {
    /// Creates a new price point
    #[inline]
    pub fn new(date: i32, open: i64, high: i64, low: i64, close: i64) -> Self {
        Self {
            date,
            open,
            high,
            low,
            close,
        }
    }
}

/// Convert from krx_data::OHLCV reference to PricePoint
impl From<&OHLCV> for PricePoint {
    fn from(ohlcv: &OHLCV) -> Self {
        Self {
            date: ohlcv.date,
            open: ohlcv.open,
            high: ohlcv.high,
            low: ohlcv.low,
            close: ohlcv.close,
        }
    }
}

/// Convert from owned krx_data::OHLCV to PricePoint
impl From<OHLCV> for PricePoint {
    fn from(ohlcv: OHLCV) -> Self {
        Self::from(&ohlcv)
    }
}

// ============================================================================
// Color Functions
// ============================================================================

/// Returns marker color based on trade type
///
/// - Buy markers use PROFIT_GREEN (Okabe-Ito bluish green)
/// - Sell markers use LOSS_RED (Okabe-Ito vermillion)
///
/// # Example
///
/// ```
/// use krx_viz::charts::trade_markers::{TradeType, marker_color};
/// use krx_viz::colors::{PROFIT_GREEN, LOSS_RED};
///
/// assert_eq!(marker_color(TradeType::Buy), PROFIT_GREEN);
/// assert_eq!(marker_color(TradeType::Sell), LOSS_RED);
/// ```
#[inline]
pub fn marker_color(trade_type: TradeType) -> RGBColor {
    match trade_type {
        TradeType::Buy => PROFIT_GREEN,
        TradeType::Sell => LOSS_RED,
    }
}

// ============================================================================
// Validation
// ============================================================================

fn validate_prices(prices: &[PricePoint]) -> VizResult<()> {
    if prices.is_empty() {
        return Err(VizError::EmptyData);
    }

    // Check for invalid price values
    for p in prices {
        if p.open <= 0 || p.high <= 0 || p.low <= 0 || p.close <= 0 {
            return Err(VizError::InvalidData {
                message: "Price data contains zero or negative values".to_string(),
            });
        }
        if p.high < p.low {
            return Err(VizError::InvalidData {
                message: format!(
                    "Invalid OHLC: high ({}) < low ({}) on date {}",
                    p.high, p.low, p.date
                ),
            });
        }
    }

    Ok(())
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Renders price chart with trade markers using OHLCV data directly
///
/// This is the recommended function for most use cases as it accepts
/// `krx_data::OHLCV` slices directly without manual conversion.
///
/// # Arguments
/// * `ohlcv` - OHLCV data from krx_data
/// * `trades` - Trade markers to overlay
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
///
/// # Returns
/// * `VizResult<()>` - Ok if successful
///
/// # Errors
/// * `VizError::EmptyData` - if OHLCV slice is empty
/// * `VizError::InvalidData` - if OHLCV contains invalid values
/// * `VizError::ConfigError` - if output format feature is not enabled
///
/// # Example
///
/// ```rust,ignore
/// use krx_data::OHLCV;
/// use krx_viz::charts::trade_markers::{TradeMarker, TradeType, draw_trade_markers_ohlcv};
/// use krx_viz::config::ChartConfig;
///
/// let ohlcv = vec![
///     OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000),
/// ];
/// let trades = vec![
///     TradeMarker::new(20250102, 70_500, TradeType::Buy),
/// ];
///
/// draw_trade_markers_ohlcv(&ohlcv, &trades, "trades.png", &ChartConfig::default())?;
/// ```
pub fn draw_trade_markers_ohlcv(
    ohlcv: &[OHLCV],
    trades: &[TradeMarker],
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<()> {
    let prices: Vec<PricePoint> = ohlcv.iter().map(PricePoint::from).collect();
    draw_trade_markers(&prices, trades, output_path, config)
}

/// Renders price chart with trade markers
///
/// Creates a candlestick-style chart showing OHLC prices with trade markers
/// overlaid at their execution points.
///
/// # Arguments
/// * `prices` - OHLC price data
/// * `trades` - Trade markers to overlay
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
///
/// # Returns
/// * `VizResult<()>` - Ok if successful
///
/// # Errors
/// * `VizError::EmptyData` - if price slice is empty
/// * `VizError::InvalidData` - if price data contains invalid values
/// * `VizError::ConfigError` - if output format feature is not enabled
pub fn draw_trade_markers(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<()> {
    validate_prices(prices)?;

    // Calculate date and price ranges
    let (date_min, date_max) = prices
        .iter()
        .map(|p| p.date)
        .fold((i32::MAX, i32::MIN), |(min, max), d| {
            (min.min(d), max.max(d))
        });

    let price_min = prices.iter().map(|p| p.low).min().unwrap_or(0);
    let price_max = prices.iter().map(|p| p.high).max().unwrap_or(0);

    // Add padding to price range
    let price_range = price_max - price_min;
    let padding = if price_range > 0 {
        price_range / 10
    } else {
        price_max / 10
    };
    let y_min = (price_min - padding).max(0);
    let y_max = price_max + padding;

    match config.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                draw_trade_markers_bitmap(
                    prices,
                    trades,
                    output_path,
                    config,
                    date_min,
                    date_max,
                    y_min,
                    y_max,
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
                draw_trade_markers_svg_impl(
                    prices,
                    trades,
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
#[allow(clippy::too_many_arguments)]
fn draw_trade_markers_bitmap(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    y_min: i64,
    y_max: i64,
) -> VizResult<()> {
    let root = BitMapBackend::new(output_path, (config.size.width, config.size.height))
        .into_drawing_area();

    root.fill(&config.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_trade_markers_impl(
        &root, prices, trades, config, date_min, date_max, y_min, y_max,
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
fn draw_trade_markers_svg_impl(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    y_min: i64,
    y_max: i64,
) -> VizResult<()> {
    let root =
        SVGBackend::new(output_path, (config.size.width, config.size.height)).into_drawing_area();

    root.fill(&config.background_color)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to fill background: {}", e),
        })?;

    if let Err(err) = draw_trade_markers_impl(
        &root, prices, trades, config, date_min, date_max, y_min, y_max,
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
fn draw_trade_markers_impl<DB: DrawingBackend>(
    root: &DrawingArea<DB, plotters::coord::Shift>,
    prices: &[PricePoint],
    trades: &[TradeMarker],
    config: &ChartConfig,
    date_min: i32,
    date_max: i32,
    y_min: i64,
    y_max: i64,
) -> VizResult<()>
where
    DB::ErrorType: std::error::Error + Send + Sync + 'static,
{
    let title = config
        .title
        .clone()
        .unwrap_or_else(|| "매매 내역 (Trade Markers)".to_string());

    let mut chart = ChartBuilder::on(root)
        .margin(config.margin)
        .x_label_area_size(config.label_area_size)
        .y_label_area_size(config.label_area_size + 20)
        .caption(&title, title_font())
        .build_cartesian_2d(date_min..date_max, y_min..y_max)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to build chart: {}", e),
        })?;

    // Configure mesh with price Y-axis
    if config.show_grid {
        chart
            .configure_mesh()
            .x_labels(10)
            .y_labels(8)
            .x_label_formatter(&|d| format_date_iso(*d))
            .y_label_formatter(&|v| format!("₩{}", format_price(*v)))
            .axis_style(TEXT_DARK)
            .label_style(axis_font())
            .light_line_style(GRID_LIGHT)
            .bold_line_style(TEXT_DARK.mix(0.3))
            .draw()
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw mesh: {}", e),
            })?;
    }

    // Draw candlestick-style price bars
    for price in prices {
        let bar_color = if price.close >= price.open {
            PROFIT_GREEN
        } else {
            LOSS_RED
        };

        // Draw high-low line (wick)
        chart
            .draw_series(std::iter::once(PathElement::new(
                vec![(price.date, price.low), (price.date, price.high)],
                bar_color.stroke_width(1),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw wick: {}", e),
            })?;

        // Draw open-close body (thicker line to simulate candle body)
        let body_min = price.open.min(price.close);
        let body_max = price.open.max(price.close);
        chart
            .draw_series(std::iter::once(PathElement::new(
                vec![(price.date, body_min), (price.date, body_max)],
                bar_color.stroke_width(4),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw body: {}", e),
            })?;
    }

    // Draw trade markers
    for trade in trades {
        let color = marker_color(trade.trade_type);
        let marker_char = trade.trade_type.marker();

        // Calculate marker position (buy below price, sell above price)
        let marker_offset = (y_max - y_min) / 30;
        let marker_y = match trade.trade_type {
            TradeType::Buy => trade.price - marker_offset,
            TradeType::Sell => trade.price + marker_offset,
        };

        // Draw marker symbol
        chart
            .draw_series(std::iter::once(Text::new(
                marker_char.to_string(),
                (trade.date, marker_y),
                (DEFAULT_FONT, 20).into_font().color(&color),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw marker: {}", e),
            })?;

        // Draw label if present
        if let Some(ref label) = trade.label {
            let label_y = match trade.trade_type {
                TradeType::Buy => marker_y - marker_offset,
                TradeType::Sell => marker_y + marker_offset,
            };
            chart
                .draw_series(std::iter::once(Text::new(
                    label.clone(),
                    (trade.date, label_y),
                    label_font(),
                )))
                .map_err(|e| VizError::RenderError {
                    message: format!("Failed to draw label: {}", e),
                })?;
        }
    }

    // Draw legend
    if config.show_legend && !trades.is_empty() {
        // Draw legend entries manually
        chart
            .draw_series(std::iter::once(Text::new(
                format!("{} 매수 (Buy)", BUY_MARKER),
                (
                    date_min + (date_max - date_min) / 20,
                    y_max - (y_max - y_min) / 15,
                ),
                (DEFAULT_FONT, 14).into_font().color(&PROFIT_GREEN),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw buy legend: {}", e),
            })?;

        chart
            .draw_series(std::iter::once(Text::new(
                format!("{} 매도 (Sell)", SELL_MARKER),
                (
                    date_min + (date_max - date_min) / 20,
                    y_max - (y_max - y_min) / 10,
                ),
                (DEFAULT_FONT, 14).into_font().color(&LOSS_RED),
            )))
            .map_err(|e| VizError::RenderError {
                message: format!("Failed to draw sell legend: {}", e),
            })?;
    }

    Ok(())
}

// Default font constant for marker text
const DEFAULT_FONT: &str = "sans-serif";

/// Formats price with thousands separator
fn format_price(price: i64) -> String {
    let s = price.abs().to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    let formatted: String = result.chars().rev().collect();
    if price < 0 {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

// ============================================================================
// Convenience Functions
// ============================================================================

/// Renders trade markers chart to PNG with default configuration
pub fn draw_trade_markers_png(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
) -> VizResult<()> {
    draw_trade_markers(prices, trades, output_path, &ChartConfig::default())
}

/// Renders trade markers chart to SVG with default configuration
pub fn draw_trade_markers_svg(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
) -> VizResult<()> {
    let config = ChartConfig {
        format: OutputFormat::Svg,
        ..ChartConfig::default()
    };
    draw_trade_markers(prices, trades, output_path, &config)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn sample_prices() -> Vec<PricePoint> {
        vec![
            PricePoint::new(20250102, 70_000, 72_500, 69_500, 71_000),
            PricePoint::new(20250103, 71_000, 73_000, 70_000, 72_500),
            PricePoint::new(20250106, 72_500, 74_000, 71_500, 72_000),
            PricePoint::new(20250107, 72_000, 72_500, 70_000, 70_500),
            PricePoint::new(20250108, 70_500, 73_000, 70_000, 72_800),
        ]
    }

    fn sample_ohlcv() -> Vec<OHLCV> {
        vec![
            OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000),
            OHLCV::new(20250103, 71_000, 73_000, 70_000, 72_500, 12_000_000),
            OHLCV::new(20250106, 72_500, 74_000, 71_500, 72_000, 10_000_000),
            OHLCV::new(20250107, 72_000, 72_500, 70_000, 70_500, 18_000_000),
            OHLCV::new(20250108, 70_500, 73_000, 70_000, 72_800, 14_000_000),
        ]
    }

    fn sample_trades() -> Vec<TradeMarker> {
        vec![
            TradeMarker::new(20250102, 70_500, TradeType::Buy)
                .with_quantity(100)
                .with_label("Entry".to_string()),
            TradeMarker::new(20250107, 72_000, TradeType::Sell),
        ]
    }

    // Test 1: test_draw_trade_markers - renders without error
    #[test]
    fn test_draw_trade_markers() {
        let prices = sample_prices();
        let trades = sample_trades();
        let dir = tempdir().unwrap();
        let path = dir.path().join("trade_markers.png");

        let result = draw_trade_markers_png(&prices, &trades, path.to_str().unwrap());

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

    // Test 2: test_draw_trade_markers_ohlcv - renders from OHLCV data directly
    #[test]
    fn test_draw_trade_markers_ohlcv() {
        let ohlcv = sample_ohlcv();
        let trades = sample_trades();
        let dir = tempdir().unwrap();
        let path = dir.path().join("trade_markers_ohlcv.png");

        let result = draw_trade_markers_ohlcv(
            &ohlcv,
            &trades,
            path.to_str().unwrap(),
            &ChartConfig::default(),
        );

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
        }
    }

    // Test 3: test_marker_color - correct colors for buy/sell
    #[test]
    fn test_marker_color() {
        assert_eq!(marker_color(TradeType::Buy), PROFIT_GREEN);
        assert_eq!(marker_color(TradeType::Sell), LOSS_RED);
    }

    // Test 4: test_trade_markers_empty_trades - handles no trades
    #[test]
    fn test_trade_markers_empty_trades() {
        let prices = sample_prices();
        let trades: Vec<TradeMarker> = vec![];
        let dir = tempdir().unwrap();
        let path = dir.path().join("no_trades.png");

        let result = draw_trade_markers_png(&prices, &trades, path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(
                result.is_ok(),
                "Should succeed with empty trades: {:?}",
                result
            );
            assert!(path.exists(), "PNG file was not created");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
        }
    }

    // Test 5: test_trade_markers_with_labels - labels appear
    #[test]
    fn test_trade_markers_with_labels() {
        let prices = sample_prices();
        let trades = vec![
            TradeMarker::new(20250102, 70_500, TradeType::Buy).with_label("Buy Entry".to_string()),
            TradeMarker::new(20250106, 73_500, TradeType::Sell).with_label("Sell Exit".to_string()),
        ];
        let dir = tempdir().unwrap();
        let path = dir.path().join("with_labels.png");

        let result = draw_trade_markers_png(&prices, &trades, path.to_str().unwrap());

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
            assert!(path.exists(), "PNG file was not created");
            // File should be created successfully with labels rendered
            let metadata = fs::metadata(&path).unwrap();
            assert!(metadata.len() > 1000, "PNG file seems too small");
        }

        #[cfg(not(feature = "png"))]
        {
            assert!(result.is_err());
        }
    }

    // Test 6: test_price_point_from_ohlcv - conversion test
    #[test]
    fn test_price_point_from_ohlcv() {
        let ohlcv = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);

        // Test From<&OHLCV>
        let price_point: PricePoint = (&ohlcv).into();
        assert_eq!(price_point.date, 20250102);
        assert_eq!(price_point.open, 70_000);
        assert_eq!(price_point.high, 72_500);
        assert_eq!(price_point.low, 69_500);
        assert_eq!(price_point.close, 71_000);

        // Test From<OHLCV> (owned)
        let ohlcv2 = OHLCV::new(20250103, 71_000, 73_000, 70_000, 72_500, 12_000_000);
        let price_point2: PricePoint = ohlcv2.into();
        assert_eq!(price_point2.date, 20250103);
        assert_eq!(price_point2.open, 71_000);
        assert_eq!(price_point2.high, 73_000);
        assert_eq!(price_point2.low, 70_000);
        assert_eq!(price_point2.close, 72_500);
    }

    // Additional test: empty price data
    #[test]
    fn test_trade_markers_empty_prices() {
        let prices: Vec<PricePoint> = vec![];
        let trades = sample_trades();
        let dir = tempdir().unwrap();
        let path = dir.path().join("empty_prices.png");

        let result = draw_trade_markers_png(&prices, &trades, path.to_str().unwrap());
        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    // Additional test: trade type marker method
    #[test]
    fn test_trade_type_marker() {
        assert_eq!(TradeType::Buy.marker(), BUY_MARKER);
        assert_eq!(TradeType::Sell.marker(), SELL_MARKER);
        assert_eq!(BUY_MARKER, '▲');
        assert_eq!(SELL_MARKER, '▼');
    }

    // Additional test: trade marker builder pattern
    #[test]
    fn test_trade_marker_builder() {
        let trade = TradeMarker::new(20250102, 70_500, TradeType::Buy)
            .with_quantity(100)
            .with_label("Entry".to_string());

        assert_eq!(trade.date, 20250102);
        assert_eq!(trade.price, 70_500);
        assert_eq!(trade.trade_type, TradeType::Buy);
        assert_eq!(trade.quantity, Some(100));
        assert_eq!(trade.label, Some("Entry".to_string()));
    }

    // Additional test: SVG output
    #[test]
    fn test_trade_markers_svg() {
        let prices = sample_prices();
        let trades = sample_trades();
        let dir = tempdir().unwrap();
        let path = dir.path().join("trades.svg");

        let result = draw_trade_markers_svg(&prices, &trades, path.to_str().unwrap());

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

    // Additional test: format_price helper
    #[test]
    fn test_format_price() {
        assert_eq!(format_price(1000), "1,000");
        assert_eq!(format_price(70_500), "70,500");
        assert_eq!(format_price(1_000_000), "1,000,000");
        assert_eq!(format_price(0), "0");
        assert_eq!(format_price(-1000), "-1,000");
    }
}
