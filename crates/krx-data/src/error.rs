//! Error types for the krx-data crate.
//!
//! This module defines the common error types used throughout the data provider
//! implementations. The `DataError` enum covers all common data loading error variants
//! including symbol not found, date range issues, parsing failures, I/O errors, and
//! network errors.
//!
//! # Examples
//!
//! ```
//! use krx_data::DataError;
//!
//! // Symbol not found error
//! let err = DataError::SymbolNotFound("INVALID".to_string());
//! assert!(err.to_string().contains("INVALID"));
//!
//! // No data for date range error
//! let err = DataError::NoDataForRange { start: 20240101, end: 20240131 };
//! assert!(err.to_string().contains("20240101"));
//! assert!(err.to_string().contains("20240131"));
//!
//! // Parse error
//! let err = DataError::Parse("invalid OHLCV format".to_string());
//! assert!(err.to_string().contains("invalid OHLCV format"));
//! ```

use thiserror::Error;

/// Errors that can occur when loading or fetching market data.
///
/// This enum covers all common data loading error variants including:
/// - Symbol not found in data source
/// - No data available for requested date range
/// - Invalid data format during parsing
/// - I/O errors when reading files
/// - Parse errors for malformed data
/// - Network errors when fetching from APIs
///
/// # Examples
///
/// ```
/// use krx_data::DataError;
///
/// fn fetch_data(symbol: &str) -> Result<Vec<u8>, DataError> {
///     if symbol.is_empty() {
///         return Err(DataError::SymbolNotFound(symbol.to_string()));
///     }
///     // ... fetch logic
///     Ok(vec![])
/// }
///
/// let result = fetch_data("");
/// assert!(matches!(result, Err(DataError::SymbolNotFound(_))));
/// ```
#[derive(Debug, Error)]
pub enum DataError {
    /// Symbol was not found in the data source.
    ///
    /// This error occurs when attempting to fetch data for a symbol that
    /// doesn't exist or is not available in the data provider.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::SymbolNotFound("XYZ123".to_string());
    /// assert_eq!(format!("{}", err), "Symbol not found: XYZ123");
    /// ```
    #[error("Symbol not found: {0}")]
    SymbolNotFound(String),

    /// No data is available for the requested date range.
    ///
    /// This error occurs when the data source has no data for the specified
    /// start and end dates. This could be because the dates are outside the
    /// available data range, or the symbol wasn't traded during that period.
    ///
    /// # Fields
    ///
    /// * `start` - Start date in YYYYMMDD format (e.g., 20240101)
    /// * `end` - End date in YYYYMMDD format (e.g., 20240131)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::NoDataForRange { start: 20240101, end: 20240131 };
    /// assert!(err.to_string().contains("20240101"));
    /// ```
    #[error("No data for date range: {start} to {end}")]
    NoDataForRange {
        /// Start date in YYYYMMDD format.
        start: i32,
        /// End date in YYYYMMDD format.
        end: i32,
    },

    /// The data format is invalid or unexpected.
    ///
    /// This error occurs when the data source returns data in an unexpected
    /// format that cannot be parsed. This might be due to schema changes,
    /// corrupt data, or incompatible data versions.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::InvalidFormat("missing close price column".to_string());
    /// assert!(err.to_string().contains("missing close price column"));
    /// ```
    #[error("Invalid data format: {0}")]
    InvalidFormat(String),

    /// An I/O error occurred while reading data.
    ///
    /// This error wraps standard I/O errors that occur when reading from
    /// files, such as file not found, permission denied, or disk errors.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    /// use std::io;
    ///
    /// let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
    /// let err: DataError = io_err.into();
    /// assert!(err.to_string().contains("file not found"));
    /// ```
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Failed to parse data from the source.
    ///
    /// This error occurs when parsing fails due to malformed data, invalid
    /// values, or unexpected structure. Unlike `InvalidFormat`, this error
    /// indicates the data was received but couldn't be parsed correctly.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::Parse("invalid price value: 'abc'".to_string());
    /// assert!(err.to_string().contains("invalid price value"));
    /// ```
    #[error("Parse error: {0}")]
    Parse(String),

    /// A network error occurred while fetching data.
    ///
    /// This error occurs when network operations fail, such as connection
    /// timeouts, DNS resolution failures, or HTTP errors.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::Network("connection timeout".to_string());
    /// assert!(err.to_string().contains("connection timeout"));
    /// ```
    #[error("Network error: {0}")]
    Network(String),
}

