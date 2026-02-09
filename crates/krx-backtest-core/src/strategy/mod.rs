//! Strategy module for full universe backtesting.
//!
//! This module provides comprehensive backtesting functionality for Korean stocks
//! (KOSPI/KOSDAQ) with various filter presets, rotation periods, selection methods,
//! and entry strategies.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_backtest_core::strategy::{
//!     BacktestConfig, FilterPreset, RotationPeriod, SelectionMethod, EntryMethod,
//!     MarketFilter, run_backtest,
//! };
//! use std::collections::HashMap;
//!
//! let config = BacktestConfig::new(
//!     FilterPreset::Moderate,
//!     RotationPeriod::Monthly,
//!     SelectionMethod::Momentum,
//!     EntryMethod::Day1,
//!     MarketFilter::KospiOnly,
//! );
//!
//! let result = run_backtest(&config, &universe, &all_data);
//! println!("Total Return: {:.2}%", result.total_return);
//! ```

pub mod dual_momentum;
pub mod ensemble;
pub mod low_volatility;
pub mod mean_reversion;
pub mod relative_strength;

pub use dual_momentum::{
    calculate_momentum_return, filter_by_dual_momentum, filter_by_dual_momentum_with_returns,
    passes_dual_momentum, DualMomentumFilter, DEFAULT_LOOKBACK_DAYS,
};
pub use ensemble::{ensemble_select, select_top_n, EnsembleConfig, WeightedMethod};
pub use low_volatility::{score_low_volatility, DEFAULT_LOW_VOLATILITY_LOOKBACK};
pub use mean_reversion::{score_mean_reversion, DEFAULT_MEAN_REVERSION_LOOKBACK};
pub use relative_strength::{score_relative_strength, DEFAULT_RELATIVE_STRENGTH_LOOKBACK};

use chrono::{Datelike, NaiveDate, Weekday};
use krx_data::{ForeignFlowParams, OHLCV};
use krx_market::calendar::KrxCalendar;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

// =============================================================================
// CONSTANTS
// =============================================================================

/// Commission rate per trade (0.05%)
pub const COMMISSION_RATE: f64 = 0.0005;

/// Transaction tax rate for Korean stocks (0.15%)
pub const TAX_RATE: f64 = 0.0015;

/// Default initial capital in KRW (100 million won)
pub const INITIAL_CAPITAL: i64 = 100_000_000;

/// Lookback days for weekly rotation
pub const WEEKLY_LOOKBACK_DAYS: usize = 5;

/// Lookback days for monthly rotation
pub const MONTHLY_LOOKBACK_DAYS: usize = 20;

/// Default basket size for diversified portfolio
pub const BASKET_SIZE: usize = 10;

// =============================================================================
// MARKET FILTER
// =============================================================================

/// Market filter for selecting KOSPI, KOSDAQ, or all stocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarketFilter {
    /// Include all stocks
    All,
    /// KOSPI only (symbols starting with '0')
    KospiOnly,
    /// KOSDAQ only (symbols not starting with '0')
    KosdaqOnly,
}

impl MarketFilter {
    /// Check if a symbol matches this market filter.
    #[inline]
    pub fn matches(&self, symbol: &str) -> bool {
        match self {
            MarketFilter::All => true,
            MarketFilter::KospiOnly => symbol.starts_with('0'),
            MarketFilter::KosdaqOnly => !symbol.starts_with('0'),
        }
    }

    /// Returns the name of this market filter.
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            MarketFilter::All => "ALL",
            MarketFilter::KospiOnly => "KOSPI",
            MarketFilter::KosdaqOnly => "KOSDAQ",
        }
    }

    /// Returns all market filter variants.
    #[inline]
    pub fn all() -> Vec<MarketFilter> {
        vec![
            MarketFilter::All,
            MarketFilter::KospiOnly,
            MarketFilter::KosdaqOnly,
        ]
    }
}

impl Default for MarketFilter {
    fn default() -> Self {
        MarketFilter::All
    }
}

// =============================================================================
// FILTER PRESETS
// =============================================================================

/// Filter preset type for universe selection.
///
/// | Filter         | Conservative | Moderate  | Aggressive |
/// |----------------|-------------|-----------|------------|
/// | Min Avg Volume | 500K        | 100K      | 50K        |
/// | Min Avg Value  | 50억원      | 10억원    | 5억원      |
/// | Min Price      | 10,000원    | 5,000원   | 1,000원    |
/// | Min Activity   | 90%         | 80%       | 70%        |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FilterPreset {
    /// High liquidity, established stocks only
    Conservative,
    /// Balance between liquidity and universe size
    Moderate,
    /// Maximum universe, minimal filtering
    Aggressive,
}

impl FilterPreset {
    /// Returns the name of this filter preset.
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            FilterPreset::Conservative => "Conservative",
            FilterPreset::Moderate => "Moderate",
            FilterPreset::Aggressive => "Aggressive",
        }
    }

    /// Returns all filter preset variants.
    #[inline]
    pub fn all() -> Vec<FilterPreset> {
        vec![
            FilterPreset::Conservative,
            FilterPreset::Moderate,
            FilterPreset::Aggressive,
        ]
    }
}

impl Default for FilterPreset {
    fn default() -> Self {
        FilterPreset::Moderate
    }
}

// =============================================================================
// ROTATION PERIODS
// =============================================================================

/// Rotation period for portfolio rebalancing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RotationPeriod {
    /// Weekly rotation (~17 periods Sep-Dec)
    Weekly,
    /// Monthly rotation (4 periods Sep-Dec)
    Monthly,
}

impl RotationPeriod {
    /// Returns the name of this rotation period.
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            RotationPeriod::Weekly => "Weekly",
            RotationPeriod::Monthly => "Monthly",
        }
    }

    /// Returns all rotation period variants.
    #[inline]
    pub fn all() -> Vec<RotationPeriod> {
        vec![RotationPeriod::Weekly, RotationPeriod::Monthly]
    }

    /// Returns the lookback days for this rotation period.
    #[inline]
    pub fn lookback_days(&self) -> usize {
        match self {
            RotationPeriod::Weekly => WEEKLY_LOOKBACK_DAYS,
            RotationPeriod::Monthly => MONTHLY_LOOKBACK_DAYS,
        }
    }
}

impl Default for RotationPeriod {
    fn default() -> Self {
        RotationPeriod::Monthly
    }
}

// =============================================================================
// SELECTION METHODS
// =============================================================================

/// Stock selection method.
///
/// # Important: ForeignFlow Limitation
///
/// **`ForeignFlow` requires external flow data and CANNOT be used with the generic
/// selection functions [`select_stock_with_signal()`] or [`select_top_k_stocks()`].**
///
/// These functions will **panic** if called with `ForeignFlow` because they lack
/// the required `flow_data: &HashMap<String, f64>` parameter.
///
/// For ForeignFlow selection, use one of these approaches:
/// - **Dedicated functions**: [`select_by_foreign_flow()`] or [`select_by_foreign_flow_with_scores()`]
/// - **Ensemble mode**: Use [`ensemble::ensemble_select()`] with pre-calculated foreign flow scores
///
/// # Example (correct usage)
/// ```rust,ignore
/// // Option 1: Use dedicated function with flow_data
/// let selected = select_by_foreign_flow(&candidates, &flow_data, &params);
///
/// // Option 2: Use ensemble mode with pre-calculated scores
/// let method_scores = HashMap::from([
///     ("foreign_flow".to_string(), flow_scores),
/// ]);
/// let results = ensemble_select(&candidates, &method_scores, &config);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SelectionMethod {
    /// Select stocks with highest momentum (price change)
    Momentum,
    /// Select stocks with highest volume breakout ratio
    VolumeBreakout,
    /// Select stocks based on foreign investor flow (외국인 수급)
    ForeignFlow(ForeignFlowParams),
    /// Random selection (baseline)
    Random,
    /// Mean reversion strategy (평균회귀) - select oversold stocks
    MeanReversion {
        /// Lookback period in days for calculating mean
        lookback: usize,
    },
    /// Relative strength strategy (상대강도) - select stocks outperforming market baseline
    RelativeStrength {
        /// Lookback period in days for calculating relative return
        lookback: usize,
    },
    /// Low volatility strategy (저변동성) - select stocks with lowest volatility
    LowVolatility {
        /// Lookback period in days for calculating volatility
        lookback: usize,
    },
}

