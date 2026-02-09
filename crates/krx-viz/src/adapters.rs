//! Adapters for converting backtest types to visualization types
//!
//! This module provides zero-copy or minimal-allocation conversions from
//! krx-backtest-core and krx-data types to krx-viz chart inputs.
//!
//! # Overview
//!
//! The adapters bridge the gap between backtest result types and visualization-ready
//! data structures. Key conversions include:
//!
//! | Source Type | Target Type | Function |
//! |-------------|-------------|----------|
//! | `BacktestMetrics` | Table rows | `metrics_to_table_rows` |
//! | `CrossSectionalResult` | Equity curve | `cross_sectional_to_equity_curve` |
//! | `CrossSectionalResult` | Drawdowns | `cross_sectional_to_drawdowns` |
//! | `CrossSectionalResult` | Rolling Sharpe | `cross_sectional_to_rolling_sharpe` |
//! | `CrossSectionalResult` | Monthly returns | `cross_sectional_to_monthly_returns` |
//! | `OHLCV[]` | Price points | `ohlcv_to_price_points` |
//!
//! # Unit Policy
//!
//! **NO magic unit scaling in adapters** - keep units explicit.
//! If input is NAV (normalized), output is NAV. Callers can scale as needed.
//!
//! # Date Handling
//!
//! Since `CrossSectionalResult` doesn't include date information, adapters use
//! sequential indices (0, 1, 2, ...) for the `date` field. This allows
//! equity curve reconstruction while indicating that real dates should be
//! provided by the caller if available.
//!
//! # Examples
//!
//! ```rust,ignore
//! use krx_viz::adapters::{metrics_to_table_rows, cross_sectional_to_equity_curve};
//! use krx_backtest_core::BacktestMetrics;
//!
//! let metrics = BacktestMetrics::default();
//! let rows = metrics_to_table_rows(&metrics);
//! for (name, value) in rows {
//!     println!("{}: {}", name, value);
//! }
//! ```

use crate::error::{VizError, VizResult};
use krx_backtest_core::{BacktestMetrics, CrossSectionalResult};
use krx_data::OHLCV;

// ============================================================================
// Stub Chart Types
// ============================================================================
// These types are defined here temporarily until chart modules are implemented.
// They will be moved to their respective chart modules in future tasks.

/// Equity point for equity curve charts (normalized NAV)
///
/// Use this type for internal calculations and chart rendering.
/// Value is normalized NAV where 1.0 = initial capital.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquityPoint {
    /// Date index (0, 1, 2, ...) or YYYYMMDD if real dates available
    pub date: i32,
    /// Portfolio value (normalized NAV or scaled to initial capital)
    pub value: f64,
}

impl EquityPoint {
    /// Creates a new equity point
    #[inline]
    pub fn new(date: i32, value: f64) -> Self {
        Self { date, value }
    }
}

/// Drawdown point for drawdown charts
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawdownPoint {
    /// Date index (0, 1, 2, ...) or YYYYMMDD if real dates available
    pub date: i32,
    /// Drawdown as negative decimal (e.g., -0.15 = -15%)
    pub drawdown: f64,
}

impl DrawdownPoint {
    /// Creates a new drawdown point
    #[inline]
    pub fn new(date: i32, drawdown: f64) -> Self {
        Self { date, drawdown }
    }
}

/// Rolling metric data point (e.g., rolling Sharpe ratio)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollingPoint {
    /// Date index (0, 1, 2, ...) or YYYYMMDD if real dates available
    pub date: i32,
    /// Rolling metric value
    pub value: f64,
}

impl RollingPoint {
    /// Creates a new rolling point
    #[inline]
    pub fn new(date: i32, value: f64) -> Self {
        Self { date, value }
    }
}

/// Price point for trade marker background charts
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Monthly return data for heatmap visualization
#[derive(Debug, Clone, PartialEq)]
pub struct MonthlyReturns {
    /// Years covered (e.g., [2020, 2021, 2022])
    pub years: Vec<i32>,
    /// Returns matrix [year_index][month_index] (0-11)
    /// Value is decimal return (0.05 = 5%)
    pub returns: Vec<[Option<f64>; 12]>,
}

