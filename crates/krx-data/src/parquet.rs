//! Parquet data provider for loading OHLCV data from Parquet files.
//!
//! This module provides [`ParquetDataProvider`] which implements the [`DataProvider`] trait
//! for loading OHLCV data from Parquet files. Parquet is a columnar format that provides
//! excellent compression and fast analytical queries.
//!
//! # Parquet File Format
//!
//! The expected Parquet schema is:
//! - `date`: INT32 or INT64 (YYYYMMDD format)
//! - `open`: INT64 (price in KRW)
//! - `high`: INT64 (price in KRW)
//! - `low`: INT64 (price in KRW)
//! - `close`: INT64 (price in KRW)
//! - `volume`: INT64 (shares)
//!
//! # File Naming Convention
//!
//! Parquet files should be named after the stock symbol with `.parquet` extension:
//! - `005930.parquet` for Samsung Electronics
//! - `000660.parquet` for SK Hynix
//!
//! # Example
//!
//! ```ignore
//! use std::path::PathBuf;
//! use krx_data::parquet::ParquetDataProvider;
//! use krx_data::{DataProvider, Symbol};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut provider = ParquetDataProvider::new("./data");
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
use std::fs::{self, File};
use std::path::PathBuf;
use std::sync::Arc;

use arrow::array::{Array, Int32Array, Int64Array};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::error::DataError;
use crate::ohlcv::OHLCV;
use crate::symbol::Symbol;
use crate::traits::DataProvider;

/// A data provider that loads OHLCV data from Parquet files.
///
/// This provider reads Parquet files from a specified directory, with each file
/// containing price data for a single stock symbol. Files are named after
/// the stock symbol (e.g., `005930.parquet` for Samsung Electronics).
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
/// modification. For concurrent access, wrap in `Arc<RwLock<ParquetDataProvider>>`.
///
/// # Examples
///
/// ```ignore
/// use krx_data::parquet::ParquetDataProvider;
///
/// let provider = ParquetDataProvider::new("./data/ohlcv");
/// ```
#[derive(Debug)]
pub struct ParquetDataProvider {
    /// Directory containing Parquet files
    data_dir: PathBuf,
    /// Cache of loaded OHLCV data keyed by symbol
    cache: HashMap<Symbol, Vec<OHLCV>>,
}

