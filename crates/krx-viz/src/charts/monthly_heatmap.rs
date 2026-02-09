//! Monthly returns heatmap visualization
//!
//! Calendar heatmap showing monthly returns by year. Each cell represents
//! a single month, with color intensity indicating return magnitude and
//! direction (green for positive, red for negative).
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_viz::charts::monthly_heatmap::{MonthlyReturns, draw_monthly_heatmap_default};
//!
//! let dates = vec![20250102, 20250103, 20250106, /* ... */];
//! let values = vec![1.0, 1.02, 1.05, /* ... */];
//!
//! let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
//! draw_monthly_heatmap_default(&monthly, "monthly_returns.png")?;
//! ```

use crate::colors::{heatmap_color, BACKGROUND, GRID_LIGHT, TEXT_DARK};
use crate::config::{HeatmapConfig, OutputFormat};
use crate::error::{VizError, VizResult};
use crate::format::{format_percent, parse_date_unchecked};
use crate::render::{axis_font, is_font_unavailable_error, label_font, title_font};
use plotters::prelude::*;
use std::collections::BTreeMap;

// ============================================================================
// Types
// ============================================================================

/// Month labels for X-axis
const MONTH_LABELS: [&str; 12] = [
    "1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월",
];

/// Monthly return data for heatmap
///
/// Stores returns organized by year and month. Each year has an array of
/// 12 optional values (one for each month). `None` indicates no data for
/// that month.
///
/// # Example
///
/// ```rust,ignore
/// use krx_viz::charts::monthly_heatmap::MonthlyReturns;
///
/// let dates = vec![20250102, 20250103, 20250203];
/// let values = vec![1.0, 1.02, 1.05];
///
/// let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
/// assert!(monthly.get(2025, 1).is_some());
/// ```
#[derive(Debug, Clone)]
pub struct MonthlyReturns {
    /// Years covered (e.g., [2020, 2021, 2022])
    pub years: Vec<i32>,
    /// Returns matrix [year_index][month_index] (0-11 for Jan-Dec)
    /// Value is decimal return (0.05 = 5%)
    pub returns: Vec<[Option<f64>; 12]>,
}

impl MonthlyReturns {
    /// Creates MonthlyReturns from daily equity NAV data
    ///
    /// Calculates monthly returns from daily NAV values by comparing the
    /// last value of each month to the last value of the previous month.
    ///
    /// # Arguments
    /// * `dates` - Slice of dates in YYYYMMDD format (must be sorted ascending)
    /// * `values` - Slice of NAV values (1.0 = initial capital)
    ///
    /// # Returns
    /// * `MonthlyReturns` - Aggregated monthly returns
    ///
    /// # Panics
    /// Panics if dates and values have different lengths.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let dates = vec![20250102, 20250131, 20250228];
    /// let values = vec![1.0, 1.05, 1.10];
    ///
    /// let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
    /// // January return: (1.05 - 1.0) / 1.0 = 5%
    /// // February return: (1.10 - 1.05) / 1.05 = 4.76%
    /// ```
    pub fn from_daily_equity(dates: &[i32], values: &[f64]) -> Self {
        assert_eq!(
            dates.len(),
            values.len(),
            "dates and values must have same length"
        );

        if dates.is_empty() {
            return Self {
                years: Vec::new(),
                returns: Vec::new(),
            };
        }

        // Collect last value of each month
        // Key: (year, month), Value: last NAV value for that month
        let mut month_end_values: BTreeMap<(i32, u32), f64> = BTreeMap::new();

        for (&date, &value) in dates.iter().zip(values.iter()) {
            let (year, month, _) = parse_date_unchecked(date);
            // Always update to get the last value for each month
            month_end_values.insert((year, month), value);
        }

        // Get all unique years in sorted order
        let mut years: Vec<i32> = month_end_values.keys().map(|(y, _)| *y).collect();
        years.sort();
        years.dedup();

        // Calculate monthly returns
        let mut returns: Vec<[Option<f64>; 12]> = Vec::with_capacity(years.len());

        for &year in &years {
            let mut year_returns: [Option<f64>; 12] = [None; 12];

            for month in 1..=12 {
                let month_idx = (month - 1) as usize;

                if let Some(&current_value) = month_end_values.get(&(year, month)) {
                    // Find previous month's end value
                    let prev_value = if month == 1 {
                        // Look at December of previous year
                        month_end_values.get(&(year - 1, 12)).copied()
                    } else {
                        month_end_values.get(&(year, month - 1)).copied()
                    };

                    if let Some(prev) = prev_value {
                        if prev > 0.0 {
                            year_returns[month_idx] = Some((current_value - prev) / prev);
                        }
                    } else {
                        // First month with data - use first available value as base
                        // Find the first value of this month
                        let first_value_of_month = dates
                            .iter()
                            .zip(values.iter())
                            .find(|(&d, _)| {
                                let (y, m, _) = parse_date_unchecked(d);
                                y == year && m == month
                            })
                            .map(|(_, &v)| v);

                        if let Some(first) = first_value_of_month {
                            if first > 0.0 && (current_value - first).abs() > f64::EPSILON {
                                year_returns[month_idx] = Some((current_value - first) / first);
                            } else if first > 0.0 {
                                // Same value, 0% return
                                year_returns[month_idx] = Some(0.0);
                            }
                        }
                    }
                }
            }

            returns.push(year_returns);
        }

        Self { years, returns }
    }

