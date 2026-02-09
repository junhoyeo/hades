//! Backtest configuration types.
//!
//! This module provides configuration types for the KRX backtesting engine.
//! The key type is [`BacktestFidelity`] which controls the level of simulation
//! detail used during backtesting.
//!
//! # Tiered Fidelity Model
//!
//! To avoid over-engineering (e.g., full VI state machine for daily-bar backtests),
//! the engine supports tiered fidelity levels:
//!
//! | Fidelity | VI Handling | Partial Fills | Session Phases |
//! |----------|-------------|---------------|----------------|
//! | `DailyBars` | Slippage proxy (no state machine) | Volume participation only | Ignored |
//! | `Intraday` | Full VI halt + auction simulation | Full order book modeling | Phase-aware |
//!
//! The default fidelity level is `DailyBars` since most backtests use daily OHLCV data.

/// Backtest simulation fidelity level.
///
/// Controls the level of detail in the backtesting simulation. Higher fidelity
/// provides more realistic simulation but requires more data and computational resources.
///
/// # Variants
///
/// - **DailyBars** (default): Suitable for daily OHLCV data backtests
///   - VI (Volatility Interruption) is modeled as additional slippage
///   - No session phase awareness (opening/closing auction ignored)
///   - Partial fills based only on volume participation
///
/// - **Intraday**: Full-fidelity simulation for intraday data
///   - Full VI state machine with halt and auction simulation
///   - Session phase-aware order execution
///   - Complete order book modeling for partial fills
///
/// # Examples
///
/// ```
/// use krx_backtest_core::config::BacktestFidelity;
///
/// // Default is DailyBars
/// let fidelity = BacktestFidelity::default();
/// assert_eq!(fidelity, BacktestFidelity::DailyBars);
///
/// // DailyBars doesn't simulate VI halts
/// assert!(!fidelity.simulate_vi_halts());
/// assert!(!fidelity.enforce_session_phases());
///
/// // Intraday has full simulation
/// let intraday = BacktestFidelity::Intraday;
/// assert!(intraday.simulate_vi_halts());
/// assert!(intraday.enforce_session_phases());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BacktestFidelity {
    /// Daily bar simulation - VI as slippage, no session phases.
    ///
    /// This is the default fidelity level, optimized for backtests using
    /// daily OHLCV data. Features:
    ///
    /// - **VI handling**: Modeled as additional slippage rather than actual halts
    /// - **Session phases**: Ignored (all orders treated as market-hour orders)
    /// - **Partial fills**: Based on volume participation only
    /// - **Performance**: Fastest simulation mode
    ///
    /// Use this when:
    /// - Working with daily bar data
    /// - Performance is a priority
    /// - Exact intraday execution timing is not critical
    #[default]
    DailyBars,

    /// Intraday simulation - full VI state machine, session-aware.
    ///
    /// High-fidelity simulation mode for intraday data. Features:
    ///
    /// - **VI handling**: Full state machine with halt periods and auction resumption
    /// - **Session phases**: Orders respect trading phase rules (auction vs continuous)
    /// - **Partial fills**: Full order book modeling
    /// - **Performance**: Slower but more accurate
    ///
    /// Use this when:
    /// - Working with tick-level or minute-level data
    /// - Accurate intraday execution simulation is required
    /// - Testing strategies sensitive to VI events
    Intraday,
}

impl BacktestFidelity {
    /// Creates a new BacktestFidelity with the default value (DailyBars).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the name of this fidelity level as a string.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert_eq!(BacktestFidelity::DailyBars.name(), "daily_bars");
    /// assert_eq!(BacktestFidelity::Intraday.name(), "intraday");
    /// ```
    pub fn name(&self) -> &'static str {
        match self {
            BacktestFidelity::DailyBars => "daily_bars",
            BacktestFidelity::Intraday => "intraday",
        }
    }

    /// Returns the Korean name for this fidelity level.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert_eq!(BacktestFidelity::DailyBars.korean_name(), "일봉 시뮬레이션");
    /// assert_eq!(BacktestFidelity::Intraday.korean_name(), "장중 시뮬레이션");
    /// ```
    pub fn korean_name(&self) -> &'static str {
        match self {
            BacktestFidelity::DailyBars => "일봉 시뮬레이션",
            BacktestFidelity::Intraday => "장중 시뮬레이션",
        }
    }

    /// Whether to simulate VI (Volatility Interruption) halts as actual state transitions.
    ///
    /// - `DailyBars`: Returns `false` - VI is modeled as slippage
    /// - `Intraday`: Returns `true` - VI triggers halt periods and auction resumption
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert!(!BacktestFidelity::DailyBars.simulate_vi_halts());
    /// assert!(BacktestFidelity::Intraday.simulate_vi_halts());
    /// ```
    #[inline]
    pub fn simulate_vi_halts(&self) -> bool {
        matches!(self, Self::Intraday)
    }

    /// Whether to enforce session phase order restrictions.
    ///
    /// When `true`, orders are validated against the current trading phase
    /// (e.g., market orders rejected during auction phases).
    ///
    /// - `DailyBars`: Returns `false` - all orders treated as market-hour orders
    /// - `Intraday`: Returns `true` - orders must be valid for current phase
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert!(!BacktestFidelity::DailyBars.enforce_session_phases());
    /// assert!(BacktestFidelity::Intraday.enforce_session_phases());
    /// ```
    #[inline]
    pub fn enforce_session_phases(&self) -> bool {
        matches!(self, Self::Intraday)
    }

    /// Whether this fidelity level is the daily bars mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert!(BacktestFidelity::DailyBars.is_daily_bars());
    /// assert!(!BacktestFidelity::Intraday.is_daily_bars());
    /// ```
    #[inline]
    pub fn is_daily_bars(&self) -> bool {
        matches!(self, Self::DailyBars)
    }

    /// Whether this fidelity level is the intraday mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::BacktestFidelity;
    ///
    /// assert!(!BacktestFidelity::DailyBars.is_intraday());
    /// assert!(BacktestFidelity::Intraday.is_intraday());
    /// ```
    #[inline]
    pub fn is_intraday(&self) -> bool {
        matches!(self, Self::Intraday)
    }
}

