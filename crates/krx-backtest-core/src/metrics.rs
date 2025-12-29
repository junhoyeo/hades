//! Performance metrics for backtesting Korean stocks (KOSPI/KOSDAQ).
//!
//! This module provides the `BacktestMetrics` struct that aggregates key
//! performance indicators for evaluating trading strategies.
//!
//! # Korean Market Specifics
//!
//! - Uses **252 trading days per year** for annualization (Korean market standard)
//! - Default risk-free rate is **3%** (approximately Korean treasury rate)
//! - All monetary values assume KRW (Korean Won)
//!
//! # Metrics Overview
//!
//! | Metric | Description | Korean Term |
//! |--------|-------------|-------------|
//! | Total Return | Cumulative return percentage | 총수익률 |
//! | CAGR | Compound Annual Growth Rate | 연평균 복리수익률 |
//! | Sharpe Ratio | Risk-adjusted return (annualized) | 샤프 비율 |
//! | Sortino Ratio | Downside risk-adjusted return | 소르티노 비율 |
//! | Max Drawdown | Largest peak-to-trough decline | 최대낙폭 |
//! | Calmar Ratio | CAGR / Max Drawdown | 칼마 비율 |
//! | Win Rate | Percentage of profitable trades | 승률 |
//! | Profit Factor | Gross profit / Gross loss | 손익비 |
//!
//! # Examples
//!
//! ```
//! use krx_backtest_core::metrics::BacktestMetrics;
//!
//! // Create metrics with default values
//! let metrics = BacktestMetrics::default();
//! assert_eq!(metrics.num_trades, 0);
//!
//! // Display metrics
//! println!("{}", metrics);
//! ```

use pyo3::prelude::*;
use std::fmt;

// ============================================================================
// MetricsConfig Struct
// ============================================================================

/// Configuration parameters for computing backtest performance metrics.
///
/// This struct holds the key parameters needed to calculate risk-adjusted
/// metrics like Sharpe and Sortino ratios.
///
/// # Korean Market Defaults
///
/// For Korean stocks (KOSPI/KOSDAQ), use:
/// - `risk_free_rate = 0.03` (approximately Korean treasury rate)
/// - `annualization_days = 252` (Korean trading days per year)
///
/// # PyO3 Integration
///
/// This struct is exposed to Python via PyO3 with read/write access to all fields.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::MetricsConfig;
///
/// // Use Korean market defaults
/// let config = MetricsConfig::korean_market();
/// assert_eq!(config.annualization_days, 252);
/// assert!((config.risk_free_rate - 0.03).abs() < 1e-10);
///
/// // Custom configuration
/// let custom = MetricsConfig::new(0.04, 260);
/// assert_eq!(custom.annualization_days, 260);
/// ```
#[pyclass]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricsConfig {
    /// Annual risk-free rate as a decimal (e.g., 0.03 for 3%).
    ///
    /// Used for calculating excess returns in Sharpe and Sortino ratios.
    /// Default for Korean market: 0.03 (approximately Korean treasury rate).
    #[pyo3(get, set)]
    pub risk_free_rate: f64,

    /// Number of trading days per year for annualization.
    ///
    /// Used to convert daily returns to annualized metrics.
    /// Korean market standard: 252 trading days per year.
    #[pyo3(get, set)]
    pub annualization_days: u32,
}

impl MetricsConfig {
    /// Creates a new `MetricsConfig` with the specified parameters.
    ///
    /// # Arguments
    ///
    /// * `risk_free_rate` - Annual risk-free rate as a decimal (e.g., 0.03)
    /// * `annualization_days` - Number of trading days per year (e.g., 252)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::MetricsConfig;
    ///
    /// let config = MetricsConfig::new(0.04, 252);
    /// assert!((config.risk_free_rate - 0.04).abs() < 1e-10);
    /// ```
    #[inline]
    pub const fn new(risk_free_rate: f64, annualization_days: u32) -> Self {
        Self {
            risk_free_rate,
            annualization_days,
        }
    }

    /// Creates a `MetricsConfig` with Korean market defaults.
    ///
    /// Uses:
    /// - `risk_free_rate = 0.03` (3% Korean treasury rate)
    /// - `annualization_days = 252` (Korean trading days)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::MetricsConfig;
    ///
    /// let config = MetricsConfig::korean_market();
    /// assert_eq!(config.annualization_days, 252);
    /// assert!((config.risk_free_rate - 0.03).abs() < 1e-10);
    /// ```
    #[inline]
    pub const fn korean_market() -> Self {
        Self {
            risk_free_rate: DEFAULT_RISK_FREE_RATE_KOREA,
            annualization_days: KOREAN_TRADING_DAYS_PER_YEAR,
        }
    }

    /// Creates a `MetricsConfig` with zero risk-free rate.
    ///
    /// Useful for computing unadjusted metrics or when risk-free rate is negligible.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::MetricsConfig;
    ///
    /// let config = MetricsConfig::zero_risk_free(252);
    /// assert_eq!(config.risk_free_rate, 0.0);
    /// ```
    #[inline]
    pub const fn zero_risk_free(annualization_days: u32) -> Self {
        Self {
            risk_free_rate: 0.0,
            annualization_days,
        }
    }
}

impl Default for MetricsConfig {
    /// Returns Korean market defaults.
    fn default() -> Self {
        Self::korean_market()
    }
}

/// PyO3 methods for Python integration.
#[pymethods]
impl MetricsConfig {
    #[new]
    #[pyo3(signature = (risk_free_rate=0.03, annualization_days=252))]
    fn py_new(risk_free_rate: f64, annualization_days: u32) -> Self {
        Self::new(risk_free_rate, annualization_days)
    }

    /// Returns a string representation for Python.
    fn __repr__(&self) -> String {
        format!(
            "MetricsConfig(risk_free_rate={:.4}, annualization_days={})",
            self.risk_free_rate, self.annualization_days
        )
    }

    /// Returns Korean market defaults.
    #[staticmethod]
    fn korean() -> Self {
        Self::korean_market()
    }
}

/// Number of trading days per year in Korean markets (KRX).
///
/// The Korea Exchange typically has approximately 252 trading days per year,
/// which is used for annualizing returns and volatility.
pub const KOREAN_TRADING_DAYS_PER_YEAR: u32 = 252;

/// Default risk-free rate for Korean market calculations.
///
/// Approximately 3% based on Korean treasury rates. This is used as the
/// default for Sharpe ratio calculations when no specific rate is provided.
pub const DEFAULT_RISK_FREE_RATE_KOREA: f64 = 0.03;

/// Aggregated performance metrics from a backtest.
///
/// This struct contains all the key performance indicators needed to evaluate
/// a trading strategy's performance on Korean stocks (KOSPI/KOSDAQ).
///
/// # PyO3 Integration
///
/// This struct is exposed to Python via PyO3 with read-only access to all fields.
/// Use `#[pyo3(get)]` on each field to enable Python attribute access.
///
/// # Fields
///
/// - `total_return`: Total cumulative return as a decimal (e.g., 0.15 = 15%)
/// - `cagr`: Compound Annual Growth Rate as a decimal
/// - `sharpe_ratio`: Annualized Sharpe ratio (excess return / volatility)
/// - `sortino_ratio`: Sortino ratio (uses downside deviation only)
/// - `max_drawdown`: Maximum drawdown as a negative decimal (e.g., -0.20 = -20%)
/// - `calmar_ratio`: CAGR divided by absolute max drawdown
/// - `win_rate`: Percentage of winning trades as a decimal (e.g., 0.55 = 55%)
/// - `profit_factor`: Gross profit / Gross loss (> 1 is profitable)
/// - `num_trades`: Total number of completed trades
/// - `avg_trade_return`: Average return per trade as a decimal
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::BacktestMetrics;
///
/// let metrics = BacktestMetrics {
///     total_return: 0.25,        // 25% total return
///     cagr: 0.12,                // 12% CAGR
///     sharpe_ratio: 1.5,         // Good risk-adjusted return
///     sortino_ratio: 2.0,        // Excellent downside-adjusted return
///     max_drawdown: -0.15,       // 15% max drawdown
///     calmar_ratio: 0.80,        // CAGR / |MaxDD| = 0.12 / 0.15 = 0.80
///     win_rate: 0.55,            // 55% win rate
///     profit_factor: 1.8,        // Good profit factor
///     num_trades: 50,            // 50 trades executed
///     avg_trade_return: 0.005,   // 0.5% average per trade
/// };
///
/// assert!(metrics.is_profitable());
/// assert!(metrics.has_positive_sharpe());
/// ```
#[pyclass]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BacktestMetrics {
    /// Total cumulative return as a decimal (e.g., 0.15 = 15% return).
    #[pyo3(get)]
    pub total_return: f64,

    /// Compound Annual Growth Rate as a decimal (e.g., 0.12 = 12% CAGR).
    #[pyo3(get)]
    pub cagr: f64,

    /// Annualized Sharpe ratio (risk-adjusted return).
    ///
    /// Calculated as: (annualized_return - risk_free_rate) / annualized_volatility
    /// Uses 252 trading days for Korean market annualization.
    #[pyo3(get)]
    pub sharpe_ratio: f64,

    /// Sortino ratio (downside risk-adjusted return).
    ///
    /// Similar to Sharpe but only considers downside volatility.
    /// More appropriate for strategies with asymmetric returns.
    #[pyo3(get)]
    pub sortino_ratio: f64,

    /// Maximum drawdown as a negative decimal (e.g., -0.20 = -20% drawdown).
    ///
    /// Represents the largest peak-to-trough decline during the backtest period.
    #[pyo3(get)]
    pub max_drawdown: f64,

    /// Calmar ratio: CAGR divided by absolute maximum drawdown.
    ///
    /// Higher values indicate better risk-adjusted performance.
    /// Typically, Calmar > 1.0 is considered good.
    #[pyo3(get)]
    pub calmar_ratio: f64,

    /// Win rate as a decimal (e.g., 0.55 = 55% winning trades).
    #[pyo3(get)]
    pub win_rate: f64,

    /// Profit factor: gross profit divided by gross loss.
    ///
    /// - profit_factor > 1.0: Strategy is profitable overall
    /// - profit_factor = 1.0: Break-even
    /// - profit_factor < 1.0: Strategy is losing money
    #[pyo3(get)]
    pub profit_factor: f64,

    /// Total number of completed trades (round-trips).
    #[pyo3(get)]
    pub num_trades: u64,

    /// Average return per trade as a decimal (e.g., 0.005 = 0.5% per trade).
    #[pyo3(get)]
    pub avg_trade_return: f64,
}

