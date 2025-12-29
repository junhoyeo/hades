//! Vectorized backtesting engine for single-asset trading strategies.
//!
//! This module provides the `VectorizedBacktestResult` struct that holds
//! results from a single-asset vectorized backtest. Vectorized backtesting
//! processes price and signal arrays in bulk for maximum performance.
//!
//! # Korean Market Context
//!
//! - Uses **252 trading days per year** for annualization (Korean market standard)
//! - All monetary values assume KRW (Korean Won)
//! - Supports spot trading (현물 거래) only: 매수 (buy) → 매도 (sell)
//!
//! # Metrics Overview
//!
//! | Metric | Description | Korean Term |
//! |--------|-------------|-------------|
//! | Total Return | Cumulative return percentage | 총수익률 |
//! | Sharpe Ratio | Risk-adjusted return (annualized) | 샤프 비율 |
//! | Sortino Ratio | Downside risk-adjusted return | 소르티노 비율 |
//! | Max Drawdown | Largest peak-to-trough decline | 최대낙폭 |
//! | Calmar Ratio | Return / Max Drawdown | 칼마 비율 |
//! | Win Rate | Percentage of profitable trades | 승률 |
//! | Profit Factor | Gross profit / Gross loss | 손익비 |
//!
//! # Example
//!
//! ```
//! use krx_backtest_core::VectorizedBacktestResult;
//!
//! // Create a result from a backtest
//! let result = VectorizedBacktestResult {
//!     total_return: 0.25,
//!     sharpe_ratio: 1.5,
//!     sortino_ratio: 2.0,
//!     max_drawdown: -0.15,
//!     calmar_ratio: 1.67,
//!     win_rate: 0.55,
//!     profit_factor: 1.8,
//!     num_trades: 42,
//! };
//!
//! assert!(result.is_profitable());
//! assert!(result.has_positive_sharpe());
//! ```

use pyo3::prelude::*;
use rayon::prelude::*;
use std::fmt;

use crate::config::VectorizedBacktestConfig;
use crate::metrics::{
    calculate_calmar_ratio, calculate_sharpe_ratio, calculate_sortino_ratio, compute_max_drawdown,
    compute_returns,
};

/// Results from a single-asset vectorized backtest.
///
/// This struct contains performance metrics from running a trading strategy
/// on a single asset's price series using vectorized (array-based) computation.
///
/// # PyO3 Integration
///
/// This struct is exposed to Python via PyO3 with read-only access to all fields.
/// Use the `#[pyo3(get)]` attribute on each field to enable Python attribute access.
///
/// # Fields
///
/// - `total_return`: Total cumulative return as a decimal (e.g., 0.15 = 15%)
/// - `sharpe_ratio`: Annualized Sharpe ratio (excess return / volatility)
/// - `sortino_ratio`: Sortino ratio (uses downside deviation only)
/// - `max_drawdown`: Maximum drawdown as a negative decimal (e.g., -0.20 = -20%)
/// - `calmar_ratio`: Total return divided by absolute max drawdown
/// - `win_rate`: Percentage of winning trades as a decimal (e.g., 0.55 = 55%)
/// - `profit_factor`: Gross profit / Gross loss (> 1 is profitable)
/// - `num_trades`: Total number of completed trades
///
/// # Examples
///
/// ```
/// use krx_backtest_core::VectorizedBacktestResult;
///
/// let result = VectorizedBacktestResult {
///     total_return: 0.25,        // 25% total return
///     sharpe_ratio: 1.5,         // Good risk-adjusted return
///     sortino_ratio: 2.0,        // Excellent downside-adjusted return
///     max_drawdown: -0.15,       // 15% max drawdown
///     calmar_ratio: 1.67,        // Return / |MaxDD| = 0.25 / 0.15
///     win_rate: 0.55,            // 55% win rate
///     profit_factor: 1.8,        // Good profit factor
///     num_trades: 42,            // 42 trades executed
/// };
///
/// assert!(result.is_profitable());
/// assert!(result.has_positive_sharpe());
/// ```
#[pyclass]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VectorizedBacktestResult {
    /// Total cumulative return as a decimal (e.g., 0.15 = 15% return).
    #[pyo3(get)]
    pub total_return: f64,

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

    /// Calmar ratio: total return divided by absolute maximum drawdown.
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
    pub num_trades: u32,
}

impl VectorizedBacktestResult {
    /// Creates a new `VectorizedBacktestResult` with all fields set to zero/default.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let result = VectorizedBacktestResult::new();
    /// assert_eq!(result.num_trades, 0);
    /// assert_eq!(result.total_return, 0.0);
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// assert!(!result.is_profitable());
    ///
    /// result.total_return = 0.15;
    /// assert!(result.is_profitable());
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// result.sharpe_ratio = 1.5;
    /// assert!(result.has_positive_sharpe());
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// result.profit_factor = 1.8;
    /// assert!(result.has_positive_profit_factor());
    ///
    /// result.profit_factor = 0.8;
    /// assert!(!result.has_positive_profit_factor());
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let result = VectorizedBacktestResult::new();
    /// assert!(result.is_empty());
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// result.win_rate = 0.55;
    /// assert!((result.win_rate_percent() - 55.0).abs() < 1e-10);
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// result.total_return = 0.25;
    /// assert!((result.total_return_percent() - 25.0).abs() < 1e-10);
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
    /// use krx_backtest_core::VectorizedBacktestResult;
    ///
    /// let mut result = VectorizedBacktestResult::new();
    /// result.max_drawdown = -0.20;
    /// assert!((result.max_drawdown_percent() - 20.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn max_drawdown_percent(&self) -> f64 {
        self.max_drawdown.abs() * 100.0
    }
}

