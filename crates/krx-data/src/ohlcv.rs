//! OHLCV price bar type for Korean stock market data.
//!
//! This module provides the [`OHLCV`] struct for representing daily price bars,
//! specifically designed for Korean stock markets (KOSPI/KOSDAQ).
//!
//! # Design Decisions
//!
//! - **All prices in KRW (Korean Won)**: Uses `i64` to handle large-cap stocks like
//!   Samsung Electronics which trades around 70,000+ KRW per share.
//! - **Date as YYYYMMDD integer**: Uses `i32` format (e.g., 20250101) for efficient
//!   comparison and storage without date parsing overhead.
//! - **Volume and Amount as i64**: Supports high-volume trading days on popular stocks.
//!
//! # Examples
//!
//! ```
//! use krx_data::OHLCV;
//!
//! // Samsung Electronics daily bar for 2025-01-02
//! let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
//!     .with_amount(1_065_000_000_000);  // 1.065 trillion KRW turnover
//!
//! assert!(bar.is_valid());
//! assert_eq!(bar.typical_price(), 71_000);  // (72500 + 69500 + 71000) / 3
//! assert_eq!(bar.range(), 3_000);  // High - Low
//! ```

use serde::{Deserialize, Serialize};

/// OHLCV price bar - all prices in KRW (Korean Won), volume in shares.
///
/// Represents a single price bar (candle) for a Korean stock. This struct is
/// optimized for backtesting and analysis of KOSPI/KOSDAQ equities.
///
/// # Fields
///
/// - `date`: Trading date in YYYYMMDD format (e.g., 20250101 for Jan 1, 2025)
/// - `open`: Opening price in KRW (시가)
/// - `high`: Highest price in KRW (고가)
/// - `low`: Lowest price in KRW (저가)
/// - `close`: Closing price in KRW (종가)
/// - `volume`: Trading volume in shares (거래량)
/// - `amount`: Trading amount/turnover in KRW (거래대금), optional (0 if unknown)
///
/// # Validity
///
/// A valid OHLCV bar must satisfy:
/// - `low <= open <= high`
/// - `low <= close <= high`
/// - `high >= low`
/// - All values are positive
///
/// Use [`is_valid()`](OHLCV::is_valid) to check these invariants.
///
/// # Examples
///
/// ```
/// use krx_data::OHLCV;
///
/// // Create a valid price bar
/// let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
/// assert!(bar.is_valid());
///
/// // Invalid bar (high < low)
/// let invalid = OHLCV::new(20250102, 70_000, 69_000, 72_000, 71_000, 1000);
/// assert!(!invalid.is_valid());
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OHLCV {
    /// Trading date in YYYYMMDD format (e.g., 20250101)
    pub date: i32,
    /// Opening price in KRW (시가)
    pub open: i64,
    /// Highest price in KRW (고가)
    pub high: i64,
    /// Lowest price in KRW (저가)
    pub low: i64,
    /// Closing price in KRW (종가)
    pub close: i64,
    /// Trading volume in shares (거래량)
    pub volume: i64,
    /// Trading amount/turnover in KRW (거래대금), can be 0 if unknown
    pub amount: i64,
}

impl OHLCV {
    /// Creates a new OHLCV bar with the given price and volume data.
    ///
    /// The `amount` field is initialized to 0. Use [`with_amount()`](OHLCV::with_amount)
    /// to set the trading amount if available.
    ///
    /// # Arguments
    ///
    /// * `date` - Trading date in YYYYMMDD format
    /// * `open` - Opening price in KRW
    /// * `high` - Highest price in KRW
    /// * `low` - Lowest price in KRW
    /// * `close` - Closing price in KRW
    /// * `volume` - Trading volume in shares
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
    /// assert_eq!(bar.date, 20250102);
    /// assert_eq!(bar.open, 70_000);
    /// assert_eq!(bar.amount, 0);  // Default when not specified
    /// ```
    #[inline]
    pub fn new(date: i32, open: i64, high: i64, low: i64, close: i64, volume: i64) -> Self {
        Self {
            date,
            open,
            high,
            low,
            close,
            volume,
            amount: 0,
        }
    }

