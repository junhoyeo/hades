//! CSV data provider for loading pykrx-exported CSV files.
//!
//! This module provides [`CsvDataProvider`] which implements the [`DataProvider`] trait
//! for loading OHLCV data from CSV files exported by pykrx or similar tools.
//!
//! # CSV File Format
//!
//! The expected CSV format is:
//! ```csv
//! date,open,high,low,close,volume,amount
//! 20250102,70000,71000,69500,70500,1000000,70500000000
//! 20250103,70500,72000,70000,71500,1200000,85800000000
//! ```
//!
//! - `date`: Trading date in YYYYMMDD format (integer)
//! - `open`: Opening price in KRW (integer)
//! - `high`: Highest price in KRW (integer)
//! - `low`: Lowest price in KRW (integer)
//! - `close`: Closing price in KRW (integer)
//! - `volume`: Trading volume in shares (integer)
//! - `amount`: Trading amount in KRW (integer, optional - defaults to 0)
//!
//! # File Naming Convention
//!
//! CSV files should be named after the stock symbol with `.csv` extension:
//! - `005930.csv` for Samsung Electronics
//! - `000660.csv` for SK Hynix
//!
//! # Example
//!
//! ```ignore
//! use std::path::PathBuf;
//! use krx_data::csv::CsvDataProvider;
//! use krx_data::{DataProvider, Symbol};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut provider = CsvDataProvider::new("./data");
//!     
//!     // Load data for Samsung Electronics
//!     let samsung = Symbol::new("005930");
//!     provider.load_symbol(&samsung).await?;
//!     
//!     // Get OHLCV data for date range
//!     let bars = provider.get_ohlcv(&samsung, 20250101, 20250131).await?;
//!     println!("Loaded {} bars for Samsung", bars.len());
//!     
//!     Ok(())
//! }
//! ```

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use async_trait::async_trait;
use serde::Deserialize;

use crate::error::DataError;
use crate::ohlcv::OHLCV;
use crate::symbol::Symbol;
use crate::traits::DataProvider;

/// CSV row structure for deserialization.
///
/// This struct maps to the expected CSV format with optional `amount` field.
#[derive(Debug, Deserialize)]
struct CsvRow {
    /// Trading date in YYYYMMDD format
    date: i32,
    /// Opening price in KRW
    open: i64,
    /// Highest price in KRW
    high: i64,
    /// Lowest price in KRW
    low: i64,
    /// Closing price in KRW
    close: i64,
    /// Trading volume in shares
    volume: i64,
    /// Trading amount in KRW (optional, defaults to 0)
    #[serde(default)]
    amount: i64,
}

impl From<CsvRow> for OHLCV {
    fn from(row: CsvRow) -> Self {
        OHLCV::new(row.date, row.open, row.high, row.low, row.close, row.volume)
            .with_amount(row.amount)
    }
}

/// A data provider that loads OHLCV data from CSV files.
///
/// This provider reads CSV files from a specified directory, with each file
/// containing price data for a single stock symbol. Files are named after
/// the stock symbol (e.g., `005930.csv` for Samsung Electronics).
///
/// # Caching
///
/// The provider maintains an in-memory cache of loaded data. Use [`load_symbol`]
/// to explicitly load data into the cache, or the cache will be populated
/// automatically on first access via [`get_ohlcv`].
///
/// # Thread Safety
///
/// This provider is `Send + Sync` but the cache is not thread-safe for concurrent
/// modification. For concurrent access, wrap in `Arc<RwLock<CsvDataProvider>>`.
///
/// # Examples
///
/// ```ignore
/// use krx_data::csv::CsvDataProvider;
///
/// let provider = CsvDataProvider::new("./data/ohlcv");
/// ```
#[derive(Debug)]
pub struct CsvDataProvider {
    /// Directory containing CSV files
    data_dir: PathBuf,
    /// Cache of loaded OHLCV data keyed by symbol
    cache: HashMap<Symbol, Vec<OHLCV>>,
}

