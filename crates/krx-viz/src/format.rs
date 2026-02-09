//! Korean localization formatting utilities
//!
//! This module provides formatting functions for Korean stock market visualization:
//! - Currency amounts with Korean units (조, 억, 만)
//! - Date formatting in Korean (년/월/일) and ISO formats
//! - Percentage formatting with configurable decimal places
//! - Number formatting with comma separators
//!
//! # Rounding Policy
//! Uses Rust default float formatting (adequate for display purposes):
//! - 조/억 units: 1 decimal place
//! - 만 unit: integer only
//! - Small amounts: full precision with commas
//! - Percentages: caller-specified decimal places
//!
//! # Examples
//!
//! ```
//! use krx_viz::format::{format_krw, format_date_kr, format_percent};
//!
//! // Korean Won formatting
//! assert_eq!(format_krw(1_500_000_000_000), "₩1.5조");
//! assert_eq!(format_krw(150_000_000), "₩1.5억");
//! assert_eq!(format_krw(25_000_000), "₩2500만");
//!
//! // Korean date formatting
//! assert_eq!(format_date_kr(20251230), "2025년 12월 30일");
//!
//! // Percentage formatting
//! assert_eq!(format_percent(0.1523, 2), "15.23%");
//! ```

use crate::error::{VizError, VizResult};

/// Validated trading date in YYYYMMDD format
///
/// Ensures date is within valid range and has valid month/day components.
/// Uses chrono for proper calendar validation (handles leap years, month lengths, etc.).
///
/// # Examples
///
/// ```
/// use krx_viz::format::TradingDate;
///
/// // Valid date
/// let date = TradingDate::try_new(20251230).unwrap();
/// assert_eq!(date.as_i32(), 20251230);
/// assert_eq!(date.components(), (2025, 12, 30));
///
/// // Invalid date (Feb 30 doesn't exist)
/// assert!(TradingDate::try_new(20250230).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TradingDate(i32);

impl TradingDate {
    /// Creates a new TradingDate with validation
    ///
    /// # Arguments
    /// * `date` - Date in YYYYMMDD format (e.g., 20251230)
    ///
    /// # Errors
    /// Returns `VizError::InvalidDate` if the date is not a valid calendar date.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_viz::format::TradingDate;
    ///
    /// // Valid dates
    /// assert!(TradingDate::try_new(20251230).is_ok());
    /// assert!(TradingDate::try_new(20240229).is_ok()); // 2024 is leap year
    ///
    /// // Invalid dates
    /// assert!(TradingDate::try_new(20250229).is_err()); // 2025 is not leap year
    /// assert!(TradingDate::try_new(20251301).is_err()); // Month 13 doesn't exist
    /// assert!(TradingDate::try_new(20251232).is_err()); // Day 32 doesn't exist
    /// ```
    pub fn try_new(date: i32) -> VizResult<Self> {
        let year = date / 10000;
        let month = ((date % 10000) / 100) as u32;
        let day = (date % 100) as u32;

        // Use chrono for proper calendar validation
        chrono::NaiveDate::from_ymd_opt(year, month, day).ok_or(VizError::InvalidDate { date })?;

        Ok(Self(date))
    }

    /// Returns the raw i32 value
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_viz::format::TradingDate;
    ///
    /// let date = TradingDate::try_new(20251230).unwrap();
    /// assert_eq!(date.as_i32(), 20251230);
    /// ```
    #[inline]
    pub fn as_i32(&self) -> i32 {
        self.0
    }

    /// Returns (year, month, day) tuple
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_viz::format::TradingDate;
    ///
    /// let date = TradingDate::try_new(20251230).unwrap();
    /// assert_eq!(date.components(), (2025, 12, 30));
    /// ```
    #[inline]
    pub fn components(&self) -> (i32, u32, u32) {
        let year = self.0 / 10000;
        let month = ((self.0 % 10000) / 100) as u32;
        let day = (self.0 % 100) as u32;
        (year, month, day)
    }
}

