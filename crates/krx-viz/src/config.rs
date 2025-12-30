//! Chart configuration types
//!
//! This module provides configuration structures for all chart types in krx-viz.
//! Each chart type has a dedicated config struct with sensible defaults and
//! builder patterns for customization.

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
    #[inline]
    pub fn extension(&self) -> &'static str {
        match self {
            OutputFormat::Png => "png",
            OutputFormat::Svg => "svg",
        }
    }
}

/// Chart dimensions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartSize {
    pub width: u32,
    pub height: u32,
}

impl Default for ChartSize {
    fn default() -> Self {
        Self {
            width: 1200,
            height: 800,
        }
    }
}

impl ChartSize {
    #[inline]
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    #[inline]
    pub fn wide() -> Self {
        Self {
            width: 1600,
            height: 900,
        }
    }

    #[inline]
    pub fn square() -> Self {
        Self {
            width: 800,
            height: 800,
        }
    }

    #[inline]
    pub fn thumbnail() -> Self {
        Self {
            width: 400,
            height: 300,
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_format_extension() {
        assert_eq!(OutputFormat::Png.extension(), "png");
        assert_eq!(OutputFormat::Svg.extension(), "svg");

        assert_eq!(OutputFormat::default(), OutputFormat::Png);
    }

    #[test]
    fn test_chart_size_presets() {
        let default = ChartSize::default();
        assert_eq!(default.width, 1200);
        assert_eq!(default.height, 800);

        let wide = ChartSize::wide();
        assert_eq!(wide.width, 1600);
        assert_eq!(wide.height, 900);
        assert!(wide.width > wide.height);

        let square = ChartSize::square();
        assert_eq!(square.width, 800);
        assert_eq!(square.height, 800);
        assert_eq!(square.width, square.height);

        let thumbnail = ChartSize::thumbnail();
        assert_eq!(thumbnail.width, 400);
        assert_eq!(thumbnail.height, 300);
        assert!(thumbnail.width < default.width);
        assert!(thumbnail.height < default.height);

        let custom = ChartSize::new(640, 480);
        assert_eq!(custom.width, 640);
        assert_eq!(custom.height, 480);
    }

    #[test]
    fn test_chart_config_builder() {
        let config = ChartConfig::default()
            .with_title("Test Chart")
            .with_size(ChartSize::wide())
            .with_format(OutputFormat::Svg)
            .without_grid()
            .without_legend();

        assert_eq!(config.title, Some("Test Chart".to_string()));
        assert_eq!(config.size, ChartSize::wide());
        assert_eq!(config.format, OutputFormat::Svg);
        assert!(!config.show_grid);
        assert!(!config.show_legend);
    }

    #[test]
    fn test_config_defaults() {
        let chart = ChartConfig::default();
        assert_eq!(chart.size, ChartSize::default());
        assert_eq!(chart.format, OutputFormat::Png);
        assert!(chart.title.is_none());
        assert!(chart.show_grid);
        assert!(chart.show_legend);
        assert_eq!(chart.background_color, BACKGROUND);
        assert_eq!(chart.margin, 10);
        assert_eq!(chart.label_area_size, 50);

        let equity = EquityCurveConfig::default();
        assert_eq!(
            equity.base.title,
            Some("수익률 곡선 (Equity Curve)".to_string())
        );
        assert_eq!(equity.strategy_color, STRATEGY_ORANGE);
        assert_eq!(equity.benchmark_color, BENCHMARK_BLUE);
        assert_eq!(equity.line_width, 2);
        assert!(equity.show_benchmark);

        let drawdown = DrawdownConfig::default();
        assert_eq!(drawdown.base.title, Some("낙폭 (Drawdown)".to_string()));
        assert_eq!(drawdown.fill_color, DRAWDOWN_FILL);
        assert_eq!(drawdown.line_color, DRAWDOWN_LINE);
        assert!((drawdown.fill_alpha - 0.5).abs() < 0.001);

        let heatmap = HeatmapConfig::default();
        assert_eq!(
            heatmap.base.title,
            Some("월별 수익률 (Monthly Returns)".to_string())
        );
        assert_eq!(heatmap.base.size, ChartSize::new(1000, 600));
        assert_eq!(heatmap.positive_color, PROFIT_GREEN);
        assert_eq!(heatmap.negative_color, LOSS_RED);
        assert_eq!(heatmap.cell_padding, 2);
        assert!(heatmap.show_values);

        let metrics = MetricsTableConfig::default();
        assert!(metrics.show_benchmark);
        assert!(metrics.show_difference);
        assert_eq!(metrics.decimal_places, 2);
    }
}