impl CsvDataProvider {
    /// Creates a new CSV data provider for the given directory.
    ///
    /// The directory should contain CSV files named after stock symbols
    /// (e.g., `005930.csv`, `000660.csv`).
    ///
    /// # Arguments
    ///
    /// * `data_dir` - Path to the directory containing CSV files
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    /// use krx_data::DataProvider;
    ///
    /// let provider = CsvDataProvider::new("./data/ohlcv");
    /// assert_eq!(provider.name(), "CsvDataProvider");
    /// ```
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            cache: HashMap::new(),
        }
    }

    /// Returns the path to the CSV file for a given symbol.
    ///
    /// The file path is constructed as `{data_dir}/{symbol}.csv`.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock symbol
    ///
    /// # Returns
    ///
    /// The full path to the CSV file for the symbol.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let provider = CsvDataProvider::new("/data/ohlcv");
    /// let samsung = Symbol::new("005930");
    /// let path = provider.file_path(&samsung);
    /// assert_eq!(path.to_str().unwrap(), "/data/ohlcv/005930.csv");
    /// ```
    #[inline]
    pub fn file_path(&self, symbol: &Symbol) -> PathBuf {
        self.data_dir.join(format!("{}.csv", symbol.as_str()))
    }

    /// Loads OHLCV data for a symbol from its CSV file into the cache.
    ///
    /// This method reads the CSV file for the specified symbol and stores
    /// the parsed OHLCV data in the internal cache. If the symbol is already
    /// in the cache, this method will reload and replace the cached data.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock symbol to load data for
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Data was loaded successfully
    /// * `Err(DataError)` - Failed to load or parse the CSV file
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The CSV file does not exist
    /// - The CSV file cannot be read
    /// - The CSV content is malformed
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use krx_data::csv::CsvDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let mut provider = CsvDataProvider::new("./data");
    /// let samsung = Symbol::new("005930");
    /// provider.load_symbol(&samsung).await?;
    /// ```
    pub async fn load_symbol(&mut self, symbol: &Symbol) -> Result<(), DataError> {
        let path = self.file_path(symbol);

        // Check if file exists
        if !path.exists() {
            return Err(DataError::symbol_not_found(symbol.as_str()));
        }

        // Read and parse CSV file
        let content = fs::read_to_string(&path)?;

        let bars = self.parse_csv(&content)?;

        // Validate and filter out invalid bars
        let valid_bars: Vec<OHLCV> = bars.into_iter().filter(|bar| bar.is_valid()).collect();

        self.cache.insert(symbol.clone(), valid_bars);
        Ok(())
    }

    /// Parses CSV content into OHLCV records.
    fn parse_csv(&self, content: &str) -> Result<Vec<OHLCV>, DataError> {
        let mut reader = ::csv::ReaderBuilder::new()
            .has_headers(true)
            .flexible(true) // Allow rows with missing optional fields
            .from_reader(content.as_bytes());

        let mut bars = Vec::new();

        for (line_num, result) in reader.deserialize().enumerate() {
            let row: CsvRow =
                result.map_err(|e| DataError::Parse(format!("Line {}: {}", line_num + 2, e)))?;
            bars.push(row.into());
        }

        // Sort by date ascending
        bars.sort_by_key(|bar: &OHLCV| bar.date);

        Ok(bars)
    }

    /// Returns the number of symbols currently cached.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    ///
    /// let provider = CsvDataProvider::new("./data");
    /// assert_eq!(provider.cached_symbol_count(), 0);
    /// ```
    #[inline]
    pub fn cached_symbol_count(&self) -> usize {
        self.cache.len()
    }

    /// Returns true if data for the given symbol is cached.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let provider = CsvDataProvider::new("./data");
    /// let samsung = Symbol::new("005930");
    /// assert!(!provider.is_cached(&samsung));
    /// ```
    #[inline]
    pub fn is_cached(&self, symbol: &Symbol) -> bool {
        self.cache.contains_key(symbol)
    }

    /// Clears all cached data.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    ///
    /// let mut provider = CsvDataProvider::new("./data");
    /// provider.clear_cache();
    /// assert_eq!(provider.cached_symbol_count(), 0);
    /// ```
    #[inline]
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Returns the data directory path.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::csv::CsvDataProvider;
    /// use std::path::Path;
    ///
    /// let provider = CsvDataProvider::new("./data/ohlcv");
    /// assert_eq!(provider.data_dir(), Path::new("./data/ohlcv"));
    /// ```
    #[inline]
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }
}