/// PyO3 methods for Python integration.
#[pymethods]
impl VectorizedBacktestResult {
    /// Creates a new VectorizedBacktestResult with specified values.
    ///
    /// All parameters have default values of 0.0 or 0, allowing partial specification.
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        total_return=0.0,
        sharpe_ratio=0.0,
        sortino_ratio=0.0,
        max_drawdown=0.0,
        calmar_ratio=0.0,
        win_rate=0.0,
        profit_factor=0.0,
        num_trades=0
    ))]
    fn py_new(
        total_return: f64,
        sharpe_ratio: f64,
        sortino_ratio: f64,
        max_drawdown: f64,
        calmar_ratio: f64,
        win_rate: f64,
        profit_factor: f64,
        num_trades: u32,
    ) -> Self {
        Self {
            total_return,
            sharpe_ratio,
            sortino_ratio,
            max_drawdown,
            calmar_ratio,
            win_rate,
            profit_factor,
            num_trades,
        }
    }

    /// Returns a string representation for Python.
    fn __repr__(&self) -> String {
        format!(
            "VectorizedBacktestResult(total_return={:.4}, sharpe={:.2}, max_dd={:.2}%, trades={})",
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

impl fmt::Display for VectorizedBacktestResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "═══════════════════════════════════════════")?;
        writeln!(f, "      VECTORIZED BACKTEST RESULT")?;
        writeln!(f, "═══════════════════════════════════════════")?;
        writeln!(f)?;
        writeln!(f, "📈 Returns")?;
        writeln!(f, "   Total Return:    {:>+10.2}%", self.total_return_percent())?;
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
// Core Vectorized Backtest Engine
// ============================================================================

/// Runs a vectorized backtest on a single-asset trading strategy.
///
/// This is the core engine for single-asset backtesting. It processes price and
/// signal arrays in bulk for maximum performance, simulating a simple long/flat
/// trading strategy with transaction costs.
///
/// # Trading Logic
///
/// - **Signal > 0.0**: Go long (buy if flat, hold if already long)
/// - **Signal <= 0.0**: Go flat (sell if long, do nothing if already flat)
///
/// # Transaction Costs
///
/// - **Slippage**: Applied on both entries and exits, works AGAINST the trader
///   - Buy: Execute at `price * (1 + slippage_rate)`
///   - Sell: Execute at `price * (1 - slippage_rate)`
/// - **Commission**: Applied as percentage of trade notional value
///
/// # Spot Trading Only (현물 거래)
///
/// This engine only supports spot trading:
/// - 매수 (Buy): Use cash to purchase shares
/// - 매도 (Sell): Sell shares to receive cash
/// - NOT supported: 공매도 (short selling), 신용거래 (margin trading)
///
/// # Arguments
///
/// * `prices` - Array of asset prices (must be > 0, typically daily close prices)
/// * `signals` - Array of trading signals (same length as prices)
/// * `config` - Backtest configuration (initial cash, costs, annualization)
///
/// # Returns
///
/// `VectorizedBacktestResult` containing all performance metrics.
///
/// # Edge Cases
///
/// - Empty arrays: Returns default result with 0 trades
/// - Mismatched lengths: Returns default result with 0 trades
/// - All same signal: May result in 0-1 trades depending on signal value
/// - No trades: Returns metrics with 0 values
///
/// # Example
///
/// ```
/// use krx_backtest_core::config::VectorizedBacktestConfig;
/// use krx_backtest_core::vectorized::run_vectorized_backtest;
///
/// // Simple price series: 100 -> 110 -> 105 -> 115 -> 120
/// let prices = vec![100.0, 110.0, 105.0, 115.0, 120.0];
///
/// // Buy-and-hold signal: always long
/// let signals = vec![1.0, 1.0, 1.0, 1.0, 1.0];
///
/// let config = VectorizedBacktestConfig::new(1_000_000.0);
/// let result = run_vectorized_backtest(&prices, &signals, &config);
///
/// // Should be profitable (price went from 100 to 120 = 20% gain minus costs)
/// assert!(result.total_return > 0.0);
/// assert_eq!(result.num_trades, 1); // One entry trade
/// ```
///
/// # Alternating Signal Example
///
/// ```
/// use krx_backtest_core::config::VectorizedBacktestConfig;
/// use krx_backtest_core::vectorized::run_vectorized_backtest;
///
/// // Price series
/// let prices = vec![100.0, 105.0, 110.0, 100.0, 95.0, 105.0];
///
/// // Alternating signal: buy, hold, sell, buy, hold, sell
/// let signals = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0];
///
/// let config = VectorizedBacktestConfig::new(100_000.0);
/// let result = run_vectorized_backtest(&prices, &signals, &config);
///
/// // Two complete round-trips
/// assert_eq!(result.num_trades, 4); // 2 entries + 2 exits
/// ```
#[inline]
pub fn run_vectorized_backtest(
    prices: &[f64],
    signals: &[f64],
    config: &VectorizedBacktestConfig,
) -> VectorizedBacktestResult {
    // Edge case: empty or mismatched arrays
    if prices.is_empty() || signals.is_empty() || prices.len() != signals.len() {
        return VectorizedBacktestResult::default();
    }

    // Configuration values
    let initial_cash = config.initial_cash;
    let slippage_rate = config.slippage_rate();
    let commission_rate = config.commission_rate();

    // State tracking
    let mut cash = initial_cash;
    let mut position_qty = 0.0; // Number of shares held (0 = flat)
    let mut entry_price = 0.0; // Average entry price

    // Trade tracking for metrics
    let mut num_trades: u32 = 0;
    let mut winning_trades: u32 = 0;
    let mut gross_profit = 0.0;
    let mut gross_loss = 0.0;

    // Equity curve for drawdown and returns calculation
    let mut equity_curve: Vec<f64> = Vec::with_capacity(prices.len() + 1);
    equity_curve.push(initial_cash);

    // Previous signal state (for detecting signal changes)
    let mut was_long = false;

    // Iterate through prices and signals
    for i in 0..prices.len() {
        let price = prices[i];
        let signal = signals[i];

        // Skip invalid prices
        if price <= 0.0 || price.is_nan() {
            // Record current equity
            let equity = cash + position_qty * price.max(0.0);
            equity_curve.push(equity);
            continue;
        }

        let should_be_long = signal > 0.0;

        // Entry: signal turns positive (go long)
        if should_be_long && !was_long {
            // Calculate execution price with slippage (buy HIGHER)
            let exec_price = price * (1.0 + slippage_rate);

            // Calculate how many shares we can buy with available cash
            // Account for commission
            let available_for_shares = cash / (1.0 + commission_rate);
            let qty_to_buy = available_for_shares / exec_price;

            if qty_to_buy > 0.0 {
                let trade_value = qty_to_buy * exec_price;
                let commission = trade_value * commission_rate;

                // Execute buy
                cash -= trade_value + commission;
                position_qty = qty_to_buy;
                entry_price = exec_price;
                num_trades += 1;
            }
        }
        // Exit: signal turns non-positive (go flat)
        else if !should_be_long && was_long && position_qty > 0.0 {
            // Calculate execution price with slippage (sell LOWER)
            let exec_price = price * (1.0 - slippage_rate);

            // Calculate trade P&L
            let trade_value = position_qty * exec_price;
            let commission = trade_value * commission_rate;
            let trade_pnl = (exec_price - entry_price) * position_qty - commission;

            // Track winning/losing trades
            if trade_pnl > 0.0 {
                winning_trades += 1;
                gross_profit += trade_pnl;
            } else {
                gross_loss += trade_pnl.abs();
            }

            // Execute sell
            cash += trade_value - commission;
            position_qty = 0.0;
            entry_price = 0.0;
            num_trades += 1;
        }

        // Update position state
        was_long = should_be_long && position_qty > 0.0;

        // Record equity (cash + market value of position)
        let equity = cash + position_qty * price;
        equity_curve.push(equity);
    }

    // Handle final position (if still holding at end)
    // Note: We don't force-close here; equity curve already reflects current mark-to-market
    // If user wants to include final exit, signals should end with <= 0

    // Edge case: no trades executed
    if num_trades == 0 {
        return VectorizedBacktestResult::default();
    }

    // Calculate returns from equity curve
    let returns = compute_returns(&equity_curve);
    if returns.is_empty() {
        return VectorizedBacktestResult::default();
    }

    // Calculate total return
    let final_equity = *equity_curve.last().unwrap_or(&initial_cash);
    let total_return = (final_equity - initial_cash) / initial_cash;

    // Calculate metrics using existing functions
    let annualization_days = config.annualization_days;
    let sharpe_ratio = calculate_sharpe_ratio(&returns, 0.0, annualization_days);
    let sortino_ratio = calculate_sortino_ratio(&returns, 0.0, annualization_days);
    let max_drawdown = compute_max_drawdown(&equity_curve);
    let calmar_ratio = calculate_calmar_ratio(total_return, max_drawdown);

    // Calculate win rate
    let complete_trades = num_trades / 2; // Round-trips (entry + exit pairs)
    let win_rate = if complete_trades > 0 {
        winning_trades as f64 / complete_trades as f64
    } else {
        0.0
    };

    // Calculate profit factor
    let profit_factor = if gross_loss > 0.0 {
        gross_profit / gross_loss
    } else if gross_profit > 0.0 {
        f64::INFINITY // All winning trades, no losses
    } else {
        0.0 // No trades or all break-even
    };

    VectorizedBacktestResult {
        total_return,
        sharpe_ratio,
        sortino_ratio,
        max_drawdown,
        calmar_ratio,
        win_rate,
        profit_factor,
        num_trades,
    }
}

// ============================================================================
// Parallel Batch Processing
// ============================================================================

/// Runs multiple vectorized backtests in parallel using Rayon.
///
/// This function processes a batch of signal variations against the same price
/// series, leveraging Rayon's parallel iterators for efficient multi-core
/// utilization. Ideal for parameter optimization, signal ensemble testing,
/// or Monte Carlo simulations.
///
/// # Parallel Processing
///
/// - Uses Rayon's `par_iter` for automatic work distribution across CPU cores
/// - Each signal variation is processed independently
/// - Results maintain the same order as input signals
/// - Thread-safe: no shared mutable state between iterations
///
/// # Performance Characteristics
///
/// - **CPU-bound**: Benefits from multiple cores
/// - **Memory**: O(n) where n is number of signal variations
/// - **Scaling**: Near-linear speedup with core count for large batches
/// - **Overhead**: Small overhead for small batches (< 10 signals)
///
/// # Arguments
///
/// * `prices` - Array of asset prices (shared across all backtests)
/// * `signals_batch` - Vector of signal arrays, each representing a different strategy
/// * `config` - Backtest configuration (cloned for each parallel task)
///
/// # Returns
///
/// `Vec<VectorizedBacktestResult>` - Results in the same order as input signals.
///
/// # Example
///
/// ```
/// use krx_backtest_core::config::VectorizedBacktestConfig;
/// use krx_backtest_core::vectorized::{run_parallel_vectorized_backtests, run_vectorized_backtest};
///
/// // Price series
/// let prices = vec![100.0, 105.0, 102.0, 108.0, 106.0, 112.0];
///
/// // Multiple signal variations (e.g., different parameters)
/// let signals_batch = vec![
///     vec![1.0, 1.0, 1.0, 1.0, 1.0, 0.0],  // Aggressive buy
///     vec![0.0, 1.0, 1.0, 1.0, 0.0, 0.0],  // Conservative
///     vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0],  // Alternating
/// ];
///
/// let config = VectorizedBacktestConfig::new(100_000.0);
/// let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config);
///
/// assert_eq!(results.len(), 3);
/// ```
///
/// # Use Cases
///
/// 1. **Parameter Optimization**: Test hundreds of parameter combinations
/// 2. **Signal Ensemble**: Compare multiple signal generation methods
/// 3. **Monte Carlo**: Run many random permutations for robustness testing
/// 4. **Walk-Forward Analysis**: Test signals on rolling windows
///
/// # Thread Safety
///
/// - `VectorizedBacktestConfig` is cloned, so each thread has its own copy
/// - `prices` slice is shared immutably (safe for parallel access)
/// - No mutable shared state: completely deterministic
#[inline]
pub fn run_parallel_vectorized_backtests(
    prices: &[f64],
    signals_batch: &[Vec<f64>],
    config: VectorizedBacktestConfig,
) -> Vec<VectorizedBacktestResult> {
    signals_batch
        .par_iter()
        .map(|signals| run_vectorized_backtest(prices, signals, &config))
        .collect()
}

/// Runs multiple vectorized backtests sequentially (for comparison/debugging).
///
/// This is the sequential equivalent of [`run_parallel_vectorized_backtests`],
/// useful for debugging, testing, or when deterministic single-threaded execution
/// is preferred.
///
/// # Arguments
///
/// * `prices` - Array of asset prices
/// * `signals_batch` - Vector of signal arrays
/// * `config` - Backtest configuration
///
/// # Returns
///
/// `Vec<VectorizedBacktestResult>` - Results in the same order as input signals.
///
/// # Example
///
/// ```
/// use krx_backtest_core::config::VectorizedBacktestConfig;
/// use krx_backtest_core::vectorized::run_sequential_vectorized_backtests;
///
/// let prices = vec![100.0, 110.0, 120.0];
/// let signals_batch = vec![
///     vec![1.0, 1.0, 0.0],
///     vec![0.0, 1.0, 0.0],
/// ];
///
/// let config = VectorizedBacktestConfig::new(100_000.0);
/// let results = run_sequential_vectorized_backtests(&prices, &signals_batch, &config);
///
/// assert_eq!(results.len(), 2);
/// ```
#[inline]
pub fn run_sequential_vectorized_backtests(
    prices: &[f64],
    signals_batch: &[Vec<f64>],
    config: &VectorizedBacktestConfig,
) -> Vec<VectorizedBacktestResult> {
    signals_batch
        .iter()
        .map(|signals| run_vectorized_backtest(prices, signals, config))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::VectorizedBacktestConfig;

    #[test]
    fn test_vectorized_backtest_result_default() {
        let result = VectorizedBacktestResult::default();
        assert_eq!(result.total_return, 0.0);
        assert_eq!(result.sharpe_ratio, 0.0);
        assert_eq!(result.sortino_ratio, 0.0);
        assert_eq!(result.max_drawdown, 0.0);
        assert_eq!(result.calmar_ratio, 0.0);
        assert_eq!(result.win_rate, 0.0);
        assert_eq!(result.profit_factor, 0.0);
        assert_eq!(result.num_trades, 0);
    }

    #[test]
    fn test_vectorized_backtest_result_new() {
        let result = VectorizedBacktestResult::new();
        assert_eq!(result.num_trades, 0);
        assert_eq!(result.total_return, 0.0);
    }

    #[test]
    fn test_vectorized_backtest_result_clone() {
        let result = VectorizedBacktestResult {
            total_return: 0.25,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 1.67,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 42,
        };

        let cloned = result.clone();
        assert_eq!(result, cloned);
    }

    #[test]
    fn test_vectorized_backtest_result_debug() {
        let result = VectorizedBacktestResult::new();
        let debug_str = format!("{:?}", result);
        assert!(debug_str.contains("VectorizedBacktestResult"));
        assert!(debug_str.contains("total_return"));
        assert!(debug_str.contains("sharpe_ratio"));
    }

    #[test]
    fn test_is_profitable() {
        let mut result = VectorizedBacktestResult::new();
        assert!(!result.is_profitable());

        result.total_return = 0.15;
        assert!(result.is_profitable());

        result.total_return = -0.10;
        assert!(!result.is_profitable());

        result.total_return = 0.0;
        assert!(!result.is_profitable());
    }

    #[test]
    fn test_has_positive_sharpe() {
        let mut result = VectorizedBacktestResult::new();
        assert!(!result.has_positive_sharpe());

        result.sharpe_ratio = 1.5;
        assert!(result.has_positive_sharpe());

        result.sharpe_ratio = -0.5;
        assert!(!result.has_positive_sharpe());
    }

    #[test]
    fn test_has_positive_profit_factor() {
        let mut result = VectorizedBacktestResult::new();
        assert!(!result.has_positive_profit_factor());

        result.profit_factor = 1.8;
        assert!(result.has_positive_profit_factor());

        result.profit_factor = 1.0;
        assert!(!result.has_positive_profit_factor());

        result.profit_factor = 0.5;
        assert!(!result.has_positive_profit_factor());
    }

    #[test]
    fn test_is_empty() {
        let result = VectorizedBacktestResult::new();
        assert!(result.is_empty());

        let mut result_with_trades = VectorizedBacktestResult::new();
        result_with_trades.num_trades = 10;
        assert!(!result_with_trades.is_empty());
    }

    #[test]
    fn test_win_rate_percent() {
        let mut result = VectorizedBacktestResult::new();
        result.win_rate = 0.55;
        assert!((result.win_rate_percent() - 55.0).abs() < 1e-10);

        result.win_rate = 0.0;
        assert!((result.win_rate_percent() - 0.0).abs() < 1e-10);

        result.win_rate = 1.0;
        assert!((result.win_rate_percent() - 100.0).abs() < 1e-10);
    }

    #[test]
    fn test_total_return_percent() {
        let mut result = VectorizedBacktestResult::new();
        result.total_return = 0.25;
        assert!((result.total_return_percent() - 25.0).abs() < 1e-10);

        result.total_return = -0.10;
        assert!((result.total_return_percent() - (-10.0)).abs() < 1e-10);
    }

    #[test]
    fn test_max_drawdown_percent() {
        let mut result = VectorizedBacktestResult::new();
        result.max_drawdown = -0.20;
        assert!((result.max_drawdown_percent() - 20.0).abs() < 1e-10);

        result.max_drawdown = -0.05;
        assert!((result.max_drawdown_percent() - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_display() {
        let result = VectorizedBacktestResult {
            total_return: 0.25,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 1.67,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 42,
        };

        let display_str = format!("{}", result);
        assert!(display_str.contains("VECTORIZED BACKTEST RESULT"));
        assert!(display_str.contains("Total Return:"));
        assert!(display_str.contains("25.00%"));
        assert!(display_str.contains("Sharpe Ratio:"));
        assert!(display_str.contains("1.50"));
        assert!(display_str.contains("Max Drawdown:"));
        assert!(display_str.contains("15.00%"));
        assert!(display_str.contains("Trades:"));
        assert!(display_str.contains("42"));
        assert!(display_str.contains("Win Rate:"));
        assert!(display_str.contains("55.0%"));
        assert!(display_str.contains("Profit Factor:"));
        assert!(display_str.contains("1.80"));
    }

    #[test]
    fn test_partial_eq() {
        let result1 = VectorizedBacktestResult {
            total_return: 0.25,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 1.67,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 42,
        };

        let result2 = result1.clone();
        assert_eq!(result1, result2);

        let mut result3 = result1.clone();
        result3.num_trades = 100;
        assert_ne!(result1, result3);
    }

    #[test]
    fn test_realistic_profitable_strategy() {
        let result = VectorizedBacktestResult {
            total_return: 0.45,
            sharpe_ratio: 1.2,
            sortino_ratio: 1.8,
            max_drawdown: -0.12,
            calmar_ratio: 3.75,
            win_rate: 0.52,
            profit_factor: 1.4,
            num_trades: 120,
        };

        assert!(result.is_profitable());
        assert!(result.has_positive_sharpe());
        assert!(result.has_positive_profit_factor());
        assert!(!result.is_empty());
        assert!((result.win_rate_percent() - 52.0).abs() < 1e-10);
    }

    #[test]
    fn test_losing_strategy() {
        let result = VectorizedBacktestResult {
            total_return: -0.15,
            sharpe_ratio: -0.5,
            sortino_ratio: -0.3,
            max_drawdown: -0.25,
            calmar_ratio: -0.6,
            win_rate: 0.42,
            profit_factor: 0.75,
            num_trades: 80,
        };

        assert!(!result.is_profitable());
        assert!(!result.has_positive_sharpe());
        assert!(!result.has_positive_profit_factor());
        assert!(!result.is_empty());
    }

    #[test]
    fn test_buy_and_hold_result() {
        let result = VectorizedBacktestResult {
            total_return: 0.10,
            sharpe_ratio: 0.5,
            sortino_ratio: 0.7,
            max_drawdown: -0.08,
            calmar_ratio: 1.25,
            win_rate: 1.0,
            profit_factor: f64::INFINITY,
            num_trades: 1,
        };

        assert!(result.is_profitable());
        assert!(result.has_positive_sharpe());
        assert!(result.profit_factor.is_infinite());
    }

    #[test]
    fn test_no_trades_result() {
        let result = VectorizedBacktestResult {
            total_return: 0.0,
            sharpe_ratio: 0.0,
            sortino_ratio: 0.0,
            max_drawdown: 0.0,
            calmar_ratio: 0.0,
            win_rate: 0.0,
            profit_factor: 0.0,
            num_trades: 0,
        };

        assert!(!result.is_profitable());
        assert!(!result.has_positive_sharpe());
        assert!(!result.has_positive_profit_factor());
        assert!(result.is_empty());
    }

    #[test]
    fn test_py_new() {
        let result = VectorizedBacktestResult::py_new(
            0.25, 1.5, 2.0, -0.15, 1.67, 0.55, 1.8, 42
        );
        
        assert!((result.total_return - 0.25).abs() < 1e-10);
        assert!((result.sharpe_ratio - 1.5).abs() < 1e-10);
        assert!((result.sortino_ratio - 2.0).abs() < 1e-10);
        assert!((result.max_drawdown - (-0.15)).abs() < 1e-10);
        assert!((result.calmar_ratio - 1.67).abs() < 1e-10);
        assert!((result.win_rate - 0.55).abs() < 1e-10);
        assert!((result.profit_factor - 1.8).abs() < 1e-10);
        assert_eq!(result.num_trades, 42);
    }

    #[test]
    fn test_py_new_defaults() {
        let result = VectorizedBacktestResult::py_new(
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0
        );
        
        assert_eq!(result.total_return, 0.0);
        assert_eq!(result.num_trades, 0);
    }

    #[test]
    fn test_repr() {
        let result = VectorizedBacktestResult {
            total_return: 0.25,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.0,
            max_drawdown: -0.15,
            calmar_ratio: 1.67,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 42,
        };

        let repr = result.__repr__();
        assert!(repr.contains("VectorizedBacktestResult"));
        assert!(repr.contains("0.2500"));
        assert!(repr.contains("1.50"));
        assert!(repr.contains("15.00%"));
        assert!(repr.contains("42"));
    }

    #[test]
    fn test_str() {
        let result = VectorizedBacktestResult::new();
        let str_repr = result.__str__();
        assert!(str_repr.contains("VECTORIZED BACKTEST RESULT"));
    }

    // =========================================================================
    // Tests for run_vectorized_backtest function
    // =========================================================================

    #[test]
    fn test_run_vectorized_backtest_empty_prices() {
        let prices: Vec<f64> = vec![];
        let signals: Vec<f64> = vec![];
        let config = VectorizedBacktestConfig::new(1_000_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        assert_eq!(result.num_trades, 0);
        assert_eq!(result.total_return, 0.0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_run_vectorized_backtest_mismatched_lengths() {
        let prices = vec![100.0, 110.0, 120.0];
        let signals = vec![1.0, 1.0]; // One less than prices
        let config = VectorizedBacktestConfig::new(1_000_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        assert_eq!(result.num_trades, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_run_vectorized_backtest_buy_and_hold_returns_market_return_minus_costs() {
        // Price series: 100 -> 120 (20% gain)
        let prices = vec![100.0, 105.0, 110.0, 115.0, 120.0];

        // Buy-and-hold signal: always long, never sell
        let signals = vec![1.0, 1.0, 1.0, 1.0, 1.0];

        // Config with known costs: 5 bps commission, 5 bps slippage
        let config = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 5.0,
            slippage_bps: 5.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Should have 1 trade (entry only, no exit since signal stays positive)
        assert_eq!(result.num_trades, 1);

        // Raw market return would be (120 - 100) / 100 = 20%
        // But we entered with slippage and commission
        // Entry at 100 * (1 + 0.0005) = 100.05 with commission
        // Final mark-to-market at 120
        // Should be profitable but less than 20%
        assert!(result.total_return > 0.0, "Should be profitable");
        assert!(
            result.total_return < 0.20,
            "Should be less than raw 20% due to costs"
        );

        // Win rate should be 0 since no complete trade (no exit)
        // (num_trades=1 is just the entry, no round-trip)
        assert_eq!(result.win_rate, 0.0);
    }

    #[test]
    fn test_run_vectorized_backtest_buy_and_hold_with_exit() {
        // Price series: 100 -> 120 (20% gain)
        let prices = vec![100.0, 105.0, 110.0, 115.0, 120.0];

        // Buy-and-hold then exit on last bar
        let signals = vec![1.0, 1.0, 1.0, 1.0, 0.0];

        // Config with minimal costs for easier calculation
        let config = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 0.0, // No commission for simplicity
            slippage_bps: 0.0,   // No slippage for simplicity
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Should have 2 trades (entry + exit)
        assert_eq!(result.num_trades, 2);

        // With no costs, should get close to market return
        // Entry at 100, exit at 120 = 20% return
        // But exit happens on day when signal turns 0, at that day's price (120)
        // Actually, we enter at index 0 (price 100), exit at index 4 (price 120)
        let expected_return = (120.0 - 100.0) / 100.0;
        assert!(
            (result.total_return - expected_return).abs() < 0.01,
            "Expected ~20% return, got {:.4}",
            result.total_return
        );

        // Win rate should be 1.0 (100%) - one winning trade
        assert_eq!(result.win_rate, 1.0);

        // Profit factor should be infinity (all winning, no losing)
        assert!(result.profit_factor.is_infinite());
    }

    #[test]
    fn test_run_vectorized_backtest_alternating_signals_generate_expected_trades() {
        // Price series
        let prices = vec![100.0, 105.0, 110.0, 100.0, 95.0, 105.0];

        // Alternating signal: buy, hold, sell, buy, hold, sell
        // Signal > 0 = long, signal <= 0 = flat
        let signals = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0];

        let config = VectorizedBacktestConfig {
            initial_cash: 100_000.0,
            commission_bps: 0.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Two complete round-trips: 4 trades (2 entries + 2 exits)
        assert_eq!(result.num_trades, 4);

        // Trade 1: Buy at 100 (index 0), Sell at 110 (index 2) = +10%
        // Trade 2: Buy at 100 (index 3), Sell at 105 (index 5) = +5%
        // Both trades are winners
        assert!(result.total_return > 0.0);
        assert_eq!(result.win_rate, 1.0);
    }

    #[test]
    fn test_run_vectorized_backtest_alternating_with_loss() {
        // Price series designed to have one win and one loss
        let prices = vec![100.0, 110.0, 120.0, 100.0, 90.0, 80.0];

        // Trade 1: buy at 100, sell at 120 (profit)
        // Trade 2: buy at 100, sell at 80 (loss)
        let signals = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0];

        let config = VectorizedBacktestConfig {
            initial_cash: 100_000.0,
            commission_bps: 0.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result = run_vectorized_backtest(&prices, &signals, &config);

        assert_eq!(result.num_trades, 4);

        // 50% win rate (1 win, 1 loss)
        assert_eq!(result.win_rate, 0.5);

        // Profit factor should be > 1 (win was bigger: 20% vs 20% loss... actually let's check)
        // Trade 1: 100 -> 120 = 20% gain = 20,000 on 100k
        // Trade 2: After trade 1, we have ~120k. Buy at 100, sell at 80 = 20% loss
        // Gross profit = 20k, Gross loss = 20% of 120k = 24k... Actually the math is more complex
        // With position sizing, trade 2 starts with different cash
        // Trade 1: 100k -> buy at 100, sell at 120. Profit = (120-100)*qty
        //   qty = 100k / 100 = 1000 shares
        //   profit = (120-100) * 1000 = 20,000
        //   cash after = 120,000
        // Trade 2: 120k -> buy at 100, sell at 80
        //   qty = 120k / 100 = 1200 shares
        //   loss = (80-100) * 1200 = -24,000
        //   cash after = 96,000
        // Gross profit = 20,000, gross loss = 24,000
        // Profit factor = 20000 / 24000 = 0.833...
        assert!(result.profit_factor < 1.0, "Profit factor should be < 1 due to larger loss");
    }

    #[test]
    fn test_run_vectorized_backtest_all_flat_signals() {
        let prices = vec![100.0, 110.0, 120.0];
        let signals = vec![0.0, 0.0, 0.0]; // Never go long

        let config = VectorizedBacktestConfig::new(100_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // No trades since we never have a positive signal
        assert_eq!(result.num_trades, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_run_vectorized_backtest_single_long_bar() {
        let prices = vec![100.0];
        let signals = vec![1.0];

        let config = VectorizedBacktestConfig::new(100_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Entry only, no exit (single bar)
        assert_eq!(result.num_trades, 1);
        // No complete trades, so return is mark-to-market based
    }

    #[test]
    fn test_run_vectorized_backtest_slippage_works_against_trader() {
        // Same trade scenario, different slippage
        let prices = vec![100.0, 120.0];
        let signals = vec![1.0, 0.0]; // Buy then sell

        // Zero slippage config
        let config_zero = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 0.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        // High slippage config (100 bps = 1%)
        let config_high = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 0.0,
            slippage_bps: 100.0, // 1% slippage
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result_zero = run_vectorized_backtest(&prices, &signals, &config_zero);
        let result_high = run_vectorized_backtest(&prices, &signals, &config_high);

        // Higher slippage should result in lower return
        assert!(
            result_zero.total_return > result_high.total_return,
            "Zero slippage return ({:.4}) should be greater than high slippage ({:.4})",
            result_zero.total_return,
            result_high.total_return
        );

        // With 1% slippage:
        // Buy at 100 * 1.01 = 101
        // Sell at 120 * 0.99 = 118.8
        // Return = (118.8 - 101) / 101 = 17.6%
        // Without slippage: (120 - 100) / 100 = 20%
        assert!(result_high.total_return < 0.20);
        assert!(result_high.total_return > 0.15); // Still profitable
    }

    #[test]
    fn test_run_vectorized_backtest_invalid_prices_skipped() {
        let prices = vec![100.0, 0.0, 120.0, f64::NAN, 130.0];
        let signals = vec![1.0, 1.0, 1.0, 1.0, 0.0];

        let config = VectorizedBacktestConfig::new(10_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Should still process valid prices and generate trades
        assert!(result.num_trades > 0);
    }

    #[test]
    fn test_run_vectorized_backtest_commission_reduces_returns() {
        let prices = vec![100.0, 120.0];
        let signals = vec![1.0, 0.0];

        // Zero commission
        let config_zero = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 0.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        // High commission (50 bps = 0.5%)
        let config_high = VectorizedBacktestConfig {
            initial_cash: 10_000.0,
            commission_bps: 50.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let result_zero = run_vectorized_backtest(&prices, &signals, &config_zero);
        let result_high = run_vectorized_backtest(&prices, &signals, &config_high);

        assert!(
            result_zero.total_return > result_high.total_return,
            "Higher commission should reduce returns"
        );
    }

    #[test]
    fn test_run_vectorized_backtest_metrics_calculated() {
        // Longer series to get meaningful metrics
        let prices = vec![
            100.0, 102.0, 101.0, 105.0, 103.0, 107.0, 104.0, 110.0, 108.0, 115.0,
        ];
        let signals = vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0];

        let config = VectorizedBacktestConfig::new(100_000.0);

        let result = run_vectorized_backtest(&prices, &signals, &config);

        // Check that metrics are calculated (not default zeros)
        assert!(result.total_return != 0.0);
        assert!(result.max_drawdown <= 0.0); // Drawdown is negative or zero
        // Sharpe, Sortino, Calmar should have values
    }

    // =========================================================================
    // Tests for run_parallel_vectorized_backtests function
    // =========================================================================

    #[test]
    fn test_run_parallel_vectorized_backtests_empty_batch() {
        let prices = vec![100.0, 110.0, 120.0];
        let signals_batch: Vec<Vec<f64>> = vec![];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config);

        assert!(results.is_empty());
    }

    #[test]
    fn test_run_parallel_vectorized_backtests_single_signal() {
        let prices = vec![100.0, 120.0];
        let signals_batch = vec![vec![1.0, 0.0]];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].num_trades, 2);
    }

    #[test]
    fn test_run_parallel_vectorized_backtests_multiple_signals() {
        let prices = vec![100.0, 105.0, 102.0, 108.0, 106.0, 112.0];
        let signals_batch = vec![
            vec![1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            vec![0.0, 1.0, 1.0, 1.0, 0.0, 0.0],
            vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
        ];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config);

        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_run_parallel_vs_sequential_results_match() {
        let prices = vec![100.0, 105.0, 102.0, 108.0, 106.0, 112.0, 110.0, 115.0];
        let signals_batch = vec![
            vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            vec![0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0],
            vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
            vec![1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0],
        ];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let parallel_results =
            run_parallel_vectorized_backtests(&prices, &signals_batch, config.clone());
        let sequential_results =
            run_sequential_vectorized_backtests(&prices, &signals_batch, &config);

        assert_eq!(parallel_results.len(), sequential_results.len());

        for (i, (par, seq)) in parallel_results.iter().zip(sequential_results.iter()).enumerate() {
            assert!(
                (par.total_return - seq.total_return).abs() < 1e-10,
                "Signal {}: total_return mismatch: par={}, seq={}",
                i,
                par.total_return,
                seq.total_return
            );
            assert!(
                (par.sharpe_ratio - seq.sharpe_ratio).abs() < 1e-10,
                "Signal {}: sharpe_ratio mismatch",
                i
            );
            assert!(
                (par.sortino_ratio - seq.sortino_ratio).abs() < 1e-10,
                "Signal {}: sortino_ratio mismatch",
                i
            );
            assert!(
                (par.max_drawdown - seq.max_drawdown).abs() < 1e-10,
                "Signal {}: max_drawdown mismatch",
                i
            );
            assert!(
                (par.calmar_ratio - seq.calmar_ratio).abs() < 1e-10,
                "Signal {}: calmar_ratio mismatch",
                i
            );
            assert!(
                (par.win_rate - seq.win_rate).abs() < 1e-10,
                "Signal {}: win_rate mismatch",
                i
            );
            assert_eq!(par.num_trades, seq.num_trades, "Signal {}: num_trades mismatch", i);
        }
    }

    #[test]
    fn test_run_parallel_backtests_100_signal_variations() {
        let prices: Vec<f64> = (0..100).map(|i| 100.0 + (i as f64) * 0.5).collect();

        let mut signals_batch: Vec<Vec<f64>> = Vec::with_capacity(100);
        for seed in 0..100 {
            let signals: Vec<f64> = (0..100)
                .map(|i| {
                    if (i + seed) % 3 == 0 {
                        1.0
                    } else if (i + seed) % 5 == 0 {
                        0.0
                    } else {
                        ((i + seed) % 2) as f64
                    }
                })
                .collect();
            signals_batch.push(signals);
        }

        let config = VectorizedBacktestConfig::new(1_000_000.0);

        let parallel_results =
            run_parallel_vectorized_backtests(&prices, &signals_batch, config.clone());
        let sequential_results =
            run_sequential_vectorized_backtests(&prices, &signals_batch, &config);

        assert_eq!(parallel_results.len(), 100);
        assert_eq!(sequential_results.len(), 100);

        for (i, (par, seq)) in parallel_results.iter().zip(sequential_results.iter()).enumerate() {
            assert!(
                (par.total_return - seq.total_return).abs() < 1e-9,
                "Signal {}: results don't match",
                i
            );
            assert_eq!(par.num_trades, seq.num_trades, "Signal {}: trade count mismatch", i);
        }
    }

    #[test]
    fn test_run_parallel_backtests_preserves_order() {
        let prices = vec![100.0, 110.0, 105.0, 115.0, 120.0];

        let signals_batch: Vec<Vec<f64>> = (0..10)
            .map(|i| {
                prices.iter().map(|_| if i % 2 == 0 { 1.0 } else { 0.0 }).collect()
            })
            .collect();

        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config.clone());

        for i in 0..10 {
            let single_result = run_vectorized_backtest(&prices, &signals_batch[i], &config);
            assert!(
                (results[i].total_return - single_result.total_return).abs() < 1e-10,
                "Order not preserved at index {}",
                i
            );
        }
    }

    #[test]
    fn test_run_parallel_backtests_different_signal_lengths() {
        let prices = vec![100.0, 110.0, 120.0, 130.0, 140.0];
        let signals_batch = vec![
            vec![1.0, 1.0, 1.0, 1.0, 0.0],
            vec![1.0, 0.0],
            vec![1.0, 1.0, 0.0],
        ];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_parallel_vectorized_backtests(&prices, &signals_batch, config);

        assert_eq!(results.len(), 3);
        assert_eq!(results[0].num_trades, 2);
        assert_eq!(results[1].num_trades, 0);
        assert_eq!(results[2].num_trades, 0);
    }

    #[test]
    fn test_run_sequential_backtests_basic() {
        let prices = vec![100.0, 120.0];
        let signals_batch = vec![vec![1.0, 0.0], vec![0.0, 0.0]];
        let config = VectorizedBacktestConfig::new(100_000.0);

        let results = run_sequential_vectorized_backtests(&prices, &signals_batch, &config);

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].num_trades, 2);
        assert_eq!(results[1].num_trades, 0);
    }

    #[test]
    fn test_run_parallel_backtests_with_various_configs() {
        let prices = vec![100.0, 105.0, 103.0, 108.0, 106.0, 112.0];
        let signals_batch = vec![
            vec![1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
        ];

        let config_low_cost = VectorizedBacktestConfig {
            initial_cash: 100_000.0,
            commission_bps: 0.0,
            slippage_bps: 0.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let config_high_cost = VectorizedBacktestConfig {
            initial_cash: 100_000.0,
            commission_bps: 50.0,
            slippage_bps: 50.0,
            annualization_days: 252,
            fidelity: crate::config::BacktestFidelity::DailyBars,
        };

        let results_low =
            run_parallel_vectorized_backtests(&prices, &signals_batch, config_low_cost);
        let results_high =
            run_parallel_vectorized_backtests(&prices, &signals_batch, config_high_cost);

        for i in 0..2 {
            assert!(
                results_low[i].total_return >= results_high[i].total_return,
                "Low cost should have higher or equal returns"
            );
        }
    }
}