impl std::fmt::Display for BacktestFidelity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Earliest supported start date for multi-year backtests (YYYYMMDD).
pub const MIN_MULTI_YEAR_START_DATE: i32 = 20200101;

/// Validated and normalized date range for multi-year backtests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedDateRange {
    /// Requested range start from user input.
    pub requested_start_date: i32,
    /// Requested range end from user input.
    pub requested_end_date: i32,
    /// Effective range start adjusted to available data.
    pub effective_start_date: i32,
    /// Effective range end adjusted to available data.
    pub effective_end_date: i32,
    /// Optional non-fatal note when boundaries were adjusted.
    pub note: Option<String>,
}

/// Validate requested date range for multi-year backtests.
///
/// Rules:
/// - Dates must be valid YYYYMMDD calendar dates.
/// - `start_date` must be >= 20200101.
/// - `start_date` must be <= `end_date`.
pub fn validate_multi_year_date_range(start_date: i32, end_date: i32) -> Result<(), String> {
    if !is_valid_yyyymmdd(start_date) {
        return Err(format!("start_date is invalid: {}", start_date));
    }
    if !is_valid_yyyymmdd(end_date) {
        return Err(format!("end_date is invalid: {}", end_date));
    }
    if start_date < MIN_MULTI_YEAR_START_DATE {
        return Err(format!(
            "start_date must be >= {} for multi-year backtests, got {}",
            MIN_MULTI_YEAR_START_DATE, start_date
        ));
    }
    if start_date > end_date {
        return Err(format!(
            "start_date must be <= end_date, got start_date={} end_date={}",
            start_date, end_date
        ));
    }
    Ok(())
}

/// Validate and normalize a requested range against available data dates.
///
/// This handles data gaps gracefully by snapping the requested boundaries to the
/// nearest available dates inside the requested range.
pub fn normalize_date_range_to_available(
    start_date: i32,
    end_date: i32,
    available_dates: &[i32],
) -> Result<ValidatedDateRange, String> {
    validate_multi_year_date_range(start_date, end_date)?;

    if available_dates.is_empty() {
        return Err("no available data dates".to_string());
    }

    let mut sorted = available_dates.to_vec();
    sorted.sort_unstable();

    let effective_start = sorted.iter().find(|&&d| d >= start_date).copied();
    let effective_end = sorted.iter().rev().find(|&&d| d <= end_date).copied();

    let (effective_start_date, effective_end_date) = match (effective_start, effective_end) {
        (Some(s), Some(e)) if s <= e => (s, e),
        _ => {
            return Err(format!(
                "no available dates within requested range {}..{}",
                start_date, end_date
            ));
        }
    };

    let note = if effective_start_date != start_date || effective_end_date != end_date {
        Some(format!(
            "Adjusted date range from {}..{} to {}..{} due to data gaps",
            start_date, end_date, effective_start_date, effective_end_date
        ))
    } else {
        None
    };

    Ok(ValidatedDateRange {
        requested_start_date: start_date,
        requested_end_date: end_date,
        effective_start_date,
        effective_end_date,
        note,
    })
}

#[inline]
fn is_valid_yyyymmdd(date: i32) -> bool {
    let year = date / 10000;
    let month = (date / 100) % 100;
    let day = date % 100;
    chrono::NaiveDate::from_ymd_opt(year, month as u32, day as u32).is_some()
}

/// Configuration for vectorized backtesting of single-asset strategies.
///
/// This struct holds all the parameters needed to run a vectorized backtest,
/// including initial capital, transaction costs, and simulation fidelity level.
///
/// # Korean Market Defaults
///
/// - **Annualization days**: 252 (Korean market trading days per year)
/// - **Commission**: 5 basis points (0.05%) per trade
/// - **Slippage**: 5 basis points (0.05%) market impact estimate
///
/// # Examples
///
/// ```
/// use krx_backtest_core::config::{VectorizedBacktestConfig, BacktestFidelity};
///
/// // Create config with 10M KRW initial cash
/// let config = VectorizedBacktestConfig::new(10_000_000.0);
/// assert_eq!(config.initial_cash, 10_000_000.0);
/// assert_eq!(config.commission_bps, 5.0);  // default 5bps
/// assert_eq!(config.slippage_bps, 5.0);    // default 5bps
/// assert_eq!(config.annualization_days, 252);
/// assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
///
/// // Create with defaults
/// let default_config = VectorizedBacktestConfig::default();
/// assert_eq!(default_config.initial_cash, 1_000_000.0);  // 1M KRW default
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct VectorizedBacktestConfig {
    /// Initial cash in KRW.
    ///
    /// This is the starting capital for the backtest. All trades and fees
    /// will be deducted from this amount.
    pub initial_cash: f64,

    /// Commission per trade in basis points (0.01%).
    ///
    /// - 1 bps = 0.01%
    /// - 5 bps = 0.05% (typical discount broker)
    /// - 10 bps = 0.10% (traditional broker)
    ///
    /// Applied symmetrically to both buy and sell orders.
    pub commission_bps: f64,

    /// Slippage estimate in basis points (0.01%).
    ///
    /// Models the market impact and execution price deviation from the signal price.
    /// This is an approximation that adds cost to each trade.
    ///
    /// - 5 bps = typical for liquid large-cap stocks
    /// - 10-20 bps = small/mid-cap or illiquid stocks
    pub slippage_bps: f64,

    /// Number of trading days per year for annualization.
    ///
    /// Used to annualize returns and volatility metrics:
    /// - Korean market: 252 trading days (default)
    /// - US market: 252 trading days
    /// - Crypto (24/7): 365 days
    pub annualization_days: u32,

    /// Simulation fidelity level.
    ///
    /// Controls how detailed the backtesting simulation is:
    /// - `DailyBars`: Fast, suitable for daily OHLCV data (default)
    /// - `Intraday`: Full VI simulation, session-aware execution
    pub fidelity: BacktestFidelity,
}

