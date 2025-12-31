//! Market capitalization data loading from parquet files.
//!
//! This module provides types and functions for loading market cap data from
//! parquet files for point-in-time market cap ranking in backtesting.
//!
//! # File Format
//!
//! Market cap parquet files are stored as `YYYYMMDD.parquet` in the `data/market_cap/`
//! directory. Each file contains a snapshot of market cap data for all stocks on that date.
//!
//! Expected schema:
//! - `symbol`: String (stock ticker, e.g., "005930")
//! - `market_cap`: INT64 (market capitalization in KRW)
//! - `shares_outstanding`: INT64 (number of shares outstanding)
//! - `close`: INT64 (closing price in KRW)
//! - `volume`: INT64 (trading volume, optional)
//! - `trading_value`: INT64 (trading value in KRW, optional)
//!
//! # Examples
//!
//! ```ignore
//! use std::path::Path;
//! use krx_data::market_cap::{load_market_cap_for_date, get_market_cap_rank, get_top_n_by_market_cap};
//!
//! // Load market cap data for a specific date
//! let records = load_market_cap_for_date(Path::new("./data/market_cap"), 20241220);
//!
//! // Get rank for Samsung Electronics (rank 1 = largest market cap)
//! if let Some(rank) = get_market_cap_rank(&records, "005930") {
//!     println!("Samsung rank: {}", rank);
//! }
//!
//! // Get top 10 stocks by market cap
//! let top_10 = get_top_n_by_market_cap(&records, 10);
//! for symbol in &top_10 {
//!     println!("Top stock: {}", symbol);
//! }
//! ```

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::Path;
use std::sync::Arc;

use arrow::array::{Array, Int64Array, StringArray};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::{Deserialize, Serialize};

use crate::error::DataError;

/// Market capitalization record for a single stock.
///
/// Contains market cap and related metrics for a stock on a specific date.
/// All monetary values are in KRW (Korean Won).
///
/// # Fields
///
/// - `symbol`: Stock ticker (e.g., "005930" for Samsung Electronics)
/// - `market_cap`: Market capitalization in KRW (시가총액)
/// - `shares_outstanding`: Number of shares outstanding (상장주식수)
/// - `close`: Closing price in KRW (종가)
///
/// # Examples
///
/// ```
/// use krx_data::market_cap::MarketCapRecord;
///
/// let record = MarketCapRecord {
///     symbol: "005930".to_string(),
///     market_cap: 316_398_475_150_000,      // ~316조원
///     shares_outstanding: 5_969_782_550,
///     close: 53_000,
/// };
///
/// assert_eq!(record.symbol, "005930");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketCapRecord {
    /// Stock ticker symbol (e.g., "005930")
    pub symbol: String,
    /// Market capitalization in KRW (시가총액)
    pub market_cap: i64,
    /// Number of shares outstanding (상장주식수)
    pub shares_outstanding: i64,
    /// Closing price in KRW (종가)
    pub close: i64,
}

impl MarketCapRecord {
    /// Creates a new MarketCapRecord.
    ///
    /// # Arguments
    ///
    /// * `symbol` - Stock ticker symbol
    /// * `market_cap` - Market capitalization in KRW
    /// * `shares_outstanding` - Number of shares outstanding
    /// * `close` - Closing price in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::market_cap::MarketCapRecord;
    ///
    /// let record = MarketCapRecord::new(
    ///     "005930",
    ///     316_398_475_150_000,
    ///     5_969_782_550,
    ///     53_000,
    /// );
    /// assert_eq!(record.symbol, "005930");
    /// ```
    #[inline]
    pub fn new(
        symbol: impl Into<String>,
        market_cap: i64,
        shares_outstanding: i64,
        close: i64,
    ) -> Self {
        Self {
            symbol: symbol.into(),
            market_cap,
            shares_outstanding,
            close,
        }
    }
}