impl ParquetDataProvider {
    /// Creates a new Parquet data provider for the given directory.
    ///
    /// The directory should contain Parquet files named after stock symbols
    /// (e.g., `005930.parquet`, `000660.parquet`).
    ///
    /// # Arguments
    ///
    /// * `data_dir` - Path to the directory containing Parquet files
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::parquet::ParquetDataProvider;
    /// use krx_data::DataProvider;
    ///
    /// let provider = ParquetDataProvider::new("./data/ohlcv");
    /// assert_eq!(provider.name(), "ParquetDataProvider");
    /// ```
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            cache: HashMap::new(),
        }
    }

    /// Returns the path to the Parquet file for a given symbol.
    ///
    /// The file path is constructed as `{data_dir}/{symbol}.parquet`.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock symbol
    ///
    /// # Returns
    ///
    /// The full path to the Parquet file for the symbol.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::parquet::ParquetDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let provider = ParquetDataProvider::new("/data/ohlcv");
    /// let samsung = Symbol::new("005930");
    /// let path = provider.file_path(&samsung);
    /// assert_eq!(path.to_str().unwrap(), "/data/ohlcv/005930.parquet");
    /// ```
    #[inline]
    pub fn file_path(&self, symbol: &Symbol) -> PathBuf {
        self.data_dir.join(format!("{}.parquet", symbol.as_str()))
    }

    /// Loads OHLCV data for a symbol from its Parquet file into the cache.
    ///
    /// This method reads the Parquet file for the specified symbol and stores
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
    /// * `Err(DataError)` - Failed to load or parse the Parquet file
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The Parquet file does not exist
    /// - The Parquet file cannot be read
    /// - The Parquet schema doesn't match expected columns
    /// - The data is malformed
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use krx_data::parquet::ParquetDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let mut provider = ParquetDataProvider::new("./data");
    /// let samsung = Symbol::new("005930");
    /// provider.load_symbol(&samsung).await?;
    /// ```
    pub async fn load_symbol(&mut self, symbol: &Symbol) -> Result<(), DataError> {
        let path = self.file_path(symbol);

        // Check if file exists
        if !path.exists() {
            return Err(DataError::symbol_not_found(symbol.as_str()));
        }

        // Open the Parquet file
        let file = File::open(&path)?;

        // Create reader
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| DataError::parse(format!("Failed to read Parquet file: {}", e)))?;

        let reader = builder
            .build()
            .map_err(|e| DataError::parse(format!("Failed to build Parquet reader: {}", e)))?;

        // Read all record batches and convert to OHLCV
        let mut bars = Vec::new();
        for batch_result in reader {
            let batch = batch_result
                .map_err(|e| DataError::parse(format!("Failed to read record batch: {}", e)))?;

            let batch_bars = self.parse_record_batch(&batch)?;
            bars.extend(batch_bars);
        }

        // Sort by date ascending
        bars.sort_by_key(|bar: &OHLCV| bar.date);

        // Filter out invalid bars.
        //
        // `is_valid()` rejects any bar with a non-positive OHLC — which is exactly
        // what a Korean trading halt looks like in the source data (0 로 채워진 바).
        // Dropping them silently leaves an invisible hole in the series: the backtest
        // then values that position at 0 on those days and reports a drawdown that
        // never happened. Count and log so the hole is at least visible.
        let total = bars.len();
        let valid_bars: Vec<OHLCV> = bars.into_iter().filter(|bar| bar.is_valid()).collect();
        let dropped = total - valid_bars.len();
        if dropped > 0 {
            tracing::warn!(
                "{}: dropped {}/{} invalid OHLCV bars (거래정지·데이터 갭 추정) — \
                 시계열에 구멍이 남는다",
                symbol.as_str(),
                dropped,
                total
            );
        }

        self.cache.insert(symbol.clone(), valid_bars);
        Ok(())
    }

    /// Parses a RecordBatch into OHLCV records.
    fn parse_record_batch(&self, batch: &RecordBatch) -> Result<Vec<OHLCV>, DataError> {
        let num_rows = batch.num_rows();
        if num_rows == 0 {
            return Ok(Vec::new());
        }

        // Get columns by name
        let date_col = self.get_date_column(batch)?;
        let open_col = self.get_int64_column(batch, "open")?;
        let high_col = self.get_int64_column(batch, "high")?;
        let low_col = self.get_int64_column(batch, "low")?;
        let close_col = self.get_int64_column(batch, "close")?;
        let volume_col = self.get_int64_column(batch, "volume")?;

        // Optional amount column
        let amount_col = self.try_get_int64_column(batch, "amount");

        let mut bars = Vec::with_capacity(num_rows);

        for i in 0..num_rows {
            // Skip rows with null values in required columns
            if date_col.is_null(i)
                || open_col.is_null(i)
                || high_col.is_null(i)
                || low_col.is_null(i)
                || close_col.is_null(i)
                || volume_col.is_null(i)
            {
                continue;
            }

            let date = date_col.value(i);
            let open = open_col.value(i);
            let high = high_col.value(i);
            let low = low_col.value(i);
            let close = close_col.value(i);
            let volume = volume_col.value(i);

            let mut bar = OHLCV::new(date, open, high, low, close, volume);

            // Set amount if column exists and value is not null
            if let Some(ref amount_arr) = amount_col
                && !amount_arr.is_null(i)
            {
                bar = bar.with_amount(amount_arr.value(i));
            }

            bars.push(bar);
        }

        Ok(bars)
    }

    fn get_date_column(&self, batch: &RecordBatch) -> Result<Arc<Int32Array>, DataError> {
        let col_idx = batch
            .schema()
            .index_of("date")
            .map_err(|_| DataError::invalid_format("Missing column: date".to_string()))?;

        let col = batch.column(col_idx);

        if let Some(arr) = col.as_any().downcast_ref::<Int32Array>() {
            return Ok(Arc::new(arr.clone()));
        }

        // INT64 fallback for pykrx-generated parquet files
        if let Some(arr) = col.as_any().downcast_ref::<Int64Array>() {
            let int32_values: Int32Array = arr.iter().map(|opt| opt.map(|v| v as i32)).collect();
            return Ok(Arc::new(int32_values));
        }

        Err(DataError::invalid_format(
            "Column 'date' is not INT32 or INT64".to_string(),
        ))
    }

    /// Gets an INT64 column from the record batch.
    fn get_int64_column(
        &self,
        batch: &RecordBatch,
        name: &str,
    ) -> Result<Arc<Int64Array>, DataError> {
        let col_idx = batch
            .schema()
            .index_of(name)
            .map_err(|_| DataError::invalid_format(format!("Missing column: {}", name)))?;

        let col = batch.column(col_idx);
        col.as_any()
            .downcast_ref::<Int64Array>()
            .map(|arr| Arc::new(arr.clone()))
            .ok_or_else(|| DataError::invalid_format(format!("Column '{}' is not INT64", name)))
    }

    /// Tries to get an INT64 column from the record batch, returning None if not found.
    fn try_get_int64_column(&self, batch: &RecordBatch, name: &str) -> Option<Arc<Int64Array>> {
        let col_idx = batch.schema().index_of(name).ok()?;
        let col = batch.column(col_idx);
        col.as_any()
            .downcast_ref::<Int64Array>()
            .map(|arr| Arc::new(arr.clone()))
    }

    /// Returns the number of symbols currently cached.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::parquet::ParquetDataProvider;
    ///
    /// let provider = ParquetDataProvider::new("./data");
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
    /// use krx_data::parquet::ParquetDataProvider;
    /// use krx_data::Symbol;
    ///
    /// let provider = ParquetDataProvider::new("./data");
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
    /// use krx_data::parquet::ParquetDataProvider;
    ///
    /// let mut provider = ParquetDataProvider::new("./data");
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
    /// use krx_data::parquet::ParquetDataProvider;
    /// use std::path::Path;
    ///
    /// let provider = ParquetDataProvider::new("./data/ohlcv");
    /// assert_eq!(provider.data_dir(), Path::new("./data/ohlcv"));
    /// ```
    #[inline]
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }
}