impl VectorizedBacktestConfig {
    /// Creates a new VectorizedBacktestConfig with the specified initial cash.
    ///
    /// Other parameters are set to sensible defaults:
    /// - commission_bps: 5.0 (0.05%)
    /// - slippage_bps: 5.0 (0.05%)
    /// - annualization_days: 252 (Korean market)
    /// - fidelity: DailyBars
    ///
    /// # Arguments
    ///
    /// * `initial_cash` - Starting capital in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(100_000_000.0);
    /// assert_eq!(config.initial_cash, 100_000_000.0);
    /// ```
    pub fn new(initial_cash: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            annualization_days: 252,
            fidelity: BacktestFidelity::default(),
        }
    }

    /// Gets the current fidelity level.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{VectorizedBacktestConfig, BacktestFidelity};
    ///
    /// let config = VectorizedBacktestConfig::default();
    /// assert_eq!(config.get_fidelity(), BacktestFidelity::DailyBars);
    /// ```
    pub fn get_fidelity(&self) -> BacktestFidelity {
        self.fidelity
    }

    /// Sets the fidelity level.
    ///
    /// # Arguments
    ///
    /// * `fidelity` - The new fidelity level to use
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{VectorizedBacktestConfig, BacktestFidelity};
    ///
    /// let mut config = VectorizedBacktestConfig::default();
    /// config.set_fidelity(BacktestFidelity::Intraday);
    /// assert_eq!(config.fidelity, BacktestFidelity::Intraday);
    /// ```
    pub fn set_fidelity(&mut self, fidelity: BacktestFidelity) {
        self.fidelity = fidelity;
    }

    /// Creates a config optimized for backtesting with daily bar data.
    ///
    /// This is equivalent to `new()` but explicitly indicates the intent
    /// to use daily OHLCV data for backtesting.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{VectorizedBacktestConfig, BacktestFidelity};
    ///
    /// let config = VectorizedBacktestConfig::for_daily_bars(50_000_000.0);
    /// assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    /// ```
    pub fn for_daily_bars(initial_cash: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            annualization_days: 252,
            fidelity: BacktestFidelity::DailyBars,
        }
    }

    /// Creates a config optimized for high-fidelity intraday backtesting.
    ///
    /// This enables full VI (Volatility Interruption) simulation and
    /// session-aware order execution.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{VectorizedBacktestConfig, BacktestFidelity};
    ///
    /// let config = VectorizedBacktestConfig::for_intraday(50_000_000.0);
    /// assert_eq!(config.fidelity, BacktestFidelity::Intraday);
    /// assert!(config.fidelity.simulate_vi_halts());
    /// ```
    pub fn for_intraday(initial_cash: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            annualization_days: 252,
            fidelity: BacktestFidelity::Intraday,
        }
    }

    /// Returns the commission rate as a decimal (0.0005 for 5 bps).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(1_000_000.0);
    /// assert!((config.commission_rate() - 0.0005).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn commission_rate(&self) -> f64 {
        self.commission_bps / 10_000.0
    }

    /// Returns the slippage rate as a decimal (0.0005 for 5 bps).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(1_000_000.0);
    /// assert!((config.slippage_rate() - 0.0005).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn slippage_rate(&self) -> f64 {
        self.slippage_bps / 10_000.0
    }

    /// Returns the total transaction cost rate per trade (commission + slippage).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(1_000_000.0);
    /// assert!((config.total_cost_rate() - 0.001).abs() < 1e-10);  // 10 bps total
    /// ```
    #[inline]
    pub fn total_cost_rate(&self) -> f64 {
        self.commission_rate() + self.slippage_rate()
    }

    /// Validates the configuration and returns a list of validation errors.
    ///
    /// Checks:
    /// - initial_cash must be positive
    /// - commission_bps must be non-negative
    /// - slippage_bps must be non-negative
    /// - annualization_days must be positive
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(1_000_000.0);
    /// assert!(config.validate().is_empty());
    ///
    /// let mut invalid = config;
    /// invalid.initial_cash = -100.0;
    /// assert!(!invalid.validate().is_empty());
    /// ```
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        if self.initial_cash <= 0.0 {
            errors.push(format!(
                "initial_cash must be positive, got {}",
                self.initial_cash
            ));
        }

        if self.commission_bps < 0.0 {
            errors.push(format!(
                "commission_bps must be non-negative, got {}",
                self.commission_bps
            ));
        }

        if self.slippage_bps < 0.0 {
            errors.push(format!(
                "slippage_bps must be non-negative, got {}",
                self.slippage_bps
            ));
        }

        if self.annualization_days == 0 {
            errors.push("annualization_days must be positive".to_string());
        }

        errors
    }

    /// Returns true if the configuration is valid.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::VectorizedBacktestConfig;
    ///
    /// let config = VectorizedBacktestConfig::new(1_000_000.0);
    /// assert!(config.is_valid());
    /// ```
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.validate().is_empty()
    }
}

impl Default for VectorizedBacktestConfig {
    /// Creates a default configuration suitable for Korean stock backtesting.
    ///
    /// Default values:
    /// - initial_cash: 1,000,000 KRW (1M won)
    /// - commission_bps: 5.0 (0.05%)
    /// - slippage_bps: 5.0 (0.05%)
    /// - annualization_days: 252 (Korean market trading days)
    /// - fidelity: DailyBars
    fn default() -> Self {
        Self {
            initial_cash: 1_000_000.0,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            annualization_days: 252,
            fidelity: BacktestFidelity::default(),
        }
    }
}

impl std::fmt::Display for VectorizedBacktestConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "VectorizedBacktestConfig {{ cash: {:.0}원, costs: {:.1}+{:.1}bps, {}/year, {} }}",
            self.initial_cash,
            self.commission_bps,
            self.slippage_bps,
            self.annualization_days,
            self.fidelity.name()
        )
    }
}