    /// Sets the trading amount (거래대금) and returns the modified bar.
    ///
    /// This is a builder-style method that enables fluent construction:
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
    ///     .with_amount(1_065_000_000_000);
    ///
    /// assert_eq!(bar.amount, 1_065_000_000_000);
    /// ```
    #[inline]
    pub fn with_amount(mut self, amount: i64) -> Self {
        self.amount = amount;
        self
    }

    /// Calculates the typical price (대표가격).
    ///
    /// The typical price is the arithmetic mean of high, low, and close:
    /// `(high + low + close) / 3`
    ///
    /// This is commonly used in technical analysis as a representative price
    /// for the trading period.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 71_000, 1_000_000);
    /// // typical = (72000 + 69000 + 71000) / 3 = 70666
    /// assert_eq!(bar.typical_price(), 70_666);
    /// ```
    #[inline]
    pub fn typical_price(&self) -> i64 {
        (self.high + self.low + self.close) / 3
    }

    /// Checks if the OHLCV bar satisfies all validity constraints.
    ///
    /// A valid bar must satisfy:
    /// - `high >= low` (high is highest price)
    /// - `high >= open` (open is within range)
    /// - `high >= close` (close is within range)
    /// - `low <= open` (open is within range)
    /// - `low <= close` (close is within range)
    /// - `open > 0` (positive price)
    /// - `volume >= 0` (non-negative volume)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// // Valid bar
    /// let valid = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
    /// assert!(valid.is_valid());
    ///
    /// // Invalid: high < low
    /// let invalid = OHLCV::new(20250102, 70_000, 69_000, 72_000, 71_000, 1000);
    /// assert!(!invalid.is_valid());
    ///
    /// // Invalid: open > high
    /// let invalid2 = OHLCV::new(20250102, 75_000, 72_000, 69_000, 71_000, 1000);
    /// assert!(!invalid2.is_valid());
    ///
    /// // Invalid: zero/negative price
    /// let invalid3 = OHLCV::new(20250102, 0, 72_000, 69_000, 71_000, 1000);
    /// assert!(!invalid3.is_valid());
    /// ```
    #[inline]
    pub fn is_valid(&self) -> bool {
        // High must be >= Low
        self.high >= self.low
            // High must be >= Open and Close
            && self.high >= self.open
            && self.high >= self.close
            // Low must be <= Open and Close
            && self.low <= self.open
            && self.low <= self.close
            // All prices must be positive
            && self.open > 0
            && self.high > 0
            && self.low > 0
            && self.close > 0
            // Volume must be non-negative
            && self.volume >= 0
    }

    /// Returns the price range (고저차) for the bar.
    ///
    /// The range is `high - low`, representing the maximum price movement
    /// during the trading period.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
    /// assert_eq!(bar.range(), 3_000);
    /// ```
    #[inline]
    pub fn range(&self) -> i64 {
        self.high - self.low
    }

    /// Returns the body size (몸통 크기) of the candlestick.
    ///
    /// The body is the absolute difference between open and close:
    /// `|close - open|`
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// // Bullish bar (close > open)
    /// let bullish = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
    /// assert_eq!(bullish.body_size(), 2_000);
    ///
    /// // Bearish bar (close < open)
    /// let bearish = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
    /// assert_eq!(bearish.body_size(), 2_000);
    /// ```
    #[inline]
    pub fn body_size(&self) -> i64 {
        (self.close - self.open).abs()
    }

    /// Returns `true` if the bar is bullish (양봉, close > open).
    ///
    /// A bullish bar indicates the price increased during the trading period.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bullish = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
    /// assert!(bullish.is_bullish());
    ///
    /// let bearish = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
    /// assert!(!bearish.is_bullish());
    /// ```
    #[inline]
    pub fn is_bullish(&self) -> bool {
        self.close > self.open
    }

    /// Returns `true` if the bar is bearish (음봉, close < open).
    ///
    /// A bearish bar indicates the price decreased during the trading period.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bearish = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
    /// assert!(bearish.is_bearish());
    ///
    /// let bullish = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
    /// assert!(!bearish.is_bullish());
    /// ```
    #[inline]
    pub fn is_bearish(&self) -> bool {
        self.close < self.open
    }

    /// Returns `true` if the bar is a doji (십자형, close == open).
    ///
    /// A doji indicates indecision in the market where the opening and
    /// closing prices are equal.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let doji = OHLCV::new(20250102, 70_000, 72_500, 69_500, 70_000, 15_000_000);
    /// assert!(doji.is_doji());
    /// ```
    #[inline]
    pub fn is_doji(&self) -> bool {
        self.close == self.open
    }

