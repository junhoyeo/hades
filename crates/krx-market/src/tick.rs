//! KRX tick size rules for Korean stock market.
//!
//! Korean stocks trade at discrete price levels determined by tick tables.
//! The tick size varies based on the price level - lower-priced stocks have
//! smaller tick sizes to maintain reasonable percentage precision.
//!
//! # Tick Table (Source A - Default)
//!
//! | Price Range | Tick Size |
//! |-------------|-----------|
//! | < 1,000 KRW | 1 |
//! | < 5,000 KRW | 5 |
//! | < 10,000 KRW | 10 |
//! | < 50,000 KRW | 50 |
//! | < 100,000 KRW | 100 |
//! | < 500,000 KRW | 500 |
//! | >= 500,000 KRW | 1,000 |
//!
//! # Examples
//!
//! ```
//! use krx_market::tick::{tick_size_krw, snap_to_tick, PriceRounding, TickError};
//!
//! // Get tick size for various price levels
//! assert_eq!(tick_size_krw(500).unwrap(), 1);
//! assert_eq!(tick_size_krw(1000).unwrap(), 5);
//! assert_eq!(tick_size_krw(50000).unwrap(), 100);
//! assert_eq!(tick_size_krw(500000).unwrap(), 1000);
//!
//! // Snap prices to valid tick boundaries
//! assert_eq!(snap_to_tick(1003, PriceRounding::Down), 1000);
//! assert_eq!(snap_to_tick(1003, PriceRounding::Up), 1005);
//! assert_eq!(snap_to_tick(1003, PriceRounding::Nearest), 1005);
//! assert_eq!(snap_to_tick(1001, PriceRounding::Nearest), 1000);
//!
//! // Invalid prices return errors
//! assert!(matches!(tick_size_krw(0), Err(TickError::NonPositivePrice(0))));
//! assert!(matches!(tick_size_krw(-100), Err(TickError::NonPositivePrice(-100))));
//! ```

use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

/// Errors that can occur when working with tick sizes.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum TickError {
    /// Price must be positive (greater than 0).
    #[error("price must be positive, got {0}")]
    NonPositivePrice(i64),

    /// Price is not aligned to the valid tick size.
    #[error("price {price} is not aligned to tick size {tick}")]
    NotAligned {
        /// The price that was checked.
        price: i64,
        /// The tick size at that price level.
        tick: i64,
    },

    /// Arithmetic overflow occurred during calculation.
    #[error("arithmetic overflow during tick calculation")]
    Overflow,

    /// Failed to load tick table from configuration file.
    #[error("failed to load tick table from config: {0}")]
    ConfigLoadError(String),

    /// Invalid tick table configuration.
    #[error("invalid tick table: {0}")]
    InvalidTickTable(String),
}

/// A single tier in the tick table defining the tick size for a price range.
///
/// The threshold defines the upper bound (exclusive) of the price range.
/// For the last tier, the threshold can be set to `i64::MAX` to indicate
/// "and above".
///
/// # Examples
///
/// ```
/// use krx_market::tick::TickTier;
///
/// // Prices below 1000 have tick size 1
/// let tier = TickTier::new(1000, 1);
/// assert_eq!(tier.threshold(), 1000);
/// assert_eq!(tier.tick_size(), 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickTier {
    /// Upper bound (exclusive) of the price range for this tier.
    threshold: i64,
    /// Tick size for prices in this tier's range.
    tick_size: i64,
}

impl TickTier {
    /// Creates a new tick tier.
    ///
    /// # Arguments
    ///
    /// * `threshold` - Upper bound (exclusive) of the price range
    /// * `tick_size` - Tick size for prices below this threshold
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::tick::TickTier;
    ///
    /// let tier = TickTier::new(1000, 1);
    /// assert_eq!(tier.threshold(), 1000);
    /// assert_eq!(tier.tick_size(), 1);
    /// ```
    pub const fn new(threshold: i64, tick_size: i64) -> Self {
        Self {
            threshold,
            tick_size,
        }
    }

    /// Returns the threshold (upper bound, exclusive) for this tier.
    pub const fn threshold(&self) -> i64 {
        self.threshold
    }

    /// Returns the tick size for this tier.
    pub const fn tick_size(&self) -> i64 {
        self.tick_size
    }
}