/// Configuration for cross-sectional (multi-asset) backtesting.
///
/// This struct holds all the parameters needed to run a cross-sectional backtest,
/// where you trade multiple stocks simultaneously based on ranking/scoring criteria.
/// Unlike vectorized backtesting (single asset), cross-sectional strategies select
/// top/bottom N stocks from a universe based on some factor (momentum, value, etc.).
///
/// # Korean Market Features
///
/// - **Price Limits (가격제한폭)**: KRX enforces ±30% daily price limits. When
///   `enforce_price_limits` is true, orders outside limits are rejected.
/// - **Tick Sizes (호가단위)**: KRX has tiered tick sizes. When `enforce_tick_sizes`
///   is true, order prices must be tick-aligned.
/// - **Annualization**: Uses 252 trading days per year (Korean market standard)
///
/// # Spot Trading Only (현물 거래)
///
/// This framework only supports spot trading:
/// - 매수 (Buy): Open long positions with cash
/// - 매도 (Sell): Close positions you own
/// - NOT supported: 공매도 (short selling), 신용거래 (margin trading)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::config::{CrossSectionalConfig, BacktestFidelity};
///
/// // Create config for momentum strategy with 10% position size
/// let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
/// assert_eq!(config.initial_cash, 100_000_000.0);
/// assert_eq!(config.position_size_pct, 0.10);  // 10% per position
/// assert!(config.enforce_price_limits);        // Default: enforce KRX limits
/// assert!(config.enforce_tick_sizes);          // Default: enforce tick alignment
///
/// // Create with custom settings
/// let mut config = CrossSectionalConfig::default();
/// config.position_size_pct = 0.05;  // 5% per position = 20 stocks max
/// config.enforce_price_limits = false;  // For backtesting without limit checks
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct CrossSectionalConfig {
    /// Initial cash in KRW.
    ///
    /// This is the starting capital for the backtest. All trades and fees
    /// will be deducted from this amount.
    pub initial_cash: f64,

    /// Commission per trade in basis points (0.01%).
    ///
    /// - 1 bps = 0.01%
    /// - 5 bps = 0.05% (typical discount broker)
    /// - 10 bps = 0.10% (traditional broker)
    ///
    /// Applied symmetrically to both buy and sell orders.
    /// Note: Korean transaction tax (거래세) is applied separately on sells only.
    pub commission_bps: f64,

    /// Slippage estimate in basis points (0.01%).
    ///
    /// Models the market impact and execution price deviation from the signal price.
    /// This is an approximation that adds cost to each trade.
    ///
    /// - 5 bps = typical for liquid large-cap stocks
    /// - 10-20 bps = small/mid-cap or illiquid stocks
    pub slippage_bps: f64,

    /// Target position size as a fraction of portfolio (0.0 to 1.0).
    ///
    /// This determines how much capital is allocated to each position.
    /// For example:
    /// - 0.10 (10%) = maximum 10 equal-weighted positions
    /// - 0.05 (5%) = maximum 20 equal-weighted positions
    /// - 0.02 (2%) = maximum 50 equal-weighted positions
    ///
    /// Note: Actual position sizes may be smaller due to:
    /// - Insufficient cash
    /// - Tick size rounding
    /// - Price limit constraints
    pub position_size_pct: f64,

    /// Number of trading days per year for annualization.
    ///
    /// Used to annualize returns and volatility metrics:
    /// - Korean market: 252 trading days (default)
    /// - US market: 252 trading days
    /// - Crypto (24/7): 365 days
    pub annualization_days: u32,

    /// Whether to enforce KRX daily price limits (가격제한폭).
    ///
    /// When `true`:
    /// - Orders above upper limit (상한가) are rejected
    /// - Orders below lower limit (하한가) are rejected
    /// - Since 2015-06-15, limits are ±30% from previous close
    /// - Before 2015-06-15, limits were ±15%
    ///
    /// Set to `false` for simplified backtesting without limit checks.
    pub enforce_price_limits: bool,

    /// Whether to enforce KRX tick size rules (호가단위).
    ///
    /// When `true`:
    /// - Order prices must be aligned to valid tick sizes
    /// - Tick sizes vary by price range (e.g., 1원 under 1000원, 5원 under 5000원, etc.)
    /// - Non-aligned prices are snapped to the nearest tick
    ///
    /// Set to `false` for simplified backtesting without tick alignment.
    pub enforce_tick_sizes: bool,

    /// Simulation fidelity level.
    ///
    /// Controls how detailed the backtesting simulation is:
    /// - `DailyBars`: Fast, suitable for daily OHLCV data (default)
    /// - `Intraday`: Full VI simulation, session-aware execution
    pub fidelity: BacktestFidelity,
}

