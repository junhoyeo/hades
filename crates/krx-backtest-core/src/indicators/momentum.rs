//! Momentum oscillators for identifying overbought/oversold conditions.
//!
//! This module provides momentum indicators commonly used to identify
//! potential reversals and trend strength in Korean stock (KOSPI/KOSDAQ) trading.
//!
//! # Indicators
//!
//! - **RSI (Relative Strength Index)**: Measures speed and magnitude of price changes (0-100)
//! - **MACD (Moving Average Convergence Divergence)**: Trend-following momentum indicator
//! - **Stochastic Oscillator**: Compares closing price to price range over a period
//!
//! # Usage
//!
//! ```rust,ignore
//! use krx_backtest_core::indicators::momentum::{rsi, macd, stochastic};
//!
//! let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0];
//!
//! // 14-day RSI (standard)
//! let rsi_14 = rsi(&prices, 14);
//!
//! // MACD with standard parameters (12, 26, 9)
//! let macd_result = macd(&prices, 12, 26, 9);
//! ```
//!
//! # Common Signals
//!
//! - RSI > 70: Overbought (potential sell signal)
//! - RSI < 30: Oversold (potential buy signal)
//! - MACD crosses above signal line: Bullish
//! - MACD crosses below signal line: Bearish

use serde::{Deserialize, Serialize};

/// Configuration for RSI calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RsiConfig {
    /// Number of periods for RSI calculation (default: 14)
    pub period: usize,
}

impl Default for RsiConfig {
    fn default() -> Self {
        Self { period: 14 }
    }
}

impl RsiConfig {
    /// Create a new RSI configuration with the specified period.
    pub fn new(period: usize) -> Self {
        Self { period }
    }
}

/// Configuration for MACD calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacdConfig {
    /// Fast EMA period (default: 12)
    pub fast_period: usize,
    /// Slow EMA period (default: 26)
    pub slow_period: usize,
    /// Signal line EMA period (default: 9)
    pub signal_period: usize,
}

impl Default for MacdConfig {
    fn default() -> Self {
        Self {
            fast_period: 12,
            slow_period: 26,
            signal_period: 9,
        }
    }
}

impl MacdConfig {
    /// Create a new MACD configuration with custom periods.
    pub fn new(fast_period: usize, slow_period: usize, signal_period: usize) -> Self {
        Self {
            fast_period,
            slow_period,
            signal_period,
        }
    }
}

/// Configuration for Stochastic Oscillator calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StochasticConfig {
    /// %K period (default: 14)
    pub k_period: usize,
    /// %K smoothing period (default: 3)
    pub k_smoothing: usize,
    /// %D period (default: 3)
    pub d_period: usize,
}

impl Default for StochasticConfig {
    fn default() -> Self {
        Self {
            k_period: 14,
            k_smoothing: 3,
            d_period: 3,
        }
    }
}

impl StochasticConfig {
    /// Create a new Stochastic configuration with custom periods.
    pub fn new(k_period: usize, k_smoothing: usize, d_period: usize) -> Self {
        Self {
            k_period,
            k_smoothing,
            d_period,
        }
    }

    /// Standard fast stochastic (14, 3, 3)
    pub fn fast() -> Self {
        Self::default()
    }

    /// Slow stochastic (14, 3, 3 with additional smoothing)
    pub fn slow() -> Self {
        Self {
            k_period: 14,
            k_smoothing: 3,
            d_period: 3,
        }
    }
}

/// Result of MACD calculation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacdResult {
    /// MACD line (fast EMA - slow EMA)
    pub macd_line: Vec<f64>,
    /// Signal line (EMA of MACD line)
    pub signal_line: Vec<f64>,
    /// Histogram (MACD line - signal line)
    pub histogram: Vec<f64>,
}

/// Result of Stochastic calculation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StochasticResult {
    /// %K line (fast stochastic)
    pub k_line: Vec<f64>,
    /// %D line (signal line, SMA of %K)
    pub d_line: Vec<f64>,
}

