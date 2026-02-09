//! Symbol type for Korean stock codes.
//!
//! This module provides the [`Symbol`] newtype for representing Korean stock symbols,
//! with validation for 6-digit numeric codes used on KOSPI/KOSDAQ exchanges.
//!
//! # Overview
//!
//! Korean stock codes are exactly 6 ASCII digits. For example:
//! - `005930` - Samsung Electronics
//! - `000660` - SK Hynix
//! - `035420` - Naver
//!
//! # Examples
//!
//! ```
//! use krx_data::Symbol;
//!
//! // Create directly (no validation)
//! let symbol = Symbol::new("005930");
//! assert_eq!(symbol.as_str(), "005930");
//!
//! // Validated creation
//! let validated = Symbol::try_from("005930");
//! assert!(validated.is_ok());
//!
//! // Invalid: too short
//! assert!(Symbol::try_from("5930").is_err());
//!
//! // Invalid: non-digit
//! assert!(Symbol::try_from("00593A").is_err());
//! ```

use serde::{Deserialize, Serialize};
use std::fmt;

/// Stock symbol/code for Korean markets (e.g., "005930" for Samsung Electronics).
///
/// Korean stock codes are 6-digit numeric strings. This newtype provides:
/// - Type safety to prevent mixing with other string types
/// - Validation for 6-digit numeric format via `TryFrom`
/// - Serde serialization/deserialization
///
/// # Examples
///
/// ```
/// use krx_data::Symbol;
///
/// // Create directly (no validation)
/// let symbol = Symbol::new("005930");
/// assert_eq!(symbol.as_str(), "005930");
///
/// // Validated creation
/// let validated = Symbol::try_from("005930");
/// assert!(validated.is_ok());
///
/// // Invalid: too short
/// assert!(Symbol::try_from("5930").is_err());
///
/// // Invalid: non-digit
/// assert!(Symbol::try_from("00593A").is_err());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Symbol(String);

impl Symbol {
    /// Creates a new Symbol without validation.
    ///
    /// For validated creation, use [`TryFrom`] implementations.
    #[inline]
    pub fn new(code: impl Into<String>) -> Self {
        Self(code.into())
    }

    /// Returns the stock code as a string slice.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes self and returns the inner String.
    #[inline]
    pub fn into_string(self) -> String {
        self.0
    }