impl MonthlyReturns {
    /// Creates empty MonthlyReturns
    #[inline]
    pub fn empty() -> Self {
        Self {
            years: Vec::new(),
            returns: Vec::new(),
        }
    }

    /// Creates MonthlyReturns from daily equity NAV data
    ///
    /// # Arguments
    /// * `dates` - YYYYMMDD dates
    /// * `values` - Corresponding equity NAV values
    ///
    /// # Returns
    /// MonthlyReturns with monthly aggregated returns
    pub fn from_daily_equity(dates: &[i32], values: &[f64]) -> Self {
        if dates.is_empty() || values.is_empty() || dates.len() != values.len() {
            return Self::empty();
        }

        use std::collections::BTreeMap;

        // Group values by (year, month)
        let mut month_data: BTreeMap<(i32, u32), Vec<f64>> = BTreeMap::new();

        for (&date, &value) in dates.iter().zip(values.iter()) {
            let year = date / 10000;
            let month = ((date % 10000) / 100) as u32;
            if (1..=12).contains(&month) {
                month_data.entry((year, month)).or_default().push(value);
            }
        }

        // Calculate monthly returns
        let mut year_set: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
        for &(year, _) in month_data.keys() {
            year_set.insert(year);
        }

        let years: Vec<i32> = year_set.into_iter().collect();
        let mut returns: Vec<[Option<f64>; 12]> = vec![[None; 12]; years.len()];

        for ((year, month), month_values) in month_data {
            if let Some(year_idx) = years.iter().position(|&y| y == year) {
                let month_idx = (month - 1) as usize;
                if month_idx < 12 && month_values.len() >= 2 {
                    let first = month_values.first().unwrap();
                    let last = month_values.last().unwrap();
                    if *first > 0.0 {
                        let monthly_return = (last - first) / first;
                        returns[year_idx][month_idx] = Some(monthly_return);
                    }
                }
            }
        }

        Self { years, returns }
    }

    /// Gets return for specific year and month
    #[inline]
    pub fn get(&self, year: i32, month: u32) -> Option<f64> {
        let year_idx = self.years.iter().position(|&y| y == year)?;
        if !(1..=12).contains(&month) {
            return None;
        }
        *self.returns.get(year_idx)?.get((month - 1) as usize)?
    }

    /// Calculates yearly totals (compounded)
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
}

impl Default for MonthlyReturns {
    fn default() -> Self {
        Self::empty()
    }
}

// ============================================================================
// BacktestMetrics → Terminal Table Rows
// ============================================================================

/// Converts BacktestMetrics to terminal table rows
///
/// Returns self-contained (metric name, formatted value) pairs.
/// This is used internally by metrics_table.rs but exposed for custom formatting.
///
/// # Arguments
/// * `metrics` - BacktestMetrics from krx-backtest-core
///
/// # Returns
/// Vector of (metric name, formatted value) tuples
///
/// # Examples
///
/// ```rust,ignore
/// use krx_viz::adapters::metrics_to_table_rows;
/// use krx_backtest_core::BacktestMetrics;
///
/// let metrics = BacktestMetrics::default();
/// let rows = metrics_to_table_rows(&metrics);
/// assert!(!rows.is_empty());
/// ```
pub fn metrics_to_table_rows(metrics: &BacktestMetrics) -> Vec<(&'static str, String)> {
    vec![
        (
            "Total Return",
            format!("{:.2}%", metrics.total_return * 100.0),
        ),
        ("CAGR", format!("{:.2}%", metrics.cagr * 100.0)),
        (
            "Volatility",
            format!("{:.2}%", 0.0), // BacktestMetrics doesn't have volatility field directly
        ),
        ("Sharpe Ratio", format!("{:.2}", metrics.sharpe_ratio)),
        ("Sortino Ratio", format!("{:.2}", metrics.sortino_ratio)),
        ("Calmar Ratio", format!("{:.2}", metrics.calmar_ratio)),
        (
            "Max Drawdown",
            format!("{:.2}%", metrics.max_drawdown.abs() * 100.0),
        ),
        ("Win Rate", format!("{:.2}%", metrics.win_rate * 100.0)),
        ("Total Trades", metrics.num_trades.to_string()),
    ]
}