/// Formats KRW amount with Korean units (조, 억, 만)
///
/// # Formatting Rules
/// - >= 1조 (1 trillion): X.X조 with 1 decimal place
/// - >= 1억 (100 million): X.X억 with 1 decimal place
/// - >= 1만 (10 thousand): X만 as integer
/// - < 1만: Full number with comma separators
///
/// # Arguments
/// * `amount` - Amount in Korean Won (KRW)
///
/// # Examples
///
/// ```
/// use krx_viz::format::format_krw;
///
/// // 조 (trillion) unit
/// assert_eq!(format_krw(1_500_000_000_000), "₩1.5조");
/// assert_eq!(format_krw(1_000_000_000_000), "₩1조");
///
/// // 억 (100 million) unit
/// assert_eq!(format_krw(150_000_000), "₩1.5억");
/// assert_eq!(format_krw(100_000_000), "₩1억");
///
/// // 만 (10 thousand) unit
/// assert_eq!(format_krw(25_000_000), "₩2500만");
/// assert_eq!(format_krw(10_000), "₩1만");
///
/// // Small amounts with commas
/// assert_eq!(format_krw(5_000), "₩5,000");
/// assert_eq!(format_krw(123), "₩123");
///
/// // Negative amounts
/// assert_eq!(format_krw(-18_500_000), "-₩1850만");
/// assert_eq!(format_krw(-150_000_000), "-₩1.5억");
/// ```
pub fn format_krw(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let abs_amount = amount.abs();

    match abs_amount {
        // 조 (trillion) - 1,000,000,000,000
        n if n >= 1_000_000_000_000 => {
            let trillions = abs_amount as f64 / 1_000_000_000_000.0;
            if trillions.fract() == 0.0 {
                format!("{}₩{}조", sign, trillions as i64)
            } else {
                format!("{}₩{:.1}조", sign, trillions)
            }
        }
        // 억 (100 million) - 100,000,000
        n if n >= 100_000_000 => {
            let billions = abs_amount as f64 / 100_000_000.0;
            if billions.fract() == 0.0 {
                format!("{}₩{}억", sign, billions as i64)
            } else {
                let truncated = (billions * 10.0).floor() / 10.0;
                format!("{}₩{:.1}억", sign, truncated)
            }
        }
        // 만 (10 thousand) - 10,000
        n if n >= 10_000 => {
            let ten_thousands = abs_amount / 10_000;
            format!("{}₩{}만", sign, ten_thousands)
        }
        // Small amounts with commas
        _ => format!("{}₩{}", sign, format_with_commas(abs_amount)),
    }
}