impl BacktestMetrics {
    /// Creates a new `BacktestMetrics` with all fields set to zero/default.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let metrics = BacktestMetrics::new();
    /// assert_eq!(metrics.num_trades, 0);
    /// assert_eq!(metrics.total_return, 0.0);
    /// ```
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if the strategy had a positive total return.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// assert!(!metrics.is_profitable());
    ///
    /// metrics.total_return = 0.15;
    /// assert!(metrics.is_profitable());
    /// ```
    #[inline]
    pub fn is_profitable(&self) -> bool {
        self.total_return > 0.0
    }

    /// Returns `true` if the Sharpe ratio is positive.
    ///
    /// A positive Sharpe ratio indicates the strategy outperformed
    /// the risk-free rate on a risk-adjusted basis.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.sharpe_ratio = 1.5;
    /// assert!(metrics.has_positive_sharpe());
    /// ```
    #[inline]
    pub fn has_positive_sharpe(&self) -> bool {
        self.sharpe_ratio > 0.0
    }

    /// Returns `true` if the profit factor indicates profitability (> 1.0).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.profit_factor = 1.8;
    /// assert!(metrics.has_positive_profit_factor());
    ///
    /// metrics.profit_factor = 0.8;
    /// assert!(!metrics.has_positive_profit_factor());
    /// ```
    #[inline]
    pub fn has_positive_profit_factor(&self) -> bool {
        self.profit_factor > 1.0
    }

    /// Returns `true` if no trades were executed during the backtest.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let metrics = BacktestMetrics::new();
    /// assert!(metrics.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.num_trades == 0
    }

    /// Returns the win rate as a percentage (0-100).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.win_rate = 0.55;
    /// assert!((metrics.win_rate_percent() - 55.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn win_rate_percent(&self) -> f64 {
        self.win_rate * 100.0
    }

    /// Returns the total return as a percentage.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.total_return = 0.25;
    /// assert!((metrics.total_return_percent() - 25.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn total_return_percent(&self) -> f64 {
        self.total_return * 100.0
    }

    /// Returns the max drawdown as a percentage (positive value).
    ///
    /// Max drawdown is stored as a negative value, so this returns the absolute value
    /// multiplied by 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.max_drawdown = -0.20;
    /// assert!((metrics.max_drawdown_percent() - 20.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn max_drawdown_percent(&self) -> f64 {
        self.max_drawdown.abs() * 100.0
    }

    /// Returns the CAGR as a percentage.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::BacktestMetrics;
    ///
    /// let mut metrics = BacktestMetrics::new();
    /// metrics.cagr = 0.12;
    /// assert!((metrics.cagr_percent() - 12.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn cagr_percent(&self) -> f64 {
        self.cagr * 100.0
    }
}

impl BacktestMetrics {
    /// Computes all backtest metrics from a series of returns.
    ///
    /// This is the primary factory method for creating `BacktestMetrics` from
    /// a returns array (e.g., daily returns from a backtest).
    ///
    /// # Arguments
    ///
    /// * `returns` - A slice of periodic returns as decimals (e.g., 0.01 for 1%)
    /// * `config` - Configuration with risk-free rate and annualization days
    ///
    /// # Calculations
    ///
    /// - **total_return**: `(1 + r1) * (1 + r2) * ... * (1 + rn) - 1`
    /// - **sharpe_ratio**: Annualized (excess return / volatility)
    /// - **sortino_ratio**: Annualized (excess return / downside deviation)
    /// - **max_drawdown**: Peak-to-trough decline from equity curve
    /// - **calmar_ratio**: Total return / |max_drawdown|
    /// - **win_rate**: Count of positive returns / total non-zero returns
    /// - **profit_factor**: Sum of gains / |sum of losses|
    /// - **num_trades**: Count of non-zero returns
    ///
    /// # Edge Cases
    ///
    /// - Empty returns: All metrics return 0.0, num_trades = 0
    /// - No losses: profit_factor = 0.0 (undefined)
    /// - Zero max_drawdown: calmar_ratio = 0.0
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::metrics::{BacktestMetrics, MetricsConfig};
    ///
    /// let returns = vec![0.02, -0.01, 0.015, 0.005, -0.008];
    /// let config = MetricsConfig::korean_market();
    /// let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
    ///
    /// assert!(metrics.total_return > 0.0);
    /// assert!(metrics.num_trades > 0);
    /// ```
    #[inline]
    pub fn calculate_from_returns(returns: &[f64], config: &MetricsConfig) -> Self {
        if returns.is_empty() {
            return Self::default();
        }

        // Filter out NaN and zero returns for trade counting
        let valid_returns: Vec<f64> = returns.iter().filter(|r| !r.is_nan()).copied().collect();
        let non_zero_returns: Vec<f64> = valid_returns.iter().filter(|&&r| r != 0.0).copied().collect();

        // Total return: (1 + r1) * (1 + r2) * ... - 1
        let total_return = valid_returns.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;

        // Build equity curve for max_drawdown calculation (starting at 1.0)
        let equity_curve: Vec<f64> = std::iter::once(1.0)
            .chain(valid_returns.iter().scan(1.0, |equity, r| {
                *equity *= 1.0 + r;
                Some(*equity)
            }))
            .collect();

        // Calculate metrics using existing functions
        let sharpe_ratio = calculate_sharpe_ratio(
            &valid_returns,
            config.risk_free_rate,
            config.annualization_days,
        );

        let sortino_ratio = calculate_sortino_ratio(
            &valid_returns,
            config.risk_free_rate,
            config.annualization_days,
        );

        let max_drawdown = compute_max_drawdown(&equity_curve);

        let calmar_ratio = calculate_calmar_ratio(total_return, max_drawdown);

        // Win rate: positive returns / total non-zero returns
        let num_trades = non_zero_returns.len() as u64;
        let winning_trades = non_zero_returns.iter().filter(|&&r| r > 0.0).count();
        let win_rate = if num_trades > 0 {
            winning_trades as f64 / num_trades as f64
        } else {
            0.0
        };

        // Profit factor: sum of gains / |sum of losses|
        let gains: f64 = non_zero_returns.iter().filter(|&&r| r > 0.0).sum();
        let losses: f64 = non_zero_returns.iter().filter(|&&r| r < 0.0).sum::<f64>().abs();
        let profit_factor = if losses > 0.0 { gains / losses } else { 0.0 };

        // Average trade return
        let avg_trade_return = if num_trades > 0 {
            non_zero_returns.iter().sum::<f64>() / num_trades as f64
        } else {
            0.0
        };

        // CAGR is not computed from returns alone (needs time period)
        // Set to 0.0 as it requires additional context
        let cagr = 0.0;

        Self {
            total_return,
            cagr,
            sharpe_ratio,
            sortino_ratio,
            max_drawdown,
            calmar_ratio,
            win_rate,
            profit_factor,
            num_trades,
            avg_trade_return,
        }
    }
}