impl CrossSectionalConfig {
    /// Creates a new CrossSectionalConfig with the specified initial cash and position size.
    ///
    /// Other parameters are set to sensible defaults:
    /// - commission_bps: 5.0 (0.05%)
    /// - slippage_bps: 5.0 (0.05%)
    /// - annualization_days: 252 (Korean market)
    /// - enforce_price_limits: true
    /// - enforce_tick_sizes: true
    /// - fidelity: DailyBars
    ///
    /// # Arguments
    ///
    /// * `initial_cash` - Starting capital in KRW
    /// * `position_size_pct` - Target position size as fraction (e.g., 0.10 for 10%)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::CrossSectionalConfig;
    ///
    /// let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
    /// assert_eq!(config.initial_cash, 100_000_000.0);
    /// assert_eq!(config.position_size_pct, 0.10);
    /// ```
    pub fn new(initial_cash: f64, position_size_pct: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            position_size_pct,
            annualization_days: 252,
            enforce_price_limits: true,
            enforce_tick_sizes: true,
            fidelity: BacktestFidelity::default(),
        }
    }

    /// Gets the current fidelity level.
    pub fn get_fidelity(&self) -> BacktestFidelity {
        self.fidelity
    }

    /// Sets the fidelity level.
    pub fn set_fidelity(&mut self, fidelity: BacktestFidelity) {
        self.fidelity = fidelity;
    }

    /// Creates a config optimized for backtesting with daily bar data.
    ///
    /// Sets fidelity to DailyBars for fast simulation.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{CrossSectionalConfig, BacktestFidelity};
    ///
    /// let config = CrossSectionalConfig::for_daily_bars(50_000_000.0, 0.05);
    /// assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    /// assert_eq!(config.position_size_pct, 0.05);
    /// ```
    pub fn for_daily_bars(initial_cash: f64, position_size_pct: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            position_size_pct,
            annualization_days: 252,
            enforce_price_limits: true,
            enforce_tick_sizes: true,
            fidelity: BacktestFidelity::DailyBars,
        }
    }

    /// Creates a config optimized for high-fidelity intraday backtesting.
    ///
    /// Enables full VI (Volatility Interruption) simulation and
    /// session-aware order execution.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::{CrossSectionalConfig, BacktestFidelity};
    ///
    /// let config = CrossSectionalConfig::for_intraday(50_000_000.0, 0.05);
    /// assert_eq!(config.fidelity, BacktestFidelity::Intraday);
    /// assert!(config.fidelity.simulate_vi_halts());
    /// ```
    pub fn for_intraday(initial_cash: f64, position_size_pct: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            position_size_pct,
            annualization_days: 252,
            enforce_price_limits: true,
            enforce_tick_sizes: true,
            fidelity: BacktestFidelity::Intraday,
        }
    }

    /// Creates a config with relaxed validation for quick backtesting.
    ///
    /// Disables price limit and tick size enforcement for faster
    /// iteration during strategy development.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::CrossSectionalConfig;
    ///
    /// let config = CrossSectionalConfig::for_quick_backtest(50_000_000.0, 0.10);
    /// assert!(!config.enforce_price_limits);
    /// assert!(!config.enforce_tick_sizes);
    /// ```
    pub fn for_quick_backtest(initial_cash: f64, position_size_pct: f64) -> Self {
        Self {
            initial_cash,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            position_size_pct,
            annualization_days: 252,
            enforce_price_limits: false,
            enforce_tick_sizes: false,
            fidelity: BacktestFidelity::DailyBars,
        }
    }

    /// Returns the commission rate as a decimal (0.0005 for 5 bps).
    #[inline]
    pub fn commission_rate(&self) -> f64 {
        self.commission_bps / 10_000.0
    }

    /// Returns the slippage rate as a decimal (0.0005 for 5 bps).
    #[inline]
    pub fn slippage_rate(&self) -> f64 {
        self.slippage_bps / 10_000.0
    }

    /// Returns the total transaction cost rate per trade (commission + slippage).
    #[inline]
    pub fn total_cost_rate(&self) -> f64 {
        self.commission_rate() + self.slippage_rate()
    }

    /// Returns the maximum number of positions at the target position size.
    ///
    /// This is calculated as `1.0 / position_size_pct`, rounded down.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::CrossSectionalConfig;
    ///
    /// let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
    /// assert_eq!(config.max_positions(), 10);  // 1.0 / 0.10 = 10
    ///
    /// let config = CrossSectionalConfig::new(100_000_000.0, 0.05);
    /// assert_eq!(config.max_positions(), 20);  // 1.0 / 0.05 = 20
    /// ```
    #[inline]
    pub fn max_positions(&self) -> u32 {
        if self.position_size_pct <= 0.0 {
            return 0;
        }
        (1.0 / self.position_size_pct).floor() as u32
    }

    /// Calculates the target position value in KRW for current portfolio value.
    ///
    /// # Arguments
    ///
    /// * `portfolio_value` - Current total portfolio value in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::CrossSectionalConfig;
    ///
    /// let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
    /// let target = config.target_position_value(100_000_000.0);
    /// assert!((target - 10_000_000.0).abs() < 0.01);  // 10% of 100M = 10M
    /// ```
    #[inline]
    pub fn target_position_value(&self, portfolio_value: f64) -> f64 {
        portfolio_value * self.position_size_pct
    }

    /// Validates the configuration and returns a list of validation errors.
    ///
    /// Checks:
    /// - initial_cash must be positive
    /// - commission_bps must be non-negative
    /// - slippage_bps must be non-negative
    /// - position_size_pct must be between 0 and 1 (exclusive)
    /// - annualization_days must be positive
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::config::CrossSectionalConfig;
    ///
    /// let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
    /// assert!(config.validate().is_empty());
    ///
    /// let mut invalid = config;
    /// invalid.position_size_pct = 1.5;  // Invalid: > 1.0
    /// assert!(!invalid.validate().is_empty());
    /// ```
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        if self.initial_cash <= 0.0 {
            errors.push(format!(
                "initial_cash must be positive, got {}",
                self.initial_cash
            ));
        }

        if self.commission_bps < 0.0 {
            errors.push(format!(
                "commission_bps must be non-negative, got {}",
                self.commission_bps
            ));
        }

        if self.slippage_bps < 0.0 {
            errors.push(format!(
                "slippage_bps must be non-negative, got {}",
                self.slippage_bps
            ));
        }

        if self.position_size_pct <= 0.0 || self.position_size_pct > 1.0 {
            errors.push(format!(
                "position_size_pct must be between 0 (exclusive) and 1 (inclusive), got {}",
                self.position_size_pct
            ));
        }

        if self.annualization_days == 0 {
            errors.push("annualization_days must be positive".to_string());
        }

        errors
    }

    /// Returns true if the configuration is valid.
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.validate().is_empty()
    }
}

