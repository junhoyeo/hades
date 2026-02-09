//! Trend-following indicators for identifying market direction.
//!
//! This module provides moving average indicators commonly used to identify
//! and follow market trends in Korean stock (KOSPI/KOSDAQ) trading.
//!
//! # Indicators
//!
//! | Indicator | Korean Name | Description |
//! |-----------|-------------|-------------|
//! | SMA | 단순이동평균 | Simple Moving Average - equal-weighted average |
//! | EMA | 지수이동평균 | Exponential Moving Average - recent prices weighted more |
//!
//! # NaN Handling
//!
//! All indicators return `f64::NAN` for the first `period - 1` values where
//! there isn't enough data to compute a valid value. This allows the output
//! vector to maintain the same length as the input for easy alignment.
//!
//! # Usage
//!
//! ```
//! use krx_backtest_core::indicators::trend::{sma, ema};
//!
//! let prices = vec![100.0, 102.0, 104.0, 103.0, 105.0];
//!
//! // Simple Moving Average with period 3
//! let sma_values = sma(&prices, 3);
//! assert!(sma_values[0].is_nan());  // Not enough data
//! assert!(sma_values[1].is_nan());  // Not enough data
//! assert!((sma_values[2] - 102.0).abs() < 1e-10);  // (100+102+104)/3 = 102
//!
//! // Exponential Moving Average with period 3
//! let ema_values = ema(&prices, 3);
//! assert!(ema_values[0].is_nan());  // Not enough data
//! assert!(ema_values[1].is_nan());  // Not enough data
//! assert!(!ema_values[2].is_nan()); // First valid EMA value
//! ```
//!
//! # Common Periods (한국 시장)
//!
//! - Short-term: 5일 (week), 10일, 20일 (month)
//! - Medium-term: 50일, 60일 (quarter)
//! - Long-term: 120일 (half-year), 200일

use serde::{Deserialize, Serialize};

/// Configuration for Simple Moving Average calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmaConfig {
    /// Number of periods for the moving average (e.g., 20 for 20-day SMA)
    pub period: usize,
}

impl Default for SmaConfig {
    fn default() -> Self {
        Self { period: 20 }
    }
}

impl SmaConfig {
    /// Create a new SMA configuration with the specified period.
    pub fn new(period: usize) -> Self {
        Self { period }
    }
}

/// Configuration for Exponential Moving Average calculation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EmaConfig {
    /// Number of periods for the EMA (e.g., 12 for 12-day EMA)
    pub period: usize,
    /// Smoothing factor (alpha). If None, calculated as 2 / (period + 1)
    pub smoothing: Option<f64>,
}

impl Default for EmaConfig {
    fn default() -> Self {
        Self {
            period: 12,
            smoothing: None,
        }
    }
}

impl EmaConfig {
    /// Create a new EMA configuration with the specified period.
    pub fn new(period: usize) -> Self {
        Self {
            period,
            smoothing: None,
        }
    }

    /// Create EMA config with custom smoothing factor.
    pub fn with_smoothing(period: usize, smoothing: f64) -> Self {
        Self {
            period,
            smoothing: Some(smoothing),
        }
    }
}

/// Result of a moving average calculation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MovingAverageResult {
    /// The computed moving average values
    pub values: Vec<f64>,
    /// The period used for calculation
    pub period: usize,
}

/// Calculate Simple Moving Average (SMA).
///
/// SMA is calculated as the arithmetic mean of the last `period` values:
/// `SMA[i] = sum(prices[i-period+1..=i]) / period`
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Arguments
/// * `prices` - Slice of price data (typically closing prices)
/// * `period` - Number of periods to average
///
/// # Returns
/// `Vec<f64>` with same length as input. First `period - 1` values are `f64::NAN`.
///
/// # Edge Cases
/// - Empty slice → empty vector
/// - `period == 0` → all NaN
/// - `period > len` → all NaN
///
/// # Examples
///
/// ```
/// use krx_backtest_core::indicators::sma;
///
/// let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
/// let result = sma(&prices, 3);
///
/// assert!(result[0].is_nan());
/// assert!(result[1].is_nan());
/// assert!((result[2] - 11.0).abs() < 1e-10);  // (10+11+12)/3
/// assert!((result[4] - 12.0).abs() < 1e-10);  // (12+11+13)/3
/// ```
#[inline]
pub fn sma(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() {
        return Vec::new();
    }
    if period == 0 || period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let mut result = vec![f64::NAN; n];

    let mut window_sum: f64 = prices[..period].iter().sum();
    result[period - 1] = window_sum / period as f64;

    for i in period..n {
        window_sum += prices[i] - prices[i - period];
        result[i] = window_sum / period as f64;
    }

    result
}

