//! MarketSlice for cross-sectional market data.
//!
//! This module provides the [`MarketSlice`] struct for representing the state
//! of multiple assets at a single point in time, enabling cross-sectional
//! analysis and portfolio rebalancing strategies.
//!
//! # Design
//!
//! `MarketSlice` uses parallel vectors (Structure of Arrays pattern) for
//! memory efficiency and cache-friendly access. The `symbols`, `prices`,
//! and `volumes` vectors must all have the same length.
//!
//! # Use Cases
//!
//! - Cross-sectional backtesting (comparing assets at each timestamp)
//! - Portfolio rebalancing (selecting top/bottom assets)
//! - Universe filtering (screening based on price/volume criteria)
//!
//! # Examples
//!
//! ```
//! use krx_data::{MarketSlice, Symbol};
//!
//! // Create a market slice for 2 stocks at a given timestamp
//! let slice = MarketSlice::new(
//!     20250102,  // Trading date
//!     vec![Symbol::new("005930"), Symbol::new("000660")],
//!     vec![70_000, 180_000],  // Prices in KRW
//!     vec![15_000_000, 5_000_000],  // Volumes in shares
//! );
//!
//! assert_eq!(slice.len(), 2);
//! assert_eq!(slice.get_price(0), Some(70_000));
//! ```

use serde::{Deserialize, Serialize};

use crate::symbol::Symbol;

/// A cross-sectional view of all assets at a single point in time.
///
/// `MarketSlice` represents the state of multiple assets at one timestamp,
/// enabling cross-sectional analysis and portfolio rebalancing. This is
/// essential for strategies that compare assets at each time step.
///
/// # Design
///
/// The struct uses parallel vectors for memory efficiency and cache-friendly
/// access patterns. The `symbols`, `prices`, and `volumes` vectors must all
/// have the same length, with corresponding indices representing the same asset.
///
/// # Use Cases
///
/// - Cross-sectional backtesting (comparing assets at each timestamp)
/// - Portfolio rebalancing (selecting top/bottom assets)
/// - Universe filtering (screening based on price/volume criteria)
///
/// # Examples
///
/// ```
/// use krx_data::{MarketSlice, Symbol};
///
/// // Create a market slice for 2 stocks at a given timestamp
/// let slice = MarketSlice::new(
///     20250102,  // Trading date
///     vec![Symbol::new("005930"), Symbol::new("000660")],
///     vec![70_000, 180_000],  // Prices in KRW
///     vec![15_000_000, 5_000_000],  // Volumes in shares
/// );
///
/// assert_eq!(slice.len(), 2);
/// assert_eq!(slice.get_price(0), Some(70_000));
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarketSlice {
    /// Timestamp in YYYYMMDD format (e.g., 20250102 for Jan 2, 2025)
    ///
    /// For intraday data, this could be extended to epoch seconds.
    pub ts: i64,

    /// List of stock symbols in this slice.
    pub symbols: Vec<Symbol>,

    /// Prices for each symbol in KRW (same order as `symbols`).
    ///
    /// Uses close price by default for daily data.
    pub prices: Vec<i64>,

    /// Trading volumes for each symbol in shares (same order as `symbols`).
    pub volumes: Vec<u64>,
}

impl MarketSlice {
    /// Creates a new `MarketSlice` with the given data.
    ///
    /// # Arguments
    ///
    /// * `ts` - Timestamp (typically YYYYMMDD format for daily data)
    /// * `symbols` - Vector of stock symbols
    /// * `prices` - Vector of prices in KRW (same order as symbols)
    /// * `volumes` - Vector of volumes in shares (same order as symbols)
    ///
    /// # Panics
    ///
    /// This constructor does not validate that vectors have equal length.
    /// Use [`MarketSlice::try_new`] for validated construction, or
    /// [`MarketSlice::is_valid`] to check after construction.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930")],
    ///     vec![70_000],
    ///     vec![15_000_000],
    /// );
    /// assert_eq!(slice.ts, 20250102);
    /// ```
    #[inline]
    pub fn new(ts: i64, symbols: Vec<Symbol>, prices: Vec<i64>, volumes: Vec<u64>) -> Self {
        Self {
            ts,
            symbols,
            prices,
            volumes,
        }
    }

    /// Creates a new `MarketSlice` with validation.
    ///
    /// Returns `None` if the vectors have different lengths.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// // Valid: all vectors have same length
    /// let valid = MarketSlice::try_new(
    ///     20250102,
    ///     vec![Symbol::new("005930")],
    ///     vec![70_000],
    ///     vec![15_000_000],
    /// );
    /// assert!(valid.is_some());
    ///
    /// // Invalid: vectors have different lengths
    /// let invalid = MarketSlice::try_new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000],  // Only 1 price for 2 symbols
    ///     vec![15_000_000],
    /// );
    /// assert!(invalid.is_none());
    /// ```
    #[inline]
    pub fn try_new(
        ts: i64,
        symbols: Vec<Symbol>,
        prices: Vec<i64>,
        volumes: Vec<u64>,
    ) -> Option<Self> {
        let len = symbols.len();
        if prices.len() == len && volumes.len() == len {
            Some(Self::new(ts, symbols, prices, volumes))
        } else {
            None
        }
    }

