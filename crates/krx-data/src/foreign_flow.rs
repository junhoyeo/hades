//! Foreign investor flow data for 외국인 수급 based selection.
//!
//! This module provides types for tracking and analyzing foreign investor
//! trading patterns in Korean stocks (KOSPI/KOSDAQ). Foreign investor flow
//! is a key indicator used in many Korean stock selection strategies.
//!
//! # Data Source
//!
//! Data is sourced from pykrx library and stored in `data/foreign_flow/YYYYMM.parquet`.
//!
//! # Overview
//!
//! Foreign investors (외국인) are tracked separately in Korean markets, and their
//! net buying/selling activity is a closely watched indicator:
//!
//! - **순매수량 (Net Buy Volume)**: Number of shares bought minus sold
//! - **순매수금액 (Net Buy Value)**: Total value of net purchases in KRW
//! - **연속매수일 (Consecutive Buy Days)**: Number of consecutive days with net buying
//!
//! # Examples
//!
//! ```
//! use krx_data::foreign_flow::{ForeignFlowData, ForeignFlowMetrics, ForeignFlowMetric};
//!
//! // Create flow data for a single day
//! let flow = ForeignFlowData::new("005930", 20250102)
//!     .with_net_buy(500_000, 35_000_000_000);  // 50만주, 350억원 순매수
//!
//! assert!(flow.is_net_buy());
//! assert!(!flow.is_net_sell());
//!
//! // Calculate aggregated metrics
//! let mut metrics = ForeignFlowMetrics {
//!     symbol: "005930".to_string(),
//!     period_days: 10,
//!     total_net_buy_volume: 2_500_000,
//!     total_net_buy_value: 175_000_000_000,
//!     avg_daily_net_buy_volume: 250_000.0,
//!     avg_daily_net_buy_value: 17_500_000_000.0,
//!     consecutive_buy_days: 7,
//!     flow_score: 0.0,
//! };
//!
//! // Score based on rank (rank 5 out of 100 stocks = 95th percentile)
//! metrics.calculate_score(5, 100);
//! assert!((metrics.flow_score - 95.0).abs() < 0.1);
//! ```

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Array, Int32Array, Int64Array, StringArray};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::{Deserialize, Serialize};

use crate::error::DataError;

/// Foreign investor trading flow data for a single stock on a single day.
///
/// This struct captures the daily foreign investor trading activity for a
/// Korean stock. All monetary values are in KRW (Korean Won).
///
/// # Fields
///
/// - `symbol`: Stock ticker (e.g., "005930" for Samsung Electronics)
/// - `date`: Trading date in YYYYMMDD format (e.g., 20250102)
/// - `net_buy_volume`: Net shares bought (positive) or sold (negative) - 순매수량
/// - `net_buy_value`: Net value bought (positive) or sold (negative) in KRW - 순매수금액
/// - `buy_volume`: Total shares bought by foreigners - 매수거래량
/// - `sell_volume`: Total shares sold by foreigners - 매도거래량
/// - `buy_value`: Total value bought in KRW - 매수거래대금
/// - `sell_value`: Total value sold in KRW - 매도거래대금
///
/// # Examples
///
/// ```
/// use krx_data::foreign_flow::ForeignFlowData;
///
/// // Samsung Electronics foreign flow on 2025-01-02
/// let flow = ForeignFlowData {
///     symbol: "005930".to_string(),
///     date: 20250102,
///     net_buy_volume: 500_000,          // 50만주 순매수
///     net_buy_value: 35_000_000_000,    // 350억원 순매수
///     buy_volume: 2_000_000,            // 200만주 매수
///     sell_volume: 1_500_000,           // 150만주 매도
///     buy_value: 140_000_000_000,       // 1400억원 매수
///     sell_value: 105_000_000_000,      // 1050억원 매도
/// };
///
/// assert!(flow.is_net_buy());
/// assert_eq!(flow.net_buy_volume, flow.buy_volume - flow.sell_volume);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ForeignFlowData {
    /// Stock ticker symbol (e.g., "005930")
    pub symbol: String,
    /// Trading date in YYYYMMDD format
    pub date: i32,
    /// Net buy volume (순매수량): positive = net buying, negative = net selling
    pub net_buy_volume: i64,
    /// Net buy value in KRW (순매수금액)
    pub net_buy_value: i64,
    /// Total buy volume (매수거래량)
    pub buy_volume: i64,
    /// Total sell volume (매도거래량)
    pub sell_volume: i64,
    /// Total buy value in KRW (매수거래대금)
    pub buy_value: i64,
    /// Total sell value in KRW (매도거래대금)
    pub sell_value: i64,
}

impl ForeignFlowData {
    /// Creates a new ForeignFlowData with symbol and date.
    ///
    /// All trading values are initialized to 0. Use builder methods like
    /// [`with_net_buy()`](ForeignFlowData::with_net_buy) to set values.
    ///
    /// # Arguments
    ///
    /// * `symbol` - Stock ticker symbol
    /// * `date` - Trading date in YYYYMMDD format
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let flow = ForeignFlowData::new("005930", 20250102);
    /// assert_eq!(flow.symbol, "005930");
    /// assert_eq!(flow.date, 20250102);
    /// assert_eq!(flow.net_buy_volume, 0);
    /// ```
    #[inline]
    pub fn new(symbol: impl Into<String>, date: i32) -> Self {
        Self {
            symbol: symbol.into(),
            date,
            ..Default::default()
        }
    }

    /// Sets the net buy volume and value, returning the modified struct.
    ///
    /// This is a builder-style method for fluent construction.
    ///
    /// # Arguments
    ///
    /// * `volume` - Net buy volume (positive = buying, negative = selling)
    /// * `value` - Net buy value in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let flow = ForeignFlowData::new("005930", 20250102)
    ///     .with_net_buy(500_000, 35_000_000_000);
    ///
    /// assert_eq!(flow.net_buy_volume, 500_000);
    /// assert_eq!(flow.net_buy_value, 35_000_000_000);
    /// ```
    #[inline]
    pub fn with_net_buy(mut self, volume: i64, value: i64) -> Self {
        self.net_buy_volume = volume;
        self.net_buy_value = value;
        self
    }