impl std::fmt::Display for MarketCapRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Format market cap in 조 (trillion) or 억 (hundred million)
        let market_cap_trillion = self.market_cap as f64 / 1_000_000_000_000.0;
        if market_cap_trillion >= 1.0 {
            write!(
                f,
                "{}: {:.1}조원 ({}주 @ {}원)",
                self.symbol, market_cap_trillion, self.shares_outstanding, self.close
            )
        } else {
            let market_cap_billion = self.market_cap as f64 / 100_000_000.0;
            write!(
                f,
                "{}: {:.0}억원 ({}주 @ {}원)",
                self.symbol, market_cap_billion, self.shares_outstanding, self.close
            )
        }
    }
}

/// Loads market capitalization data for a specific date from parquet files.
///
/// This function loads market cap data from a parquet file named `YYYYMMDD.parquet`
/// in the specified directory. If the exact date file doesn't exist, it will
/// search for the closest previous date file.
///
/// # Arguments
///
/// * `dir` - Directory containing market cap parquet files
/// * `date` - Date in YYYYMMDD format (e.g., 20241220)
///
/// # Returns
///
/// * `HashMap<String, MarketCapRecord>` - Map of symbol to market cap record.
///   Returns empty HashMap if no data is found.
///
/// # Examples
///
/// ```ignore
/// use std::path::Path;
/// use krx_data::market_cap::load_market_cap_for_date;
///
/// let records = load_market_cap_for_date(Path::new("./data/market_cap"), 20241220);
///
/// if let Some(samsung) = records.get("005930") {
///     println!("Samsung market cap: {}", samsung.market_cap);
/// }
/// ```
pub fn load_market_cap_for_date(dir: &Path, date: i32) -> HashMap<String, MarketCapRecord> {
    // Try exact date first
    let exact_path = dir.join(format!("{}.parquet", date));
    if exact_path.exists() {
        return load_from_parquet(&exact_path).unwrap_or_default();
    }

    // Search for closest previous date
    if let Some(closest_date) = find_closest_previous_date(dir, date) {
        let path = dir.join(format!("{}.parquet", closest_date));
        return load_from_parquet(&path).unwrap_or_default();
    }

    // No data found
    HashMap::new()
}

