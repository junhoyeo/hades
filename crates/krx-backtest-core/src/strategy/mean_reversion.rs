//! Mean Reversion stock selection strategy (평균회귀 전략).
//!
//! This module provides mean reversion based stock selection methods that identify
//! stocks deviating significantly from their moving average, betting on reversion to the mean.
//!
//! # Strategy Overview
//!
//! Mean reversion is based on the statistical concept that asset prices tend to revert
//! to their historical average over time. Stocks with large negative Z-scores (most oversold)
//! are selected as candidates for potential rebound.
//!
//! # Algorithm
//!
//! 1. **Z-score calculation**: `Z = (Price - SMA) / StdDev`
//! 2. **Selection criteria**: Lower Z-score = more oversold = higher selection priority
//! 3. **Score**: Return negative Z-score so oversold stocks rank highest
//!
//! # Korean Market Context (한국 시장)
//!
//! | Z-score | Condition | Korean Term | Trading Signal |
//! |---------|-----------|-------------|----------------|
//! | Z < -2.0 | Extremely oversold | 극심한 과매도 | Strong buy signal |
//! | Z < -1.0 | Oversold | 과매도 | Buy signal |
//! | Z ≈ 0 | Near average | 평균 근처 | Neutral |
//! | Z > 1.0 | Overbought | 과매수 | Avoid/Sell signal |
//! | Z > 2.0 | Extremely overbought | 극심한 과매수 | Strong sell signal |
//!
//! # Usage
//!
//! ```rust,ignore
//! use krx_backtest_core::strategy::mean_reversion::{calculate_zscore, score_mean_reversion};
//! use krx_data::OHLCV;
//!
//! // Calculate Z-scores for a price series
//! let prices = vec![100.0, 102.0, 98.0, 97.0, 95.0, 94.0, 96.0];
//! let zscores = calculate_zscore(&prices, 5);
//!
//! // Score a stock for mean reversion selection
//! let bars: Vec<OHLCV> = /* ... */;
//! if let Some(score) = score_mean_reversion(&bars, 20) {
//!     // Higher score = more oversold = higher selection priority
//!     println!("Mean reversion score: {:.2}", score);
//! }
//! ```

use krx_data::OHLCV;

/// Default lookback period for mean reversion calculation (20 days).
pub const DEFAULT_MEAN_REVERSION_LOOKBACK: usize = 20;

/// Calculate Simple Moving Average (SMA) for a price series.
///
/// Returns a vector of SMA values where the first `period - 1` values are `f64::NAN`
/// due to insufficient data.
///
/// # Arguments
/// * `prices` - Slice of price data
/// * `period` - Number of periods for the moving average
///
/// # Returns
/// Vector of SMA values with the same length as input
fn calculate_sma(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() || period == 0 || period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let mut result = vec![f64::NAN; n];

    // Calculate first SMA value
    let mut window_sum: f64 = prices[..period].iter().sum();
    result[period - 1] = window_sum / period as f64;

    // Rolling calculation for subsequent values
    for i in period..n {
        window_sum += prices[i] - prices[i - period];
        result[i] = window_sum / period as f64;
    }

    result
}

/// Calculate rolling standard deviation for a price series.
///
/// Uses population standard deviation (divides by N, not N-1).
/// Returns a vector where the first `period - 1` values are `f64::NAN`
/// due to insufficient data.
///
/// # Arguments
/// * `prices` - Slice of price data
/// * `period` - Number of periods for the standard deviation
///
/// # Returns
/// Vector of standard deviation values with the same length as input
fn calculate_rolling_std(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() || period == 0 || period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let n = prices.len();
    let mut result = vec![f64::NAN; n];

    for i in (period - 1)..n {
        let start = i + 1 - period;
        let window = &prices[start..=i];

        // Calculate mean
        let sum: f64 = window.iter().sum();
        let mean = sum / period as f64;

        // Calculate variance (population variance, divide by N)
        let variance: f64 = window.iter().map(|&p| (p - mean).powi(2)).sum::<f64>() / period as f64;

        result[i] = variance.sqrt();
    }

    result
}

