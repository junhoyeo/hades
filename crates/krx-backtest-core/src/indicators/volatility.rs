//! Volatility indicators for measuring market uncertainty and range.
//!
//! This module provides volatility indicators commonly used to measure
//! price dispersion and set dynamic stops/targets in Korean stock (KOSPI/KOSDAQ) trading.
//!
//! # Indicators
//!
//! - **Bollinger Bands**: Envelope around a moving average based on standard deviation
//! - **ATR (Average True Range)**: Measures market volatility using price range
//!
//! # Usage
//!
//! ```
//! use krx_backtest_core::indicators::volatility::{bollinger_bands, atr};
//!
//! // Bollinger Bands (5-day, 2 std dev) - using 5 data points for example
//! let close = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0];
//! let bb = bollinger_bands(&close, 5, 2.0);
//! assert_eq!(bb.middle.len(), 3); // 7 - 5 + 1 = 3 windows
//!
//! // ATR with 3 periods
//! let high = vec![105.0, 107.0, 106.0, 108.0, 110.0];
//! let low = vec![99.0, 101.0, 100.0, 102.0, 104.0];
//! let close = vec![102.0, 105.0, 103.0, 106.0, 108.0];
//! let atr_3 = atr(&high, &low, &close, 3);
//! assert_eq!(atr_3.len(), 4); // len - 1 TR values
//! ```
//!
//! # Common Applications
//!
//! - Bollinger Bands: Identify overbought/oversold, volatility squeeze
//! - ATR: Position sizing, trailing stop distances, volatility filters
//!
//! # Korean Market Context (한국 시장)
//!
//! - Bollinger Bands help identify mean reversion opportunities
//! - ATR is used for 손절매 (stop-loss) placement
//! - Korean stocks can have ±30% daily limits, making volatility measurement important

use serde::{Deserialize, Serialize};

/// Configuration for Bollinger Bands calculation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BollingerBandsConfig {
    /// Moving average period (default: 20)
    pub period: usize,
    /// Number of standard deviations for bands (default: 2.0)
    pub std_dev_multiplier: f64,
}

impl Default for BollingerBandsConfig {
    fn default() -> Self {
        Self {
            period: 20,
            std_dev_multiplier: 2.0,
        }
    }
}

impl BollingerBandsConfig {
    /// Create a new Bollinger Bands configuration.
    pub fn new(period: usize, std_dev_multiplier: f64) -> Self {
        Self {
            period,
            std_dev_multiplier,
        }
    }

    /// Standard configuration (20, 2.0)
    pub fn standard() -> Self {
        Self::default()
    }

    /// Tight bands (20, 1.0) - for breakout detection
    pub fn tight() -> Self {
        Self {
            period: 20,
            std_dev_multiplier: 1.0,
        }
    }

    /// Wide bands (20, 3.0) - for extreme moves
    pub fn wide() -> Self {
        Self {
            period: 20,
            std_dev_multiplier: 3.0,
        }
    }
}

/// Configuration for ATR calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtrConfig {
    /// Number of periods for ATR calculation (default: 14)
    pub period: usize,
}

impl Default for AtrConfig {
    fn default() -> Self {
        Self { period: 14 }
    }
}

impl AtrConfig {
    /// Create a new ATR configuration with the specified period.
    pub fn new(period: usize) -> Self {
        Self { period }
    }
}

/// Result of Bollinger Bands calculation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BollingerBandsResult {
    /// Upper band (middle + std_dev * multiplier)
    pub upper: Vec<f64>,
    /// Middle band (SMA)
    pub middle: Vec<f64>,
    /// Lower band (middle - std_dev * multiplier)
    pub lower: Vec<f64>,
    /// Band width ((upper - lower) / middle)
    pub bandwidth: Vec<f64>,
    /// %B indicator ((price - lower) / (upper - lower))
    pub percent_b: Vec<f64>,
}

impl BollingerBandsResult {
    /// Check if price is above upper band at given index.
    pub fn is_above_upper(&self, index: usize, price: f64) -> bool {
        self.upper.get(index).is_some_and(|&upper| price > upper)
    }