impl SelectionMethod {
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "Momentum",
            SelectionMethod::VolumeBreakout => "VolumeBreak",
            SelectionMethod::ForeignFlow(_) => "ForeignFlow",
            SelectionMethod::Random => "Random",
            SelectionMethod::MeanReversion { .. } => "MeanReversion",
            SelectionMethod::RelativeStrength { .. } => "RelativeStrength",
            SelectionMethod::LowVolatility { .. } => "LowVolatility",
        }
    }

    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "모멘텀",
            SelectionMethod::VolumeBreakout => "거래량 돌파",
            SelectionMethod::ForeignFlow(_) => "외국인 수급",
            SelectionMethod::Random => "랜덤",
            SelectionMethod::MeanReversion { .. } => "평균회귀",
            SelectionMethod::RelativeStrength { .. } => "상대강도",
            SelectionMethod::LowVolatility { .. } => "저변동성",
        }
    }

    #[inline]
    pub fn all() -> Vec<SelectionMethod> {
        vec![
            SelectionMethod::Momentum,
            SelectionMethod::VolumeBreakout,
            SelectionMethod::ForeignFlow(ForeignFlowParams::default()),
            SelectionMethod::Random,
            SelectionMethod::MeanReversion {
                lookback: DEFAULT_MEAN_REVERSION_LOOKBACK,
            },
            SelectionMethod::RelativeStrength {
                lookback: DEFAULT_RELATIVE_STRENGTH_LOOKBACK,
            },
            SelectionMethod::LowVolatility {
                lookback: DEFAULT_LOW_VOLATILITY_LOOKBACK,
            },
        ]
    }
}

impl Default for SelectionMethod {
    fn default() -> Self {
        SelectionMethod::Momentum
    }
}

// =============================================================================
// ENTRY METHODS
// =============================================================================

/// Entry timing method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntryMethod {
    /// Enter on the first day of the period
    Day1,
    /// Wait for a 2% gap down from previous close
    GapDown,
}

impl EntryMethod {
    /// Returns the name of this entry method.
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            EntryMethod::Day1 => "Day1",
            EntryMethod::GapDown => "GapDown",
        }
    }

    /// Returns all entry method variants.
    #[inline]
    pub fn all() -> Vec<EntryMethod> {
        vec![EntryMethod::Day1, EntryMethod::GapDown]
    }
}

impl Default for EntryMethod {
    fn default() -> Self {
        EntryMethod::Day1
    }
}

// =============================================================================
// STOCK FILTER
// =============================================================================

/// Filter criteria for stock universe selection.
#[derive(Debug, Clone)]
pub struct StockFilter {
    /// Filter preset name
    pub preset: FilterPreset,
    /// Minimum average daily volume (shares) over lookback period
    pub min_avg_volume: i64,
    /// Minimum average daily trading value (KRW) over lookback period
    pub min_avg_value: i64,
    /// Minimum stock price (KRW) - avoids penny stocks
    pub min_price: i64,
    /// Minimum activity ratio - must trade on this fraction of days
    pub min_activity_ratio: f64,
    /// Lookback days for calculating metrics
    pub lookback_days: usize,
    /// Filter to top N stocks by market cap at selection date (point-in-time, no lookahead bias)
    /// If Some, only stocks in the top N by market cap will pass the filter
    pub market_cap_top_n: Option<usize>,
    /// Minimum listing age in months at selection date
    /// Calculated from the first available OHLCV data date
    pub min_listing_months: Option<u32>,
}

impl StockFilter {
    /// Conservative filter: High liquidity, established stocks only.
    #[inline]
    pub fn conservative() -> Self {
        Self {
            preset: FilterPreset::Conservative,
            min_avg_volume: 500_000,
            min_avg_value: 5_000_000_000,
            min_price: 10_000,
            min_activity_ratio: 0.90,
            lookback_days: 20,
            market_cap_top_n: None,
            min_listing_months: None,
        }
    }

    /// Moderate filter: Balance between liquidity and universe size.
    #[inline]
    pub fn moderate() -> Self {
        Self {
            preset: FilterPreset::Moderate,
            min_avg_volume: 100_000,
            min_avg_value: 1_000_000_000,
            min_price: 5_000,
            min_activity_ratio: 0.80,
            lookback_days: 20,
            market_cap_top_n: None,
            min_listing_months: None,
        }
    }

    /// Aggressive filter: Maximum universe, minimal filtering.
    #[inline]
    pub fn aggressive() -> Self {
        Self {
            preset: FilterPreset::Aggressive,
            min_avg_volume: 50_000,
            min_avg_value: 500_000_000,
            min_price: 1_000,
            min_activity_ratio: 0.70,
            lookback_days: 20,
            market_cap_top_n: None,
            min_listing_months: None,
        }
    }

    /// Create filter from preset.
    #[inline]
    pub fn from_preset(preset: FilterPreset) -> Self {
        match preset {
            FilterPreset::Conservative => Self::conservative(),
            FilterPreset::Moderate => Self::moderate(),
            FilterPreset::Aggressive => Self::aggressive(),
        }
    }

    /// Builder method: set market cap top N filter.
    #[inline]
    pub fn with_market_cap_top_n(mut self, n: usize) -> Self {
        self.market_cap_top_n = Some(n);
        self
    }

    /// Builder method: set minimum listing months filter.
    #[inline]
    pub fn with_min_listing_months(mut self, months: u32) -> Self {
        self.min_listing_months = Some(months);
        self
    }
}

// =============================================================================
// PERIOD DEFINITION
// =============================================================================

/// Trading period definition.
#[derive(Debug, Clone)]
pub struct Period {
    /// Period label (e.g., "W01", "Sep")
    pub label: String,
    /// Start date in YYYYMMDD format
    pub start_date: i32,
    /// End date in YYYYMMDD format
    pub end_date: i32,
}

// =============================================================================
// BACKTEST RESULT
// =============================================================================

/// Result from a strategy backtest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    /// Filter preset used
    pub filter_preset: FilterPreset,
    /// Rotation period used
    pub rotation: RotationPeriod,
    /// Selection method used
    pub selection: SelectionMethod,
    /// Entry method used
    pub entry: EntryMethod,
    /// Total return as percentage
    pub total_return: f64,
    /// Final portfolio value in KRW
    pub final_value: i64,
    /// Number of trades executed
    pub num_trades: usize,
    /// Average number of stocks passing filter per period
    pub avg_stocks_passed: f64,
}

// =============================================================================
// TRADE LOG
// =============================================================================