    /// Creates an empty `MarketSlice` at the given timestamp.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::MarketSlice;
    ///
    /// let empty = MarketSlice::empty(20250102);
    /// assert!(empty.is_empty());
    /// assert_eq!(empty.len(), 0);
    /// ```
    #[inline]
    pub fn empty(ts: i64) -> Self {
        Self {
            ts,
            symbols: Vec::new(),
            prices: Vec::new(),
            volumes: Vec::new(),
        }
    }

    /// Returns the number of assets in this slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    /// assert_eq!(slice.len(), 2);
    /// ```
    #[inline]
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// Returns `true` if this slice contains no assets.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::MarketSlice;
    ///
    /// let empty = MarketSlice::empty(20250102);
    /// assert!(empty.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    /// Checks if all vectors have the same length.
    ///
    /// Returns `true` if `symbols`, `prices`, and `volumes` all have
    /// the same length, indicating the slice is well-formed.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let valid = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930")],
    ///     vec![70_000],
    ///     vec![15_000_000],
    /// );
    /// assert!(valid.is_valid());
    /// ```
    #[inline]
    pub fn is_valid(&self) -> bool {
        let len = self.symbols.len();
        self.prices.len() == len && self.volumes.len() == len
    }

    /// Gets the price at the given index.
    ///
    /// Returns `None` if the index is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    /// assert_eq!(slice.get_price(0), Some(70_000));
    /// assert_eq!(slice.get_price(1), Some(180_000));
    /// assert_eq!(slice.get_price(2), None);
    /// ```
    #[inline]
    pub fn get_price(&self, idx: usize) -> Option<i64> {
        self.prices.get(idx).copied()
    }

    /// Gets the volume at the given index.
    ///
    /// Returns `None` if the index is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    /// assert_eq!(slice.get_volume(0), Some(15_000_000));
    /// ```
    #[inline]
    pub fn get_volume(&self, idx: usize) -> Option<u64> {
        self.volumes.get(idx).copied()
    }

    /// Gets the symbol at the given index.
    ///
    /// Returns `None` if the index is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    /// assert_eq!(slice.get_symbol(0).map(|s| s.as_str()), Some("005930"));
    /// ```
    #[inline]
    pub fn get_symbol(&self, idx: usize) -> Option<&Symbol> {
        self.symbols.get(idx)
    }

    /// Finds the index of a symbol in this slice.
    ///
    /// Returns `None` if the symbol is not in this slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    ///
    /// let samsung = Symbol::new("005930");
    /// assert_eq!(slice.find_symbol(&samsung), Some(0));
    ///
    /// let unknown = Symbol::new("999999");
    /// assert_eq!(slice.find_symbol(&unknown), None);
    /// ```
    #[inline]
    pub fn find_symbol(&self, symbol: &Symbol) -> Option<usize> {
        self.symbols.iter().position(|s| s == symbol)
    }

    /// Gets the price for a specific symbol.
    ///
    /// Returns `None` if the symbol is not in this slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    ///
    /// let samsung = Symbol::new("005930");
    /// assert_eq!(slice.price_for(&samsung), Some(70_000));
    /// ```
    #[inline]
    pub fn price_for(&self, symbol: &Symbol) -> Option<i64> {
        self.find_symbol(symbol).and_then(|idx| self.get_price(idx))
    }

    /// Gets the volume for a specific symbol.
    ///
    /// Returns `None` if the symbol is not in this slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    ///
    /// let samsung = Symbol::new("005930");
    /// assert_eq!(slice.volume_for(&samsung), Some(15_000_000));
    /// ```
    #[inline]
    pub fn volume_for(&self, symbol: &Symbol) -> Option<u64> {
        self.find_symbol(symbol)
            .and_then(|idx| self.get_volume(idx))
    }

    /// Returns an iterator over (symbol, price, volume) tuples.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    ///
    /// for (symbol, price, volume) in slice.iter() {
    ///     println!("{}: price={}, volume={}", symbol, price, volume);
    /// }
    /// ```
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (&Symbol, i64, u64)> {
        self.symbols
            .iter()
            .zip(self.prices.iter().copied())
            .zip(self.volumes.iter().copied())
            .map(|((symbol, price), volume)| (symbol, price, volume))
    }

    /// Calculates the total market value (sum of price * volume for all assets).
    ///
    /// This represents the total trading value in KRW at this timestamp.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930")],
    ///     vec![70_000],
    ///     vec![10_000],  // 10,000 shares at 70,000 KRW = 700,000,000 KRW
    /// );
    ///
    /// assert_eq!(slice.total_value(), 700_000_000);
    /// ```
    #[inline]
    pub fn total_value(&self) -> i64 {
        self.prices
            .iter()
            .zip(self.volumes.iter())
            .map(|(&price, &volume)| price * volume as i64)
            .sum()
    }

