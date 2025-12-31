//! Dual Momentum Filter (듀얼 모멘텀 필터)
//!
//! A risk management filter that only invests when both absolute returns
//! (vs cash/risk-free rate) and relative returns (vs benchmark) are positive.
//!
//! This implements Gary Antonacci's Dual Momentum strategy concept,
//! adapted for Korean stock market (KOSPI/KOSDAQ) backtesting.
//!
//! # Algorithm
//!
//! A stock passes the dual momentum filter if:
//! 1. **Absolute momentum**: `stock_return > rf_rate` (positive excess return over cash)
//! 2. **Relative momentum**: `stock_return > benchmark_return` (outperforming the market)
//!
//! Both conditions must be satisfied.
//!
//! # Usage
//!
//! ```rust,ignore
//! use krx_backtest_core::strategy::dual_momentum::{DualMomentumFilter, filter_by_dual_momentum};
//!
//! // Create filter with 252-day lookback (12 months) and 0% risk-free rate
//! let filter = DualMomentumFilter::new(252, 0.0);
//!
//! // Check if a stock passes
//! let stock_return = 0.15;  // 15% return
//! let benchmark_return = 0.10;  // 10% benchmark return
//! assert!(filter.passes(stock_return, benchmark_return));
//!
//! // Filter a list of stocks
//! let stocks = vec![
//!     ("005930".to_string(), 0.15),
//!     ("000660".to_string(), -0.05),
//!     ("035420".to_string(), 0.08),
//! ];
//! let benchmark = 0.10;
//! let passed = filter_by_dual_momentum(&stocks, benchmark, 0.0);
//! assert_eq!(passed, vec!["005930"]);  // Only 15% > 10% and > 0%
//! ```
//!
//! # Korean Market Context (한국 시장)
//!
//! | Condition | Korean Term | Description |
//! |-----------|-------------|-------------|
//! | Absolute Momentum | 절대 모멘텀 | 무위험 이자율보다 높은 수익률 |
//! | Relative Momentum | 상대 모멘텀 | 벤치마크보다 높은 수익률 |
//! | Dual Momentum | 듀얼 모멘텀 | 절대 + 상대 모멘텀 모두 충족 |

use krx_data::OHLCV;
use serde::{Deserialize, Serialize};

/// Default lookback period in trading days (252 = 1 year)
pub const DEFAULT_LOOKBACK_DAYS: usize = 252;

/// Dual Momentum Filter configuration.
///
/// Filters stocks based on both absolute momentum (vs risk-free rate)
/// and relative momentum (vs benchmark).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DualMomentumFilter {
    /// Lookback period in trading days for calculating returns
    pub lookback: usize,
    /// Risk-free rate (annual, as decimal). Default 0.0 for pure momentum.
    /// Can use DEFAULT_RISK_FREE_RATE_KOREA (0.03) from metrics module.
    pub rf_rate: f64,
}