    /// Calculates the VWAP approximation (거래량 가중 평균가) using typical price.
    ///
    /// This is a simple approximation: `typical_price()`. For true VWAP,
    /// intraday tick data would be required.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 71_000, 1_000_000);
    /// assert_eq!(bar.vwap_approx(), bar.typical_price());
    /// ```
    #[inline]
    pub fn vwap_approx(&self) -> i64 {
        self.typical_price()
    }

    /// Returns the change from open to close in KRW.
    ///
    /// Positive value indicates price increase, negative indicates decrease.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bullish = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
    /// assert_eq!(bullish.change(), 2_000);
    ///
    /// let bearish = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
    /// assert_eq!(bearish.change(), -2_000);
    /// ```
    #[inline]
    pub fn change(&self) -> i64 {
        self.close - self.open
    }

    /// Returns the change percentage from open to close.
    ///
    /// Returns `(close - open) / open * 100` as a percentage.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 100_000, 105_000, 98_000, 103_000, 1_000_000);
    /// assert!((bar.change_pct() - 3.0).abs() < 0.01);  // 3% increase
    /// ```
    #[inline]
    pub fn change_pct(&self) -> f64 {
        if self.open == 0 {
            0.0
        } else {
            (self.close - self.open) as f64 / self.open as f64 * 100.0
        }
    }

    /// Returns the upper shadow (윗꼬리) length.
    ///
    /// The upper shadow is the distance from the top of the body to the high.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 75_000, 69_000, 72_000, 1_000_000);
    /// // Upper shadow = high - max(open, close) = 75000 - 72000 = 3000
    /// assert_eq!(bar.upper_shadow(), 3_000);
    /// ```
    #[inline]
    pub fn upper_shadow(&self) -> i64 {
        self.high - self.open.max(self.close)
    }

    /// Returns the lower shadow (아랫꼬리) length.
    ///
    /// The lower shadow is the distance from the low to the bottom of the body.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::OHLCV;
    ///
    /// let bar = OHLCV::new(20250102, 70_000, 75_000, 65_000, 72_000, 1_000_000);
    /// // Lower shadow = min(open, close) - low = 70000 - 65000 = 5000
    /// assert_eq!(bar.lower_shadow(), 5_000);
    /// ```
    #[inline]
    pub fn lower_shadow(&self) -> i64 {
        self.open.min(self.close) - self.low
    }
}