impl DataError {
    /// Creates a new `SymbolNotFound` error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::symbol_not_found("005930");
    /// assert!(matches!(err, DataError::SymbolNotFound(_)));
    /// ```
    #[inline]
    pub fn symbol_not_found(symbol: impl Into<String>) -> Self {
        DataError::SymbolNotFound(symbol.into())
    }

    /// Creates a new `NoDataForRange` error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::no_data_for_range(20240101, 20240131);
    /// assert!(matches!(err, DataError::NoDataForRange { .. }));
    /// ```
    #[inline]
    pub fn no_data_for_range(start: i32, end: i32) -> Self {
        DataError::NoDataForRange { start, end }
    }

    /// Creates a new `InvalidFormat` error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::invalid_format("bad schema");
    /// assert!(matches!(err, DataError::InvalidFormat(_)));
    /// ```
    #[inline]
    pub fn invalid_format(msg: impl Into<String>) -> Self {
        DataError::InvalidFormat(msg.into())
    }

    /// Creates a new `Parse` error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::parse("invalid integer");
    /// assert!(matches!(err, DataError::Parse(_)));
    /// ```
    #[inline]
    pub fn parse(msg: impl Into<String>) -> Self {
        DataError::Parse(msg.into())
    }

    /// Creates a new `Network` error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let err = DataError::network("timeout");
    /// assert!(matches!(err, DataError::Network(_)));
    /// ```
    #[inline]
    pub fn network(msg: impl Into<String>) -> Self {
        DataError::Network(msg.into())
    }

    /// Returns `true` if this is a `SymbolNotFound` error.
    #[inline]
    pub fn is_symbol_not_found(&self) -> bool {
        matches!(self, DataError::SymbolNotFound(_))
    }

    /// Returns `true` if this is a `NoDataForRange` error.
    #[inline]
    pub fn is_no_data_for_range(&self) -> bool {
        matches!(self, DataError::NoDataForRange { .. })
    }

    /// Returns `true` if this is an `InvalidFormat` error.
    #[inline]
    pub fn is_invalid_format(&self) -> bool {
        matches!(self, DataError::InvalidFormat(_))
    }

    /// Returns `true` if this is an `Io` error.
    #[inline]
    pub fn is_io(&self) -> bool {
        matches!(self, DataError::Io(_))
    }

    /// Returns `true` if this is a `Parse` error.
    #[inline]
    pub fn is_parse(&self) -> bool {
        matches!(self, DataError::Parse(_))
    }

    /// Returns `true` if this is a `Network` error.
    #[inline]
    pub fn is_network(&self) -> bool {
        matches!(self, DataError::Network(_))
    }

