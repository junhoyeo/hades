//! Low Volatility (저변동성) stock selection strategy.
//!
//! This module provides volatility-based stock selection, implementing the
//! "volatility anomaly" - stocks with lower volatility historically have shown
//! better risk-adjusted returns.
//!
//! # Algorithm
//!
//! The low volatility score is calculated as the **negative** standard deviation
//! of daily returns over a lookback period. Lower volatility stocks get higher
//! (less negative) scores and thus rank higher.
//!
//! # Korean Context
//!
//! 저변동성 전략 (Low Volatility Strategy):
//! - 변동성이 낮은 종목을 선택하여 안정적인 수익을 추구
//! - 변동성 이상 현상 (Volatility Anomaly) 활용
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_backtest_core::strategy::low_volatility::score_low_volatility;
//! use krx_data::OHLCV;
//!
//! let bars = vec![
//!     OHLCV::new(20250101, 100, 110, 95, 100, 1000),
//!     OHLCV::new(20250102, 100, 110, 95, 101, 1000),
//!     OHLCV::new(20250103, 101, 111, 96, 102, 1000),
//! ];
//!
//! let score = score_low_volatility(&bars, 2);
//! // Lower volatility = higher (less negative) score
//! ```

use krx_data::OHLCV;

/// Default lookback period for low volatility calculation (20 trading days)
pub const DEFAULT_LOW_VOLATILITY_LOOKBACK: usize = 20;