    /// Sets the full trading details, returning the modified struct.
    ///
    /// # Arguments
    ///
    /// * `buy_volume` - Total shares bought
    /// * `sell_volume` - Total shares sold
    /// * `buy_value` - Total value bought in KRW
    /// * `sell_value` - Total value sold in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let flow = ForeignFlowData::new("005930", 20250102)
    ///     .with_trading_details(2_000_000, 1_500_000, 140_000_000_000, 105_000_000_000);
    ///
    /// assert_eq!(flow.buy_volume, 2_000_000);
    /// assert_eq!(flow.sell_volume, 1_500_000);
    /// ```
    #[inline]
    pub fn with_trading_details(
        mut self,
        buy_volume: i64,
        sell_volume: i64,
        buy_value: i64,
        sell_value: i64,
    ) -> Self {
        self.buy_volume = buy_volume;
        self.sell_volume = sell_volume;
        self.buy_value = buy_value;
        self.sell_value = sell_value;
        self
    }

    /// Returns true if this is a net buy day (순매수).
    ///
    /// A net buy day means foreign investors bought more shares than they sold.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let buy_day = ForeignFlowData::new("005930", 20250102)
    ///     .with_net_buy(500_000, 35_000_000_000);
    /// assert!(buy_day.is_net_buy());
    ///
    /// let sell_day = ForeignFlowData::new("005930", 20250102)
    ///     .with_net_buy(-300_000, -21_000_000_000);
    /// assert!(!sell_day.is_net_buy());
    /// ```
    #[inline]
    pub fn is_net_buy(&self) -> bool {
        self.net_buy_volume > 0
    }

    /// Returns true if this is a net sell day (순매도).
    ///
    /// A net sell day means foreign investors sold more shares than they bought.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let sell_day = ForeignFlowData::new("005930", 20250102)
    ///     .with_net_buy(-300_000, -21_000_000_000);
    /// assert!(sell_day.is_net_sell());
    ///
    /// let buy_day = ForeignFlowData::new("005930", 20250102)
    ///     .with_net_buy(500_000, 35_000_000_000);
    /// assert!(!buy_day.is_net_sell());
    /// ```
    #[inline]
    pub fn is_net_sell(&self) -> bool {
        self.net_buy_volume < 0
    }

    /// Returns true if there was no net change (net volume = 0).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowData;
    ///
    /// let neutral = ForeignFlowData::new("005930", 20250102);
    /// assert!(neutral.is_neutral());
    /// ```
    #[inline]
    pub fn is_neutral(&self) -> bool {
        self.net_buy_volume == 0
    }
}

impl std::fmt::Display for ForeignFlowData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let direction = if self.is_net_buy() {
            "순매수"
        } else if self.is_net_sell() {
            "순매도"
        } else {
            "중립"
        };
        write!(
            f,
            "{} {}: {} {}주 ({}원)",
            self.date, self.symbol, direction, self.net_buy_volume.abs(), self.net_buy_value.abs()
        )
    }
}

/// Aggregated foreign flow metrics over a period.
///
/// This struct provides summary statistics of foreign investor trading activity
/// over a specified lookback period. Used for ranking and stock selection.
///
/// # Fields
///
/// - `symbol`: Stock ticker
/// - `period_days`: Number of trading days in the lookback period
/// - `total_net_buy_volume`: Sum of net buy volume over the period
/// - `total_net_buy_value`: Sum of net buy value over the period
/// - `avg_daily_net_buy_volume`: Average daily net buy volume
/// - `avg_daily_net_buy_value`: Average daily net buy value
/// - `consecutive_buy_days`: Current streak of consecutive net buy days
/// - `flow_score`: Normalized score (0-100) for ranking
///
/// # Examples
///
/// ```
/// use krx_data::foreign_flow::ForeignFlowMetrics;
///
/// let metrics = ForeignFlowMetrics {
///     symbol: "005930".to_string(),
///     period_days: 10,
///     total_net_buy_volume: 5_000_000,      // 500만주 순매수
///     total_net_buy_value: 350_000_000_000, // 3500억원
///     avg_daily_net_buy_volume: 500_000.0,
///     avg_daily_net_buy_value: 35_000_000_000.0,
///     consecutive_buy_days: 8,
///     flow_score: 85.0,
/// };
///
/// assert_eq!(metrics.period_days, 10);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ForeignFlowMetrics {
    /// Stock ticker symbol
    pub symbol: String,
    /// Number of trading days in the lookback period
    pub period_days: u32,
    /// Total net buy volume over the period (순매수량 합계)
    pub total_net_buy_volume: i64,
    /// Total net buy value over the period in KRW (순매수금액 합계)
    pub total_net_buy_value: i64,
    /// Average daily net buy volume (일평균 순매수량)
    pub avg_daily_net_buy_volume: f64,
    /// Average daily net buy value in KRW (일평균 순매수금액)
    pub avg_daily_net_buy_value: f64,
    /// Number of consecutive net buy days (연속 순매수일)
    pub consecutive_buy_days: u32,
    /// Normalized flow score from 0 to 100 (for ranking)
    pub flow_score: f64,
}

impl ForeignFlowMetrics {
    /// Creates a new ForeignFlowMetrics for a symbol.
    ///
    /// # Arguments
    ///
    /// * `symbol` - Stock ticker symbol
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowMetrics;
    ///
    /// let metrics = ForeignFlowMetrics::new("005930");
    /// assert_eq!(metrics.symbol, "005930");
    /// assert_eq!(metrics.flow_score, 0.0);
    /// ```
    #[inline]
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            ..Default::default()
        }
    }

    /// Calculates flow score normalized to 0-100 based on rank percentile.
    ///
    /// Higher rank (lower number) results in a higher score. For example:
    /// - Rank 1 out of 100 → Score ~99-100 (best)
    /// - Rank 50 out of 100 → Score ~50 (median)
    /// - Rank 100 out of 100 → Score ~0 (worst)
    ///
    /// # Arguments
    ///
    /// * `rank` - The rank position (0-based, where 0 is best)
    /// * `total` - Total number of stocks being ranked
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowMetrics;
    ///
    /// let mut metrics = ForeignFlowMetrics::new("005930");
    ///
    /// // Best performer: rank 0 out of 100
    /// metrics.calculate_score(0, 100);
    /// assert!((metrics.flow_score - 100.0).abs() < 0.01);
    ///
    /// // Median performer: rank 50 out of 100
    /// metrics.calculate_score(50, 100);
    /// assert!((metrics.flow_score - 50.0).abs() < 0.01);
    ///
    /// // Worst performer: rank 99 out of 100
    /// metrics.calculate_score(99, 100);
    /// assert!((metrics.flow_score - 1.0).abs() < 0.01);
    /// ```
    #[inline]
    pub fn calculate_score(&mut self, rank: usize, total: usize) {
        if total == 0 {
            self.flow_score = 50.0; // Neutral score for edge case
        } else {
            // Higher rank (lower number) = higher score
            self.flow_score = 100.0 * (1.0 - (rank as f64 / total as f64));
        }
    }

    /// Returns true if the stock has been consistently bought by foreigners.
    ///
    /// A stock is considered to have strong flow if it has at least `min_days`
    /// consecutive buy days.
    ///
    /// # Arguments
    ///
    /// * `min_days` - Minimum consecutive buy days required
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowMetrics;
    ///
    /// let mut metrics = ForeignFlowMetrics::new("005930");
    /// metrics.consecutive_buy_days = 5;
    ///
    /// assert!(metrics.has_strong_flow(3));  // 5 >= 3
    /// assert!(metrics.has_strong_flow(5));  // 5 >= 5
    /// assert!(!metrics.has_strong_flow(7)); // 5 < 7
    /// ```
    #[inline]
    pub fn has_strong_flow(&self, min_days: u32) -> bool {
        self.consecutive_buy_days >= min_days
    }
}

