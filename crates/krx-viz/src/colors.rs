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

/// Returns (color, alpha) for heatmaps. Alpha = 0.2 + 0.8 * (|value| / max_abs).min(1.0)
pub fn heatmap_color(value: f64, max_abs: f64) -> (RGBColor, f64) {
    let intensity = (value.abs() / max_abs).min(1.0);
    let color = if value >= 0.0 { PROFIT_GREEN } else { LOSS_RED };
    (color, 0.2 + 0.8 * intensity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_return_color_positive() {
        assert_eq!(return_color(0.05), PROFIT_GREEN);
        assert_eq!(return_color(0.001), PROFIT_GREEN);
        assert_eq!(return_color(100.0), PROFIT_GREEN);
        assert_eq!(return_color(f64::MIN_POSITIVE), PROFIT_GREEN);
    }

    #[test]
    fn test_return_color_negative() {
        assert_eq!(return_color(-0.05), LOSS_RED);
        assert_eq!(return_color(-0.001), LOSS_RED);
        assert_eq!(return_color(-100.0), LOSS_RED);
        assert_eq!(return_color(-f64::MIN_POSITIVE), LOSS_RED);
    }

    #[test]
    fn test_return_color_zero() {
        assert_eq!(return_color(0.0), NEUTRAL_YELLOW);
        assert_eq!(return_color(-0.0), NEUTRAL_YELLOW);
    }

    #[test]
    fn test_heatmap_color_scaling() {
        let (color, alpha) = heatmap_color(0.0, 1.0);
        assert_eq!(color, PROFIT_GREEN);
        assert!((alpha - 0.2).abs() < 1e-10);

        let (color, alpha) = heatmap_color(1.0, 1.0);
        assert_eq!(color, PROFIT_GREEN);
        assert!((alpha - 1.0).abs() < 1e-10);

        let (color, alpha) = heatmap_color(-1.0, 1.0);
        assert_eq!(color, LOSS_RED);
        assert!((alpha - 1.0).abs() < 1e-10);

        let (color, alpha) = heatmap_color(0.5, 1.0);
        assert_eq!(color, PROFIT_GREEN);
        assert!((alpha - 0.6).abs() < 1e-10);

        let (color, alpha) = heatmap_color(-0.5, 1.0);
        assert_eq!(color, LOSS_RED);
        assert!((alpha - 0.6).abs() < 1e-10);

        let (_, alpha) = heatmap_color(2.0, 1.0);
        assert!((alpha - 1.0).abs() < 1e-10);

        let (color, alpha) = heatmap_color(0.10, 0.20);
        assert_eq!(color, PROFIT_GREEN);
        assert!((alpha - 0.6).abs() < 1e-10);
    }
}