/// Calculate Exponential Moving Average (EMA).
///
/// EMA gives more weight to recent prices using exponential smoothing:
/// - `multiplier = 2.0 / (period + 1)`
/// - `EMA[period-1] = SMA of first period values` (seed)
/// - `EMA[i] = (price[i] - EMA[i-1]) * multiplier + EMA[i-1]`
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Arguments
/// * `prices` - Slice of price data (typically closing prices)
/// * `period` - Number of periods for EMA calculation
///
/// # Returns
/// `Vec<f64>` with same length as input. First `period - 1` values are `f64::NAN`.
///
/// # Edge Cases
/// - Empty slice → empty vector
/// - `period == 0` → all NaN
/// - `period > len` → all NaN
///
/// # Examples
///
/// ```
/// use krx_backtest_core::indicators::ema;
///
/// let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
/// let result = ema(&prices, 3);
///
/// assert!(result[0].is_nan());
/// assert!(result[1].is_nan());
/// // First EMA = SMA of first 3 values = 11.0
/// assert!((result[2] - 11.0).abs() < 1e-10);
/// // multiplier = 2/(3+1) = 0.5
/// // EMA[3] = (11 - 11) * 0.5 + 11 = 11.0
/// assert!((result[3] - 11.0).abs() < 1e-10);
/// // EMA[4] = (13 - 11) * 0.5 + 11 = 12.0
/// assert!((result[4] - 12.0).abs() < 1e-10);
/// ```
#[inline]
pub fn ema(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() {
        return Vec::new();
    }
    if period == 0 || period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let mut result = vec![f64::NAN; n];

    let multiplier = 2.0 / (period as f64 + 1.0);

    let initial_sma: f64 = prices[..period].iter().sum::<f64>() / period as f64;
    result[period - 1] = initial_sma;

    let mut prev_ema = initial_sma;
    for i in period..n {
        let current_ema = (prices[i] - prev_ema) * multiplier + prev_ema;
        result[i] = current_ema;
        prev_ema = current_ema;
    }

    result
}