/// PyO3 methods for Python integration.
#[pymethods]
impl BacktestMetrics {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        total_return=0.0,
        cagr=0.0,
        sharpe_ratio=0.0,
        sortino_ratio=0.0,
        max_drawdown=0.0,
        calmar_ratio=0.0,
        win_rate=0.0,
        profit_factor=0.0,
        num_trades=0,
        avg_trade_return=0.0
    ))]
    fn py_new(
        total_return: f64,
        cagr: f64,
        sharpe_ratio: f64,
        sortino_ratio: f64,
        max_drawdown: f64,
        calmar_ratio: f64,
        win_rate: f64,
        profit_factor: f64,
        num_trades: u64,
        avg_trade_return: f64,
    ) -> Self {
        Self {
            total_return,
            cagr,
            sharpe_ratio,
            sortino_ratio,
            max_drawdown,
            calmar_ratio,
            win_rate,
            profit_factor,
            num_trades,
            avg_trade_return,
        }
    }

    /// Returns a string representation for Python.
    fn __repr__(&self) -> String {
        format!(
            "BacktestMetrics(total_return={:.4}, sharpe={:.2}, max_dd={:.2}%, trades={})",
            self.total_return,
            self.sharpe_ratio,
            self.max_drawdown_percent(),
            self.num_trades
        )
    }

    /// Returns the formatted string for Python str().
    fn __str__(&self) -> String {
        format!("{}", self)
    }

    /// Python wrapper for calculate_from_returns.
    #[staticmethod]
    #[pyo3(name = "from_returns")]
    fn py_from_returns(returns: Vec<f64>, config: &MetricsConfig) -> Self {
        Self::calculate_from_returns(&returns, config)
    }
}

impl fmt::Display for BacktestMetrics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "═══════════════════════════════════════════")?;
        writeln!(f, "          BACKTEST PERFORMANCE METRICS")?;
        writeln!(f, "═══════════════════════════════════════════")?;
        writeln!(f)?;
        writeln!(f, "📈 Returns")?;
        writeln!(f, "   Total Return:    {:>+10.2}%", self.total_return_percent())?;
        writeln!(f, "   CAGR:            {:>+10.2}%", self.cagr_percent())?;
        writeln!(f, "   Avg Trade:       {:>+10.4}%", self.avg_trade_return * 100.0)?;
        writeln!(f)?;
        writeln!(f, "📊 Risk-Adjusted")?;
        writeln!(f, "   Sharpe Ratio:    {:>10.2}", self.sharpe_ratio)?;
        writeln!(f, "   Sortino Ratio:   {:>10.2}", self.sortino_ratio)?;
        writeln!(f, "   Calmar Ratio:    {:>10.2}", self.calmar_ratio)?;
        writeln!(f)?;
        writeln!(f, "📉 Risk")?;
        writeln!(f, "   Max Drawdown:    {:>10.2}%", self.max_drawdown_percent())?;
        writeln!(f)?;
        writeln!(f, "🎯 Trading")?;
        writeln!(f, "   Trades:          {:>10}", self.num_trades)?;
        writeln!(f, "   Win Rate:        {:>10.1}%", self.win_rate_percent())?;
        writeln!(f, "   Profit Factor:   {:>10.2}", self.profit_factor)?;
        writeln!(f)?;
        writeln!(f, "═══════════════════════════════════════════")?;
        Ok(())
    }
}

// ============================================================================
// Metric Calculation Functions
// ============================================================================

/// Compute simple daily returns from an equity curve.
///
/// Returns are calculated as the percentage change between consecutive values:
/// `returns[i] = (equity[i+1] - equity[i]) / equity[i]`
///
/// # Arguments
///
/// * `equity_curve` - A slice of portfolio values over time (e.g., daily NAV)
///
/// # Returns
///
/// A vector of returns with length `equity_curve.len() - 1`.
/// Returns an empty vector if the input has fewer than 2 elements.
///
/// # Division by Zero
///
/// If any value in the equity curve is zero, the corresponding return will be
/// `f64::NAN` to indicate an undefined calculation. This preserves the return
/// vector length while signaling invalid data.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::compute_returns;
///
/// // Normal case: 10% gain followed by ~4.55% loss
/// let equity = vec![100.0, 110.0, 105.0];
/// let returns = compute_returns(&equity);
/// assert_eq!(returns.len(), 2);
/// assert!((returns[0] - 0.10).abs() < 1e-10);
/// assert!((returns[1] - (-0.0454545454545454)).abs() < 1e-10);
///
/// // Empty or single value returns empty vec
/// assert!(compute_returns(&[]).is_empty());
/// assert!(compute_returns(&[100.0]).is_empty());
/// ```
///
/// # Korean Market Usage (한국 시장)
///
/// For Korean stock backtesting, the equity curve typically represents:
/// - Daily portfolio NAV (순자산가치)
/// - Sum of cash + position values at close price (종가)
#[inline]
pub fn compute_returns(equity_curve: &[f64]) -> Vec<f64> {
    if equity_curve.len() < 2 {
        return vec![];
    }
    
    equity_curve
        .windows(2)
        .map(|w| {
            if w[0] == 0.0 {
                // Division by zero: return NAN to signal invalid data
                // This preserves vector length while indicating the issue
                f64::NAN
            } else {
                (w[1] - w[0]) / w[0]
            }
        })
        .collect()
}

/// Calculate the Sharpe ratio from a series of returns.
///
/// The Sharpe ratio measures risk-adjusted return as:
/// `(mean_return - risk_free_rate) / std_deviation * sqrt(periods_per_year)`
///
/// # Arguments
///
/// * `returns` - A slice of periodic returns (e.g., daily returns)
/// * `risk_free_rate` - Annual risk-free rate as decimal (e.g., 0.03 for 3%)
/// * `periods_per_year` - Number of return periods per year (252 for daily in Korean market)
///
/// # Returns
///
/// The annualized Sharpe ratio. Returns 0.0 for edge cases:
/// - Empty returns array
/// - Zero standard deviation (constant returns)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::calculate_sharpe_ratio;
///
/// // Positive returns with some volatility
/// let returns = vec![0.01, 0.02, -0.005, 0.015, 0.008];
/// let sharpe = calculate_sharpe_ratio(&returns, 0.03, 252);
/// assert!(sharpe > 0.0); // Positive excess returns
///
/// // Empty returns
/// assert_eq!(calculate_sharpe_ratio(&[], 0.03, 252), 0.0);
/// ```
#[inline]
pub fn calculate_sharpe_ratio(returns: &[f64], risk_free_rate: f64, periods_per_year: u32) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }

    // Calculate mean return (excluding NaN values)
    let valid_returns: Vec<f64> = returns.iter().filter(|r| !r.is_nan()).copied().collect();
    if valid_returns.is_empty() {
        return 0.0;
    }
    
    let mean_return: f64 = valid_returns.iter().sum::<f64>() / valid_returns.len() as f64;
    
    // Calculate standard deviation
    let variance: f64 = valid_returns
        .iter()
        .map(|r| (r - mean_return).powi(2))
        .sum::<f64>() / valid_returns.len() as f64;
    let std_dev = variance.sqrt();
    
    // Handle zero standard deviation
    if std_dev == 0.0 {
        return 0.0;
    }
    
    // Annualize
    let periods = periods_per_year as f64;
    let annualized_return = mean_return * periods;
    let annualized_std = std_dev * periods.sqrt();
    
    (annualized_return - risk_free_rate) / annualized_std
}

