//! Korean stock market price limit rules (가격제한폭).
//!
//! This module implements the price limit system used by the Korea Exchange (KRX).
//! Price limits restrict the daily trading range of stocks to prevent excessive volatility.
//!
//! # Historical Context
//!
//! | Period | Limit | Notes |
//! |--------|-------|-------|
//! | 2005 ~ 2015-06-14 | ±15% | Pre-VI era |
//! | **2015-06-15 ~** | **±30%** | Current system + VI introduced |
//!
//! For accurate backtesting, the appropriate limit percentage should be applied
//! based on the date: ±15% before 2015-06-15 and ±30% after.
//!
//! # Examples
//!
//! ```
//! use krx_market::limits::{PriceLimits, calculate_daily_limits, validate_within_limits, LimitError};
//!
//! // Create price limits for a stock with reference price 100,000 KRW and ±30% limit
//! let limits = PriceLimits::new(70_000, 130_000);
//!
//! assert_eq!(limits.lower(), 70_000);
//! assert_eq!(limits.upper(), 130_000);
//! assert!(limits.contains(100_000));
//! assert!(!limits.contains(65_000)); // Below lower limit
//!
//! // Or calculate limits automatically with tick-aligned snapping
//! let calculated = calculate_daily_limits(100_000, 0.30);
//! assert_eq!(calculated.lower(), 70_000);
//! assert_eq!(calculated.upper(), 130_000);
//!
//! // Validate prices against limits
//! assert!(validate_within_limits(100_000, &limits).is_ok());
//! assert!(matches!(
//!     validate_within_limits(69_000, &limits),
//!     Err(LimitError::BelowLowerLimit { .. })
//! ));
//! ```

use thiserror::Error;

/// Errors that can occur when validating prices against price limits.
///
/// These errors indicate that a price is outside the allowed trading range
/// for a given trading day. The KRX will reject orders with prices outside
/// the daily limits.
///
/// # Examples
///
/// ```
/// use krx_market::limits::{PriceLimits, validate_within_limits, LimitError};
///
/// let limits = PriceLimits::new(70_000, 130_000);
///
/// // Price below lower limit
/// let result = validate_within_limits(69_000, &limits);
/// assert!(matches!(result, Err(LimitError::BelowLowerLimit { price: 69_000, lower: 70_000 })));
///
/// // Price above upper limit
/// let result = validate_within_limits(131_000, &limits);
/// assert!(matches!(result, Err(LimitError::AboveUpperLimit { price: 131_000, upper: 130_000 })));
/// ```
#[derive(Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitError {
    /// Price is below the lower price limit (하한가 미달).
    ///
    /// This error occurs when an order price is below the minimum allowed price
    /// for the trading day. Such orders would be rejected by the exchange.
    #[error("price {price} is below lower limit {lower}")]
    BelowLowerLimit {
        /// The price that was validated.
        price: i64,
        /// The lower price limit (하한가).
        lower: i64,
    },

    /// Price is above the upper price limit (상한가 초과).
    ///
    /// This error occurs when an order price exceeds the maximum allowed price
    /// for the trading day. Such orders would be rejected by the exchange.
    #[error("price {price} is above upper limit {upper}")]
    AboveUpperLimit {
        /// The price that was validated.
        price: i64,
        /// The upper price limit (상한가).
        upper: i64,
    },
}

/// Price limits for a trading day (가격제한폭).
///
/// Represents the lower and upper price bounds for a stock on a given trading day.
/// All prices outside this range are rejected by the exchange.
///
/// # Fields
///
/// - `lower`: The minimum allowed price for the day (하한가)
/// - `upper`: The maximum allowed price for the day (상한가)
///
/// Both values are in KRW (Korean Won) as raw integers to avoid floating-point issues.
///
/// # Examples
///
/// ```
/// use krx_market::limits::PriceLimits;
///
/// let limits = PriceLimits::new(70_000, 130_000);
/// assert_eq!(limits.spread(), 60_000);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceLimits {
    /// Lower price limit (하한가) in KRW
    pub lower: i64,
    /// Upper price limit (상한가) in KRW
    pub upper: i64,
}

