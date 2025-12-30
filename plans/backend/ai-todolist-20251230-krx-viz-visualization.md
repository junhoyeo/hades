# krx-viz: Korean Stock Backtesting Visualization

## Overview

A production-grade Rust visualization crate for Korean stock market backtesting results. Provides high-performance chart generation with Korean localization support.

### Goals
- Visualize BacktestMetrics from krx-backtest-core
- Support Korean number formatting (만, 억 units)
- Color-blind accessible (Okabe-Ito palette)
- Multiple output formats (PNG, SVG, Terminal)

### Non-Goals
- Interactive web dashboards (future v2.0)
- Real-time streaming charts
- 3D visualizations

## Architecture

```
krx-viz/
├── Cargo.toml
└── src/
    ├── lib.rs              # Public API, re-exports
    ├── colors.rs           # Okabe-Ito color palette
    ├── format.rs           # Korean number/date formatting
    ├── error.rs            # VizError enum
    ├── config.rs           # Chart configuration
    ├── adapters.rs         # Type conversions from krx-backtest-core/krx-data
    ├── render.rs           # Shared rendering utilities (mesh, legend, axis, fonts)
    ├── report.rs           # BacktestReport combining all visualizations
    └── charts/
        ├── mod.rs          # Chart module exports
        ├── equity_curve.rs # Equity curve line chart
        ├── drawdown.rs     # Drawdown area chart
        ├── metrics_table.rs# Terminal metrics table (uses BacktestMetrics directly)
        ├── monthly_heatmap.rs # Monthly returns heatmap
        ├── rolling_sharpe.rs  # Rolling Sharpe ratio
        └── trade_markers.rs   # Buy/sell markers overlay (uses krx_data::OHLCV)
```

### Dependencies

```
krx-viz
├── plotters (0.3) - Chart rendering (with ab_glyph for CI-safe fonts)
├── comfy-table (7.1) - Terminal tables
├── chrono (0.4) - Date handling
├── thiserror (1.0) - Error types
├── krx-backtest-core - BacktestMetrics struct (regular dependency)
└── krx-data - OHLCV struct for trade markers
```

## Cargo.toml Specification

```toml
[package]
name = "krx-viz"
version = "0.1.0"
edition = "2021"
description = "Korean stock backtesting visualization"
license = "MIT"

[features]
default = ["png"]
png = ["plotters/bitmap_encoder"]
svg = ["plotters/svg_backend"]
all-backends = ["png", "svg"]

[dependencies]
# Core dependencies (always included)
comfy-table = "7.1"
chrono = { version = "0.4", default-features = false, features = ["std"] }
thiserror = "1.0"

# Sibling crates for type integration
krx-backtest-core = { path = "../krx-backtest-core" }
krx-data = { path = "../krx-data" }

# Plotters with ab_glyph for CI-safe font rendering (no system fonts needed)
# Backend features (bitmap_encoder, svg_backend) are gated by crate features above
plotters = { version = "0.3", default-features = false, features = ["line_series", "area_series", "ab_glyph"] }

[dev-dependencies]
tempfile = "3.10"
```

## Module Specifications

### Module: colors (src/colors.rs)

Okabe-Ito color-blind safe palette for financial charts.

```rust
//! Color palette for krx-viz charts (Okabe-Ito color-blind safe)

use plotters::style::RGBColor;

/// Profit/positive returns - Bluish Green
pub const PROFIT_GREEN: RGBColor = RGBColor(0, 158, 115);

/// Loss/negative returns - Vermillion
pub const LOSS_RED: RGBColor = RGBColor(213, 94, 0);

/// Benchmark line - Blue
pub const BENCHMARK_BLUE: RGBColor = RGBColor(0, 114, 178);

/// Strategy line - Orange
pub const STRATEGY_ORANGE: RGBColor = RGBColor(230, 159, 0);

/// Neutral/zero line - Yellow
pub const NEUTRAL_YELLOW: RGBColor = RGBColor(240, 228, 66);

/// Drawdown fill area - Light Red
pub const DRAWDOWN_FILL: RGBColor = RGBColor(206, 81, 81);

/// Drawdown line - Dark Red
pub const DRAWDOWN_LINE: RGBColor = RGBColor(147, 3, 3);

/// Grid lines - Light Gray
pub const GRID_LIGHT: RGBColor = RGBColor(220, 220, 220);

/// Text/axis - Dark Gray
pub const TEXT_DARK: RGBColor = RGBColor(51, 51, 51);

/// Background - White
pub const BACKGROUND: RGBColor = RGBColor(255, 255, 255);

/// Returns appropriate color for a return value
pub fn return_color(value: f64) -> RGBColor {
    if value > 0.0 {
        PROFIT_GREEN
    } else if value < 0.0 {
        LOSS_RED
    } else {
        NEUTRAL_YELLOW
    }
}

/// Returns color intensity based on magnitude (for heatmaps)
/// Returns (color, alpha) where alpha is 0.0-1.0
pub fn heatmap_color(value: f64, max_abs: f64) -> (RGBColor, f64) {
    let intensity = (value.abs() / max_abs).min(1.0);
    let color = if value >= 0.0 { PROFIT_GREEN } else { LOSS_RED };
    (color, 0.2 + 0.8 * intensity)
}
```

**Tests:**
- `test_return_color_positive` - returns PROFIT_GREEN for positive values
- `test_return_color_negative` - returns LOSS_RED for negative values
- `test_return_color_zero` - returns NEUTRAL_YELLOW for zero
- `test_heatmap_color_scaling` - intensity scales with magnitude

---

### Module: format (src/format.rs)

Korean number and date formatting utilities with validation.

```rust
//! Korean localization formatting utilities
//!
//! # Rounding Policy
//! Uses Rust default float formatting (adequate for display purposes):
//! - 조/억 units: 1 decimal place
//! - 만 unit: integer only
//! - Small amounts: full precision with commas
//! - Percentages: caller-specified decimal places

use crate::error::{VizError, VizResult};

/// Validated trading date in YYYYMMDD format
/// 
/// Ensures date is within valid range and has valid month/day components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TradingDate(i32);

impl TradingDate {
    /// Creates a new TradingDate with validation
    /// 
    /// # Errors
    /// Returns `VizError::InvalidDate` if the date is not a valid calendar date.
    pub fn try_new(date: i32) -> VizResult<Self> {
        let year = date / 10000;
        let month = ((date % 10000) / 100) as u32;
        let day = (date % 100) as u32;
        
        // Use chrono for proper calendar validation
        chrono::NaiveDate::from_ymd_opt(year, month, day)
            .ok_or(VizError::InvalidDate { date })?;
        
        Ok(Self(date))
    }
    
    /// Returns the raw i32 value
    pub fn as_i32(&self) -> i32 {
        self.0
    }
    
    /// Returns (year, month, day) tuple
    pub fn components(&self) -> (i32, u32, u32) {
        let year = self.0 / 10000;
        let month = ((self.0 % 10000) / 100) as u32;
        let day = (self.0 % 100) as u32;
        (year, month, day)
    }
}

/// Formats KRW amount with Korean units (조, 억, 만)
/// 
/// # Formatting Rules
/// - ≥ 1조 (1 trillion): X.X조 with 1 decimal place
/// - ≥ 1억 (100 million): X.X억 with 1 decimal place
/// - ≥ 1만 (10 thousand): X만 as integer
/// - < 1만: Full number with comma separators
/// 
/// # Examples
/// ```
/// assert_eq!(format_krw(1_500_000_000_000), "₩1.5조");
/// assert_eq!(format_krw(150_000_000), "₩1.5억");
/// assert_eq!(format_krw(25_000_000), "₩2500만");
/// assert_eq!(format_krw(5_000), "₩5,000");
/// assert_eq!(format_krw(-18_500_000), "-₩1850만");
/// ```
pub fn format_krw(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let abs_amount = amount.abs();
    
    match abs_amount {
        // 조 (trillion) - 1,000,000,000,000
        n if n >= 1_000_000_000_000 => {
            let trillions = abs_amount as f64 / 1_000_000_000_000.0;
            if trillions.fract() == 0.0 {
                format!("{}₩{}조", sign, trillions as i64)
            } else {
                format!("{}₩{:.1}조", sign, trillions)
            }
        }
        // 억 (100 million) - 100,000,000
        n if n >= 100_000_000 => {
            let billions = abs_amount as f64 / 100_000_000.0;
            if billions.fract() == 0.0 {
                format!("{}₩{}억", sign, billions as i64)
            } else {
                format!("{}₩{:.1}억", sign, billions)
            }
        }
        // 만 (10 thousand) - 10,000
        n if n >= 10_000 => {
            let ten_thousands = abs_amount / 10_000;
            format!("{}₩{}만", sign, ten_thousands)
        }
        // Small amounts with commas
        _ => format!("{}₩{}", sign, format_with_commas(abs_amount)),
    }
}

