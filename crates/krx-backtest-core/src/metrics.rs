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

#[cfg(test)]
mod tests {
    use super::*;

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
}