/// A tick table containing all price tiers for determining tick sizes.
///
/// The tick table is data-driven and can be loaded from configuration files
/// to accommodate changes in KRX regulations without code modifications.
///
/// # Default Tick Table (Source A)
///
/// The default tick table uses Source A specification:
/// - <1000: tick=1
/// - <5000: tick=5
/// - <10000: tick=10
/// - <50000: tick=50
/// - <100000: tick=100
/// - <500000: tick=500
/// - >=500000: tick=1000
///
/// # Examples
///
/// ```
/// use krx_market::tick::TickTable;
///
/// let table = TickTable::default();
/// assert_eq!(table.tick_size(500).unwrap(), 1);
/// assert_eq!(table.tick_size(5000).unwrap(), 10);
/// assert_eq!(table.tick_size(1_000_000).unwrap(), 1000);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickTable {
    /// Tiers sorted by threshold in ascending order.
    /// The last tier should have threshold = i64::MAX for "and above".
    tiers: Vec<TickTier>,
    /// Effective date of this tick table (YYYYMMDD format).
    effective_from: i32,
}

impl TickTable {
    /// Creates a new tick table with the given tiers and effective date.
    ///
    /// # Arguments
    ///
    /// * `tiers` - Vector of tick tiers, must be sorted by threshold ascending
    /// * `effective_from` - Effective date in YYYYMMDD format
    ///
    /// # Errors
    ///
    /// Returns `TickError::InvalidTickTable` if:
    /// - Tiers vector is empty
    /// - Tiers are not sorted by threshold ascending
    /// - Tick sizes are not positive
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::tick::{TickTable, TickTier, TickError};
    ///
    /// let tiers = vec![
    ///     TickTier::new(1000, 1),
    ///     TickTier::new(i64::MAX, 5),
    /// ];
    /// let table = TickTable::new(tiers, 20250101).unwrap();
    /// assert_eq!(table.tick_size(500).unwrap(), 1);
    /// assert_eq!(table.tick_size(1500).unwrap(), 5);
    /// ```
    pub fn new(tiers: Vec<TickTier>, effective_from: i32) -> Result<Self, TickError> {
        if tiers.is_empty() {
            return Err(TickError::InvalidTickTable("tiers cannot be empty".into()));
        }

        // Validate tiers are sorted and have positive tick sizes
        for i in 0..tiers.len() {
            if tiers[i].tick_size <= 0 {
                return Err(TickError::InvalidTickTable(format!(
                    "tick size must be positive, got {} at tier {}",
                    tiers[i].tick_size, i
                )));
            }
            if i > 0 && tiers[i].threshold <= tiers[i - 1].threshold {
                return Err(TickError::InvalidTickTable(
                    "tiers must be sorted by threshold ascending".into(),
                ));
            }
        }

        Ok(Self {
            tiers,
            effective_from,
        })
    }

    /// Loads a tick table from a JSON configuration file.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the JSON configuration file
    ///
    /// # File Format
    ///
    /// ```json
    /// {
    ///   "tiers": [
    ///     {"threshold": 1000, "tick_size": 1},
    ///     {"threshold": 5000, "tick_size": 5}
    ///   ],
    ///   "effective_from": 20250101
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns `TickError::ConfigLoadError` if the file cannot be read or parsed.
    pub fn load_from_config(path: &Path) -> Result<Self, TickError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| TickError::ConfigLoadError(format!("failed to read file: {}", e)))?;

        let table: TickTable = serde_json::from_str(&content)
            .map_err(|e| TickError::ConfigLoadError(format!("failed to parse JSON: {}", e)))?;

        // Validate the loaded table
        if table.tiers.is_empty() {
            return Err(TickError::InvalidTickTable("tiers cannot be empty".into()));
        }

        for i in 0..table.tiers.len() {
            if table.tiers[i].tick_size <= 0 {
                return Err(TickError::InvalidTickTable(format!(
                    "tick size must be positive, got {} at tier {}",
                    table.tiers[i].tick_size, i
                )));
            }
            if i > 0 && table.tiers[i].threshold <= table.tiers[i - 1].threshold {
                return Err(TickError::InvalidTickTable(
                    "tiers must be sorted by threshold ascending".into(),
                ));
            }
        }

        Ok(table)
    }

    /// Returns the tick size for the given price.
    ///
    /// # Arguments
    ///
    /// * `price` - The price to look up (must be positive)
    ///
    /// # Returns
    ///
    /// The tick size for the given price level.
    ///
    /// # Errors
    ///
    /// Returns `TickError::NonPositivePrice` if price is <= 0.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::tick::TickTable;
    ///
    /// let table = TickTable::default();
    /// assert_eq!(table.tick_size(999).unwrap(), 1);
    /// assert_eq!(table.tick_size(1000).unwrap(), 5);
    /// assert_eq!(table.tick_size(4999).unwrap(), 5);
    /// assert_eq!(table.tick_size(5000).unwrap(), 10);
    /// ```
    pub fn tick_size(&self, price: i64) -> Result<i64, TickError> {
        if price <= 0 {
            return Err(TickError::NonPositivePrice(price));
        }

        // Find the first tier where price < threshold
        for tier in &self.tiers {
            if price < tier.threshold {
                return Ok(tier.tick_size);
            }
        }

        // If no tier matched, use the last tier's tick size
        // This handles the case where the last tier has threshold < i64::MAX
        Ok(self.tiers.last().unwrap().tick_size)
    }

    /// Returns the effective date of this tick table.
    pub const fn effective_from(&self) -> i32 {
        self.effective_from
    }

    /// Returns the tiers in this tick table.
    pub fn tiers(&self) -> &[TickTier] {
        &self.tiers
    }
}

