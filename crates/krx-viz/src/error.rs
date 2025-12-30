//! Error types for krx-viz
//!
//! This module provides the `VizError` enum for all error conditions
//! that can occur during chart generation and data visualization.
//!
//! # Example
//! ```
//! use krx_viz::error::{VizError, VizResult};
//!
//! fn process_data(data: &[f64]) -> VizResult<()> {
//!     if data.is_empty() {
//!         return Err(VizError::EmptyData);
//!     }
//!     Ok(())
//! }
//! ```

use thiserror::Error;

/// Errors that can occur during chart generation
#[derive(Error, Debug)]
pub enum VizError {
    /// Failed to create output file
    #[error("Failed to create output file: {path}")]
    FileCreation {
        /// Path to the file that could not be created
        path: String,
        /// The underlying I/O error
        #[source]
        source: std::io::Error,
    },

    /// Failed to render chart
    #[error("Chart rendering failed: {message}")]
    RenderError {
        /// Description of what went wrong during rendering
        message: String,
    },

    /// Invalid data provided
    #[error("Invalid data: {message}")]
    InvalidData {
        /// Description of why the data is invalid
        message: String,
    },

    /// Empty data series
    #[error("Cannot create chart with empty data")]
    EmptyData,

    /// Date parsing error
    #[error("Invalid date format: {date}")]
    InvalidDate {
        /// The invalid date value in YYYYMMDD format
        date: i32,
    },

    /// Mismatched data lengths
    #[error("Data length mismatch: expected {expected}, got {actual}")]
    LengthMismatch {
        /// Expected number of elements
        expected: usize,
        /// Actual number of elements
        actual: usize,
    },

    /// Configuration error
    #[error("Invalid configuration: {message}")]
    ConfigError {
        /// Description of the configuration problem
        message: String,
    },
}

/// Result type alias for VizError
pub type VizResult<T> = Result<T, VizError>;

impl From<std::io::Error> for VizError {
    fn from(err: std::io::Error) -> Self {
        VizError::FileCreation {
            path: String::new(),
            source: err,
        }
    }
}

// Helper constructors for ergonomic error creation
impl VizError {
    /// Create a FileCreation error with path context
    #[inline]
    pub fn file_creation(path: impl Into<String>, source: std::io::Error) -> Self {
        VizError::FileCreation {
            path: path.into(),
            source,
        }
    }

    /// Create a RenderError with message
    #[inline]
    pub fn render(message: impl Into<String>) -> Self {
        VizError::RenderError {
            message: message.into(),
        }
    }

    /// Create an InvalidData error with message
    #[inline]
    pub fn invalid_data(message: impl Into<String>) -> Self {
        VizError::InvalidData {
            message: message.into(),
        }
    }

    /// Create an InvalidDate error
    #[inline]
    pub fn invalid_date(date: i32) -> Self {
        VizError::InvalidDate { date }
    }

    /// Create a LengthMismatch error
    #[inline]
    pub fn length_mismatch(expected: usize, actual: usize) -> Self {
        VizError::LengthMismatch { expected, actual }
    }

    /// Create a ConfigError with message
    #[inline]
    pub fn config(message: impl Into<String>) -> Self {
        VizError::ConfigError {
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        // Test FileCreation display
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err = VizError::FileCreation {
            path: "/tmp/chart.png".to_string(),
            source: io_err,
        };
        assert_eq!(
            err.to_string(),
            "Failed to create output file: /tmp/chart.png"
        );

        // Test RenderError display
        let err = VizError::RenderError {
            message: "backend initialization failed".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "Chart rendering failed: backend initialization failed"
        );

        // Test InvalidData display
        let err = VizError::InvalidData {
            message: "negative prices not allowed".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "Invalid data: negative prices not allowed"
        );

        // Test EmptyData display
        let err = VizError::EmptyData;
        assert_eq!(err.to_string(), "Cannot create chart with empty data");

        // Test InvalidDate display
        let err = VizError::InvalidDate { date: 20251399 };
        assert_eq!(err.to_string(), "Invalid date format: 20251399");

        // Test LengthMismatch display
        let err = VizError::LengthMismatch {
            expected: 100,
            actual: 50,
        };
        assert_eq!(
            err.to_string(),
            "Data length mismatch: expected 100, got 50"
        );

        // Test ConfigError display
        let err = VizError::ConfigError {
            message: "chart width must be positive".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "Invalid configuration: chart width must be positive"
        );
    }

    #[test]
    fn test_error_from_io() {
        // Test automatic conversion from std::io::Error
        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let viz_err: VizError = io_err.into();

        // Verify it's a FileCreation variant with empty path (default conversion)
        match viz_err {
            VizError::FileCreation { path, source } => {
                assert_eq!(path, "");
                assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
            }
            _ => panic!("Expected FileCreation variant"),
        }
    }

    #[test]
    fn test_helper_constructors() {
        // Test file_creation helper
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
        let err = VizError::file_creation("/tmp/output.png", io_err);
        match err {
            VizError::FileCreation { path, .. } => assert_eq!(path, "/tmp/output.png"),
            _ => panic!("Expected FileCreation"),
        }

        // Test render helper
        let err = VizError::render("drawing failed");
        match err {
            VizError::RenderError { message } => assert_eq!(message, "drawing failed"),
            _ => panic!("Expected RenderError"),
        }

        // Test invalid_data helper
        let err = VizError::invalid_data("NaN detected");
        match err {
            VizError::InvalidData { message } => assert_eq!(message, "NaN detected"),
            _ => panic!("Expected InvalidData"),
        }

        // Test invalid_date helper
        let err = VizError::invalid_date(20251301);
        match err {
            VizError::InvalidDate { date } => assert_eq!(date, 20251301),
            _ => panic!("Expected InvalidDate"),
        }

        // Test length_mismatch helper
        let err = VizError::length_mismatch(100, 50);
        match err {
            VizError::LengthMismatch { expected, actual } => {
                assert_eq!(expected, 100);
                assert_eq!(actual, 50);
            }
            _ => panic!("Expected LengthMismatch"),
        }

        // Test config helper
        let err = VizError::config("invalid width");
        match err {
            VizError::ConfigError { message } => assert_eq!(message, "invalid width"),
            _ => panic!("Expected ConfigError"),
        }
    }

    #[test]
    fn test_viz_result_ok() {
        fn success_fn() -> VizResult<i32> {
            Ok(42)
        }
        assert_eq!(success_fn().unwrap(), 42);
    }

    #[test]
    fn test_viz_result_err() {
        fn error_fn() -> VizResult<i32> {
            Err(VizError::EmptyData)
        }
        assert!(error_fn().is_err());
    }

    #[test]
    fn test_error_debug() {
        // Verify Debug trait is implemented
        let err = VizError::EmptyData;
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("EmptyData"));
    }
}