// ============================================================================
// CrossSectionalResult → Derived Series
// ============================================================================

/// Extracts equity curve points from CrossSectionalResult
///
/// # Arguments
/// * `result` - Cross-sectional backtest result
/// * `initial_capital` - Optional initial capital for scaling (None = use normalized NAV)
///
/// # Returns
/// Points with value as normalized NAV (or scaled to initial_capital if provided)
///
/// # Note
/// Since CrossSectionalResult doesn't include date information, indices (0, 1, 2, ...)
/// are used for the date field.
///
/// # Examples
///
/// ```rust,ignore
/// use krx_viz::adapters::cross_sectional_to_equity_curve;
/// use krx_backtest_core::CrossSectionalResult;
///
/// let result = CrossSectionalResult::default();
/// let equity = cross_sectional_to_equity_curve(&result, None);
/// ```
pub fn cross_sectional_to_equity_curve(
    result: &CrossSectionalResult,
    initial_capital: Option<f64>,
) -> Vec<EquityPoint> {
    let scale = initial_capital.unwrap_or(1.0);
    let equity_curve = result.equity_curve();

    equity_curve
        .iter()
        .enumerate()
        .map(|(idx, &value)| EquityPoint {
            date: idx as i32,
            value: value * scale, // Unit-preserving: NAV * 1.0 = NAV, NAV * 1M = KRW
        })
        .collect()
}

/// Extracts drawdown points from CrossSectionalResult
///
/// # Arguments
/// * `result` - Cross-sectional backtest result
///
/// # Returns
/// Vector of DrawdownPoints with drawdown as negative decimals
///
/// # Note
/// Drawdowns are computed from the equity curve. Since CrossSectionalResult
/// doesn't include date information, indices (0, 1, 2, ...) are used.
pub fn cross_sectional_to_drawdowns(result: &CrossSectionalResult) -> Vec<DrawdownPoint> {
    let equity_curve = result.equity_curve();

    if equity_curve.is_empty() {
        return Vec::new();
    }

    let mut peak = equity_curve[0];
    equity_curve
        .iter()
        .enumerate()
        .map(|(idx, &value)| {
            if value > peak {
                peak = value;
            }
            let drawdown = if peak > 0.0 {
                (value - peak) / peak
            } else {
                0.0
            };
            DrawdownPoint {
                date: idx as i32,
                drawdown,
            }
        })
        .collect()
}

/// Calculates rolling Sharpe from CrossSectionalResult returns
///
/// # Arguments
/// * `result` - Cross-sectional backtest result
/// * `window` - Rolling window size (default: 252 for annual)
///
/// # Returns
/// * `Vec<Option<RollingPoint>>` - Rolling Sharpe values with None padding for initial window
///
/// # Note
/// The first (window - 1) values are None to maintain alignment with input dates.
/// This ensures that rolling[i] corresponds to the return at index i.
///
/// # Examples
///
/// ```rust,ignore
/// use krx_viz::adapters::cross_sectional_to_rolling_sharpe;
/// use krx_backtest_core::CrossSectionalResult;
///
/// let mut result = CrossSectionalResult::default();
/// result.daily_returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];
/// let rolling = cross_sectional_to_rolling_sharpe(&result, 3);
/// // First 2 values are None (window - 1), rest are Some(RollingPoint)
/// ```
pub fn cross_sectional_to_rolling_sharpe(
    result: &CrossSectionalResult,
    window: usize,
) -> Vec<Option<RollingPoint>> {
    let returns = &result.daily_returns;

    if window == 0 {
        return vec![None; returns.len()];
    }

    // Pad with None for first (window - 1) values to maintain date alignment
    // When window is larger than available data, preserve output length alignment.
    let mut rolling: Vec<Option<RollingPoint>> = if window > returns.len() {
        vec![None; returns.len()]
    } else {
        vec![None; window.saturating_sub(1)]
    };

    if returns.len() >= window {
        let annualization = (252.0_f64).sqrt();

        for i in (window - 1)..returns.len() {
            let window_returns = &returns[(i + 1 - window)..=i];
            let mean = window_returns.iter().sum::<f64>() / window as f64;
            let variance = window_returns
                .iter()
                .map(|&r| (r - mean).powi(2))
                .sum::<f64>()
                / window as f64;
            let std = variance.sqrt();
            let sharpe = if std > 0.0 {
                (mean / std) * annualization
            } else {
                0.0
            };
            rolling.push(Some(RollingPoint {
                date: i as i32,
                value: sharpe,
            }));
        }
    }

    rolling
}