/// Formats number with comma separators
/// 
/// Handles both positive and negative numbers correctly.
/// Sign is prepended for negative numbers.
pub fn format_with_commas(n: i64) -> String {
    let abs_val = n.abs();
    let s = abs_val.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    let formatted: String = result.chars().rev().collect();
    if n < 0 {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

/// Formats percentage with specified decimal places
/// 
/// # Examples
/// ```
/// assert_eq!(format_percent(0.1523, 2), "15.23%");
/// assert_eq!(format_percent(-0.05, 1), "-5.0%");
/// ```
pub fn format_percent(value: f64, decimals: usize) -> String {
    format!("{:.decimals$}%", value * 100.0, decimals = decimals)
}

/// Formats date from YYYYMMDD i32 to Korean format
/// 
/// # Examples
/// ```
/// assert_eq!(format_date_kr(20251230), "2025년 12월 30일");
/// ```
pub fn format_date_kr(date: i32) -> String {
    let year = date / 10000;
    let month = (date % 10000) / 100;
    let day = date % 100;
    format!("{}년 {}월 {}일", year, month, day)
}

/// Formats date from YYYYMMDD i32 to ISO format (YYYY-MM-DD)
pub fn format_date_iso(date: i32) -> String {
    let year = date / 10000;
    let month = (date % 10000) / 100;
    let day = date % 100;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

/// Parses and validates YYYYMMDD i32 to (year, month, day) tuple
/// 
/// # Errors
/// Returns `VizError::InvalidDate` if date format is invalid.
/// 
/// # Note
/// Input series must be sorted in ascending date order for chart functions.
pub fn parse_date(date: i32) -> VizResult<(i32, u32, u32)> {
    let trading_date = TradingDate::try_new(date)?;
    Ok(trading_date.components())
}

/// Legacy parse_date that returns tuple without validation
/// Use `parse_date` for validated parsing.
pub fn parse_date_unchecked(date: i32) -> (i32, u32, u32) {
    let year = date / 10000;
    let month = ((date % 10000) / 100) as u32;
    let day = (date % 100) as u32;
    (year, month, day)
}
```

**Tests:**
- `test_format_krw_trillions` - 조 unit formatting (NEW)
- `test_format_krw_billions` - 억 unit formatting
- `test_format_krw_ten_thousands` - 만 unit formatting  
- `test_format_krw_small` - comma formatting for small amounts
- `test_format_krw_negative` - negative number handling
- `test_format_with_commas_negative` - sign handling fix (NEW)
- `test_format_percent` - percentage conversion
- `test_format_date_kr` - Korean date format
- `test_format_date_iso` - ISO date format
- `test_parse_date_valid` - validated date parsing (NEW)
- `test_parse_date_invalid` - rejects invalid dates (NEW)
- `test_trading_date_validation` - TradingDate::try_new edge cases (NEW)

---

### Module: error (src/error.rs)

Error types for visualization operations.

```rust
//! Error types for krx-viz

use thiserror::Error;

/// Errors that can occur during chart generation
#[derive(Error, Debug)]
pub enum VizError {
    /// Failed to create output file
    #[error("Failed to create output file: {path}")]
    FileCreation { path: String, source: std::io::Error },
    
    /// Failed to render chart
    #[error("Chart rendering failed: {message}")]
    RenderError { message: String },
    
    /// Invalid data provided
    #[error("Invalid data: {message}")]
    InvalidData { message: String },
    
    /// Empty data series
    #[error("Cannot create chart with empty data")]
    EmptyData,
    
    /// Date parsing error
    #[error("Invalid date format: {date}")]
    InvalidDate { date: i32 },
    
    /// Mismatched data lengths
    #[error("Data length mismatch: expected {expected}, got {actual}")]
    LengthMismatch { expected: usize, actual: usize },
    
    /// Configuration error
    #[error("Invalid configuration: {message}")]
    ConfigError { message: String },
}

/// Result type alias for VizError
pub type VizResult<T> = Result<T, VizError>;

impl From<std::io::Error> for VizError {
    fn from(err: std::io::Error) -> Self {
        VizError::FileCreation {
            path: String::new(),
            source: err,
        }
    }
}
```

**Tests:**
- `test_error_display` - error messages format correctly
- `test_error_from_io` - std::io::Error conversion

---

### Module: config (src/config.rs)

Chart configuration structures.

```rust
//! Chart configuration types

use crate::colors::*;
use plotters::style::RGBColor;

/// Output format for chart rendering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Png,
    Svg,
}

impl OutputFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            OutputFormat::Png => "png",
            OutputFormat::Svg => "svg",
        }
    }
}

/// Chart dimensions
#[derive(Debug, Clone, Copy)]
pub struct ChartSize {
    pub width: u32,
    pub height: u32,
}

impl Default for ChartSize {
    fn default() -> Self {
        Self { width: 1200, height: 800 }
    }
}

impl ChartSize {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
    
    pub fn wide() -> Self {
        Self { width: 1600, height: 900 }
    }
    
    pub fn square() -> Self {
        Self { width: 800, height: 800 }
    }
    
    pub fn thumbnail() -> Self {
        Self { width: 400, height: 300 }
    }
}

/// Common chart configuration
#[derive(Debug, Clone)]
pub struct ChartConfig {
    pub size: ChartSize,
    pub format: OutputFormat,
    pub title: Option<String>,
    pub show_grid: bool,
    pub show_legend: bool,
    pub background_color: RGBColor,
    pub margin: u32,
    pub label_area_size: u32,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            size: ChartSize::default(),
            format: OutputFormat::default(),
            title: None,
            show_grid: true,
            show_legend: true,
            background_color: BACKGROUND,
            margin: 10,
            label_area_size: 50,
        }
    }
}

impl ChartConfig {
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    
    pub fn with_size(mut self, size: ChartSize) -> Self {
        self.size = size;
        self
    }
    
    pub fn with_format(mut self, format: OutputFormat) -> Self {
        self.format = format;
        self
    }
    
    pub fn without_grid(mut self) -> Self {
        self.show_grid = false;
        self
    }
    
    pub fn without_legend(mut self) -> Self {
        self.show_legend = false;
        self
    }
}

/// Configuration for equity curve chart
#[derive(Debug, Clone)]
pub struct EquityCurveConfig {
    pub base: ChartConfig,
    pub strategy_color: RGBColor,
    pub benchmark_color: RGBColor,
    pub line_width: u32,
    pub show_benchmark: bool,
}

impl Default for EquityCurveConfig {
    fn default() -> Self {
        Self {
            base: ChartConfig::default().with_title("수익률 곡선 (Equity Curve)"),
            strategy_color: STRATEGY_ORANGE,
            benchmark_color: BENCHMARK_BLUE,
            line_width: 2,
            show_benchmark: true,
        }
    }
}

/// Configuration for drawdown chart
#[derive(Debug, Clone)]
pub struct DrawdownConfig {
    pub base: ChartConfig,
    pub fill_color: RGBColor,
    pub line_color: RGBColor,
    pub fill_alpha: f64,
}

impl Default for DrawdownConfig {
    fn default() -> Self {
        Self {
            base: ChartConfig::default().with_title("낙폭 (Drawdown)"),
            fill_color: DRAWDOWN_FILL,
            line_color: DRAWDOWN_LINE,
            fill_alpha: 0.5,
        }
    }
}