    /// Calculates the total volume across all assets.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{MarketSlice, Symbol};
    ///
    /// let slice = MarketSlice::new(
    ///     20250102,
    ///     vec![Symbol::new("005930"), Symbol::new("000660")],
    ///     vec![70_000, 180_000],
    ///     vec![15_000_000, 5_000_000],
    /// );
    ///
    /// assert_eq!(slice.total_volume(), 20_000_000);
    /// ```
    #[inline]
    pub fn total_volume(&self) -> u64 {
        self.volumes.iter().sum()
    }
}

impl std::fmt::Display for MarketSlice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MarketSlice(ts={}, {} assets, total_volume={})",
            self.ts,
            self.len(),
            self.total_volume()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_market_slice_new() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        assert_eq!(slice.ts, 20250102);
        assert_eq!(slice.len(), 2);
        assert!(slice.is_valid());
    }

    #[test]
    fn test_market_slice_try_new_valid() {
        let result = MarketSlice::try_new(
            20250102,
            vec![Symbol::new("005930")],
            vec![70_000],
            vec![15_000_000],
        );
        assert!(result.is_some());
    }

    #[test]
    fn test_market_slice_try_new_invalid_prices_length() {
        let result = MarketSlice::try_new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000],
            vec![15_000_000, 5_000_000],
        );
        assert!(result.is_none());
    }

    #[test]
    fn test_market_slice_try_new_invalid_volumes_length() {
        let result = MarketSlice::try_new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000],
        );
        assert!(result.is_none());
    }

    #[test]
    fn test_market_slice_empty() {
        let empty = MarketSlice::empty(20250102);
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert!(empty.is_valid());
    }

    #[test]
    fn test_market_slice_get_price() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        assert_eq!(slice.get_price(0), Some(70_000));
        assert_eq!(slice.get_price(1), Some(180_000));
        assert_eq!(slice.get_price(2), None);
    }

    #[test]
    fn test_market_slice_get_volume() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        assert_eq!(slice.get_volume(0), Some(15_000_000));
        assert_eq!(slice.get_volume(1), Some(5_000_000));
        assert_eq!(slice.get_volume(2), None);
    }

    #[test]
    fn test_market_slice_get_symbol() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        assert_eq!(slice.get_symbol(0).map(|s| s.as_str()), Some("005930"));
        assert_eq!(slice.get_symbol(1).map(|s| s.as_str()), Some("000660"));
        assert!(slice.get_symbol(2).is_none());
    }

    #[test]
    fn test_market_slice_find_symbol() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        let samsung = Symbol::new("005930");
        assert_eq!(slice.find_symbol(&samsung), Some(0));
        let sk = Symbol::new("000660");
        assert_eq!(slice.find_symbol(&sk), Some(1));
        let unknown = Symbol::new("999999");
        assert_eq!(slice.find_symbol(&unknown), None);
    }

    #[test]
    fn test_market_slice_price_for() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        let samsung = Symbol::new("005930");
        assert_eq!(slice.price_for(&samsung), Some(70_000));
        let unknown = Symbol::new("999999");
        assert_eq!(slice.price_for(&unknown), None);
    }

    #[test]
    fn test_market_slice_volume_for() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        let samsung = Symbol::new("005930");
        assert_eq!(slice.volume_for(&samsung), Some(15_000_000));
    }

    #[test]
    fn test_market_slice_total_volume() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        assert_eq!(slice.total_volume(), 20_000_000);
    }

    #[test]
    fn test_market_slice_total_value() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930")],
            vec![70_000],
            vec![10_000],
        );
        assert_eq!(slice.total_value(), 700_000_000);
    }

    #[test]
    fn test_market_slice_iter() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        let collected: Vec<_> = slice.iter().collect();
        assert_eq!(collected.len(), 2);
        assert_eq!(collected[0].0.as_str(), "005930");
        assert_eq!(collected[0].1, 70_000);
        assert_eq!(collected[0].2, 15_000_000);
    }

    #[test]
    fn test_market_slice_display() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930"), Symbol::new("000660")],
            vec![70_000, 180_000],
            vec![15_000_000, 5_000_000],
        );
        let display = format!("{}", slice);
        assert!(display.contains("20250102"));
        assert!(display.contains("2 assets"));
        assert!(display.contains("20000000"));
    }

    #[test]
    fn test_market_slice_clone() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930")],
            vec![70_000],
            vec![15_000_000],
        );
        let cloned = slice.clone();
        assert_eq!(slice, cloned);
    }

    #[test]
    fn test_market_slice_serialization() {
        let slice = MarketSlice::new(
            20250102,
            vec![Symbol::new("005930")],
            vec![70_000],
            vec![15_000_000],
        );
        let json = serde_json::to_string(&slice).unwrap();
        assert!(json.contains("\"ts\":20250102"));
        assert!(json.contains("\"005930\""));
        assert!(json.contains("70000"));
        assert!(json.contains("15000000"));
    }

    #[test]
    fn test_market_slice_deserialization() {
        let json = r#"{"ts":20250102,"symbols":["005930"],"prices":[70000],"volumes":[15000000]}"#;
        let slice: MarketSlice = serde_json::from_str(json).unwrap();
        assert_eq!(slice.ts, 20250102);
        assert_eq!(slice.len(), 1);
        assert_eq!(slice.get_price(0), Some(70_000));
    }
}