/// Compute the annualized Sharpe ratio for a series of returns.
///
/// This function implements the standard Sharpe ratio formula with annualization:
/// ```text
/// sharpe = (mean_return - daily_risk_free_rate) / std_dev * sqrt(annualization_days)
/// ```
///
/// # Arguments
///
/// * `returns` - A slice of daily returns as decimals (e.g., 0.01 for 1%)
/// * `risk_free_rate` - Annual risk-free rate as decimal (e.g., 0.03 for 3%)
/// * `annualization_days` - Number of trading days per year (252 for Korean market)
///
/// # Returns
///
/// The annualized Sharpe ratio. Returns 0.0 in these edge cases:
/// - Empty returns slice
/// - Zero standard deviation (all returns are identical)
///
/// # Formula Details
///
/// The Sharpe ratio is computed as:
/// 1. `mean` = average of all daily returns
/// 2. `daily_rf` = `risk_free_rate / annualization_days`
/// 3. `excess_return` = `mean - daily_rf`
/// 4. `std_dev` = population standard deviation of returns
/// 5. `sharpe` = `excess_return / std_dev * sqrt(annualization_days)`
///
/// This uses population standard deviation (dividing by n) rather than sample
/// standard deviation (dividing by n-1), which is the convention for backtesting.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::compute_sharpe_ratio;
///
/// // Positive daily returns
/// let returns = vec![0.01, 0.02, -0.005, 0.015, 0.005];
/// let sharpe = compute_sharpe_ratio(&returns, 0.03, 252);
/// assert!(sharpe > 0.0);  // Positive excess returns should give positive Sharpe
///
/// // Edge case: empty returns
/// let empty_sharpe = compute_sharpe_ratio(&[], 0.03, 252);
/// assert_eq!(empty_sharpe, 0.0);
///
/// // Edge case: constant returns (zero std dev)
/// let constant_returns = vec![0.01, 0.01, 0.01, 0.01];
/// let zero_std_sharpe = compute_sharpe_ratio(&constant_returns, 0.03, 252);
/// assert_eq!(zero_std_sharpe, 0.0);
/// ```
///
/// # Korean Market Usage (한국 시장)
///
/// For Korean stocks (KOSPI/KOSDAQ), use:
/// - `annualization_days = 252` (Korean trading days per year)
/// - `risk_free_rate = 0.03` (approximately Korean treasury rate)
///
/// ```
/// use krx_backtest_core::metrics::{
///     compute_sharpe_ratio, KOREAN_TRADING_DAYS_PER_YEAR, DEFAULT_RISK_FREE_RATE_KOREA
/// };
///
/// let returns = vec![0.01, 0.02, -0.005, 0.015, 0.005];
/// let sharpe = compute_sharpe_ratio(
///     &returns,
///     DEFAULT_RISK_FREE_RATE_KOREA,
///     KOREAN_TRADING_DAYS_PER_YEAR
/// );
/// assert!(sharpe > 0.0);
/// ```
#[inline]
pub fn compute_sharpe_ratio(
    returns: &[f64],
    risk_free_rate: f64,
    annualization_days: u32,
) -> f64 {
    // Edge case: empty returns
    if returns.is_empty() {
        return 0.0;
    }

    // Calculate mean return
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;

    // Calculate daily risk-free rate
    let daily_rf = risk_free_rate / annualization_days as f64;

    // Calculate excess return over risk-free rate
    let excess_return = mean - daily_rf;

    // Calculate variance (population variance, dividing by n)
    let variance = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n;

    // Calculate standard deviation
    let std_dev = variance.sqrt();

    // Edge case: zero standard deviation
    if std_dev == 0.0 {
        return 0.0;
    }

    // Annualized Sharpe ratio
    excess_return / std_dev * (annualization_days as f64).sqrt()
}

/// Calculate the Sortino ratio from a series of returns.
///
/// The Sortino ratio measures risk-adjusted return using only downside deviation:
/// `(mean_return - risk_free_rate) / downside_deviation * sqrt(periods_per_year)`
///
/// Unlike the Sharpe ratio which penalizes all volatility, the Sortino ratio only
/// penalizes **downside** volatility (returns below the risk-free rate). This makes
/// it more appropriate for strategies with asymmetric return distributions.
///
/// # Arguments
///
/// * `returns` - A slice of periodic returns (e.g., daily returns)
/// * `risk_free_rate` - Annual risk-free rate as decimal (e.g., 0.03 for 3%)
/// * `periods_per_year` - Number of return periods per year (252 for daily in Korean market)
///
/// # Returns
///
/// The annualized Sortino ratio. Returns 0.0 for edge cases:
/// - Empty returns array
/// - No downside returns (all returns >= daily risk-free rate)
/// - Zero downside deviation
///
/// # Formula Details
///
/// 1. `daily_rf` = `risk_free_rate / periods_per_year`
/// 2. `downside_returns` = returns where `r < daily_rf`
/// 3. `downside_deviation` = sqrt(mean((downside_returns - daily_rf)^2))
/// 4. `excess_return` = `mean(returns) - daily_rf`
/// 5. `sortino` = `excess_return / downside_deviation * sqrt(periods_per_year)`
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::calculate_sortino_ratio;
///
/// // Mixed returns with some downside
/// let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
/// let sortino = calculate_sortino_ratio(&returns, 0.03, 252);
/// assert!(sortino > 0.0); // Positive excess returns with limited downside
///
/// // All positive returns (no downside) returns 0.0
/// let all_positive = vec![0.01, 0.02, 0.015, 0.008];
/// let sortino_no_downside = calculate_sortino_ratio(&all_positive, 0.0, 252);
/// assert_eq!(sortino_no_downside, 0.0);
///
/// // Empty returns
/// assert_eq!(calculate_sortino_ratio(&[], 0.03, 252), 0.0);
/// ```
///
/// # Korean Market Usage (한국 시장)
///
/// For Korean stocks (KOSPI/KOSDAQ), use:
/// - `periods_per_year = 252` (Korean trading days per year)
/// - `risk_free_rate = 0.03` (approximately Korean treasury rate)
///
/// ```
/// use krx_backtest_core::metrics::{
///     calculate_sortino_ratio, KOREAN_TRADING_DAYS_PER_YEAR, DEFAULT_RISK_FREE_RATE_KOREA
/// };
///
/// let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
/// let sortino = calculate_sortino_ratio(
///     &returns,
///     DEFAULT_RISK_FREE_RATE_KOREA,
///     KOREAN_TRADING_DAYS_PER_YEAR
/// );
/// // Sortino ratio calculated with Korean market defaults
/// ```
#[inline]
pub fn calculate_sortino_ratio(returns: &[f64], risk_free_rate: f64, periods_per_year: u32) -> f64 {
    // Edge case: empty returns
    if returns.is_empty() {
        return 0.0;
    }

    // Calculate daily risk-free rate
    let daily_rf = risk_free_rate / periods_per_year as f64;

    // Calculate mean return
    let n = returns.len() as f64;
    let mean_return = returns.iter().sum::<f64>() / n;

    // Collect downside returns (returns below the daily risk-free rate)
    let downside_returns: Vec<f64> = returns
        .iter()
        .filter(|&&r| r < daily_rf)
        .copied()
        .collect();

    // Edge case: no downside returns (all returns >= daily_rf)
    if downside_returns.is_empty() {
        return 0.0;
    }

    // Calculate downside deviation
    // This is the standard deviation of returns below the threshold
    let downside_variance = downside_returns
        .iter()
        .map(|r| (r - daily_rf).powi(2))
        .sum::<f64>()
        / downside_returns.len() as f64;

    let downside_deviation = downside_variance.sqrt();

    // Edge case: zero downside deviation
    if downside_deviation == 0.0 {
        return 0.0;
    }

    // Calculate excess return
    let excess_return = mean_return - daily_rf;

    // Annualized Sortino ratio
    excess_return / downside_deviation * (periods_per_year as f64).sqrt()
}

/// Compute maximum drawdown from an equity curve.
///
/// Maximum drawdown (MDD) measures the largest peak-to-trough decline
/// in portfolio value during the backtest period. It represents the
/// worst-case scenario an investor would have experienced.
///
/// # Arguments
///
/// * `equity_curve` - A slice of portfolio values over time (e.g., [100.0, 120.0, 90.0, 110.0])
///
/// # Returns
///
/// Returns the maximum drawdown as a **negative** percentage (decimal form).
/// - `-0.25` means a 25% peak-to-trough decline
/// - `0.0` means no drawdown (monotonically increasing equity)
///
/// # Algorithm
///
/// 1. Track the running peak (highest value seen so far)
/// 2. At each point, compute current drawdown = (value - peak) / peak
/// 3. Track the minimum (most negative) drawdown seen
/// 4. Reset peak when a new high is reached
///
/// # Korean Market Context
///
/// - Korean term: 최대낙폭 (Maximum Drawdown)
/// - A drawdown of -0.30 or worse is considered high risk
/// - During the 2020 COVID crash, KOSPI experienced ~35% peak-to-trough decline
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::compute_max_drawdown;
///
/// // Portfolio: starts at 100, rises to 120, drops to 90, recovers to 110
/// let equity = vec![100.0, 120.0, 90.0, 110.0];
/// let mdd = compute_max_drawdown(&equity);
/// // Max drawdown = (90 - 120) / 120 = -0.25 (25% drawdown from peak 120)
/// assert!((mdd - (-0.25)).abs() < 1e-10);
///
/// // Monotonically increasing equity has no drawdown
/// let increasing = vec![100.0, 110.0, 120.0, 130.0];
/// assert_eq!(compute_max_drawdown(&increasing), 0.0);
///
/// // Empty equity curve returns 0.0
/// let empty: Vec<f64> = vec![];
/// assert_eq!(compute_max_drawdown(&empty), 0.0);
/// ```
#[inline]
pub fn compute_max_drawdown(equity_curve: &[f64]) -> f64 {
    if equity_curve.is_empty() {
        return 0.0;
    }

    let mut peak = equity_curve[0];
    let mut max_dd = 0.0;

    for &value in equity_curve {
        // Update peak if we've reached a new high
        if value > peak {
            peak = value;
        }

        // Calculate current drawdown (negative when below peak)
        // Protect against division by zero (peak should never be <= 0 for valid equity)
        if peak > 0.0 {
            let drawdown = (value - peak) / peak;
            // Track the minimum (most negative) drawdown
            if drawdown < max_dd {
                max_dd = drawdown;
            }
        }
    }

    max_dd // Returns negative value (e.g., -0.25 for 25% drawdown)
}