impl PriceLimits {
    /// Creates a new `PriceLimits` with the specified lower and upper bounds.
    ///
    /// # Arguments
    ///
    /// * `lower` - The lower price limit (하한가) in KRW
    /// * `upper` - The upper price limit (상한가) in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let limits = PriceLimits::new(70_000, 130_000);
    /// assert_eq!(limits.lower(), 70_000);
    /// assert_eq!(limits.upper(), 130_000);
    /// ```
    #[inline]
    pub const fn new(lower: i64, upper: i64) -> Self {
        Self { lower, upper }
    }

    /// Returns the lower price limit (하한가).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let limits = PriceLimits::new(70_000, 130_000);
    /// assert_eq!(limits.lower(), 70_000);
    /// ```
    #[inline]
    pub const fn lower(&self) -> i64 {
        self.lower
    }

    /// Returns the upper price limit (상한가).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let limits = PriceLimits::new(70_000, 130_000);
    /// assert_eq!(limits.upper(), 130_000);
    /// ```
    #[inline]
    pub const fn upper(&self) -> i64 {
        self.upper
    }

    /// Returns the spread between upper and lower limits.
    ///
    /// This represents the maximum possible price movement range for the day.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let limits = PriceLimits::new(70_000, 130_000);
    /// assert_eq!(limits.spread(), 60_000);
    /// ```
    #[inline]
    pub const fn spread(&self) -> i64 {
        self.upper - self.lower
    }

    /// Checks if a price is within the allowed trading range (inclusive).
    ///
    /// Returns `true` if `lower <= price <= upper`.
    ///
    /// # Arguments
    ///
    /// * `price` - The price to check in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let limits = PriceLimits::new(70_000, 130_000);
    ///
    /// assert!(limits.contains(70_000));   // At lower limit
    /// assert!(limits.contains(100_000));  // Within range
    /// assert!(limits.contains(130_000));  // At upper limit
    /// assert!(!limits.contains(69_999));  // Below lower limit
    /// assert!(!limits.contains(130_001)); // Above upper limit
    /// ```
    #[inline]
    pub const fn contains(&self, price: i64) -> bool {
        price >= self.lower && price <= self.upper
    }

    /// Checks if the limits are valid (lower <= upper).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::PriceLimits;
    ///
    /// let valid = PriceLimits::new(70_000, 130_000);
    /// assert!(valid.is_valid());
    ///
    /// let invalid = PriceLimits::new(130_000, 70_000);
    /// assert!(!invalid.is_valid());
    /// ```
    #[inline]
    pub const fn is_valid(&self) -> bool {
        self.lower <= self.upper
    }
}

impl std::fmt::Display for PriceLimits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{} ~ {}]", self.lower, self.upper)
    }
}

use crate::tick::{PriceRounding, snap_to_tick};

/// Calculates the daily price limits (가격제한폭) for a stock.
///
/// This function computes the lower (하한가) and upper (상한가) price limits
/// based on a reference price and limit percentage. The calculated limits are
/// then snapped to valid tick boundaries:
/// - Lower limit is snapped UP to ensure it's tradeable (conservative bound)
/// - Upper limit is snapped DOWN to ensure it's tradeable (conservative bound)
///
/// # Arguments
///
/// * `reference_price` - The reference price in KRW (typically previous close)
/// * `limit_pct` - The limit percentage as a decimal (e.g., 0.30 for ±30%)
///
/// # Returns
///
/// A `PriceLimits` struct with tick-aligned lower and upper bounds.
///
/// # Note on Cross-Tier Snapping
///
/// The tick size used for snapping is determined by the TARGET price (raw limit),
/// not the reference price. This is important when the limits cross tick tier
/// boundaries. For example:
/// - Reference price 50,000 KRW (tick=100)
/// - Lower limit 35,000 KRW will use tick=50 (not 100)
/// - Upper limit 65,000 KRW will use tick=100
///
/// # Examples
///
/// ```
/// use krx_market::limits::calculate_daily_limits;
///
/// // Standard case: reference=100,000, ±30%
/// let limits = calculate_daily_limits(100_000, 0.30);
/// assert_eq!(limits.lower(), 70_000);
/// assert_eq!(limits.upper(), 130_000);
///
/// // Cross-tier case: reference=53,000, ±30%
/// let limits = calculate_daily_limits(53_000, 0.30);
/// assert_eq!(limits.lower(), 37_100);
/// assert_eq!(limits.upper(), 68_900);
///
/// // Using historical ±15% limit
/// let limits = calculate_daily_limits(100_000, 0.15);
/// assert_eq!(limits.lower(), 85_000);
/// assert_eq!(limits.upper(), 115_000);
/// ```
#[inline]
pub fn calculate_daily_limits(reference_price: i64, limit_pct: f64) -> PriceLimits {
    let raw_lower = (reference_price as f64 * (1.0 - limit_pct)).round() as i64;
    let raw_upper = (reference_price as f64 * (1.0 + limit_pct)).round() as i64;

    let snapped_lower = snap_to_tick(raw_lower, PriceRounding::Up);
    let snapped_upper = snap_to_tick(raw_upper, PriceRounding::Down);

    PriceLimits::new(snapped_lower, snapped_upper)
}