/// Calculate the Relative Strength Index (RSI / 상대강도지수).
///
/// RSI is a momentum oscillator that measures the speed and magnitude of
/// recent price changes to evaluate overbought or oversold conditions.
///
/// This implementation uses **Wilder's smoothing method** (also known as
/// exponential moving average with α = 1/period), which is the original
/// and most commonly used RSI calculation method.
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Algorithm
///
/// 1. Calculate price changes: `change[i] = price[i] - price[i-1]`
/// 2. Separate gains (positive changes) and losses (absolute negative changes)
/// 3. Calculate initial average gain/loss: SMA of first `period` values
/// 4. Apply Wilder's smoothing for subsequent values:
///    ```text
///    avg_gain = (prev_avg_gain * (period - 1) + current_gain) / period
///    avg_loss = (prev_avg_loss * (period - 1) + current_loss) / period
///    ```
/// 5. Calculate RS (Relative Strength): `RS = avg_gain / avg_loss`
/// 6. Calculate RSI: `RSI = 100 - 100 / (1 + RS)`
///
/// # Arguments
///
/// * `prices` - Slice of closing prices (typically f64)
/// * `period` - Lookback period (typically 14 for daily data)
///
/// # Returns
///
/// A vector of RSI values where:
/// - First `period` values are `f64::NAN` (insufficient data)
/// - Remaining values are in range [0, 100]
/// - RSI = 100 when avg_loss = 0 (all gains, no losses)
/// - RSI = 0 when avg_gain = 0 (all losses, no gains)
///
/// # Edge Cases
///
/// - If `prices.len() < period + 1`: Returns vector of all NaN values
/// - If `period == 0`: Returns vector of all NaN values
/// - Division by zero (avg_loss = 0): RSI = 100
///
/// # Korean Market Usage (한국 시장)
///
/// | RSI Level | Condition | Korean Term | Trading Signal |
/// |-----------|-----------|-------------|----------------|
/// | RSI > 70 | Overbought | 과매수 | Potential sell |
/// | RSI < 30 | Oversold | 과매도 | Potential buy |
/// | RSI 50 | Neutral | 중립 | No clear signal |
///
/// # Examples
///
/// ```
/// use krx_backtest_core::indicators::rsi;
///
/// // Example: 15 daily closing prices
/// let prices = vec![
///     44.0, 44.5, 44.0, 43.5, 44.5,
///     44.0, 44.5, 45.0, 45.5, 46.0,
///     46.5, 47.0, 47.5, 48.0, 47.5,
/// ];
///
/// // Calculate 14-period RSI
/// let rsi_values = rsi(&prices, 14);
///
/// // First 14 values are NaN (insufficient data)
/// for i in 0..14 {
///     assert!(rsi_values[i].is_nan(), "Value at {} should be NaN", i);
/// }
///
/// // 15th value (index 14) is the first valid RSI
/// let first_rsi = rsi_values[14];
/// assert!(!first_rsi.is_nan(), "First RSI should be valid");
/// assert!(first_rsi >= 0.0 && first_rsi <= 100.0, "RSI should be in [0, 100]");
/// ```
///
/// ```
/// use krx_backtest_core::indicators::rsi;
///
/// // Edge case: insufficient data
/// let short_prices = vec![100.0, 105.0, 103.0];
/// let rsi_values = rsi(&short_prices, 14);
/// assert!(rsi_values.iter().all(|v| v.is_nan()));
/// ```
///
/// # References
///
/// - Wilder, J. W. (1978). New Concepts in Technical Trading Systems
/// - Original RSI formula uses smoothed moving average with factor 1/period
#[inline]
pub fn rsi(prices: &[f64], period: usize) -> Vec<f64> {
    // Edge case: period is 0 or too few prices
    if period == 0 || prices.len() < period + 1 {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let mut result = vec![f64::NAN; n];

    // Step 1: Calculate price changes
    // changes[i] = prices[i+1] - prices[i], so changes.len() = n - 1
    let changes: Vec<f64> = prices.windows(2).map(|w| w[1] - w[0]).collect();

    // Step 2: Separate gains and losses
    // Gain = positive change, Loss = absolute value of negative change
    let gains: Vec<f64> = changes
        .iter()
        .map(|&c| if c > 0.0 { c } else { 0.0 })
        .collect();
    let losses: Vec<f64> = changes
        .iter()
        .map(|&c| if c < 0.0 { -c } else { 0.0 })
        .collect();

    // Step 3: Calculate initial average gain/loss (SMA of first `period` values)
    let mut avg_gain: f64 = gains[..period].iter().sum::<f64>() / period as f64;
    let mut avg_loss: f64 = losses[..period].iter().sum::<f64>() / period as f64;

    // Step 4: Calculate first RSI value (at index `period`)
    // changes[0..period] correspond to price changes from prices[0] to prices[period]
    // So the first RSI value is at index `period` in the result
    let rs = if avg_loss == 0.0 {
        f64::INFINITY // Will result in RSI = 100
    } else {
        avg_gain / avg_loss
    };
    result[period] = 100.0 - 100.0 / (1.0 + rs);

    // Step 5: Calculate subsequent RSI values using Wilder's smoothing
    // For each change from index `period` onwards
    for i in period..changes.len() {
        let change = changes[i];
        let (gain, loss) = if change > 0.0 {
            (change, 0.0)
        } else {
            (0.0, -change)
        };

        // Wilder's smoothing: avg = (prev_avg * (period - 1) + current) / period
        avg_gain = (avg_gain * (period - 1) as f64 + gain) / period as f64;
        avg_loss = (avg_loss * (period - 1) as f64 + loss) / period as f64;

        // Calculate RSI
        let rs = if avg_loss == 0.0 {
            f64::INFINITY // RSI = 100
        } else {
            avg_gain / avg_loss
        };
        // i+1 because changes[i] corresponds to the change ending at prices[i+1]
        result[i + 1] = 100.0 - 100.0 / (1.0 + rs);
    }

    result
}

/// Calculate MACD (Moving Average Convergence Divergence / MACD 지표).
///
/// MACD is a trend-following momentum indicator that shows the relationship
/// between two exponential moving averages (EMAs) of a security's price.
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Algorithm
///
/// 1. Calculate fast EMA (typically 12-period)
/// 2. Calculate slow EMA (typically 26-period)
/// 3. MACD Line = Fast EMA - Slow EMA
/// 4. Signal Line = EMA of MACD Line (typically 9-period)
/// 5. Histogram = MACD Line - Signal Line
///
/// # Arguments
/// * `prices` - Slice of price data (typically closing prices)
/// * `fast_period` - Fast EMA period (default: 12)
/// * `slow_period` - Slow EMA period (default: 26)
/// * `signal_period` - Signal line EMA period (default: 9)
///
/// # Returns
/// `MacdResult` containing:
/// - `macd_line`: Fast EMA - Slow EMA
/// - `signal_line`: EMA of MACD line
/// - `histogram`: MACD line - Signal line
///
/// All vectors have length equal to input prices. Values are `f64::NAN` where
/// insufficient data exists for calculation.
///
/// # Edge Cases
/// - Empty prices → empty result
/// - `fast_period == 0` or `slow_period == 0` or `signal_period == 0` → all NaN
/// - `fast_period >= slow_period` → works but unusual (typically fast < slow)
/// - Insufficient data → NaN values at start
///
/// # Korean Market Usage (한국 시장)
///
/// | Signal | Condition | Korean Term | Trading Signal |
/// |--------|-----------|-------------|----------------|
/// | Bullish | MACD crosses above signal | 골든크로스 | Buy signal |
/// | Bearish | MACD crosses below signal | 데드크로스 | Sell signal |
/// | Divergence | Price makes new high, MACD doesn't | 다이버전스 | Potential reversal |
///
/// # Examples
///
/// ```
/// use krx_backtest_core::indicators::macd;
///
/// // Example: 30 daily closing prices
/// let prices: Vec<f64> = (0..30).map(|i| 100.0 + (i as f64) * 0.5).collect();
///
/// // Calculate MACD with standard parameters (12, 26, 9)
/// let result = macd(&prices, 12, 26, 9);
///
/// // First 25 values are NaN (need 26 for slow EMA)
/// for i in 0..25 {
///     assert!(result.macd_line[i].is_nan());
/// }
///
/// // From index 25, MACD line is valid
/// assert!(!result.macd_line[25].is_nan());
///
/// // Signal line needs additional 9 periods after MACD becomes valid
/// // So first valid signal is at index 25 + 8 = 33, but we only have 30 prices
/// // Signal line will have fewer valid values
/// ```
///
/// # References
///
/// - Gerald Appel developed MACD in the late 1970s
/// - Standard parameters (12, 26, 9) work well for daily charts
#[inline]
pub fn macd(
    prices: &[f64],
    fast_period: usize,
    slow_period: usize,
    signal_period: usize,
) -> MacdResult {
    use crate::indicators::trend::ema;

    let n = prices.len();

    // Edge cases
    if n == 0 {
        return MacdResult::default();
    }
    if fast_period == 0 || slow_period == 0 || signal_period == 0 {
        return MacdResult {
            macd_line: vec![f64::NAN; n],
            signal_line: vec![f64::NAN; n],
            histogram: vec![f64::NAN; n],
        };
    }

    // Step 1 & 2: Calculate fast and slow EMAs
    let fast_ema = ema(prices, fast_period);
    let slow_ema = ema(prices, slow_period);

    // Step 3: MACD Line = Fast EMA - Slow EMA
    let mut macd_line = vec![f64::NAN; n];
    for i in 0..n {
        if !fast_ema[i].is_nan() && !slow_ema[i].is_nan() {
            macd_line[i] = fast_ema[i] - slow_ema[i];
        }
    }

    // Step 4: Signal Line = EMA of MACD Line
    // We need to compute EMA on the valid MACD values
    // First valid MACD is at index (slow_period - 1) since slow is larger
    let first_valid_macd = slow_period.saturating_sub(1);

    let mut signal_line = vec![f64::NAN; n];

    // Extract valid MACD values for signal calculation
    if first_valid_macd < n {
        let valid_macd_values: Vec<f64> = macd_line[first_valid_macd..].to_vec();

        if !valid_macd_values.is_empty() {
            let signal_ema = ema(&valid_macd_values, signal_period);

            // Map signal EMA back to original indices
            for (i, &val) in signal_ema.iter().enumerate() {
                let original_idx = first_valid_macd + i;
                if original_idx < n {
                    signal_line[original_idx] = val;
                }
            }
        }
    }

    // Step 5: Histogram = MACD Line - Signal Line
    let mut histogram = vec![f64::NAN; n];
    for i in 0..n {
        if !macd_line[i].is_nan() && !signal_line[i].is_nan() {
            histogram[i] = macd_line[i] - signal_line[i];
        }
    }

    MacdResult {
        macd_line,
        signal_line,
        histogram,
    }
}

/// Calculate MACD with configuration struct.
#[inline]
pub fn macd_with_config(prices: &[f64], config: &MacdConfig) -> MacdResult {
    macd(
        prices,
        config.fast_period,
        config.slow_period,
        config.signal_period,
    )
}

/// Calculate Stochastic Oscillator (스토캐스틱 오실레이터).
///
/// The Stochastic Oscillator is a momentum indicator that compares a security's
/// closing price to its price range over a given period. It generates overbought
/// and oversold signals, making it popular for identifying potential reversals.
///
/// This implementation calculates the **Slow Stochastic**, which applies SMA
/// smoothing to the Raw %K before calculating %D.
///
/// # Input Requirements
///
/// **Input must contain only finite values (no NaN/Inf).** Behavior is undefined
/// if input contains non-finite values.
///
/// # Algorithm
///
/// 1. **Raw %K** (Fast Stochastic):
///    ```text
///    Raw %K = 100 × (Close - Lowest Low) / (Highest High - Lowest Low)
///    ```
///    Where Lowest Low and Highest High are over the `k_period`.
///
/// 2. **%K** (Slow Stochastic):
///    ```text
///    %K = SMA(Raw %K, k_smoothing)
///    ```
///    Smoothing reduces noise and false signals.
///
/// 3. **%D** (Signal Line):
///    ```text
///    %D = SMA(%K, d_period)
///    ```
///    The signal line used for crossover signals.
///
/// # Arguments
///
/// * `high` - Slice of high prices for each period
/// * `low` - Slice of low prices for each period
/// * `close` - Slice of closing prices for each period
/// * `config` - Stochastic configuration with k_period, k_smoothing, d_period
///
/// # Returns
///
/// `StochasticResult` containing:
/// - `k_line`: Smoothed %K values (0-100 range)
/// - `d_line`: %D signal line values (0-100 range)
///
/// Both vectors have the same length as input. Early values are `f64::NAN`
/// where insufficient data exists:
/// - %K becomes valid at index `k_period + k_smoothing - 2`
/// - %D becomes valid at index `k_period + k_smoothing + d_period - 3`
///
/// # Edge Cases
///
/// - Empty input or mismatched lengths → empty result
/// - Any period == 0 → all NaN values
/// - Range == 0 (highest == lowest) → %K = 50.0 (neutral)
/// - Insufficient data → NaN values for warmup period
///
/// # Korean Market Usage (한국 시장)
///
/// | Level | Condition | Korean Term | Trading Signal |
/// |-------|-----------|-------------|----------------|
/// | %K > 80 | Overbought | 과매수 | Potential sell |
/// | %K < 20 | Oversold | 과매도 | Potential buy |
/// | %K crosses above %D | Bullish crossover | 골든크로스 | Buy signal |
/// | %K crosses below %D | Bearish crossover | 데드크로스 | Sell signal |
///
/// # Common Parameters
///
/// | Setting | k_period | k_smoothing | d_period | Use Case |
/// |---------|----------|-------------|----------|----------|
/// | Fast | 14 | 1 | 3 | Short-term trading |
/// | Slow | 14 | 3 | 3 | Standard (default) |
/// | Full | 14 | 3 | 3 | Most common |
///
/// # Examples
///
/// ```
/// use krx_backtest_core::indicators::momentum::{stochastic, StochasticConfig};
///
/// // Example: 20 days of OHLC data
/// let high = vec![
///     105.0, 106.0, 107.0, 106.5, 108.0, 109.0, 108.5, 110.0, 111.0, 110.5,
///     112.0, 113.0, 112.5, 114.0, 115.0, 114.5, 116.0, 117.0, 116.5, 118.0,
/// ];
/// let low = vec![
///     100.0, 101.0, 102.0, 101.5, 103.0, 104.0, 103.5, 105.0, 106.0, 105.5,
///     107.0, 108.0, 107.5, 109.0, 110.0, 109.5, 111.0, 112.0, 111.5, 113.0,
/// ];
/// let close = vec![
///     103.0, 104.0, 105.0, 104.5, 106.0, 107.0, 106.5, 108.0, 109.0, 108.5,
///     110.0, 111.0, 110.5, 112.0, 113.0, 112.5, 114.0, 115.0, 114.5, 116.0,
/// ];
///
/// let config = StochasticConfig::default(); // 14, 3, 3
/// let result = stochastic(&high, &low, &close, &config);
///
/// // First valid %K at index 15 (14 + 3 - 2 = 15)
/// assert!(result.k_line[14].is_nan());
/// assert!(!result.k_line[15].is_nan());
///
/// // First valid %D at index 17 (14 + 3 + 3 - 3 = 17)
/// assert!(result.d_line[16].is_nan());
/// assert!(!result.d_line[17].is_nan());
///
/// // Values should be in 0-100 range
/// for k in result.k_line.iter().filter(|v| !v.is_nan()) {
///     assert!(*k >= 0.0 && *k <= 100.0);
/// }
/// ```
///
/// # References
///
/// - George Lane developed the Stochastic Oscillator in the 1950s
/// - Standard parameters (14, 3, 3) work well for daily charts
/// - Often used with RSI for confirmation
#[inline]
pub fn stochastic(
    high: &[f64],
    low: &[f64],
    close: &[f64],
    config: &StochasticConfig,
) -> StochasticResult {
    use crate::indicators::trend::sma;

    let n = close.len();

    // Edge case: empty or mismatched lengths
    if n == 0 || high.len() != n || low.len() != n {
        return StochasticResult::default();
    }

    // Edge case: zero periods
    if config.k_period == 0 || config.k_smoothing == 0 || config.d_period == 0 {
        return StochasticResult {
            k_line: vec![f64::NAN; n],
            d_line: vec![f64::NAN; n],
        };
    }

    // Edge case: k_period larger than data
    if config.k_period > n {
        return StochasticResult {
            k_line: vec![f64::NAN; n],
            d_line: vec![f64::NAN; n],
        };
    }

    // Step 1: Calculate Raw %K
    // Raw %K = 100 * (Close - Lowest Low) / (Highest High - Lowest Low)
    let mut raw_k = vec![f64::NAN; n];
    let first_valid_raw_k = config.k_period - 1;

    for i in first_valid_raw_k..n {
        let start = i + 1 - config.k_period;

        // Find highest high and lowest low in the window
        let mut highest_high = f64::NEG_INFINITY;
        let mut lowest_low = f64::INFINITY;

        for j in start..=i {
            if high[j] > highest_high {
                highest_high = high[j];
            }
            if low[j] < lowest_low {
                lowest_low = low[j];
            }
        }

        let range = highest_high - lowest_low;
        if range > 0.0 {
            raw_k[i] = 100.0 * (close[i] - lowest_low) / range;
        } else {
            // When range is 0 (price unchanged), use neutral value
            raw_k[i] = 50.0;
        }
    }

    // Step 2: Smooth Raw %K with SMA to get %K (Slow Stochastic)
    // Extract valid raw_k values for SMA calculation
    let valid_raw_k: Vec<f64> = raw_k[first_valid_raw_k..].to_vec();
    let smoothed_k = sma(&valid_raw_k, config.k_smoothing);

    // Map smoothed_k back to full length
    let mut k_line = vec![f64::NAN; n];
    for (i, &val) in smoothed_k.iter().enumerate() {
        k_line[first_valid_raw_k + i] = val;
    }

    // Step 3: Calculate %D as SMA of %K
    // First valid %K is at index: first_valid_raw_k + (k_smoothing - 1)
    let first_valid_k = first_valid_raw_k + config.k_smoothing - 1;

    // If not enough data for %K, return with all NaN %D
    if first_valid_k >= n {
        return StochasticResult {
            k_line,
            d_line: vec![f64::NAN; n],
        };
    }

    // Extract valid %K values for %D calculation
    let valid_k_values: Vec<f64> = k_line[first_valid_k..].to_vec();
    let d_sma = sma(&valid_k_values, config.d_period);

    // Map %D back to full length
    let mut d_line = vec![f64::NAN; n];
    for (i, &val) in d_sma.iter().enumerate() {
        d_line[first_valid_k + i] = val;
    }

    StochasticResult { k_line, d_line }
}

/// Calculate Stochastic Oscillator with default configuration.
///
/// Uses standard slow stochastic parameters: k_period=14, k_smoothing=3, d_period=3.
///
/// # Arguments
/// * `high` - Slice of high prices
/// * `low` - Slice of low prices  
/// * `close` - Slice of closing prices
///
/// # Returns
/// StochasticResult with %K and %D lines
#[inline]
pub fn stochastic_default(high: &[f64], low: &[f64], close: &[f64]) -> StochasticResult {
    stochastic(high, low, close, &StochasticConfig::default())
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;

    #[test]
    fn test_rsi_config_default() {
        let config = RsiConfig::default();
        assert_eq!(config.period, 14);
    }

    #[test]
    fn test_macd_config_default() {
        let config = MacdConfig::default();
        assert_eq!(config.fast_period, 12);
        assert_eq!(config.slow_period, 26);
        assert_eq!(config.signal_period, 9);
    }

    #[test]
    fn test_stochastic_config_default() {
        let config = StochasticConfig::default();
        assert_eq!(config.k_period, 14);
        assert_eq!(config.k_smoothing, 3);
        assert_eq!(config.d_period, 3);
    }

    #[test]
    fn test_macd_result_default() {
        let result = MacdResult::default();
        assert!(result.macd_line.is_empty());
        assert!(result.signal_line.is_empty());
        assert!(result.histogram.is_empty());
    }

    #[test]
    fn test_rsi_basic_uptrend() {
        let prices: Vec<f64> = (0..20).map(|i| 100.0 + i as f64).collect();
        let rsi_values = rsi(&prices, 14);

        for i in 0..14 {
            assert!(rsi_values[i].is_nan(), "Index {} should be NaN", i);
        }

        for i in 14..prices.len() {
            assert!(
                (rsi_values[i] - 100.0).abs() < 1e-10,
                "RSI at index {} should be 100.0, got {}",
                i,
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_rsi_basic_downtrend() {
        let prices: Vec<f64> = (0..20).map(|i| 200.0 - i as f64).collect();
        let rsi_values = rsi(&prices, 14);

        for i in 0..14 {
            assert!(rsi_values[i].is_nan(), "Index {} should be NaN", i);
        }

        for i in 14..prices.len() {
            assert!(
                rsi_values[i].abs() < 1e-10,
                "RSI at index {} should be 0.0, got {}",
                i,
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_rsi_range_0_to_100() {
        let prices = vec![
            100.0, 102.0, 101.0, 103.0, 102.0, 104.0, 103.0, 105.0, 104.0, 106.0, 105.0, 107.0,
            106.0, 108.0, 107.0, 109.0, 108.0, 110.0, 109.0, 111.0,
        ];
        let rsi_values = rsi(&prices, 14);

        for i in 14..prices.len() {
            let value = rsi_values[i];
            assert!(!value.is_nan(), "RSI at index {} should not be NaN", i);
            assert!(
                (0.0..=100.0).contains(&value),
                "RSI at index {} should be in [0, 100], got {}",
                i,
                value
            );
        }
    }

    #[test]
    fn test_rsi_first_period_nan() {
        let prices: Vec<f64> = (0..20).map(|i| 100.0 + (i as f64).sin() * 5.0).collect();
        let rsi_values = rsi(&prices, 14);

        for i in 0..14 {
            assert!(
                rsi_values[i].is_nan(),
                "RSI at index {} should be NaN, got {}",
                i,
                rsi_values[i]
            );
        }

        assert!(
            !rsi_values[14].is_nan(),
            "RSI at index 14 should be valid, got NaN"
        );
    }

    #[test]
    fn test_rsi_empty_prices() {
        let prices: Vec<f64> = vec![];
        let rsi_values = rsi(&prices, 14);
        assert!(rsi_values.is_empty());
    }

    #[test]
    fn test_rsi_insufficient_data() {
        let prices = vec![100.0, 101.0, 102.0, 103.0, 104.0];
        let rsi_values = rsi(&prices, 14);

        assert_eq!(rsi_values.len(), 5);
        assert!(
            rsi_values.iter().all(|v| v.is_nan()),
            "All values should be NaN with insufficient data"
        );
    }

    #[test]
    fn test_rsi_minimum_data() {
        let prices: Vec<f64> = (0..15).map(|i| 100.0 + i as f64).collect();
        let rsi_values = rsi(&prices, 14);

        assert_eq!(rsi_values.len(), 15);

        for i in 0..14 {
            assert!(rsi_values[i].is_nan());
        }

        assert!(!rsi_values[14].is_nan());
        assert!((rsi_values[14] - 100.0).abs() < 1e-10);
    }

    #[test]
    fn test_rsi_period_zero() {
        let prices = vec![100.0, 101.0, 102.0];
        let rsi_values = rsi(&prices, 0);

        assert_eq!(rsi_values.len(), 3);
        assert!(rsi_values.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_rsi_single_price() {
        let prices = vec![100.0];
        let rsi_values = rsi(&prices, 14);

        assert_eq!(rsi_values.len(), 1);
        assert!(rsi_values[0].is_nan());
    }

    #[test]
    fn test_rsi_constant_prices() {
        let prices = vec![100.0; 20];
        let rsi_values = rsi(&prices, 14);

        for i in 14..prices.len() {
            assert!(
                (rsi_values[i] - 100.0).abs() < 1e-10,
                "Flat prices: RSI at {} should be 100, got {}",
                i,
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_rsi_known_values_from_wilder() {
        let prices = vec![
            44.0, 44.34, 44.09, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03,
            45.61, 46.28, 46.28, 46.00, 46.03, 46.41, 46.22, 45.64,
        ];

        let rsi_values = rsi(&prices, 14);

        for i in 0..14 {
            assert!(rsi_values[i].is_nan());
        }

        for i in 14..prices.len() {
            assert!(!rsi_values[i].is_nan(), "RSI at {} should not be NaN", i);
            assert!(
                rsi_values[i] >= 0.0 && rsi_values[i] <= 100.0,
                "RSI at {} should be in [0, 100], got {}",
                i,
                rsi_values[i]
            );
        }

        let expected_first_rsi = 72.99;
        let actual = rsi_values[14];
        assert!(
            (actual - expected_first_rsi).abs() < 0.5,
            "First RSI should be ~{}, got {}",
            expected_first_rsi,
            actual
        );
    }

    #[test]
    fn test_rsi_overbought_condition() {
        let mut prices = vec![100.0];
        for _ in 0..20 {
            prices.push(prices.last().unwrap() + 2.0);
        }
        let rsi_values = rsi(&prices, 14);

        for i in 14..prices.len() {
            assert!(
                rsi_values[i] > 70.0,
                "Strong uptrend should be overbought (>70), got {}",
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_rsi_oversold_condition() {
        let mut prices = vec![200.0];
        for _ in 0..20 {
            prices.push(prices.last().unwrap() - 2.0);
        }
        let rsi_values = rsi(&prices, 14);

        for i in 14..prices.len() {
            assert!(
                rsi_values[i] < 30.0,
                "Strong downtrend should be oversold (<30), got {}",
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_rsi_wilder_smoothing() {
        let prices = vec![
            44.0, 44.5, 44.0, 43.5, 44.5, 44.0, 44.5, 45.0, 45.5, 46.0, 46.5, 47.0, 47.5, 48.0,
            47.5, 48.5,
        ];
        let rsi_values = rsi(&prices, 14);

        assert!(!rsi_values[14].is_nan(), "Index 14 should be valid");
        assert!(!rsi_values[15].is_nan(), "Index 15 should be valid");

        assert!(rsi_values[14] >= 0.0 && rsi_values[14] <= 100.0);
        assert!(rsi_values[15] >= 0.0 && rsi_values[15] <= 100.0);
    }

    #[test]
    fn test_rsi_period_7() {
        let prices: Vec<f64> = (0..20)
            .map(|i| 100.0 + (i as f64 * 0.5).sin() * 10.0)
            .collect();
        let rsi_values = rsi(&prices, 7);

        for i in 0..7 {
            assert!(rsi_values[i].is_nan());
        }

        for i in 7..prices.len() {
            assert!(!rsi_values[i].is_nan());
            assert!(rsi_values[i] >= 0.0 && rsi_values[i] <= 100.0);
        }
    }

    #[test]
    fn test_rsi_period_21() {
        let prices: Vec<f64> = (0..30)
            .map(|i| 100.0 + (i as f64 * 0.3).sin() * 10.0)
            .collect();
        let rsi_values = rsi(&prices, 21);

        for i in 0..21 {
            assert!(rsi_values[i].is_nan());
        }

        for i in 21..prices.len() {
            assert!(!rsi_values[i].is_nan());
            assert!(rsi_values[i] >= 0.0 && rsi_values[i] <= 100.0);
        }
    }

    #[test]
    fn test_rsi_period_2() {
        let prices = vec![100.0, 102.0, 101.0, 103.0, 102.0];
        let rsi_values = rsi(&prices, 2);

        assert!(rsi_values[0].is_nan());
        assert!(rsi_values[1].is_nan());

        for i in 2..5 {
            assert!(!rsi_values[i].is_nan());
            assert!(rsi_values[i] >= 0.0 && rsi_values[i] <= 100.0);
        }
    }

    #[test]
    fn test_rsi_output_length() {
        for len in 1..30 {
            let prices: Vec<f64> = (0..len).map(|i| 100.0 + i as f64).collect();
            let rsi_values = rsi(&prices, 14);
            assert_eq!(
                rsi_values.len(),
                len,
                "Output length should match input length for {} prices",
                len
            );
        }
    }

    #[test]
    fn test_rsi_korean_stock_scenario() {
        let prices = vec![
            150000.0, 152000.0, 151000.0, 154000.0, 156000.0, 155000.0, 158000.0, 160000.0,
            159000.0, 162000.0, 161000.0, 163000.0, 165000.0, 164000.0, 166000.0,
        ];

        let rsi_values = rsi(&prices, 14);

        assert_eq!(rsi_values.len(), 15);

        let first_rsi = rsi_values[14];
        assert!(!first_rsi.is_nan());
        assert!((0.0..=100.0).contains(&first_rsi));

        assert!(
            first_rsi > 50.0,
            "Bullish trend should have RSI > 50, got {}",
            first_rsi
        );
    }

    #[test]
    fn test_rsi_volatile_stock() {
        let prices = vec![
            10000.0, 11000.0, 9500.0, 10500.0, 9000.0, 10000.0, 8500.0, 9500.0, 8000.0, 9000.0,
            8500.0, 9500.0, 9000.0, 10000.0, 9500.0, 10500.0, 10000.0, 11000.0, 10500.0, 11500.0,
        ];

        let rsi_values = rsi(&prices, 14);

        for i in 14..prices.len() {
            assert!(
                rsi_values[i] >= 0.0 && rsi_values[i] <= 100.0,
                "Volatile stock RSI at {} should be in [0, 100], got {}",
                i,
                rsi_values[i]
            );
        }
    }

    #[test]
    fn test_macd_empty_prices() {
        let result = macd(&[], 12, 26, 9);
        assert!(result.macd_line.is_empty());
        assert!(result.signal_line.is_empty());
        assert!(result.histogram.is_empty());
    }

    #[test]
    fn test_macd_zero_periods() {
        let prices = vec![100.0, 101.0, 102.0];

        let result1 = macd(&prices, 0, 26, 9);
        assert!(result1.macd_line.iter().all(|v| v.is_nan()));

        let result2 = macd(&prices, 12, 0, 9);
        assert!(result2.macd_line.iter().all(|v| v.is_nan()));

        let result3 = macd(&prices, 12, 26, 0);
        assert!(result3.signal_line.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_macd_output_length() {
        let prices: Vec<f64> = (0..50).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 12, 26, 9);

        assert_eq!(result.macd_line.len(), 50);
        assert_eq!(result.signal_line.len(), 50);
        assert_eq!(result.histogram.len(), 50);
    }

    #[test]
    fn test_macd_first_valid_macd_line() {
        let prices: Vec<f64> = (0..30).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 12, 26, 9);

        for i in 0..25 {
            assert!(result.macd_line[i].is_nan(), "Index {} should be NaN", i);
        }

        assert!(!result.macd_line[25].is_nan(), "Index 25 should be valid");
    }

    #[test]
    fn test_macd_line_positive_uptrend() {
        let prices: Vec<f64> = (0..50).map(|i| 100.0 + i as f64 * 2.0).collect();
        let result = macd(&prices, 12, 26, 9);

        for i in 25..50 {
            if !result.macd_line[i].is_nan() {
                assert!(
                    result.macd_line[i] > 0.0,
                    "Uptrend MACD should be positive at {}, got {}",
                    i,
                    result.macd_line[i]
                );
            }
        }
    }

    #[test]
    fn test_macd_line_negative_downtrend() {
        let prices: Vec<f64> = (0..50).map(|i| 200.0 - i as f64 * 2.0).collect();
        let result = macd(&prices, 12, 26, 9);

        for i in 25..50 {
            if !result.macd_line[i].is_nan() {
                assert!(
                    result.macd_line[i] < 0.0,
                    "Downtrend MACD should be negative at {}, got {}",
                    i,
                    result.macd_line[i]
                );
            }
        }
    }

    #[test]
    fn test_macd_constant_prices() {
        let prices = vec![100.0; 50];
        let result = macd(&prices, 12, 26, 9);

        for i in 25..50 {
            if !result.macd_line[i].is_nan() {
                assert!(
                    result.macd_line[i].abs() < 1e-10,
                    "Constant prices: MACD at {} should be ~0, got {}",
                    i,
                    result.macd_line[i]
                );
            }
        }
    }

    #[test]
    fn test_macd_histogram_calculation() {
        let prices: Vec<f64> = (0..50)
            .map(|i| 100.0 + (i as f64 * 0.5).sin() * 10.0)
            .collect();
        let result = macd(&prices, 12, 26, 9);

        for i in 0..50 {
            if !result.macd_line[i].is_nan() && !result.signal_line[i].is_nan() {
                let expected = result.macd_line[i] - result.signal_line[i];
                assert!(
                    (result.histogram[i] - expected).abs() < 1e-10,
                    "Histogram at {} should be MACD - Signal",
                    i
                );
            }
        }
    }

    #[test]
    fn test_macd_with_config_default() {
        let prices: Vec<f64> = (0..50).map(|i| 100.0 + i as f64).collect();
        let config = MacdConfig::default();
        let result = macd_with_config(&prices, &config);

        let direct_result = macd(&prices, 12, 26, 9);

        for i in 0..50 {
            if result.macd_line[i].is_nan() {
                assert!(direct_result.macd_line[i].is_nan());
            } else {
                assert!((result.macd_line[i] - direct_result.macd_line[i]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_macd_with_config_custom() {
        let prices: Vec<f64> = (0..30).map(|i| 100.0 + i as f64).collect();
        let config = MacdConfig::new(8, 17, 5);
        let result = macd_with_config(&prices, &config);

        let direct_result = macd(&prices, 8, 17, 5);

        assert_eq!(result.macd_line.len(), direct_result.macd_line.len());
    }

    #[test]
    fn test_macd_signal_line_lagging() {
        let prices: Vec<f64> = (0..50).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 12, 26, 9);

        let first_valid_macd = result.macd_line.iter().position(|v| !v.is_nan());
        let first_valid_signal = result.signal_line.iter().position(|v| !v.is_nan());

        if let (Some(macd_idx), Some(signal_idx)) = (first_valid_macd, first_valid_signal) {
            assert!(
                signal_idx >= macd_idx,
                "Signal line should become valid at or after MACD line"
            );
        }
    }

    #[test]
    fn test_macd_korean_stock_prices() {
        let prices = vec![
            52000.0, 52500.0, 51800.0, 53000.0, 52700.0, 53200.0, 54000.0, 53500.0, 54200.0,
            55000.0, 54500.0, 55500.0, 56000.0, 55200.0, 56500.0, 57000.0, 56200.0, 57500.0,
            58000.0, 57200.0, 58500.0, 59000.0, 58200.0, 59500.0, 60000.0, 59200.0, 60500.0,
            61000.0, 60200.0, 61500.0, 62000.0, 61200.0, 62500.0, 63000.0, 62200.0, 63500.0,
        ];

        let result = macd(&prices, 12, 26, 9);

        assert_eq!(result.macd_line.len(), prices.len());

        let valid_count = result.macd_line.iter().filter(|v| !v.is_nan()).count();
        assert!(valid_count > 0, "Should have valid MACD values");

        for &v in result.macd_line.iter().filter(|v| !v.is_nan()) {
            assert!(
                v > -10000.0 && v < 10000.0,
                "MACD values should be reasonable"
            );
        }
    }

    #[test]
    fn test_macd_insufficient_data() {
        let prices: Vec<f64> = (0..20).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 12, 26, 9);

        assert_eq!(result.macd_line.len(), 20);
        assert!(
            result.macd_line.iter().all(|v| v.is_nan()),
            "With only 20 prices and slow=26, all MACD values should be NaN"
        );
    }

    #[test]
    fn test_macd_short_fast_period() {
        let prices: Vec<f64> = (0..15).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 3, 5, 2);

        assert!(
            !result.macd_line[4].is_nan(),
            "First valid MACD should be at index 4"
        );
    }

    #[test]
    fn test_macd_fast_equals_slow() {
        let prices: Vec<f64> = (0..30).map(|i| 100.0 + i as f64).collect();
        let result = macd(&prices, 12, 12, 9);

        for i in 11..30 {
            if !result.macd_line[i].is_nan() {
                assert!(
                    result.macd_line[i].abs() < 1e-10,
                    "When fast=slow, MACD should be ~0"
                );
            }
        }
    }

    #[test]
    fn test_macd_single_price() {
        let prices = vec![100.0];
        let result = macd(&prices, 12, 26, 9);

        assert_eq!(result.macd_line.len(), 1);
        assert!(result.macd_line[0].is_nan());
    }

    #[test]
    fn test_stochastic_empty_input() {
        let result = stochastic(&[], &[], &[], &StochasticConfig::default());
        assert!(result.k_line.is_empty());
        assert!(result.d_line.is_empty());
    }

    #[test]
    fn test_stochastic_mismatched_lengths() {
        let high = vec![110.0, 111.0, 112.0];
        let low = vec![100.0, 101.0];
        let close = vec![105.0, 106.0, 107.0];

        let result = stochastic(&high, &low, &close, &StochasticConfig::default());
        assert!(result.k_line.is_empty());
        assert!(result.d_line.is_empty());
    }

    #[test]
    fn test_stochastic_zero_periods() {
        let high = vec![110.0; 20];
        let low = vec![100.0; 20];
        let close = vec![105.0; 20];

        let config1 = StochasticConfig::new(0, 3, 3);
        let result1 = stochastic(&high, &low, &close, &config1);
        assert!(result1.k_line.iter().all(|v| v.is_nan()));

        let config2 = StochasticConfig::new(14, 0, 3);
        let result2 = stochastic(&high, &low, &close, &config2);
        assert!(result2.k_line.iter().all(|v| v.is_nan()));

        let config3 = StochasticConfig::new(14, 3, 0);
        let result3 = stochastic(&high, &low, &close, &config3);
        assert!(result3.d_line.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_stochastic_output_length() {
        let n = 30;
        let high: Vec<f64> = (0..n).map(|i| 110.0 + i as f64).collect();
        let low: Vec<f64> = (0..n).map(|i| 100.0 + i as f64).collect();
        let close: Vec<f64> = (0..n).map(|i| 105.0 + i as f64).collect();

        let result = stochastic(&high, &low, &close, &StochasticConfig::default());

        assert_eq!(result.k_line.len(), n);
        assert_eq!(result.d_line.len(), n);
    }

    #[test]
    fn test_stochastic_first_valid_k() {
        let n = 25;
        let high: Vec<f64> = (0..n).map(|i| 110.0 + i as f64).collect();
        let low: Vec<f64> = (0..n).map(|i| 100.0 + i as f64).collect();
        let close: Vec<f64> = (0..n).map(|i| 105.0 + i as f64).collect();

        let config = StochasticConfig::default();
        let result = stochastic(&high, &low, &close, &config);

        let first_valid_k = config.k_period + config.k_smoothing - 2;
        for i in 0..first_valid_k {
            assert!(result.k_line[i].is_nan(), "K at index {} should be NaN", i);
        }
        assert!(
            !result.k_line[first_valid_k].is_nan(),
            "K at index {} should be valid",
            first_valid_k
        );
    }

    #[test]
    fn test_stochastic_first_valid_d() {
        let n = 25;
        let high: Vec<f64> = (0..n).map(|i| 110.0 + i as f64).collect();
        let low: Vec<f64> = (0..n).map(|i| 100.0 + i as f64).collect();
        let close: Vec<f64> = (0..n).map(|i| 105.0 + i as f64).collect();

        let config = StochasticConfig::default();
        let result = stochastic(&high, &low, &close, &config);

        let first_valid_d = config.k_period + config.k_smoothing + config.d_period - 3;
        for i in 0..first_valid_d {
            assert!(result.d_line[i].is_nan(), "D at index {} should be NaN", i);
        }
        assert!(
            !result.d_line[first_valid_d].is_nan(),
            "D at index {} should be valid",
            first_valid_d
        );
    }

    #[test]
    fn test_stochastic_range_0_to_100() {
        let high = vec![
            105.0, 106.0, 107.0, 106.5, 108.0, 109.0, 108.5, 110.0, 111.0, 110.5, 112.0, 113.0,
            112.5, 114.0, 115.0, 114.5, 116.0, 117.0, 116.5, 118.0,
        ];
        let low = vec![
            100.0, 101.0, 102.0, 101.5, 103.0, 104.0, 103.5, 105.0, 106.0, 105.5, 107.0, 108.0,
            107.5, 109.0, 110.0, 109.5, 111.0, 112.0, 111.5, 113.0,
        ];
        let close = vec![
            103.0, 104.0, 105.0, 104.5, 106.0, 107.0, 106.5, 108.0, 109.0, 108.5, 110.0, 111.0,
            110.5, 112.0, 113.0, 112.5, 114.0, 115.0, 114.5, 116.0,
        ];

        let config = StochasticConfig::default();
        let result = stochastic(&high, &low, &close, &config);

        for (i, &k) in result.k_line.iter().enumerate() {
            if !k.is_nan() {
                assert!(
                    (0.0..=100.0).contains(&k),
                    "%K at {} should be in [0, 100], got {}",
                    i,
                    k
                );
            }
        }

        for (i, &d) in result.d_line.iter().enumerate() {
            if !d.is_nan() {
                assert!(
                    (0.0..=100.0).contains(&d),
                    "%D at {} should be in [0, 100], got {}",
                    i,
                    d
                );
            }
        }
    }

    #[test]
    fn test_stochastic_close_at_high() {
        let n = 20;
        let high: Vec<f64> = vec![100.0; n];
        let low: Vec<f64> = vec![90.0; n];
        let close: Vec<f64> = vec![100.0; n];

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        for (i, &k) in result.k_line.iter().enumerate() {
            if !k.is_nan() {
                assert!(
                    (k - 100.0).abs() < 1e-10,
                    "Close at high: %K at {} should be 100, got {}",
                    i,
                    k
                );
            }
        }
    }

    #[test]
    fn test_stochastic_close_at_low() {
        let n = 20;
        let high: Vec<f64> = vec![100.0; n];
        let low: Vec<f64> = vec![90.0; n];
        let close: Vec<f64> = vec![90.0; n];

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        for (i, &k) in result.k_line.iter().enumerate() {
            if !k.is_nan() {
                assert!(
                    k.abs() < 1e-10,
                    "Close at low: %K at {} should be 0, got {}",
                    i,
                    k
                );
            }
        }
    }

    #[test]
    fn test_stochastic_close_at_midpoint() {
        let n = 20;
        let high: Vec<f64> = vec![100.0; n];
        let low: Vec<f64> = vec![80.0; n];
        let close: Vec<f64> = vec![90.0; n];

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        for (i, &k) in result.k_line.iter().enumerate() {
            if !k.is_nan() {
                assert!(
                    (k - 50.0).abs() < 1e-10,
                    "Close at midpoint: %K at {} should be 50, got {}",
                    i,
                    k
                );
            }
        }
    }

    #[test]
    fn test_stochastic_zero_range() {
        let n = 20;
        let high: Vec<f64> = vec![100.0; n];
        let low: Vec<f64> = vec![100.0; n];
        let close: Vec<f64> = vec![100.0; n];

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        for (i, &k) in result.k_line.iter().enumerate() {
            if !k.is_nan() {
                assert!(
                    (k - 50.0).abs() < 1e-10,
                    "Zero range: %K at {} should be 50, got {}",
                    i,
                    k
                );
            }
        }
    }

    #[test]
    fn test_stochastic_d_is_sma_of_k() {
        let high = vec![
            105.0, 106.0, 107.0, 108.0, 109.0, 110.0, 111.0, 112.0, 113.0, 114.0, 115.0, 116.0,
            117.0, 118.0, 119.0, 120.0, 121.0, 122.0, 123.0, 124.0,
        ];
        let low = vec![
            100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0, 110.0, 111.0,
            112.0, 113.0, 114.0, 115.0, 116.0, 117.0, 118.0, 119.0,
        ];
        let close = vec![
            102.0, 103.5, 104.0, 105.5, 106.0, 107.5, 108.0, 109.5, 110.0, 111.5, 112.0, 113.5,
            114.0, 115.5, 116.0, 117.5, 118.0, 119.5, 120.0, 121.5,
        ];

        let config = StochasticConfig::new(5, 2, 3);
        let result = stochastic(&high, &low, &close, &config);

        let first_valid_d = 5 + 2 + 3 - 3;

        for i in first_valid_d..20 {
            if !result.d_line[i].is_nan() {
                let k_sum: f64 = result.k_line[(i - 2)..=i].iter().sum();
                let expected_d = k_sum / 3.0;
                assert!(
                    (result.d_line[i] - expected_d).abs() < 1e-10,
                    "%D at {} should be SMA of %K. Expected {}, got {}",
                    i,
                    expected_d,
                    result.d_line[i]
                );
            }
        }
    }

    #[test]
    fn test_stochastic_config_fast() {
        let config = StochasticConfig::fast();
        assert_eq!(config.k_period, 14);
        assert_eq!(config.k_smoothing, 3);
        assert_eq!(config.d_period, 3);
    }

    #[test]
    fn test_stochastic_config_slow() {
        let config = StochasticConfig::slow();
        assert_eq!(config.k_period, 14);
        assert_eq!(config.k_smoothing, 3);
        assert_eq!(config.d_period, 3);
    }

    #[test]
    fn test_stochastic_insufficient_data() {
        let high = vec![110.0; 10];
        let low = vec![100.0; 10];
        let close = vec![105.0; 10];

        let config = StochasticConfig::default();
        let result = stochastic(&high, &low, &close, &config);

        assert_eq!(result.k_line.len(), 10);
        assert!(
            result.k_line.iter().all(|v| v.is_nan()),
            "With only 10 data points and k_period=14, all %K should be NaN"
        );
    }

    #[test]
    fn test_stochastic_k_period_larger_than_data() {
        let high = vec![110.0; 5];
        let low = vec![100.0; 5];
        let close = vec![105.0; 5];

        let config = StochasticConfig::new(10, 3, 3);
        let result = stochastic(&high, &low, &close, &config);

        assert_eq!(result.k_line.len(), 5);
        assert!(result.k_line.iter().all(|v| v.is_nan()));
        assert!(result.d_line.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_stochastic_short_periods() {
        let high = vec![110.0, 112.0, 108.0, 115.0, 113.0, 118.0, 116.0, 120.0];
        let low = vec![100.0, 102.0, 98.0, 105.0, 103.0, 108.0, 106.0, 110.0];
        let close = vec![105.0, 108.0, 102.0, 112.0, 108.0, 115.0, 112.0, 118.0];

        let config = StochasticConfig::new(3, 2, 2);
        let result = stochastic(&high, &low, &close, &config);

        let first_valid_k = 3 + 2 - 2;
        let first_valid_d = 3 + 2 + 2 - 3;

        assert!(!result.k_line[first_valid_k].is_nan());
        assert!(!result.d_line[first_valid_d].is_nan());

        for &k in result.k_line.iter().filter(|v| !v.is_nan()) {
            assert!((0.0..=100.0).contains(&k));
        }
    }

    #[test]
    fn test_stochastic_korean_stock_prices() {
        let high = vec![
            52500.0, 53000.0, 52500.0, 54000.0, 53500.0, 55000.0, 54500.0, 56000.0, 55500.0,
            57000.0, 56500.0, 58000.0, 57500.0, 59000.0, 58500.0, 60000.0, 59500.0, 61000.0,
            60500.0, 62000.0,
        ];
        let low = vec![
            51000.0, 51500.0, 51000.0, 52500.0, 52000.0, 53500.0, 53000.0, 54500.0, 54000.0,
            55500.0, 55000.0, 56500.0, 56000.0, 57500.0, 57000.0, 58500.0, 58000.0, 59500.0,
            59000.0, 60500.0,
        ];
        let close = vec![
            52000.0, 52500.0, 51500.0, 53500.0, 53000.0, 54500.0, 54000.0, 55500.0, 55000.0,
            56500.0, 56000.0, 57500.0, 57000.0, 58500.0, 58000.0, 59500.0, 59000.0, 60500.0,
            60000.0, 61500.0,
        ];

        let config = StochasticConfig::new(5, 3, 3);
        let result = stochastic(&high, &low, &close, &config);

        assert_eq!(result.k_line.len(), 20);

        let valid_k_count = result.k_line.iter().filter(|v| !v.is_nan()).count();
        assert!(valid_k_count > 0, "Should have valid %K values");

        let valid_d_count = result.d_line.iter().filter(|v| !v.is_nan()).count();
        assert!(valid_d_count > 0, "Should have valid %D values");

        for &k in result.k_line.iter().filter(|v| !v.is_nan()) {
            assert!((0.0..=100.0).contains(&k));
        }
    }

    #[test]
    fn test_stochastic_overbought_condition() {
        let mut high = Vec::new();
        let mut low = Vec::new();
        let mut close = Vec::new();

        for i in 0..20 {
            let base = 100.0 + i as f64 * 5.0;
            high.push(base + 5.0);
            low.push(base);
            close.push(base + 4.5);
        }

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        let last_k = result.k_line.last().unwrap();
        assert!(
            *last_k > 80.0,
            "Strong uptrend should be overbought (>80), got {}",
            last_k
        );
    }

    #[test]
    fn test_stochastic_oversold_condition() {
        let mut high = Vec::new();
        let mut low = Vec::new();
        let mut close = Vec::new();

        for i in 0..20 {
            let base = 200.0 - i as f64 * 5.0;
            high.push(base + 5.0);
            low.push(base);
            close.push(base + 0.5);
        }

        let config = StochasticConfig::new(5, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        let last_k = result.k_line.last().unwrap();
        assert!(
            *last_k < 20.0,
            "Strong downtrend should be oversold (<20), got {}",
            last_k
        );
    }

    #[test]
    fn test_stochastic_default_function() {
        let high = vec![110.0; 25];
        let low = vec![100.0; 25];
        let close = vec![105.0; 25];

        let result1 = stochastic_default(&high, &low, &close);
        let result2 = stochastic(&high, &low, &close, &StochasticConfig::default());

        assert_eq!(result1.k_line.len(), result2.k_line.len());
        assert_eq!(result1.d_line.len(), result2.d_line.len());

        for i in 0..25 {
            if result1.k_line[i].is_nan() {
                assert!(result2.k_line[i].is_nan());
            } else {
                assert!((result1.k_line[i] - result2.k_line[i]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_stochastic_single_data_point() {
        let high = vec![110.0];
        let low = vec![100.0];
        let close = vec![105.0];

        let config = StochasticConfig::new(1, 1, 1);
        let result = stochastic(&high, &low, &close, &config);

        assert_eq!(result.k_line.len(), 1);
        assert!(!result.k_line[0].is_nan());
        assert!((result.k_line[0] - 50.0).abs() < 1e-10);
    }

    #[test]
    fn test_stochastic_k_smoothing_1() {
        let high = vec![
            110.0, 112.0, 108.0, 115.0, 113.0, 118.0, 116.0, 120.0, 118.0, 122.0,
        ];
        let low = vec![
            100.0, 102.0, 98.0, 105.0, 103.0, 108.0, 106.0, 110.0, 108.0, 112.0,
        ];
        let close = vec![
            105.0, 108.0, 102.0, 112.0, 108.0, 115.0, 112.0, 118.0, 115.0, 120.0,
        ];

        let config = StochasticConfig::new(5, 1, 3);
        let result = stochastic(&high, &low, &close, &config);

        let first_valid = 5 - 1;
        assert!(
            !result.k_line[first_valid].is_nan(),
            "With k_smoothing=1, first valid %K should be at index {}",
            first_valid
        );
    }
}
