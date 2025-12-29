//! Error types for the TossInvest client

use thiserror::Error;

/// Error type for TossInvest API operations
#[derive(Debug, Error)]
pub enum TossInvestError {
    /// HTTP request failed
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// JSON serialization/deserialization failed
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// API returned an error response
    #[error("API error: {status_code} - {code}: {message}")]
    Api {
        /// HTTP status code
        status_code: u16,
        /// Error code from API
        code: String,
        /// Error message from API
        message: String,
    },

    /// Authentication failed or session expired
    #[error("Authentication error: {0}")]
    Auth(String),

    /// Invalid configuration
    #[error("Configuration error: {0}")]
    Config(String),

    /// Rate limit exceeded
    #[error("Rate limit exceeded")]
    RateLimit,

    /// Order-related error
    #[error("Order error: {0}")]
    Order(String),
}