impl Default for CrossSectionalConfig {
    /// Creates a default configuration suitable for Korean stock cross-sectional backtesting.
    ///
    /// Default values:
    /// - initial_cash: 100,000,000 KRW (100M won - typical institutional)
    /// - commission_bps: 5.0 (0.05%)
    /// - slippage_bps: 5.0 (0.05%)
    /// - position_size_pct: 0.10 (10% per position = 10 stocks max)
    /// - annualization_days: 252 (Korean market trading days)
    /// - enforce_price_limits: true
    /// - enforce_tick_sizes: true
    /// - fidelity: DailyBars
    fn default() -> Self {
        Self {
            initial_cash: 100_000_000.0,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            position_size_pct: 0.10,
            annualization_days: 252,
            enforce_price_limits: true,
            enforce_tick_sizes: true,
            fidelity: BacktestFidelity::default(),
        }
    }
}

impl std::fmt::Display for CrossSectionalConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CrossSectionalConfig {{ cash: {:.0}원, pos_size: {:.1}%, costs: {:.1}+{:.1}bps, limits: {}, ticks: {}, {} }}",
            self.initial_cash,
            self.position_size_pct * 100.0,
            self.commission_bps,
            self.slippage_bps,
            if self.enforce_price_limits {
                "✓"
            } else {
                "✗"
            },
            if self.enforce_tick_sizes {
                "✓"
            } else {
                "✗"
            },
            self.fidelity.name()
        )
    }
}