    /// Gets return for specific year and month
    ///
    /// # Arguments
    /// * `year` - Year (e.g., 2025)
    /// * `month` - Month (1-12)
    ///
    /// # Returns
    /// * `Option<f64>` - Monthly return as decimal, or None if no data
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
    /// if let Some(ret) = monthly.get(2025, 1) {
    ///     println!("January 2025 return: {:.2}%", ret * 100.0);
    /// }
    /// ```
    pub fn get(&self, year: i32, month: u32) -> Option<f64> {
        let year_idx = self.years.iter().position(|&y| y == year)?;
        if !(1..=12).contains(&month) {
            return None;
        }
        self.returns.get(year_idx)?[(month - 1) as usize]
    }

    /// Calculates yearly totals using compound returns
    ///
    /// Yearly return is calculated as: (1 + r1) * (1 + r2) * ... * (1 + r12) - 1
    /// Only months with data are included in the compounding.
    ///
    /// # Returns
    /// * `Vec<(i32, f64)>` - Vector of (year, total_return) tuples
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
    /// for (year, total) in monthly.yearly_totals() {
    ///     println!("{}: {:.2}%", year, total * 100.0);
    /// }
    /// ```
    pub fn yearly_totals(&self) -> Vec<(i32, f64)> {
        self.years
            .iter()
            .zip(self.returns.iter())
            .map(|(&year, months)| {
                let total = months
                    .iter()
                    .filter_map(|&r| r)
                    .fold(1.0, |acc, r| acc * (1.0 + r))
                    - 1.0;
                (year, total)
            })
            .collect()
    }

    /// Returns the maximum absolute return value (for color scaling)
    fn max_abs_return(&self) -> f64 {
        self.returns
            .iter()
            .flat_map(|months| months.iter())
            .filter_map(|&r| r)
            .map(|r| r.abs())
            .fold(0.0, f64::max)
    }
}

// ============================================================================
// Validation
// ============================================================================