/// Validates that a price is within the allowed trading limits.
///
/// This function checks whether a given price falls within the lower and upper
/// price limits (inclusive). Orders with prices outside the limits would be
/// rejected by the KRX exchange.
///
/// # Arguments
///
/// * `price` - The price to validate in KRW
/// * `limits` - The price limits for the trading day
///
/// # Returns
///
/// * `Ok(())` - If the price is within the limits (lower <= price <= upper)
/// * `Err(LimitError::BelowLowerLimit)` - If the price is below the lower limit
/// * `Err(LimitError::AboveUpperLimit)` - If the price is above the upper limit
///
/// # Examples
///
/// ```
/// use krx_market::limits::{PriceLimits, validate_within_limits, LimitError};
///
/// let limits = PriceLimits::new(70_000, 130_000);
///
/// // Price within limits
/// assert!(validate_within_limits(100_000, &limits).is_ok());
/// assert!(validate_within_limits(70_000, &limits).is_ok());  // At lower bound
/// assert!(validate_within_limits(130_000, &limits).is_ok()); // At upper bound
///
/// // Price below lower limit
/// assert!(matches!(
///     validate_within_limits(69_000, &limits),
///     Err(LimitError::BelowLowerLimit { price: 69_000, lower: 70_000 })
/// ));
///
/// // Price above upper limit
/// assert!(matches!(
///     validate_within_limits(131_000, &limits),
///     Err(LimitError::AboveUpperLimit { price: 131_000, upper: 130_000 })
/// ));
/// ```
#[inline]
pub fn validate_within_limits(price: i64, limits: &PriceLimits) -> Result<(), LimitError> {
    if price < limits.lower {
        return Err(LimitError::BelowLowerLimit {
            price,
            lower: limits.lower,
        });
    }
    if price > limits.upper {
        return Err(LimitError::AboveUpperLimit {
            price,
            upper: limits.upper,
        });
    }
    Ok(())
}

/// Returns the price limit percentage for a given date (YYYYMMDD format).
///
/// Korean stock markets had different daily price limits at different times:
/// - Before 2015-06-15: ±15%
/// - From 2015-06-15: ±30%
///
/// This function is critical for accurate historical backtesting, as applying
/// the wrong limit percentage would result in incorrect trade rejections or
/// acceptances at price boundaries.
///
/// # Arguments
///
/// * `date` - The trading date in YYYYMMDD integer format (e.g., 20250101 for Jan 1, 2025)
///
/// # Returns
///
/// The price limit percentage as a decimal:
/// - `0.15` for dates before 2015-06-15 (15% limit)
/// - `0.30` for dates from 2015-06-15 onwards (30% limit)
///
/// # Examples
///
/// ```
/// use krx_market::limits::get_limit_pct_for_date;
///
/// // Day before the change
/// assert_eq!(get_limit_pct_for_date(20150614), 0.15);
///
/// // The day of the change (inclusive)
/// assert_eq!(get_limit_pct_for_date(20150615), 0.30);
/// ```
#[inline]
pub fn get_limit_pct_for_date(date: i32) -> f64 {
    if date < 20150615 { 0.15 } else { 0.30 }
}