    /// Check if price is below lower band at given index.
    pub fn is_below_lower(&self, index: usize, price: f64) -> bool {
        self.lower.get(index).is_some_and(|&lower| price < lower)
    }
}

/// Calculate Bollinger Bands for a price series.
///
/// Bollinger Bands consist of a middle band (SMA), plus upper and lower bands
/// at a specified number of standard deviations away from the middle.
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Arguments
/// * `prices` - Slice of price data (typically closing prices)
/// * `period` - Number of periods for the moving average (default: 20)
/// * `num_std` - Number of standard deviations for bands (default: 2.0)
///
/// # Returns
/// `BollingerBandsResult` with `upper`, `middle`, `lower`, `bandwidth`, and `percent_b`.
/// Each vector has length `prices.len() - period + 1`.
/// Returns empty result if `prices.len() < period` or `period == 0`.
///
/// # Algorithm
/// - `middle` = SMA(prices, period)
/// - `std_dev` = population standard deviation over the window
/// - `upper` = middle + num_std * std_dev
/// - `lower` = middle - num_std * std_dev
/// - `bandwidth` = (upper - lower) / middle
/// - `percent_b` = (current_price - lower) / (upper - lower)
pub fn bollinger_bands(prices: &[f64], period: usize, num_std: f64) -> BollingerBandsResult {
    if prices.is_empty() || period == 0 || period > prices.len() {
        return BollingerBandsResult::default();
    }

    let n = prices.len() - period + 1;
    let mut upper = Vec::with_capacity(n);
    let mut middle = Vec::with_capacity(n);
    let mut lower = Vec::with_capacity(n);
    let mut bandwidth = Vec::with_capacity(n);
    let mut percent_b = Vec::with_capacity(n);

    for i in 0..n {
        let window = &prices[i..i + period];
        let current_price = prices[i + period - 1];

        let sum: f64 = window.iter().sum();
        let sma = sum / period as f64;

        let variance: f64 = window.iter().map(|&p| (p - sma).powi(2)).sum::<f64>() / period as f64;
        let std_dev = variance.sqrt();

        let upper_val = sma + num_std * std_dev;
        let lower_val = sma - num_std * std_dev;

        middle.push(sma);
        upper.push(upper_val);
        lower.push(lower_val);

        let bw = if sma != 0.0 {
            (upper_val - lower_val) / sma
        } else {
            0.0
        };
        bandwidth.push(bw);

        let band_width = upper_val - lower_val;
        let pct_b = if band_width != 0.0 {
            (current_price - lower_val) / band_width
        } else {
            0.5
        };
        percent_b.push(pct_b);
    }

    BollingerBandsResult {
        upper,
        middle,
        lower,
        bandwidth,
        percent_b,
    }
}

/// Calculate Bollinger Bands with configuration struct.
pub fn bollinger_bands_with_config(
    prices: &[f64],
    config: &BollingerBandsConfig,
) -> BollingerBandsResult {
    bollinger_bands(prices, config.period, config.std_dev_multiplier)
}

