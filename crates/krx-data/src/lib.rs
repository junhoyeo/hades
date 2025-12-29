//! Data providers for Korean stock market: CSV, Parquet, pack format, API clients.
//!
//! Supports 한국투자증권 Open API, pykrx, FinanceDataReader, and tossinvest.

pub mod corporate_actions;
pub mod csv;
pub mod error;
pub mod market_slice;
pub mod ohlcv;
pub mod parquet;
pub mod symbol;
pub mod traits;

pub use corporate_actions::{
    apply_adjustment_factor, compute_adjustment_factors, CorporateAction, DelistReason,
};
pub use csv::CsvDataProvider;
pub use error::DataError;
pub use market_slice::MarketSlice;
pub use ohlcv::OHLCV;
pub use parquet::ParquetDataProvider;
pub use symbol::{Symbol, SymbolError};
pub use traits::DataProvider;