impl Default for TickTable {
    /// Creates the default KRX tick table (Source A).
    ///
    /// | Price Range | Tick Size |
    /// |-------------|-----------|
    /// | < 1,000 | 1 |
    /// | < 5,000 | 5 |
    /// | < 10,000 | 10 |
    /// | < 50,000 | 50 |
    /// | < 100,000 | 100 |
    /// | < 500,000 | 500 |
    /// | >= 500,000 | 1,000 |
    fn default() -> Self {
        Self {
            tiers: vec![
                TickTier::new(1_000, 1),
                TickTier::new(5_000, 5),
                TickTier::new(10_000, 10),
                TickTier::new(50_000, 50),
                TickTier::new(100_000, 100),
                TickTier::new(500_000, 500),
                TickTier::new(i64::MAX, 1_000),
            ],
            effective_from: 20050101, // KRX tick table effective since 2005
        }
    }
}

/// Returns the tick size for the given KRW price using the default tick table.
///
/// This is a convenience function that uses the default KRX tick table (Source A).
///
/// # Arguments
///
/// * `price` - The price in KRW (must be positive)
///
/// # Returns
///
/// The tick size for the given price level.
///
/// # Errors
///
/// Returns `TickError::NonPositivePrice` if price is <= 0.
///
/// # Examples
///
/// ```
/// use krx_market::tick::tick_size_krw;
///
/// // Basic price levels
/// assert_eq!(tick_size_krw(500).unwrap(), 1);     // < 1000
/// assert_eq!(tick_size_krw(1000).unwrap(), 5);    // >= 1000, < 5000
/// assert_eq!(tick_size_krw(5000).unwrap(), 10);   // >= 5000, < 10000
/// assert_eq!(tick_size_krw(50000).unwrap(), 100); // >= 50000, < 100000
/// assert_eq!(tick_size_krw(500000).unwrap(), 1000); // >= 500000
///
/// // Boundary cases
/// assert_eq!(tick_size_krw(999).unwrap(), 1);
/// assert_eq!(tick_size_krw(1000).unwrap(), 5);
/// assert_eq!(tick_size_krw(1001).unwrap(), 5);
/// ```
pub fn tick_size_krw(price: i64) -> Result<i64, TickError> {
    static DEFAULT_TABLE: std::sync::LazyLock<TickTable> =
        std::sync::LazyLock::new(TickTable::default);
    DEFAULT_TABLE.tick_size(price)
}

/// Rounding mode for snapping prices to valid tick boundaries.
///
/// When a price falls between valid tick values, this determines
/// which direction to round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PriceRounding {
    /// Round down to the lower tick boundary.
    Down,
    /// Round up to the upper tick boundary.
    Up,
    /// Round to the nearest tick boundary. If equidistant, rounds up.
    #[default]
    Nearest,
}