/// Detailed trade log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeLog {
    /// Period label
    pub period_label: String,
    /// Stock symbol
    pub symbol: String,
    /// Momentum or volume breakout signal value
    pub momentum_or_volume_signal: f64,
    /// Entry date in YYYYMMDD format
    pub entry_date: i32,
    /// Entry price in KRW
    pub entry_price: i64,
    /// Exit date in YYYYMMDD format
    pub exit_date: i32,
    /// Exit price in KRW
    pub exit_price: i64,
    /// Number of shares traded
    pub shares: i64,
    /// Return percentage for this trade
    pub return_pct: f64,
    /// Portfolio value before trade
    pub portfolio_before: i64,
    /// Portfolio value after trade
    pub portfolio_after: i64,
    /// Number of stocks in universe for this period
    pub stocks_in_universe: usize,
}

// =============================================================================
// BACKTEST CONFIG
// =============================================================================

/// Configuration for running a strategy backtest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    /// Filter preset for universe selection
    pub filter_preset: FilterPreset,
    /// Portfolio rotation period
    pub rotation: RotationPeriod,
    /// Stock selection method
    pub selection: SelectionMethod,
    /// Entry timing method
    pub entry: EntryMethod,
    /// Market filter
    pub market: MarketFilter,
    /// Initial capital in KRW
    pub initial_capital: i64,
    /// Basket size (number of stocks to hold)
    pub basket_size: usize,
    /// Custom override for minimum average trading value (in KRW)
    /// If Some, this overrides the preset's min_avg_value
    #[serde(default)]
    pub min_avg_value_override: Option<i64>,
}

impl BacktestConfig {
    #[inline]
    pub fn new(
        filter_preset: FilterPreset,
        rotation: RotationPeriod,
        selection: SelectionMethod,
        entry: EntryMethod,
        market: MarketFilter,
    ) -> Self {
        Self {
            filter_preset,
            rotation,
            selection,
            entry,
            market,
            initial_capital: INITIAL_CAPITAL,
            basket_size: BASKET_SIZE,
            min_avg_value_override: None,
        }
    }

    /// Create with custom initial capital.
    #[inline]
    pub fn with_capital(mut self, capital: i64) -> Self {
        self.initial_capital = capital;
        self
    }

    #[inline]
    pub fn with_basket_size(mut self, size: usize) -> Self {
        self.basket_size = size;
        self
    }

    #[inline]
    pub fn with_min_avg_value_override(mut self, min_avg_value: i64) -> Self {
        self.min_avg_value_override = Some(min_avg_value);
        self
    }
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            filter_preset: FilterPreset::default(),
            rotation: RotationPeriod::default(),
            selection: SelectionMethod::default(),
            entry: EntryMethod::default(),
            market: MarketFilter::default(),
            initial_capital: INITIAL_CAPITAL,
            basket_size: BASKET_SIZE,
            min_avg_value_override: None,
        }
    }
}

// =============================================================================
// UTILITY FUNCTIONS
// =============================================================================

/// Convert NaiveDate to YYYYMMDD integer format.
#[inline]
pub fn date_to_i32(date: NaiveDate) -> i32 {
    date.year() * 10000 + date.month() as i32 * 100 + date.day() as i32
}

/// Convert YYYYMMDD integer to NaiveDate.
#[inline]
pub fn i32_to_date(yyyymmdd: i32) -> Option<NaiveDate> {
    let year = yyyymmdd / 10000;
    let month = (yyyymmdd / 100) % 100;
    let day = yyyymmdd % 100;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32)
}

/// Find the first trading day in a date range.
pub fn first_trading_day_in_range(calendar: &KrxCalendar, start: i32, end: i32) -> i32 {
    let mut current = start;
    while current <= end {
        if calendar.is_trading_day(current) {
            return current;
        }
        if let Some(d) = i32_to_date(current) {
            current = date_to_i32(d + chrono::Duration::days(1));
        } else {
            break;
        }
    }
    start
}

/// Find the last trading day in a date range.
pub fn last_trading_day_in_range(calendar: &KrxCalendar, start: i32, end: i32) -> i32 {
    let mut current = end;
    while current >= start {
        if calendar.is_trading_day(current) {
            return current;
        }
        if let Some(d) = i32_to_date(current) {
            current = date_to_i32(d - chrono::Duration::days(1));
        } else {
            break;
        }
    }
    end
}

/// Generate weekly periods from Sep 1 to Dec 29, 2025.
pub fn generate_weekly_periods() -> Vec<Period> {
    let calendar = KrxCalendar::load_2025();
    let mut periods = Vec::new();

    let mut current = match i32_to_date(20250901) {
        Some(d) => d,
        None => return periods,
    };
    let end = match i32_to_date(20251229) {
        Some(d) => d,
        None => return periods,
    };

    let mut week_num = 1;

    while current <= end {
        let week_start = if current.weekday() == Weekday::Mon {
            current
        } else {
            let days_since_monday = current.weekday().num_days_from_monday();
            current + chrono::Duration::days((7 - days_since_monday) as i64)
        };

        if week_start > end {
            break;
        }

        let week_end = week_start + chrono::Duration::days(4);
        let actual_end = if week_end > end { end } else { week_end };

        let start_i32 = date_to_i32(week_start);
        let end_i32 = date_to_i32(actual_end);

        if calendar.is_trading_day(start_i32) || calendar.is_trading_day(end_i32) {
            periods.push(Period {
                label: format!("W{:02}", week_num),
                start_date: start_i32,
                end_date: end_i32,
            });
            week_num += 1;
        }

        current = week_start + chrono::Duration::days(7);
    }

    periods
}