/// Calculate Z-score for a price series (평균회귀 Z-점수).
///
/// Z-score measures how many standard deviations a value is from its moving average:
/// `Z = (Price - SMA) / StdDev`
///
/// # Arguments
/// * `prices` - Slice of price data
/// * `period` - Lookback period for SMA and standard deviation (default: 20)
///
/// # Returns
/// Vector of Z-scores with the same length as input.
/// - First `period - 1` values are `f64::NAN` (insufficient data)
/// - Returns `f64::NAN` when standard deviation is 0
/// - Negative Z-score indicates price below average (oversold)
/// - Positive Z-score indicates price above average (overbought)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::strategy::mean_reversion::calculate_zscore;
///
/// let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0];
/// let zscores = calculate_zscore(&prices, 5);
///
/// // First 4 values are NaN (insufficient data for period=5)
/// assert!(zscores[0].is_nan());
/// assert!(zscores[3].is_nan());
/// // From index 4 onwards, valid Z-scores
/// assert!(!zscores[4].is_nan());
/// ```
pub fn calculate_zscore(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() {
        return Vec::new();
    }

    if period == 0 || period > prices.len() {
        return vec![f64::NAN; prices.len()];
    }

    let sma = calculate_sma(prices, period);
    let std = calculate_rolling_std(prices, period);

    prices
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            if sma[i].is_nan() || std[i].is_nan() || std[i] == 0.0 {
                f64::NAN
            } else {
                (p - sma[i]) / std[i]
            }
        })
        .collect()
}

/// Score a stock for mean reversion selection (평균회귀 점수).
///
/// Returns the negative of the last Z-score, so stocks that are most oversold
/// (largest negative Z-score) get the highest selection score.
///
/// # Arguments
/// * `bars` - Slice of OHLCV price bars
/// * `lookback` - Lookback period for Z-score calculation (default: 20)
///
/// # Returns
/// * `Some(score)` - Negative Z-score (higher = more oversold = higher priority)
/// * `None` - Insufficient data or invalid calculation
///
/// # Algorithm
///
/// 1. Extract closing prices from OHLCV bars
/// 2. Calculate Z-scores over the lookback period
/// 3. Return negative of the last Z-score
///
/// # Examples
///
/// ```
/// use krx_backtest_core::strategy::mean_reversion::score_mean_reversion;
/// use krx_data::OHLCV;
///
/// let bars = vec![
///     OHLCV::new(20250101, 100, 105, 95, 100, 1000),
///     OHLCV::new(20250102, 100, 105, 95, 102, 1000),
///     OHLCV::new(20250103, 102, 107, 97, 98, 1000),
///     OHLCV::new(20250104, 98, 103, 93, 95, 1000),
///     OHLCV::new(20250105, 95, 100, 90, 92, 1000),
/// ];
///
/// if let Some(score) = score_mean_reversion(&bars, 5) {
///     // Oversold stock (price declining) should have positive score
///     println!("Mean reversion score: {:.2}", score);
/// }
/// ```
pub fn score_mean_reversion(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.is_empty() || lookback == 0 {
        return None;
    }

    if bars.len() < lookback {
        return None;
    }

    // Extract closing prices as f64
    let closes: Vec<f64> = bars.iter().map(|b| b.close as f64).collect();

    // Calculate Z-scores
    let zscores = calculate_zscore(&closes, lookback);

    // Get the last Z-score
    let last_z = zscores.last()?;

    // Return None if last Z-score is NaN
    if last_z.is_nan() {
        return None;
    }

    // Return negative Z-score so oversold stocks rank highest
    // Lower Z-score (more oversold) -> Higher score -> Higher selection priority
    Some(-last_z)
}