/// Formats number with comma separators
///
/// Handles both positive and negative numbers correctly.
/// Sign is prepended for negative numbers.
///
/// # Arguments
/// * `n` - The number to format
///
/// # Examples
///
/// ```
/// use krx_viz::format::format_with_commas;
///
/// assert_eq!(format_with_commas(1234567), "1,234,567");
/// assert_eq!(format_with_commas(1000), "1,000");
/// assert_eq!(format_with_commas(999), "999");
/// assert_eq!(format_with_commas(-1234567), "-1,234,567");
/// assert_eq!(format_with_commas(0), "0");
/// ```
pub fn format_with_commas(n: i64) -> String {
    let abs_val = n.abs();
    let s = abs_val.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    let formatted: String = result.chars().rev().collect();
    if n < 0 {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

/// Formats percentage with specified decimal places
///
/// Converts a decimal ratio to percentage string with the specified precision.
///
/// # Arguments
/// * `value` - Ratio value (e.g., 0.15 for 15%)
/// * `decimals` - Number of decimal places in output
///
/// # Examples
///
/// ```
/// use krx_viz::format::format_percent;
///
/// assert_eq!(format_percent(0.1523, 2), "15.23%");
/// assert_eq!(format_percent(-0.05, 1), "-5.0%");
/// assert_eq!(format_percent(1.0, 0), "100%");
/// assert_eq!(format_percent(0.0, 1), "0.0%");
/// ```
pub fn format_percent(value: f64, decimals: usize) -> String {
    format!("{:.decimals$}%", value * 100.0, decimals = decimals)
}

/// Formats date from YYYYMMDD i32 to Korean format
///
/// # Arguments
/// * `date` - Date in YYYYMMDD format
///
/// # Examples
///
/// ```
/// use krx_viz::format::format_date_kr;
///
/// assert_eq!(format_date_kr(20251230), "2025년 12월 30일");
/// assert_eq!(format_date_kr(20240101), "2024년 1월 1일");
/// ```
pub fn format_date_kr(date: i32) -> String {
    let year = date / 10000;
    let month = (date % 10000) / 100;
    let day = date % 100;
    format!("{}년 {}월 {}일", year, month, day)
}

/// Formats date from YYYYMMDD i32 to ISO format (YYYY-MM-DD)
///
/// # Arguments
/// * `date` - Date in YYYYMMDD format
///
/// # Examples
///
/// ```
/// use krx_viz::format::format_date_iso;
///
/// assert_eq!(format_date_iso(20251230), "2025-12-30");
/// assert_eq!(format_date_iso(20240101), "2024-01-01");
/// ```
pub fn format_date_iso(date: i32) -> String {
    let year = date / 10000;
    let month = (date % 10000) / 100;
    let day = date % 100;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

/// Parses and validates YYYYMMDD i32 to (year, month, day) tuple
///
/// Uses chrono for proper calendar validation.
///
/// # Arguments
/// * `date` - Date in YYYYMMDD format
///
/// # Errors
/// Returns `VizError::InvalidDate` if date format is invalid.
///
/// # Note
/// Input series must be sorted in ascending date order for chart functions.
///
/// # Examples
///
/// ```
/// use krx_viz::format::parse_date;
///
/// // Valid date
/// let (year, month, day) = parse_date(20251230).unwrap();
/// assert_eq!((year, month, day), (2025, 12, 30));
///
/// // Invalid date
/// assert!(parse_date(20251301).is_err()); // Month 13
/// assert!(parse_date(20250230).is_err()); // Feb 30
/// ```
pub fn parse_date(date: i32) -> VizResult<(i32, u32, u32)> {
    let trading_date = TradingDate::try_new(date)?;
    Ok(trading_date.components())
}

/// Legacy parse_date that returns tuple without validation
///
/// Use `parse_date` for validated parsing.
/// This function is provided for backward compatibility and cases where
/// validation has already been performed upstream.
///
/// # Arguments
/// * `date` - Date in YYYYMMDD format
///
/// # Examples
///
/// ```
/// use krx_viz::format::parse_date_unchecked;
///
/// let (year, month, day) = parse_date_unchecked(20251230);
/// assert_eq!((year, month, day), (2025, 12, 30));
///
/// // Note: Does NOT validate - invalid dates are parsed literally
/// let (y, m, d) = parse_date_unchecked(20251399);
/// assert_eq!((y, m, d), (2025, 13, 99));
/// ```
#[inline]
pub fn parse_date_unchecked(date: i32) -> (i32, u32, u32) {
    let year = date / 10000;
    let month = ((date % 10000) / 100) as u32;
    let day = (date % 100) as u32;
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test 1: test_format_krw_trillions - 조 unit formatting
    #[test]
    fn test_format_krw_trillions() {
        // Exact trillion
        assert_eq!(format_krw(1_000_000_000_000), "₩1조");
        assert_eq!(format_krw(2_000_000_000_000), "₩2조");

        // Trillion with decimals
        assert_eq!(format_krw(1_500_000_000_000), "₩1.5조");
        assert_eq!(format_krw(2_300_000_000_000), "₩2.3조");

        // Large trillions
        assert_eq!(format_krw(10_000_000_000_000), "₩10조");
        assert_eq!(format_krw(15_500_000_000_000), "₩15.5조");
    }

    // Test 2: test_format_krw_billions - 억 unit formatting
    #[test]
    fn test_format_krw_billions() {
        // Exact 억
        assert_eq!(format_krw(100_000_000), "₩1억");
        assert_eq!(format_krw(500_000_000), "₩5억");

        // 억 with decimals
        assert_eq!(format_krw(150_000_000), "₩1.5억");
        assert_eq!(format_krw(230_000_000), "₩2.3억");

        // Multiple 억
        assert_eq!(format_krw(1_000_000_000), "₩10억");
        assert_eq!(format_krw(9_999_000_000), "₩99.9억");
    }

    // Test 3: test_format_krw_ten_thousands - 만 unit formatting
    #[test]
    fn test_format_krw_ten_thousands() {
        assert_eq!(format_krw(10_000), "₩1만");
        assert_eq!(format_krw(50_000), "₩5만");
        assert_eq!(format_krw(100_000), "₩10만");
        assert_eq!(format_krw(1_000_000), "₩100만");
        assert_eq!(format_krw(25_000_000), "₩2500만");
        assert_eq!(format_krw(99_990_000), "₩9999만");
    }

    // Test 4: test_format_krw_small - comma formatting for small amounts
    #[test]
    fn test_format_krw_small() {
        assert_eq!(format_krw(0), "₩0");
        assert_eq!(format_krw(1), "₩1");
        assert_eq!(format_krw(100), "₩100");
        assert_eq!(format_krw(1_000), "₩1,000");
        assert_eq!(format_krw(5_000), "₩5,000");
        assert_eq!(format_krw(9_999), "₩9,999");
    }

    // Test 5: test_format_krw_negative - negative number handling
    #[test]
    fn test_format_krw_negative() {
        assert_eq!(format_krw(-1_500_000_000_000), "-₩1.5조");
        assert_eq!(format_krw(-150_000_000), "-₩1.5억");
        assert_eq!(format_krw(-18_500_000), "-₩1850만");
        assert_eq!(format_krw(-5_000), "-₩5,000");
        assert_eq!(format_krw(-100), "-₩100");
    }

    // Test 6: test_format_with_commas_negative - sign handling fix
    #[test]
    fn test_format_with_commas_negative() {
        assert_eq!(format_with_commas(0), "0");
        assert_eq!(format_with_commas(1), "1");
        assert_eq!(format_with_commas(1000), "1,000");
        assert_eq!(format_with_commas(1234567), "1,234,567");
        assert_eq!(format_with_commas(-1), "-1");
        assert_eq!(format_with_commas(-1000), "-1,000");
        assert_eq!(format_with_commas(-1234567), "-1,234,567");
    }

    // Test 7: test_format_percent - percentage conversion
    #[test]
    fn test_format_percent() {
        assert_eq!(format_percent(0.1523, 2), "15.23%");
        assert_eq!(format_percent(-0.05, 1), "-5.0%");
        assert_eq!(format_percent(1.0, 0), "100%");
        assert_eq!(format_percent(0.0, 1), "0.0%");
        assert_eq!(format_percent(0.005, 2), "0.50%");
        assert_eq!(format_percent(-0.1234, 3), "-12.340%");
    }

    // Test 8: test_format_date_kr - Korean date format
    #[test]
    fn test_format_date_kr() {
        assert_eq!(format_date_kr(20251230), "2025년 12월 30일");
        assert_eq!(format_date_kr(20240101), "2024년 1월 1일");
        assert_eq!(format_date_kr(19991231), "1999년 12월 31일");
        assert_eq!(format_date_kr(20180504), "2018년 5월 4일");
    }

    // Test 9: test_format_date_iso - ISO date format
    #[test]
    fn test_format_date_iso() {
        assert_eq!(format_date_iso(20251230), "2025-12-30");
        assert_eq!(format_date_iso(20240101), "2024-01-01");
        assert_eq!(format_date_iso(19991231), "1999-12-31");
        assert_eq!(format_date_iso(20180504), "2018-05-04");
    }

    // Test 10: test_parse_date_valid - validated date parsing
    #[test]
    fn test_parse_date_valid() {
        // Standard date
        let result = parse_date(20251230);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), (2025, 12, 30));

        // Leap year
        let result = parse_date(20240229);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), (2024, 2, 29));

        // First day of year
        let result = parse_date(20250101);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), (2025, 1, 1));
    }

    // Test 11: test_parse_date_invalid - rejects invalid dates
    #[test]
    fn test_parse_date_invalid() {
        // Invalid month
        assert!(parse_date(20251301).is_err());
        assert!(parse_date(20250001).is_err());

        // Invalid day
        assert!(parse_date(20251232).is_err());
        assert!(parse_date(20251200).is_err());

        // Feb 29 on non-leap year
        assert!(parse_date(20250229).is_err());

        // Feb 30 never exists
        assert!(parse_date(20240230).is_err());

        // April 31 doesn't exist
        assert!(parse_date(20250431).is_err());
    }

    // Test 12: test_trading_date_validation - TradingDate::try_new edge cases
    #[test]
    fn test_trading_date_validation() {
        // Valid dates
        assert!(TradingDate::try_new(20251230).is_ok());
        assert!(TradingDate::try_new(20240229).is_ok()); // 2024 is leap year
        assert!(TradingDate::try_new(20000101).is_ok());

        // Invalid dates
        assert!(TradingDate::try_new(20250229).is_err()); // 2025 is not leap year
        assert!(TradingDate::try_new(20251301).is_err()); // Month 13
        assert!(TradingDate::try_new(20251232).is_err()); // Day 32
        assert!(TradingDate::try_new(0).is_err()); // Zero
        assert!(TradingDate::try_new(-20251230).is_err()); // Negative

        // Components test
        let date = TradingDate::try_new(20251230).unwrap();
        assert_eq!(date.as_i32(), 20251230);
        assert_eq!(date.components(), (2025, 12, 30));

        // Ordering test
        let date1 = TradingDate::try_new(20251229).unwrap();
        let date2 = TradingDate::try_new(20251230).unwrap();
        assert!(date1 < date2);
    }
}