/// Configuration for monthly heatmap
#[derive(Debug, Clone)]
pub struct HeatmapConfig {
    pub base: ChartConfig,
    pub positive_color: RGBColor,
    pub negative_color: RGBColor,
    pub cell_padding: u32,
    pub show_values: bool,
}

impl Default for HeatmapConfig {
    fn default() -> Self {
        Self {
            base: ChartConfig::default()
                .with_title("월별 수익률 (Monthly Returns)")
                .with_size(ChartSize::new(1000, 600)),
            positive_color: PROFIT_GREEN,
            negative_color: LOSS_RED,
            cell_padding: 2,
            show_values: true,
        }
    }
}

/// Configuration for metrics table
#[derive(Debug, Clone)]
pub struct MetricsTableConfig {
    pub show_benchmark: bool,
    pub show_difference: bool,
    pub decimal_places: usize,
}

impl Default for MetricsTableConfig {
    fn default() -> Self {
        Self {
            show_benchmark: true,
            show_difference: true,
            decimal_places: 2,
        }
    }
}
```

**Tests:**
- `test_output_format_extension` - correct file extensions
- `test_chart_size_presets` - preset sizes are reasonable
- `test_chart_config_builder` - builder pattern works
- `test_config_defaults` - all defaults are sensible

---

### Module: charts/equity_curve (src/charts/equity_curve.rs)

Equity curve line chart showing portfolio value over time.

```rust
//! Equity curve visualization

use crate::{config::EquityCurveConfig, error::VizResult, format::format_krw};
use plotters::prelude::*;

/// Normalized NAV equity point (1.0 = initial capital)
/// 
/// Use this type for internal calculations and chart rendering.
/// Charts accept EquityPointNAV exclusively - no mixed units.
#[derive(Debug, Clone, Copy)]
pub struct EquityPointNAV {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Normalized portfolio NAV (1.0 = initial capital)
    pub value: f64,
}

/// Absolute KRW equity point
/// 
/// Use this type for display purposes when absolute values are needed.
/// Convert from NAV using `nav_to_krw()`.
#[derive(Debug, Clone, Copy)]
pub struct EquityPointKRW {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Portfolio value in KRW (absolute)
    pub value: i64,
}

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
/// ```rust,ignore
/// let nav_points = adapter.get_equity_curve(&result);  // Returns NAV
/// let krw_points = nav_to_krw(&nav_points, 100_000_000);  // 1억 KRW
/// ```
pub fn nav_to_krw(points: &[EquityPointNAV], initial_capital: i64) -> Vec<EquityPointKRW> {
    points.iter().map(|p| EquityPointKRW {
        date: p.date,
        value: (p.value * initial_capital as f64).round() as i64,
    }).collect()
}

/// Renders an equity curve chart (accepts NAV only)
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
/// # Note
/// Y-axis shows percentage gain/loss from initial (NAV-based).
/// For KRW axis labels, convert to KRW first and use a separate rendering function.
pub fn draw_equity_curve(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
    config: &EquityCurveConfig,
) -> VizResult<()> {
    // Implementation uses plotters
    todo!()
}

/// Renders equity curve to PNG
pub fn draw_equity_curve_png(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
) -> VizResult<()> {
    draw_equity_curve(data, benchmark, output_path, &EquityCurveConfig::default())
}

/// Renders equity curve to SVG
pub fn draw_equity_curve_svg(
    data: &[EquityPointNAV],
    benchmark: Option<&[EquityPointNAV]>,
    output_path: &str,
) -> VizResult<()> {
    let mut config = EquityCurveConfig::default();
    config.base.format = crate::config::OutputFormat::Svg;
    draw_equity_curve(data, benchmark, output_path, &config)
}
```

**Tests:**
- `test_draw_equity_curve_basic` - renders without error
- `test_draw_equity_curve_with_benchmark` - benchmark line appears
- `test_draw_equity_curve_empty_data` - returns EmptyData error
- `test_draw_equity_curve_single_point` - handles single data point
- `test_equity_curve_png_output` - PNG file is created
- `test_equity_curve_svg_output` - SVG file is created

---

### Module: charts/drawdown (src/charts/drawdown.rs)

Drawdown area chart showing peak-to-trough declines.

```rust
//! Drawdown visualization
//!
//! # NaN/Inf Handling Policy
//! NaN/Inf in input data is an error, not silently filtered.
//! All transforms return `VizError::InvalidData` if NaN/Inf detected.
//! This is the recommended approach for financial data where invalid
//! values indicate upstream calculation errors that must be fixed.

use crate::{config::DrawdownConfig, error::{VizError, VizResult}};
use plotters::prelude::*;

/// Data point for drawdown chart
#[derive(Debug, Clone, Copy)]
pub struct DrawdownPoint {
    /// Date in YYYYMMDD format
    pub date: i32,
    /// Drawdown as negative decimal (e.g., -0.15 = -15%)
    pub drawdown: f64,
}

/// Calculates drawdown series from equity values
/// 
/// # Arguments
/// * `equity` - Slice of portfolio NAV values (must not be empty, no NaN/Inf)
/// 
/// # Returns
/// * `VizResult<Vec<f64>>` - Drawdown values (0.0 to -1.0)
/// 
/// # Errors
/// * `VizError::EmptyData` - if equity slice is empty
/// * `VizError::InvalidData` - if equity contains non-positive, NaN, or Inf values
pub fn calculate_drawdowns(equity: &[f64]) -> VizResult<Vec<f64>> {
    if equity.is_empty() {
        return Err(VizError::EmptyData);
    }
    
    // Validate: no NaN/Inf allowed (error out, don't filter)
    if equity.iter().any(|&v| !v.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Equity values contain NaN or Inf - fix upstream calculation".to_string(),
        });
    }
    
    if equity.iter().any(|&v| v <= 0.0) {
        return Err(VizError::InvalidData {
            message: "Equity values must be positive".to_string(),
        });
    }
    
    let mut peak = equity[0];
    let drawdowns = equity.iter().map(|&value| {
        if value > peak {
            peak = value;
        }
        (value - peak) / peak
    }).collect();
    
    Ok(drawdowns)
}

/// Renders a drawdown chart
/// 
/// # Arguments
/// * `data` - Slice of drawdown points
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
pub fn draw_drawdown(
    data: &[DrawdownPoint],
    output_path: &str,
    config: &DrawdownConfig,
) -> VizResult<()> {
    todo!()
}

/// Renders drawdown chart with default config
pub fn draw_drawdown_default(
    data: &[DrawdownPoint],
    output_path: &str,
) -> VizResult<()> {
    draw_drawdown(data, output_path, &DrawdownConfig::default())
}

/// Find maximum drawdown info
#[derive(Debug, Clone)]
pub struct MaxDrawdownInfo {
    pub value: f64,
    pub start_date: i32,
    pub end_date: i32,
    pub recovery_date: Option<i32>,
}

/// Calculates maximum drawdown with dates
pub fn find_max_drawdown(data: &[DrawdownPoint]) -> Option<MaxDrawdownInfo> {
    todo!()
}
```

**Tests:**
- `test_calculate_drawdowns_basic` - correct calculation
- `test_calculate_drawdowns_no_drawdown` - all zeros for increasing equity
- `test_draw_drawdown_basic` - renders without error
- `test_find_max_drawdown` - finds correct max drawdown period

---

### Module: charts/metrics_table (src/charts/metrics_table.rs)

Terminal table displaying backtest metrics. Uses `BacktestMetrics` from krx-backtest-core directly.

```rust
//! Metrics table for terminal output
//!
//! This module renders BacktestMetrics directly from krx-backtest-core
//! without requiring a separate display struct.

use crate::{config::MetricsTableConfig, format::{format_krw, format_percent}};
use comfy_table::{Table, Cell, Color, Attribute, ContentArrangement};
use krx_backtest_core::BacktestMetrics;

/// Struct for extracting displayable values from BacktestMetrics
/// Used internally for table row generation
struct MetricsRow {
    name: &'static str,
    value: String,
    is_positive: Option<bool>,  // None for neutral metrics like trade count
}