/// Calculates monthly returns from CrossSectionalResult
///
/// # Arguments
/// * `result` - Cross-sectional backtest result
///
/// # Returns
/// MonthlyReturns with aggregated monthly data
///
/// # Note
/// Since CrossSectionalResult doesn't have real dates, this function generates
/// sequential dates starting from 20200101. For accurate monthly aggregation,
/// provide real dates when available.
pub fn cross_sectional_to_monthly_returns(result: &CrossSectionalResult) -> MonthlyReturns {
    let equity_curve = result.equity_curve();

    if equity_curve.is_empty() {
        return MonthlyReturns::empty();
    }

    // Generate sequential dates starting from 20200101
    // This is a placeholder since CrossSectionalResult doesn't have dates
    let dates: Vec<i32> = (0..equity_curve.len())
        .map(|i| {
            // Generate dates: 20200101, 20200102, ..., rolling over months
            let day = (i % 28) + 1; // Simplistic: assume 28-day months
            let month = ((i / 28) % 12) + 1;
            let year = 2020 + (i / (28 * 12)) as i32;
            year * 10000 + (month as i32) * 100 + (day as i32)
        })
        .collect();

    MonthlyReturns::from_daily_equity(&dates, &equity_curve)
}

// ============================================================================
// OHLCV[] → Trade Marker Background Chart
// ============================================================================

/// Converts OHLCV slice to PricePoints for trade marker charts
///
/// # Arguments
/// * `ohlcv` - Slice of OHLCV data from krx-data
///
/// # Returns
/// Vector of PricePoints for chart rendering
///
/// # Examples
///
/// ```rust,ignore
/// use krx_viz::adapters::ohlcv_to_price_points;
/// use krx_data::OHLCV;
///
/// let bars = vec![
///     OHLCV::new(20250102, 70000, 72500, 69500, 71000, 15000000),
/// ];
/// let points = ohlcv_to_price_points(&bars);
/// assert_eq!(points.len(), 1);
/// ```
pub fn ohlcv_to_price_points(ohlcv: &[OHLCV]) -> Vec<PricePoint> {
    ohlcv.iter().map(PricePoint::from).collect()
}

// ============================================================================
// Validation Helpers
// ============================================================================