    /// Returns `true` if this error is recoverable (network/timeout errors).
    ///
    /// Recoverable errors are typically transient and may succeed on retry.
    /// This includes network errors. Non-recoverable errors like symbol not
    /// found or invalid format will likely fail on retry as well.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::DataError;
    ///
    /// let network_err = DataError::network("timeout");
    /// assert!(network_err.is_recoverable());
    ///
    /// let symbol_err = DataError::symbol_not_found("INVALID");
    /// assert!(!symbol_err.is_recoverable());
    /// ```
    #[inline]
    pub fn is_recoverable(&self) -> bool {
        matches!(self, DataError::Network(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn test_symbol_not_found() {
        let err = DataError::SymbolNotFound("005930".to_string());
        assert_eq!(format!("{}", err), "Symbol not found: 005930");
        assert!(err.is_symbol_not_found());
        assert!(!err.is_no_data_for_range());
    }

    #[test]
    fn test_no_data_for_range() {
        let err = DataError::NoDataForRange {
            start: 20240101,
            end: 20240131,
        };
        assert_eq!(
            format!("{}", err),
            "No data for date range: 20240101 to 20240131"
        );
        assert!(err.is_no_data_for_range());
        assert!(!err.is_symbol_not_found());
    }

    #[test]
    fn test_invalid_format() {
        let err = DataError::InvalidFormat("missing column: close".to_string());
        assert_eq!(
            format!("{}", err),
            "Invalid data format: missing column: close"
        );
        assert!(err.is_invalid_format());
    }

    #[test]
    fn test_io_error() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
        let err: DataError = io_err.into();
        assert!(err.to_string().contains("file not found"));
        assert!(err.is_io());
    }

    #[test]
    fn test_io_error_from_conversion() {
        let io_err = io::Error::new(io::ErrorKind::PermissionDenied, "access denied");
        let err = DataError::from(io_err);
        assert!(err.is_io());
        assert!(err.to_string().contains("access denied"));
    }

    #[test]
    fn test_parse_error() {
        let err = DataError::Parse("invalid integer: 'abc'".to_string());
        assert_eq!(format!("{}", err), "Parse error: invalid integer: 'abc'");
        assert!(err.is_parse());
    }

    #[test]
    fn test_network_error() {
        let err = DataError::Network("connection refused".to_string());
        assert_eq!(format!("{}", err), "Network error: connection refused");
        assert!(err.is_network());
    }

    #[test]
    fn test_symbol_not_found_constructor() {
        let err = DataError::symbol_not_found("005930");
        assert!(matches!(err, DataError::SymbolNotFound(s) if s == "005930"));
    }

    #[test]
    fn test_no_data_for_range_constructor() {
        let err = DataError::no_data_for_range(20240101, 20240131);
        assert!(matches!(
            err,
            DataError::NoDataForRange {
                start: 20240101,
                end: 20240131
            }
        ));
    }

    #[test]
    fn test_invalid_format_constructor() {
        let err = DataError::invalid_format("bad schema");
        assert!(matches!(err, DataError::InvalidFormat(s) if s == "bad schema"));
    }

    #[test]
    fn test_parse_constructor() {
        let err = DataError::parse("invalid float");
        assert!(matches!(err, DataError::Parse(s) if s == "invalid float"));
    }

    #[test]
    fn test_network_constructor() {
        let err = DataError::network("timeout");
        assert!(matches!(err, DataError::Network(s) if s == "timeout"));
    }

    #[test]
    fn test_debug_impl() {
        let err = DataError::SymbolNotFound("TEST".to_string());
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("SymbolNotFound"));
        assert!(debug_str.contains("TEST"));
    }

    #[test]
    fn test_is_recoverable_network() {
        let err = DataError::network("timeout");
        assert!(err.is_recoverable());
    }

    #[test]
    fn test_is_recoverable_symbol_not_found() {
        let err = DataError::symbol_not_found("INVALID");
        assert!(!err.is_recoverable());
    }

    #[test]
    fn test_is_recoverable_parse() {
        let err = DataError::parse("bad data");
        assert!(!err.is_recoverable());
    }

    #[test]
    fn test_is_recoverable_io() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
        let err: DataError = io_err.into();
        assert!(!err.is_recoverable());
    }

    #[test]
    fn test_error_trait_impl() {
        fn assert_error<E: std::error::Error>(_: &E) {}

        let err = DataError::symbol_not_found("test");
        assert_error(&err);
    }

    #[test]
    fn test_error_source_io() {
        use std::error::Error;

        let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
        let err: DataError = io_err.into();
        assert!(err.source().is_some());
    }

    #[test]
    fn test_error_source_other_variants() {
        use std::error::Error;

        let err = DataError::symbol_not_found("test");
        assert!(err.source().is_none());

        let err = DataError::parse("bad");
        assert!(err.source().is_none());

        let err = DataError::network("timeout");
        assert!(err.source().is_none());
    }

    #[test]
    fn test_empty_string_symbol() {
        let err = DataError::symbol_not_found("");
        assert_eq!(format!("{}", err), "Symbol not found: ");
    }

    #[test]
    fn test_samsung_stock_code() {
        let err = DataError::symbol_not_found("005930");
        assert!(err.to_string().contains("005930"));
    }

    #[test]
    fn test_date_range_same_date() {
        let err = DataError::no_data_for_range(20240101, 20240101);
        assert!(err.to_string().contains("20240101 to 20240101"));
    }

    #[test]
    fn test_unicode_in_error_message() {
        let err = DataError::parse("한글 에러 메시지");
        assert!(err.to_string().contains("한글 에러 메시지"));
    }

    #[test]
    fn test_long_error_message() {
        let long_msg = "x".repeat(1000);
        let err = DataError::invalid_format(&long_msg);
        assert!(err.to_string().contains(&long_msg));
    }
}