/// Calculate Average True Range (ATR) using Wilder's smoothing method.
///
/// ATR measures market volatility by decomposing the entire range of an asset
/// price for a given period. Commonly used for position sizing and stop-loss placement.
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Arguments
/// * `high` - Slice of high prices
/// * `low` - Slice of low prices  
/// * `close` - Slice of closing prices
/// * `period` - Number of periods for ATR smoothing (default: 14)
///
/// # Returns
/// Vector of ATR values with length `high.len() - 1`.
/// - First `period - 1` values are `f64::NAN` (insufficient data for smoothing)
/// - Returns empty vector if inputs are invalid or mismatched
///
/// # Algorithm
/// 1. True Range = max(high - low, |high - prev_close|, |low - prev_close|)
/// 2. First ATR = SMA of first `period` TR values
/// 3. Subsequent ATR = prev_ATR + (TR - prev_ATR) / period (Wilder's smoothing)
pub fn atr(high: &[f64], low: &[f64], close: &[f64], period: usize) -> Vec<f64> {
    let len = high.len();
    if len < 2 || low.len() != len || close.len() != len || period == 0 {
        return vec![];
    }

    // Calculate True Range for each bar (starting from index 1)
    // TR[i] corresponds to bar i+1 in the original data
    let tr: Vec<f64> = (1..len)
        .map(|i| {
            let hl = high[i] - low[i];
            let hc = (high[i] - close[i - 1]).abs();
            let lc = (low[i] - close[i - 1]).abs();
            hl.max(hc).max(lc)
        })
        .collect();

    if tr.is_empty() {
        return vec![];
    }

    let tr_len = tr.len();
    let mut atr_values = vec![f64::NAN; tr_len];

    // Need at least `period` TR values for the first valid ATR
    if period > tr_len {
        // Not enough data for even one valid ATR value
        return atr_values;
    }

    // First valid ATR at index `period - 1` is SMA of first `period` TR values
    let first_atr: f64 = tr[..period].iter().sum::<f64>() / period as f64;
    atr_values[period - 1] = first_atr;

    // Subsequent ATR values use Wilder's smoothing
    let mut prev_atr = first_atr;
    for i in period..tr_len {
        let new_atr = prev_atr + (tr[i] - prev_atr) / period as f64;
        atr_values[i] = new_atr;
        prev_atr = new_atr;
    }

    atr_values
}

/// Calculate ATR with configuration struct.
pub fn atr_with_config(high: &[f64], low: &[f64], close: &[f64], config: &AtrConfig) -> Vec<f64> {
    atr(high, low, close, config.period)
}