/// Calculate the Calmar ratio from total return and maximum drawdown.
///
/// The Calmar ratio measures risk-adjusted return as:
/// `total_return / abs(max_drawdown)`
///
/// A higher Calmar ratio indicates better risk-adjusted performance.
/// Typically, a Calmar ratio > 1.0 is considered good.
///
/// # Arguments
///
/// * `total_return` - Total cumulative return as a decimal (e.g., 0.5 for 50% return)
/// * `max_drawdown` - Maximum drawdown as a negative decimal (e.g., -0.25 for 25% drawdown)
///
/// # Returns
///
/// The Calmar ratio. Returns 0.0 in edge cases:
/// - `max_drawdown == 0.0` (division by zero avoided)
///
/// # Note on Max Drawdown Sign Convention
///
/// Max drawdown is typically expressed as a negative value (e.g., -0.25 for a 25% decline).
/// This function uses `abs()` to handle both positive and negative inputs correctly.
///
/// # Korean Market Context
///
/// - Korean term: 칼마 비율
/// - Used to compare strategies with different drawdown profiles
/// - Particularly useful for Korean equity strategies during volatile periods
///   (e.g., COVID crash 2020, or 2008 financial crisis)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::metrics::calculate_calmar_ratio;
///
/// // 50% total return with 25% max drawdown → Calmar = 2.0
/// let calmar = calculate_calmar_ratio(0.5, -0.25);
/// assert!((calmar - 2.0).abs() < 1e-10);
///
/// // Zero max drawdown returns 0.0 (avoids division by zero)
/// let zero_dd = calculate_calmar_ratio(0.3, 0.0);
/// assert_eq!(zero_dd, 0.0);
///
/// // Negative return with max drawdown
/// let negative_return = calculate_calmar_ratio(-0.2, -0.4);
/// assert!((negative_return - (-0.5)).abs() < 1e-10);
/// ```
///
/// # Formula
///
/// ```text
/// Calmar Ratio = Total Return / |Max Drawdown|
/// ```
///
/// Note: Some implementations use CAGR (annualized return) instead of total return.
/// This implementation uses total return directly - callers can pass in CAGR if desired.
#[inline]
pub fn calculate_calmar_ratio(total_return: f64, max_drawdown: f64) -> f64 {
    // Handle edge case: zero max drawdown (no risk, or monotonically increasing equity)
    // Return 0.0 to avoid division by zero
    if max_drawdown == 0.0 {
        return 0.0;
    }

    // Use absolute value since max_drawdown is typically negative (e.g., -0.25)
    // but we want the ratio to be positive when return is positive
    total_return / max_drawdown.abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================================
    // compute_returns tests
    // ============================================================================

    #[test]
    fn test_compute_returns_basic() {
        // Test case from spec: [100, 110, 105] → [0.10, -0.0454...]
        let equity = vec![100.0, 110.0, 105.0];
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 2);
        assert!((returns[0] - 0.10).abs() < 1e-10, "Expected 0.10, got {}", returns[0]);
        // 105 - 110 = -5, -5/110 = -0.045454545...
        let expected_second = -5.0 / 110.0;
        assert!((returns[1] - expected_second).abs() < 1e-10, "Expected {}, got {}", expected_second, returns[1]);
    }

    #[test]
    fn test_compute_returns_empty() {
        let returns = compute_returns(&[]);
        assert!(returns.is_empty());
    }

    #[test]
    fn test_compute_returns_single_value() {
        let returns = compute_returns(&[100.0]);
        assert!(returns.is_empty());
    }

    #[test]
    fn test_compute_returns_two_values() {
        let equity = vec![100.0, 120.0];
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 1);
        assert!((returns[0] - 0.20).abs() < 1e-10);
    }

    #[test]
    fn test_compute_returns_division_by_zero() {
        // If equity[i] == 0, the return should be NaN
        let equity = vec![0.0, 100.0, 110.0];
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 2);
        assert!(returns[0].is_nan(), "Division by zero should produce NaN");
        assert!((returns[1] - 0.10).abs() < 1e-10);
    }

    #[test]
    fn test_compute_returns_negative_returns() {
        // Declining equity curve
        let equity = vec![100.0, 90.0, 81.0];
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 2);
        assert!((returns[0] - (-0.10)).abs() < 1e-10); // -10%
        assert!((returns[1] - (-0.10)).abs() < 1e-10); // -10%
    }

    #[test]
    fn test_compute_returns_constant_equity() {
        // No change in equity
        let equity = vec![100.0, 100.0, 100.0, 100.0];
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 3);
        for r in &returns {
            assert!((r - 0.0).abs() < 1e-10);
        }
    }

    #[test]
    fn test_compute_returns_long_series() {
        // Typical backtesting scenario: ~250 trading days
        let equity: Vec<f64> = (0..252).map(|i| 100.0 * (1.0 + 0.001 * i as f64)).collect();
        let returns = compute_returns(&equity);
        
        assert_eq!(returns.len(), 251);
        // All returns should be small positive values
        for r in &returns {
            assert!(*r > 0.0 && *r < 0.01);
        }
    }

    // ============================================================================
    // calculate_sharpe_ratio tests
    // ============================================================================

    #[test]
    fn test_sharpe_ratio_positive_returns() {
        let returns = vec![0.01, 0.02, 0.005, 0.015, 0.008];
        let sharpe = calculate_sharpe_ratio(&returns, 0.03, 252);
        assert!(sharpe > 0.0, "Positive returns should give positive Sharpe");
    }

    #[test]
    fn test_sharpe_ratio_zero_std_dev() {
        // Constant returns → zero std deviation → return 0.0
        let returns = vec![0.01, 0.01, 0.01, 0.01];
        let sharpe = calculate_sharpe_ratio(&returns, 0.03, 252);
        assert_eq!(sharpe, 0.0);
    }

    #[test]
    fn test_sharpe_ratio_empty_returns() {
        let sharpe = calculate_sharpe_ratio(&[], 0.03, 252);
        assert_eq!(sharpe, 0.0);
    }

    #[test]
    fn test_sharpe_ratio_negative_excess_return() {
        // Returns below risk-free rate
        let returns = vec![0.0001, 0.0002, -0.0001, 0.0001];
        let sharpe = calculate_sharpe_ratio(&returns, 0.03, 252);
        assert!(sharpe < 0.0, "Returns below risk-free should give negative Sharpe");
    }

    #[test]
    fn test_sharpe_ratio_with_nan_values() {
        let returns = vec![0.01, f64::NAN, 0.02, 0.015];
        let sharpe = calculate_sharpe_ratio(&returns, 0.03, 252);
        assert!(!sharpe.is_nan(), "Should handle NaN values in returns");
    }

    // ============================================================================
    // compute_sharpe_ratio tests
    // ============================================================================

    #[test]
    fn test_compute_sharpe_ratio_positive_returns() {
        let returns = vec![0.01, 0.02, -0.005, 0.015, 0.005];
        let sharpe = compute_sharpe_ratio(&returns, 0.03, 252);
        assert!(sharpe > 0.0, "Positive excess returns should give positive Sharpe");
    }

    #[test]
    fn test_compute_sharpe_ratio_empty_returns() {
        let sharpe = compute_sharpe_ratio(&[], 0.03, 252);
        assert_eq!(sharpe, 0.0, "Empty returns should return 0.0");
    }

    #[test]
    fn test_compute_sharpe_ratio_zero_std_dev() {
        let returns = vec![0.01, 0.01, 0.01, 0.01];
        let sharpe = compute_sharpe_ratio(&returns, 0.03, 252);
        assert_eq!(sharpe, 0.0, "Constant returns (zero std dev) should return 0.0");
    }

    #[test]
    fn test_compute_sharpe_ratio_known_values() {
        // Known returns: mean = 0.01 (1% daily)
        // std_dev = 0.0 for constant returns, but let's use varying returns
        let returns = vec![0.01, 0.02, 0.00, 0.01, 0.01]; // mean = 0.01
        let sharpe = compute_sharpe_ratio(&returns, 0.0, 252); // no risk-free rate
        
        // mean = 0.01, daily_rf = 0
        // excess_return = 0.01
        // Calculate expected std_dev manually
        let mean = 0.01;
        let variance: f64 = returns.iter()
            .map(|r| (r - mean).powi(2))
            .sum::<f64>() / returns.len() as f64;
        let std_dev = variance.sqrt();
        let expected_sharpe = 0.01 / std_dev * (252.0_f64).sqrt();
        
        assert!((sharpe - expected_sharpe).abs() < 1e-10, 
            "Expected {}, got {}", expected_sharpe, sharpe);
    }

    #[test]
    fn test_compute_sharpe_ratio_with_korean_defaults() {
        let returns = vec![0.01, 0.02, -0.005, 0.015, 0.005];
        let sharpe = compute_sharpe_ratio(
            &returns, 
            DEFAULT_RISK_FREE_RATE_KOREA, 
            KOREAN_TRADING_DAYS_PER_YEAR
        );
        assert!(sharpe > 0.0, "Should work with Korean market defaults");
    }

    #[test]
    fn test_compute_sharpe_ratio_negative_excess_return() {
        // Very small returns that are below the risk-free rate
        let returns = vec![0.00001, 0.00002, 0.00001, 0.00002];
        let sharpe = compute_sharpe_ratio(&returns, 0.10, 252); // 10% annual rate
        assert!(sharpe < 0.0, "Returns below risk-free should give negative Sharpe");
    }

    #[test]
    fn test_compute_sharpe_ratio_single_return() {
        let returns = vec![0.05];
        let sharpe = compute_sharpe_ratio(&returns, 0.03, 252);
        // Single return has zero std dev (only one value)
        assert_eq!(sharpe, 0.0, "Single return has no variance, should return 0.0");
    }

    #[test]
    fn test_compute_sharpe_ratio_two_returns() {
        let returns = vec![0.01, 0.03]; // mean = 0.02
        let sharpe = compute_sharpe_ratio(&returns, 0.0, 252); // no risk-free
        assert!(sharpe > 0.0, "Two positive returns should give positive Sharpe");
    }

    // ============================================================================
    // compute_max_drawdown tests
    // ============================================================================

    #[test]
    fn test_max_drawdown_basic_case() {
        let equity = vec![100.0, 120.0, 90.0, 110.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.25)).abs() < 1e-10, "Expected -0.25, got {}", mdd);
    }

    #[test]
    fn test_max_drawdown_monotonically_increasing() {
        let equity = vec![100.0, 110.0, 120.0, 130.0, 140.0];
        let mdd = compute_max_drawdown(&equity);
        assert_eq!(mdd, 0.0, "Monotonically increasing should have no drawdown");
    }

    #[test]
    fn test_max_drawdown_empty() {
        let equity: Vec<f64> = vec![];
        let mdd = compute_max_drawdown(&equity);
        assert_eq!(mdd, 0.0, "Empty curve should return 0.0");
    }

    #[test]
    fn test_max_drawdown_single_value() {
        let equity = vec![100.0];
        let mdd = compute_max_drawdown(&equity);
        assert_eq!(mdd, 0.0, "Single value should have no drawdown");
    }

    #[test]
    fn test_max_drawdown_constant_value() {
        let equity = vec![100.0, 100.0, 100.0, 100.0];
        let mdd = compute_max_drawdown(&equity);
        assert_eq!(mdd, 0.0, "Constant value should have no drawdown");
    }

    #[test]
    fn test_max_drawdown_monotonically_decreasing() {
        let equity = vec![100.0, 80.0, 60.0, 50.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.50)).abs() < 1e-10, "Expected -0.50, got {}", mdd);
    }

    #[test]
    fn test_max_drawdown_multiple_drawdowns() {
        let equity = vec![100.0, 110.0, 100.0, 120.0, 90.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.25)).abs() < 1e-10, "Expected -0.25, got {}", mdd);
    }

    #[test]
    fn test_max_drawdown_recovery() {
        let equity = vec![100.0, 50.0, 100.0, 150.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.50)).abs() < 1e-10, "Expected -0.50, got {}", mdd);
    }

    #[test]
    fn test_max_drawdown_peak_at_end() {
        let equity = vec![80.0, 100.0, 90.0, 120.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.10)).abs() < 1e-10, "Expected -0.10, got {}", mdd);
    }

    #[test]
    fn test_max_drawdown_real_world_scenario() {
        let equity = vec![
            1000000.0, 1020000.0, 1050000.0, 1000000.0, 980000.0,
            1030000.0, 1080000.0, 1020000.0, 1100000.0, 1100000.0,
        ];
        let mdd = compute_max_drawdown(&equity);
        let expected = (980000.0 - 1050000.0) / 1050000.0;
        assert!((mdd - expected).abs() < 1e-10, "Expected {}, got {}", expected, mdd);
    }

    #[test]
    fn test_max_drawdown_very_small_values() {
        let equity = vec![0.001, 0.002, 0.0015, 0.0025];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.25)).abs() < 1e-10);
    }

    #[test]
    fn test_max_drawdown_zero_peak_protection() {
        let equity = vec![0.0, 100.0, 90.0];
        let mdd = compute_max_drawdown(&equity);
        assert!((mdd - (-0.10)).abs() < 1e-10);
    }

    // ============================================================================
    // BacktestMetrics tests (existing)
    // ============================================================================

    #[test]
    fn test_backtest_metrics_default() {
        let metrics = BacktestMetrics::default();
        assert_eq!(metrics.total_return, 0.0);
        assert_eq!(metrics.cagr, 0.0);
        assert_eq!(metrics.sharpe_ratio, 0.0);
        assert_eq!(metrics.sortino_ratio, 0.0);
        assert_eq!(metrics.max_drawdown, 0.0);
        assert_eq!(metrics.calmar_ratio, 0.0);
        assert_eq!(metrics.win_rate, 0.0);
        assert_eq!(metrics.profit_factor, 0.0);
        assert_eq!(metrics.num_trades, 0);
        assert_eq!(metrics.avg_trade_return, 0.0);
    }

    #[test]
    fn test_backtest_metrics_new() {
        let metrics = BacktestMetrics::new();
        assert_eq!(metrics.num_trades, 0);
        assert_eq!(metrics.total_return, 0.0);
    }

    #[test]
    fn test_backtest_metrics_clone() {
        let metrics = BacktestMetrics {
            total_return: 0.25,
            cagr: 0.12,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 0.80,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 50,
            avg_trade_return: 0.005,
        };

        let cloned = metrics.clone();
        assert_eq!(metrics, cloned);
    }

    #[test]
    fn test_backtest_metrics_debug() {
        let metrics = BacktestMetrics::new();
        let debug_str = format!("{:?}", metrics);
        assert!(debug_str.contains("BacktestMetrics"));
        assert!(debug_str.contains("total_return"));
        assert!(debug_str.contains("sharpe_ratio"));
    }

    #[test]
    fn test_is_profitable() {
        let mut metrics = BacktestMetrics::new();
        assert!(!metrics.is_profitable());

        metrics.total_return = 0.15;
        assert!(metrics.is_profitable());

        metrics.total_return = -0.10;
        assert!(!metrics.is_profitable());

        metrics.total_return = 0.0;
        assert!(!metrics.is_profitable());
    }

    #[test]
    fn test_has_positive_sharpe() {
        let mut metrics = BacktestMetrics::new();
        assert!(!metrics.has_positive_sharpe());

        metrics.sharpe_ratio = 1.5;
        assert!(metrics.has_positive_sharpe());

        metrics.sharpe_ratio = -0.5;
        assert!(!metrics.has_positive_sharpe());
    }

    #[test]
    fn test_has_positive_profit_factor() {
        let mut metrics = BacktestMetrics::new();
        assert!(!metrics.has_positive_profit_factor());

        metrics.profit_factor = 1.8;
        assert!(metrics.has_positive_profit_factor());

        metrics.profit_factor = 1.0;
        assert!(!metrics.has_positive_profit_factor());

        metrics.profit_factor = 0.5;
        assert!(!metrics.has_positive_profit_factor());
    }

    #[test]
    fn test_is_empty() {
        let metrics = BacktestMetrics::new();
        assert!(metrics.is_empty());

        let mut metrics_with_trades = BacktestMetrics::new();
        metrics_with_trades.num_trades = 10;
        assert!(!metrics_with_trades.is_empty());
    }

    #[test]
    fn test_win_rate_percent() {
        let mut metrics = BacktestMetrics::new();
        metrics.win_rate = 0.55;
        assert!((metrics.win_rate_percent() - 55.0).abs() < 1e-10);

        metrics.win_rate = 0.0;
        assert!((metrics.win_rate_percent() - 0.0).abs() < 1e-10);

        metrics.win_rate = 1.0;
        assert!((metrics.win_rate_percent() - 100.0).abs() < 1e-10);
    }

    #[test]
    fn test_total_return_percent() {
        let mut metrics = BacktestMetrics::new();
        metrics.total_return = 0.25;
        assert!((metrics.total_return_percent() - 25.0).abs() < 1e-10);

        metrics.total_return = -0.10;
        assert!((metrics.total_return_percent() - (-10.0)).abs() < 1e-10);
    }

    #[test]
    fn test_max_drawdown_percent() {
        let mut metrics = BacktestMetrics::new();
        metrics.max_drawdown = -0.20;
        assert!((metrics.max_drawdown_percent() - 20.0).abs() < 1e-10);

        metrics.max_drawdown = -0.05;
        assert!((metrics.max_drawdown_percent() - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_cagr_percent() {
        let mut metrics = BacktestMetrics::new();
        metrics.cagr = 0.12;
        assert!((metrics.cagr_percent() - 12.0).abs() < 1e-10);

        metrics.cagr = -0.05;
        assert!((metrics.cagr_percent() - (-5.0)).abs() < 1e-10);
    }

    #[test]
    fn test_display() {
        let metrics = BacktestMetrics {
            total_return: 0.25,
            cagr: 0.12,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 0.80,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 50,
            avg_trade_return: 0.005,
        };

        let display_str = format!("{}", metrics);
        assert!(display_str.contains("BACKTEST PERFORMANCE METRICS"));
        assert!(display_str.contains("Total Return:"));
        assert!(display_str.contains("25.00%"));
        assert!(display_str.contains("CAGR:"));
        assert!(display_str.contains("12.00%"));
        assert!(display_str.contains("Sharpe Ratio:"));
        assert!(display_str.contains("1.50"));
        assert!(display_str.contains("Max Drawdown:"));
        assert!(display_str.contains("15.00%"));
        assert!(display_str.contains("Trades:"));
        assert!(display_str.contains("50"));
        assert!(display_str.contains("Win Rate:"));
        assert!(display_str.contains("55.0%"));
        assert!(display_str.contains("Profit Factor:"));
        assert!(display_str.contains("1.80"));
    }

    #[test]
    fn test_partial_eq() {
        let metrics1 = BacktestMetrics {
            total_return: 0.25,
            cagr: 0.12,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 0.80,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 50,
            avg_trade_return: 0.005,
        };

        let metrics2 = metrics1.clone();
        assert_eq!(metrics1, metrics2);

        let mut metrics3 = metrics1.clone();
        metrics3.num_trades = 100;
        assert_ne!(metrics1, metrics3);
    }

    #[test]
    fn test_korean_trading_days_constant() {
        assert_eq!(KOREAN_TRADING_DAYS_PER_YEAR, 252);
    }

    #[test]
    fn test_default_risk_free_rate_constant() {
        assert!((DEFAULT_RISK_FREE_RATE_KOREA - 0.03).abs() < 1e-10);
    }

    #[test]
    fn test_realistic_metrics() {
        // Simulate a moderately successful strategy
        let metrics = BacktestMetrics {
            total_return: 0.45,        // 45% total return
            cagr: 0.18,                // 18% CAGR (good)
            sharpe_ratio: 1.2,         // Above average
            sortino_ratio: 1.8,        // Good downside protection
            max_drawdown: -0.12,       // 12% max drawdown
            calmar_ratio: 1.5,         // CAGR / |MaxDD| = 0.18 / 0.12 = 1.5
            win_rate: 0.52,            // 52% win rate
            profit_factor: 1.4,        // Good profit factor
            num_trades: 120,           // 120 trades
            avg_trade_return: 0.00375, // 0.375% per trade
        };

        assert!(metrics.is_profitable());
        assert!(metrics.has_positive_sharpe());
        assert!(metrics.has_positive_profit_factor());
        assert!(!metrics.is_empty());
        assert!((metrics.win_rate_percent() - 52.0).abs() < 1e-10);
    }

    #[test]
    fn test_losing_strategy_metrics() {
        // Simulate a losing strategy
        let metrics = BacktestMetrics {
            total_return: -0.15,       // -15% total return
            cagr: -0.08,               // -8% CAGR
            sharpe_ratio: -0.5,        // Negative Sharpe
            sortino_ratio: -0.3,       // Negative Sortino
            max_drawdown: -0.25,       // 25% max drawdown
            calmar_ratio: -0.32,       // Negative Calmar
            win_rate: 0.42,            // 42% win rate
            profit_factor: 0.75,       // Poor profit factor
            num_trades: 80,            // 80 trades
            avg_trade_return: -0.00188,// -0.188% per trade
        };

        assert!(!metrics.is_profitable());
        assert!(!metrics.has_positive_sharpe());
        assert!(!metrics.has_positive_profit_factor());
        assert!(!metrics.is_empty());
    }

    // ============================================================================
    // calculate_calmar_ratio tests
    // ============================================================================

    #[test]
    fn test_calmar_ratio_basic_case() {
        // Required test: 50% return with 25% drawdown → Calmar = 2.0
        let calmar = calculate_calmar_ratio(0.5, -0.25);
        assert!((calmar - 2.0).abs() < 1e-10, "Expected 2.0, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_zero_drawdown() {
        // Required test: zero drawdown returns 0.0 to avoid division by zero
        let calmar = calculate_calmar_ratio(0.3, 0.0);
        assert_eq!(calmar, 0.0, "Zero drawdown should return 0.0");
    }

    #[test]
    fn test_calmar_ratio_negative_return() {
        // Negative return with drawdown
        let calmar = calculate_calmar_ratio(-0.2, -0.4);
        assert!((calmar - (-0.5)).abs() < 1e-10, "Expected -0.5, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_positive_drawdown_input() {
        // Some systems may pass positive drawdown value - abs() handles this
        let calmar = calculate_calmar_ratio(0.5, 0.25);
        assert!((calmar - 2.0).abs() < 1e-10, "Should handle positive drawdown input");
    }

    #[test]
    fn test_calmar_ratio_equal_return_and_drawdown() {
        // 30% return with 30% drawdown → Calmar = 1.0
        let calmar = calculate_calmar_ratio(0.3, -0.3);
        assert!((calmar - 1.0).abs() < 1e-10, "Expected 1.0, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_small_values() {
        // Small return and drawdown
        let calmar = calculate_calmar_ratio(0.01, -0.05);
        assert!((calmar - 0.2).abs() < 1e-10, "Expected 0.2, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_large_values() {
        // Large return with moderate drawdown
        let calmar = calculate_calmar_ratio(1.0, -0.2);
        assert!((calmar - 5.0).abs() < 1e-10, "Expected 5.0, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_zero_return() {
        // Zero return with drawdown
        let calmar = calculate_calmar_ratio(0.0, -0.25);
        assert_eq!(calmar, 0.0, "Zero return should give 0.0 Calmar");
    }

    #[test]
    fn test_calmar_ratio_high_drawdown() {
        // High return but very high drawdown (poor risk-adjusted)
        let calmar = calculate_calmar_ratio(0.3, -0.6);
        assert!((calmar - 0.5).abs() < 1e-10, "Expected 0.5, got {}", calmar);
    }

    #[test]
    fn test_calmar_ratio_covid_crash_scenario() {
        // Realistic KOSPI scenario: 20% return with 35% drawdown during COVID
        let calmar = calculate_calmar_ratio(0.2, -0.35);
        let expected = 0.2 / 0.35;
        assert!((calmar - expected).abs() < 1e-10, "Expected {}, got {}", expected, calmar);
    }

    #[test]
    fn test_sortino_ratio_all_positive_returns_no_downside() {
        let all_positive = vec![0.01, 0.02, 0.015, 0.008, 0.012];
        let sortino = calculate_sortino_ratio(&all_positive, 0.0, 252);
        assert_eq!(sortino, 0.0, "All positive returns with rf=0 should have no downside");
    }

    #[test]
    fn test_sortino_ratio_mixed_returns_valid_sortino() {
        let mixed = vec![0.02, -0.01, 0.015, -0.005, 0.01];
        let sortino = calculate_sortino_ratio(&mixed, 0.03, 252);
        assert!(sortino.is_finite(), "Mixed returns should give finite Sortino");
    }

    #[test]
    fn test_sortino_ratio_empty_returns() {
        let sortino = calculate_sortino_ratio(&[], 0.03, 252);
        assert_eq!(sortino, 0.0, "Empty returns should return 0.0");
    }

    #[test]
    fn test_sortino_ratio_single_positive_return() {
        let returns = vec![0.05];
        let sortino = calculate_sortino_ratio(&returns, 0.0, 252);
        assert_eq!(sortino, 0.0, "Single positive return has no downside");
    }

    #[test]
    fn test_sortino_ratio_single_negative_return() {
        let returns = vec![-0.05];
        let sortino = calculate_sortino_ratio(&returns, 0.0, 252);
        assert!(sortino < 0.0, "Single negative return should give negative Sortino");
    }

    #[test]
    fn test_sortino_ratio_all_negative_returns() {
        let all_negative = vec![-0.01, -0.02, -0.015, -0.008];
        let sortino = calculate_sortino_ratio(&all_negative, 0.0, 252);
        assert!(sortino < 0.0, "All negative returns should give negative Sortino");
    }

    #[test]
    fn test_sortino_ratio_with_korean_defaults() {
        let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
        let sortino = calculate_sortino_ratio(
            &returns,
            DEFAULT_RISK_FREE_RATE_KOREA,
            KOREAN_TRADING_DAYS_PER_YEAR,
        );
        assert!(sortino.is_finite(), "Should compute valid Sortino with Korean defaults");
    }

    #[test]
    fn test_sortino_ratio_high_risk_free_rate() {
        let returns = vec![0.001, 0.002, -0.001, 0.0015];
        let sortino = calculate_sortino_ratio(&returns, 0.50, 252);
        assert!(sortino < 0.0, "Returns below high risk-free should give negative Sortino");
    }

    #[test]
    fn test_sortino_ratio_zero_risk_free_rate() {
        let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
        let sortino = calculate_sortino_ratio(&returns, 0.0, 252);
        assert!(sortino > 0.0, "Positive mean with rf=0 should give positive Sortino");
    }

    #[test]
    fn test_sortino_ratio_constant_positive_returns() {
        let constant = vec![0.01, 0.01, 0.01, 0.01];
        let sortino = calculate_sortino_ratio(&constant, 0.0, 252);
        assert_eq!(sortino, 0.0, "Constant positive returns have no downside");
    }

    #[test]
    fn test_sortino_ratio_constant_negative_returns() {
        let constant = vec![-0.01, -0.01, -0.01, -0.01];
        let sortino = calculate_sortino_ratio(&constant, 0.0, 252);
        assert!(sortino < 0.0, "Constant negative returns should give negative Sortino");
    }

    #[test]
    fn test_sortino_ratio_vs_sharpe_different_denominators() {
        let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
        let sharpe = calculate_sharpe_ratio(&returns, 0.0, 252);
        let sortino = calculate_sortino_ratio(&returns, 0.0, 252);
        
        assert!(sortino.is_finite(), "Sortino should be finite");
        assert!(sharpe.is_finite(), "Sharpe should be finite");
        assert!(sortino != sharpe, "Sortino and Sharpe use different denominators");
    }

    #[test]
    fn test_sortino_ratio_realistic_daily_returns() {
        let realistic = vec![
            0.012, -0.008, 0.005, 0.003, -0.015,
            0.007, 0.002, -0.004, 0.018, -0.002,
            0.006, 0.001, -0.003, 0.009, 0.004,
            -0.007, 0.011, 0.003, -0.001, 0.008,
        ];
        let sortino = calculate_sortino_ratio(&realistic, 0.03, 252);
        assert!(sortino.is_finite(), "Should compute valid Sortino for realistic returns");
    }

    #[test]
    fn test_sortino_ratio_extreme_values() {
        let extreme = vec![0.50, -0.30, 0.40, -0.20];
        let sortino = calculate_sortino_ratio(&extreme, 0.0, 252);
        assert!(sortino.is_finite(), "Should handle extreme returns");
    }

    #[test]
    fn test_metrics_config_new() {
        let config = MetricsConfig::new(0.04, 260);
        assert!((config.risk_free_rate - 0.04).abs() < 1e-10);
        assert_eq!(config.annualization_days, 260);
    }

    #[test]
    fn test_metrics_config_korean_market() {
        let config = MetricsConfig::korean_market();
        assert!((config.risk_free_rate - DEFAULT_RISK_FREE_RATE_KOREA).abs() < 1e-10);
        assert_eq!(config.annualization_days, KOREAN_TRADING_DAYS_PER_YEAR);
    }

    #[test]
    fn test_metrics_config_zero_risk_free() {
        let config = MetricsConfig::zero_risk_free(252);
        assert_eq!(config.risk_free_rate, 0.0);
        assert_eq!(config.annualization_days, 252);
    }

    #[test]
    fn test_metrics_config_default() {
        let config = MetricsConfig::default();
        let korean = MetricsConfig::korean_market();
        assert_eq!(config, korean);
    }

    #[test]
    fn test_metrics_config_clone_copy() {
        let config = MetricsConfig::new(0.05, 250);
        let cloned = config;
        assert_eq!(config, cloned);
    }

    #[test]
    fn test_calculate_from_returns_empty() {
        let config = MetricsConfig::korean_market();
        let metrics = BacktestMetrics::calculate_from_returns(&[], &config);
        assert_eq!(metrics.total_return, 0.0);
        assert_eq!(metrics.num_trades, 0);
        assert_eq!(metrics.win_rate, 0.0);
        assert_eq!(metrics.profit_factor, 0.0);
    }

    #[test]
    fn test_calculate_from_returns_single_positive() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.05];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!((metrics.total_return - 0.05).abs() < 1e-10);
        assert_eq!(metrics.num_trades, 1);
        assert!((metrics.win_rate - 1.0).abs() < 1e-10);
        assert_eq!(metrics.profit_factor, 0.0);
    }

    #[test]
    fn test_calculate_from_returns_single_negative() {
        let config = MetricsConfig::korean_market();
        let returns = vec![-0.05];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!((metrics.total_return - (-0.05)).abs() < 1e-10);
        assert_eq!(metrics.num_trades, 1);
        assert_eq!(metrics.win_rate, 0.0);
        assert_eq!(metrics.profit_factor, 0.0);
    }

    #[test]
    fn test_calculate_from_returns_mixed() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.02, -0.01, 0.015, -0.005, 0.01];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        let expected_total = (1.02) * (0.99) * (1.015) * (0.995) * (1.01) - 1.0;
        assert!((metrics.total_return - expected_total).abs() < 1e-10);
        assert_eq!(metrics.num_trades, 5);
        assert!((metrics.win_rate - 0.6).abs() < 1e-10);
        
        let gains = 0.02 + 0.015 + 0.01;
        let losses = 0.01 + 0.005;
        let expected_pf = gains / losses;
        assert!((metrics.profit_factor - expected_pf).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_from_returns_all_positive() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.01, 0.02, 0.015, 0.005];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!(metrics.total_return > 0.0);
        assert!((metrics.win_rate - 1.0).abs() < 1e-10);
        assert_eq!(metrics.profit_factor, 0.0);
        assert_eq!(metrics.max_drawdown, 0.0);
    }

    #[test]
    fn test_calculate_from_returns_all_negative() {
        let config = MetricsConfig::korean_market();
        let returns = vec![-0.01, -0.02, -0.015, -0.005];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!(metrics.total_return < 0.0);
        assert_eq!(metrics.win_rate, 0.0);
        assert_eq!(metrics.profit_factor, 0.0);
        assert!(metrics.max_drawdown < 0.0);
    }

    #[test]
    fn test_calculate_from_returns_with_zeros() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.02, 0.0, -0.01, 0.0, 0.015];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert_eq!(metrics.num_trades, 3);
        assert!((metrics.win_rate - 2.0/3.0).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_from_returns_max_drawdown() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.20, -0.25, 0.10];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!(metrics.max_drawdown < 0.0);
        assert!(metrics.max_drawdown > -0.30);
    }

    #[test]
    fn test_calculate_from_returns_calmar() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.10, -0.05, 0.08, -0.03];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        if metrics.max_drawdown != 0.0 {
            let expected_calmar = metrics.total_return / metrics.max_drawdown.abs();
            assert!((metrics.calmar_ratio - expected_calmar).abs() < 1e-10);
        }
    }

    #[test]
    fn test_calculate_from_returns_avg_trade_return() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.02, -0.01, 0.03];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        let expected_avg = (0.02 + (-0.01) + 0.03) / 3.0;
        assert!((metrics.avg_trade_return - expected_avg).abs() < 1e-10);
    }

    #[test]
    fn test_calculate_from_returns_realistic_scenario() {
        let config = MetricsConfig::korean_market();
        let returns = vec![
            0.012, -0.008, 0.005, 0.003, -0.015,
            0.007, 0.002, -0.004, 0.018, -0.002,
            0.006, 0.001, -0.003, 0.009, 0.004,
            -0.007, 0.011, 0.003, -0.001, 0.008,
        ];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!(metrics.sharpe_ratio.is_finite());
        assert!(metrics.sortino_ratio.is_finite());
        assert!(metrics.total_return.is_finite());
        assert!(metrics.max_drawdown <= 0.0);
        assert!(metrics.win_rate >= 0.0 && metrics.win_rate <= 1.0);
        assert_eq!(metrics.num_trades, 20);
    }

    #[test]
    fn test_calculate_from_returns_with_nan() {
        let config = MetricsConfig::korean_market();
        let returns = vec![0.02, f64::NAN, -0.01, 0.015];
        let metrics = BacktestMetrics::calculate_from_returns(&returns, &config);
        
        assert!(metrics.total_return.is_finite());
        assert_eq!(metrics.num_trades, 3);
    }
}
