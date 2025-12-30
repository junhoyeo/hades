//! Configuration module for the KRX server.
//!
//! Loads configuration from environment variables with sensible defaults.

use std::env;
use std::path::PathBuf;

/// Server configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// Directory containing OHLCV parquet data files.
    /// Env: `DATA_DIR`, default: `./data/ohlcv`
    pub data_dir: PathBuf,

    /// Port to listen on.
    /// Env: `API_PORT`, default: `3001`
    pub api_port: u16,

    /// SQLite database path.
    /// Env: `DATABASE_URL`, default: `./data/backtest.db`
    pub database_url: String,

    /// Frontend origin for CORS (e.g., "http://localhost:3000").
    /// Env: `FRONTEND_ORIGIN`, default: `http://localhost:3000`
    pub frontend_origin: String,
}

impl Config {
    /// Loads configuration from environment variables.
    ///
    /// # Environment Variables
    ///
    /// | Variable | Default | Description |
    /// |----------|---------|-------------|
    /// | `DATA_DIR` | `./data/ohlcv` | Path to OHLCV parquet files |
    /// | `API_PORT` | `3001` | Server port |
    /// | `DATABASE_URL` | `./data/backtest.db` | SQLite database path |
    /// | `FRONTEND_ORIGIN` | `http://localhost:3000` | CORS origin |
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_server::config::Config;
    ///
    /// let config = Config::from_env();
    /// assert!(config.api_port > 0);
    /// ```
    pub fn from_env() -> Self {
        let data_dir = env::var("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data/ohlcv"));

        let api_port = env::var("API_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3001);

        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "./data/backtest.db".to_string());

        let frontend_origin = env::var("FRONTEND_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:3000".to_string());

        Self {
            data_dir,
            api_port,
            database_url,
            frontend_origin,
        }
    }

    /// Returns the address to bind to (e.g., "0.0.0.0:3001").
    pub fn bind_addr(&self) -> String {
        format!("0.0.0.0:{}", self.api_port)
    }

    /// Returns the SQLite connection string with sqlite: prefix.
    pub fn sqlite_url(&self) -> String {
        if self.database_url.starts_with("sqlite:") {
            self.database_url.clone()
        } else {
            format!("sqlite:{}", self.database_url)
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.api_port, 3001);
        assert_eq!(config.data_dir, PathBuf::from("./data/ohlcv"));
    }

    #[test]
    fn test_bind_addr() {
        let config = Config {
            api_port: 8080,
            ..Config::default()
        };
        assert_eq!(config.bind_addr(), "0.0.0.0:8080");
    }

    #[test]
    fn test_sqlite_url_without_prefix() {
        let config = Config {
            database_url: "./data/test.db".to_string(),
            ..Config::default()
        };
        assert_eq!(config.sqlite_url(), "sqlite:./data/test.db");
    }

    #[test]
    fn test_sqlite_url_with_prefix() {
        let config = Config {
            database_url: "sqlite:./data/test.db".to_string(),
            ..Config::default()
        };
        assert_eq!(config.sqlite_url(), "sqlite:./data/test.db");
    }
}