impl std::fmt::Display for ForeignFlowMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}일간 순매수 {}주 ({}원), 연속{}일, 점수={:.1}",
            self.symbol,
            self.period_days,
            self.total_net_buy_volume,
            self.total_net_buy_value,
            self.consecutive_buy_days,
            self.flow_score
        )
    }
}

/// Parameters for foreign flow based stock selection.
///
/// This struct configures how to select stocks based on foreign investor flow:
///
/// - `lookback_days`: How many trading days to analyze (e.g., 5, 10, 20)
/// - `metric`: Which metric to use for ranking
/// - `top_n`: How many top stocks to select
///
/// # Examples
///
/// ```
/// use krx_data::foreign_flow::{ForeignFlowParams, ForeignFlowMetric};
///
/// // Select top 10 stocks by net buy value over 20 days
/// let params = ForeignFlowParams {
///     lookback_days: 20,
///     metric: ForeignFlowMetric::NetBuyValue,
///     top_n: 10,
/// };
///
/// // Use defaults: 10 days, net buy value, top 10
/// let default_params = ForeignFlowParams::default();
/// assert_eq!(default_params.lookback_days, 10);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignFlowParams {
    /// Number of trading days to look back (수급 확인 기간)
    pub lookback_days: u32,
    /// Which metric to use for ranking
    pub metric: ForeignFlowMetric,
    /// Number of top stocks to select (상위 N개 종목)
    pub top_n: u32,
}

impl Default for ForeignFlowParams {
    fn default() -> Self {
        Self {
            lookback_days: 10,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n: 10,
        }
    }
}

impl ForeignFlowParams {
    /// Creates parameters for short-term flow analysis (5 days).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowParams;
    ///
    /// let params = ForeignFlowParams::short_term(5);
    /// assert_eq!(params.lookback_days, 5);
    /// assert_eq!(params.top_n, 5);
    /// ```
    #[inline]
    pub fn short_term(top_n: u32) -> Self {
        Self {
            lookback_days: 5,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n,
        }
    }

    /// Creates parameters for medium-term flow analysis (10 days).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowParams;
    ///
    /// let params = ForeignFlowParams::medium_term(10);
    /// assert_eq!(params.lookback_days, 10);
    /// ```
    #[inline]
    pub fn medium_term(top_n: u32) -> Self {
        Self {
            lookback_days: 10,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n,
        }
    }

    /// Creates parameters for long-term flow analysis (20 days).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowParams;
    ///
    /// let params = ForeignFlowParams::long_term(20);
    /// assert_eq!(params.lookback_days, 20);
    /// ```
    #[inline]
    pub fn long_term(top_n: u32) -> Self {
        Self {
            lookback_days: 20,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n,
        }
    }

    /// Sets the metric to use for ranking.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::{ForeignFlowParams, ForeignFlowMetric};
    ///
    /// let params = ForeignFlowParams::default()
    ///     .with_metric(ForeignFlowMetric::ConsecutiveBuyDays);
    /// assert_eq!(params.metric, ForeignFlowMetric::ConsecutiveBuyDays);
    /// ```
    #[inline]
    pub fn with_metric(mut self, metric: ForeignFlowMetric) -> Self {
        self.metric = metric;
        self
    }
}

/// Metric used for ranking stocks by foreign flow.
///
/// Different metrics capture different aspects of foreign investor behavior:
///
/// - `NetBuyVolume`: Total shares bought minus sold (순매수량)
/// - `NetBuyValue`: Total value bought minus sold in KRW (순매수금액)
/// - `ConsecutiveBuyDays`: Number of consecutive days with net buying (연속매수일)
///
/// # Examples
///
/// ```
/// use krx_data::foreign_flow::ForeignFlowMetric;
///
/// // Default is NetBuyValue (most commonly used)
/// let metric = ForeignFlowMetric::default();
/// assert_eq!(metric, ForeignFlowMetric::NetBuyValue);
///
/// // Serialize to snake_case
/// let json = serde_json::to_string(&ForeignFlowMetric::ConsecutiveBuyDays).unwrap();
/// assert!(json.contains("consecutive_buy_days"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ForeignFlowMetric {
    /// Rank by net buy volume (순매수량 기준)
    NetBuyVolume,
    /// Rank by net buy value in KRW (순매수금액 기준)
    #[default]
    NetBuyValue,
    /// Rank by consecutive buy days (연속매수일 기준)
    ConsecutiveBuyDays,
}

impl ForeignFlowMetric {
    /// Returns the Korean name for this metric.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowMetric;
    ///
    /// assert_eq!(ForeignFlowMetric::NetBuyVolume.korean_name(), "순매수량");
    /// assert_eq!(ForeignFlowMetric::NetBuyValue.korean_name(), "순매수금액");
    /// assert_eq!(ForeignFlowMetric::ConsecutiveBuyDays.korean_name(), "연속매수일");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            ForeignFlowMetric::NetBuyVolume => "순매수량",
            ForeignFlowMetric::NetBuyValue => "순매수금액",
            ForeignFlowMetric::ConsecutiveBuyDays => "연속매수일",
        }
    }
}

impl std::fmt::Display for ForeignFlowMetric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.korean_name())
    }
}