#[async_trait]
impl DataProvider for ParquetDataProvider {
    /// Gets OHLCV data for a symbol within a date range.
    ///
    /// If the symbol is not cached, this method will return an error indicating
    /// the symbol needs to be loaded first.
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
    /// This method scans the data directory for `.parquet` files and extracts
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

            // Check for .parquet extension
            if path.extension().and_then(|s| s.to_str()) != Some("parquet") {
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
        "ParquetDataProvider"
    }
}

#[cfg(test)]
#[allow(
    clippy::iter_cloned_collect,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod tests {
    use super::*;
    use arrow::array::ArrayRef;
    use arrow::datatypes::{DataType, Field, Schema};
    use parquet::arrow::ArrowWriter;
    use std::sync::Arc;
    use tempfile::TempDir;

    /// Helper function to create a test Parquet file.
    fn create_test_parquet(
        dir: &TempDir,
        symbol: &str,
        dates: &[i32],
        opens: &[i64],
        highs: &[i64],
        lows: &[i64],
        closes: &[i64],
        volumes: &[i64],
    ) -> PathBuf {
        let path = dir.path().join(format!("{}.parquet", symbol));

        // Create schema
        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("volume", DataType::Int64, false),
        ]));

        // Create arrays
        let date_arr: ArrayRef = Arc::new(Int32Array::from(dates.to_vec()));
        let open_arr: ArrayRef = Arc::new(Int64Array::from(opens.to_vec()));
        let high_arr: ArrayRef = Arc::new(Int64Array::from(highs.to_vec()));
        let low_arr: ArrayRef = Arc::new(Int64Array::from(lows.to_vec()));
        let close_arr: ArrayRef = Arc::new(Int64Array::from(closes.to_vec()));
        let volume_arr: ArrayRef = Arc::new(Int64Array::from(volumes.to_vec()));

        // Create record batch
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![date_arr, open_arr, high_arr, low_arr, close_arr, volume_arr],
        )
        .unwrap();

        // Write to Parquet file
        let file = File::create(&path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();

        path
    }

    /// Helper function to create a test Parquet file with amount column.
    fn create_test_parquet_with_amount(
        dir: &TempDir,
        symbol: &str,
        dates: &[i32],
        opens: &[i64],
        highs: &[i64],
        lows: &[i64],
        closes: &[i64],
        volumes: &[i64],
        amounts: &[i64],
    ) -> PathBuf {
        let path = dir.path().join(format!("{}.parquet", symbol));

        // Create schema with amount
        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("volume", DataType::Int64, false),
            Field::new("amount", DataType::Int64, false),
        ]));

        // Create arrays
        let date_arr: ArrayRef = Arc::new(Int32Array::from(dates.to_vec()));
        let open_arr: ArrayRef = Arc::new(Int64Array::from(opens.to_vec()));
        let high_arr: ArrayRef = Arc::new(Int64Array::from(highs.to_vec()));
        let low_arr: ArrayRef = Arc::new(Int64Array::from(lows.to_vec()));
        let close_arr: ArrayRef = Arc::new(Int64Array::from(closes.to_vec()));
        let volume_arr: ArrayRef = Arc::new(Int64Array::from(volumes.to_vec()));
        let amount_arr: ArrayRef = Arc::new(Int64Array::from(amounts.to_vec()));

        // Create record batch
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                date_arr, open_arr, high_arr, low_arr, close_arr, volume_arr, amount_arr,
            ],
        )
        .unwrap();

        // Write to Parquet file
        let file = File::create(&path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();

        path
    }

    /// Sample data for testing.
    fn sample_data() -> (Vec<i32>, Vec<i64>, Vec<i64>, Vec<i64>, Vec<i64>, Vec<i64>) {
        let dates = vec![20250102, 20250103, 20250106, 20250107, 20250108];
        let opens = vec![70000, 70500, 71500, 72500, 73000];
        let highs = vec![71000, 72000, 73000, 74000, 73500];
        let lows = vec![69500, 70000, 71000, 72000, 71500];
        let closes = vec![70500, 71500, 72500, 73000, 72000];
        let volumes = vec![1000000, 1200000, 1500000, 1300000, 1100000];
        (dates, opens, highs, lows, closes, volumes)
    }

    #[test]
    fn test_parquet_provider_new() {
        let provider = ParquetDataProvider::new("./data");
        assert_eq!(provider.name(), "ParquetDataProvider");
        assert_eq!(provider.cached_symbol_count(), 0);
    }

    #[test]
    fn test_file_path() {
        let provider = ParquetDataProvider::new("/data/ohlcv");
        let samsung = Symbol::new("005930");
        let path = provider.file_path(&samsung);
        assert_eq!(path.to_str().unwrap(), "/data/ohlcv/005930.parquet");
    }

    #[test]
    fn test_file_path_relative() {
        let provider = ParquetDataProvider::new("./data");
        let symbol = Symbol::new("000660");
        let path = provider.file_path(&symbol);
        assert_eq!(path.to_str().unwrap(), "./data/000660.parquet");
    }

    #[tokio::test]
    async fn test_load_symbol() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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
        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let unknown = Symbol::new("999999");

        let result = provider.load_symbol(&unknown).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().is_symbol_not_found());
    }

    #[tokio::test]
    async fn test_get_ohlcv_cached() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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

        // Check last bar
        assert_eq!(bars[4].date, 20250108);
        assert_eq!(bars[4].close, 72000);
    }

    #[tokio::test]
    async fn test_get_ohlcv_date_range() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );
        create_test_parquet(
            &temp_dir, "000660", &dates, &opens, &highs, &lows, &closes, &volumes,
        );
        create_test_parquet(
            &temp_dir, "035420", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        // Create non-Parquet file (should be ignored)
        let _ = fs::File::create(temp_dir.path().join("readme.txt"));

        // Create invalid symbol file (should be ignored)
        let _ = fs::File::create(temp_dir.path().join("invalid.parquet"));

        let provider = ParquetDataProvider::new(temp_dir.path());
        let symbols = provider.list_symbols().await.unwrap();

        assert_eq!(symbols.len(), 3);
        assert!(symbols.contains(&Symbol::new("000660")));
        assert!(symbols.contains(&Symbol::new("005930")));
        assert!(symbols.contains(&Symbol::new("035420")));
    }

    #[tokio::test]
    async fn test_list_symbols_empty_dir() {
        let temp_dir = TempDir::new().unwrap();
        let provider = ParquetDataProvider::new(temp_dir.path());
        let symbols = provider.list_symbols().await.unwrap();
        assert!(symbols.is_empty());
    }

    #[tokio::test]
    async fn test_list_symbols_nonexistent_dir() {
        let provider = ParquetDataProvider::new("/nonexistent/path");
        let symbols = provider.list_symbols().await.unwrap();
        assert!(symbols.is_empty());
    }

    #[test]
    fn test_clear_cache() {
        let mut provider = ParquetDataProvider::new("./data");
        // Manually insert into cache for testing
        provider.cache.insert(Symbol::new("005930"), vec![]);
        provider.cache.insert(Symbol::new("000660"), vec![]);

        assert_eq!(provider.cached_symbol_count(), 2);

        provider.clear_cache();
        assert_eq!(provider.cached_symbol_count(), 0);
    }

    #[test]
    fn test_is_cached() {
        let mut provider = ParquetDataProvider::new("./data");
        let samsung = Symbol::new("005930");

        assert!(!provider.is_cached(&samsung));

        provider.cache.insert(samsung.clone(), vec![]);

        assert!(provider.is_cached(&samsung));
    }

    #[test]
    fn test_data_dir() {
        let provider = ParquetDataProvider::new("./data/ohlcv");
        assert_eq!(provider.data_dir().to_str().unwrap(), "./data/ohlcv");
    }

    #[tokio::test]
    async fn test_load_parquet_with_amount() {
        let temp_dir = TempDir::new().unwrap();
        let dates = vec![20250102, 20250103];
        let opens = vec![70000, 70500];
        let highs = vec![71000, 72000];
        let lows = vec![69500, 70000];
        let closes = vec![70500, 71500];
        let volumes = vec![1000000, 1200000];
        let amounts = vec![70500000000i64, 85800000000i64];

        create_test_parquet_with_amount(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes, &amounts,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].amount, 70500000000);
        assert_eq!(bars[1].amount, 85800000000);
    }

    #[tokio::test]
    async fn test_load_parquet_unsorted_dates() {
        let temp_dir = TempDir::new().unwrap();
        // Unsorted dates
        let dates = vec![20250108, 20250102, 20250106];
        let opens = vec![73000, 70000, 71500];
        let highs = vec![73500, 71000, 73000];
        let lows = vec![71500, 69500, 71000];
        let closes = vec![72000, 70500, 72500];
        let volumes = vec![1100000, 1000000, 1500000];

        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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
    async fn test_load_parquet_filters_invalid_bars() {
        let temp_dir = TempDir::new().unwrap();
        // One valid bar and one invalid bar (high < low)
        let dates = vec![20250102, 20250103];
        let opens = vec![70000, 70000];
        let highs = vec![71000, 69000]; // Second bar: high < low (invalid)
        let lows = vec![69500, 71000];
        let closes = vec![70500, 70500];
        let volumes = vec![1000000, 1000000];

        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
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
        let provider = ParquetDataProvider::new("./data");
        assert_eq!(provider.name(), "ParquetDataProvider");
    }

    #[tokio::test]
    async fn test_has_symbol() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let provider = ParquetDataProvider::new(temp_dir.path());

        let samsung = Symbol::new("005930");
        let unknown = Symbol::new("999999");

        assert!(provider.has_symbol(&samsung).await);
        assert!(!provider.has_symbol(&unknown).await);
    }

    #[tokio::test]
    async fn test_multiple_symbols() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );
        create_test_parquet(
            &temp_dir, "000660", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());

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

    #[tokio::test]
    async fn test_get_ohlcv_not_loaded() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        // Try to get data without loading first
        let result = provider.get_ohlcv(&samsung, 20250102, 20250108).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().is_invalid_format());
    }

    #[tokio::test]
    async fn test_empty_parquet_file() {
        let temp_dir = TempDir::new().unwrap();
        // Create parquet with no data
        let dates: Vec<i32> = vec![];
        let opens: Vec<i64> = vec![];
        let highs: Vec<i64> = vec![];
        let lows: Vec<i64> = vec![];
        let closes: Vec<i64> = vec![];
        let volumes: Vec<i64> = vec![];

        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        // Load should succeed
        provider.load_symbol(&samsung).await.unwrap();

        // But getting data should fail with no data for range
        let result = provider.get_ohlcv(&samsung, 20250101, 20250131).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().is_no_data_for_range());
    }

    #[tokio::test]
    async fn test_reload_symbol() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        // Load symbol
        provider.load_symbol(&samsung).await.unwrap();
        let bars1 = provider
            .get_ohlcv(&samsung, 20250102, 20250108)
            .await
            .unwrap();
        assert_eq!(bars1.len(), 5);

        // Reload symbol (should replace cache)
        provider.load_symbol(&samsung).await.unwrap();
        let bars2 = provider
            .get_ohlcv(&samsung, 20250102, 20250108)
            .await
            .unwrap();
        assert_eq!(bars2.len(), 5);

        // Still only 1 symbol in cache
        assert_eq!(provider.cached_symbol_count(), 1);
    }

    #[tokio::test]
    async fn test_single_row_parquet() {
        let temp_dir = TempDir::new().unwrap();
        let dates = vec![20250102];
        let opens = vec![70000];
        let highs = vec![71000];
        let lows = vec![69500];
        let closes = vec![70500];
        let volumes = vec![1000000];

        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].date, 20250102);
        assert_eq!(bars[0].open, 70000);
    }

    fn create_test_parquet_with_int64_date(
        dir: &TempDir,
        symbol: &str,
        dates: &[i64],
        opens: &[i64],
        highs: &[i64],
        lows: &[i64],
        closes: &[i64],
        volumes: &[i64],
    ) -> PathBuf {
        let path = dir.path().join(format!("{}.parquet", symbol));

        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int64, false),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("volume", DataType::Int64, false),
        ]));

        let date_arr: ArrayRef = Arc::new(Int64Array::from(dates.to_vec()));
        let open_arr: ArrayRef = Arc::new(Int64Array::from(opens.to_vec()));
        let high_arr: ArrayRef = Arc::new(Int64Array::from(highs.to_vec()));
        let low_arr: ArrayRef = Arc::new(Int64Array::from(lows.to_vec()));
        let close_arr: ArrayRef = Arc::new(Int64Array::from(closes.to_vec()));
        let volume_arr: ArrayRef = Arc::new(Int64Array::from(volumes.to_vec()));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![date_arr, open_arr, high_arr, low_arr, close_arr, volume_arr],
        )
        .unwrap();

        let file = File::create(&path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();

        path
    }

    #[tokio::test]
    async fn test_load_parquet_with_int64_date() {
        let temp_dir = TempDir::new().unwrap();
        let dates: Vec<i64> = vec![20250102, 20250103, 20250106, 20250107, 20250108];
        let opens = vec![70000i64, 70500, 71500, 72500, 73000];
        let highs = vec![71000i64, 72000, 73000, 74000, 73500];
        let lows = vec![69500i64, 70000, 71000, 72000, 71500];
        let closes = vec![70500i64, 71500, 72500, 73000, 72000];
        let volumes = vec![1000000i64, 1200000, 1500000, 1300000, 1100000];

        create_test_parquet_with_int64_date(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");

        let result = provider.load_symbol(&samsung).await;
        assert!(result.is_ok());

        let bars = provider
            .get_ohlcv(&samsung, 20250102, 20250108)
            .await
            .unwrap();
        assert_eq!(bars.len(), 5);

        assert_eq!(bars[0].date, 20250102);
        assert_eq!(bars[0].open, 70000);
        assert_eq!(bars[0].close, 70500);

        assert_eq!(bars[4].date, 20250108);
        assert_eq!(bars[4].close, 72000);
    }

    #[tokio::test]
    async fn test_parquet_without_amount_defaults_to_zero() {
        let temp_dir = TempDir::new().unwrap();
        let (dates, opens, highs, lows, closes, volumes) = sample_data();
        create_test_parquet(
            &temp_dir, "005930", &dates, &opens, &highs, &lows, &closes, &volumes,
        );

        let mut provider = ParquetDataProvider::new(temp_dir.path());
        let samsung = Symbol::new("005930");
        provider.load_symbol(&samsung).await.unwrap();

        let bars = provider
            .get_ohlcv(&samsung, 20250101, 20250131)
            .await
            .unwrap();
        // All amounts should be 0 (default) since the column wasn't present
        for bar in &bars {
            assert_eq!(bar.amount, 0);
        }
    }
}