/// Creates a formatted metrics table for terminal display
/// 
/// # Arguments
/// * `strategy` - Strategy metrics directly from krx-backtest-core
/// * `benchmark` - Optional benchmark metrics for comparison
/// * `config` - Table configuration
/// 
/// # Returns
/// * `String` - Formatted table string
pub fn render_metrics_table(
    strategy: &BacktestMetrics,
    benchmark: Option<&BacktestMetrics>,
    config: &MetricsTableConfig,
) -> String {
    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    
    // Set header based on config
    if config.show_benchmark && benchmark.is_some() {
        if config.show_difference {
            table.set_header(vec!["Metric", "Strategy", "Benchmark", "Diff"]);
        } else {
            table.set_header(vec!["Metric", "Strategy", "Benchmark"]);
        }
    } else {
        table.set_header(vec!["Metric", "Value"]);
    }
    
    // Extract metrics rows from BacktestMetrics
    let strategy_rows = extract_metrics_rows(strategy, config.decimal_places);
    
    if let Some(bench) = benchmark {
        let benchmark_rows = extract_metrics_rows(bench, config.decimal_places);
        for (s_row, b_row) in strategy_rows.iter().zip(benchmark_rows.iter()) {
            let mut row = vec![
                Cell::new(s_row.name),
                styled_cell(&s_row.value, s_row.is_positive),
                styled_cell(&b_row.value, b_row.is_positive),
            ];
            if config.show_difference {
                // Calculate and add difference column
                row.push(Cell::new("--"));  // Placeholder
            }
            table.add_row(row);
        }
    } else {
        for row in strategy_rows {
            table.add_row(vec![
                Cell::new(row.name),
                styled_cell(&row.value, row.is_positive),
            ]);
        }
    }
    
    table.to_string()
}

/// Extract displayable rows from BacktestMetrics
fn extract_metrics_rows(metrics: &BacktestMetrics, decimals: usize) -> Vec<MetricsRow> {
    vec![
        MetricsRow {
            name: "Total Return",
            value: format_percent(metrics.total_return, decimals),
            is_positive: Some(metrics.total_return > 0.0),
        },
        MetricsRow {
            name: "Annualized Return",
            value: format_percent(metrics.annualized_return, decimals),
            is_positive: Some(metrics.annualized_return > 0.0),
        },
        MetricsRow {
            name: "Volatility",
            value: format_percent(metrics.volatility, decimals),
            is_positive: None,  // Neutral
        },
        MetricsRow {
            name: "Sharpe Ratio",
            value: format!("{:.2}", metrics.sharpe_ratio),
            is_positive: Some(metrics.sharpe_ratio > 0.0),
        },
        MetricsRow {
            name: "Max Drawdown",
            value: format_percent(metrics.max_drawdown, decimals),
            is_positive: Some(false),  // Drawdown is always "bad"
        },
        MetricsRow {
            name: "Win Rate",
            value: format_percent(metrics.win_rate, decimals),
            is_positive: Some(metrics.win_rate > 0.5),
        },
        MetricsRow {
            name: "Total Trades",
            value: metrics.total_trades.to_string(),
            is_positive: None,  // Neutral
        },
    ]
}

/// Creates a styled cell with color based on positive/negative
fn styled_cell(value: &str, is_positive: Option<bool>) -> Cell {
    let mut cell = Cell::new(value);
    match is_positive {
        Some(true) => cell = cell.fg(Color::Green),
        Some(false) => cell = cell.fg(Color::Red),
        None => {}  // No color for neutral values
    }
    cell
}

/// Prints metrics table to stdout
pub fn print_metrics_table(
    strategy: &BacktestMetrics,
    benchmark: Option<&BacktestMetrics>,
) {
    let table = render_metrics_table(strategy, benchmark, &MetricsTableConfig::default());
    println!("{}", table);
}

/// Creates a summary one-liner for quick display
pub fn metrics_summary(metrics: &BacktestMetrics) -> String {
    format!(
        "Return: {} | Sharpe: {:.2} | MaxDD: {} | Trades: {}",
        format_percent(metrics.total_return, 1),
        metrics.sharpe_ratio,
        format_percent(metrics.max_drawdown, 1),
        metrics.total_trades,
    )
}
```

**Tests:**
- `test_render_metrics_table_strategy_only` - single column output
- `test_render_metrics_table_with_benchmark` - comparison columns
- `test_render_metrics_table_with_diff` - difference column
- `test_metrics_summary` - one-liner format
- `test_color_coding` - positive/negative colors applied
- `test_with_real_backtest_metrics` - integration test with actual BacktestMetrics (NEW)

---

### Module: charts/monthly_heatmap (src/charts/monthly_heatmap.rs)

Monthly returns heatmap visualization.

```rust
//! Monthly returns heatmap

use crate::{config::HeatmapConfig, error::VizResult, colors::heatmap_color};
use plotters::prelude::*;

/// Monthly return data for heatmap
#[derive(Debug, Clone)]
pub struct MonthlyReturns {
    /// Years covered (e.g., [2020, 2021, 2022])
    pub years: Vec<i32>,
    /// Returns matrix [year_index][month_index] (0-11)
    /// Value is decimal return (0.05 = 5%)
    pub returns: Vec<[Option<f64>; 12]>,
}

impl MonthlyReturns {
    /// Creates MonthlyReturns from daily equity NAV data
    pub fn from_daily_equity(dates: &[i32], values: &[f64]) -> Self {
        todo!()
    }
    
    /// Gets return for specific year and month
    pub fn get(&self, year: i32, month: u32) -> Option<f64> {
        let year_idx = self.years.iter().position(|&y| y == year)?;
        self.returns.get(year_idx)?.get((month - 1) as usize)?.clone()
    }
    
    /// Calculates yearly totals
    pub fn yearly_totals(&self) -> Vec<(i32, f64)> {
        self.years.iter().zip(self.returns.iter()).map(|(&year, months)| {
            let total = months.iter()
                .filter_map(|&r| r)
                .fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
            (year, total)
        }).collect()
    }
}

/// Renders monthly returns heatmap
/// 
/// # Arguments
/// * `data` - Monthly returns data
/// * `output_path` - Path to save the chart
/// * `config` - Heatmap configuration
pub fn draw_monthly_heatmap(
    data: &MonthlyReturns,
    output_path: &str,
    config: &HeatmapConfig,
) -> VizResult<()> {
    todo!()
}

/// Renders heatmap with default config
pub fn draw_monthly_heatmap_default(
    data: &MonthlyReturns,
    output_path: &str,
) -> VizResult<()> {
    draw_monthly_heatmap(data, output_path, &HeatmapConfig::default())
}
```

**Tests:**
- `test_monthly_returns_from_daily` - correct aggregation
- `test_monthly_returns_get` - retrieval works
- `test_yearly_totals` - correct compounding
- `test_draw_monthly_heatmap` - renders without error

---

### Module: charts/rolling_sharpe (src/charts/rolling_sharpe.rs)

Rolling Sharpe ratio line chart.

```rust
//! Rolling Sharpe ratio visualization

use crate::{config::ChartConfig, error::{VizError, VizResult}, colors::*};
use plotters::prelude::*;

/// Rolling metric data point
#[derive(Debug, Clone, Copy)]
pub struct RollingPoint {
    pub date: i32,
    pub value: f64,
}

/// Calculates rolling Sharpe ratio with Option<f64> for date alignment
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
    
    if returns.len() < window {
        return Ok(vec![None; returns.len()]);
    }
    
    let daily_rf = risk_free_rate / 252.0;
    let annualization = (252.0_f64).sqrt();
    
    // Pad with None for first (window - 1) values
    let mut result: Vec<Option<f64>> = vec![None; window - 1];
    
    // Calculate rolling values
    let rolling: Vec<Option<f64>> = returns.windows(window).map(|w| {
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
    }).collect();
    
    result.extend(rolling);
    Ok(result)
}

/// Legacy function returning f64 directly (NaN for missing values)
/// Prefer `calculate_rolling_sharpe` for proper Option handling.
pub fn calculate_rolling_sharpe_nan(
    returns: &[f64],
    window: usize,
    risk_free_rate: f64,
) -> Vec<f64> {
    calculate_rolling_sharpe(returns, window, risk_free_rate)
        .into_iter()
        .map(|v| v.unwrap_or(f64::NAN))
        .collect()
}