/// Calculate EMA with custom configuration.
///
/// # Arguments
/// * `prices` - Slice of price data
/// * `config` - EMA configuration with period and optional custom smoothing
///
/// # Returns
/// Vector of EMA values
#[inline]
pub fn ema_with_config(prices: &[f64], config: &EmaConfig) -> Vec<f64> {
    if prices.is_empty() {
        return Vec::new();
    }
    if config.period == 0 || config.period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let period = config.period;
    let mut result = vec![f64::NAN; n];

    let multiplier = config
        .smoothing
        .unwrap_or_else(|| 2.0 / (period as f64 + 1.0));

    let initial_sma: f64 = prices[..period].iter().sum::<f64>() / period as f64;
    result[period - 1] = initial_sma;

    let mut prev_ema = initial_sma;
    for i in period..n {
        let current_ema = (prices[i] - prev_ema) * multiplier + prev_ema;
        result[i] = current_ema;
        prev_ema = current_ema;
    }

    result
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;

    #[test]
    fn test_sma_config_default() {
        let config = SmaConfig::default();
        assert_eq!(config.period, 20);
    }

    #[test]
    fn test_ema_config_default() {
        let config = EmaConfig::default();
        assert_eq!(config.period, 12);
        assert!(config.smoothing.is_none());
    }

    #[test]
    fn test_ema_config_with_smoothing() {
        let config = EmaConfig::with_smoothing(10, 0.2);
        assert_eq!(config.period, 10);
        assert_eq!(config.smoothing, Some(0.2));
    }

    #[test]
    fn test_sma_basic() {
        let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
        let result = sma(&prices, 3);

        assert_eq!(result.len(), 5);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        assert!((result[2] - 11.0).abs() < 1e-10);
        assert!((result[3] - 11.333333333333334).abs() < 1e-10);
        assert!((result[4] - 12.0).abs() < 1e-10);
    }

    #[test]
    fn test_sma_period_1() {
        let prices = vec![100.0, 105.0, 103.0, 108.0];
        let result = sma(&prices, 1);

        assert_eq!(result.len(), 4);
        for i in 0..4 {
            assert!((result[i] - prices[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_sma_full_period() {
        let prices = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let result = sma(&prices, 5);

        assert_eq!(result.len(), 5);
        for i in 0..4 {
            assert!(result[i].is_nan());
        }
        assert!((result[4] - 30.0).abs() < 1e-10);
    }

    #[test]
    fn test_sma_empty_input() {
        let prices: Vec<f64> = vec![];
        let result = sma(&prices, 3);
        assert!(result.is_empty());
    }

    #[test]
    fn test_sma_period_zero() {
        let prices = vec![100.0, 101.0, 102.0];
        let result = sma(&prices, 0);
        assert_eq!(result.len(), 3);
        assert!(result.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_sma_period_larger_than_data() {
        let prices = vec![100.0, 101.0];
        let result = sma(&prices, 5);
        assert_eq!(result.len(), 2);
        assert!(result.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_sma_constant_prices() {
        let prices = vec![50.0, 50.0, 50.0, 50.0, 50.0];
        let result = sma(&prices, 3);

        assert_eq!(result.len(), 5);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        for i in 2..5 {
            assert!((result[i] - 50.0).abs() < 1e-10);
        }
    }

    #[test]
    fn test_sma_linear_increase() {
        let prices = vec![100.0, 110.0, 120.0, 130.0, 140.0];
        let result = sma(&prices, 3);

        assert!((result[2] - 110.0).abs() < 1e-10);
        assert!((result[3] - 120.0).abs() < 1e-10);
        assert!((result[4] - 130.0).abs() < 1e-10);
    }

    #[test]
    fn test_sma_single_element() {
        let prices = vec![100.0];
        let result = sma(&prices, 1);
        assert_eq!(result.len(), 1);
        assert!((result[0] - 100.0).abs() < 1e-10);

        let result = sma(&prices, 2);
        assert_eq!(result.len(), 1);
        assert!(result[0].is_nan());
    }

    #[test]
    fn test_sma_two_elements() {
        let prices = vec![100.0, 120.0];
        let result = sma(&prices, 2);

        assert_eq!(result.len(), 2);
        assert!(result[0].is_nan());
        assert!((result[1] - 110.0).abs() < 1e-10);
    }

    #[test]
    fn test_ema_basic() {
        let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
        let result = ema(&prices, 3);

        assert_eq!(result.len(), 5);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        assert!((result[2] - 11.0).abs() < 1e-10);
        assert!((result[3] - 11.0).abs() < 1e-10);
        assert!((result[4] - 12.0).abs() < 1e-10);
    }

    #[test]
    fn test_ema_period_1() {
        let prices = vec![100.0, 105.0, 103.0, 108.0];
        let result = ema(&prices, 1);

        assert_eq!(result.len(), 4);
        for i in 0..4 {
            assert!((result[i] - prices[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_ema_empty_input() {
        let prices: Vec<f64> = vec![];
        let result = ema(&prices, 3);
        assert!(result.is_empty());
    }

    #[test]
    fn test_ema_period_zero() {
        let prices = vec![100.0, 101.0, 102.0];
        let result = ema(&prices, 0);
        assert_eq!(result.len(), 3);
        assert!(result.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_ema_period_larger_than_data() {
        let prices = vec![100.0, 101.0];
        let result = ema(&prices, 5);
        assert_eq!(result.len(), 2);
        assert!(result.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_ema_constant_prices() {
        let prices = vec![50.0, 50.0, 50.0, 50.0, 50.0];
        let result = ema(&prices, 3);

        assert_eq!(result.len(), 5);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        for i in 2..5 {
            assert!((result[i] - 50.0).abs() < 1e-10);
        }
    }

    #[test]
    fn test_ema_smoothing_factor() {
        let prices = vec![22.0, 22.5, 23.0, 22.5, 22.0, 22.5, 23.0, 23.5, 24.0, 24.5];
        let result = ema(&prices, 9);

        for i in 0..8 {
            assert!(result[i].is_nan());
        }

        let expected_sma: f64 = prices[..9].iter().sum::<f64>() / 9.0;
        assert!((result[8] - expected_sma).abs() < 1e-10);

        let multiplier = 2.0 / (9.0 + 1.0);
        let expected_ema9 = (prices[9] - expected_sma) * multiplier + expected_sma;
        assert!((result[9] - expected_ema9).abs() < 1e-10);
    }

    #[test]
    fn test_ema_vs_sma_first_value() {
        let prices = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let ema_result = ema(&prices, 3);
        let sma_result = sma(&prices, 3);

        assert!((ema_result[2] - sma_result[2]).abs() < 1e-10);
    }

    #[test]
    fn test_ema_reacts_faster_than_sma() {
        let prices = vec![100.0, 100.0, 100.0, 150.0, 150.0];
        let ema_result = ema(&prices, 3);
        let sma_result = sma(&prices, 3);

        assert!(ema_result[3] > sma_result[3]);
        assert!(ema_result[4] > sma_result[4]);
    }

    #[test]
    fn test_ema_single_element() {
        let prices = vec![100.0];
        let result = ema(&prices, 1);
        assert_eq!(result.len(), 1);
        assert!((result[0] - 100.0).abs() < 1e-10);

        let result = ema(&prices, 2);
        assert_eq!(result.len(), 1);
        assert!(result[0].is_nan());
    }

    #[test]
    fn test_ema_two_elements() {
        let prices = vec![100.0, 120.0];
        let result = ema(&prices, 2);

        assert_eq!(result.len(), 2);
        assert!(result[0].is_nan());
        assert!((result[1] - 110.0).abs() < 1e-10);
    }

    #[test]
    fn test_ema_full_period() {
        let prices = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let result = ema(&prices, 5);

        assert_eq!(result.len(), 5);
        for i in 0..4 {
            assert!(result[i].is_nan());
        }
        assert!((result[4] - 30.0).abs() < 1e-10);
    }

    #[test]
    fn test_ema_multiplier_calculation() {
        let prices = vec![10.0, 20.0, 30.0];
        let result = ema(&prices, 2);

        assert!((result[1] - 15.0).abs() < 1e-10);

        let multiplier = 2.0 / 3.0;
        let expected = (30.0 - 15.0) * multiplier + 15.0;
        assert!((result[2] - expected).abs() < 1e-10);
    }

    #[test]
    fn test_ema_with_config_default_smoothing() {
        let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
        let config = EmaConfig::new(3);
        let result = ema_with_config(&prices, &config);

        let direct_result = ema(&prices, 3);
        for i in 0..prices.len() {
            if result[i].is_nan() {
                assert!(direct_result[i].is_nan());
            } else {
                assert!((result[i] - direct_result[i]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_ema_with_config_custom_smoothing() {
        let prices = vec![100.0, 110.0, 105.0, 115.0];
        let config = EmaConfig::with_smoothing(2, 0.5);
        let result = ema_with_config(&prices, &config);

        assert!(result[0].is_nan());
        assert!((result[1] - 105.0).abs() < 1e-10);
        let expected_2 = (105.0 - 105.0) * 0.5 + 105.0;
        assert!((result[2] - expected_2).abs() < 1e-10);
        let expected_3 = (115.0 - 105.0) * 0.5 + 105.0;
        assert!((result[3] - expected_3).abs() < 1e-10);
    }

    #[test]
    fn test_sma_ema_same_length_output() {
        let prices = vec![100.0, 105.0, 102.0, 108.0, 110.0, 107.0];
        let sma_result = sma(&prices, 3);
        let ema_result = ema(&prices, 3);

        assert_eq!(sma_result.len(), prices.len());
        assert_eq!(ema_result.len(), prices.len());
    }

    #[test]
    fn test_sma_ema_same_nan_positions() {
        let prices = vec![100.0, 105.0, 102.0, 108.0, 110.0];
        let sma_result = sma(&prices, 4);
        let ema_result = ema(&prices, 4);

        for i in 0..prices.len() {
            assert_eq!(sma_result[i].is_nan(), ema_result[i].is_nan());
        }
    }

    #[test]
    fn test_practical_stock_prices() {
        let prices = vec![
            52000.0, 52500.0, 51800.0, 53000.0, 52700.0, 53200.0, 54000.0, 53500.0, 54200.0,
            55000.0,
        ];

        let sma_5 = sma(&prices, 5);
        let ema_5 = ema(&prices, 5);

        for i in 0..4 {
            assert!(sma_5[i].is_nan());
            assert!(ema_5[i].is_nan());
        }

        for i in 4..10 {
            assert!(!sma_5[i].is_nan());
            assert!(!ema_5[i].is_nan());
            assert!(sma_5[i] > 50000.0 && sma_5[i] < 60000.0);
            assert!(ema_5[i] > 50000.0 && ema_5[i] < 60000.0);
        }
    }

    #[test]
    fn test_sma_20_day_standard_period() {
        let prices: Vec<f64> = (0..30).map(|i| 50000.0 + (i as f64) * 100.0).collect();
        let result = sma(&prices, 20);

        for i in 0..19 {
            assert!(result[i].is_nan());
        }
        for i in 19..30 {
            assert!(!result[i].is_nan());
        }
    }

    #[test]
    fn test_sma_large_dataset() {
        let prices: Vec<f64> = (0..1000).map(|i| 100.0 + (i as f64) * 0.1).collect();
        let result = sma(&prices, 20);

        assert_eq!(result.len(), 1000);
        assert!(result[18].is_nan());
        assert!(!result[19].is_nan());
    }

    #[test]
    fn test_ema_large_dataset() {
        let prices: Vec<f64> = (0..1000).map(|i| 100.0 + (i as f64) * 0.1).collect();
        let result = ema(&prices, 20);

        assert_eq!(result.len(), 1000);
        assert!(result[18].is_nan());
        assert!(!result[19].is_nan());
    }
}