    /// Validates that a string is a valid Korean stock code.
    ///
    /// Korean stock codes must be exactly 6 ASCII digits.
    pub fn validate(code: &str) -> Result<(), SymbolError> {
        if code.len() != 6 {
            return Err(SymbolError::InvalidLength {
                expected: 6,
                actual: code.len(),
                code: code.to_string(),
            });
        }

        if !code.chars().all(|c| c.is_ascii_digit()) {
            return Err(SymbolError::NonDigitCharacter {
                code: code.to_string(),
            });
        }

        Ok(())
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<&str> for Symbol {
    type Error = SymbolError;

    fn try_from(code: &str) -> Result<Self, Self::Error> {
        Symbol::validate(code)?;
        Ok(Self::new(code))
    }
}

impl TryFrom<String> for Symbol {
    type Error = SymbolError;

    fn try_from(code: String) -> Result<Self, Self::Error> {
        Symbol::validate(&code)?;
        Ok(Self(code))
    }
}

impl AsRef<str> for Symbol {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Errors that can occur when validating a Symbol.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SymbolError {
    /// Stock code has invalid length (expected 6 digits)
    #[error("invalid length: expected {expected}, got {actual} for '{code}'")]
    InvalidLength {
        expected: usize,
        actual: usize,
        code: String,
    },

    /// Stock code contains non-digit characters
    #[error("non-digit character in stock code: '{code}'")]
    NonDigitCharacter { code: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_symbol_new() {
        let symbol = Symbol::new("005930");
        assert_eq!(symbol.as_str(), "005930");
    }

    #[test]
    fn test_symbol_from_str() {
        let symbol = Symbol::new("005930");
        assert_eq!(symbol.as_str(), "005930");
    }

    #[test]
    fn test_symbol_from_string() {
        let symbol = Symbol::new(String::from("005930"));
        assert_eq!(symbol.as_str(), "005930");
    }

    #[test]
    fn test_symbol_display() {
        let symbol = Symbol::new("005930");
        assert_eq!(format!("{}", symbol), "005930");
    }

    #[test]
    fn test_symbol_into_string() {
        let symbol = Symbol::new("005930");
        assert_eq!(symbol.into_string(), "005930");
    }

    #[test]
    fn test_symbol_as_ref() {
        let symbol = Symbol::new("005930");
        let s: &str = symbol.as_ref();
        assert_eq!(s, "005930");
    }

    #[test]
    fn test_symbol_clone() {
        let symbol = Symbol::new("005930");
        let cloned = symbol.clone();
        assert_eq!(symbol, cloned);
    }

    #[test]
    fn test_symbol_debug() {
        let symbol = Symbol::new("005930");
        let debug_str = format!("{:?}", symbol);
        assert!(debug_str.contains("005930"));
    }

    #[test]
    fn test_symbol_eq() {
        let a = Symbol::new("005930");
        let b = Symbol::new("005930");
        let c = Symbol::new("000660");
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn test_symbol_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(Symbol::new("005930"));
        set.insert(Symbol::new("005930")); // duplicate
        set.insert(Symbol::new("000660"));
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_symbol_serialize() {
        let symbol = Symbol::new("005930");
        let json = serde_json::to_string(&symbol).unwrap();
        assert_eq!(json, "\"005930\"");
    }

    #[test]
    fn test_symbol_deserialize() {
        let symbol: Symbol = serde_json::from_str("\"005930\"").unwrap();
        assert_eq!(symbol.as_str(), "005930");
    }

    #[test]
    fn test_symbol_serde_roundtrip() {
        let original = Symbol::new("005930");
        let json = serde_json::to_string(&original).unwrap();
        let deserialized: Symbol = serde_json::from_str(&json).unwrap();
        assert_eq!(original, deserialized);
    }

    // TASK-201 Required test cases
    #[test]
    fn test_symbol_try_from_valid() {
        // REQUIRED: Symbol::try_from("005930").is_ok()
        let result = Symbol::try_from("005930");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().as_str(), "005930");
    }

    #[test]
    fn test_symbol_try_from_too_short() {
        // REQUIRED: Symbol::try_from("5930").is_err() (too short)
        let result = Symbol::try_from("5930");
        assert!(result.is_err());
        match result {
            Err(SymbolError::InvalidLength {
                expected, actual, ..
            }) => {
                assert_eq!(expected, 6);
                assert_eq!(actual, 4);
            }
            _ => panic!("Expected InvalidLength error"),
        }
    }

    #[test]
    fn test_symbol_try_from_non_digit() {
        // REQUIRED: Symbol::try_from("00593A").is_err() (non-digit)
        let result = Symbol::try_from("00593A");
        assert!(result.is_err());
        match result {
            Err(SymbolError::NonDigitCharacter { code }) => {
                assert_eq!(code, "00593A");
            }
            _ => panic!("Expected NonDigitCharacter error"),
        }
    }

    #[test]
    fn test_symbol_try_from_too_long() {
        let result = Symbol::try_from("0059301");
        assert!(result.is_err());
        match result {
            Err(SymbolError::InvalidLength {
                expected, actual, ..
            }) => {
                assert_eq!(expected, 6);
                assert_eq!(actual, 7);
            }
            _ => panic!("Expected InvalidLength error"),
        }
    }

    #[test]
    fn test_symbol_try_from_empty() {
        let result = Symbol::try_from("");
        assert!(result.is_err());
    }

    #[test]
    fn test_symbol_try_from_string() {
        let result = Symbol::try_from(String::from("005930"));
        assert!(result.is_ok());
    }

    #[test]
    fn test_symbol_validate_various_codes() {
        // Valid Korean stock codes
        assert!(Symbol::validate("005930").is_ok()); // Samsung Electronics
        assert!(Symbol::validate("000660").is_ok()); // SK Hynix
        assert!(Symbol::validate("035420").is_ok()); // Naver
        assert!(Symbol::validate("035720").is_ok()); // Kakao
        assert!(Symbol::validate("373220").is_ok()); // LG Energy Solution
        assert!(Symbol::validate("000000").is_ok()); // All zeros valid
        assert!(Symbol::validate("999999").is_ok()); // All nines valid

        // Invalid codes
        assert!(Symbol::validate("AAPL").is_err()); // US stock (letters)
        assert!(Symbol::validate("12345").is_err()); // 5 digits
        assert!(Symbol::validate("1234567").is_err()); // 7 digits
        assert!(Symbol::validate("A05930").is_err()); // Letter at start
        assert!(Symbol::validate("00593!").is_err()); // Special char
        assert!(Symbol::validate("00593 ").is_err()); // Space char
    }

    #[test]
    fn test_symbol_error_display() {
        let err1 = SymbolError::InvalidLength {
            expected: 6,
            actual: 4,
            code: "5930".to_string(),
        };
        assert!(format!("{}", err1).contains("invalid length"));

        let err2 = SymbolError::NonDigitCharacter {
            code: "00593A".to_string(),
        };
        assert!(format!("{}", err2).contains("non-digit"));
    }

    #[test]
    fn test_symbol_error_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<SymbolError>();
    }
}