/// Loader for foreign investor flow data from parquet files.
///
/// This loader reads foreign flow data from parquet files stored in the
/// `data/foreign_flow/` directory. Files are named by month in YYYYMM.parquet
/// format (e.g., `202501.parquet` for January 2025).
///
/// # File Format
///
/// Expected parquet schema:
/// - `symbol`: String (stock ticker, e.g., "005930")
/// - `date`: INT32/INT64 (YYYYMMDD format)
/// - `net_buy_volume`: INT64 (순매수량)
/// - `net_buy_value`: INT64 (순매수금액)
/// - `buy_volume`: INT64 (매수거래량)
/// - `sell_volume`: INT64 (매도거래량)
/// - `buy_value`: INT64 (매수거래대금)
/// - `sell_value`: INT64 (매도거래대금)
///
/// # Examples
///
/// ```ignore
/// use krx_data::foreign_flow::ForeignFlowLoader;
/// use std::path::Path;
///
/// let loader = ForeignFlowLoader::new("./data/foreign_flow");
///
/// // Load all data for a date range
/// let data = loader.load_date_range(20250101, 20250131)?;
///
/// // Calculate metrics for Samsung over 10 days
/// let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250115, 10);
/// ```
#[derive(Debug)]
pub struct ForeignFlowLoader {
    /// Directory containing parquet files
    data_dir: PathBuf,
    /// Cache of loaded flow data keyed by YYYYMM
    cache: HashMap<i32, Vec<ForeignFlowData>>,
}