impl std::fmt::Display for OHLCV {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: O={} H={} L={} C={} V={}",
            self.date, self.open, self.high, self.low, self.close, self.volume
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==========================================================================
    // OHLCV Constructor Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_new() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        assert_eq!(bar.date, 20250102);
        assert_eq!(bar.open, 70_000);
        assert_eq!(bar.high, 72_500);
        assert_eq!(bar.low, 69_500);
        assert_eq!(bar.close, 71_000);
        assert_eq!(bar.volume, 15_000_000);
        assert_eq!(bar.amount, 0); // Default
    }

    #[test]
    fn test_ohlcv_with_amount() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
            .with_amount(1_065_000_000_000);
        assert_eq!(bar.amount, 1_065_000_000_000);
    }

    // ==========================================================================
    // Validity Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_is_valid_true() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        assert!(bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_high_equals_low() {
        // Doji at single price
        let bar = OHLCV::new(20250102, 70_000, 70_000, 70_000, 70_000, 1_000);
        assert!(bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_high_less_than_low() {
        let bar = OHLCV::new(20250102, 70_000, 69_000, 72_000, 71_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_open_above_high() {
        let bar = OHLCV::new(20250102, 75_000, 72_000, 69_000, 71_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_open_below_low() {
        let bar = OHLCV::new(20250102, 68_000, 72_000, 69_000, 71_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_close_above_high() {
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 75_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_close_below_low() {
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 68_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_zero_open() {
        let bar = OHLCV::new(20250102, 0, 72_000, 69_000, 71_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_negative_price() {
        let bar = OHLCV::new(20250102, -70_000, 72_000, 69_000, 71_000, 1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_false_negative_volume() {
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 71_000, -1_000);
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_ohlcv_is_valid_zero_volume() {
        // Zero volume is valid (e.g., no trades on that day)
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 71_000, 0);
        assert!(bar.is_valid());
    }

    // ==========================================================================
    // Price Calculation Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_typical_price() {
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 71_000, 1_000_000);
        // (72000 + 69000 + 71000) / 3 = 212000 / 3 = 70666
        assert_eq!(bar.typical_price(), 70_666);
    }

    #[test]
    fn test_ohlcv_typical_price_exact() {
        let bar = OHLCV::new(20250102, 70_000, 72_000, 69_000, 72_000, 1_000_000);
        // (72000 + 69000 + 72000) / 3 = 213000 / 3 = 71000
        assert_eq!(bar.typical_price(), 71_000);
    }

    #[test]
    fn test_ohlcv_range() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        assert_eq!(bar.range(), 3_000);
    }

    #[test]
    fn test_ohlcv_body_size_bullish() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
        assert_eq!(bar.body_size(), 2_000);
    }

    #[test]
    fn test_ohlcv_body_size_bearish() {
        let bar = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
        assert_eq!(bar.body_size(), 2_000);
    }

    #[test]
    fn test_ohlcv_body_size_doji() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 70_000, 15_000_000);
        assert_eq!(bar.body_size(), 0);
    }

    // ==========================================================================
    // Candle Pattern Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_is_bullish() {
        let bullish = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
        assert!(bullish.is_bullish());
        assert!(!bullish.is_bearish());
        assert!(!bullish.is_doji());
    }

    #[test]
    fn test_ohlcv_is_bearish() {
        let bearish = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
        assert!(!bearish.is_bullish());
        assert!(bearish.is_bearish());
        assert!(!bearish.is_doji());
    }

    #[test]
    fn test_ohlcv_is_doji() {
        let doji = OHLCV::new(20250102, 70_000, 72_500, 69_500, 70_000, 15_000_000);
        assert!(!doji.is_bullish());
        assert!(!doji.is_bearish());
        assert!(doji.is_doji());
    }

    // ==========================================================================
    // Change Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_change_positive() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 72_000, 15_000_000);
        assert_eq!(bar.change(), 2_000);
    }

    #[test]
    fn test_ohlcv_change_negative() {
        let bar = OHLCV::new(20250102, 72_000, 72_500, 69_500, 70_000, 15_000_000);
        assert_eq!(bar.change(), -2_000);
    }

    #[test]
    fn test_ohlcv_change_pct() {
        let bar = OHLCV::new(20250102, 100_000, 105_000, 98_000, 103_000, 1_000_000);
        assert!((bar.change_pct() - 3.0).abs() < 0.01);
    }

    #[test]
    fn test_ohlcv_change_pct_negative() {
        let bar = OHLCV::new(20250102, 100_000, 102_000, 95_000, 97_000, 1_000_000);
        assert!((bar.change_pct() - (-3.0)).abs() < 0.01);
    }

    #[test]
    fn test_ohlcv_change_pct_zero_open() {
        // Edge case: zero open should return 0.0, not panic/NaN
        let bar = OHLCV {
            date: 20250102,
            open: 0,
            high: 100,
            low: 50,
            close: 75,
            volume: 1000,
            amount: 0,
        };
        assert_eq!(bar.change_pct(), 0.0);
    }

    // ==========================================================================
    // Shadow Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_upper_shadow_bullish() {
        let bar = OHLCV::new(20250102, 70_000, 75_000, 69_000, 72_000, 1_000_000);
        // Upper shadow = high - max(open, close) = 75000 - 72000 = 3000
        assert_eq!(bar.upper_shadow(), 3_000);
    }

    #[test]
    fn test_ohlcv_upper_shadow_bearish() {
        let bar = OHLCV::new(20250102, 72_000, 75_000, 69_000, 70_000, 1_000_000);
        // Upper shadow = high - max(open, close) = 75000 - 72000 = 3000
        assert_eq!(bar.upper_shadow(), 3_000);
    }

    #[test]
    fn test_ohlcv_lower_shadow_bullish() {
        let bar = OHLCV::new(20250102, 70_000, 75_000, 65_000, 72_000, 1_000_000);
        // Lower shadow = min(open, close) - low = 70000 - 65000 = 5000
        assert_eq!(bar.lower_shadow(), 5_000);
    }

    #[test]
    fn test_ohlcv_lower_shadow_bearish() {
        let bar = OHLCV::new(20250102, 72_000, 75_000, 65_000, 70_000, 1_000_000);
        // Lower shadow = min(open, close) - low = 70000 - 65000 = 5000
        assert_eq!(bar.lower_shadow(), 5_000);
    }

    // ==========================================================================
    // Derive Trait Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_clone() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let cloned = bar.clone();
        assert_eq!(bar, cloned);
    }

    #[test]
    fn test_ohlcv_debug() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let debug_str = format!("{:?}", bar);
        assert!(debug_str.contains("OHLCV"));
        assert!(debug_str.contains("20250102"));
        assert!(debug_str.contains("70000"));
    }

    #[test]
    fn test_ohlcv_partial_eq() {
        let bar1 = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let bar2 = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let bar3 = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 10_000_000);

        assert_eq!(bar1, bar2);
        assert_ne!(bar1, bar3);
    }

    #[test]
    fn test_ohlcv_display() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000);
        let display = format!("{}", bar);
        assert!(display.contains("20250102"));
        assert!(display.contains("O=70000"));
        assert!(display.contains("H=72500"));
        assert!(display.contains("L=69500"));
        assert!(display.contains("C=71000"));
        assert!(display.contains("V=15000000"));
    }

    // ==========================================================================
    // Serialization Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_serialization() {
        let bar = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
            .with_amount(1_000_000_000);

        let json = serde_json::to_string(&bar).unwrap();
        assert!(json.contains("\"date\":20250102"));
        assert!(json.contains("\"open\":70000"));
        assert!(json.contains("\"high\":72500"));
        assert!(json.contains("\"low\":69500"));
        assert!(json.contains("\"close\":71000"));
        assert!(json.contains("\"volume\":15000000"));
        assert!(json.contains("\"amount\":1000000000"));
    }

    #[test]
    fn test_ohlcv_deserialization() {
        let json = r#"{"date":20250102,"open":70000,"high":72500,"low":69500,"close":71000,"volume":15000000,"amount":1000000000}"#;
        let bar: OHLCV = serde_json::from_str(json).unwrap();

        assert_eq!(bar.date, 20250102);
        assert_eq!(bar.open, 70_000);
        assert_eq!(bar.high, 72_500);
        assert_eq!(bar.low, 69_500);
        assert_eq!(bar.close, 71_000);
        assert_eq!(bar.volume, 15_000_000);
        assert_eq!(bar.amount, 1_000_000_000);
    }

    #[test]
    fn test_ohlcv_roundtrip_serialization() {
        let original = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
            .with_amount(1_000_000_000);

        let json = serde_json::to_string(&original).unwrap();
        let deserialized: OHLCV = serde_json::from_str(&json).unwrap();

        assert_eq!(original, deserialized);
    }

    // ==========================================================================
    // Real-World Example Tests
    // ==========================================================================

    #[test]
    fn test_ohlcv_samsung_example() {
        // Samsung Electronics (005930) hypothetical daily bar
        let samsung = OHLCV::new(20250102, 70_000, 72_500, 69_500, 71_000, 15_000_000)
            .with_amount(1_065_000_000_000); // ~1 trillion KRW turnover

        assert!(samsung.is_valid());
        assert!(samsung.is_bullish());
        assert_eq!(samsung.change(), 1_000);
        assert_eq!(samsung.range(), 3_000);
        assert!(samsung.change_pct() > 0.0);
    }

    #[test]
    fn test_ohlcv_limit_up() {
        // Simulating a limit-up day (상한가): +30% from 100,000
        let limit_up = OHLCV::new(20250102, 100_000, 130_000, 100_000, 130_000, 50_000_000);

        assert!(limit_up.is_valid());
        assert!(limit_up.is_bullish());
        assert_eq!(limit_up.change(), 30_000);
        assert!((limit_up.change_pct() - 30.0).abs() < 0.01);
    }

    #[test]
    fn test_ohlcv_limit_down() {
        // Simulating a limit-down day (하한가): -30% from 100,000
        let limit_down = OHLCV::new(20250102, 100_000, 100_000, 70_000, 70_000, 30_000_000);

        assert!(limit_down.is_valid());
        assert!(limit_down.is_bearish());
        assert_eq!(limit_down.change(), -30_000);
        assert!((limit_down.change_pct() - (-30.0)).abs() < 0.01);
    }
}