/// Generate monthly periods for Sep, Oct, Nov, Dec 2025.
pub fn generate_monthly_periods() -> Vec<Period> {
    vec![
        Period {
            label: "Sep".to_string(),
            start_date: 20250901,
            end_date: 20250930,
        },
        Period {
            label: "Oct".to_string(),
            start_date: 20251001,
            end_date: 20251031,
        },
        Period {
            label: "Nov".to_string(),
            start_date: 20251101,
            end_date: 20251130,
        },
        Period {
            label: "Dec".to_string(),
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

// =============================================================================
// FILTERING LOGIC
// =============================================================================

/// Calculate filtering metrics for a stock at a given date.
///
/// Returns: (avg_volume, avg_value, last_price, activity_ratio, data_days)
pub fn calculate_stock_metrics(
    symbol: &str,
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(i64, i64, i64, f64, usize)> {
    let hist = all_data.get(symbol)?;
    let bars: Vec<&OHLCV> = hist.iter().filter(|b| b.date < selection_date).collect();

    if bars.is_empty() {
        return None;
    }

    let start_idx = bars.len().saturating_sub(lookback_days);
    let recent_bars = &bars[start_idx..];

    if recent_bars.is_empty() {
        return None;
    }

    let avg_volume = recent_bars.iter().map(|b| b.volume).sum::<i64>() / recent_bars.len() as i64;

    let avg_value = recent_bars
        .iter()
        .map(|b| (b.close * b.volume) / 1000)
        .sum::<i64>()
        * 1000
        / recent_bars.len() as i64;

    let last_price = recent_bars.last()?.close;

    let active_days = recent_bars.iter().filter(|b| b.volume > 0).count();
    let activity_ratio = active_days as f64 / recent_bars.len() as f64;

    Some((
        avg_volume,
        avg_value,
        last_price,
        activity_ratio,
        recent_bars.len(),
    ))
}

/// Filter universe based on criteria, return symbols that pass.
pub fn filter_universe(
    universe: &[String],
    filter: &StockFilter,
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Vec<String> {
    let mut passed = Vec::new();

    for symbol in universe {
        let metrics =
            calculate_stock_metrics(symbol, selection_date, filter.lookback_days, all_data);

        if let Some((avg_vol, avg_val, price, activity, data_days)) = metrics {
            if data_days >= filter.lookback_days / 2
                && avg_vol >= filter.min_avg_volume
                && avg_val >= filter.min_avg_value
                && price >= filter.min_price
                && activity >= filter.min_activity_ratio
            {
                passed.push(symbol.clone());
            }
        }
    }

    passed
}

/// Calculate listing age in months from first OHLCV date to selection date.
///
/// Returns 0 if the stock was listed in the same month or after the selection date.
#[inline]
pub fn calculate_listing_months(first_date: i32, selection_date: i32) -> u32 {
    let first_year = first_date / 10000;
    let first_month = (first_date / 100) % 100;
    let sel_year = selection_date / 10000;
    let sel_month = (selection_date / 100) % 100;
    let months = (sel_year - first_year) * 12 + (sel_month - first_month);
    months.max(0) as u32
}

/// Filter universe with extended criteria including point-in-time market cap and listing age.
///
/// This function extends the basic `filter_universe()` by adding:
/// - `market_cap_top_n`: Filter to only include stocks in the top N by market cap at selection_date
/// - `min_listing_months`: Filter stocks that have been listed for at least N months
///
/// **IMPORTANT**: Uses point-in-time data to avoid lookahead bias.
/// Market cap is loaded for the selection_date (or closest previous date).
/// Listing age is calculated from the first available OHLCV data date.
pub fn filter_universe_extended(
    universe: &[String],
    filter: &StockFilter,
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
    market_cap_dir: Option<&Path>,
) -> Vec<String> {
    let mut passed = filter_universe(universe, filter, selection_date, all_data);

    if let (Some(top_n), Some(dir)) = (filter.market_cap_top_n, market_cap_dir) {
        let market_cap_data = krx_data::load_market_cap_for_date(dir, selection_date);
        if !market_cap_data.is_empty() {
            let top_symbols = krx_data::get_top_n_by_market_cap(&market_cap_data, top_n);
            let top_set: std::collections::HashSet<_> = top_symbols.into_iter().collect();
            passed.retain(|symbol| top_set.contains(symbol));
        }
    }

    if let Some(min_months) = filter.min_listing_months {
        passed.retain(|symbol| {
            if let Some(bars) = all_data.get(symbol) {
                if let Some(first_bar) = bars.first() {
                    let listing_months = calculate_listing_months(first_bar.date, selection_date);
                    return listing_months >= min_months;
                }
            }
            false
        });
    }

    passed
}

// =============================================================================
// SELECTION LOGIC
// =============================================================================

/// Get historical data for a symbol before a selection date.
pub fn get_historical_data(
    all_data: &HashMap<String, Vec<OHLCV>>,
    symbol: &str,
    selection_date: i32,
) -> Vec<OHLCV> {
    all_data
        .get(symbol)
        .map(|bars| {
            bars.iter()
                .filter(|b| b.date < selection_date)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// Calculate momentum (price change) over lookback period.
pub fn calculate_momentum(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }
    let start_close = recent.first()?.close as f64;
    let end_close = recent.last()?.close as f64;
    if start_close == 0.0 {
        return None;
    }
    Some((end_close - start_close) / start_close)
}

/// Calculate volume breakout ratio.
pub fn calculate_volume_breakout(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }
    let avg_vol: f64 = recent.iter().map(|b| b.volume as f64).sum::<f64>() / recent.len() as f64;
    let last_vol = recent.last()?.volume as f64;
    if avg_vol == 0.0 {
        return None;
    }
    Some(last_vol / avg_vol)
}

/// Select a single stock based on selection method.
pub fn select_stock(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<String> {
    select_stock_with_signal(method, universe, selection_date, lookback_days, all_data)
        .map(|(s, _)| s)
}

/// Select a single stock with its signal value.
///
/// # Panics
///
/// Panics if called with [`SelectionMethod::ForeignFlow`]. ForeignFlow requires
/// external flow data that this function cannot access. Use [`select_by_foreign_flow()`]
/// or [`select_by_foreign_flow_with_scores()`] instead.
pub fn select_stock_with_signal(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, f64)> {
    if universe.is_empty() {
        return None;
    }

    match method {
        SelectionMethod::Momentum => {
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(mom) = calculate_momentum(&hist, lookback_days) {
                    if best.is_none() || mom > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), mom));
                    }
                }
            }
            best
        }
        SelectionMethod::VolumeBreakout => {
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(ratio) = calculate_volume_breakout(&hist, lookback_days) {
                    if best.is_none() || ratio > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), ratio));
                    }
                }
            }
            best
        }
        SelectionMethod::ForeignFlow(_) => {
            panic!(
                "ForeignFlow selection requires external flow data. \
                Use select_by_foreign_flow() or select_by_foreign_flow_with_scores() instead, \
                or use ensemble mode with pre-calculated scores."
            );
        }
        SelectionMethod::Random => {
            let seed = selection_date as usize;
            let idx = seed % universe.len();
            Some((universe[idx].clone(), 0.0))
        }
        SelectionMethod::MeanReversion { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(score) = score_mean_reversion(&hist, lb) {
                    if best.is_none() || score > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), score));
                    }
                }
            }
            best
        }
        SelectionMethod::LowVolatility { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(score) = score_low_volatility(&hist, lb) {
                    if best.is_none() || score > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), score));
                    }
                }
            }
            best
        }
        SelectionMethod::RelativeStrength { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let momentum_scores: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_momentum(&hist, lb).map(|m| (symbol.clone(), m))
                })
                .collect();

            if momentum_scores.is_empty() {
                return None;
            }

            let benchmark =
                momentum_scores.iter().map(|(_, m)| *m).sum::<f64>() / momentum_scores.len() as f64;

            momentum_scores
                .into_iter()
                .map(|(symbol, stock_momentum)| {
                    let score = stock_momentum - benchmark;
                    (symbol, score)
                })
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        }
    }
}