/// Validates that dates are sorted in ascending order
///
/// # Arguments
/// * `dates` - Slice of dates in YYYYMMDD format
///
/// # Returns
/// * `Ok(())` if dates are sorted ascending
/// * `Err(VizError::InvalidData)` if dates are not sorted
///
/// # Examples
///
/// ```rust,ignore
/// use krx_viz::adapters::validate_date_order;
///
/// assert!(validate_date_order(&[20250101, 20250102, 20250103]).is_ok());
/// assert!(validate_date_order(&[20250102, 20250101]).is_err());
/// assert!(validate_date_order(&[]).is_ok()); // Empty is valid
/// assert!(validate_date_order(&[20250101]).is_ok()); // Single is valid
/// ```
pub fn validate_date_order(dates: &[i32]) -> VizResult<()> {
    for window in dates.windows(2) {
        if window[0] >= window[1] {
            return Err(VizError::InvalidData {
                message: format!(
                    "Dates must be sorted ascending: {} >= {}",
                    window[0], window[1]
                ),
            });
        }
    }
    Ok(())
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    // ========================================================================
    // Test 1: metrics_to_table_rows - all metrics present
    // ========================================================================

    #[test]
    fn test_metrics_to_table_rows() {
        let metrics = BacktestMetrics {
            total_return: 0.25,
            cagr: 0.12,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 0.80,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 50,
            avg_trade_return: 0.005,
        };

        let rows = metrics_to_table_rows(&metrics);

        // Check all expected metrics are present
        let row_names: Vec<&str> = rows.iter().map(|(name, _)| *name).collect();
        assert!(row_names.contains(&"Total Return"));
        assert!(row_names.contains(&"CAGR"));
        assert!(row_names.contains(&"Sharpe Ratio"));
        assert!(row_names.contains(&"Sortino Ratio"));
        assert!(row_names.contains(&"Calmar Ratio"));
        assert!(row_names.contains(&"Max Drawdown"));
        assert!(row_names.contains(&"Win Rate"));
        assert!(row_names.contains(&"Total Trades"));

        // Check specific values
        assert!(rows
            .iter()
            .any(|(n, v)| *n == "Total Return" && v == "25.00%"));
        assert!(rows
            .iter()
            .any(|(n, v)| *n == "Sharpe Ratio" && v == "1.50"));
        assert!(rows.iter().any(|(n, v)| *n == "Total Trades" && v == "50"));
    }

    // ========================================================================
    // Test 2: cross_sectional_to_equity_curve - correct conversion
    // ========================================================================

    #[test]
    fn test_cross_sectional_to_equity_curve() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.10, -0.05, 0.08]; // +10%, -5%, +8%

        // Test without scaling (normalized NAV)
        let equity = cross_sectional_to_equity_curve(&result, None);

        // equity_curve() returns [1.0, 1.10, 1.045, 1.1286]
        assert_eq!(equity.len(), 4);
        assert!((equity[0].value - 1.0).abs() < 1e-10);
        assert!((equity[1].value - 1.10).abs() < 1e-10);
        assert!((equity[2].value - 1.045).abs() < 1e-10);
        assert!((equity[3].value - 1.1286).abs() < 1e-4);

        // Test with scaling (1M KRW initial capital)
        let equity_scaled = cross_sectional_to_equity_curve(&result, Some(1_000_000.0));
        assert!((equity_scaled[0].value - 1_000_000.0).abs() < 1e-4);
        assert!((equity_scaled[1].value - 1_100_000.0).abs() < 1e-4);

        // Date indices should be sequential
        assert_eq!(equity[0].date, 0);
        assert_eq!(equity[1].date, 1);
        assert_eq!(equity[2].date, 2);
        assert_eq!(equity[3].date, 3);
    }

    // ========================================================================
    // Test 3: cross_sectional_to_drawdowns - correct conversion
    // ========================================================================

    #[test]
    fn test_cross_sectional_to_drawdowns() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.10, -0.15, 0.05]; // Creates drawdown

        let drawdowns = cross_sectional_to_drawdowns(&result);

        // equity_curve: [1.0, 1.10, 0.935, 0.98175]
        // Peak: 1.0 -> 1.10 -> 1.10 -> 1.10
        // Drawdowns: 0, 0, (0.935-1.10)/1.10, (0.98175-1.10)/1.10
        assert_eq!(drawdowns.len(), 4);
        assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
        assert!((drawdowns[1].drawdown - 0.0).abs() < 1e-10);
        assert!(drawdowns[2].drawdown < 0.0); // Should be negative (drawdown)
        assert!(drawdowns[3].drawdown < 0.0); // Should still be in drawdown

        // Verify drawdown calculation: (0.935 - 1.10) / 1.10 = -0.15
        assert!((drawdowns[2].drawdown - (-0.15)).abs() < 1e-10);
    }

    // ========================================================================
    // Test 4: cross_sectional_to_rolling_sharpe - padding maintained
    // ========================================================================

    #[test]
    fn test_cross_sectional_to_rolling_sharpe() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, 0.02, -0.01, 0.015, 0.005, 0.01, 0.005];

        let rolling = cross_sectional_to_rolling_sharpe(&result, 3);

        // Should have same length as daily_returns
        assert_eq!(rolling.len(), result.daily_returns.len());

        // First (window - 1) = 2 values should be None
        assert!(rolling[0].is_none());
        assert!(rolling[1].is_none());

        // Rest should be Some
        assert!(rolling[2].is_some());
        assert!(rolling[3].is_some());
        assert!(rolling[4].is_some());
        assert!(rolling[5].is_some());
        assert!(rolling[6].is_some());

        // Verify date alignment
        if let Some(point) = &rolling[2] {
            assert_eq!(point.date, 2);
        }
        if let Some(point) = &rolling[6] {
            assert_eq!(point.date, 6);
        }
    }

    // ========================================================================
    // Test 5: cross_sectional_to_monthly_returns - aggregation correct
    // ========================================================================

    #[test]
    fn test_cross_sectional_to_monthly_returns() {
        let mut result = CrossSectionalResult::default();
        // Create enough daily returns for at least one month
        result.daily_returns = vec![0.005; 30]; // 0.5% daily for 30 days

        let monthly = cross_sectional_to_monthly_returns(&result);

        // Should have at least one year
        assert!(!monthly.years.is_empty());

        // Should have returns data
        assert!(!monthly.returns.is_empty());
    }

    // ========================================================================
    // Test 6: ohlcv_to_price_points - OHLCV conversion
    // ========================================================================

    #[test]
    fn test_ohlcv_to_price_points() {
        let ohlcv = vec![
            OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000),
            OHLCV::new(20250103, 71_000, 73_000, 70_000, 72_000, 12_000_000),
        ];

        let points = ohlcv_to_price_points(&ohlcv);

        assert_eq!(points.len(), 2);

        // Check first point
        assert_eq!(points[0].date, 20250102);
        assert_eq!(points[0].open, 70_000);
        assert_eq!(points[0].high, 72_500);
        assert_eq!(points[0].low, 69_500);
        assert_eq!(points[0].close, 71_000);

        // Check second point
        assert_eq!(points[1].date, 20250103);
        assert_eq!(points[1].open, 71_000);
        assert_eq!(points[1].close, 72_000);

        // Test empty input
        let empty_points = ohlcv_to_price_points(&[]);
        assert!(empty_points.is_empty());
    }

    // ========================================================================
    // Test 7: validate_date_order_valid - passes for sorted dates
    // ========================================================================

    #[test]
    fn test_validate_date_order_valid() {
        // Sorted ascending
        assert!(validate_date_order(&[20250101, 20250102, 20250103]).is_ok());

        // Empty is valid
        assert!(validate_date_order(&[]).is_ok());

        // Single element is valid
        assert!(validate_date_order(&[20250101]).is_ok());

        // Large gap is valid (weekends, holidays)
        assert!(validate_date_order(&[20250103, 20250106, 20250107]).is_ok());
    }

    // ========================================================================
    // Test 8: validate_date_order_invalid - rejects unsorted dates
    // ========================================================================

    #[test]
    fn test_validate_date_order_invalid() {
        // Descending order
        let result = validate_date_order(&[20250103, 20250102, 20250101]);
        assert!(result.is_err());

        // Duplicate dates
        let result = validate_date_order(&[20250101, 20250101, 20250102]);
        assert!(result.is_err());

        // Single out-of-order element
        let result = validate_date_order(&[20250101, 20250103, 20250102]);
        assert!(result.is_err());

        // Check error message content
        if let Err(VizError::InvalidData { message }) = validate_date_order(&[20250102, 20250101]) {
            assert!(message.contains("sorted ascending"));
            assert!(message.contains("20250102"));
            assert!(message.contains("20250101"));
        } else {
            panic!("Expected InvalidData error");
        }
    }

    // ========================================================================
    // Additional edge case tests
    // ========================================================================

    #[test]
    fn test_cross_sectional_to_equity_curve_empty() {
        let result = CrossSectionalResult::default();
        let equity = cross_sectional_to_equity_curve(&result, None);

        // Even empty result should have at least the starting point from equity_curve()
        assert_eq!(equity.len(), 1);
        assert!((equity[0].value - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_cross_sectional_to_drawdowns_empty() {
        let result = CrossSectionalResult::default();
        let drawdowns = cross_sectional_to_drawdowns(&result);

        // Should have at least one point (from equity_curve starting at 1.0)
        assert_eq!(drawdowns.len(), 1);
        assert!((drawdowns[0].drawdown - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_cross_sectional_to_rolling_sharpe_window_larger_than_data() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, 0.02];

        let rolling = cross_sectional_to_rolling_sharpe(&result, 10);

        // All should be None since window > data length
        assert_eq!(rolling.len(), 2);
        assert!(rolling.iter().all(|r| r.is_none()));
    }

    #[test]
    fn test_cross_sectional_to_rolling_sharpe_zero_window() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, 0.02, 0.03];

        let rolling = cross_sectional_to_rolling_sharpe(&result, 0);

        // Zero window should return all None
        assert_eq!(rolling.len(), 3);
        assert!(rolling.iter().all(|r| r.is_none()));
    }

    #[test]
    fn test_monthly_returns_empty() {
        let monthly = MonthlyReturns::from_daily_equity(&[], &[]);
        assert!(monthly.years.is_empty());
        assert!(monthly.returns.is_empty());
    }

    #[test]
    fn test_monthly_returns_get() {
        let mut monthly = MonthlyReturns::empty();
        monthly.years = vec![2020, 2021];
        monthly.returns = vec![
            [
                Some(0.05),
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
                None,
            ],
            [
                Some(0.02),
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
                None,
            ],
        ];

        assert_eq!(monthly.get(2020, 1), Some(0.05));
        assert_eq!(monthly.get(2020, 2), Some(0.03));
        assert_eq!(monthly.get(2020, 3), None);
        assert_eq!(monthly.get(2021, 1), Some(0.02));
        assert_eq!(monthly.get(2019, 1), None); // Year not in data
        assert_eq!(monthly.get(2020, 13), None); // Invalid month
        assert_eq!(monthly.get(2020, 0), None); // Invalid month
    }

    #[test]
    fn test_monthly_returns_yearly_totals() {
        let mut monthly = MonthlyReturns::empty();
        monthly.years = vec![2020];
        monthly.returns = vec![[
            Some(0.10),
            Some(0.05),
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
        ]];

        let totals = monthly.yearly_totals();
        assert_eq!(totals.len(), 1);
        assert_eq!(totals[0].0, 2020);
        // (1.10 * 1.05) - 1 = 0.155
        assert!((totals[0].1 - 0.155).abs() < 1e-10);
    }

    #[test]
    fn test_price_point_from_ohlcv() {
        let ohlcv = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let point: PricePoint = (&ohlcv).into();

        assert_eq!(point.date, 20250102);
        assert_eq!(point.open, 70_000);
        assert_eq!(point.high, 72_500);
        assert_eq!(point.low, 69_500);
        assert_eq!(point.close, 71_000);

        // Test owned conversion
        let point2: PricePoint = ohlcv.into();
        assert_eq!(point2.date, 20250102);
    }

    #[test]
    fn test_metrics_to_table_rows_default_metrics() {
        let metrics = BacktestMetrics::default();
        let rows = metrics_to_table_rows(&metrics);

        // Should handle zero values gracefully
        assert!(!rows.is_empty());
        assert!(rows
            .iter()
            .any(|(n, v)| *n == "Total Return" && v == "0.00%"));
        assert!(rows
            .iter()
            .any(|(n, v)| *n == "Sharpe Ratio" && v == "0.00"));
    }
}