fn validate_data(data: &MonthlyReturns) -> VizResult<()> {
    if data.years.is_empty() {
        return Err(VizError::EmptyData);
    }

    // Check for NaN/Inf values
    for year_returns in &data.returns {
        for month_return in year_returns.iter().flatten() {
            if !month_return.is_finite() {
                return Err(VizError::InvalidData {
                    message: "Monthly returns contain NaN or Inf values".to_string(),
                });
            }
        }
    }

    Ok(())
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Renders monthly returns heatmap
///
/// Creates a grid-based heatmap with years as rows and months as columns.
/// Cell colors indicate return direction (green/red) and magnitude (intensity).
/// Optionally displays percentage values in each cell.
///
/// # Arguments
/// * `data` - Monthly returns data
/// * `output_path` - Path to save the chart
/// * `config` - Heatmap configuration
///
/// # Returns
/// * `VizResult<()>` - Ok if successful
///
/// # Errors
/// * `VizError::EmptyData` - if data has no years
/// * `VizError::InvalidData` - if data contains NaN or Inf values
/// * `VizError::ConfigError` - if output format feature is not enabled
pub fn draw_monthly_heatmap(
    data: &MonthlyReturns,
    output_path: &str,
    config: &HeatmapConfig,
) -> VizResult<()> {
    validate_data(data)?;

    match config.base.format {
        OutputFormat::Png => {
            #[cfg(feature = "png")]
            {
                draw_monthly_heatmap_bitmap(data, output_path, config)?;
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
                draw_monthly_heatmap_svg_impl(data, output_path, config)?;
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
fn draw_monthly_heatmap_bitmap(
    data: &MonthlyReturns,
    output_path: &str,
    config: &HeatmapConfig,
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

    if let Err(err) = draw_monthly_heatmap_impl(&root, data, config) {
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
fn draw_monthly_heatmap_svg_impl(
    data: &MonthlyReturns,
    output_path: &str,
    config: &HeatmapConfig,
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

    if let Err(err) = draw_monthly_heatmap_impl(&root, data, config) {
        if !is_font_unavailable_error(&err) {
            return Err(err);
        }
    }

    root.present().map_err(|e| VizError::RenderError {
        message: format!("Failed to present chart: {}", e),
    })?;

    Ok(())
}

fn draw_monthly_heatmap_impl<DB: DrawingBackend>(
    root: &DrawingArea<DB, plotters::coord::Shift>,
    data: &MonthlyReturns,
    config: &HeatmapConfig,
) -> VizResult<()>
where
    DB::ErrorType: std::error::Error + Send + Sync + 'static,
{
    let title = config
        .base
        .title
        .clone()
        .unwrap_or_else(|| "월별 수익률 (Monthly Returns)".to_string());

    let num_years = data.years.len();
    let num_months = 12i32;
    let margin = config.base.margin;
    let label_area = config.base.label_area_size;

    let mut chart = ChartBuilder::on(root)
        .margin(margin)
        .x_label_area_size(label_area)
        .y_label_area_size(label_area + 10)
        .caption(&title, title_font())
        .build_cartesian_2d(0i32..num_months, 0i32..num_years as i32)
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to build chart: {}", e),
        })?;

    chart
        .configure_mesh()
        .disable_mesh()
        .x_labels(num_months as usize)
        .y_labels(num_years)
        .x_label_formatter(&|x| {
            if (*x as usize) < MONTH_LABELS.len() {
                MONTH_LABELS[*x as usize].to_string()
            } else {
                String::new()
            }
        })
        .y_label_formatter(&|y| {
            let idx = (num_years as i32 - 1 - *y) as usize;
            if idx < data.years.len() {
                data.years[idx].to_string()
            } else {
                String::new()
            }
        })
        .axis_style(TEXT_DARK)
        .label_style(axis_font())
        .draw()
        .map_err(|e| VizError::RenderError {
            message: format!("Failed to draw mesh: {}", e),
        })?;

    let max_abs = data.max_abs_return().max(0.01);

    for (year_idx, year_returns) in data.returns.iter().enumerate() {
        let y = num_years as i32 - 1 - year_idx as i32;

        for (month_idx, month_return) in year_returns.iter().enumerate() {
            let x = month_idx as i32;

            if let Some(ret) = month_return {
                let (color, alpha) = heatmap_color(*ret, max_abs);
                let fill_color = color.mix(alpha);

                chart
                    .draw_series(std::iter::once(Rectangle::new(
                        [(x, y), (x + 1, y + 1)],
                        fill_color.filled(),
                    )))
                    .map_err(|e| VizError::RenderError {
                        message: format!("Failed to draw cell: {}", e),
                    })?;

                chart
                    .draw_series(std::iter::once(Rectangle::new(
                        [(x, y), (x + 1, y + 1)],
                        GRID_LIGHT.stroke_width(1),
                    )))
                    .map_err(|e| VizError::RenderError {
                        message: format!("Failed to draw cell border: {}", e),
                    })?;

                if config.show_values {
                    let text = format_percent(*ret, 1);
                    let text_color = if alpha > 0.6 { BACKGROUND } else { TEXT_DARK };

                    chart
                        .draw_series(std::iter::once(Text::new(
                            text,
                            (x, y),
                            label_font().color(&text_color),
                        )))
                        .map_err(|e| VizError::RenderError {
                            message: format!("Failed to draw value annotation: {}", e),
                        })?;
                }
            } else {
                chart
                    .draw_series(std::iter::once(Rectangle::new(
                        [(x, y), (x + 1, y + 1)],
                        GRID_LIGHT.mix(0.3).filled(),
                    )))
                    .map_err(|e| VizError::RenderError {
                        message: format!("Failed to draw empty cell: {}", e),
                    })?;

                chart
                    .draw_series(std::iter::once(Rectangle::new(
                        [(x, y), (x + 1, y + 1)],
                        GRID_LIGHT.stroke_width(1),
                    )))
                    .map_err(|e| VizError::RenderError {
                        message: format!("Failed to draw empty cell border: {}", e),
                    })?;
            }
        }
    }

    Ok(())
}

/// Renders heatmap with default config
///
/// # Arguments
/// * `data` - Monthly returns data
/// * `output_path` - Path to save the chart
///
/// # Example
///
/// ```rust,ignore
/// let monthly = MonthlyReturns::from_daily_equity(&dates, &values);
/// draw_monthly_heatmap_default(&monthly, "monthly_returns.png")?;
/// ```
pub fn draw_monthly_heatmap_default(data: &MonthlyReturns, output_path: &str) -> VizResult<()> {
    draw_monthly_heatmap(data, output_path, &HeatmapConfig::default())
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    /// Creates sample daily equity data spanning multiple months
    fn sample_daily_data() -> (Vec<i32>, Vec<f64>) {
        // Simulate data from Jan to March 2025
        let dates = vec![
            // January 2025
            20250102, 20250103, 20250106, 20250107, 20250108, 20250109, 20250110, 20250113,
            20250114, 20250115, 20250116, 20250117, 20250120, 20250121, 20250122, 20250123,
            20250124, 20250127, 20250128, 20250129, 20250130, 20250131,
            // February 2025
            20250203, 20250204, 20250205, 20250206, 20250207, 20250210, 20250211, 20250212,
            20250213, 20250214, 20250217, 20250218, 20250219, 20250220, 20250221, 20250224,
            20250225, 20250226, 20250227, 20250228, // March 2025
            20250303, 20250304, 20250305, 20250306, 20250307, 20250310, 20250311, 20250312,
            20250313, 20250314, 20250317, 20250318, 20250319, 20250320, 20250321, 20250324,
            20250325, 20250326, 20250327, 20250328, 20250331,
        ];

        // Simulate NAV growth with some variation
        let mut values = Vec::with_capacity(dates.len());
        let mut nav = 1.0;
        for (i, _) in dates.iter().enumerate() {
            // Different monthly patterns
            let daily_return = if i < 22 {
                // January: +5% total
                0.05 / 22.0
            } else if i < 42 {
                // February: -3% total
                -0.03 / 20.0
            } else {
                // March: +8% total
                0.08 / 21.0
            };
            nav *= 1.0 + daily_return;
            values.push(nav);
        }

        (dates, values)
    }

    // Test 1: test_monthly_returns_from_daily - correct aggregation
    #[test]
    fn test_monthly_returns_from_daily() {
        let (dates, values) = sample_daily_data();
        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        // Should have 1 year (2025)
        assert_eq!(monthly.years.len(), 1);
        assert_eq!(monthly.years[0], 2025);

        // Should have returns for Jan, Feb, Mar
        let jan = monthly.get(2025, 1);
        let feb = monthly.get(2025, 2);
        let mar = monthly.get(2025, 3);

        assert!(jan.is_some(), "January should have data");
        assert!(feb.is_some(), "February should have data");
        assert!(mar.is_some(), "March should have data");

        // January should be positive (~5%)
        let jan_ret = jan.unwrap();
        assert!(jan_ret > 0.0, "January should be positive, got {}", jan_ret);

        // February should be negative (~-3%)
        let feb_ret = feb.unwrap();
        assert!(
            feb_ret < 0.0,
            "February should be negative, got {}",
            feb_ret
        );

        // March should be positive (~8%)
        let mar_ret = mar.unwrap();
        assert!(mar_ret > 0.0, "March should be positive, got {}", mar_ret);

        // April and later should be None
        assert!(monthly.get(2025, 4).is_none());
        assert!(monthly.get(2025, 12).is_none());
    }

    // Test 2: test_monthly_returns_get - retrieval works
    #[test]
    fn test_monthly_returns_get() {
        // Create a simple manual MonthlyReturns
        let monthly = MonthlyReturns {
            years: vec![2024, 2025],
            returns: vec![
                [
                    Some(0.05),  // Jan
                    Some(-0.03), // Feb
                    Some(0.02),  // Mar
                    None,        // Apr
                    None,        // May
                    None,        // Jun
                    None,        // Jul
                    None,        // Aug
                    None,        // Sep
                    None,        // Oct
                    None,        // Nov
                    Some(0.10),  // Dec
                ],
                [
                    Some(0.01),  // Jan
                    Some(0.02),  // Feb
                    Some(-0.01), // Mar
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
        };

        // Test retrieval
        assert_eq!(monthly.get(2024, 1), Some(0.05));
        assert_eq!(monthly.get(2024, 2), Some(-0.03));
        assert_eq!(monthly.get(2024, 12), Some(0.10));
        assert_eq!(monthly.get(2025, 1), Some(0.01));
        assert_eq!(monthly.get(2024, 4), None);

        // Test invalid year
        assert_eq!(monthly.get(2023, 1), None);

        // Test invalid month
        assert_eq!(monthly.get(2024, 0), None);
        assert_eq!(monthly.get(2024, 13), None);
    }

    // Test 3: test_yearly_totals - correct compounding
    #[test]
    fn test_yearly_totals() {
        // Create data with known returns
        let monthly = MonthlyReturns {
            years: vec![2024, 2025],
            returns: vec![
                [
                    Some(0.10),  // Jan: +10%
                    Some(-0.05), // Feb: -5%
                    Some(0.02),  // Mar: +2%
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
                [
                    Some(0.05), // Jan: +5%
                    Some(0.05), // Feb: +5%
                    None,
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
        };

        let totals = monthly.yearly_totals();

        assert_eq!(totals.len(), 2);

        // 2024: (1 + 0.10) * (1 - 0.05) * (1 + 0.02) - 1
        // = 1.10 * 0.95 * 1.02 - 1 = 1.0659 - 1 = 0.0659 (6.59%)
        let expected_2024 = (1.10 * 0.95 * 1.02) - 1.0;
        assert_eq!(totals[0].0, 2024);
        assert!(
            (totals[0].1 - expected_2024).abs() < 1e-10,
            "2024 total: expected {}, got {}",
            expected_2024,
            totals[0].1
        );

        // 2025: (1 + 0.05) * (1 + 0.05) - 1
        // = 1.05 * 1.05 - 1 = 1.1025 - 1 = 0.1025 (10.25%)
        let expected_2025 = (1.05 * 1.05) - 1.0;
        assert_eq!(totals[1].0, 2025);
        assert!(
            (totals[1].1 - expected_2025).abs() < 1e-10,
            "2025 total: expected {}, got {}",
            expected_2025,
            totals[1].1
        );
    }

    // Test 4: test_draw_monthly_heatmap - renders without error
    #[test]
    fn test_draw_monthly_heatmap() {
        let (dates, values) = sample_daily_data();
        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        let dir = tempdir().unwrap();
        let path = dir.path().join("monthly_heatmap.png");

        let result = draw_monthly_heatmap_default(&monthly, path.to_str().unwrap());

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

    // Additional tests for edge cases

    #[test]
    fn test_monthly_returns_empty_data() {
        let dates: Vec<i32> = vec![];
        let values: Vec<f64> = vec![];
        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        assert!(monthly.years.is_empty());
        assert!(monthly.returns.is_empty());
    }

    #[test]
    fn test_draw_monthly_heatmap_empty_data() {
        let monthly = MonthlyReturns {
            years: vec![],
            returns: vec![],
        };

        let dir = tempdir().unwrap();
        let path = dir.path().join("empty.png");

        let result = draw_monthly_heatmap_default(&monthly, path.to_str().unwrap());
        assert!(result.is_err());
        match result {
            Err(VizError::EmptyData) => {}
            other => panic!("Expected EmptyData error, got: {:?}", other),
        }
    }

    #[test]
    fn test_monthly_returns_single_day() {
        let dates = vec![20250115];
        let values = vec![1.0];
        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        assert_eq!(monthly.years.len(), 1);
        assert_eq!(monthly.years[0], 2025);
        // Single day should have 0% return (or be None since we can't calculate return)
        let jan = monthly.get(2025, 1);
        assert!(
            jan.is_some(),
            "Should have January data for single day: {:?}",
            monthly.returns
        );
    }

    #[test]
    fn test_monthly_returns_multi_year() {
        // Data spanning Dec 2024 to Feb 2025
        let dates = vec![
            20241202, 20241216, 20241231, // Dec 2024
            20250102, 20250115, 20250131, // Jan 2025
            20250203, 20250214, 20250228, // Feb 2025
        ];
        let values = vec![
            1.0, 1.02, 1.05, // Dec 2024: +5%
            1.08, 1.10, 1.12, // Jan 2025: +6.67%
            1.10, 1.08, 1.15, // Feb 2025: +2.68%
        ];

        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        assert_eq!(monthly.years.len(), 2);
        assert!(monthly.years.contains(&2024));
        assert!(monthly.years.contains(&2025));

        // Dec 2024 should be first month (no prior month to compare)
        let dec_2024 = monthly.get(2024, 12);
        assert!(dec_2024.is_some());

        // Jan 2025 should compare to Dec 2024
        let jan_2025 = monthly.get(2025, 1);
        assert!(jan_2025.is_some());

        // Feb 2025 should compare to Jan 2025
        let feb_2025 = monthly.get(2025, 2);
        assert!(feb_2025.is_some());
    }

    #[test]
    fn test_heatmap_with_custom_config() {
        let (dates, values) = sample_daily_data();
        let monthly = MonthlyReturns::from_daily_equity(&dates, &values);

        let dir = tempdir().unwrap();
        let path = dir.path().join("custom_heatmap.png");

        let mut config = HeatmapConfig::default();
        config.base.title = Some("Custom Heatmap Title".to_string());
        config.show_values = false;
        config.cell_padding = 4;

        let result = draw_monthly_heatmap(&monthly, path.to_str().unwrap(), &config);

        #[cfg(feature = "png")]
        {
            assert!(result.is_ok(), "Failed: {:?}", result);
        }
    }

    #[test]
    fn test_max_abs_return() {
        let monthly = MonthlyReturns {
            years: vec![2024],
            returns: vec![[
                Some(0.05),
                Some(-0.10), // max abs
                Some(0.03),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ]],
        };

        let max_abs = monthly.max_abs_return();
        assert!((max_abs - 0.10).abs() < 1e-10);
    }
}