impl DualMomentumFilter {
    /// Create a new DualMomentumFilter with specified parameters.
    ///
    /// # Arguments
    ///
    /// * `lookback` - Number of trading days for return calculation (e.g., 252 for 1 year)
    /// * `rf_rate` - Annual risk-free rate as decimal (e.g., 0.03 for 3%)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::strategy::dual_momentum::DualMomentumFilter;
    ///
    /// // 12-month lookback with 3% risk-free rate
    /// let filter = DualMomentumFilter::new(252, 0.03);
    /// assert_eq!(filter.lookback, 252);
    /// assert!((filter.rf_rate - 0.03).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn new(lookback: usize, rf_rate: f64) -> Self {
        Self { lookback, rf_rate }
    }

    /// Create filter with default parameters (252-day lookback, 0% risk-free rate).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::strategy::dual_momentum::DualMomentumFilter;
    ///
    /// let filter = DualMomentumFilter::default();
    /// assert_eq!(filter.lookback, 252);
    /// assert_eq!(filter.rf_rate, 0.0);
    /// ```
    #[inline]
    pub fn with_defaults() -> Self {
        Self::default()
    }

    /// Check if a stock passes the dual momentum filter.
    ///
    /// A stock passes if BOTH conditions are satisfied:
    /// 1. **Absolute momentum**: `stock_return > rf_rate`
    /// 2. **Relative momentum**: `stock_return > benchmark_return`
    ///
    /// # Arguments
    ///
    /// * `stock_return` - Stock return over the lookback period (as decimal, e.g., 0.15 for 15%)
    /// * `benchmark_return` - Benchmark return over the same period
    ///
    /// # Returns
    ///
    /// `true` if both absolute and relative momentum are positive, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::strategy::dual_momentum::DualMomentumFilter;
    ///
    /// let filter = DualMomentumFilter::new(252, 0.0);
    ///
    /// // Stock beats both risk-free and benchmark → passes
    /// assert!(filter.passes(0.15, 0.10));
    ///
    /// // Stock beats benchmark but not risk-free (negative return) → fails
    /// assert!(!filter.passes(-0.05, -0.10));
    ///
    /// // Stock beats risk-free but not benchmark → fails
    /// assert!(!filter.passes(0.05, 0.10));
    /// ```
    #[inline]
    pub fn passes(&self, stock_return: f64, benchmark_return: f64) -> bool {
        let absolute_momentum = stock_return > self.rf_rate;
        let relative_momentum = stock_return > benchmark_return;
        absolute_momentum && relative_momentum
    }

    /// Check absolute momentum only (stock_return > rf_rate).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::strategy::dual_momentum::DualMomentumFilter;
    ///
    /// let filter = DualMomentumFilter::new(252, 0.03);
    /// assert!(filter.passes_absolute(0.05));  // 5% > 3%
    /// assert!(!filter.passes_absolute(0.02)); // 2% < 3%
    /// ```
    #[inline]
    pub fn passes_absolute(&self, stock_return: f64) -> bool {
        stock_return > self.rf_rate
    }

    /// Check relative momentum only (stock_return > benchmark_return).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::strategy::dual_momentum::DualMomentumFilter;
    ///
    /// let filter = DualMomentumFilter::new(252, 0.0);
    /// assert!(filter.passes_relative(0.15, 0.10));  // 15% > 10%
    /// assert!(!filter.passes_relative(0.05, 0.10)); // 5% < 10%
    /// ```
    #[inline]
    pub fn passes_relative(&self, stock_return: f64, benchmark_return: f64) -> bool {
        stock_return > benchmark_return
    }
}

impl Default for DualMomentumFilter {
    /// Default: 252-day lookback (1 year), 0% risk-free rate.
    fn default() -> Self {
        Self {
            lookback: DEFAULT_LOOKBACK_DAYS,
            rf_rate: 0.0,
        }
    }
}

/// Check if a stock passes the dual momentum filter.
///
/// Convenience function that wraps `DualMomentumFilter::passes()`.
///
/// # Arguments
///
/// * `stock_return` - Stock return over lookback period (decimal)
/// * `benchmark_return` - Benchmark return over lookback period (decimal)
/// * `rf_return` - Risk-free rate (annual, decimal). Use 0.0 for pure momentum.
///
/// # Returns
///
/// `true` if:
/// - `stock_return > rf_return` (absolute momentum positive)
/// - AND `stock_return > benchmark_return` (relative momentum positive)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::strategy::dual_momentum::passes_dual_momentum;
///
/// // Both conditions satisfied
/// assert!(passes_dual_momentum(0.15, 0.10, 0.03));
///
/// // Fails absolute momentum (below risk-free rate)
/// assert!(!passes_dual_momentum(0.02, 0.01, 0.03));
///
/// // Fails relative momentum (below benchmark)
/// assert!(!passes_dual_momentum(0.05, 0.10, 0.03));
/// ```
#[inline]
pub fn passes_dual_momentum(stock_return: f64, benchmark_return: f64, rf_return: f64) -> bool {
    let filter = DualMomentumFilter::new(DEFAULT_LOOKBACK_DAYS, rf_return);
    filter.passes(stock_return, benchmark_return)
}