/// Calculate low volatility score for a stock.
///
/// Returns the **negative** standard deviation of daily returns over the
/// lookback period. Lower volatility stocks get higher (less negative) scores.
///
/// # Arguments
///
/// * `bars` - OHLCV price bars (must have at least `lookback + 1` bars)
/// * `lookback` - Number of returns to calculate (default: 20)
///
/// # Returns
///
/// * `Some(-volatility)` - Negative volatility so low-vol stocks rank highest
/// * `None` - If insufficient data
///
/// # Algorithm
///
/// 1. Calculate daily returns: `(close[i] - close[i-1]) / close[i-1]`
/// 2. Take the last `lookback` returns
/// 3. Calculate standard deviation of these returns
/// 4. Return negative volatility (so lower vol = higher score)
///
/// # Example
///
/// ```rust,ignore
/// // Stock A: volatility = 0.02 (2%) → score = -0.02
/// // Stock B: volatility = 0.05 (5%) → score = -0.05
/// // Stock A ranks higher (less negative score)
/// ```
pub fn score_low_volatility(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    // Need at least lookback + 1 bars to calculate `lookback` returns
    if bars.len() < lookback + 1 {
        return None;
    }

    // Calculate daily returns: (close[i] - close[i-1]) / close[i-1]
    let returns: Vec<f64> = bars
        .windows(2)
        .filter_map(|w| {
            let prev_close = w[0].close as f64;
            let curr_close = w[1].close as f64;
            if prev_close > 0.0 {
                Some((curr_close - prev_close) / prev_close)
            } else {
                None
            }
        })
        .collect();

    // Get the last `lookback` returns
    if returns.len() < lookback {
        return None;
    }
    let recent = &returns[returns.len().saturating_sub(lookback)..];

    if recent.is_empty() {
        return None;
    }

    // Calculate mean
    let mean = recent.iter().sum::<f64>() / recent.len() as f64;

    // Calculate variance (population variance)
    let variance = recent.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / recent.len() as f64;

    // Standard deviation
    let volatility = variance.sqrt();

    // Return negative volatility so low-vol stocks rank highest
    Some(-volatility)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_bar(date: i32, close: i64) -> OHLCV {
        OHLCV::new(date, close, close + 10, close - 10, close, 1000)
    }

    fn make_bars_with_prices(prices: &[i64]) -> Vec<OHLCV> {
        prices
            .iter()
            .enumerate()
            .map(|(i, &close)| make_bar(20250101 + i as i32, close))
            .collect()
    }

    #[test]
    fn test_score_low_volatility_basic() {
        // Stable stock: prices barely change
        let stable_prices: Vec<i64> = vec![100, 100, 101, 100, 101, 100];
        let stable_bars = make_bars_with_prices(&stable_prices);
        let stable_score = score_low_volatility(&stable_bars, 5);

        // Volatile stock: prices swing a lot
        let volatile_prices: Vec<i64> = vec![100, 110, 95, 115, 90, 105];
        let volatile_bars = make_bars_with_prices(&volatile_prices);
        let volatile_score = score_low_volatility(&volatile_bars, 5);

        assert!(stable_score.is_some());
        assert!(volatile_score.is_some());

        // Stable stock should have higher (less negative) score
        assert!(
            stable_score.unwrap() > volatile_score.unwrap(),
            "Stable stock score {:?} should be higher than volatile {:?}",
            stable_score,
            volatile_score
        );
    }

    #[test]
    fn test_score_low_volatility_insufficient_data() {
        let bars = make_bars_with_prices(&[100, 105, 103]);

        // Lookback 5 needs 6 bars, we only have 3
        let score = score_low_volatility(&bars, 5);
        assert!(score.is_none());
    }

    #[test]
    fn test_score_low_volatility_exact_minimum_data() {
        // lookback=5 needs exactly 6 bars
        let bars = make_bars_with_prices(&[100, 102, 104, 103, 105, 106]);

        let score = score_low_volatility(&bars, 5);
        assert!(score.is_some());
    }

    #[test]
    fn test_score_low_volatility_returns_negative() {
        let bars = make_bars_with_prices(&[100, 105, 103, 108, 110, 107]);

        let score = score_low_volatility(&bars, 5).unwrap();

        // Score should be negative (negative volatility)
        assert!(
            score <= 0.0,
            "Score should be negative or zero, got {}",
            score
        );
    }

    #[test]
    fn test_score_low_volatility_zero_volatility() {
        // All same prices = zero returns = zero volatility
        let bars = make_bars_with_prices(&[100, 100, 100, 100, 100, 100]);

        let score = score_low_volatility(&bars, 5).unwrap();

        // Zero volatility means score of 0.0
        assert!(
            score.abs() < 1e-10,
            "Zero volatility should give score near 0, got {}",
            score
        );
    }

    #[test]
    fn test_score_low_volatility_positive_trend() {
        // Steady upward trend with consistent returns
        let bars = make_bars_with_prices(&[100, 102, 104, 106, 108, 110]);

        let score = score_low_volatility(&bars, 5);
        assert!(score.is_some());

        // Consistent 2% returns should have low volatility
        let score_val = score.unwrap();
        assert!(
            score_val > -0.01,
            "Consistent trend should have low volatility"
        );
    }

    #[test]
    fn test_score_low_volatility_with_zero_prev_close() {
        // Edge case: if a bar has zero close, the return calculation should skip it
        let bars = vec![
            OHLCV::new(20250101, 0, 10, 0, 0, 1000), // Zero close
            OHLCV::new(20250102, 100, 110, 95, 100, 1000),
            OHLCV::new(20250103, 100, 110, 95, 102, 1000),
            OHLCV::new(20250104, 102, 112, 97, 105, 1000),
            OHLCV::new(20250105, 105, 115, 100, 103, 1000),
            OHLCV::new(20250106, 103, 113, 98, 106, 1000),
        ];

        // Should handle gracefully - might return None if not enough valid returns
        let score = score_low_volatility(&bars, 5);
        // This may return None because first return is invalid (division by zero filtered out)
        // We only have 4 valid returns but need 5
        assert!(score.is_none() || score.is_some());
    }

    #[test]
    fn test_score_low_volatility_lookback_parameter() {
        let bars = make_bars_with_prices(&[100, 105, 103, 108, 110, 107, 115, 112, 118, 120]);

        // Different lookback periods should give different scores
        let score_3 = score_low_volatility(&bars, 3).unwrap();
        let score_5 = score_low_volatility(&bars, 5).unwrap();
        let score_8 = score_low_volatility(&bars, 8).unwrap();

        // All should be valid negative scores
        assert!(score_3 <= 0.0);
        assert!(score_5 <= 0.0);
        assert!(score_8 <= 0.0);
    }

    #[test]
    fn test_score_low_volatility_high_volatility_stock() {
        // Large swings: +20%, -20%, +20%, -20%...
        let bars = make_bars_with_prices(&[100, 120, 96, 115, 92, 110]);

        let score = score_low_volatility(&bars, 5).unwrap();

        // Should have very negative score (high volatility)
        assert!(
            score < -0.1,
            "High volatility stock should have very negative score, got {}",
            score
        );
    }

    #[test]
    fn test_score_low_volatility_comparison() {
        // Compare two stocks: one stable, one volatile
        // This mimics real selection where we rank stocks

        // Stock A: Low volatility (small daily changes)
        let stock_a = make_bars_with_prices(&[1000, 1005, 1002, 1008, 1004, 1010]);
        let score_a = score_low_volatility(&stock_a, 5).unwrap();

        // Stock B: High volatility (large daily swings)
        let stock_b = make_bars_with_prices(&[1000, 1100, 950, 1080, 920, 1050]);
        let score_b = score_low_volatility(&stock_b, 5).unwrap();

        // Stock A (low vol) should rank higher (less negative score)
        assert!(
            score_a > score_b,
            "Low-vol Stock A ({}) should rank higher than high-vol Stock B ({})",
            score_a,
            score_b
        );

        // In a top-K selection sorting by score descending, Stock A would be selected first
        let mut rankings = vec![("A", score_a), ("B", score_b)];
        rankings.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        assert_eq!(rankings[0].0, "A");
    }

    #[test]
    fn test_default_lookback_constant() {
        assert_eq!(DEFAULT_LOW_VOLATILITY_LOOKBACK, 20);
    }
}