#[cfg(test)]
#[allow(clippy::clone_on_copy, clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn test_backtest_fidelity_default_is_daily_bars() {
        let fidelity = BacktestFidelity::default();
        assert_eq!(fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_backtest_fidelity_derive_traits() {
        let fidelity = BacktestFidelity::DailyBars;
        let cloned = fidelity;
        assert_eq!(fidelity, cloned);

        let copied = fidelity;
        assert_eq!(fidelity, copied);

        assert_eq!(format!("{:?}", BacktestFidelity::DailyBars), "DailyBars");
        assert_eq!(format!("{:?}", BacktestFidelity::Intraday), "Intraday");

        assert_eq!(BacktestFidelity::DailyBars, BacktestFidelity::DailyBars);
        assert_ne!(BacktestFidelity::DailyBars, BacktestFidelity::Intraday);

        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(BacktestFidelity::DailyBars);
        set.insert(BacktestFidelity::Intraday);
        set.insert(BacktestFidelity::DailyBars);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_backtest_fidelity_name() {
        assert_eq!(BacktestFidelity::DailyBars.name(), "daily_bars");
        assert_eq!(BacktestFidelity::Intraday.name(), "intraday");
    }

    #[test]
    fn test_backtest_fidelity_korean_name() {
        assert_eq!(BacktestFidelity::DailyBars.korean_name(), "일봉 시뮬레이션");
        assert_eq!(BacktestFidelity::Intraday.korean_name(), "장중 시뮬레이션");
    }

    #[test]
    fn test_backtest_fidelity_simulate_vi_halts() {
        assert!(!BacktestFidelity::DailyBars.simulate_vi_halts());
        assert!(BacktestFidelity::Intraday.simulate_vi_halts());
    }

    #[test]
    fn test_backtest_fidelity_enforce_session_phases() {
        assert!(!BacktestFidelity::DailyBars.enforce_session_phases());
        assert!(BacktestFidelity::Intraday.enforce_session_phases());
    }

    #[test]
    fn test_backtest_fidelity_is_daily_bars() {
        assert!(BacktestFidelity::DailyBars.is_daily_bars());
        assert!(!BacktestFidelity::Intraday.is_daily_bars());
    }

    #[test]
    fn test_backtest_fidelity_is_intraday() {
        assert!(!BacktestFidelity::DailyBars.is_intraday());
        assert!(BacktestFidelity::Intraday.is_intraday());
    }

    #[test]
    fn test_backtest_fidelity_display() {
        assert_eq!(format!("{}", BacktestFidelity::DailyBars), "daily_bars");
        assert_eq!(format!("{}", BacktestFidelity::Intraday), "intraday");
    }

    #[test]
    fn test_backtest_fidelity_new() {
        let fidelity = BacktestFidelity::new();
        assert_eq!(fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_backtest_fidelity_all_variants() {
        let variants = [BacktestFidelity::DailyBars, BacktestFidelity::Intraday];

        for variant in variants {
            let _name = variant.name();
            let _korean = variant.korean_name();
            let _vi = variant.simulate_vi_halts();
            let _phases = variant.enforce_session_phases();
        }
    }

    #[test]
    fn test_validate_multi_year_date_range_valid() {
        let result = validate_multi_year_date_range(20200101, 20241231);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_multi_year_date_range_rejects_before_2020() {
        let result = validate_multi_year_date_range(20191231, 20241231);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("start_date must be >= 20200101"));
    }

    #[test]
    fn test_normalize_date_range_to_available_adjusts_gaps() {
        let available = vec![20200102, 20200103, 20200106, 20200107, 20200108];
        let result = normalize_date_range_to_available(20200101, 20200110, &available).unwrap();

        assert_eq!(result.effective_start_date, 20200102);
        assert_eq!(result.effective_end_date, 20200108);
        assert!(result.note.is_some());
    }

    #[test]
    fn test_normalize_date_range_to_available_no_overlap() {
        let available = vec![20200102, 20200103, 20200106];
        let result = normalize_date_range_to_available(20200201, 20200228, &available);
        assert!(result.is_err());
    }

    #[test]
    fn test_vectorized_config_new() {
        let config = VectorizedBacktestConfig::new(10_000_000.0);
        assert_eq!(config.initial_cash, 10_000_000.0);
        assert_eq!(config.commission_bps, 5.0);
        assert_eq!(config.slippage_bps, 5.0);
        assert_eq!(config.annualization_days, 252);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_vectorized_config_default() {
        let config = VectorizedBacktestConfig::default();
        assert_eq!(config.initial_cash, 1_000_000.0);
        assert_eq!(config.commission_bps, 5.0);
        assert_eq!(config.slippage_bps, 5.0);
        assert_eq!(config.annualization_days, 252);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_vectorized_config_derive_traits() {
        let config = VectorizedBacktestConfig::new(1_000_000.0);
        let cloned = config.clone();
        assert_eq!(config, cloned);

        assert!(format!("{:?}", config).contains("VectorizedBacktestConfig"));
        assert!(format!("{:?}", config).contains("initial_cash"));
    }

    #[test]
    fn test_vectorized_config_fidelity_getter_setter() {
        let mut config = VectorizedBacktestConfig::default();
        assert_eq!(config.get_fidelity(), BacktestFidelity::DailyBars);

        config.set_fidelity(BacktestFidelity::Intraday);
        assert_eq!(config.get_fidelity(), BacktestFidelity::Intraday);
        assert_eq!(config.fidelity, BacktestFidelity::Intraday);
    }

    #[test]
    fn test_vectorized_config_for_daily_bars() {
        let config = VectorizedBacktestConfig::for_daily_bars(50_000_000.0);
        assert_eq!(config.initial_cash, 50_000_000.0);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
        assert!(!config.fidelity.simulate_vi_halts());
    }

    #[test]
    fn test_vectorized_config_for_intraday() {
        let config = VectorizedBacktestConfig::for_intraday(50_000_000.0);
        assert_eq!(config.initial_cash, 50_000_000.0);
        assert_eq!(config.fidelity, BacktestFidelity::Intraday);
        assert!(config.fidelity.simulate_vi_halts());
        assert!(config.fidelity.enforce_session_phases());
    }

    #[test]
    fn test_vectorized_config_commission_rate() {
        let config = VectorizedBacktestConfig::new(1_000_000.0);
        let expected = 5.0 / 10_000.0;
        assert!((config.commission_rate() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_vectorized_config_slippage_rate() {
        let config = VectorizedBacktestConfig::new(1_000_000.0);
        let expected = 5.0 / 10_000.0;
        assert!((config.slippage_rate() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_vectorized_config_total_cost_rate() {
        let config = VectorizedBacktestConfig::new(1_000_000.0);
        let expected = 10.0 / 10_000.0;
        assert!((config.total_cost_rate() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_vectorized_config_validate_valid() {
        let config = VectorizedBacktestConfig::new(1_000_000.0);
        assert!(config.validate().is_empty());
        assert!(config.is_valid());
    }

    #[test]
    fn test_vectorized_config_validate_negative_cash() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.initial_cash = -100.0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("initial_cash"));
        assert!(!config.is_valid());
    }

    #[test]
    fn test_vectorized_config_validate_zero_cash() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.initial_cash = 0.0;
        assert!(!config.validate().is_empty());
        assert!(!config.is_valid());
    }

    #[test]
    fn test_vectorized_config_validate_negative_commission() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.commission_bps = -1.0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("commission_bps"));
    }

    #[test]
    fn test_vectorized_config_validate_negative_slippage() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.slippage_bps = -1.0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("slippage_bps"));
    }

    #[test]
    fn test_vectorized_config_validate_zero_annualization() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.annualization_days = 0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("annualization_days"));
    }

    #[test]
    fn test_vectorized_config_validate_multiple_errors() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.initial_cash = -100.0;
        config.commission_bps = -1.0;
        config.slippage_bps = -1.0;
        config.annualization_days = 0;
        let errors = config.validate();
        assert_eq!(errors.len(), 4);
    }

    #[test]
    fn test_vectorized_config_display() {
        let config = VectorizedBacktestConfig::new(10_000_000.0);
        let display = format!("{}", config);
        assert!(display.contains("10000000"));
        assert!(display.contains("원"));
        assert!(display.contains("bps"));
        assert!(display.contains("252"));
        assert!(display.contains("daily_bars"));
    }

    #[test]
    fn test_vectorized_config_field_access() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);

        config.initial_cash = 50_000_000.0;
        assert_eq!(config.initial_cash, 50_000_000.0);

        config.commission_bps = 10.0;
        assert_eq!(config.commission_bps, 10.0);

        config.slippage_bps = 15.0;
        assert_eq!(config.slippage_bps, 15.0);

        config.annualization_days = 365;
        assert_eq!(config.annualization_days, 365);
    }

    #[test]
    fn test_vectorized_config_custom_costs() {
        let mut config = VectorizedBacktestConfig::new(100_000_000.0);
        config.commission_bps = 10.0;
        config.slippage_bps = 20.0;

        assert!((config.commission_rate() - 0.001).abs() < 1e-10);
        assert!((config.slippage_rate() - 0.002).abs() < 1e-10);
        assert!((config.total_cost_rate() - 0.003).abs() < 1e-10);
    }

    #[test]
    fn test_vectorized_config_zero_costs() {
        let mut config = VectorizedBacktestConfig::new(1_000_000.0);
        config.commission_bps = 0.0;
        config.slippage_bps = 0.0;

        assert!(config.is_valid());
        assert_eq!(config.commission_rate(), 0.0);
        assert_eq!(config.slippage_rate(), 0.0);
        assert_eq!(config.total_cost_rate(), 0.0);
    }

    #[test]
    fn test_vectorized_config_annualization_252() {
        let config = VectorizedBacktestConfig::default();
        assert_eq!(config.annualization_days, 252);
    }

    // ==================== CrossSectionalConfig Tests ====================

    #[test]
    fn test_cross_sectional_config_new() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        assert_eq!(config.initial_cash, 100_000_000.0);
        assert_eq!(config.position_size_pct, 0.10);
        assert_eq!(config.commission_bps, 5.0);
        assert_eq!(config.slippage_bps, 5.0);
        assert_eq!(config.annualization_days, 252);
        assert!(config.enforce_price_limits);
        assert!(config.enforce_tick_sizes);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_cross_sectional_config_default() {
        let config = CrossSectionalConfig::default();
        assert_eq!(config.initial_cash, 100_000_000.0);
        assert_eq!(config.position_size_pct, 0.10);
        assert_eq!(config.commission_bps, 5.0);
        assert_eq!(config.slippage_bps, 5.0);
        assert_eq!(config.annualization_days, 252);
        assert!(config.enforce_price_limits);
        assert!(config.enforce_tick_sizes);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_cross_sectional_config_derive_traits() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        let cloned = config.clone();
        assert_eq!(config, cloned);
        assert!(format!("{:?}", config).contains("CrossSectionalConfig"));
    }

    #[test]
    fn test_cross_sectional_config_for_daily_bars() {
        let config = CrossSectionalConfig::for_daily_bars(50_000_000.0, 0.05);
        assert_eq!(config.initial_cash, 50_000_000.0);
        assert_eq!(config.position_size_pct, 0.05);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
        assert!(config.enforce_price_limits);
        assert!(config.enforce_tick_sizes);
    }

    #[test]
    fn test_cross_sectional_config_for_intraday() {
        let config = CrossSectionalConfig::for_intraday(50_000_000.0, 0.05);
        assert_eq!(config.initial_cash, 50_000_000.0);
        assert_eq!(config.position_size_pct, 0.05);
        assert_eq!(config.fidelity, BacktestFidelity::Intraday);
        assert!(config.fidelity.simulate_vi_halts());
        assert!(config.fidelity.enforce_session_phases());
    }

    #[test]
    fn test_cross_sectional_config_for_quick_backtest() {
        let config = CrossSectionalConfig::for_quick_backtest(50_000_000.0, 0.10);
        assert_eq!(config.initial_cash, 50_000_000.0);
        assert_eq!(config.position_size_pct, 0.10);
        assert!(!config.enforce_price_limits);
        assert!(!config.enforce_tick_sizes);
        assert_eq!(config.fidelity, BacktestFidelity::DailyBars);
    }

    #[test]
    fn test_cross_sectional_config_fidelity_getter_setter() {
        let mut config = CrossSectionalConfig::default();
        assert_eq!(config.get_fidelity(), BacktestFidelity::DailyBars);

        config.set_fidelity(BacktestFidelity::Intraday);
        assert_eq!(config.get_fidelity(), BacktestFidelity::Intraday);
        assert_eq!(config.fidelity, BacktestFidelity::Intraday);
    }

    #[test]
    fn test_cross_sectional_config_max_positions() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        assert_eq!(config.max_positions(), 10);

        let config = CrossSectionalConfig::new(100_000_000.0, 0.05);
        assert_eq!(config.max_positions(), 20);

        let config = CrossSectionalConfig::new(100_000_000.0, 0.02);
        assert_eq!(config.max_positions(), 50);

        let config = CrossSectionalConfig::new(100_000_000.0, 1.0);
        assert_eq!(config.max_positions(), 1);
    }

    #[test]
    fn test_cross_sectional_config_max_positions_edge_cases() {
        let mut config = CrossSectionalConfig::default();
        config.position_size_pct = 0.0;
        assert_eq!(config.max_positions(), 0);

        config.position_size_pct = -0.1;
        assert_eq!(config.max_positions(), 0);
    }

    #[test]
    fn test_cross_sectional_config_target_position_value() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        let target = config.target_position_value(100_000_000.0);
        assert!((target - 10_000_000.0).abs() < 0.01);

        let target = config.target_position_value(50_000_000.0);
        assert!((target - 5_000_000.0).abs() < 0.01);
    }

    #[test]
    fn test_cross_sectional_config_cost_rates() {
        let config = CrossSectionalConfig::default();
        assert!((config.commission_rate() - 0.0005).abs() < 1e-10);
        assert!((config.slippage_rate() - 0.0005).abs() < 1e-10);
        assert!((config.total_cost_rate() - 0.001).abs() < 1e-10);
    }

    #[test]
    fn test_cross_sectional_config_validate_valid() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        assert!(config.validate().is_empty());
        assert!(config.is_valid());
    }

    #[test]
    fn test_cross_sectional_config_validate_negative_cash() {
        let mut config = CrossSectionalConfig::default();
        config.initial_cash = -100.0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("initial_cash"));
        assert!(!config.is_valid());
    }

    #[test]
    fn test_cross_sectional_config_validate_invalid_position_size() {
        let mut config = CrossSectionalConfig::default();

        config.position_size_pct = 0.0;
        assert!(!config.validate().is_empty());

        config.position_size_pct = -0.1;
        assert!(!config.validate().is_empty());

        config.position_size_pct = 1.5;
        assert!(!config.validate().is_empty());

        config.position_size_pct = 1.0;
        assert!(config.validate().is_empty());
    }

    #[test]
    fn test_cross_sectional_config_validate_negative_costs() {
        let mut config = CrossSectionalConfig::default();

        config.commission_bps = -1.0;
        assert!(!config.validate().is_empty());
        config.commission_bps = 5.0;

        config.slippage_bps = -1.0;
        assert!(!config.validate().is_empty());
    }

    #[test]
    fn test_cross_sectional_config_validate_zero_annualization() {
        let mut config = CrossSectionalConfig::default();
        config.annualization_days = 0;
        let errors = config.validate();
        assert!(!errors.is_empty());
        assert!(errors[0].contains("annualization_days"));
    }

    #[test]
    fn test_cross_sectional_config_display() {
        let config = CrossSectionalConfig::new(100_000_000.0, 0.10);
        let display = format!("{}", config);
        assert!(display.contains("100000000"));
        assert!(display.contains("원"));
        assert!(display.contains("10.0%"));
        assert!(display.contains("bps"));
        assert!(display.contains("✓"));
    }

    #[test]
    fn test_cross_sectional_config_display_disabled_checks() {
        let config = CrossSectionalConfig::for_quick_backtest(100_000_000.0, 0.10);
        let display = format!("{}", config);
        assert!(display.contains("✗"));
    }

    #[test]
    fn test_cross_sectional_config_field_access() {
        let mut config = CrossSectionalConfig::default();

        config.initial_cash = 50_000_000.0;
        assert_eq!(config.initial_cash, 50_000_000.0);

        config.position_size_pct = 0.05;
        assert_eq!(config.position_size_pct, 0.05);

        config.enforce_price_limits = false;
        assert!(!config.enforce_price_limits);

        config.enforce_tick_sizes = false;
        assert!(!config.enforce_tick_sizes);
    }
}