/// Calculate momentum return from OHLCV bars.
///
/// Computes the simple return over the most recent `lookback` bars:
/// `(last_close - first_close) / first_close`
///
/// # Arguments
///
/// * `bars` - Slice of OHLCV bars, assumed to be in chronological order
/// * `lookback` - Number of bars to use for calculation
///
/// # Returns
///
/// - `Some(return)` if sufficient data exists (bars.len() >= lookback)
/// - `None` if insufficient data or first_close is zero
///
/// # Examples
///
/// ```
/// use krx_data::OHLCV;
/// use krx_backtest_core::strategy::dual_momentum::calculate_momentum_return;
///
/// let bars = vec![
///     OHLCV::new(20250101, 100, 110, 95, 100, 1000),
///     OHLCV::new(20250102, 100, 115, 98, 110, 1000),
///     OHLCV::new(20250103, 110, 120, 105, 115, 1000),
/// ];
///
/// // 3-bar momentum: (115 - 100) / 100 = 0.15 (15%)
/// let ret = calculate_momentum_return(&bars, 3);
/// assert!(ret.is_some());
/// assert!((ret.unwrap() - 0.15).abs() < 1e-10);
///
/// // Insufficient data
/// let ret_short = calculate_momentum_return(&bars, 5);
/// assert!(ret_short.is_none());
/// ```
#[inline]
pub fn calculate_momentum_return(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback || lookback == 0 {
        return None;
    }

    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }

    let first_close = recent.first()?.close as f64;
    let last_close = recent.last()?.close as f64;

    if first_close == 0.0 {
        return None;
    }

    Some((last_close - first_close) / first_close)
}

/// Filter stocks by dual momentum criteria.
///
/// Returns symbols that pass both absolute and relative momentum tests.
///
/// # Arguments
///
/// * `stocks` - Slice of (symbol, return) tuples
/// * `benchmark_return` - Benchmark return for relative momentum comparison
/// * `rf_rate` - Risk-free rate for absolute momentum comparison
///
/// # Returns
///
/// Vector of symbols that pass the dual momentum filter.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::strategy::dual_momentum::filter_by_dual_momentum;
///
/// let stocks = vec![
///     ("005930".to_string(), 0.15),  // Samsung: 15% return
///     ("000660".to_string(), -0.05), // SK Hynix: -5% return
///     ("035420".to_string(), 0.08),  // NAVER: 8% return
/// ];
///
/// // Benchmark: 10%, Risk-free: 3%
/// // Only 005930 passes: 15% > 10% (relative) AND 15% > 3% (absolute)
/// let passed = filter_by_dual_momentum(&stocks, 0.10, 0.03);
/// assert_eq!(passed, vec!["005930"]);
/// ```
pub fn filter_by_dual_momentum(
    stocks: &[(String, f64)],
    benchmark_return: f64,
    rf_rate: f64,
) -> Vec<String> {
    let filter = DualMomentumFilter::new(DEFAULT_LOOKBACK_DAYS, rf_rate);
    stocks
        .iter()
        .filter(|(_, ret)| filter.passes(*ret, benchmark_return))
        .map(|(sym, _)| sym.clone())
        .collect()
}