/// Select top K stocks with their signal values.
///
/// # Panics
///
/// Panics if called with [`SelectionMethod::ForeignFlow`]. ForeignFlow requires
/// external flow data that this function cannot access. Use [`select_by_foreign_flow()`]
/// or [`select_by_foreign_flow_with_scores()`] instead.
pub fn select_top_k_stocks(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
    k: usize,
) -> Vec<(String, f64)> {
    if universe.is_empty() || k == 0 {
        return Vec::new();
    }

    match method {
        SelectionMethod::Momentum => {
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_momentum(&hist, lookback_days).map(|m| (symbol.clone(), m))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::VolumeBreakout => {
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_volume_breakout(&hist, lookback_days).map(|v| (symbol.clone(), v))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::ForeignFlow(_) => {
            panic!(
                "ForeignFlow selection requires external flow data. \
                Use select_by_foreign_flow() or select_by_foreign_flow_with_scores() instead, \
                or use ensemble mode with pre-calculated scores."
            );
        }
        SelectionMethod::Random => {
            let seed = selection_date as usize;
            let mut indices: Vec<usize> = (0..universe.len()).collect();
            for i in 0..k.min(universe.len()) {
                let j = (seed + i * 7919) % (universe.len() - i) + i;
                indices.swap(i, j);
            }
            indices
                .into_iter()
                .take(k)
                .map(|i| (universe[i].clone(), 0.0))
                .collect()
        }
        SelectionMethod::MeanReversion { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    score_mean_reversion(&hist, lb).map(|s| (symbol.clone(), s))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::LowVolatility { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    score_low_volatility(&hist, lb).map(|s| (symbol.clone(), s))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::RelativeStrength { lookback } => {
            let lb = if lookback > 0 {
                lookback
            } else {
                lookback_days
            };
            let momentum_scores: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_momentum(&hist, lb).map(|m| (symbol.clone(), m))
                })
                .collect();

            if momentum_scores.is_empty() {
                return Vec::new();
            }

            let benchmark =
                momentum_scores.iter().map(|(_, m)| *m).sum::<f64>() / momentum_scores.len() as f64;
            let mut scored: Vec<(String, f64)> = momentum_scores
                .into_iter()
                .map(|(symbol, stock_momentum)| {
                    let score = stock_momentum - benchmark;
                    (symbol, score)
                })
                .collect();

            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
    }
}

/// Select top N stocks by foreign investor flow (외국인 수급) scores.
pub fn select_by_foreign_flow(
    candidates: &[String],
    flow_data: &HashMap<String, f64>,
    params: &ForeignFlowParams,
) -> Vec<String> {
    let mut scored: Vec<_> = candidates
        .iter()
        .filter_map(|symbol| flow_data.get(symbol).map(|score| (symbol.clone(), *score)))
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    scored
        .into_iter()
        .take(params.top_n as usize)
        .map(|(symbol, _)| symbol)
        .collect()
}

/// Select top N stocks by foreign flow, returning symbols with their scores.
pub fn select_by_foreign_flow_with_scores(
    candidates: &[String],
    flow_data: &HashMap<String, f64>,
    params: &ForeignFlowParams,
) -> Vec<(String, f64)> {
    let mut scored: Vec<_> = candidates
        .iter()
        .filter_map(|symbol| flow_data.get(symbol).map(|score| (symbol.clone(), *score)))
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    scored.into_iter().take(params.top_n as usize).collect()
}

// =============================================================================
// ENTRY LOGIC
// =============================================================================

/// Determine entry day based on entry method.
pub fn get_entry_day(method: EntryMethod, bars: &[OHLCV]) -> usize {
    match method {
        EntryMethod::Day1 => 0,
        EntryMethod::GapDown => {
            for i in 1..bars.len() {
                let prev_close = bars[i - 1].close as f64;
                let today_open = bars[i].open as f64;
                if today_open < prev_close * 0.98 {
                    return i;
                }
            }
            2.min(bars.len().saturating_sub(1))
        }
    }
}

// =============================================================================
// TRADE EXECUTION
// =============================================================================

/// Calculate transaction costs (commission + tax).
pub fn calculate_costs(notional: i64, is_sell: bool) -> i64 {
    let commission = (notional as f64 * COMMISSION_RATE).round() as i64;
    let tax = if is_sell {
        (notional as f64 * TAX_RATE).round() as i64
    } else {
        0
    };
    commission + tax
}

/// Trade execution result.
#[derive(Debug, Clone)]
pub struct TradeExecution {
    /// Entry date
    pub entry_date: i32,
    /// Entry price
    pub entry_price: i64,
    /// Exit date
    pub exit_date: i32,
    /// Exit price
    pub exit_price: i64,
    /// Number of shares
    pub shares: i64,
    /// New portfolio value after trade
    pub new_value: i64,
    /// Return percentage
    pub return_pct: f64,
}

/// Execute a trade and return (new_value, return_pct).
pub fn execute_trade(bars: &[OHLCV], entry_idx: usize, capital: i64) -> Option<(i64, f64)> {
    execute_trade_detailed(bars, entry_idx, capital).map(|t| (t.new_value, t.return_pct))
}

/// Execute a trade with detailed results.
pub fn execute_trade_detailed(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
) -> Option<TradeExecution> {
    if entry_idx >= bars.len() || bars.is_empty() {
        return None;
    }

    let entry_bar = &bars[entry_idx];
    let exit_bar = &bars[bars.len() - 1];

    let entry_price = entry_bar.open;
    let exit_price = exit_bar.close;

    if entry_price == 0 {
        return None;
    }

    let buy_cost = calculate_costs(capital, false);
    let usable = capital - buy_cost;
    let shares = usable / entry_price;

    if shares == 0 {
        return None;
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;
    let sell_cost = calculate_costs(exit_notional, true);

    let pnl = exit_notional - entry_notional - buy_cost - sell_cost;
    let new_value = capital + pnl;
    let return_pct = pnl as f64 / entry_notional as f64 * 100.0;

    Some(TradeExecution {
        entry_date: entry_bar.date,
        entry_price,
        exit_date: exit_bar.date,
        exit_price,
        shares,
        new_value,
        return_pct,
    })
}

// =============================================================================
// BACKTEST ENGINE
// =============================================================================

pub fn run_backtest(
    config: &BacktestConfig,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> BacktestResult {
    let calendar = KrxCalendar::load_2025();
    let mut filter = StockFilter::from_preset(config.filter_preset);
    if let Some(min_val) = config.min_avg_value_override {
        filter.min_avg_value = min_val;
    }
    let lookback_days = config.rotation.lookback_days();

    let periods = match config.rotation {
        RotationPeriod::Weekly => generate_weekly_periods(),
        RotationPeriod::Monthly => generate_monthly_periods(),
    };

    let mut portfolio = config.initial_capital;
    let mut num_trades = 0;
    let mut total_stocks_passed = 0usize;
    let mut period_count = 0usize;

    for period in &periods {
        let selection_date =
            first_trading_day_in_range(&calendar, period.start_date, period.end_date);
        let end_date = last_trading_day_in_range(&calendar, period.start_date, period.end_date);

        let filtered = filter_universe(universe, &filter, selection_date, all_data);
        total_stocks_passed += filtered.len();
        period_count += 1;

        if filtered.is_empty() {
            continue;
        }

        let selected = select_top_k_stocks(
            config.selection.clone(),
            &filtered,
            selection_date,
            lookback_days,
            all_data,
            config.basket_size,
        );
        let actual_k = selected.len();

        if actual_k == 0 {
            continue;
        }

        let capital_per_stock = portfolio / actual_k as i64;
        let mut period_end_value = 0i64;
        let mut period_trades = 0;

        for (symbol, _signal) in &selected {
            let period_bars: Vec<OHLCV> = all_data
                .get(symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if period_bars.is_empty() {
                period_end_value += capital_per_stock;
                continue;
            }

            let entry_idx = get_entry_day(config.entry, &period_bars);

            if let Some((new_value, _)) = execute_trade(&period_bars, entry_idx, capital_per_stock)
            {
                period_end_value += new_value;
                period_trades += 1;
            } else {
                period_end_value += capital_per_stock;
            }
        }

        portfolio = period_end_value;
        num_trades += period_trades;
    }

    let total_return = (portfolio as f64 / config.initial_capital as f64 - 1.0) * 100.0;
    let avg_stocks_passed = if period_count > 0 {
        total_stocks_passed as f64 / period_count as f64
    } else {
        0.0
    };

    BacktestResult {
        filter_preset: config.filter_preset,
        rotation: config.rotation,
        selection: config.selection.clone(),
        entry: config.entry,
        total_return,
        final_value: portfolio,
        num_trades,
        avg_stocks_passed,
    }
}

pub fn run_detailed_backtest(
    config: &BacktestConfig,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> (BacktestResult, Vec<TradeLog>) {
    let calendar = KrxCalendar::load_2025();
    let mut filter = StockFilter::from_preset(config.filter_preset);
    if let Some(min_val) = config.min_avg_value_override {
        filter.min_avg_value = min_val;
    }
    let lookback_days = config.rotation.lookback_days();

    let periods = match config.rotation {
        RotationPeriod::Weekly => generate_weekly_periods(),
        RotationPeriod::Monthly => generate_monthly_periods(),
    };

    let mut portfolio = config.initial_capital;
    let mut num_trades = 0;
    let mut total_stocks_passed = 0usize;
    let mut period_count = 0usize;
    let mut trade_logs: Vec<TradeLog> = Vec::new();

    for period in &periods {
        let selection_date =
            first_trading_day_in_range(&calendar, period.start_date, period.end_date);
        let end_date = last_trading_day_in_range(&calendar, period.start_date, period.end_date);

        let filtered = filter_universe(universe, &filter, selection_date, all_data);
        let stocks_count = filtered.len();
        total_stocks_passed += stocks_count;
        period_count += 1;

        if filtered.is_empty() {
            continue;
        }

        let selected = select_top_k_stocks(
            config.selection.clone(),
            &filtered,
            selection_date,
            lookback_days,
            all_data,
            config.basket_size,
        );
        let actual_k = selected.len();

        if actual_k == 0 {
            continue;
        }

        let capital_per_stock = portfolio / actual_k as i64;
        let mut period_end_value = 0i64;
        let mut period_trades = 0;

        for (symbol, signal_value) in &selected {
            let period_bars: Vec<OHLCV> = all_data
                .get(symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if period_bars.is_empty() {
                period_end_value += capital_per_stock;
                continue;
            }

            let entry_idx = get_entry_day(config.entry, &period_bars);

            if let Some(exec) = execute_trade_detailed(&period_bars, entry_idx, capital_per_stock) {
                period_end_value += exec.new_value;
                period_trades += 1;

                trade_logs.push(TradeLog {
                    period_label: period.label.clone(),
                    symbol: symbol.clone(),
                    momentum_or_volume_signal: signal_value * 100.0,
                    entry_date: exec.entry_date,
                    entry_price: exec.entry_price,
                    exit_date: exec.exit_date,
                    exit_price: exec.exit_price,
                    shares: exec.shares,
                    return_pct: exec.return_pct,
                    portfolio_before: capital_per_stock,
                    portfolio_after: exec.new_value,
                    stocks_in_universe: stocks_count,
                });
            } else {
                period_end_value += capital_per_stock;
            }
        }

        portfolio = period_end_value;
        num_trades += period_trades;
    }

    let total_return = (portfolio as f64 / config.initial_capital as f64 - 1.0) * 100.0;
    let avg_stocks_passed = if period_count > 0 {
        total_stocks_passed as f64 / period_count as f64
    } else {
        0.0
    };

    let result = BacktestResult {
        filter_preset: config.filter_preset,
        rotation: config.rotation,
        selection: config.selection.clone(),
        entry: config.entry,
        total_return,
        final_value: portfolio,
        num_trades,
        avg_stocks_passed,
    };

    (result, trade_logs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_data::ForeignFlowMetric;

    #[test]
    fn test_filter_presets() {
        let conservative = StockFilter::conservative();
        let moderate = StockFilter::moderate();
        let aggressive = StockFilter::aggressive();

        assert!(conservative.min_avg_volume > moderate.min_avg_volume);
        assert!(moderate.min_avg_volume > aggressive.min_avg_volume);

        assert!(conservative.min_avg_value > moderate.min_avg_value);
        assert!(moderate.min_avg_value > aggressive.min_avg_value);

        assert!(conservative.min_price > moderate.min_price);
        assert!(moderate.min_price > aggressive.min_price);

        assert!(conservative.min_activity_ratio > moderate.min_activity_ratio);
        assert!(moderate.min_activity_ratio > aggressive.min_activity_ratio);
    }

    #[test]
    fn test_generate_weekly_periods() {
        let periods = generate_weekly_periods();
        assert!(!periods.is_empty());
        assert!(periods.len() >= 15 && periods.len() <= 20);
    }

    #[test]
    fn test_generate_monthly_periods() {
        let periods = generate_monthly_periods();
        assert_eq!(periods.len(), 4);
        assert_eq!(periods[0].label, "Sep");
        assert_eq!(periods[1].label, "Oct");
        assert_eq!(periods[2].label, "Nov");
        assert_eq!(periods[3].label, "Dec");
    }

    #[test]
    fn test_calculate_momentum() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 1000),
        ];

        let mom = calculate_momentum(&bars, 3).unwrap();
        assert!((mom - 0.15).abs() < 0.01);
    }

    #[test]
    fn test_calculate_volume_breakout() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 105, 1000),
            OHLCV::new(20250102, 105, 115, 100, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 3000),
        ];

        let ratio = calculate_volume_breakout(&bars, 3).unwrap();
        assert!(ratio > 1.5 && ratio < 2.0);
    }

    #[test]
    fn test_entry_methods() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 99, 105, 94, 98, 1000),
            OHLCV::new(20250103, 95, 100, 90, 96, 1000),
            OHLCV::new(20250104, 96, 102, 94, 100, 1000),
        ];

        assert_eq!(get_entry_day(EntryMethod::Day1, &bars), 0);
        assert_eq!(get_entry_day(EntryMethod::GapDown, &bars), 2);
    }

    #[test]
    fn test_costs_calculation() {
        let notional = 10_000_000;

        let buy_cost = calculate_costs(notional, false);
        assert_eq!(buy_cost, 5_000);

        let sell_cost = calculate_costs(notional, true);
        assert_eq!(sell_cost, 20_000);
    }

    #[test]
    fn test_backtest_config_default() {
        let config = BacktestConfig::default();
        assert_eq!(config.filter_preset, FilterPreset::Moderate);
        assert_eq!(config.rotation, RotationPeriod::Monthly);
        assert_eq!(config.selection, SelectionMethod::Momentum);
        assert_eq!(config.entry, EntryMethod::Day1);
        assert_eq!(config.market, MarketFilter::All);
        assert_eq!(config.initial_capital, INITIAL_CAPITAL);
        assert_eq!(config.basket_size, BASKET_SIZE);
    }

    #[test]
    fn test_market_filter() {
        assert!(MarketFilter::All.matches("005930"));
        assert!(MarketFilter::All.matches("373220"));

        assert!(MarketFilter::KospiOnly.matches("005930"));
        assert!(!MarketFilter::KospiOnly.matches("373220"));

        assert!(!MarketFilter::KosdaqOnly.matches("005930"));
        assert!(MarketFilter::KosdaqOnly.matches("373220"));
    }

    #[test]
    fn test_enum_serialization() {
        let filter = FilterPreset::Conservative;
        let json = serde_json::to_string(&filter).unwrap();
        assert_eq!(json, "\"Conservative\"");

        let rotation = RotationPeriod::Monthly;
        let json = serde_json::to_string(&rotation).unwrap();
        assert_eq!(json, "\"Monthly\"");

        let selection = SelectionMethod::Momentum;
        let json = serde_json::to_string(&selection).unwrap();
        assert!(json.contains("\"type\":\"momentum\""));

        let entry = EntryMethod::Day1;
        let json = serde_json::to_string(&entry).unwrap();
        assert_eq!(json, "\"Day1\"");
    }

    #[test]
    fn test_selection_method_foreign_flow() {
        let params = ForeignFlowParams::default();
        let method = SelectionMethod::ForeignFlow(params.clone());
        assert_eq!(method.name(), "ForeignFlow");

        let json = serde_json::to_string(&method).unwrap();
        assert!(json.contains("\"type\":\"foreign_flow\""));
        assert!(json.contains("\"lookback_days\""));

        let deserialized: SelectionMethod = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, method);
    }

    #[test]
    fn test_selection_method_all_variants() {
        let all = SelectionMethod::all();
        assert_eq!(all.len(), 7);
        assert!(all.iter().any(|m| matches!(m, SelectionMethod::Momentum)));
        assert!(all
            .iter()
            .any(|m| matches!(m, SelectionMethod::VolumeBreakout)));
        assert!(all
            .iter()
            .any(|m| matches!(m, SelectionMethod::ForeignFlow(_))));
        assert!(all.iter().any(|m| matches!(m, SelectionMethod::Random)));
        assert!(all
            .iter()
            .any(|m| matches!(m, SelectionMethod::MeanReversion { .. })));
        assert!(all
            .iter()
            .any(|m| matches!(m, SelectionMethod::RelativeStrength { .. })));
        assert!(all
            .iter()
            .any(|m| matches!(m, SelectionMethod::LowVolatility { .. })));
    }

    #[test]
    fn test_selection_method_korean_names() {
        assert_eq!(SelectionMethod::Momentum.korean_name(), "모멘텀");
        assert_eq!(SelectionMethod::VolumeBreakout.korean_name(), "거래량 돌파");
        assert_eq!(
            SelectionMethod::ForeignFlow(ForeignFlowParams::default()).korean_name(),
            "외국인 수급"
        );
        assert_eq!(SelectionMethod::Random.korean_name(), "랜덤");
        assert_eq!(
            SelectionMethod::MeanReversion { lookback: 20 }.korean_name(),
            "평균회귀"
        );
        assert_eq!(
            SelectionMethod::RelativeStrength { lookback: 20 }.korean_name(),
            "상대강도"
        );
        assert_eq!(
            SelectionMethod::LowVolatility { lookback: 20 }.korean_name(),
            "저변동성"
        );
    }

    #[test]
    fn test_selection_method_relative_strength_name() {
        let method = SelectionMethod::RelativeStrength { lookback: 20 };
        assert_eq!(method.name(), "RelativeStrength");
    }

    #[test]
    fn test_relative_strength_serialization() {
        let method = SelectionMethod::RelativeStrength { lookback: 20 };
        let json = serde_json::to_string(&method).unwrap();
        assert!(json.contains("\"type\":\"relative_strength\""));

        let deserialized: SelectionMethod = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, method);
    }

    #[test]
    fn test_select_stock_with_signal_relative_strength() {
        let mut all_data = HashMap::new();

        let winner: Vec<OHLCV> = (0..25)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000 + i as i64 * 10, 1000))
            .collect();
        all_data.insert("WINNER".to_string(), winner);

        let neutral: Vec<OHLCV> = (0..25)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000 + i as i64 * 3, 1000))
            .collect();
        all_data.insert("NEUTRAL".to_string(), neutral);

        let loser: Vec<OHLCV> = (0..25)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000 - i as i64 * 3, 1000))
            .collect();
        all_data.insert("LOSER".to_string(), loser);

        let universe = vec![
            "WINNER".to_string(),
            "NEUTRAL".to_string(),
            "LOSER".to_string(),
        ];

        let selected = select_stock_with_signal(
            SelectionMethod::RelativeStrength { lookback: 20 },
            &universe,
            20250130,
            20,
            &all_data,
        );

        assert!(selected.is_some());
        let (symbol, score) = selected.unwrap();
        assert_eq!(symbol, "WINNER");
        assert!(score > 0.0);
    }

    #[test]
    fn test_select_by_foreign_flow_basic() {
        let candidates = vec![
            "005930".to_string(),
            "000660".to_string(),
            "035420".to_string(),
            "051910".to_string(),
        ];

        let mut flow_data = HashMap::new();
        flow_data.insert("005930".to_string(), 100.0);
        flow_data.insert("000660".to_string(), 80.0);
        flow_data.insert("035420".to_string(), 120.0);
        flow_data.insert("051910".to_string(), 60.0);

        let params = ForeignFlowParams {
            lookback_days: 10,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n: 2,
        };

        let selected = select_by_foreign_flow(&candidates, &flow_data, &params);

        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0], "035420");
        assert_eq!(selected[1], "005930");
    }

    #[test]
    fn test_select_by_foreign_flow_with_scores() {
        let candidates = vec!["A".to_string(), "B".to_string(), "C".to_string()];

        let mut flow_data = HashMap::new();
        flow_data.insert("A".to_string(), 50.0);
        flow_data.insert("B".to_string(), 75.0);
        flow_data.insert("C".to_string(), 25.0);

        let params = ForeignFlowParams {
            lookback_days: 5,
            metric: ForeignFlowMetric::NetBuyVolume,
            top_n: 2,
        };

        let selected = select_by_foreign_flow_with_scores(&candidates, &flow_data, &params);

        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].0, "B");
        assert!((selected[0].1 - 75.0).abs() < 0.001);
        assert_eq!(selected[1].0, "A");
        assert!((selected[1].1 - 50.0).abs() < 0.001);
    }

    #[test]
    fn test_select_by_foreign_flow_empty_candidates() {
        let candidates: Vec<String> = vec![];
        let flow_data = HashMap::new();
        let params = ForeignFlowParams::default();

        let selected = select_by_foreign_flow(&candidates, &flow_data, &params);
        assert!(selected.is_empty());
    }

    #[test]
    fn test_select_by_foreign_flow_missing_data() {
        let candidates = vec!["A".to_string(), "B".to_string(), "C".to_string()];

        let mut flow_data = HashMap::new();
        flow_data.insert("A".to_string(), 50.0);

        let params = ForeignFlowParams {
            lookback_days: 10,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n: 5,
        };

        let selected = select_by_foreign_flow(&candidates, &flow_data, &params);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0], "A");
    }

    #[test]
    fn test_select_by_foreign_flow_top_n_exceeds_available() {
        let candidates = vec!["A".to_string(), "B".to_string()];

        let mut flow_data = HashMap::new();
        flow_data.insert("A".to_string(), 50.0);
        flow_data.insert("B".to_string(), 75.0);

        let params = ForeignFlowParams {
            lookback_days: 10,
            metric: ForeignFlowMetric::NetBuyValue,
            top_n: 10,
        };

        let selected = select_by_foreign_flow(&candidates, &flow_data, &params);
        assert_eq!(selected.len(), 2);
    }

    #[test]
    #[should_panic(expected = "ForeignFlow selection requires external flow data")]
    fn test_select_stock_with_signal_foreign_flow_panics() {
        let method = SelectionMethod::ForeignFlow(ForeignFlowParams::default());
        let universe = vec!["005930".to_string()];
        let all_data = HashMap::new();

        let _ = select_stock_with_signal(method, &universe, 20250101, 20, &all_data);
    }

    #[test]
    #[should_panic(expected = "ForeignFlow selection requires external flow data")]
    fn test_select_top_k_stocks_foreign_flow_panics() {
        let method = SelectionMethod::ForeignFlow(ForeignFlowParams::default());
        let universe = vec!["005930".to_string()];
        let all_data = HashMap::new();

        let _ = select_top_k_stocks(method, &universe, 20250101, 20, &all_data, 5);
    }

    #[test]
    fn test_selection_method_low_volatility_name() {
        let method = SelectionMethod::LowVolatility { lookback: 20 };
        assert_eq!(method.name(), "LowVolatility");
    }

    #[test]
    fn test_low_volatility_serialization() {
        let method = SelectionMethod::LowVolatility { lookback: 20 };
        let json = serde_json::to_string(&method).unwrap();
        assert!(json.contains("\"type\":\"low_volatility\""));

        let deserialized: SelectionMethod = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, method);
    }

    #[test]
    fn test_select_stock_with_signal_low_volatility() {
        let mut all_data = HashMap::new();

        let stable_bars: Vec<OHLCV> = (0..25)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000 + (i % 3) as i64, 1000))
            .collect();
        all_data.insert("STABLE".to_string(), stable_bars);

        let volatile_bars: Vec<OHLCV> = (0..25)
            .map(|i| {
                let swing = if i % 2 == 0 { 100 } else { -100 };
                OHLCV::new(20250101 + i, 1000, 1150, 850, (1000 + swing) as i64, 1000)
            })
            .collect();
        all_data.insert("VOLATILE".to_string(), volatile_bars);

        let universe = vec!["STABLE".to_string(), "VOLATILE".to_string()];

        let result = select_stock_with_signal(
            SelectionMethod::LowVolatility { lookback: 20 },
            &universe,
            20250130,
            20,
            &all_data,
        );

        assert!(result.is_some());
        let (symbol, _score) = result.unwrap();
        assert_eq!(symbol, "STABLE");
    }

    #[test]
    fn test_select_top_k_stocks_low_volatility() {
        let mut all_data = HashMap::new();

        let stable_bars: Vec<OHLCV> = (0..25)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000 + (i % 2) as i64, 1000))
            .collect();
        all_data.insert("A".to_string(), stable_bars);

        let medium_bars: Vec<OHLCV> = (0..25)
            .map(|i| {
                let swing = if i % 2 == 0 { 30 } else { -30 };
                OHLCV::new(20250101 + i, 1000, 1050, 950, (1000 + swing) as i64, 1000)
            })
            .collect();
        all_data.insert("B".to_string(), medium_bars);

        let volatile_bars: Vec<OHLCV> = (0..25)
            .map(|i| {
                let swing = if i % 2 == 0 { 100 } else { -100 };
                OHLCV::new(20250101 + i, 1000, 1150, 850, (1000 + swing) as i64, 1000)
            })
            .collect();
        all_data.insert("C".to_string(), volatile_bars);

        let universe = vec!["A".to_string(), "B".to_string(), "C".to_string()];

        let result = select_top_k_stocks(
            SelectionMethod::LowVolatility { lookback: 20 },
            &universe,
            20250130,
            20,
            &all_data,
            2,
        );

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].0, "A");
        assert_eq!(result[1].0, "B");
    }

    #[test]
    fn test_select_top_k_stocks_low_volatility_insufficient_data() {
        let mut all_data = HashMap::new();

        let short_bars: Vec<OHLCV> = (0..5)
            .map(|i| OHLCV::new(20250101 + i, 1000, 1010, 990, 1000, 1000))
            .collect();
        all_data.insert("SHORT".to_string(), short_bars);

        let universe = vec!["SHORT".to_string()];

        let result = select_top_k_stocks(
            SelectionMethod::LowVolatility { lookback: 20 },
            &universe,
            20250130,
            20,
            &all_data,
            1,
        );

        assert!(result.is_empty());
    }

    #[test]
    fn test_calculate_listing_months_basic() {
        assert_eq!(calculate_listing_months(20230101, 20250101), 24);
        assert_eq!(calculate_listing_months(20240601, 20250101), 7);
        assert_eq!(calculate_listing_months(20241201, 20250101), 1);
    }

    #[test]
    fn test_calculate_listing_months_same_month() {
        assert_eq!(calculate_listing_months(20250101, 20250115), 0);
        assert_eq!(calculate_listing_months(20250101, 20250101), 0);
    }

    #[test]
    fn test_calculate_listing_months_future_date() {
        assert_eq!(calculate_listing_months(20250601, 20250101), 0);
    }

    #[test]
    fn test_stock_filter_new_fields() {
        let filter = StockFilter::conservative();
        assert!(filter.market_cap_top_n.is_none());
        assert!(filter.min_listing_months.is_none());

        let filter = StockFilter::moderate()
            .with_market_cap_top_n(500)
            .with_min_listing_months(12);
        assert_eq!(filter.market_cap_top_n, Some(500));
        assert_eq!(filter.min_listing_months, Some(12));
    }

    #[test]
    fn test_filter_universe_extended_min_listing_months() {
        let mut all_data = HashMap::new();

        let old_stock: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20230101 + i, 10000, 10100, 9900, 10000, 200_000))
            .collect();
        all_data.insert("OLD".to_string(), old_stock);

        let new_stock: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20241201 + i, 10000, 10100, 9900, 10000, 200_000))
            .collect();
        all_data.insert("NEW".to_string(), new_stock);

        let universe = vec!["OLD".to_string(), "NEW".to_string()];

        let filter = StockFilter::aggressive().with_min_listing_months(12);

        let result = filter_universe_extended(&universe, &filter, 20250201, &all_data, None);

        assert_eq!(result.len(), 1);
        assert!(result.contains(&"OLD".to_string()));
        assert!(!result.contains(&"NEW".to_string()));
    }

    #[test]
    fn test_filter_universe_extended_no_filters() {
        let mut all_data = HashMap::new();

        let bars: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20240101 + i, 10000, 10100, 9900, 10000, 200_000))
            .collect();
        all_data.insert("A".to_string(), bars.clone());
        all_data.insert("B".to_string(), bars);

        let universe = vec!["A".to_string(), "B".to_string()];

        let filter = StockFilter::aggressive();

        let result = filter_universe_extended(&universe, &filter, 20250101, &all_data, None);

        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_filter_universe_extended_combined_filters() {
        let mut all_data = HashMap::new();

        let old_high_vol: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20230101 + i, 10000, 10100, 9900, 10000, 500_000))
            .collect();
        all_data.insert("OLD_HIGH".to_string(), old_high_vol);

        let new_high_vol: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20241201 + i, 10000, 10100, 9900, 10000, 500_000))
            .collect();
        all_data.insert("NEW_HIGH".to_string(), new_high_vol);

        let old_low_vol: Vec<OHLCV> = (0..30)
            .map(|i| OHLCV::new(20230101 + i, 10000, 10100, 9900, 10000, 1_000))
            .collect();
        all_data.insert("OLD_LOW".to_string(), old_low_vol);

        let universe = vec![
            "OLD_HIGH".to_string(),
            "NEW_HIGH".to_string(),
            "OLD_LOW".to_string(),
        ];

        let filter = StockFilter::aggressive().with_min_listing_months(12);

        let result = filter_universe_extended(&universe, &filter, 20250201, &all_data, None);

        assert!(result.contains(&"OLD_HIGH".to_string()));
        assert!(!result.contains(&"NEW_HIGH".to_string()));
    }
}
