//! Data providers for Korean stock market: CSV, Parquet, pack format, API clients.
//!
//! Supports 한국투자증권 Open API, pykrx, FinanceDataReader, and tossinvest.

use serde::{Deserialize, Serialize};

pub mod corporate_actions;
pub mod csv;
pub mod error;
pub mod foreign_flow;
pub mod market_cap;
pub mod market_slice;
pub mod metrics;
pub mod ohlcv;
pub mod parquet;
pub mod symbol;
pub mod traits;

pub use corporate_actions::{
    CorporateAction, DelistReason, apply_adjustment_factor, compute_adjustment_factors,
};
pub use csv::CsvDataProvider;
pub use error::DataError;
pub use foreign_flow::{
    ForeignFlowData, ForeignFlowLoader, ForeignFlowMetric, ForeignFlowMetrics, ForeignFlowParams,
};
pub use market_cap::{
    MarketCapRecord, get_market_cap_rank, get_top_n_by_market_cap, list_available_dates,
    load_market_cap_for_date,
};
pub use market_slice::MarketSlice;
pub use metrics::{
    build_stock_metrics, calculate_avg_trading_value, calculate_listing_age,
    calculate_market_cap_ranks,
};
pub use ohlcv::OHLCV;
pub use parquet::ParquetDataProvider;
pub use symbol::{Symbol, SymbolError};
pub use traits::DataProvider;

/// Stock metrics for universe filtering.
///
/// Contains pre-calculated metrics used for filtering stocks in backtesting,
/// such as market cap ranking, trading volume, and listing information.
///
/// # Examples
///
/// ```
/// use krx_data::StockMetrics;
///
/// let metrics = StockMetrics {
///     symbol: "005930".to_string(),
///     market_cap: Some(400_000_000_000_000), // 400조원
///     shares_outstanding: Some(5_969_782_550),
///     avg_trading_value_20d: Some(500_000_000_000), // 5000억원
///     listing_date: Some(19750611),
///     market_cap_rank: Some(1),
/// };
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StockMetrics {
    /// Stock symbol (종목코드)
    pub symbol: String,
    /// Market capitalization in KRW (시가총액, 원)
    pub market_cap: Option<i64>,
    /// Number of shares outstanding (상장주식수)
    pub shares_outstanding: Option<i64>,
    /// 20-day average trading value in KRW (20일 평균거래대금, 원)
    pub avg_trading_value_20d: Option<i64>,
    /// Listing date in YYYYMMDD format (상장일)
    pub listing_date: Option<i32>,
    /// Market cap rank (시가총액 순위, 1 = largest)
    pub market_cap_rank: Option<i32>,
}