/// Score a stock for mean reversion using default lookback period (20 days).
///
/// Convenience function that uses [`DEFAULT_MEAN_REVERSION_LOOKBACK`] (20 days).
///
/// # Arguments
/// * `bars` - Slice of OHLCV price bars
///
/// # Returns
/// * `Some(score)` - Negative Z-score (higher = more oversold)
/// * `None` - Insufficient data
#[inline]
pub fn score_mean_reversion_default(bars: &[OHLCV]) -> Option<f64> {
    score_mean_reversion(bars, DEFAULT_MEAN_REVERSION_LOOKBACK)
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;

    // =========================================================================
    // calculate_sma tests
    // =========================================================================

    #[test]
    fn test_calculate_sma_basic() {
        let prices = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let sma = calculate_sma(&prices, 3);

        assert_eq!(sma.len(), 5);
        assert!(sma[0].is_nan());
        assert!(sma[1].is_nan());
        assert!((sma[2] - 20.0).abs() < 1e-10); // (10+20+30)/3
        assert!((sma[3] - 30.0).abs() < 1e-10); // (20+30+40)/3
        assert!((sma[4] - 40.0).abs() < 1e-10); // (30+40+50)/3
    }

    #[test]
    fn test_calculate_sma_empty() {
        let prices: Vec<f64> = vec![];
        let sma = calculate_sma(&prices, 3);
        assert!(sma.is_empty());
    }

    #[test]
    fn test_calculate_sma_period_zero() {
        let prices = vec![100.0, 101.0, 102.0];
        let sma = calculate_sma(&prices, 0);
        assert!(sma.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_calculate_sma_period_larger_than_data() {
        let prices = vec![100.0, 101.0];
        let sma = calculate_sma(&prices, 5);
        assert!(sma.iter().all(|v| v.is_nan()));
    }

    // =========================================================================
    // calculate_rolling_std tests
    // =========================================================================

    #[test]
    fn test_calculate_rolling_std_basic() {
        let prices = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let std = calculate_rolling_std(&prices, 3);

        assert_eq!(std.len(), 5);
        assert!(std[0].is_nan());
        assert!(std[1].is_nan());
        // For [10, 20, 30]: mean=20, variance=((10-20)^2 + (20-20)^2 + (30-20)^2)/3 = 200/3
        // std = sqrt(200/3) ≈ 8.165
        assert!((std[2] - 8.16496580927726).abs() < 1e-5);
    }

    #[test]
    fn test_calculate_rolling_std_constant() {
        let prices = vec![50.0, 50.0, 50.0, 50.0, 50.0];
        let std = calculate_rolling_std(&prices, 3);

        for i in 2..5 {
            assert!((std[i] - 0.0).abs() < 1e-10);
        }
    }

    #[test]
    fn test_calculate_rolling_std_empty() {
        let prices: Vec<f64> = vec![];
        let std = calculate_rolling_std(&prices, 3);
        assert!(std.is_empty());
    }

    // =========================================================================
    // calculate_zscore tests
    // =========================================================================

    #[test]
    fn test_calculate_zscore_basic() {
        // Create a series where the last value is below the mean
        let prices = vec![100.0, 102.0, 101.0, 103.0, 95.0];
        let zscores = calculate_zscore(&prices, 5);

        assert_eq!(zscores.len(), 5);
        // First 4 values should be NaN
        for i in 0..4 {
            assert!(zscores[i].is_nan(), "Index {} should be NaN", i);
        }
        // Last value should be valid and negative (price below mean)
        assert!(!zscores[4].is_nan());
        assert!(
            zscores[4] < 0.0,
            "Z-score should be negative for price below mean"
        );
    }

    #[test]
    fn test_calculate_zscore_above_mean() {
        // Create a series where the last value is above the mean
        let prices = vec![100.0, 98.0, 99.0, 97.0, 110.0];
        let zscores = calculate_zscore(&prices, 5);

        assert!(!zscores[4].is_nan());
        assert!(
            zscores[4] > 0.0,
            "Z-score should be positive for price above mean"
        );
    }

    #[test]
    fn test_calculate_zscore_at_mean() {
        // Create a series where the last value equals the mean
        let prices = vec![100.0, 102.0, 98.0, 104.0, 101.0];
        let zscores = calculate_zscore(&prices, 5);

        // Mean of [100, 102, 98, 104, 101] = 505/5 = 101
        // Last price = 101 = mean, so Z-score should be 0
        assert!(!zscores[4].is_nan());
        assert!((zscores[4] - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_zscore_constant_prices() {
        // All same prices -> std dev = 0 -> NaN
        let prices = vec![100.0, 100.0, 100.0, 100.0, 100.0];
        let zscores = calculate_zscore(&prices, 5);

        // When std dev is 0, Z-score should be NaN
        assert!(zscores[4].is_nan());
    }

    #[test]
    fn test_calculate_zscore_empty() {
        let prices: Vec<f64> = vec![];
        let zscores = calculate_zscore(&prices, 5);
        assert!(zscores.is_empty());
    }

    #[test]
    fn test_calculate_zscore_period_zero() {
        let prices = vec![100.0, 101.0, 102.0];
        let zscores = calculate_zscore(&prices, 0);
        assert!(zscores.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_calculate_zscore_period_larger_than_data() {
        let prices = vec![100.0, 101.0];
        let zscores = calculate_zscore(&prices, 5);
        assert!(zscores.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn test_calculate_zscore_rolling() {
        let prices = vec![100.0, 102.0, 104.0, 103.0, 105.0, 104.0, 106.0];
        let zscores = calculate_zscore(&prices, 5);

        // First 4 should be NaN
        for i in 0..4 {
            assert!(zscores[i].is_nan());
        }

        // From index 4 onwards, should have valid Z-scores
        for i in 4..7 {
            assert!(!zscores[i].is_nan());
        }
    }

    // =========================================================================
    // score_mean_reversion tests
    // =========================================================================

    #[test]
    fn test_score_mean_reversion_oversold() {
        // Create a declining price series (oversold condition)
        let bars = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 102, 1000),
            OHLCV::new(20250103, 102, 107, 97, 98, 1000),
            OHLCV::new(20250104, 98, 103, 93, 95, 1000),
            OHLCV::new(20250105, 95, 100, 88, 85, 1000),
        ];

        let score = score_mean_reversion(&bars, 5);
        assert!(score.is_some());

        // Price dropped to 85, well below average of ~96
        // Z-score should be negative, so score (negative Z) should be positive
        let s = score.unwrap();
        assert!(
            s > 0.0,
            "Oversold stock should have positive score, got {}",
            s
        );
    }

    #[test]
    fn test_score_mean_reversion_overbought() {
        // Create a rising price series (overbought condition)
        let bars = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 98, 1000),
            OHLCV::new(20250103, 98, 103, 93, 102, 1000),
            OHLCV::new(20250104, 102, 107, 97, 105, 1000),
            OHLCV::new(20250105, 105, 120, 100, 115, 1000),
        ];

        let score = score_mean_reversion(&bars, 5);
        assert!(score.is_some());

        // Price rose to 115, well above average
        // Z-score should be positive, so score (negative Z) should be negative
        let s = score.unwrap();
        assert!(
            s < 0.0,
            "Overbought stock should have negative score, got {}",
            s
        );
    }

    #[test]
    fn test_score_mean_reversion_empty() {
        let bars: Vec<OHLCV> = vec![];
        let score = score_mean_reversion(&bars, 5);
        assert!(score.is_none());
    }

    #[test]
    fn test_score_mean_reversion_insufficient_data() {
        let bars = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 102, 1000),
        ];

        // Need 5 bars but only have 2
        let score = score_mean_reversion(&bars, 5);
        assert!(score.is_none());
    }

    #[test]
    fn test_score_mean_reversion_lookback_zero() {
        let bars = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 102, 1000),
        ];

        let score = score_mean_reversion(&bars, 0);
        assert!(score.is_none());
    }

    #[test]
    fn test_score_mean_reversion_constant_prices() {
        // All same close prices -> std dev = 0 -> should return None
        let bars = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 100, 1000),
            OHLCV::new(20250103, 100, 105, 95, 100, 1000),
            OHLCV::new(20250104, 100, 105, 95, 100, 1000),
            OHLCV::new(20250105, 100, 105, 95, 100, 1000),
        ];

        let score = score_mean_reversion(&bars, 5);
        assert!(
            score.is_none(),
            "Constant prices should return None due to zero std dev"
        );
    }

    #[test]
    fn test_score_mean_reversion_default() {
        // Create 25 bars (more than default lookback of 20)
        let mut bars = Vec::new();
        for i in 0..25 {
            let close = 100 + (i % 10) as i64; // Varying prices
            bars.push(OHLCV::new(20250101 + i, 100, 110, 90, close, 1000));
        }

        let score = score_mean_reversion_default(&bars);
        assert!(score.is_some());
    }

    #[test]
    fn test_score_mean_reversion_ranking() {
        // Test that more oversold stocks get higher scores

        // Stock A: price dropped significantly (very oversold)
        let bars_a = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 102, 1000),
            OHLCV::new(20250103, 102, 107, 97, 101, 1000),
            OHLCV::new(20250104, 101, 106, 96, 100, 1000),
            OHLCV::new(20250105, 100, 105, 70, 75, 1000), // Big drop
        ];

        // Stock B: price dropped moderately (slightly oversold)
        let bars_b = vec![
            OHLCV::new(20250101, 100, 105, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 95, 102, 1000),
            OHLCV::new(20250103, 102, 107, 97, 101, 1000),
            OHLCV::new(20250104, 101, 106, 96, 100, 1000),
            OHLCV::new(20250105, 100, 105, 90, 95, 1000), // Small drop
        ];

        let score_a = score_mean_reversion(&bars_a, 5).unwrap();
        let score_b = score_mean_reversion(&bars_b, 5).unwrap();

        // Stock A (more oversold) should have higher score than Stock B
        assert!(
            score_a > score_b,
            "More oversold stock A ({}) should have higher score than B ({})",
            score_a,
            score_b
        );
    }

    #[test]
    fn test_score_mean_reversion_korean_stock_prices() {
        // Test with realistic Korean stock prices (KRW)
        let bars = vec![
            OHLCV::new(20250101, 52000, 53000, 51000, 52500, 1_000_000),
            OHLCV::new(20250102, 52500, 54000, 52000, 53500, 1_200_000),
            OHLCV::new(20250103, 53500, 54500, 52500, 53000, 1_100_000),
            OHLCV::new(20250104, 53000, 53500, 51500, 52000, 900_000),
            OHLCV::new(20250105, 52000, 52500, 49000, 49500, 1_500_000), // Sharp drop
        ];

        let score = score_mean_reversion(&bars, 5);
        assert!(score.is_some());

        // Price dropped from ~53000 average to 49500 -> oversold -> positive score
        let s = score.unwrap();
        assert!(s > 0.0, "Oversold Korean stock should have positive score");
    }

    #[test]
    fn test_zscore_output_length() {
        for len in 1..20 {
            let prices: Vec<f64> = (0..len).map(|i| 100.0 + i as f64).collect();
            let zscores = calculate_zscore(&prices, 5.min(len));
            assert_eq!(
                zscores.len(),
                len,
                "Output length should match input length for {} prices",
                len
            );
        }
    }
}