impl ForeignFlowLoader {
    /// Creates a new ForeignFlowLoader for the given directory.
    ///
    /// The directory should contain parquet files named in YYYYMM.parquet format
    /// (e.g., `202501.parquet`, `202412.parquet`).
    ///
    /// # Arguments
    ///
    /// * `data_dir` - Path to the directory containing parquet files
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowLoader;
    ///
    /// let loader = ForeignFlowLoader::new("./data/foreign_flow");
    /// assert_eq!(loader.data_dir().to_str().unwrap(), "./data/foreign_flow");
    /// ```
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            cache: HashMap::new(),
        }
    }

    /// Returns the data directory path.
    #[inline]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Returns the path to the parquet file for a given YYYYMM.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::ForeignFlowLoader;
    ///
    /// let loader = ForeignFlowLoader::new("/data/foreign_flow");
    /// let path = loader.file_path(202501);
    /// assert_eq!(path.to_str().unwrap(), "/data/foreign_flow/202501.parquet");
    /// ```
    #[inline]
    pub fn file_path(&self, yyyymm: i32) -> PathBuf {
        self.data_dir.join(format!("{}.parquet", yyyymm))
    }

    /// Loads foreign flow data from a single parquet file.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the parquet file
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<ForeignFlowData>)` - Loaded flow data sorted by date
    /// * `Err(DataError)` - If the file cannot be read or parsed
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use krx_data::foreign_flow::ForeignFlowLoader;
    /// use std::path::Path;
    ///
    /// let data = ForeignFlowLoader::load_from_parquet(Path::new("./data/foreign_flow/202501.parquet"))?;
    /// println!("Loaded {} flow records", data.len());
    /// ```
    pub fn load_from_parquet(path: &Path) -> Result<Vec<ForeignFlowData>, DataError> {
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

        let mut all_data = Vec::new();

        for batch_result in reader {
            let batch = batch_result.map_err(|e| {
                DataError::parse(format!("Failed to read record batch: {}", e))
            })?;

            let batch_data = Self::parse_record_batch(&batch)?;
            all_data.extend(batch_data);
        }

        // Sort by date then symbol
        all_data.sort_by(|a, b| a.date.cmp(&b.date).then(a.symbol.cmp(&b.symbol)));

        Ok(all_data)
    }

    /// Parses a RecordBatch into ForeignFlowData records.
    fn parse_record_batch(batch: &RecordBatch) -> Result<Vec<ForeignFlowData>, DataError> {
        let num_rows = batch.num_rows();
        if num_rows == 0 {
            return Ok(Vec::new());
        }

        // Get columns by name
        let symbol_col = Self::get_string_column(batch, "symbol")?;
        let date_col = Self::get_date_column(batch)?;
        let net_buy_volume_col = Self::get_int64_column(batch, "net_buy_volume")?;
        let net_buy_value_col = Self::get_int64_column(batch, "net_buy_value")?;

        // Optional columns
        let buy_volume_col = Self::try_get_int64_column(batch, "buy_volume");
        let sell_volume_col = Self::try_get_int64_column(batch, "sell_volume");
        let buy_value_col = Self::try_get_int64_column(batch, "buy_value");
        let sell_value_col = Self::try_get_int64_column(batch, "sell_value");

        let mut data = Vec::with_capacity(num_rows);

        for i in 0..num_rows {
            // Skip rows with null values in required columns
            if symbol_col.is_null(i)
                || date_col.is_null(i)
                || net_buy_volume_col.is_null(i)
                || net_buy_value_col.is_null(i)
            {
                continue;
            }

            let symbol = symbol_col.value(i).to_string();
            let date = date_col.value(i);
            let net_buy_volume = net_buy_volume_col.value(i);
            let net_buy_value = net_buy_value_col.value(i);

            let buy_volume = buy_volume_col
                .as_ref()
                .filter(|col| !col.is_null(i))
                .map(|col| col.value(i))
                .unwrap_or(0);
            let sell_volume = sell_volume_col
                .as_ref()
                .filter(|col| !col.is_null(i))
                .map(|col| col.value(i))
                .unwrap_or(0);
            let buy_value = buy_value_col
                .as_ref()
                .filter(|col| !col.is_null(i))
                .map(|col| col.value(i))
                .unwrap_or(0);
            let sell_value = sell_value_col
                .as_ref()
                .filter(|col| !col.is_null(i))
                .map(|col| col.value(i))
                .unwrap_or(0);

            data.push(ForeignFlowData {
                symbol,
                date,
                net_buy_volume,
                net_buy_value,
                buy_volume,
                sell_volume,
                buy_value,
                sell_value,
            });
        }

        Ok(data)
    }

    fn get_string_column(batch: &RecordBatch, name: &str) -> Result<Arc<StringArray>, DataError> {
        let col_idx = batch
            .schema()
            .index_of(name)
            .map_err(|_| DataError::invalid_format(format!("Missing column: {}", name)))?;

        let col = batch.column(col_idx);
        col.as_any()
            .downcast_ref::<StringArray>()
            .map(|arr| Arc::new(arr.clone()))
            .ok_or_else(|| {
                DataError::invalid_format(format!("Column '{}' is not String", name))
            })
    }

    fn get_date_column(batch: &RecordBatch) -> Result<Arc<Int32Array>, DataError> {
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

    fn get_int64_column(batch: &RecordBatch, name: &str) -> Result<Arc<Int64Array>, DataError> {
        let col_idx = batch
            .schema()
            .index_of(name)
            .map_err(|_| DataError::invalid_format(format!("Missing column: {}", name)))?;

        let col = batch.column(col_idx);
        col.as_any()
            .downcast_ref::<Int64Array>()
            .map(|arr| Arc::new(arr.clone()))
            .ok_or_else(|| {
                DataError::invalid_format(format!("Column '{}' is not INT64", name))
            })
    }

    fn try_get_int64_column(batch: &RecordBatch, name: &str) -> Option<Arc<Int64Array>> {
        let col_idx = batch.schema().index_of(name).ok()?;
        let col = batch.column(col_idx);
        col.as_any()
            .downcast_ref::<Int64Array>()
            .map(|arr| Arc::new(arr.clone()))
    }

    /// Loads foreign flow data for a month into the cache.
    ///
    /// # Arguments
    ///
    /// * `yyyymm` - Month to load in YYYYMM format (e.g., 202501)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Data was loaded successfully
    /// * `Err(DataError)` - If the file cannot be read or parsed
    pub fn load_month(&mut self, yyyymm: i32) -> Result<(), DataError> {
        let path = self.file_path(yyyymm);
        let data = Self::load_from_parquet(&path)?;
        self.cache.insert(yyyymm, data);
        Ok(())
    }

    /// Loads foreign flow data for a date range.
    ///
    /// This method identifies the months covered by the date range and loads
    /// all relevant parquet files. Data is filtered to the exact date range.
    ///
    /// # Arguments
    ///
    /// * `start_date` - Start date in YYYYMMDD format (inclusive)
    /// * `end_date` - End date in YYYYMMDD format (inclusive)
    ///
    /// # Returns
    ///
    /// * `Ok(Vec<ForeignFlowData>)` - Flow data within the date range
    /// * `Err(DataError)` - If no data files found or all files fail to load
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use krx_data::foreign_flow::ForeignFlowLoader;
    ///
    /// let mut loader = ForeignFlowLoader::new("./data/foreign_flow");
    /// let data = loader.load_date_range(20250101, 20250115)?;
    /// println!("Loaded {} records", data.len());
    /// ```
    pub fn load_date_range(
        &mut self,
        start_date: i32,
        end_date: i32,
    ) -> Result<Vec<ForeignFlowData>, DataError> {
        // Calculate months to load
        let start_yyyymm = start_date / 100;
        let end_yyyymm = end_date / 100;

        let mut all_data = Vec::new();
        let mut loaded_any = false;

        // Iterate through months
        let mut yyyymm = start_yyyymm;
        while yyyymm <= end_yyyymm {
            // Check cache first
            if let Some(cached) = self.cache.get(&yyyymm) {
                let filtered: Vec<ForeignFlowData> = cached
                    .iter()
                    .filter(|d| d.date >= start_date && d.date <= end_date)
                    .cloned()
                    .collect();
                if !filtered.is_empty() {
                    loaded_any = true;
                    all_data.extend(filtered);
                }
            } else {
                // Try to load from file
                let path = self.file_path(yyyymm);
                if path.exists() {
                    if let Ok(data) = Self::load_from_parquet(&path) {
                        let filtered: Vec<ForeignFlowData> = data
                            .iter()
                            .filter(|d| d.date >= start_date && d.date <= end_date)
                            .cloned()
                            .collect();
                        
                        // Cache the full month data
                        self.cache.insert(yyyymm, data);
                        
                        if !filtered.is_empty() {
                            loaded_any = true;
                            all_data.extend(filtered);
                        }
                    }
                }
            }

            // Move to next month
            let year = yyyymm / 100;
            let month = yyyymm % 100;
            if month == 12 {
                yyyymm = (year + 1) * 100 + 1;
            } else {
                yyyymm = year * 100 + month + 1;
            }
        }

        if !loaded_any {
            return Err(DataError::no_data_for_range(start_date, end_date));
        }

        // Sort by date then symbol
        all_data.sort_by(|a, b| a.date.cmp(&b.date).then(a.symbol.cmp(&b.symbol)));

        Ok(all_data)
    }

    /// Calculates N-day flow metrics for a specific symbol.
    ///
    /// This method analyzes foreign investor trading activity for a symbol
    /// over the specified lookback period ending at the reference date.
    ///
    /// # Arguments
    ///
    /// * `data` - Slice of ForeignFlowData (should be sorted by date)
    /// * `symbol` - Stock symbol to analyze
    /// * `reference_date` - End date for the lookback period (YYYYMMDD)
    /// * `days` - Number of trading days to look back
    ///
    /// # Returns
    ///
    /// * `Some(ForeignFlowMetrics)` - Calculated metrics if data is available
    /// * `None` - If no data found for the symbol in the date range
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::{ForeignFlowLoader, ForeignFlowData};
    ///
    /// let data = vec![
    ///     ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
    ///     ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
    ///     ForeignFlowData::new("005930", 20250112).with_net_buy(150_000, 10_500_000_000),
    /// ];
    ///
    /// let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 3);
    /// assert!(metrics.is_some());
    ///
    /// let m = metrics.unwrap();
    /// assert_eq!(m.symbol, "005930");
    /// assert_eq!(m.period_days, 3);
    /// assert_eq!(m.total_net_buy_volume, 450_000);
    /// assert_eq!(m.consecutive_buy_days, 3);
    /// ```
    pub fn calculate_n_day_flow(
        data: &[ForeignFlowData],
        symbol: &str,
        reference_date: i32,
        days: u32,
    ) -> Option<ForeignFlowMetrics> {
        // Filter data for the symbol, sorted descending by date
        let mut symbol_data: Vec<&ForeignFlowData> = data
            .iter()
            .filter(|d| d.symbol == symbol && d.date <= reference_date)
            .collect();

        if symbol_data.is_empty() {
            return None;
        }

        // Sort by date descending (most recent first)
        symbol_data.sort_by(|a, b| b.date.cmp(&a.date));

        // Take last N days
        let lookback_data: Vec<&ForeignFlowData> = symbol_data
            .into_iter()
            .take(days as usize)
            .collect();

        if lookback_data.is_empty() {
            return None;
        }

        let period_days = lookback_data.len() as u32;

        // Calculate totals
        let total_net_buy_volume: i64 = lookback_data.iter().map(|d| d.net_buy_volume).sum();
        let total_net_buy_value: i64 = lookback_data.iter().map(|d| d.net_buy_value).sum();

        // Calculate averages
        let avg_daily_net_buy_volume = total_net_buy_volume as f64 / period_days as f64;
        let avg_daily_net_buy_value = total_net_buy_value as f64 / period_days as f64;

        // Calculate consecutive buy days (from most recent)
        let mut consecutive_buy_days = 0u32;
        for d in &lookback_data {
            if d.is_net_buy() {
                consecutive_buy_days += 1;
            } else {
                break;
            }
        }

        Some(ForeignFlowMetrics {
            symbol: symbol.to_string(),
            period_days,
            total_net_buy_volume,
            total_net_buy_value,
            avg_daily_net_buy_volume,
            avg_daily_net_buy_value,
            consecutive_buy_days,
            flow_score: 0.0, // Score is calculated separately when ranking
        })
    }

    /// Calculates flow metrics for all symbols in the data.
    ///
    /// This method is useful for ranking all stocks by foreign flow.
    ///
    /// # Arguments
    ///
    /// * `data` - Slice of ForeignFlowData
    /// * `reference_date` - End date for the lookback period (YYYYMMDD)
    /// * `days` - Number of trading days to look back
    ///
    /// # Returns
    ///
    /// HashMap of symbol -> ForeignFlowMetrics for all symbols with data
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::foreign_flow::{ForeignFlowLoader, ForeignFlowData};
    ///
    /// let data = vec![
    ///     ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
    ///     ForeignFlowData::new("000660", 20250110).with_net_buy(50_000, 5_000_000_000),
    /// ];
    ///
    /// let all_metrics = ForeignFlowLoader::calculate_all_flow_metrics(&data, 20250110, 10);
    /// assert_eq!(all_metrics.len(), 2);
    /// ```
    pub fn calculate_all_flow_metrics(
        data: &[ForeignFlowData],
        reference_date: i32,
        days: u32,
    ) -> HashMap<String, ForeignFlowMetrics> {
        // Get unique symbols
        let symbols: std::collections::HashSet<&str> = data
            .iter()
            .map(|d| d.symbol.as_str())
            .collect();

        let mut result = HashMap::new();

        for symbol in symbols {
            if let Some(metrics) = Self::calculate_n_day_flow(data, symbol, reference_date, days) {
                result.insert(symbol.to_string(), metrics);
            }
        }

        result
    }

    /// Lists available month files in the data directory.
    ///
    /// # Returns
    ///
    /// Vec of YYYYMM values for available files, sorted ascending
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use krx_data::foreign_flow::ForeignFlowLoader;
    ///
    /// let loader = ForeignFlowLoader::new("./data/foreign_flow");
    /// let months = loader.list_available_months();
    /// for yyyymm in &months {
    ///     println!("Available: {}", yyyymm);
    /// }
    /// ```
    pub fn list_available_months(&self) -> Vec<i32> {
        if !self.data_dir.exists() {
            return Vec::new();
        }

        let entries = match fs::read_dir(&self.data_dir) {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let mut months = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();

            if !path.is_file() {
                continue;
            }

            if path.extension().and_then(|s| s.to_str()) != Some("parquet") {
                continue;
            }

            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if let Ok(yyyymm) = stem.parse::<i32>() {
                    // Validate it looks like a YYYYMM value
                    let year = yyyymm / 100;
                    let month = yyyymm % 100;
                    if (1990..=2100).contains(&year) && (1..=12).contains(&month) {
                        months.push(yyyymm);
                    }
                }
            }
        }

        months.sort();
        months
    }

    /// Returns the number of months currently cached.
    #[inline]
    pub fn cached_month_count(&self) -> usize {
        self.cache.len()
    }

    /// Clears all cached data.
    #[inline]
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==========================================================================
    // ForeignFlowData Tests
    // ==========================================================================

    #[test]
    fn test_foreign_flow_data_new() {
        let flow = ForeignFlowData::new("005930", 20250102);
        assert_eq!(flow.symbol, "005930");
        assert_eq!(flow.date, 20250102);
        assert_eq!(flow.net_buy_volume, 0);
        assert_eq!(flow.net_buy_value, 0);
    }

    #[test]
    fn test_foreign_flow_data_with_net_buy() {
        let flow = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(500_000, 35_000_000_000);
        
        assert_eq!(flow.net_buy_volume, 500_000);
        assert_eq!(flow.net_buy_value, 35_000_000_000);
    }

    #[test]
    fn test_foreign_flow_data_with_trading_details() {
        let flow = ForeignFlowData::new("005930", 20250102)
            .with_trading_details(2_000_000, 1_500_000, 140_000_000_000, 105_000_000_000);
        
        assert_eq!(flow.buy_volume, 2_000_000);
        assert_eq!(flow.sell_volume, 1_500_000);
        assert_eq!(flow.buy_value, 140_000_000_000);
        assert_eq!(flow.sell_value, 105_000_000_000);
    }

    #[test]
    fn test_foreign_flow_data_is_net_buy() {
        let buy_day = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(500_000, 35_000_000_000);
        assert!(buy_day.is_net_buy());
        assert!(!buy_day.is_net_sell());
        assert!(!buy_day.is_neutral());
    }

    #[test]
    fn test_foreign_flow_data_is_net_sell() {
        let sell_day = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(-300_000, -21_000_000_000);
        assert!(!sell_day.is_net_buy());
        assert!(sell_day.is_net_sell());
        assert!(!sell_day.is_neutral());
    }

    #[test]
    fn test_foreign_flow_data_is_neutral() {
        let neutral = ForeignFlowData::new("005930", 20250102);
        assert!(!neutral.is_net_buy());
        assert!(!neutral.is_net_sell());
        assert!(neutral.is_neutral());
    }

    #[test]
    fn test_foreign_flow_data_display() {
        let flow = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(500_000, 35_000_000_000);
        let display = format!("{}", flow);
        assert!(display.contains("20250102"));
        assert!(display.contains("005930"));
        assert!(display.contains("순매수"));
    }

    #[test]
    fn test_foreign_flow_data_clone() {
        let flow = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(500_000, 35_000_000_000);
        let cloned = flow.clone();
        assert_eq!(flow, cloned);
    }

    #[test]
    fn test_foreign_flow_data_serialization() {
        let flow = ForeignFlowData::new("005930", 20250102)
            .with_net_buy(500_000, 35_000_000_000);
        
        let json = serde_json::to_string(&flow).unwrap();
        assert!(json.contains("\"symbol\":\"005930\""));
        assert!(json.contains("\"date\":20250102"));
        assert!(json.contains("\"net_buy_volume\":500000"));
    }

    #[test]
    fn test_foreign_flow_data_deserialization() {
        let json = r#"{"symbol":"005930","date":20250102,"net_buy_volume":500000,"net_buy_value":35000000000,"buy_volume":0,"sell_volume":0,"buy_value":0,"sell_value":0}"#;
        let flow: ForeignFlowData = serde_json::from_str(json).unwrap();
        
        assert_eq!(flow.symbol, "005930");
        assert_eq!(flow.date, 20250102);
        assert_eq!(flow.net_buy_volume, 500_000);
    }

    // ==========================================================================
    // ForeignFlowMetrics Tests
    // ==========================================================================

    #[test]
    fn test_foreign_flow_metrics_new() {
        let metrics = ForeignFlowMetrics::new("005930");
        assert_eq!(metrics.symbol, "005930");
        assert_eq!(metrics.flow_score, 0.0);
        assert_eq!(metrics.period_days, 0);
    }

    #[test]
    fn test_foreign_flow_metrics_calculate_score_best() {
        let mut metrics = ForeignFlowMetrics::new("005930");
        metrics.calculate_score(0, 100);
        assert!((metrics.flow_score - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_foreign_flow_metrics_calculate_score_median() {
        let mut metrics = ForeignFlowMetrics::new("005930");
        metrics.calculate_score(50, 100);
        assert!((metrics.flow_score - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_foreign_flow_metrics_calculate_score_worst() {
        let mut metrics = ForeignFlowMetrics::new("005930");
        metrics.calculate_score(99, 100);
        assert!((metrics.flow_score - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_foreign_flow_metrics_calculate_score_edge_case() {
        let mut metrics = ForeignFlowMetrics::new("005930");
        metrics.calculate_score(0, 0);
        assert!((metrics.flow_score - 50.0).abs() < 0.01); // Neutral for edge case
    }

    #[test]
    fn test_foreign_flow_metrics_has_strong_flow() {
        let mut metrics = ForeignFlowMetrics::new("005930");
        metrics.consecutive_buy_days = 5;
        
        assert!(metrics.has_strong_flow(3));
        assert!(metrics.has_strong_flow(5));
        assert!(!metrics.has_strong_flow(7));
    }

    #[test]
    fn test_foreign_flow_metrics_display() {
        let metrics = ForeignFlowMetrics {
            symbol: "005930".to_string(),
            period_days: 10,
            total_net_buy_volume: 5_000_000,
            total_net_buy_value: 350_000_000_000,
            avg_daily_net_buy_volume: 500_000.0,
            avg_daily_net_buy_value: 35_000_000_000.0,
            consecutive_buy_days: 8,
            flow_score: 85.0,
        };
        let display = format!("{}", metrics);
        assert!(display.contains("005930"));
        assert!(display.contains("10일간"));
        assert!(display.contains("연속8일"));
    }

    // ==========================================================================
    // ForeignFlowParams Tests
    // ==========================================================================

    #[test]
    fn test_foreign_flow_params_default() {
        let params = ForeignFlowParams::default();
        assert_eq!(params.lookback_days, 10);
        assert_eq!(params.metric, ForeignFlowMetric::NetBuyValue);
        assert_eq!(params.top_n, 10);
    }

    #[test]
    fn test_foreign_flow_params_short_term() {
        let params = ForeignFlowParams::short_term(5);
        assert_eq!(params.lookback_days, 5);
        assert_eq!(params.top_n, 5);
    }

    #[test]
    fn test_foreign_flow_params_medium_term() {
        let params = ForeignFlowParams::medium_term(10);
        assert_eq!(params.lookback_days, 10);
        assert_eq!(params.top_n, 10);
    }

    #[test]
    fn test_foreign_flow_params_long_term() {
        let params = ForeignFlowParams::long_term(20);
        assert_eq!(params.lookback_days, 20);
        assert_eq!(params.top_n, 20);
    }

    #[test]
    fn test_foreign_flow_params_with_metric() {
        let params = ForeignFlowParams::default()
            .with_metric(ForeignFlowMetric::ConsecutiveBuyDays);
        assert_eq!(params.metric, ForeignFlowMetric::ConsecutiveBuyDays);
    }

    // ==========================================================================
    // ForeignFlowMetric Tests
    // ==========================================================================

    #[test]
    fn test_foreign_flow_metric_default() {
        let metric = ForeignFlowMetric::default();
        assert_eq!(metric, ForeignFlowMetric::NetBuyValue);
    }

    #[test]
    fn test_foreign_flow_metric_korean_name() {
        assert_eq!(ForeignFlowMetric::NetBuyVolume.korean_name(), "순매수량");
        assert_eq!(ForeignFlowMetric::NetBuyValue.korean_name(), "순매수금액");
        assert_eq!(ForeignFlowMetric::ConsecutiveBuyDays.korean_name(), "연속매수일");
    }

    #[test]
    fn test_foreign_flow_metric_display() {
        assert_eq!(format!("{}", ForeignFlowMetric::NetBuyVolume), "순매수량");
        assert_eq!(format!("{}", ForeignFlowMetric::NetBuyValue), "순매수금액");
    }

    #[test]
    fn test_foreign_flow_metric_serialization() {
        let json = serde_json::to_string(&ForeignFlowMetric::ConsecutiveBuyDays).unwrap();
        assert!(json.contains("consecutive_buy_days"));
        
        let json_volume = serde_json::to_string(&ForeignFlowMetric::NetBuyVolume).unwrap();
        assert!(json_volume.contains("net_buy_volume"));
        
        let json_value = serde_json::to_string(&ForeignFlowMetric::NetBuyValue).unwrap();
        assert!(json_value.contains("net_buy_value"));
    }

    #[test]
    fn test_foreign_flow_metric_deserialization() {
        let metric: ForeignFlowMetric = serde_json::from_str("\"consecutive_buy_days\"").unwrap();
        assert_eq!(metric, ForeignFlowMetric::ConsecutiveBuyDays);
        
        let metric_volume: ForeignFlowMetric = serde_json::from_str("\"net_buy_volume\"").unwrap();
        assert_eq!(metric_volume, ForeignFlowMetric::NetBuyVolume);
    }

    // ==========================================================================
    // Real-World Example Tests
    // ==========================================================================

    #[test]
    fn test_samsung_foreign_flow_example() {
        // Simulated Samsung Electronics foreign flow
        let flow = ForeignFlowData {
            symbol: "005930".to_string(),
            date: 20250102,
            net_buy_volume: 500_000,
            net_buy_value: 35_000_000_000, // ~350억원
            buy_volume: 2_000_000,
            sell_volume: 1_500_000,
            buy_value: 140_000_000_000,
            sell_value: 105_000_000_000,
        };

        assert!(flow.is_net_buy());
        assert_eq!(flow.buy_volume - flow.sell_volume, flow.net_buy_volume);
    }

    #[test]
    fn test_foreign_flow_metrics_aggregation() {
        let metrics = ForeignFlowMetrics {
            symbol: "005930".to_string(),
            period_days: 10,
            total_net_buy_volume: 5_000_000,
            total_net_buy_value: 350_000_000_000,
            avg_daily_net_buy_volume: 500_000.0,
            avg_daily_net_buy_value: 35_000_000_000.0,
            consecutive_buy_days: 8,
            flow_score: 0.0,
        };

        assert!(
            (metrics.avg_daily_net_buy_volume - (metrics.total_net_buy_volume as f64 / metrics.period_days as f64)).abs() < 0.01
        );
    }

    // ==========================================================================
    // ForeignFlowLoader Tests
    // ==========================================================================

    #[test]
    fn test_foreign_flow_loader_new() {
        let loader = ForeignFlowLoader::new("./data/foreign_flow");
        assert_eq!(loader.data_dir().to_str().unwrap(), "./data/foreign_flow");
        assert_eq!(loader.cached_month_count(), 0);
    }

    #[test]
    fn test_foreign_flow_loader_file_path() {
        let loader = ForeignFlowLoader::new("/data/foreign_flow");
        let path = loader.file_path(202501);
        assert_eq!(path.to_str().unwrap(), "/data/foreign_flow/202501.parquet");
    }

    #[test]
    fn test_foreign_flow_loader_file_path_relative() {
        let loader = ForeignFlowLoader::new("./data");
        let path = loader.file_path(202412);
        assert_eq!(path.to_str().unwrap(), "./data/202412.parquet");
    }

    #[test]
    fn test_calculate_n_day_flow_basic() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
            ForeignFlowData::new("005930", 20250112).with_net_buy(150_000, 10_500_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 3);
        assert!(metrics.is_some());

        let m = metrics.unwrap();
        assert_eq!(m.symbol, "005930");
        assert_eq!(m.period_days, 3);
        assert_eq!(m.total_net_buy_volume, 450_000);
        assert_eq!(m.total_net_buy_value, 31_500_000_000);
        assert_eq!(m.consecutive_buy_days, 3);
    }

    #[test]
    fn test_calculate_n_day_flow_no_data() {
        let data: Vec<ForeignFlowData> = vec![];
        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 3);
        assert!(metrics.is_none());
    }

    #[test]
    fn test_calculate_n_day_flow_wrong_symbol() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
        ];
        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "000660", 20250112, 3);
        assert!(metrics.is_none());
    }

    #[test]
    fn test_calculate_n_day_flow_limited_data() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250111, 10);
        assert!(metrics.is_some());

        let m = metrics.unwrap();
        assert_eq!(m.period_days, 2);
        assert_eq!(m.total_net_buy_volume, 300_000);
    }

    #[test]
    fn test_calculate_n_day_flow_consecutive_buy_days() {
        let data = vec![
            ForeignFlowData::new("005930", 20250108).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("005930", 20250109).with_net_buy(-50_000, -3_500_000_000),
            ForeignFlowData::new("005930", 20250110).with_net_buy(150_000, 10_500_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
            ForeignFlowData::new("005930", 20250112).with_net_buy(100_000, 7_000_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 5);
        assert!(metrics.is_some());

        let m = metrics.unwrap();
        assert_eq!(m.consecutive_buy_days, 3);
    }

    #[test]
    fn test_calculate_n_day_flow_all_sell_days() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(-100_000, -7_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(-200_000, -14_000_000_000),
            ForeignFlowData::new("005930", 20250112).with_net_buy(-150_000, -10_500_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 3);
        assert!(metrics.is_some());

        let m = metrics.unwrap();
        assert_eq!(m.total_net_buy_volume, -450_000);
        assert_eq!(m.consecutive_buy_days, 0);
    }

    #[test]
    fn test_calculate_all_flow_metrics() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("000660", 20250110).with_net_buy(50_000, 5_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
            ForeignFlowData::new("000660", 20250111).with_net_buy(75_000, 7_500_000_000),
        ];

        let all_metrics = ForeignFlowLoader::calculate_all_flow_metrics(&data, 20250111, 10);
        assert_eq!(all_metrics.len(), 2);
        assert!(all_metrics.contains_key("005930"));
        assert!(all_metrics.contains_key("000660"));

        let samsung = all_metrics.get("005930").unwrap();
        assert_eq!(samsung.total_net_buy_volume, 300_000);

        let hynix = all_metrics.get("000660").unwrap();
        assert_eq!(hynix.total_net_buy_volume, 125_000);
    }

    #[test]
    fn test_calculate_n_day_flow_averages() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 10_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 20_000_000_000),
            ForeignFlowData::new("005930", 20250112).with_net_buy(300_000, 30_000_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250112, 3);
        let m = metrics.unwrap();

        assert!((m.avg_daily_net_buy_volume - 200_000.0).abs() < 0.01);
        assert!((m.avg_daily_net_buy_value - 20_000_000_000.0).abs() < 0.01);
    }

    #[test]
    fn test_foreign_flow_loader_clear_cache() {
        let mut loader = ForeignFlowLoader::new("./data");
        loader.cache.insert(202501, vec![]);
        loader.cache.insert(202502, vec![]);
        
        assert_eq!(loader.cached_month_count(), 2);
        
        loader.clear_cache();
        assert_eq!(loader.cached_month_count(), 0);
    }

    #[test]
    fn test_list_available_months_nonexistent_dir() {
        let loader = ForeignFlowLoader::new("/nonexistent/path");
        let months = loader.list_available_months();
        assert!(months.is_empty());
    }

    #[test]
    fn test_calculate_n_day_flow_future_reference_date() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250120, 10);
        assert!(metrics.is_some());

        let m = metrics.unwrap();
        assert_eq!(m.period_days, 2);
    }

    #[test]
    fn test_calculate_n_day_flow_past_reference_date() {
        let data = vec![
            ForeignFlowData::new("005930", 20250110).with_net_buy(100_000, 7_000_000_000),
            ForeignFlowData::new("005930", 20250111).with_net_buy(200_000, 14_000_000_000),
        ];

        let metrics = ForeignFlowLoader::calculate_n_day_flow(&data, "005930", 20250109, 10);
        assert!(metrics.is_none());
    }
}