/// Snaps a price to a valid tick boundary using the default KRX tick table.
///
/// # Arguments
///
/// * `price` - The price to snap (must be positive for meaningful results)
/// * `rounding` - The rounding mode to use
///
/// # Returns
///
/// The snapped price aligned to the nearest valid tick.
/// Returns 0 for non-positive prices.
#[inline]
pub fn snap_to_tick(price: i64, rounding: PriceRounding) -> i64 {
    if price <= 0 {
        return 0;
    }

    let tick = match tick_size_krw(price) {
        Ok(t) => t,
        Err(_) => return price,
    };

    let lower = (price / tick) * tick;
    let upper = lower + tick;

    match rounding {
        PriceRounding::Down => lower,
        PriceRounding::Up => {
            if price == lower {
                lower
            } else {
                upper
            }
        }
        PriceRounding::Nearest => {
            let dist_to_lower = price - lower;
            let dist_to_upper = upper - price;
            if dist_to_lower < dist_to_upper {
                lower
            } else {
                upper
            }
        }
    }
}

/// Validates that a price is aligned to a valid tick boundary.
///
/// # Arguments
///
/// * `price` - The price to validate (must be positive)
///
/// # Returns
///
/// * `Ok(())` - If the price is properly aligned
/// * `Err(TickError::NotAligned)` - If the price is not aligned
/// * `Err(TickError::NonPositivePrice)` - If price <= 0
#[inline]
pub fn validate_tick_aligned(price: i64) -> Result<(), TickError> {
    let tick = tick_size_krw(price)?;
    if price % tick != 0 {
        return Err(TickError::NotAligned { price, tick });
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;

    // ==========================================================================
    // Basic price level tests
    // ==========================================================================

    #[test]
    fn test_tick_size_below_1000() {
        assert_eq!(tick_size_krw(1).unwrap(), 1);
        assert_eq!(tick_size_krw(500).unwrap(), 1);
        assert_eq!(tick_size_krw(999).unwrap(), 1);
    }

    #[test]
    fn test_tick_size_1000_to_4999() {
        assert_eq!(tick_size_krw(1000).unwrap(), 5);
        assert_eq!(tick_size_krw(2500).unwrap(), 5);
        assert_eq!(tick_size_krw(4999).unwrap(), 5);
    }

    #[test]
    fn test_tick_size_5000_to_9999() {
        assert_eq!(tick_size_krw(5000).unwrap(), 10);
        assert_eq!(tick_size_krw(7500).unwrap(), 10);
        assert_eq!(tick_size_krw(9999).unwrap(), 10);
    }

    #[test]
    fn test_tick_size_10000_to_49999() {
        assert_eq!(tick_size_krw(10000).unwrap(), 50);
        assert_eq!(tick_size_krw(25000).unwrap(), 50);
        assert_eq!(tick_size_krw(49999).unwrap(), 50);
    }

    #[test]
    fn test_tick_size_50000_to_99999() {
        assert_eq!(tick_size_krw(50000).unwrap(), 100);
        assert_eq!(tick_size_krw(75000).unwrap(), 100);
        assert_eq!(tick_size_krw(99999).unwrap(), 100);
    }

    #[test]
    fn test_tick_size_100000_to_499999() {
        assert_eq!(tick_size_krw(100000).unwrap(), 500);
        assert_eq!(tick_size_krw(250000).unwrap(), 500);
        assert_eq!(tick_size_krw(499999).unwrap(), 500);
    }

    #[test]
    fn test_tick_size_500000_and_above() {
        assert_eq!(tick_size_krw(500000).unwrap(), 1000);
        assert_eq!(tick_size_krw(1000000).unwrap(), 1000);
        assert_eq!(tick_size_krw(10000000).unwrap(), 1000);
    }

    // ==========================================================================
    // Boundary tests (1 -> 5)
    // ==========================================================================

    #[test]
    fn test_boundary_999_1() {
        assert_eq!(tick_size_krw(999).unwrap(), 1);
    }

    #[test]
    fn test_boundary_1000_5() {
        assert_eq!(tick_size_krw(1000).unwrap(), 5);
    }

    #[test]
    fn test_boundary_1001_5() {
        assert_eq!(tick_size_krw(1001).unwrap(), 5);
    }

    // ==========================================================================
    // Boundary tests (5 -> 10)
    // ==========================================================================

    #[test]
    fn test_boundary_4999_5() {
        assert_eq!(tick_size_krw(4999).unwrap(), 5);
    }

    #[test]
    fn test_boundary_5000_10() {
        assert_eq!(tick_size_krw(5000).unwrap(), 10);
    }

    #[test]
    fn test_boundary_5001_10() {
        assert_eq!(tick_size_krw(5001).unwrap(), 10);
    }

    // ==========================================================================
    // Boundary tests (10 -> 50)
    // ==========================================================================

    #[test]
    fn test_boundary_9999_10() {
        assert_eq!(tick_size_krw(9999).unwrap(), 10);
    }

    #[test]
    fn test_boundary_10000_50() {
        assert_eq!(tick_size_krw(10000).unwrap(), 50);
    }

    #[test]
    fn test_boundary_10001_50() {
        assert_eq!(tick_size_krw(10001).unwrap(), 50);
    }

    // ==========================================================================
    // Boundary tests (50 -> 100)
    // ==========================================================================

    #[test]
    fn test_boundary_49999_50() {
        assert_eq!(tick_size_krw(49999).unwrap(), 50);
    }

    #[test]
    fn test_boundary_50000_100() {
        assert_eq!(tick_size_krw(50000).unwrap(), 100);
    }

    #[test]
    fn test_boundary_50001_100() {
        assert_eq!(tick_size_krw(50001).unwrap(), 100);
    }

    // ==========================================================================
    // Boundary tests (100 -> 500)
    // ==========================================================================

    #[test]
    fn test_boundary_99999_100() {
        assert_eq!(tick_size_krw(99999).unwrap(), 100);
    }

    #[test]
    fn test_boundary_100000_500() {
        assert_eq!(tick_size_krw(100000).unwrap(), 500);
    }

    #[test]
    fn test_boundary_100001_500() {
        assert_eq!(tick_size_krw(100001).unwrap(), 500);
    }

    // ==========================================================================
    // Boundary tests (500 -> 1000)
    // ==========================================================================

    #[test]
    fn test_boundary_499999_500() {
        assert_eq!(tick_size_krw(499999).unwrap(), 500);
    }

    #[test]
    fn test_boundary_500000_1000() {
        assert_eq!(tick_size_krw(500000).unwrap(), 1000);
    }

    #[test]
    fn test_boundary_500001_1000() {
        assert_eq!(tick_size_krw(500001).unwrap(), 1000);
    }

    // ==========================================================================
    // Edge cases: non-positive prices
    // ==========================================================================

    #[test]
    fn test_zero_price_error() {
        assert!(matches!(
            tick_size_krw(0),
            Err(TickError::NonPositivePrice(0))
        ));
    }

    #[test]
    fn test_negative_price_error() {
        assert!(matches!(
            tick_size_krw(-100),
            Err(TickError::NonPositivePrice(-100))
        ));
    }

    #[test]
    fn test_negative_one_error() {
        assert!(matches!(
            tick_size_krw(-1),
            Err(TickError::NonPositivePrice(-1))
        ));
    }

    // ==========================================================================
    // TickTable struct tests
    // ==========================================================================

    #[test]
    fn test_tick_table_default() {
        let table = TickTable::default();
        assert_eq!(table.tiers().len(), 7);
        assert_eq!(table.effective_from(), 20050101);
    }

    #[test]
    fn test_tick_table_custom() {
        let tiers = vec![TickTier::new(1000, 1), TickTier::new(i64::MAX, 10)];
        let table = TickTable::new(tiers, 20250101).unwrap();
        assert_eq!(table.tick_size(500).unwrap(), 1);
        assert_eq!(table.tick_size(1500).unwrap(), 10);
    }

    #[test]
    fn test_tick_table_empty_tiers_error() {
        let result = TickTable::new(vec![], 20250101);
        assert!(matches!(result, Err(TickError::InvalidTickTable(_))));
    }

    #[test]
    fn test_tick_table_unsorted_tiers_error() {
        let tiers = vec![
            TickTier::new(5000, 5),
            TickTier::new(1000, 1), // Wrong order
        ];
        let result = TickTable::new(tiers, 20250101);
        assert!(matches!(result, Err(TickError::InvalidTickTable(_))));
    }

    #[test]
    fn test_tick_table_zero_tick_size_error() {
        let tiers = vec![
            TickTier::new(1000, 0), // Invalid tick size
        ];
        let result = TickTable::new(tiers, 20250101);
        assert!(matches!(result, Err(TickError::InvalidTickTable(_))));
    }

    #[test]
    fn test_tick_table_negative_tick_size_error() {
        let tiers = vec![
            TickTier::new(1000, -1), // Invalid tick size
        ];
        let result = TickTable::new(tiers, 20250101);
        assert!(matches!(result, Err(TickError::InvalidTickTable(_))));
    }

    // ==========================================================================
    // TickTier struct tests
    // ==========================================================================

    #[test]
    fn test_tick_tier_new() {
        let tier = TickTier::new(1000, 5);
        assert_eq!(tier.threshold(), 1000);
        assert_eq!(tier.tick_size(), 5);
    }

    #[test]
    fn test_tick_tier_clone() {
        let tier = TickTier::new(1000, 5);
        let cloned = tier;
        assert_eq!(tier, cloned);
    }

    #[test]
    fn test_tick_tier_copy() {
        let tier = TickTier::new(1000, 5);
        let copied = tier; // Copy
        assert_eq!(tier.threshold(), copied.threshold());
    }

    // ==========================================================================
    // Serialization tests
    // ==========================================================================

    #[test]
    fn test_tick_tier_serialization() {
        let tier = TickTier::new(1000, 5);
        let json = serde_json::to_string(&tier).unwrap();
        let deserialized: TickTier = serde_json::from_str(&json).unwrap();
        assert_eq!(tier, deserialized);
    }

    #[test]
    fn test_tick_table_serialization() {
        let table = TickTable::default();
        let json = serde_json::to_string(&table).unwrap();
        let deserialized: TickTable = serde_json::from_str(&json).unwrap();
        assert_eq!(table, deserialized);
    }

    // ==========================================================================
    // Error display tests
    // ==========================================================================

    #[test]
    fn test_tick_error_display() {
        let err = TickError::NonPositivePrice(-100);
        assert_eq!(format!("{}", err), "price must be positive, got -100");

        let err = TickError::NotAligned {
            price: 1003,
            tick: 5,
        };
        assert_eq!(
            format!("{}", err),
            "price 1003 is not aligned to tick size 5"
        );

        let err = TickError::Overflow;
        assert_eq!(
            format!("{}", err),
            "arithmetic overflow during tick calculation"
        );
    }

    // ==========================================================================
    // Very large price test
    // ==========================================================================

    #[test]
    fn test_very_large_price() {
        // Samsung stock could theoretically reach very high prices
        assert_eq!(tick_size_krw(100_000_000).unwrap(), 1000);
        assert_eq!(tick_size_krw(i64::MAX - 1).unwrap(), 1000);
    }

    // ==========================================================================
    // Price at exactly 1 (minimum valid price)
    // ==========================================================================

    #[test]
    fn test_minimum_valid_price() {
        assert_eq!(tick_size_krw(1).unwrap(), 1);
    }

    // ==========================================================================
    // TASK-103: PriceRounding enum tests
    // ==========================================================================

    #[test]
    fn test_price_rounding_default() {
        assert_eq!(PriceRounding::default(), PriceRounding::Nearest);
    }

    #[test]
    fn test_price_rounding_clone_copy() {
        let rounding = PriceRounding::Down;
        let cloned = rounding;
        let copied = rounding;
        assert_eq!(rounding, cloned);
        assert_eq!(rounding, copied);
    }

    #[test]
    fn test_price_rounding_serialization() {
        let down = serde_json::to_string(&PriceRounding::Down).unwrap();
        let up = serde_json::to_string(&PriceRounding::Up).unwrap();
        let nearest = serde_json::to_string(&PriceRounding::Nearest).unwrap();

        assert_eq!(down, "\"Down\"");
        assert_eq!(up, "\"Up\"");
        assert_eq!(nearest, "\"Nearest\"");

        let down_back: PriceRounding = serde_json::from_str("\"Down\"").unwrap();
        let up_back: PriceRounding = serde_json::from_str("\"Up\"").unwrap();
        let nearest_back: PriceRounding = serde_json::from_str("\"Nearest\"").unwrap();

        assert_eq!(down_back, PriceRounding::Down);
        assert_eq!(up_back, PriceRounding::Up);
        assert_eq!(nearest_back, PriceRounding::Nearest);
    }

    // ==========================================================================
    // TASK-103: snap_to_tick function tests - REQUIRED TEST CASES
    // ==========================================================================

    #[test]
    fn test_snap_to_tick_1003_down() {
        assert_eq!(snap_to_tick(1003, PriceRounding::Down), 1000);
    }

    #[test]
    fn test_snap_to_tick_1003_up() {
        assert_eq!(snap_to_tick(1003, PriceRounding::Up), 1005);
    }

    #[test]
    fn test_snap_to_tick_1003_nearest() {
        assert_eq!(snap_to_tick(1003, PriceRounding::Nearest), 1005);
    }

    #[test]
    fn test_snap_to_tick_1001_nearest() {
        assert_eq!(snap_to_tick(1001, PriceRounding::Nearest), 1000);
    }

    // ==========================================================================
    // TASK-103: snap_to_tick - additional coverage
    // ==========================================================================

    #[test]
    fn test_snap_to_tick_already_aligned() {
        assert_eq!(snap_to_tick(1000, PriceRounding::Down), 1000);
        assert_eq!(snap_to_tick(1000, PriceRounding::Up), 1000);
        assert_eq!(snap_to_tick(1000, PriceRounding::Nearest), 1000);
        assert_eq!(snap_to_tick(1005, PriceRounding::Down), 1005);
        assert_eq!(snap_to_tick(1005, PriceRounding::Up), 1005);
        assert_eq!(snap_to_tick(1005, PriceRounding::Nearest), 1005);
    }

    #[test]
    fn test_snap_to_tick_different_tiers() {
        assert_eq!(snap_to_tick(5003, PriceRounding::Down), 5000);
        assert_eq!(snap_to_tick(5003, PriceRounding::Up), 5010);
        assert_eq!(snap_to_tick(5006, PriceRounding::Nearest), 5010);
        assert_eq!(snap_to_tick(5004, PriceRounding::Nearest), 5000);

        assert_eq!(snap_to_tick(50030, PriceRounding::Down), 50000);
        assert_eq!(snap_to_tick(50030, PriceRounding::Up), 50100);
        assert_eq!(snap_to_tick(50060, PriceRounding::Nearest), 50100);
        assert_eq!(snap_to_tick(50040, PriceRounding::Nearest), 50000);

        assert_eq!(snap_to_tick(500300, PriceRounding::Down), 500000);
        assert_eq!(snap_to_tick(500300, PriceRounding::Up), 501000);
        assert_eq!(snap_to_tick(500600, PriceRounding::Nearest), 501000);
        assert_eq!(snap_to_tick(500400, PriceRounding::Nearest), 500000);
    }

    #[test]
    fn test_snap_to_tick_tick_1_tier() {
        assert_eq!(snap_to_tick(500, PriceRounding::Nearest), 500);
        assert_eq!(snap_to_tick(1, PriceRounding::Nearest), 1);
    }

    #[test]
    fn test_snap_to_tick_edge_cases() {
        assert_eq!(snap_to_tick(0, PriceRounding::Nearest), 0);
        assert_eq!(snap_to_tick(-100, PriceRounding::Nearest), 0);
    }

    // ==========================================================================
    // TASK-104: validate_tick_aligned function tests
    // ==========================================================================

    #[test]
    fn test_validate_tick_aligned_1000_ok() {
        assert!(validate_tick_aligned(1000).is_ok());
    }

    #[test]
    fn test_validate_tick_aligned_1003_err() {
        assert!(validate_tick_aligned(1003).is_err());
    }

    #[test]
    fn test_validate_tick_aligned_various() {
        assert!(validate_tick_aligned(1005).is_ok());
        assert!(validate_tick_aligned(5000).is_ok());
        assert!(validate_tick_aligned(5010).is_ok());
        assert!(validate_tick_aligned(50000).is_ok());
        assert!(validate_tick_aligned(50100).is_ok());
        assert!(validate_tick_aligned(500000).is_ok());
        assert!(validate_tick_aligned(501000).is_ok());

        assert!(validate_tick_aligned(1001).is_err());
        assert!(validate_tick_aligned(5003).is_err());
        assert!(validate_tick_aligned(50030).is_err());
    }

    #[test]
    fn test_validate_tick_aligned_error_details() {
        let err = validate_tick_aligned(1003);
        assert!(matches!(
            err,
            Err(TickError::NotAligned {
                price: 1003,
                tick: 5
            })
        ));

        let err = validate_tick_aligned(0);
        assert!(matches!(err, Err(TickError::NonPositivePrice(0))));
    }
}