/// Finds the closest previous date file in the directory.
///
/// Scans the directory for parquet files named `YYYYMMDD.parquet` and returns
/// the largest date that is less than or equal to the target date.
///
/// # Arguments
///
/// * `dir` - Directory to search
/// * `target_date` - Target date in YYYYMMDD format
///
/// # Returns
///
/// * `Some(date)` - The closest previous date found
/// * `None` - No previous date files found
fn find_closest_previous_date(dir: &Path, target_date: i32) -> Option<i32> {
    if !dir.exists() {
        return None;
    }

    let entries = fs::read_dir(dir).ok()?;

    let mut closest: Option<i32> = None;

    for entry in entries.flatten() {
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        if path.extension().and_then(|s| s.to_str()) != Some("parquet") {
            continue;
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if let Ok(file_date) = stem.parse::<i32>() {
                // Check if it's a valid YYYYMMDD format
                let year = file_date / 10000;
                let month = (file_date / 100) % 100;
                let day = file_date % 100;

                if (1990..=2100).contains(&year)
                    && (1..=12).contains(&month)
                    && (1..=31).contains(&day)
                    && file_date <= target_date
                {
                    match closest {
                        Some(current) if file_date > current => {
                            closest = Some(file_date);
                        }
                        None => {
                            closest = Some(file_date);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    closest
}

/// Loads market cap data from a parquet file.
///
/// # Arguments
///
/// * `path` - Path to the parquet file
///
/// # Returns
///
/// * `Ok(HashMap)` - Map of symbol to market cap record
/// * `Err(DataError)` - If the file cannot be read or parsed
fn load_from_parquet(path: &Path) -> Result<HashMap<String, MarketCapRecord>, DataError> {
    if !path.exists() {
        return Err(DataError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("File not found: {}", path.display()),
        )));
    }

    let file = File::open(path)?;

    let builder = ParquetRecordBatchReaderBuilder::try_new(file).map_err(|e| {
        DataError::parse(format!("Failed to read Parquet file: {}", e))
    })?;

    let reader = builder.build().map_err(|e| {
        DataError::parse(format!("Failed to build Parquet reader: {}", e))
    })?;

    let mut records = HashMap::new();

    for batch_result in reader {
        let batch = batch_result.map_err(|e| {
            DataError::parse(format!("Failed to read record batch: {}", e))
        })?;

        let batch_records = parse_record_batch(&batch)?;
        for record in batch_records {
            records.insert(record.symbol.clone(), record);
        }
    }

    Ok(records)
}

/// Parses a RecordBatch into MarketCapRecord structs.
fn parse_record_batch(batch: &RecordBatch) -> Result<Vec<MarketCapRecord>, DataError> {
    let num_rows = batch.num_rows();
    if num_rows == 0 {
        return Ok(Vec::new());
    }

    // Get required columns
    let symbol_col = get_string_column(batch, "symbol")?;
    let market_cap_col = get_int64_column(batch, "market_cap")?;
    let shares_col = get_int64_column(batch, "shares_outstanding")?;
    let close_col = get_int64_column(batch, "close")?;

    let mut records = Vec::with_capacity(num_rows);

    for i in 0..num_rows {
        // Skip rows with null values in required columns
        if symbol_col.is_null(i)
            || market_cap_col.is_null(i)
            || shares_col.is_null(i)
            || close_col.is_null(i)
        {
            continue;
        }

        let symbol = symbol_col.value(i).to_string();
        let market_cap = market_cap_col.value(i);
        let shares_outstanding = shares_col.value(i);
        let close = close_col.value(i);

        records.push(MarketCapRecord {
            symbol,
            market_cap,
            shares_outstanding,
            close,
        });
    }

    Ok(records)
}

/// Gets a String column from the record batch.
fn get_string_column(batch: &RecordBatch, name: &str) -> Result<Arc<StringArray>, DataError> {
    let col_idx = batch
        .schema()
        .index_of(name)
        .map_err(|_| DataError::invalid_format(format!("Missing column: {}", name)))?;

    let col = batch.column(col_idx);
    col.as_any()
        .downcast_ref::<StringArray>()
        .map(|arr| Arc::new(arr.clone()))
        .ok_or_else(|| DataError::invalid_format(format!("Column '{}' is not String", name)))
}

/// Gets an INT64 column from the record batch.
fn get_int64_column(batch: &RecordBatch, name: &str) -> Result<Arc<Int64Array>, DataError> {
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

/// Gets the market cap rank for a specific symbol.
///
/// Calculates the rank by counting how many stocks have a higher market cap.
/// Rank 1 means the largest market cap, rank 2 means second largest, etc.
///
/// # Arguments
///
/// * `records` - Map of symbol to market cap record
/// * `symbol` - The stock symbol to get rank for
///
/// # Returns
///
/// * `Some(rank)` - The 1-indexed rank (1 = largest market cap)
/// * `None` - If the symbol is not found in records
///
/// # Examples
///
/// ```
/// use std::collections::HashMap;
/// use krx_data::market_cap::{MarketCapRecord, get_market_cap_rank};
///
/// let mut records = HashMap::new();
/// records.insert("A".to_string(), MarketCapRecord::new("A", 300, 100, 3));
/// records.insert("B".to_string(), MarketCapRecord::new("B", 100, 100, 1));
/// records.insert("C".to_string(), MarketCapRecord::new("C", 200, 100, 2));
///
/// assert_eq!(get_market_cap_rank(&records, "A"), Some(1)); // Largest
/// assert_eq!(get_market_cap_rank(&records, "C"), Some(2)); // Second
/// assert_eq!(get_market_cap_rank(&records, "B"), Some(3)); // Third
/// assert_eq!(get_market_cap_rank(&records, "X"), None);    // Not found
/// ```
pub fn get_market_cap_rank(
    records: &HashMap<String, MarketCapRecord>,
    symbol: &str,
) -> Option<u32> {
    let target_record = records.get(symbol)?;
    let target_cap = target_record.market_cap;

    // Count how many stocks have a higher market cap
    let higher_count = records
        .values()
        .filter(|r| r.market_cap > target_cap)
        .count();

    // Rank is 1-indexed (rank 1 = largest)
    Some((higher_count + 1) as u32)
}

/// Gets the top N stocks by market capitalization.
///
/// Returns a list of stock symbols sorted by market cap in descending order.
///
/// # Arguments
///
/// * `records` - Map of symbol to market cap record
/// * `n` - Number of top stocks to return
///
/// # Returns
///
/// Vector of stock symbols, sorted by market cap descending (largest first).
/// If `n` is larger than the number of records, returns all available symbols.
///
/// # Examples
///
/// ```
/// use std::collections::HashMap;
/// use krx_data::market_cap::{MarketCapRecord, get_top_n_by_market_cap};
///
/// let mut records = HashMap::new();
/// records.insert("A".to_string(), MarketCapRecord::new("A", 300, 100, 3));
/// records.insert("B".to_string(), MarketCapRecord::new("B", 100, 100, 1));
/// records.insert("C".to_string(), MarketCapRecord::new("C", 200, 100, 2));
///
/// let top_2 = get_top_n_by_market_cap(&records, 2);
/// assert_eq!(top_2, vec!["A".to_string(), "C".to_string()]);
///
/// let top_10 = get_top_n_by_market_cap(&records, 10);
/// assert_eq!(top_10.len(), 3); // Only 3 records available
/// ```
pub fn get_top_n_by_market_cap(
    records: &HashMap<String, MarketCapRecord>,
    n: usize,
) -> Vec<String> {
    // Collect records and sort by market cap descending
    let mut sorted: Vec<_> = records.values().collect();
    sorted.sort_by(|a, b| b.market_cap.cmp(&a.market_cap));

    // Take top N
    sorted
        .into_iter()
        .take(n)
        .map(|r| r.symbol.clone())
        .collect()
}

/// Lists available market cap dates in the directory.
///
/// Scans the directory for parquet files and returns all valid dates found.
///
/// # Arguments
///
/// * `dir` - Directory containing market cap parquet files
///
/// # Returns
///
/// Vector of dates in YYYYMMDD format, sorted ascending.
///
/// # Examples
///
/// ```ignore
/// use std::path::Path;
/// use krx_data::market_cap::list_available_dates;
///
/// let dates = list_available_dates(Path::new("./data/market_cap"));
/// for date in dates {
///     println!("Available: {}", date);
/// }
/// ```
pub fn list_available_dates(dir: &Path) -> Vec<i32> {
    if !dir.exists() {
        return Vec::new();
    }

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut dates = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        if path.extension().and_then(|s| s.to_str()) != Some("parquet") {
            continue;
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if let Ok(file_date) = stem.parse::<i32>() {
                // Validate YYYYMMDD format
                let year = file_date / 10000;
                let month = (file_date / 100) % 100;
                let day = file_date % 100;

                if (1990..=2100).contains(&year)
                    && (1..=12).contains(&month)
                    && (1..=31).contains(&day)
                {
                    dates.push(file_date);
                }
            }
        }
    }

    dates.sort();
    dates
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::ArrayRef;
    use arrow::datatypes::{DataType, Field, Schema};
    use parquet::arrow::ArrowWriter;
    use tempfile::TempDir;

    /// Helper function to create a test market cap parquet file.
    fn create_test_parquet(
        dir: &TempDir,
        date: i32,
        symbols: &[&str],
        market_caps: &[i64],
        shares: &[i64],
        closes: &[i64],
    ) -> std::path::PathBuf {
        let path = dir.path().join(format!("{}.parquet", date));

        let schema = Arc::new(Schema::new(vec![
            Field::new("symbol", DataType::Utf8, false),
            Field::new("market_cap", DataType::Int64, false),
            Field::new("shares_outstanding", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
        ]));

        let symbol_arr: ArrayRef = Arc::new(StringArray::from(
            symbols.iter().map(|s| *s).collect::<Vec<_>>(),
        ));
        let market_cap_arr: ArrayRef = Arc::new(Int64Array::from(market_caps.to_vec()));
        let shares_arr: ArrayRef = Arc::new(Int64Array::from(shares.to_vec()));
        let close_arr: ArrayRef = Arc::new(Int64Array::from(closes.to_vec()));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![symbol_arr, market_cap_arr, shares_arr, close_arr],
        )
        .unwrap();

        let file = File::create(&path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();

        path
    }

    // ==========================================================================
    // MarketCapRecord Tests
    // ==========================================================================

    #[test]
    fn test_market_cap_record_new() {
        let record = MarketCapRecord::new("005930", 316_398_475_150_000, 5_969_782_550, 53_000);

        assert_eq!(record.symbol, "005930");
        assert_eq!(record.market_cap, 316_398_475_150_000);
        assert_eq!(record.shares_outstanding, 5_969_782_550);
        assert_eq!(record.close, 53_000);
    }

    #[test]
    fn test_market_cap_record_display_trillion() {
        let record = MarketCapRecord::new("005930", 316_398_475_150_000, 5_969_782_550, 53_000);
        let display = format!("{}", record);
        assert!(display.contains("005930"));
        assert!(display.contains("조원"));
    }

    #[test]
    fn test_market_cap_record_display_billion() {
        let record = MarketCapRecord::new("123456", 50_000_000_000, 1_000_000, 50_000);
        let display = format!("{}", record);
        assert!(display.contains("123456"));
        assert!(display.contains("억원"));
    }

    #[test]
    fn test_market_cap_record_clone() {
        let record = MarketCapRecord::new("005930", 100, 100, 1);
        let cloned = record.clone();
        assert_eq!(record, cloned);
    }

    #[test]
    fn test_market_cap_record_serialization() {
        let record = MarketCapRecord::new("005930", 100, 50, 2);
        let json = serde_json::to_string(&record).unwrap();
        assert!(json.contains("\"symbol\":\"005930\""));
        assert!(json.contains("\"market_cap\":100"));
    }

    #[test]
    fn test_market_cap_record_deserialization() {
        let json = r#"{"symbol":"005930","market_cap":100,"shares_outstanding":50,"close":2}"#;
        let record: MarketCapRecord = serde_json::from_str(json).unwrap();
        assert_eq!(record.symbol, "005930");
        assert_eq!(record.market_cap, 100);
    }

    // ==========================================================================
    // Load Market Cap Tests
    // ==========================================================================

    #[test]
    fn test_load_market_cap_for_date() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(
            &temp_dir,
            20241220,
            &["005930", "000660", "373220"],
            &[300, 200, 100],
            &[100, 100, 100],
            &[3, 2, 1],
        );

        let records = load_market_cap_for_date(temp_dir.path(), 20241220);

        assert_eq!(records.len(), 3);
        assert!(records.contains_key("005930"));
        assert!(records.contains_key("000660"));
        assert!(records.contains_key("373220"));

        let samsung = records.get("005930").unwrap();
        assert_eq!(samsung.market_cap, 300);
    }

    #[test]
    fn test_load_market_cap_missing_date_finds_closest() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(
            &temp_dir,
            20241215,
            &["005930"],
            &[100],
            &[100],
            &[1],
        );

        // Request date 20241220, should find 20241215
        let records = load_market_cap_for_date(temp_dir.path(), 20241220);

        assert_eq!(records.len(), 1);
        assert!(records.contains_key("005930"));
    }

    #[test]
    fn test_load_market_cap_no_data() {
        let temp_dir = TempDir::new().unwrap();
        let records = load_market_cap_for_date(temp_dir.path(), 20241220);
        assert!(records.is_empty());
    }

    #[test]
    fn test_load_market_cap_nonexistent_dir() {
        let records = load_market_cap_for_date(Path::new("/nonexistent/path"), 20241220);
        assert!(records.is_empty());
    }

    #[test]
    fn test_load_market_cap_multiple_dates_finds_closest() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(&temp_dir, 20241210, &["A"], &[100], &[100], &[1]);
        create_test_parquet(&temp_dir, 20241215, &["B"], &[200], &[100], &[2]);
        create_test_parquet(&temp_dir, 20241225, &["C"], &[300], &[100], &[3]);

        // Request 20241220, should find 20241215 (not 20241225)
        let records = load_market_cap_for_date(temp_dir.path(), 20241220);

        assert_eq!(records.len(), 1);
        assert!(records.contains_key("B"));
    }

    // ==========================================================================
    // Get Market Cap Rank Tests
    // ==========================================================================

    #[test]
    fn test_get_market_cap_rank_basic() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 300, 100, 3));
        records.insert("B".to_string(), MarketCapRecord::new("B", 100, 100, 1));
        records.insert("C".to_string(), MarketCapRecord::new("C", 200, 100, 2));

        assert_eq!(get_market_cap_rank(&records, "A"), Some(1)); // Largest
        assert_eq!(get_market_cap_rank(&records, "C"), Some(2)); // Second
        assert_eq!(get_market_cap_rank(&records, "B"), Some(3)); // Third
    }

    #[test]
    fn test_get_market_cap_rank_not_found() {
        let records = HashMap::new();
        assert_eq!(get_market_cap_rank(&records, "X"), None);
    }

    #[test]
    fn test_get_market_cap_rank_single() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 100, 100, 1));

        assert_eq!(get_market_cap_rank(&records, "A"), Some(1));
    }

    #[test]
    fn test_get_market_cap_rank_equal_caps() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 100, 100, 1));
        records.insert("B".to_string(), MarketCapRecord::new("B", 100, 100, 1));
        records.insert("C".to_string(), MarketCapRecord::new("C", 100, 100, 1));

        // All have same market cap, so all should be rank 1
        assert_eq!(get_market_cap_rank(&records, "A"), Some(1));
        assert_eq!(get_market_cap_rank(&records, "B"), Some(1));
        assert_eq!(get_market_cap_rank(&records, "C"), Some(1));
    }

    // ==========================================================================
    // Get Top N Tests
    // ==========================================================================

    #[test]
    fn test_get_top_n_by_market_cap_basic() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 300, 100, 3));
        records.insert("B".to_string(), MarketCapRecord::new("B", 100, 100, 1));
        records.insert("C".to_string(), MarketCapRecord::new("C", 200, 100, 2));

        let top_2 = get_top_n_by_market_cap(&records, 2);
        assert_eq!(top_2.len(), 2);
        assert_eq!(top_2[0], "A"); // Largest
        assert_eq!(top_2[1], "C"); // Second
    }

    #[test]
    fn test_get_top_n_more_than_available() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 100, 100, 1));
        records.insert("B".to_string(), MarketCapRecord::new("B", 200, 100, 2));

        let top_10 = get_top_n_by_market_cap(&records, 10);
        assert_eq!(top_10.len(), 2);
    }

    #[test]
    fn test_get_top_n_empty() {
        let records: HashMap<String, MarketCapRecord> = HashMap::new();
        let top_5 = get_top_n_by_market_cap(&records, 5);
        assert!(top_5.is_empty());
    }

    #[test]
    fn test_get_top_n_zero() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 100, 100, 1));

        let top_0 = get_top_n_by_market_cap(&records, 0);
        assert!(top_0.is_empty());
    }

    #[test]
    fn test_get_top_n_single() {
        let mut records = HashMap::new();
        records.insert("A".to_string(), MarketCapRecord::new("A", 100, 100, 1));

        let top_1 = get_top_n_by_market_cap(&records, 1);
        assert_eq!(top_1, vec!["A"]);
    }

    // ==========================================================================
    // List Available Dates Tests
    // ==========================================================================

    #[test]
    fn test_list_available_dates() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(&temp_dir, 20241210, &["A"], &[100], &[100], &[1]);
        create_test_parquet(&temp_dir, 20241215, &["B"], &[200], &[100], &[2]);
        create_test_parquet(&temp_dir, 20241220, &["C"], &[300], &[100], &[3]);

        let dates = list_available_dates(temp_dir.path());

        assert_eq!(dates.len(), 3);
        assert_eq!(dates[0], 20241210);
        assert_eq!(dates[1], 20241215);
        assert_eq!(dates[2], 20241220);
    }

    #[test]
    fn test_list_available_dates_empty() {
        let temp_dir = TempDir::new().unwrap();
        let dates = list_available_dates(temp_dir.path());
        assert!(dates.is_empty());
    }

    #[test]
    fn test_list_available_dates_nonexistent_dir() {
        let dates = list_available_dates(Path::new("/nonexistent/path"));
        assert!(dates.is_empty());
    }

    #[test]
    fn test_list_available_dates_ignores_invalid_files() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(&temp_dir, 20241220, &["A"], &[100], &[100], &[1]);

        // Create invalid files that should be ignored
        let _ = File::create(temp_dir.path().join("readme.txt"));
        let _ = File::create(temp_dir.path().join("invalid.parquet"));
        let _ = File::create(temp_dir.path().join("_sync_metadata.json"));

        let dates = list_available_dates(temp_dir.path());
        assert_eq!(dates.len(), 1);
        assert_eq!(dates[0], 20241220);
    }

    // ==========================================================================
    // Integration Tests
    // ==========================================================================

    #[test]
    fn test_integration_full_workflow() {
        let temp_dir = TempDir::new().unwrap();

        // Create market cap data
        create_test_parquet(
            &temp_dir,
            20241220,
            &["005930", "000660", "373220", "207940", "005380"],
            &[316_398_475_150_000, 122_668_398_502_500, 83_655_000_000_000, 66_832_386_000_000, 44_082_108_205_500],
            &[5_969_782_550, 728_002_365, 234_000_000, 71_174_000, 209_416_191],
            &[53_000, 168_500, 357_500, 939_000, 210_500],
        );

        // Load data
        let records = load_market_cap_for_date(temp_dir.path(), 20241220);
        assert_eq!(records.len(), 5);

        // Check Samsung is rank 1
        assert_eq!(get_market_cap_rank(&records, "005930"), Some(1));

        // Check SK Hynix is rank 2
        assert_eq!(get_market_cap_rank(&records, "000660"), Some(2));

        // Get top 3
        let top_3 = get_top_n_by_market_cap(&records, 3);
        assert_eq!(top_3.len(), 3);
        assert_eq!(top_3[0], "005930"); // Samsung
        assert_eq!(top_3[1], "000660"); // SK Hynix
        assert_eq!(top_3[2], "373220"); // LG Energy Solution
    }

    #[test]
    fn test_find_closest_previous_date() {
        let temp_dir = TempDir::new().unwrap();
        create_test_parquet(&temp_dir, 20241210, &["A"], &[100], &[100], &[1]);
        create_test_parquet(&temp_dir, 20241215, &["B"], &[200], &[100], &[2]);
        create_test_parquet(&temp_dir, 20241225, &["C"], &[300], &[100], &[3]);

        // Exact match
        assert_eq!(find_closest_previous_date(temp_dir.path(), 20241215), Some(20241215));

        // Between dates
        assert_eq!(find_closest_previous_date(temp_dir.path(), 20241220), Some(20241215));

        // Before all dates
        assert_eq!(find_closest_previous_date(temp_dir.path(), 20241201), None);

        // After all dates
        assert_eq!(find_closest_previous_date(temp_dir.path(), 20241231), Some(20241225));
    }
}