/// Filter stocks by dual momentum, returning symbols with their returns.
///
/// Similar to `filter_by_dual_momentum` but preserves the return values.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::strategy::dual_momentum::filter_by_dual_momentum_with_returns;
///
/// let stocks = vec![
///     ("005930".to_string(), 0.15),
///     ("000660".to_string(), -0.05),
/// ];
///
/// let passed = filter_by_dual_momentum_with_returns(&stocks, 0.10, 0.0);
/// assert_eq!(passed.len(), 1);
/// assert_eq!(passed[0].0, "005930");
/// assert!((passed[0].1 - 0.15).abs() < 1e-10);
/// ```
pub fn filter_by_dual_momentum_with_returns(
    stocks: &[(String, f64)],
    benchmark_return: f64,
    rf_rate: f64,
) -> Vec<(String, f64)> {
    let filter = DualMomentumFilter::new(DEFAULT_LOOKBACK_DAYS, rf_rate);
    stocks
        .iter()
        .filter(|(_, ret)| filter.passes(*ret, benchmark_return))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // DualMomentumFilter Construction Tests
    // =========================================================================

    #[test]
    fn test_filter_new() {
        let filter = DualMomentumFilter::new(252, 0.03);
        assert_eq!(filter.lookback, 252);
        assert!((filter.rf_rate - 0.03).abs() < 1e-10);
    }

    #[test]
    fn test_filter_default() {
        let filter = DualMomentumFilter::default();
        assert_eq!(filter.lookback, DEFAULT_LOOKBACK_DAYS);
        assert_eq!(filter.rf_rate, 0.0);
    }

    #[test]
    fn test_filter_with_defaults() {
        let filter = DualMomentumFilter::with_defaults();
        assert_eq!(filter.lookback, 252);
        assert_eq!(filter.rf_rate, 0.0);
    }

    #[test]
    fn test_filter_clone() {
        let filter = DualMomentumFilter::new(126, 0.02);
        let cloned = filter.clone();
        assert_eq!(filter, cloned);
    }

    #[test]
    fn test_filter_debug() {
        let filter = DualMomentumFilter::new(252, 0.03);
        let debug_str = format!("{:?}", filter);
        assert!(debug_str.contains("DualMomentumFilter"));
        assert!(debug_str.contains("lookback"));
        assert!(debug_str.contains("rf_rate"));
    }

    // =========================================================================
    // DualMomentumFilter::passes() Tests
    // =========================================================================

    #[test]
    fn test_passes_both_positive() {
        let filter = DualMomentumFilter::new(252, 0.0);
        // Stock: 15%, Benchmark: 10% → passes both
        assert!(filter.passes(0.15, 0.10));
    }

    #[test]
    fn test_passes_fails_absolute() {
        let filter = DualMomentumFilter::new(252, 0.05);
        // Stock: 3%, RF: 5% → fails absolute (3% < 5%)
        // Even though stock beats benchmark (-10%)
        assert!(!filter.passes(0.03, -0.10));
    }

    #[test]
    fn test_passes_fails_relative() {
        let filter = DualMomentumFilter::new(252, 0.0);
        // Stock: 5%, Benchmark: 10% → fails relative (5% < 10%)
        // Even though stock beats RF (0%)
        assert!(!filter.passes(0.05, 0.10));
    }

    #[test]
    fn test_passes_fails_both() {
        let filter = DualMomentumFilter::new(252, 0.03);
        // Stock: 2%, RF: 3%, Benchmark: 5%
        // Fails absolute (2% < 3%) AND fails relative (2% < 5%)
        assert!(!filter.passes(0.02, 0.05));
    }

    #[test]
    fn test_passes_negative_stock_return() {
        let filter = DualMomentumFilter::new(252, 0.0);
        // Negative return always fails absolute momentum (unless RF is also negative)
        assert!(!filter.passes(-0.05, -0.10));
    }

    #[test]
    fn test_passes_zero_rf_rate() {
        let filter = DualMomentumFilter::new(252, 0.0);
        // Any positive return passes absolute momentum
        assert!(filter.passes(0.01, 0.0));
        assert!(filter.passes(0.001, -0.05));
    }

    #[test]
    fn test_passes_equal_to_benchmark() {
        let filter = DualMomentumFilter::new(252, 0.0);
        // Equal to benchmark fails relative momentum (must be strictly greater)
        assert!(!filter.passes(0.10, 0.10));
    }

    #[test]
    fn test_passes_equal_to_rf_rate() {
        let filter = DualMomentumFilter::new(252, 0.03);
        // Equal to RF fails absolute momentum (must be strictly greater)
        assert!(!filter.passes(0.03, 0.0));
    }

    #[test]
    fn test_passes_with_korean_rf_rate() {
        // Using Korea's typical risk-free rate (3%)
        let filter = DualMomentumFilter::new(252, 0.03);
        
        // 10% return, 5% benchmark → passes
        assert!(filter.passes(0.10, 0.05));
        
        // 2% return (below RF) → fails
        assert!(!filter.passes(0.02, 0.01));
    }

    // =========================================================================
    // passes_absolute() Tests
    // =========================================================================

    #[test]
    fn test_passes_absolute_positive() {
        let filter = DualMomentumFilter::new(252, 0.03);
        assert!(filter.passes_absolute(0.05)); // 5% > 3%
        assert!(filter.passes_absolute(0.10)); // 10% > 3%
    }

    #[test]
    fn test_passes_absolute_negative() {
        let filter = DualMomentumFilter::new(252, 0.03);
        assert!(!filter.passes_absolute(0.02)); // 2% < 3%
        assert!(!filter.passes_absolute(0.0));  // 0% < 3%
        assert!(!filter.passes_absolute(-0.05)); // -5% < 3%
    }

    #[test]
    fn test_passes_absolute_boundary() {
        let filter = DualMomentumFilter::new(252, 0.03);
        assert!(!filter.passes_absolute(0.03)); // Equal, not greater
        assert!(filter.passes_absolute(0.0300001)); // Slightly above
    }

    // =========================================================================
    // passes_relative() Tests
    // =========================================================================

    #[test]
    fn test_passes_relative_positive() {
        let filter = DualMomentumFilter::new(252, 0.0);
        assert!(filter.passes_relative(0.15, 0.10)); // 15% > 10%
        assert!(filter.passes_relative(0.05, -0.05)); // 5% > -5%
    }

    #[test]
    fn test_passes_relative_negative() {
        let filter = DualMomentumFilter::new(252, 0.0);
        assert!(!filter.passes_relative(0.05, 0.10)); // 5% < 10%
        assert!(!filter.passes_relative(-0.10, -0.05)); // -10% < -5%
    }

    #[test]
    fn test_passes_relative_boundary() {
        let filter = DualMomentumFilter::new(252, 0.0);
        assert!(!filter.passes_relative(0.10, 0.10)); // Equal, not greater
    }

    // =========================================================================
    // passes_dual_momentum() Function Tests
    // =========================================================================

    #[test]
    fn test_passes_dual_momentum_function() {
        // Both conditions satisfied
        assert!(passes_dual_momentum(0.15, 0.10, 0.03));
        
        // Fails absolute momentum
        assert!(!passes_dual_momentum(0.02, 0.01, 0.03));
        
        // Fails relative momentum
        assert!(!passes_dual_momentum(0.05, 0.10, 0.03));
        
        // Fails both
        assert!(!passes_dual_momentum(-0.05, 0.10, 0.03));
    }

    // =========================================================================
    // calculate_momentum_return() Tests
    // =========================================================================

    #[test]
    fn test_calculate_momentum_return_basic() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 1000),
        ];

        // 3-bar: (115 - 100) / 100 = 0.15
        let ret = calculate_momentum_return(&bars, 3);
        assert!(ret.is_some());
        assert!((ret.unwrap() - 0.15).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_momentum_return_insufficient_data() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
        ];

        // Need 5 bars but only have 2
        let ret = calculate_momentum_return(&bars, 5);
        assert!(ret.is_none());
    }

    #[test]
    fn test_calculate_momentum_return_empty_bars() {
        let bars: Vec<OHLCV> = vec![];
        let ret = calculate_momentum_return(&bars, 3);
        assert!(ret.is_none());
    }

    #[test]
    fn test_calculate_momentum_return_zero_lookback() {
        let bars = vec![OHLCV::new(20250101, 100, 110, 95, 100, 1000)];
        let ret = calculate_momentum_return(&bars, 0);
        assert!(ret.is_none());
    }

    #[test]
    fn test_calculate_momentum_return_zero_first_close() {
        let bars = vec![
            OHLCV::new(20250101, 0, 0, 0, 0, 0), // Invalid bar with zero close
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
        ];
        let ret = calculate_momentum_return(&bars, 2);
        assert!(ret.is_none());
    }

    #[test]
    fn test_calculate_momentum_return_negative_return() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 105, 85, 90, 1000),
        ];

        // (90 - 100) / 100 = -0.10
        let ret = calculate_momentum_return(&bars, 2);
        assert!(ret.is_some());
        assert!((ret.unwrap() - (-0.10)).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_momentum_return_single_bar() {
        let bars = vec![OHLCV::new(20250101, 100, 110, 95, 100, 1000)];
        
        // Lookback of 1 should return 0% (same bar start and end)
        let ret = calculate_momentum_return(&bars, 1);
        assert!(ret.is_some());
        assert_eq!(ret.unwrap(), 0.0);
    }

    #[test]
    fn test_calculate_momentum_return_partial_lookback() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
            OHLCV::new(20250103, 110, 125, 105, 120, 1000),
            OHLCV::new(20250104, 120, 130, 115, 125, 1000),
            OHLCV::new(20250105, 125, 135, 120, 130, 1000),
        ];

        // 3-bar lookback on 5 bars: uses bars[2..5]
        // (130 - 120) / 120 = 0.0833...
        let ret = calculate_momentum_return(&bars, 3);
        assert!(ret.is_some());
        let expected = (130.0 - 120.0) / 120.0;
        assert!((ret.unwrap() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_momentum_return_korean_stock_prices() {
        // Realistic Korean stock prices (Samsung Electronics level)
        let bars = vec![
            OHLCV::new(20250101, 70000, 72000, 69000, 70000, 1000000),
            OHLCV::new(20250102, 70000, 75000, 69000, 74000, 1200000),
            OHLCV::new(20250103, 74000, 78000, 73000, 77000, 1500000),
        ];

        // (77000 - 70000) / 70000 = 0.10 (10%)
        let ret = calculate_momentum_return(&bars, 3);
        assert!(ret.is_some());
        assert!((ret.unwrap() - 0.10).abs() < 1e-10);
    }

    // =========================================================================
    // filter_by_dual_momentum() Tests
    // =========================================================================

    #[test]
    fn test_filter_by_dual_momentum_basic() {
        let stocks = vec![
            ("005930".to_string(), 0.15),  // 15% > 10% benchmark, > 3% RF → passes
            ("000660".to_string(), -0.05), // -5% < 10% benchmark → fails relative
            ("035420".to_string(), 0.08),  // 8% > 3% RF, but < 10% benchmark → fails relative
        ];

        let passed = filter_by_dual_momentum(&stocks, 0.10, 0.03);
        assert_eq!(passed.len(), 1);
        assert_eq!(passed[0], "005930");
    }

    #[test]
    fn test_filter_by_dual_momentum_empty_input() {
        let stocks: Vec<(String, f64)> = vec![];
        let passed = filter_by_dual_momentum(&stocks, 0.10, 0.03);
        assert!(passed.is_empty());
    }

    #[test]
    fn test_filter_by_dual_momentum_all_pass() {
        let stocks = vec![
            ("A".to_string(), 0.20),
            ("B".to_string(), 0.15),
            ("C".to_string(), 0.12),
        ];

        // Low benchmark and RF → all pass
        let passed = filter_by_dual_momentum(&stocks, 0.05, 0.0);
        assert_eq!(passed.len(), 3);
    }

    #[test]
    fn test_filter_by_dual_momentum_none_pass() {
        let stocks = vec![
            ("A".to_string(), 0.05),
            ("B".to_string(), 0.03),
            ("C".to_string(), -0.02),
        ];

        // High benchmark → none pass relative momentum
        let passed = filter_by_dual_momentum(&stocks, 0.10, 0.0);
        assert!(passed.is_empty());
    }

    #[test]
    fn test_filter_by_dual_momentum_zero_rf() {
        let stocks = vec![
            ("A".to_string(), 0.15),
            ("B".to_string(), 0.05),  // Above benchmark but...
            ("C".to_string(), -0.02), // Negative → fails absolute
        ];

        let passed = filter_by_dual_momentum(&stocks, 0.03, 0.0);
        assert_eq!(passed.len(), 2); // A and B pass
        assert!(passed.contains(&"A".to_string()));
        assert!(passed.contains(&"B".to_string()));
    }

    // =========================================================================
    // filter_by_dual_momentum_with_returns() Tests
    // =========================================================================

    #[test]
    fn test_filter_by_dual_momentum_with_returns_basic() {
        let stocks = vec![
            ("005930".to_string(), 0.15),
            ("000660".to_string(), -0.05),
        ];

        let passed = filter_by_dual_momentum_with_returns(&stocks, 0.10, 0.0);
        assert_eq!(passed.len(), 1);
        assert_eq!(passed[0].0, "005930");
        assert!((passed[0].1 - 0.15).abs() < 1e-10);
    }

    #[test]
    fn test_filter_by_dual_momentum_with_returns_empty() {
        let stocks: Vec<(String, f64)> = vec![];
        let passed = filter_by_dual_momentum_with_returns(&stocks, 0.10, 0.0);
        assert!(passed.is_empty());
    }

    #[test]
    fn test_filter_by_dual_momentum_with_returns_preserves_order() {
        let stocks = vec![
            ("C".to_string(), 0.20),
            ("A".to_string(), 0.15),
            ("B".to_string(), 0.18),
        ];

        let passed = filter_by_dual_momentum_with_returns(&stocks, 0.05, 0.0);
        assert_eq!(passed.len(), 3);
        // Order should be preserved from input
        assert_eq!(passed[0].0, "C");
        assert_eq!(passed[1].0, "A");
        assert_eq!(passed[2].0, "B");
    }

    // =========================================================================
    // Serialization Tests
    // =========================================================================

    #[test]
    fn test_filter_serialization() {
        let filter = DualMomentumFilter::new(126, 0.025);
        let json = serde_json::to_string(&filter).unwrap();
        assert!(json.contains("\"lookback\":126"));
        assert!(json.contains("\"rf_rate\":0.025"));
    }

    #[test]
    fn test_filter_deserialization() {
        let json = r#"{"lookback":252,"rf_rate":0.03}"#;
        let filter: DualMomentumFilter = serde_json::from_str(json).unwrap();
        assert_eq!(filter.lookback, 252);
        assert!((filter.rf_rate - 0.03).abs() < 1e-10);
    }

    #[test]
    fn test_filter_roundtrip_serialization() {
        let original = DualMomentumFilter::new(180, 0.035);
        let json = serde_json::to_string(&original).unwrap();
        let deserialized: DualMomentumFilter = serde_json::from_str(&json).unwrap();
        assert_eq!(original, deserialized);
    }

    // =========================================================================
    // Edge Case and Integration Tests
    // =========================================================================

    #[test]
    fn test_realistic_korean_market_scenario() {
        // Simulate a monthly rotation with dual momentum filter
        let filter = DualMomentumFilter::new(252, 0.03); // 1-year lookback, 3% RF

        // KOSPI benchmark return: 8%
        let benchmark = 0.08;

        // Stock returns (annual)
        let stocks = vec![
            ("삼성전자".to_string(), 0.12),   // Samsung: 12% → passes
            ("SK하이닉스".to_string(), 0.05), // SK Hynix: 5% → fails relative
            ("NAVER".to_string(), 0.15),     // NAVER: 15% → passes
            ("카카오".to_string(), -0.08),   // Kakao: -8% → fails absolute
            ("현대차".to_string(), 0.10),    // Hyundai: 10% → passes
            ("LG에너지".to_string(), 0.02),  // LG Energy: 2% → fails absolute
        ];

        let passed: Vec<_> = stocks
            .iter()
            .filter(|(_, ret)| filter.passes(*ret, benchmark))
            .map(|(name, _)| name.as_str())
            .collect();

        assert_eq!(passed.len(), 3);
        assert!(passed.contains(&"삼성전자"));
        assert!(passed.contains(&"NAVER"));
        assert!(passed.contains(&"현대차"));
    }

    #[test]
    fn test_bear_market_scenario() {
        let benchmark = -0.10;

        // Even stocks beating the benchmark may fail absolute momentum
        let stocks = vec![
            ("A".to_string(), -0.05), // Beats benchmark (-5% > -10%), but fails absolute
            ("B".to_string(), -0.15), // Worse than benchmark
            ("C".to_string(), 0.02),  // Positive → passes both
        ];

        let passed = filter_by_dual_momentum(&stocks, benchmark, 0.0);
        assert_eq!(passed.len(), 1);
        assert_eq!(passed[0], "C");
    }

    #[test]
    fn test_high_rf_environment() {
        // High interest rate environment (e.g., 5% RF)
        let _filter = DualMomentumFilter::new(252, 0.05);
        let benchmark = 0.03;

        // Even stocks beating the benchmark must also beat 5% RF
        let stocks = vec![
            ("A".to_string(), 0.06), // 6% > 5% RF, 6% > 3% benchmark → passes
            ("B".to_string(), 0.04), // 4% < 5% RF → fails absolute
        ];

        let passed = filter_by_dual_momentum(&stocks, benchmark, 0.05);
        assert_eq!(passed.len(), 1);
        assert_eq!(passed[0], "A");
    }
}