/// Renders rolling Sharpe ratio chart
pub fn draw_rolling_sharpe(
    data: &[RollingPoint],
    benchmark: Option<&[RollingPoint]>,
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<()> {
    todo!()
}

/// Calculates rolling volatility (annualized)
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
pub fn calculate_rolling_volatility(
    returns: &[f64],
    window: usize,
) -> VizResult<Vec<f64>> {
    // Validate: no NaN/Inf allowed
    if returns.iter().any(|&v| !v.is_finite()) {
        return Err(VizError::InvalidData {
            message: "Returns contain NaN or Inf - fix upstream calculation".to_string(),
        });
    }
    
    let annualization = (252.0_f64).sqrt();
    
    let result = returns.windows(window).map(|w| {
        let mean = w.iter().sum::<f64>() / window as f64;
        let variance = w.iter().map(|&r| (r - mean).powi(2)).sum::<f64>() / window as f64;
        variance.sqrt() * annualization
    }).collect();
    
    Ok(result)
}
```

**Tests:**
- `test_calculate_rolling_sharpe` - correct calculation
- `test_rolling_sharpe_with_risk_free` - risk-free rate adjustment
- `test_calculate_rolling_volatility` - correct volatility
- `test_draw_rolling_sharpe` - renders without error

---

### Module: charts/trade_markers (src/charts/trade_markers.rs)

Trade entry/exit markers on price chart. Uses `krx_data::OHLCV` directly for price data.

```rust
//! Trade markers visualization
//!
//! Uses krx_data::OHLCV directly for background chart data.

use crate::{config::ChartConfig, error::VizResult, colors::*};
use krx_data::OHLCV;
use plotters::prelude::*;

/// Trade type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeType {
    Buy,
    Sell,
}

/// Trade marker data
#[derive(Debug, Clone)]
pub struct TradeMarker {
    pub date: i32,
    pub price: i64,
    pub trade_type: TradeType,
    pub quantity: Option<i64>,
    pub label: Option<String>,
}

/// Price data for background chart (internal representation)
/// 
/// Prefer using `From<&OHLCV>` conversion or passing `&[OHLCV]` directly.
#[derive(Debug, Clone, Copy)]
pub struct PricePoint {
    pub date: i32,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
}

/// Convert from krx_data::OHLCV to PricePoint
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

impl From<OHLCV> for PricePoint {
    fn from(ohlcv: OHLCV) -> Self {
        Self::from(&ohlcv)
    }
}

/// Renders price chart with trade markers using OHLCV data directly
/// 
/// # Arguments
/// * `ohlcv` - OHLCV data from krx_data
/// * `trades` - Trade markers to overlay
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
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
/// # Arguments
/// * `prices` - OHLC price data
/// * `trades` - Trade markers to overlay
/// * `output_path` - Path to save the chart
/// * `config` - Chart configuration
pub fn draw_trade_markers(
    prices: &[PricePoint],
    trades: &[TradeMarker],
    output_path: &str,
    config: &ChartConfig,
) -> VizResult<()> {
    todo!()
}

/// Marker symbols
pub const BUY_MARKER: char = '▲';
pub const SELL_MARKER: char = '▼';

/// Returns marker color based on trade type
pub fn marker_color(trade_type: TradeType) -> RGBColor {
    match trade_type {
        TradeType::Buy => PROFIT_GREEN,
        TradeType::Sell => LOSS_RED,
    }
}
```

**Tests:**
- `test_draw_trade_markers` - renders without error
- `test_draw_trade_markers_ohlcv` - renders from OHLCV data directly (NEW)
- `test_marker_color` - correct colors for buy/sell
- `test_trade_markers_empty_trades` - handles no trades
- `test_trade_markers_with_labels` - labels appear
- `test_price_point_from_ohlcv` - conversion test (NEW)

---

### Module: adapters (src/adapters.rs)

Type conversion adapters from krx-backtest-core and krx-data types to visualization types.

```rust
//! Adapters for converting backtest types to visualization types
//!
//! This module provides zero-copy or minimal-allocation conversions from
//! krx-backtest-core and krx-data types to krx-viz chart inputs.

use crate::charts::{
    drawdown::DrawdownPoint,
    equity_curve::EquityPoint,
    monthly_heatmap::MonthlyReturns,
    rolling_sharpe::RollingPoint,
    trade_markers::PricePoint,
};
use crate::error::VizResult;
use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_data::OHLCV;

// ============================================================================
// BacktestMetrics → Terminal Table Rows
// ============================================================================

/// Converts BacktestMetrics to terminal table rows
/// 
/// Returns self-contained (metric name, formatted value) pairs.
/// This is used internally by metrics_table.rs but exposed for custom formatting.
pub fn metrics_to_table_rows(metrics: &BacktestMetrics) -> Vec<(&'static str, String)> {
    vec![
        ("Total Return", format!("{:.2}%", metrics.total_return * 100.0)),
        ("Annualized Return", format!("{:.2}%", metrics.annualized_return * 100.0)),
        ("Volatility", format!("{:.2}%", metrics.volatility * 100.0)),
        ("Sharpe Ratio", format!("{:.2}", metrics.sharpe_ratio)),
        ("Sortino Ratio", format!("{:.2}", metrics.sortino_ratio)),
        ("Calmar Ratio", format!("{:.2}", metrics.calmar_ratio)),
        ("Max Drawdown", format!("{:.2}%", metrics.max_drawdown * 100.0)),
        ("Win Rate", format!("{:.2}%", metrics.win_rate * 100.0)),
        ("Total Trades", metrics.total_trades.to_string()),
    ]
}

// ============================================================================
// CrossSectionalResult → Derived Series
// ============================================================================

/// Extracts equity curve points from CrossSectionalResult
/// 
/// # Arguments
/// * `result` - Cross-sectional backtest result
/// * `initial_capital` - Optional initial capital in KRW for scaling (None = use normalized NAV)
/// 
/// # Returns
/// Points with value as normalized NAV (or scaled to initial_capital if provided)
pub fn cross_sectional_to_equity_curve(
    result: &CrossSectionalResult,
    initial_capital: Option<f64>,
) -> Vec<EquityPoint> {
    let scale = initial_capital.unwrap_or(1.0);
    result.dates.iter()
        .zip(result.equity_curve.iter())
        .map(|(&date, &value)| EquityPoint {
            date,
            value: value * scale,  // Unit-preserving: NAV * 1.0 = NAV, NAV * 1M = KRW
        })
        .collect()
}

/// Extracts drawdown points from CrossSectionalResult
pub fn cross_sectional_to_drawdowns(
    result: &CrossSectionalResult,
) -> Vec<DrawdownPoint> {
    result.dates.iter()
        .zip(result.drawdowns.iter())
        .map(|(&date, &drawdown)| DrawdownPoint { date, drawdown })
        .collect()
}

/// Calculates rolling Sharpe from CrossSectionalResult returns
/// 
/// # Arguments
/// * `result` - Cross-sectional backtest result
/// * `window` - Rolling window size (default: 252 for annual)
/// 
/// # Returns
/// * `Vec<RollingPoint>` - Rolling Sharpe values with None padding for initial window
pub fn cross_sectional_to_rolling_sharpe(
    result: &CrossSectionalResult,
    window: usize,
) -> Vec<Option<RollingPoint>> {
    let returns = &result.daily_returns;
    let dates = &result.dates;
    
    // Pad with None for first (window - 1) values to maintain date alignment
    let mut rolling = vec![None; window.saturating_sub(1)];
    
    if returns.len() >= window {
        for i in (window - 1)..returns.len() {
            let window_returns = &returns[(i + 1 - window)..=i];
            let mean = window_returns.iter().sum::<f64>() / window as f64;
            let variance = window_returns.iter()
                .map(|&r| (r - mean).powi(2))
                .sum::<f64>() / window as f64;
            let std = variance.sqrt();
            let sharpe = if std > 0.0 {
                (mean / std) * (252.0_f64).sqrt()
            } else {
                0.0
            };
            rolling.push(Some(RollingPoint {
                date: dates[i],
                value: sharpe,
            }));
        }
    }
    
    rolling
}