/// Source of the reference price used for daily limit calculation (기준가 결정 방식).
///
/// The reference price determines the base from which daily price limits are calculated.
/// While typically the previous day's closing price, there are several scenarios where
/// a different reference is used:
///
/// # Variants
///
/// - **`PrevClose`**: Standard case - previous trading day's closing price (전일 종가)
/// - **`AdjustedForCA`**: Corporate action (권리락, 배당락) adjusted price
/// - **`IPOPrice`**: Initial public offering price for newly listed stocks (신규상장가)
/// - **`ReopenAfterHalt`**: First trading day after a trading halt (거래정지 해제)
///
/// # Examples
///
/// ```
/// use krx_market::limits::ReferencePriceSource;
///
/// // Standard case: use previous close
/// let source = ReferencePriceSource::PrevClose;
/// assert!(source.is_prev_close());
///
/// // Corporate action: stock split 1:2 (adjustment factor 0.5)
/// let adjusted = ReferencePriceSource::AdjustedForCA { adjustment_factor: 0.5 };
/// assert!(adjusted.is_corporate_action());
/// assert_eq!(adjusted.adjustment_factor(), Some(0.5));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReferencePriceSource {
    /// Previous trading day's closing price (전일 종가).
    ///
    /// This is the standard reference for most trading days. The closing price
    /// from the most recent trading session is used as the base for calculating
    /// the next day's price limits.
    PrevClose,

    /// Adjusted price due to corporate action (권리락, 배당락).
    ///
    /// When a stock undergoes a corporate action (split, dividend, rights issue),
    /// the reference price is adjusted by the given factor to maintain economic
    /// equivalence. This prevents artificial limit hits on ex-dates.
    ///
    /// # Examples
    ///
    /// - Stock split 2:1 → `adjustment_factor = 0.5`
    /// - Stock split 10:1 → `adjustment_factor = 0.1`
    /// - Reverse split 1:10 → `adjustment_factor = 10.0`
    /// - Cash dividend of 1000 KRW on 50000 KRW stock → `adjustment_factor = 0.98`
    AdjustedForCA {
        /// Multiplier applied to prev close to get adjusted reference.
        /// For a 2:1 stock split, this would be 0.5.
        adjustment_factor: f64,
    },

    /// IPO price for newly listed stocks (신규상장가/공모가).
    ///
    /// For the first trading day of a newly listed stock, the IPO price
    /// (공모가) is used as the reference instead of a previous close,
    /// since no prior trading history exists.
    IPOPrice,

    /// First trading day after a trading halt (거래정지 해제).
    ///
    /// After a stock has been halted from trading (e.g., due to pending
    /// material information, regulatory action, or suspension), the
    /// reopening price determination follows special rules defined by KRX.
    ReopenAfterHalt,
}

impl ReferencePriceSource {
    /// Returns `true` if this is the standard previous close reference.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// assert!(ReferencePriceSource::PrevClose.is_prev_close());
    /// assert!(!ReferencePriceSource::IPOPrice.is_prev_close());
    /// ```
    #[inline]
    pub const fn is_prev_close(&self) -> bool {
        matches!(self, Self::PrevClose)
    }

    /// Returns `true` if this is a corporate action adjusted reference.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// let ca = ReferencePriceSource::AdjustedForCA { adjustment_factor: 0.5 };
    /// assert!(ca.is_corporate_action());
    /// assert!(!ReferencePriceSource::PrevClose.is_corporate_action());
    /// ```
    #[inline]
    pub const fn is_corporate_action(&self) -> bool {
        matches!(self, Self::AdjustedForCA { .. })
    }

    /// Returns `true` if this is an IPO price reference.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// assert!(ReferencePriceSource::IPOPrice.is_ipo());
    /// assert!(!ReferencePriceSource::PrevClose.is_ipo());
    /// ```
    #[inline]
    pub const fn is_ipo(&self) -> bool {
        matches!(self, Self::IPOPrice)
    }

    /// Returns `true` if this is a reopen after halt reference.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// assert!(ReferencePriceSource::ReopenAfterHalt.is_reopen_after_halt());
    /// assert!(!ReferencePriceSource::PrevClose.is_reopen_after_halt());
    /// ```
    #[inline]
    pub const fn is_reopen_after_halt(&self) -> bool {
        matches!(self, Self::ReopenAfterHalt)
    }

    /// Returns the adjustment factor if this is a corporate action source.
    ///
    /// Returns `Some(factor)` for `AdjustedForCA` variant, `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// let ca = ReferencePriceSource::AdjustedForCA { adjustment_factor: 0.5 };
    /// assert_eq!(ca.adjustment_factor(), Some(0.5));
    ///
    /// assert_eq!(ReferencePriceSource::PrevClose.adjustment_factor(), None);
    /// ```
    #[inline]
    pub fn adjustment_factor(&self) -> Option<f64> {
        match self {
            Self::AdjustedForCA { adjustment_factor } => Some(*adjustment_factor),
            _ => None,
        }
    }