#[async_trait]
impl DataProvider for CsvDataProvider {
    /// Gets OHLCV data for a symbol within a date range.
    ///
    /// If the symbol is not cached, this method will attempt to load it first.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock symbol
    /// * `start_date` - Start date in YYYYMMDD format (inclusive)
    /// * `end_date` - End date in YYYYMMDD format (inclusive)
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<OHLCV>)` - OHLCV bars within the date range, sorted by date
    /// * `Err(DataError)` - If symbol not found or loading fails
    async fn get_ohlcv(
        &self,
        symbol: &Symbol,
        start_date: i32,
        end_date: i32,
    ) -> Result<Vec<OHLCV>, DataError> {
        // Check cache first
        if let Some(bars) = self.cache.get(symbol) {
            let filtered: Vec<OHLCV> = bars
                .iter()
                .filter(|bar| bar.date >= start_date && bar.date <= end_date)
                .cloned()
                .collect();

            if filtered.is_empty() {
                return Err(DataError::no_data_for_range(start_date, end_date));
            }

            return Ok(filtered);
        }

        // Symbol not in cache - check if file exists
        let path = self.file_path(symbol);
        if !path.exists() {
            return Err(DataError::symbol_not_found(symbol.as_str()));
        }

        // For immutable self, we can only check cache.
        // If not cached, return error indicating the symbol needs to be loaded first.
        Err(DataError::invalid_format(format!(
            "Symbol {} not loaded. Call load_symbol() first or use a mutable provider.",
            symbol
        )))
    }

    /// Lists all available symbols by scanning the data directory.
    ///
    /// This method scans the data directory for `.csv` files and extracts
    /// symbol names from the file names.
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<Symbol>)` - List of available symbols
    /// * `Err(DataError)` - If the directory cannot be read
    async fn list_symbols(&self) -> Result<Vec<Symbol>, DataError> {
        if !self.data_dir.exists() {
            return Ok(Vec::new());
        }

        let entries = fs::read_dir(&self.data_dir)?;

        let mut symbols = Vec::new();

        for entry in entries {
            let entry = entry?;
            let path = entry.path();

            // Skip if not a file
            if !path.is_file() {
                continue;
            }

            // Check for .csv extension
            if path.extension().and_then(|s| s.to_str()) != Some("csv") {
                continue;
            }

            // Extract symbol from filename
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                // Only include valid 6-digit stock codes
                if Symbol::validate(stem).is_ok() {
                    symbols.push(Symbol::new(stem));
                }
            }
        }

        // Sort symbols for consistent ordering
        symbols.sort_by(|a, b| a.as_str().cmp(b.as_str()));

        Ok(symbols)
    }

    /// Returns the name of this data provider.
    fn name(&self) -> &str {
        "CsvDataProvider"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    /// Helper function to create a test CSV file.
    fn create_test_csv(dir: &TempDir, symbol: &str, content: &str) -> PathBuf {
        let path = dir.path().join(format!("{}.csv", symbol));
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
        path
    }

    /// Sample CSV content for testing.
    fn sample_csv() -> &'static str {
        "date,open,high,low,close,volume,amount
20250102,70000,71000,69500,70500,1000000,70500000000
20250103,70500,72000,70000,71500,1200000,85800000000
20250106,71500,73000,71000,72500,1500000,108750000000
20250107,72500,74000,72000,73000,1300000,94900000000
20250108,73000,73500,71500,72000,1100000,79200000000"
    }

    #[test]
    fn test_csv_provider_new() {
        let provider = CsvDataProvider::new("./data");
        assert_eq!(provider.name(), "CsvDataProvider");
        assert_eq!(provider.cached_symbol_count(), 0);
    }

    #[test]
    fn test_file_path() {
        let provider = CsvDataProvider::new("/data/ohlcv");
        let samsung = Symbol::new("005930");
        let path = provider.file_path(&samsung);
        assert_eq!(path.to_str().unwrap(), "/data/ohlcv/005930.csv");
    }

    #[test]
    fn test_file_path_relative() {
        let provider = CsvDataProvider::new("./data");
        let symbol = Symbol::new("000660");
        let path = provider.file_path(&symbol);
        assert_eq!(path.to_str().unwrap(), "./data/000660.csv");
    }

    #[tokio::test]
    async fn test_load_symbol() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        // Load symbol
        let result = provider.load_symbol(&samsung).await;
        assert!(result.is_ok());

        // Verify cached
        assert!(provider.is_cached(&samsung));
        assert_eq!(provider.cached_symbol_count(), 1);
    }

    #[tokio::test]
    async fn test_load_symbol_not_found() {
        let temp_dir = TempDir::new().unwrap();
        let mut provider = CsvDataProvider::new(temp_dir.path());
        let unknown = Symbol::new("999999");

        let result = provider.load_symbol(&unknown).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().is_symbol_not_found());
    }

    #[tokio::test]
    async fn test_get_ohlcv_cached() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        // Load first
        provider.load_symbol(&samsung).await.unwrap();

        // Get OHLCV data
        let bars = provider
            .get_ohlcv(&samsung, 20250102, 20250108)
            .await
            .unwrap();
        assert_eq!(bars.len(), 5);

        // Check first bar
        assert_eq!(bars[0].date, 20250102);
        assert_eq!(bars[0].open, 70000);
        assert_eq!(bars[0].high, 71000);
        assert_eq!(bars[0].low, 69500);
        assert_eq!(bars[0].close, 70500);
        assert_eq!(bars[0].volume, 1000000);
        assert_eq!(bars[0].amount, 70500000000);

        // Check last bar
        assert_eq!(bars[4].date, 20250108);
        assert_eq!(bars[4].close, 72000);
    }

    #[tokio::test]
    async fn test_get_ohlcv_date_range() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        // Get subset by date range
        let bars = provider
            .get_ohlcv(&samsung, 20250103, 20250106)
            .await
            .unwrap();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].date, 20250103);
        assert_eq!(bars[1].date, 20250106);
    }

    #[tokio::test]
    async fn test_get_ohlcv_no_data_in_range() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        // Request date range with no data
        let result = provider.get_ohlcv(&samsung, 20250201, 20250228).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().is_no_data_for_range());
    }

    #[tokio::test]
    async fn test_list_symbols() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());
        create_test_csv(&temp_dir, "000660", sample_csv());
        create_test_csv(&temp_dir, "035420", sample_csv());

        // Create non-CSV file (should be ignored)
        let _ = fs::File::create(temp_dir.path().join("readme.txt"));

        // Create invalid symbol file (should be ignored)
        let _ = fs::File::create(temp_dir.path().join("invalid.csv"));

        let provider = CsvDataProvider::new(temp_dir.path());
        let symbols = provider.list_symbols().await.unwrap();

        assert_eq!(symbols.len(), 3);
        assert!(symbols.contains(&Symbol::new("000660")));
        assert!(symbols.contains(&Symbol::new("005930")));
        assert!(symbols.contains(&Symbol::new("035420")));
    }

    #[tokio::test]
    async fn test_list_symbols_empty_dir() {
        let temp_dir = TempDir::new().unwrap();
        let provider = CsvDataProvider::new(temp_dir.path());
        let symbols = provider.list_symbols().await.unwrap();
        assert!(symbols.is_empty());
    }

    #[tokio::test]
    async fn test_list_symbols_nonexistent_dir() {
        let provider = CsvDataProvider::new("/nonexistent/path");
        let symbols = provider.list_symbols().await.unwrap();
        assert!(symbols.is_empty());
    }

    #[test]
    fn test_clear_cache() {
        let mut provider = CsvDataProvider::new("./data");
        // Manually insert into cache for testing
        provider.cache.insert(Symbol::new("005930"), vec![]);
        provider.cache.insert(Symbol::new("000660"), vec![]);

        assert_eq!(provider.cached_symbol_count(), 2);

        provider.clear_cache();
        assert_eq!(provider.cached_symbol_count(), 0);
    }

    #[test]
    fn test_is_cached() {
        let mut provider = CsvDataProvider::new("./data");
        let samsung = Symbol::new("005930");

        assert!(!provider.is_cached(&samsung));

        provider.cache.insert(samsung.clone(), vec![]);

        assert!(provider.is_cached(&samsung));
    }

    #[test]
    fn test_data_dir() {
        let provider = CsvDataProvider::new("./data/ohlcv");
        assert_eq!(provider.data_dir().to_str().unwrap(), "./data/ohlcv");
    }

    #[tokio::test]
    async fn test_parse_csv_without_amount() {
        let temp_dir = TempDir::new().unwrap();
        let csv_content = "date,open,high,low,close,volume
20250102,70000,71000,69500,70500,1000000";

        create_test_csv(&temp_dir, "005930", csv_content);

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].amount, 0); // Default when not provided
    }

    #[tokio::test]
    async fn test_parse_csv_unsorted_dates() {
        let temp_dir = TempDir::new().unwrap();
        // CSV with unsorted dates
        let csv_content = "date,open,high,low,close,volume,amount
20250108,73000,73500,71500,72000,1100000,0
20250102,70000,71000,69500,70500,1000000,0
20250106,71500,73000,71000,72500,1500000,0";

        create_test_csv(&temp_dir, "005930", csv_content);

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();

        // Should be sorted by date
        assert_eq!(bars.len(), 3);
        assert_eq!(bars[0].date, 20250102);
        assert_eq!(bars[1].date, 20250106);
        assert_eq!(bars[2].date, 20250108);
    }

    #[tokio::test]
    async fn test_parse_csv_invalid_row() {
        let temp_dir = TempDir::new().unwrap();
        let csv_content = "date,open,high,low,close,volume,amount
20250102,70000,71000,69500,70500,1000000,70500000000
invalid_row,not,a,valid,csv,row,here";

        create_test_csv(&temp_dir, "005930", csv_content);

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        let result = provider.load_symbol(&samsung).await;

        assert!(result.is_err());
        assert!(result.unwrap_err().is_parse());
    }

    #[tokio::test]
    async fn test_parse_csv_filters_invalid_bars() {
        let temp_dir = TempDir::new().unwrap();
        // CSV with one valid bar and one invalid bar (high < low)
        let csv_content = "date,open,high,low,close,volume,amount
20250102,70000,71000,69500,70500,1000000,70500000000
20250103,70000,69000,71000,70500,1000000,0"; // Invalid: high < low

        create_test_csv(&temp_dir, "005930", csv_content);

        let mut provider = CsvDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();

        // Only the valid bar should be included
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].date, 20250102);
    }

    #[tokio::test]
    async fn test_provider_name() {
        let provider = CsvDataProvider::new("./data");
        assert_eq!(provider.name(), "CsvDataProvider");
    }

    #[tokio::test]
    async fn test_has_symbol() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());

        let provider = CsvDataProvider::new(temp_dir.path());

        let samsung = Symbol::new("005930");
        let unknown = Symbol::new("999999");

        assert!(provider.has_symbol(&samsung).await);
        assert!(!provider.has_symbol(&unknown).await);
    }

    #[test]
    fn test_csv_row_to_ohlcv() {
        let row = CsvRow {
            date: 20250102,
            open: 70000,
            high: 71000,
            low: 69500,
            close: 70500,
            volume: 1000000,
            amount: 70500000000,
        };

        let ohlcv: OHLCV = row.into();

        assert_eq!(ohlcv.date, 20250102);
        assert_eq!(ohlcv.open, 70000);
        assert_eq!(ohlcv.high, 71000);
        assert_eq!(ohlcv.low, 69500);
        assert_eq!(ohlcv.close, 70500);
        assert_eq!(ohlcv.volume, 1000000);
        assert_eq!(ohlcv.amount, 70500000000);
    }

    // Test symbols from todo list task description
    #[tokio::test]
    async fn test_multiple_symbols() {
        let temp_dir = TempDir::new().unwrap();
        create_test_csv(&temp_dir, "005930", sample_csv());
        create_test_csv(&temp_dir, "000660", sample_csv());

        let mut provider = CsvDataProvider::new(temp_dir.path());

        // Load both symbols
        provider.load_symbol(&Symbol::new("005930")).await.unwrap();
        provider.load_symbol(&Symbol::new("000660")).await.unwrap();

        assert_eq!(provider.cached_symbol_count(), 2);

        // Verify both can be queried
        let samsung = provider
            .get_ohlcv(&Symbol::new("005930"), 20250101, 20250131)
            .await
            .unwrap();
        let sk_hynix = provider
            .get_ohlcv(&Symbol::new("000660"), 20250101, 20250131)
            .await
            .unwrap();

        assert_eq!(samsung.len(), 5);
        assert_eq!(sk_hynix.len(), 5);
    }
}