/// Calculates monthly returns from CrossSectionalResult
pub fn cross_sectional_to_monthly_returns(
    result: &CrossSectionalResult,
) -> MonthlyReturns {
    MonthlyReturns::from_daily_equity(&result.dates, &result.equity_curve)
}

// ============================================================================
// OHLCV[] → Trade Marker Background Chart
// ============================================================================

/// Converts OHLCV slice to PricePoints for trade marker charts
pub fn ohlcv_to_price_points(ohlcv: &[OHLCV]) -> Vec<PricePoint> {
    ohlcv.iter().map(PricePoint::from).collect()
}

// ============================================================================
// Validation Helpers
// ============================================================================

/// Validates that dates are sorted in ascending order
pub fn validate_date_order(dates: &[i32]) -> VizResult<()> {
    for window in dates.windows(2) {
        if window[0] >= window[1] {
            return Err(crate::error::VizError::InvalidData {
                message: format!(
                    "Dates must be sorted ascending: {} >= {}",
                    window[0], window[1]
                ),
            });
        }
    }
    Ok(())
}
```

**Tests:**
- `test_metrics_to_table_rows` - all metrics present
- `test_cross_sectional_to_equity_curve` - correct conversion
- `test_cross_sectional_to_drawdowns` - correct conversion
- `test_cross_sectional_to_rolling_sharpe` - padding maintained
- `test_cross_sectional_to_monthly_returns` - aggregation correct
- `test_ohlcv_to_price_points` - OHLCV conversion
- `test_validate_date_order_valid` - passes for sorted dates
- `test_validate_date_order_invalid` - rejects unsorted dates

---

### Module: render (src/render.rs)

Shared rendering utilities for all chart types.

```rust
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
use plotters::prelude::*;
use plotters::style::text_anchor::{HPos, Pos, VPos};

// ============================================================================
// Font Selection (CI-safe with ab_glyph)
// ============================================================================

/// Default font family for labels
/// Uses built-in font via ab_glyph feature (no system fonts required)
pub const DEFAULT_FONT: &str = "sans-serif";

/// Font size constants
pub const TITLE_FONT_SIZE: u32 = 24;
pub const AXIS_FONT_SIZE: u32 = 14;
pub const LABEL_FONT_SIZE: u32 = 12;
pub const LEGEND_FONT_SIZE: u32 = 12;

/// Creates a font style for titles
pub fn title_font() -> TextStyle<'static> {
    (DEFAULT_FONT, TITLE_FONT_SIZE)
        .into_font()
        .color(&TEXT_DARK)
}

/// Creates a font style for axis labels
pub fn axis_font() -> TextStyle<'static> {
    (DEFAULT_FONT, AXIS_FONT_SIZE)
        .into_font()
        .color(&TEXT_DARK)
}

/// Creates a font style for data labels
pub fn label_font() -> TextStyle<'static> {
    (DEFAULT_FONT, LABEL_FONT_SIZE)
        .into_font()
        .color(&TEXT_DARK)
}

// ============================================================================
// Mesh Configuration
// ============================================================================

/// Standard mesh configuration for consistency
pub struct MeshConfig {
    pub x_labels: usize,
    pub y_labels: usize,
    pub x_desc: Option<String>,
    pub y_desc: Option<String>,
    pub light_line_style: ShapeStyle,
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
    pub fn with_x_desc(mut self, desc: impl Into<String>) -> Self {
        self.x_desc = Some(desc.into());
        self
    }
    
    pub fn with_y_desc(mut self, desc: impl Into<String>) -> Self {
        self.y_desc = Some(desc.into());
        self
    }
}