    /// Returns the Korean name for this reference price source.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::limits::ReferencePriceSource;
    ///
    /// assert_eq!(ReferencePriceSource::PrevClose.korean_name(), "전일 종가");
    /// assert_eq!(ReferencePriceSource::IPOPrice.korean_name(), "공모가");
    /// ```
    pub fn korean_name(&self) -> &'static str {
        match self {
            Self::PrevClose => "전일 종가",
            Self::AdjustedForCA { .. } => "권리락 조정가",
            Self::IPOPrice => "공모가",
            Self::ReopenAfterHalt => "거래정지 해제가",
        }
    }
}

impl std::fmt::Display for ReferencePriceSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PrevClose => write!(f, "PrevClose"),
            Self::AdjustedForCA { adjustment_factor } => {
                write!(f, "AdjustedForCA(factor={})", adjustment_factor)
            }
            Self::IPOPrice => write!(f, "IPOPrice"),
            Self::ReopenAfterHalt => write!(f, "ReopenAfterHalt"),
        }
    }
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;

    #[test]
    fn test_price_limits_new() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert_eq!(limits.lower, 70_000);
        assert_eq!(limits.upper, 130_000);
    }

    #[test]
    fn test_price_limits_accessors() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert_eq!(limits.lower(), 70_000);
        assert_eq!(limits.upper(), 130_000);
    }

    #[test]
    fn test_price_limits_spread() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert_eq!(limits.spread(), 60_000);

        // Edge case: equal limits
        let zero_spread = PriceLimits::new(100_000, 100_000);
        assert_eq!(zero_spread.spread(), 0);
    }

    #[test]
    fn test_price_limits_contains() {
        let limits = PriceLimits::new(70_000, 130_000);

        // Within range
        assert!(limits.contains(70_000)); // Lower bound (inclusive)
        assert!(limits.contains(100_000)); // Middle
        assert!(limits.contains(130_000)); // Upper bound (inclusive)

        // Outside range
        assert!(!limits.contains(69_999)); // Just below
        assert!(!limits.contains(130_001)); // Just above
        assert!(!limits.contains(0)); // Far below
        assert!(!limits.contains(1_000_000)); // Far above
    }

    #[test]
    fn test_price_limits_is_valid() {
        // Valid limits
        let valid = PriceLimits::new(70_000, 130_000);
        assert!(valid.is_valid());

        // Equal limits are valid
        let equal = PriceLimits::new(100_000, 100_000);
        assert!(equal.is_valid());

        // Invalid limits (lower > upper)
        let invalid = PriceLimits::new(130_000, 70_000);
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_price_limits_derive_traits() {
        let limits = PriceLimits::new(70_000, 130_000);

        // Test Clone
        let cloned = limits;
        assert_eq!(limits, cloned);

        // Test Copy (implicit by value assignment)
        let copied = limits;
        assert_eq!(limits, copied);

        // Test Debug
        let debug_str = format!("{:?}", limits);
        assert!(debug_str.contains("70000"));
        assert!(debug_str.contains("130000"));

        // Test PartialEq and Eq
        let same = PriceLimits::new(70_000, 130_000);
        let different = PriceLimits::new(80_000, 120_000);
        assert_eq!(limits, same);
        assert_ne!(limits, different);
    }

    #[test]
    fn test_price_limits_display() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert_eq!(format!("{}", limits), "[70000 ~ 130000]");
    }

    #[test]
    fn test_price_limits_real_world_example() {
        // Samsung Electronics (005930) example:
        // Reference price: 70,000 KRW
        // ±30% limit: 49,000 ~ 91,000 KRW
        let samsung_limits = PriceLimits::new(49_000, 91_000);

        assert!(samsung_limits.is_valid());
        assert!(samsung_limits.contains(70_000)); // Reference price
        assert!(samsung_limits.contains(49_000)); // Limit down
        assert!(samsung_limits.contains(91_000)); // Limit up
        assert!(!samsung_limits.contains(48_999)); // Below limit down
        assert!(!samsung_limits.contains(91_001)); // Above limit up
    }

    #[test]
    fn test_limit_pct_early_date() {
        assert_eq!(get_limit_pct_for_date(20100101), 0.15);
    }

    #[test]
    fn test_limit_pct_day_before_change() {
        assert_eq!(get_limit_pct_for_date(20150614), 0.15);
    }

    #[test]
    fn test_limit_pct_transition_date() {
        assert_eq!(get_limit_pct_for_date(20150615), 0.30);
    }

    #[test]
    fn test_limit_pct_current_date() {
        assert_eq!(get_limit_pct_for_date(20250101), 0.30);
    }

    #[test]
    fn test_reference_price_source_variants() {
        let prev_close = ReferencePriceSource::PrevClose;
        let adjusted = ReferencePriceSource::AdjustedForCA {
            adjustment_factor: 0.5,
        };
        let ipo = ReferencePriceSource::IPOPrice;
        let reopen = ReferencePriceSource::ReopenAfterHalt;

        assert_ne!(prev_close, adjusted);
        assert_ne!(prev_close, ipo);
        assert_ne!(prev_close, reopen);
        assert_ne!(adjusted, ipo);
        assert_ne!(adjusted, reopen);
        assert_ne!(ipo, reopen);
    }

    #[test]
    fn test_reference_price_source_derive_traits() {
        let source = ReferencePriceSource::PrevClose;
        let cloned = source;
        assert_eq!(source, cloned);

        let copied = source;
        assert_eq!(source, copied);

        assert_eq!(
            format!("{:?}", ReferencePriceSource::PrevClose),
            "PrevClose"
        );
        assert_eq!(format!("{:?}", ReferencePriceSource::IPOPrice), "IPOPrice");
        assert_eq!(
            format!("{:?}", ReferencePriceSource::ReopenAfterHalt),
            "ReopenAfterHalt"
        );

        let debug_ca = format!(
            "{:?}",
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
        );
        assert!(debug_ca.contains("AdjustedForCA"));
        assert!(debug_ca.contains("0.5"));

        assert_eq!(
            ReferencePriceSource::PrevClose,
            ReferencePriceSource::PrevClose
        );
        assert_eq!(
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            },
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
        );
    }

    #[test]
    fn test_reference_price_source_adjusted_for_ca() {
        let split_2_1 = ReferencePriceSource::AdjustedForCA {
            adjustment_factor: 0.5,
        };
        let split_10_1 = ReferencePriceSource::AdjustedForCA {
            adjustment_factor: 0.1,
        };
        let reverse_1_10 = ReferencePriceSource::AdjustedForCA {
            adjustment_factor: 10.0,
        };

        assert!(split_2_1.is_corporate_action());
        assert!(split_10_1.is_corporate_action());
        assert!(reverse_1_10.is_corporate_action());

        assert_eq!(split_2_1.adjustment_factor(), Some(0.5));
        assert_eq!(split_10_1.adjustment_factor(), Some(0.1));
        assert_eq!(reverse_1_10.adjustment_factor(), Some(10.0));

        assert_ne!(split_2_1, split_10_1);
    }

    #[test]
    fn test_reference_price_source_helper_methods() {
        assert!(ReferencePriceSource::PrevClose.is_prev_close());
        assert!(!ReferencePriceSource::IPOPrice.is_prev_close());
        assert!(!ReferencePriceSource::ReopenAfterHalt.is_prev_close());
        assert!(
            !ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
            .is_prev_close()
        );

        assert!(!ReferencePriceSource::PrevClose.is_corporate_action());
        assert!(!ReferencePriceSource::IPOPrice.is_corporate_action());
        assert!(!ReferencePriceSource::ReopenAfterHalt.is_corporate_action());
        assert!(
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
            .is_corporate_action()
        );

        assert!(!ReferencePriceSource::PrevClose.is_ipo());
        assert!(ReferencePriceSource::IPOPrice.is_ipo());
        assert!(!ReferencePriceSource::ReopenAfterHalt.is_ipo());
        assert!(
            !ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
            .is_ipo()
        );

        assert!(!ReferencePriceSource::PrevClose.is_reopen_after_halt());
        assert!(!ReferencePriceSource::IPOPrice.is_reopen_after_halt());
        assert!(ReferencePriceSource::ReopenAfterHalt.is_reopen_after_halt());
        assert!(
            !ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
            .is_reopen_after_halt()
        );

        assert_eq!(ReferencePriceSource::PrevClose.adjustment_factor(), None);
        assert_eq!(ReferencePriceSource::IPOPrice.adjustment_factor(), None);
        assert_eq!(
            ReferencePriceSource::ReopenAfterHalt.adjustment_factor(),
            None
        );
        assert_eq!(
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.75
            }
            .adjustment_factor(),
            Some(0.75)
        );
    }

    #[test]
    fn test_reference_price_source_korean_name() {
        assert_eq!(ReferencePriceSource::PrevClose.korean_name(), "전일 종가");
        assert_eq!(
            ReferencePriceSource::AdjustedForCA {
                adjustment_factor: 0.5
            }
            .korean_name(),
            "권리락 조정가"
        );
        assert_eq!(ReferencePriceSource::IPOPrice.korean_name(), "공모가");
        assert_eq!(
            ReferencePriceSource::ReopenAfterHalt.korean_name(),
            "거래정지 해제가"
        );
    }

    #[test]
    fn test_reference_price_source_display() {
        assert_eq!(format!("{}", ReferencePriceSource::PrevClose), "PrevClose");
        assert_eq!(format!("{}", ReferencePriceSource::IPOPrice), "IPOPrice");
        assert_eq!(
            format!("{}", ReferencePriceSource::ReopenAfterHalt),
            "ReopenAfterHalt"
        );
        assert_eq!(
            format!(
                "{}",
                ReferencePriceSource::AdjustedForCA {
                    adjustment_factor: 0.5
                }
            ),
            "AdjustedForCA(factor=0.5)"
        );
    }

    #[test]
    fn test_calculate_daily_limits_standard_case() {
        let limits = calculate_daily_limits(100_000, 0.30);
        assert_eq!(limits.lower(), 70_000);
        assert_eq!(limits.upper(), 130_000);
    }

    #[test]
    fn test_calculate_daily_limits_tick_aligned() {
        let limits = calculate_daily_limits(53_000, 0.30);
        assert_eq!(limits.lower(), 37_100);
        assert_eq!(limits.upper(), 68_900);
    }

    #[test]
    fn test_calculate_daily_limits_cross_tier_snapping() {
        let limits = calculate_daily_limits(50_000, 0.30);
        assert_eq!(limits.lower(), 35_000);
        assert_eq!(limits.upper(), 65_000);
    }

    // ==========================================================================
    // TASK-107: validate_within_limits tests
    // ==========================================================================

    #[test]
    fn test_validate_within_limits_ok() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert!(validate_within_limits(100_000, &limits).is_ok());
    }

    #[test]
    fn test_validate_within_limits_below_lower() {
        let limits = PriceLimits::new(70_000, 130_000);
        let result = validate_within_limits(69_000, &limits);
        assert!(matches!(
            result,
            Err(LimitError::BelowLowerLimit {
                price: 69_000,
                lower: 70_000
            })
        ));
    }

    #[test]
    fn test_validate_within_limits_above_upper() {
        let limits = PriceLimits::new(70_000, 130_000);
        let result = validate_within_limits(131_000, &limits);
        assert!(matches!(
            result,
            Err(LimitError::AboveUpperLimit {
                price: 131_000,
                upper: 130_000
            })
        ));
    }

    #[test]
    fn test_validate_within_limits_at_boundaries() {
        let limits = PriceLimits::new(70_000, 130_000);
        assert!(validate_within_limits(70_000, &limits).is_ok());
        assert!(validate_within_limits(130_000, &limits).is_ok());
    }

    #[test]
    fn test_limit_error_display() {
        let below_err = LimitError::BelowLowerLimit {
            price: 69_000,
            lower: 70_000,
        };
        assert_eq!(
            format!("{}", below_err),
            "price 69000 is below lower limit 70000"
        );

        let above_err = LimitError::AboveUpperLimit {
            price: 131_000,
            upper: 130_000,
        };
        assert_eq!(
            format!("{}", above_err),
            "price 131000 is above upper limit 130000"
        );
    }

    #[test]
    fn test_limit_error_derive_traits() {
        let err = LimitError::BelowLowerLimit {
            price: 69_000,
            lower: 70_000,
        };

        let cloned = err;
        assert_eq!(err, cloned);

        let copied = err;
        assert_eq!(err, copied);

        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("BelowLowerLimit"));
        assert!(debug_str.contains("69000"));
        assert!(debug_str.contains("70000"));
    }
}
