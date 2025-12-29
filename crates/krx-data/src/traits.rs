//! Traits for data providers in the krx-data crate.
//!
//! This module defines the core trait interfaces for data providers:
//!
//! - [`DataProvider`]: Time-series data access (OHLCV bars for individual symbols)
//! - [`CrossSectionalDataProvider`]: Cross-sectional data access (market snapshots)
//!
//! # Examples
//!
//! ```ignore
//! use krx_data::{DataProvider, CrossSectionalDataProvider, Symbol};
//!
//! async fn example(provider: &impl DataProvider) -> Result<(), krx_data::DataError> {
//!     let samsung = Symbol::new("005930");
//!     let bars = provider.get_ohlcv(&samsung, 20250101, 20250131).await?;
//!     println!("Got {} bars", bars.len());
//!     Ok(())
//! }
//! ```

use async_trait::async_trait;

use crate::error::DataError;
use crate::market_slice::MarketSlice;
use crate::ohlcv::OHLCV;
use crate::symbol::Symbol;

/// Trait for time-series data providers.
///
/// This trait provides access to OHLCV (Open, High, Low, Close, Volume) data
/// for individual stock symbols over a date range. Implementations can load
/// data from various sources (CSV files, Parquet files, APIs, etc.).
///
/// # Required Methods
///
/// - [`get_ohlcv`](DataProvider::get_ohlcv): Fetch OHLCV bars for a symbol within a date range
/// - [`list_symbols`](DataProvider::list_symbols): List all available symbols
/// - [`name`](DataProvider::name): Return the provider name for debugging
///
/// # Provided Methods
///
/// - [`has_symbol`](DataProvider::has_symbol): Check if a symbol is available
///
/// # Thread Safety
///
/// All implementations must be `Send + Sync` to support async contexts.
///
/// # Examples
///
/// ```ignore
/// use krx_data::{DataProvider, Symbol};
///
/// async fn load_data(provider: &impl DataProvider) {
///     let samsung = Symbol::new("005930");
///     let bars = provider.get_ohlcv(&samsung, 20250101, 20250131).await;
///     match bars {
///         Ok(data) => println!("Loaded {} bars", data.len()),
///         Err(e) => eprintln!("Error: {}", e),
///     }
/// }
/// ```
#[async_trait]
pub trait DataProvider: Send + Sync {
    /// Fetches OHLCV data for a symbol within a date range.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock symbol to fetch data for
    /// * `start_date` - Start date in YYYYMMDD format (inclusive)
    /// * `end_date` - End date in YYYYMMDD format (inclusive)
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<OHLCV>)` - OHLCV bars sorted by date ascending
    /// * `Err(DataError)` - If the symbol is not found or data cannot be loaded
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let bars = provider.get_ohlcv(&symbol, 20250101, 20250131).await?;
    /// for bar in &bars {
    ///     println!("{}: close={}", bar.date, bar.close);
    /// }
    /// ```
    async fn get_ohlcv(
        &self,
        symbol: &Symbol,
        start_date: i32,
        end_date: i32,
    ) -> Result<Vec<OHLCV>, DataError>;

    /// Lists all available symbols in this data provider.
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<Symbol>)` - List of available symbols, typically sorted
    /// * `Err(DataError)` - If the symbol list cannot be retrieved
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let symbols = provider.list_symbols().await?;
    /// println!("Available symbols: {}", symbols.len());
    /// ```
    async fn list_symbols(&self) -> Result<Vec<Symbol>, DataError>;

    /// Checks if a symbol is available in this provider.
    ///
    /// Default implementation calls `list_symbols()` and checks for containment.
    /// Implementations may override this for more efficient lookup.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The symbol to check
    ///
    /// # Returns
    ///
    /// `true` if the symbol is available, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let samsung = Symbol::new("005930");
    /// if provider.has_symbol(&samsung).await {
    ///     println!("Samsung data available");
    /// }
    /// ```
    async fn has_symbol(&self, symbol: &Symbol) -> bool {
        self.list_symbols()
            .await
            .map(|symbols| symbols.contains(symbol))
            .unwrap_or(false)
    }

    /// Returns the name of this data provider.
    ///
    /// Used for logging, debugging, and display purposes.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// println!("Using provider: {}", provider.name());
    /// ```
    fn name(&self) -> &str;
}

/// Trait for cross-sectional data providers.
///
/// This trait provides access to market snapshots at specific points in time,
/// enabling cross-sectional analysis across multiple symbols. This is essential
/// for portfolio rebalancing and relative value strategies.
///
/// # Use Cases
///
/// - Portfolio rebalancing: Get prices for all holdings at rebalance time
/// - Relative value: Compare assets at each timestamp
/// - Universe filtering: Screen assets based on criteria at each point in time
///
/// # Examples
///
/// ```ignore
/// use krx_data::{CrossSectionalDataProvider, Symbol};
///
/// async fn get_snapshot(provider: &impl CrossSectionalDataProvider) {
///     let symbols = vec![Symbol::new("005930"), Symbol::new("000660")];
///     let snapshot = provider.get_market_slice(20250102, &symbols).await;
///     match snapshot {
///         Ok(slice) => println!("Got {} assets", slice.len()),
///         Err(e) => eprintln!("Error: {}", e),
///     }
/// }
/// ```
#[async_trait]
pub trait CrossSectionalDataProvider: DataProvider {
    /// Gets a cross-sectional market snapshot at a specific timestamp.
    ///
    /// Returns price and volume data for the specified symbols at the given
    /// timestamp. Symbols without data at that timestamp are excluded from
    /// the result.
    ///
    /// # Arguments
    ///
    /// * `ts` - Timestamp in YYYYMMDD format for daily data
    /// * `symbols` - List of symbols to include in the snapshot
    ///
    /// # Returns
    ///
    /// * `Ok(MarketSlice)` - Snapshot with available symbols' data
    /// * `Err(DataError)` - If the snapshot cannot be constructed
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let symbols = vec![Symbol::new("005930"), Symbol::new("000660")];
    /// let slice = provider.get_market_slice(20250102, &symbols).await?;
    /// for (symbol, price, volume) in slice.iter() {
    ///     println!("{}: price={}, volume={}", symbol, price, volume);
    /// }
    /// ```
    async fn get_market_slice(
        &self,
        ts: i64,
        symbols: &[Symbol],
    ) -> Result<MarketSlice, DataError>;
}