/// Calculate True Range for a single bar.
#[inline]
pub fn true_range(high: f64, low: f64, prev_close: f64) -> f64 {
    let hl = high - low;
    let hc = (high - prev_close).abs();
    let lc = (low - prev_close).abs();
    hl.max(hc).max(lc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bollinger_bands_config_default() {
        let config = BollingerBandsConfig::default();
        assert_eq!(config.period, 20);
        assert_eq!(config.std_dev_multiplier, 2.0);
    }

    #[test]
    fn test_bollinger_bands_config_tight() {
        let config = BollingerBandsConfig::tight();
        assert_eq!(config.std_dev_multiplier, 1.0);
    }

    #[test]
    fn test_atr_config_default() {
        let config = AtrConfig::default();
        assert_eq!(config.period, 14);
    }

    #[test]
    fn test_bollinger_bands_result_checks() {
        let result = BollingerBandsResult {
            upper: vec![110.0, 112.0],
            middle: vec![100.0, 102.0],
            lower: vec![90.0, 92.0],
            bandwidth: vec![0.2, 0.196],
            percent_b: vec![0.5, 0.6],
        };

        assert!(result.is_above_upper(0, 115.0));
        assert!(!result.is_above_upper(0, 105.0));
        assert!(result.is_below_lower(0, 85.0));
        assert!(!result.is_below_lower(0, 95.0));
    }

    #[test]
    fn test_bollinger_bands_basic() {
        let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0];
        let result = bollinger_bands(&prices, 5, 2.0);

        assert_eq!(result.middle.len(), 3);
        assert_eq!(result.upper.len(), 3);
        assert_eq!(result.lower.len(), 3);
    }

    #[test]
    fn test_bollinger_bands_first_window() {
        let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0];
        let result = bollinger_bands(&prices, 5, 2.0);

        assert_eq!(result.middle.len(), 1);

        let expected_middle = (100.0 + 102.0 + 101.0 + 103.0 + 105.0) / 5.0;
        assert!((result.middle[0] - expected_middle).abs() < 1e-10);

        let mean = expected_middle;
        let variance = [
            (100.0 - mean),
            (102.0 - mean),
            (101.0 - mean),
            (103.0 - mean),
            (105.0 - mean),
        ]
        .iter()
        .map(|d| d.powi(2))
        .sum::<f64>()
            / 5.0;
        let std_dev = variance.sqrt();

        let expected_upper = mean + 2.0 * std_dev;
        let expected_lower = mean - 2.0 * std_dev;

        assert!((result.upper[0] - expected_upper).abs() < 1e-10);
        assert!((result.lower[0] - expected_lower).abs() < 1e-10);
    }

    #[test]
    fn test_bollinger_bands_constant_prices() {
        let prices = vec![100.0; 10];
        let result = bollinger_bands(&prices, 5, 2.0);

        assert_eq!(result.middle.len(), 6);
        for i in 0..result.middle.len() {
            assert!((result.middle[i] - 100.0).abs() < 1e-10);
            assert!((result.upper[i] - 100.0).abs() < 1e-10);
            assert!((result.lower[i] - 100.0).abs() < 1e-10);
        }
    }

    #[test]
    fn test_bollinger_bands_empty() {
        let result = bollinger_bands(&[], 20, 2.0);
        assert!(result.middle.is_empty());
    }

    #[test]
    fn test_bollinger_bands_period_too_large() {
        let prices = vec![100.0, 101.0, 102.0];
        let result = bollinger_bands(&prices, 5, 2.0);
        assert!(result.middle.is_empty());
    }

    #[test]
    fn test_bollinger_bands_zero_period() {
        let prices = vec![100.0, 101.0, 102.0];
        let result = bollinger_bands(&prices, 0, 2.0);
        assert!(result.middle.is_empty());
    }

    #[test]
    fn test_bollinger_bands_band_ordering() {
        let prices = vec![100.0, 110.0, 95.0, 105.0, 120.0, 90.0, 100.0];
        let result = bollinger_bands(&prices, 3, 2.0);

        for i in 0..result.middle.len() {
            assert!(result.upper[i] >= result.middle[i]);
            assert!(result.middle[i] >= result.lower[i]);
        }
    }

    #[test]
    fn test_bollinger_bands_with_config() {
        let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0];
        let config = BollingerBandsConfig::new(5, 2.0);
        let result = bollinger_bands_with_config(&prices, &config);

        assert_eq!(result.middle.len(), 3);
    }

    #[test]
    fn test_bollinger_bands_bandwidth() {
        let prices = vec![100.0, 110.0, 95.0, 105.0, 120.0];
        let result = bollinger_bands(&prices, 5, 2.0);

        assert_eq!(result.bandwidth.len(), 1);
        let expected_bw = (result.upper[0] - result.lower[0]) / result.middle[0];
        assert!((result.bandwidth[0] - expected_bw).abs() < 1e-10);
    }

    #[test]
    fn test_bollinger_bands_percent_b() {
        let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0];
        let result = bollinger_bands(&prices, 5, 2.0);

        let current_price = 105.0;
        let expected_pct_b =
            (current_price - result.lower[0]) / (result.upper[0] - result.lower[0]);
        assert!((result.percent_b[0] - expected_pct_b).abs() < 1e-10);
    }

    #[test]
    fn test_atr_basic() {
        let high = vec![105.0, 107.0, 106.0, 108.0, 110.0, 109.0];
        let low = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0];
        let close = vec![103.0, 106.0, 102.0, 107.0, 108.0, 105.0];

        let result = atr(&high, &low, &close, 3);

        assert_eq!(result.len(), 5);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        for &value in &result[2..] {
            assert!(!value.is_nan());
            assert!(value >= 0.0);
        }
    }

    #[test]
    fn test_atr_true_range_calculation() {
        let high = vec![100.0, 105.0];
        let low = vec![95.0, 100.0];
        let close = vec![98.0, 103.0];

        let result = atr(&high, &low, &close, 1);

        assert_eq!(result.len(), 1);
        assert!((result[0] - 7.0).abs() < 1e-10);
    }

    #[test]
    fn test_atr_gap_up() {
        let high = vec![100.0, 120.0];
        let low = vec![95.0, 115.0];
        let close = vec![98.0, 118.0];

        let result = atr(&high, &low, &close, 1);

        assert!((result[0] - 22.0).abs() < 1e-10);
    }

    #[test]
    fn test_atr_gap_down() {
        let high = vec![100.0, 85.0];
        let low = vec![95.0, 80.0];
        let close = vec![98.0, 82.0];

        let result = atr(&high, &low, &close, 1);

        assert!((result[0] - 18.0).abs() < 1e-10);
    }

    #[test]
    fn test_atr_wilder_smoothing() {
        let high = vec![100.0, 105.0, 108.0, 106.0];
        let low = vec![95.0, 100.0, 101.0, 103.0];
        let close = vec![98.0, 102.0, 105.0, 104.0];

        let result = atr(&high, &low, &close, 3);
        assert_eq!(result.len(), 3);

        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        let first_valid_atr = (7.0 + 7.0 + 3.0) / 3.0;
        assert!((result[2] - first_valid_atr).abs() < 1e-10);
    }

    #[test]
    fn test_atr_empty() {
        let result = atr(&[], &[], &[], 14);
        assert!(result.is_empty());
    }

    #[test]
    fn test_atr_single_bar() {
        let result = atr(&[100.0], &[95.0], &[98.0], 14);
        assert!(result.is_empty());
    }

    #[test]
    fn test_atr_mismatched_lengths() {
        let high = vec![100.0, 105.0];
        let low = vec![95.0];
        let close = vec![98.0, 102.0];

        let result = atr(&high, &low, &close, 14);
        assert!(result.is_empty());
    }

    #[test]
    fn test_atr_zero_period() {
        let high = vec![100.0, 105.0];
        let low = vec![95.0, 100.0];
        let close = vec![98.0, 102.0];

        let result = atr(&high, &low, &close, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_atr_constant_prices() {
        let high = vec![100.0, 100.0, 100.0, 100.0];
        let low = vec![100.0, 100.0, 100.0, 100.0];
        let close = vec![100.0, 100.0, 100.0, 100.0];

        let result = atr(&high, &low, &close, 3);
        assert_eq!(result.len(), 3);

        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        assert!(result[2].abs() < 1e-10);
    }

    #[test]
    fn test_atr_with_config() {
        let high = vec![105.0, 107.0, 106.0, 108.0, 110.0];
        let low = vec![100.0, 102.0, 101.0, 103.0, 105.0];
        let close = vec![103.0, 106.0, 102.0, 107.0, 108.0];

        let config = AtrConfig::new(3);
        let result = atr_with_config(&high, &low, &close, &config);

        assert_eq!(result.len(), 4);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        assert!(!result[2].is_nan());
        assert!(!result[3].is_nan());
    }

    #[test]
    fn test_true_range_basic() {
        let tr = true_range(105.0, 100.0, 98.0);
        assert!((tr - 7.0).abs() < 1e-10);
    }

    #[test]
    fn test_true_range_gap_up() {
        let tr = true_range(120.0, 115.0, 98.0);
        assert!((tr - 22.0).abs() < 1e-10);
    }

    #[test]
    fn test_true_range_gap_down() {
        let tr = true_range(85.0, 80.0, 98.0);
        assert!((tr - 18.0).abs() < 1e-10);
    }

    #[test]
    fn test_atr_period_larger_than_data() {
        let high = vec![100.0, 105.0, 108.0];
        let low = vec![95.0, 100.0, 103.0];
        let close = vec![98.0, 102.0, 106.0];

        let result = atr(&high, &low, &close, 14);
        assert_eq!(result.len(), 2);
        assert!(result.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_bollinger_bands_rolling_windows() {
        let prices = vec![100.0, 101.0, 102.0, 103.0, 104.0, 105.0];
        let result = bollinger_bands(&prices, 3, 2.0);

        assert_eq!(result.middle.len(), 4);
        assert!((result.middle[0] - 101.0).abs() < 1e-10);
        assert!((result.middle[1] - 102.0).abs() < 1e-10);
        assert!((result.middle[2] - 103.0).abs() < 1e-10);
        assert!((result.middle[3] - 104.0).abs() < 1e-10);
    }
}