/// Configures chart mesh with standard styling
pub fn configure_mesh<'a, DB: DrawingBackend, X: Ranged, Y: Ranged>(
    chart: &mut ChartContext<'a, DB, Cartesian2d<X, Y>>,
    config: &MeshConfig,
) -> Result<(), DrawingAreaError<DB::ErrorType>>
where
    X::ValueType: std::fmt::Debug,
    Y::ValueType: std::fmt::Debug,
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
#[derive(Debug, Clone, Copy, Default)]
pub enum LegendPosition {
    #[default]
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl LegendPosition {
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
pub struct LegendConfig {
    pub position: LegendPosition,
    pub background: RGBColor,
    pub border: RGBColor,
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

/// Configures legend with standard styling
pub fn configure_legend<'a, DB: DrawingBackend, CT: CoordTranslate>(
    chart: &mut ChartContext<'a, DB, CT>,
    config: &LegendConfig,
) -> Result<(), DrawingAreaError<DB::ErrorType>> {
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
pub fn format_y_axis_krw(value: &i64) -> String {
    crate::format::format_krw(*value)
}

/// Format Y-axis values for percentages
pub fn format_y_axis_percent(value: &f64) -> String {
    crate::format::format_percent(*value, 1)
}

/// Format X-axis values for dates (YYYYMMDD)
pub fn format_x_axis_date(value: &i32) -> String {
    crate::format::format_date_iso(*value)
}

// ============================================================================
// Backend Selection Helper
// ============================================================================

/// Creates appropriate drawing backend based on output format
/// 
/// # Arguments
/// * `output_path` - Path to output file
/// * `config` - Chart configuration with format and size
/// 
/// # Returns
/// * Configured drawing area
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
pub fn draw_zero_line<DB: DrawingBackend, X: Ranged, Y: Ranged>(
    chart: &mut ChartContext<'_, DB, Cartesian2d<X, Y>>,
    x_range: std::ops::Range<X::ValueType>,
) -> Result<(), DrawingAreaError<DB::ErrorType>>
where
    X::ValueType: Clone,
    Y::ValueType: From<f64>,
{
    // Draw horizontal line at y=0
    // Implementation depends on specific chart type
    Ok(())
}
```

**Tests:**
- `test_title_font` - correct size and color
- `test_mesh_config_default` - sensible defaults
- `test_legend_position` - all positions work
- `test_format_y_axis_krw` - Korean formatting
- `test_format_y_axis_percent` - percentage formatting
- `test_format_x_axis_date` - ISO date formatting
- `test_create_drawing_area_png` - PNG backend creation
- `test_create_drawing_area_svg` - SVG backend creation
- `test_create_drawing_area_disabled_feature` - proper error for disabled features

---

### Module: report (src/report.rs)

BacktestReport combining all visualizations into a comprehensive output.

```rust
//! Backtest report generation
//!
//! Combines multiple chart types into a cohesive report output.

use crate::charts::{
    drawdown::draw_drawdown_default,
    equity_curve::draw_equity_curve_png,
    metrics_table::print_metrics_table,
    monthly_heatmap::draw_monthly_heatmap_default,
    rolling_sharpe::draw_rolling_sharpe,
    trade_markers::draw_trade_markers_ohlcv,
};
use crate::adapters::{
    cross_sectional_to_drawdowns,
    cross_sectional_to_equity_curve,
    cross_sectional_to_monthly_returns,
    cross_sectional_to_rolling_sharpe,
};
use crate::config::ChartConfig;
use crate::error::VizResult;
use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_data::OHLCV;
use std::path::Path;

/// Report output options
#[derive(Debug, Clone)]
pub struct ReportConfig {
    /// Output directory for generated files
    pub output_dir: String,
    /// Base filename prefix
    pub prefix: String,
    /// Generate PNG charts
    pub generate_png: bool,
    /// Generate SVG charts
    pub generate_svg: bool,
    /// Print terminal table
    pub print_terminal: bool,
    /// Charts to include
    pub include: ReportCharts,
}

/// Which charts to include in report
#[derive(Debug, Clone, Default)]
pub struct ReportCharts {
    pub equity_curve: bool,
    pub drawdown: bool,
    pub monthly_heatmap: bool,
    pub rolling_sharpe: bool,
    pub trade_markers: bool,
    pub metrics_table: bool,
}

impl ReportCharts {
    /// Include all charts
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

/// Backtest report builder
pub struct BacktestReport<'a> {
    metrics: &'a BacktestMetrics,
    cross_sectional: Option<&'a CrossSectionalResult>,
    ohlcv: Option<&'a [OHLCV]>,
    benchmark_metrics: Option<&'a BacktestMetrics>,
    config: ReportConfig,
}

impl<'a> BacktestReport<'a> {
    /// Create new report from BacktestMetrics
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
    pub fn with_cross_sectional(mut self, result: &'a CrossSectionalResult) -> Self {
        self.cross_sectional = Some(result);
        self
    }
    
    /// Add OHLCV data for trade markers
    pub fn with_ohlcv(mut self, ohlcv: &'a [OHLCV]) -> Self {
        self.ohlcv = Some(ohlcv);
        self
    }
    
    /// Add benchmark for comparison
    pub fn with_benchmark(mut self, benchmark: &'a BacktestMetrics) -> Self {
        self.benchmark_metrics = Some(benchmark);
        self
    }
    
    /// Set custom config
    pub fn with_config(mut self, config: ReportConfig) -> Self {
        self.config = config;
        self
    }
    
    /// Generate the report
    pub fn generate(self) -> VizResult<GeneratedReport> {
        let output_dir = Path::new(&self.config.output_dir);
        std::fs::create_dir_all(output_dir)?;
        
        let mut generated = GeneratedReport {
            output_dir: self.config.output_dir.clone(),
            files: Vec::new(),
        };
        
        // Generate metrics table
        if self.config.include.metrics_table && self.config.print_terminal {
            print_metrics_table(self.metrics, self.benchmark_metrics);
        }
        
        // Generate charts from cross-sectional result
        if let Some(cs) = self.cross_sectional {
            if self.config.include.equity_curve {
                let path = output_dir.join(format!("{}_equity.png", self.config.prefix));
                let equity = cross_sectional_to_equity_curve(cs, None);  // Use normalized NAV
                draw_equity_curve_png(&equity, None, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }
            
            if self.config.include.drawdown {
                let path = output_dir.join(format!("{}_drawdown.png", self.config.prefix));
                let drawdowns = cross_sectional_to_drawdowns(cs);
                draw_drawdown_default(&drawdowns, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }
            
            if self.config.include.monthly_heatmap {
                let path = output_dir.join(format!("{}_monthly.png", self.config.prefix));
                let monthly = cross_sectional_to_monthly_returns(cs);
                draw_monthly_heatmap_default(&monthly, path.to_str().unwrap())?;
                generated.files.push(path.to_string_lossy().into());
            }
            
            if self.config.include.rolling_sharpe {
                let path = output_dir.join(format!("{}_rolling_sharpe.png", self.config.prefix));
                let rolling = cross_sectional_to_rolling_sharpe(cs, 252);
                let points: Vec<_> = rolling.into_iter().flatten().collect();
                draw_rolling_sharpe(&points, None, path.to_str().unwrap(), &ChartConfig::default())?;
                generated.files.push(path.to_string_lossy().into());
            }
        }
        
        Ok(generated)
    }
}

/// Result of report generation
#[derive(Debug)]
pub struct GeneratedReport {
    pub output_dir: String,
    pub files: Vec<String>,
}

impl GeneratedReport {
    /// Get count of generated files
    pub fn file_count(&self) -> usize {
        self.files.len()
    }
}
```

**Tests:**
- `test_report_config_defaults` - sensible defaults
- `test_report_charts_all` - all charts enabled
- `test_report_charts_essential` - minimal set
- `test_backtest_report_builder` - builder pattern
- `test_generate_report_creates_directory` - output dir created
- `test_generate_report_files` - expected files created

---

### Module: lib.rs (src/lib.rs)

Public API and module organization.

```rust
//! krx-viz: Korean Stock Backtesting Visualization
//!
//! High-performance visualization library for Korean stock market backtesting.
//!
//! # Features
//! - Equity curve visualization
//! - Drawdown analysis charts
//! - Monthly returns heatmap
//! - Rolling performance metrics
//! - Trade marker overlays
//! - Terminal-based metrics tables
//! - Full backtest reports
//!
//! # Integration with krx-backtest-core
//! Uses `BacktestMetrics` and `CrossSectionalResult` directly via adapters.
//!
//! # Korean Localization
//! - Number formatting with 만/억/조 units
//! - Won (₩) currency symbol
//! - Korean date formatting
//!
//! # Example
//! ```rust,ignore
//! use krx_viz::prelude::*;
//! use krx_backtest_core::BacktestMetrics;
//!
//! // Direct usage with BacktestMetrics
//! let metrics: BacktestMetrics = run_backtest(...);
//! print_metrics_table(&metrics, None);
//!
//! // Or use the report builder
//! BacktestReport::new(&metrics)
//!     .with_cross_sectional(&result)
//!     .generate()?;
//! ```

pub mod adapters;
pub mod charts;
pub mod colors;
pub mod config;
pub mod error;
pub mod format;
pub mod render;
pub mod report;

/// Prelude for convenient imports
pub mod prelude {
    pub use crate::adapters::*;
    pub use crate::colors::*;
    pub use crate::config::*;
    pub use crate::error::{VizError, VizResult};
    pub use crate::format::*;
    pub use crate::render::{MeshConfig, LegendConfig, LegendPosition};
    pub use crate::report::{BacktestReport, ReportConfig, ReportCharts, GeneratedReport};
    pub use crate::charts::{
        equity_curve::{EquityPoint, draw_equity_curve, draw_equity_curve_png, draw_equity_curve_svg},
        drawdown::{DrawdownPoint, draw_drawdown, calculate_drawdowns},
        metrics_table::{render_metrics_table, print_metrics_table},
        monthly_heatmap::{MonthlyReturns, draw_monthly_heatmap},
        rolling_sharpe::{RollingPoint, calculate_rolling_sharpe, draw_rolling_sharpe},
        trade_markers::{TradeMarker, TradeType, PricePoint, draw_trade_markers, draw_trade_markers_ohlcv},
    };
    
    // Re-export from sibling crates for convenience
    pub use krx_backtest_core::BacktestMetrics;
    pub use krx_data::OHLCV;
}

// Re-exports for convenience
pub use charts::equity_curve::draw_equity_curve_png;
pub use charts::drawdown::draw_drawdown;
pub use charts::metrics_table::print_metrics_table;
pub use report::BacktestReport;
```

---

### Module: charts/mod.rs (src/charts/mod.rs)

```rust
//! Chart modules

pub mod equity_curve;
pub mod drawdown;
pub mod metrics_table;
pub mod monthly_heatmap;
pub mod rolling_sharpe;
pub mod trade_markers;
```

---

## Implementation Tasks

### Phase 1: Foundation (Parallelizable: Tasks 2-4)

- [x] **Task 1**: Create crate skeleton with Cargo.toml and module structure
  - Size: S (Small)
  - Parallelizable: N/A (must be first)
  - Files: Cargo.toml, src/lib.rs, src/charts/mod.rs
  - Acceptance: `cargo check` passes

- [x] **Task 2**: Implement colors module with Okabe-Ito palette
  - Size: S (Small)
  - Parallelizable: YES (with Tasks 3, 4)
  - Files: src/colors.rs
  - Acceptance: All color constants defined, helper functions work, 4 tests pass

- [x] **Task 3**: Implement format module with Korean localization
  - Size: M (Medium) - now includes TradingDate newtype and 조 unit
  - Parallelizable: YES (with Tasks 2, 4)
  - Files: src/format.rs
  - Acceptance: format_krw with 조/억/만, TradingDate validation, parse_date returns VizResult, 12 tests pass

- [x] **Task 4**: Implement error module with VizError enum
  - Size: S (Small)
  - Parallelizable: YES (with Tasks 2, 3)
  - Files: src/error.rs
  - Acceptance: All error variants defined, Display/Error traits work, 2 tests pass

- [x] **Task 5**: Implement config module with ChartConfig structs
  - Size: S (Small)
  - Parallelizable: NO (depends on Task 2 for colors)
  - Files: src/config.rs
  - Acceptance: All config structs with builder patterns, 4 tests pass

### Phase 1.5: Shared Infrastructure (Must complete before Phase 2)

- [x] **Task 5.5**: Implement render module with shared utilities
  - Size: M (Medium)
  - Parallelizable: NO (depends on Tasks 2, 5 for colors and config)
  - Files: src/render.rs
  - Dependencies: colors.rs, config.rs
  - Acceptance:
    - Font selection with ab_glyph (CI-safe, no system fonts)
    - MeshConfig with standard grid styling
    - LegendConfig with position options
    - Axis formatting helpers (KRW, percent, date)
    - Backend selection helper with feature gates
    - 9 tests pass

- [x] **Task 5.6**: Implement adapters module for type conversions
  - Size: M (Medium)
  - Parallelizable: YES (with Task 5.5, after Phase 1)
  - Files: src/adapters.rs
  - Dependencies: error.rs, charts/* (for type imports)
  - Acceptance:
    - `metrics_to_table_rows(&BacktestMetrics)` → terminal rows
    - `cross_sectional_to_equity_curve(&CrossSectionalResult)` → EquityPoint[]
    - `cross_sectional_to_drawdowns(&CrossSectionalResult)` → DrawdownPoint[]
    - `cross_sectional_to_rolling_sharpe(&CrossSectionalResult, window)` → Option<RollingPoint>[]
    - `cross_sectional_to_monthly_returns(&CrossSectionalResult)` → MonthlyReturns
    - `ohlcv_to_price_points(&[OHLCV])` → PricePoint[]
    - `validate_date_order(&[i32])` → VizResult<()>
    - 8 tests pass

### Phase 2: Core Charts (Parallelizable: Tasks 6-8)
**Note:** All chart tasks must use shared utilities from render.rs (Task 5.5)

- [x] **Task 6**: Implement equity_curve chart with plotters
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 7, 8)
  - Files: src/charts/equity_curve.rs
  - Dependencies: render.rs for mesh/legend/axis config
  - Acceptance: PNG/SVG output, benchmark overlay, Korean Y-axis labels, 6 tests pass

- [x] **Task 7**: Implement drawdown chart with plotters
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 6, 8)
  - Files: src/charts/drawdown.rs
  - Dependencies: render.rs for mesh/legend config
  - Acceptance: Area fill, max drawdown highlight, calculate_drawdowns returns VizResult, handles empty input, 4 tests pass

- [x] **Task 8**: Implement metrics_table with comfy-table (uses BacktestMetrics directly)
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 6, 7)
  - Files: src/charts/metrics_table.rs
  - Dependencies: krx-backtest-core::BacktestMetrics
  - Acceptance: Terminal output, color coding, comparison mode, accepts &BacktestMetrics directly (no DisplayMetrics), 6 tests pass

### Phase 3: Advanced Charts (Parallelizable: Tasks 9-11)
**Note:** All chart tasks must use shared utilities from render.rs (Task 5.5)

- [x] **Task 9**: Implement monthly_heatmap chart
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 10, 11)
  - Files: src/charts/monthly_heatmap.rs
  - Dependencies: render.rs for mesh/legend config
  - Acceptance: Grid layout, color scaling, value annotations, 4 tests pass

- [x] **Task 10**: Implement rolling_sharpe chart with Option padding
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 9, 11)
  - Files: src/charts/rolling_sharpe.rs
  - Dependencies: render.rs for mesh/legend config
  - Acceptance: Rolling calculation returns `Vec<Option<f64>>` for date alignment, multi-line chart, 4 tests pass

- [x] **Task 11**: Implement trade_markers overlay with OHLCV support
  - Size: M (Medium)
  - Parallelizable: YES (with Tasks 9, 10)
  - Files: src/charts/trade_markers.rs
  - Dependencies: render.rs for mesh/legend config, krx_data::OHLCV
  - Acceptance: Buy/sell markers, candlestick background, `draw_trade_markers_ohlcv(&[OHLCV])` function, `From<&OHLCV>` for PricePoint, 6 tests pass

### Phase 4: Integration & Polish

- [x] **Task 12**: Implement BacktestReport module (architecture component)
  - Size: M (Medium)
  - Parallelizable: NO (depends on Tasks 5.5, 5.6, 6-11)
  - Files: src/report.rs
  - Dependencies: adapters.rs, render.rs, all chart modules
  - Acceptance:
    - ReportConfig with output options
    - ReportCharts for selective chart generation
    - BacktestReport builder accepting &BacktestMetrics
    - `.with_cross_sectional(&CrossSectionalResult)` for derived charts
    - `.with_ohlcv(&[OHLCV])` for trade markers
    - `.generate()` creates directory and outputs all enabled charts
    - 6 tests pass

- [x] **Task 13**: Add comprehensive integration tests
  - Size: L (Large)
  - Parallelizable: NO (depends on Task 12)
  - Files: tests/integration_tests.rs
  - Acceptance: End-to-end tests with real-ish data, all edge cases covered

- [x] **Task 14**: Create examples and update workspace docs
  - Size: M (Medium)
  - Parallelizable: NO (depends on Task 13)
  - Files: examples/basic_charts.rs, examples/full_report.rs, README update
  - Acceptance: Examples run successfully, README shows usage

---

## Test Plan

### Unit Tests (Per Module)
| Module | Test Count | Coverage Target |
|--------|-----------|-----------------|
| colors | 4 | 100% |
| format | 12 | 100% |
| error | 2 | 100% |
| config | 4 | 90% |
| render | 9 | 90% |
| adapters | 8 | 90% |
| equity_curve | 6 | 85% |
| drawdown | 4 | 85% |
| metrics_table | 6 | 85% |
| monthly_heatmap | 4 | 85% |
| rolling_sharpe | 4 | 85% |
| trade_markers | 6 | 85% |
| report | 6 | 85% |
| **Total** | **75** | **~90%** |

### Smoke Render Tests (NEW - Critical for CI)
Each chart must have a smoke test per backend:
1. `test_equity_curve_png_smoke` - renders valid PNG
2. `test_equity_curve_svg_smoke` - renders valid SVG
3. `test_drawdown_png_smoke` - renders valid PNG
4. `test_drawdown_svg_smoke` - renders valid SVG
5. `test_monthly_heatmap_png_smoke` - renders valid PNG
6. `test_rolling_sharpe_png_smoke` - renders valid PNG
7. `test_trade_markers_png_smoke` - renders valid PNG

### NaN/Inf Handling Tests (NEW)
1. `test_calculate_drawdowns_with_nan` - rejects NaN input with VizError::InvalidData
2. `test_rolling_sharpe_with_inf` - rejects Inf in returns with VizError::InvalidData
3. `test_equity_curve_with_nan` - rejects NaN with VizError::InvalidData

### Empty Input Transform Tests (NEW - Must Not Panic)
1. `test_calculate_drawdowns_empty` - returns VizError::EmptyData
2. `test_rolling_sharpe_empty` - returns empty Vec
3. `test_monthly_returns_empty` - handles gracefully
4. `test_cross_sectional_to_equity_curve_empty` - returns empty Vec
5. `test_ohlcv_to_price_points_empty` - returns empty Vec

### Font Determinism Note for CI
> **IMPORTANT**: Charts use `ab_glyph` feature for font rendering.
> This ensures deterministic output across CI environments without requiring
> system fonts. Visual regression tests should have some tolerance for
> minor anti-aliasing differences between platforms.

### Integration Tests
1. Full report generation with sample data
2. Large dataset performance (10,000+ points)
3. Edge cases: empty data, single point, all negative returns
4. Output format verification (PNG valid, SVG valid)
5. Adapter conversion accuracy tests
6. Cross-platform font consistency verification

### Visual Regression Tests
- Compare generated charts against reference images
- Tolerance for minor rendering differences (platform-specific anti-aliasing)
- Use perceptual diff, not pixel-perfect comparison

---

## Future Enhancements (v2.0)

1. **Interactive HTML Export** (Charming/Plotly)
   - Zoom, pan, hover tooltips
   - Responsive design

2. **WebAssembly Support**
   - Client-side rendering in browser
   - Integration with web dashboards

3. **Additional Charts**
   - Returns distribution histogram
   - Yearly returns bar chart
   - Sector exposure pie chart
   - Correlation matrix

4. **Terminal UI Mode** (ratatui)
   - Real-time updating charts
   - Keyboard navigation

5. **PDF Report Generation**
   - Multi-page professional reports
   - Korean PDF font support
