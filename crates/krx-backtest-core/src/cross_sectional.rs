//! Cross-sectional backtest results for Korean stocks (KOSPI/KOSDAQ).
//!
//! This module provides the `CrossSectionalResult` struct for storing results
//! from cross-sectional/ranking backtests that evaluate multiple assets
//! simultaneously at each timestamp.
//!
//! # Cross-Sectional vs Vectorized Backtests
//!
//! | Aspect | Vectorized | Cross-Sectional |
//! |--------|------------|-----------------|
//! | Assets | Single asset | Multiple assets (universe) |
//! | Strategy | Time-series signals | Relative ranking/selection |
//! | Example | SMA crossover on Samsung | Top 10 momentum stocks |
//! | Returns | Per-asset daily returns | Portfolio daily returns |
//!
//! # Korean Market Specifics
//!
//! - Uses **252 trading days per year** for annualization
//! - Supports **현물 거래 (spot trading)** only: 매수 (buy) then 매도 (sell)
//! - No 공매도 (short selling) or 신용거래 (margin trading)
//! - All monetary values in KRW
//!
//! # Examples
//!
//! ```
//! use krx_backtest_core::CrossSectionalResult;
//!
//! // Create a result from a momentum backtest
//! let result = CrossSectionalResult {
//!     total_return: 0.35,       // 35% total return
//!     sharpe_ratio: 1.2,        // Good risk-adjusted return
//!     sortino_ratio: 1.8,       // Excellent downside-adjusted return
//!     max_drawdown: -0.12,      // 12% max drawdown
//!     calmar_ratio: 2.92,       // 0.35 / 0.12 = 2.92
//!     win_rate: 0.58,           // 58% of trades profitable
//!     profit_factor: 1.6,       // Good profit factor
//!     daily_returns: vec![0.01, -0.005, 0.02, 0.008, -0.003],
//!     num_trades: 150,          // 150 round-trip trades
//! };
//!
//! assert!(result.is_profitable());
//! assert_eq!(result.daily_returns.len(), 5);
//! ```

use pyo3::prelude::*;
use std::fmt;

/// Result from a cross-sectional (ranking) backtest.
///
/// This struct contains all performance metrics from a cross-sectional backtest
/// that evaluates multiple assets at each timestamp, selecting top-ranked
/// assets based on a scoring/ranking signal.
///
/// # Fields
///
/// ## Performance Metrics
/// - `total_return`: Total cumulative return as a decimal (e.g., 0.35 = 35%)
/// - `sharpe_ratio`: Annualized Sharpe ratio (excess return / volatility)
/// - `sortino_ratio`: Sortino ratio (uses downside deviation only)
/// - `max_drawdown`: Maximum drawdown as a negative decimal (e.g., -0.12 = -12%)
/// - `calmar_ratio`: Total return / |max_drawdown|
/// - `win_rate`: Percentage of winning trades as decimal (e.g., 0.58 = 58%)
/// - `profit_factor`: Gross profit / Gross loss (> 1 is profitable)
///
/// ## Trade Information
/// - `daily_returns`: Vector of daily portfolio returns for equity curve reconstruction
/// - `num_trades`: Total number of completed round-trip trades
///
/// # PyO3 Integration
///
/// This struct is exposed to Python via PyO3 with read-only access to all fields.
/// Use `#[pyo3(get)]` on each field to enable Python attribute access.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::CrossSectionalResult;
///
/// // Default result (all zeros)
/// let default_result = CrossSectionalResult::default();
/// assert_eq!(default_result.num_trades, 0);
/// assert!(default_result.daily_returns.is_empty());
///
/// // Create with specific values
/// let result = CrossSectionalResult::new(
///     0.25,           // total_return
///     1.5,            // sharpe_ratio
///     2.0,            // sortino_ratio
///     -0.10,          // max_drawdown
///     2.5,            // calmar_ratio
///     0.55,           // win_rate
///     1.4,            // profit_factor
///     vec![0.01, 0.02, -0.01], // daily_returns
///     100,            // num_trades
/// );
///
/// assert!(result.is_profitable());
/// assert!(result.has_positive_sharpe());
/// ```
#[pyclass]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrossSectionalResult {
    /// Total cumulative return as a decimal (e.g., 0.35 = 35% return).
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

    /// Maximum drawdown as a negative decimal (e.g., -0.12 = -12% drawdown).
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

    /// Win rate as a decimal (e.g., 0.58 = 58% winning trades).
    #[pyo3(get)]
    pub win_rate: f64,

    /// Profit factor: gross profit divided by gross loss.
    ///
    /// - profit_factor > 1.0: Strategy is profitable overall
    /// - profit_factor = 1.0: Break-even
    /// - profit_factor < 1.0: Strategy is losing money
    #[pyo3(get)]
    pub profit_factor: f64,

    /// Daily portfolio returns for equity curve reconstruction.
    ///
    /// Each element represents the percentage change in portfolio value
    /// from the previous day (e.g., 0.01 = 1% daily return).
    /// 
    /// This vector allows:
    /// - Equity curve reconstruction: cumulative product of (1 + returns)
    /// - Custom metric calculation (e.g., rolling Sharpe)
    /// - Visualization of portfolio performance over time
    #[pyo3(get)]
    pub daily_returns: Vec<f64>,

    /// Total number of completed round-trip trades.
    ///
    /// A round-trip trade consists of:
    /// 1. 매수 (Buy): Open a position
    /// 2. 매도 (Sell): Close the position
    #[pyo3(get)]
    pub num_trades: u32,
}

impl CrossSectionalResult {
    /// Creates a new `CrossSectionalResult` with all specified values.
    ///
    /// # Arguments
    ///
    /// * `total_return` - Total cumulative return as decimal
    /// * `sharpe_ratio` - Annualized Sharpe ratio
    /// * `sortino_ratio` - Sortino ratio
    /// * `max_drawdown` - Maximum drawdown (negative value)
    /// * `calmar_ratio` - Calmar ratio
    /// * `win_rate` - Win rate as decimal
    /// * `profit_factor` - Profit factor
    /// * `daily_returns` - Vector of daily returns
    /// * `num_trades` - Number of round-trip trades
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let result = CrossSectionalResult::new(
    ///     0.25, 1.5, 2.0, -0.10, 2.5, 0.55, 1.4,
    ///     vec![0.01, 0.02, -0.01],
    ///     100,
    /// );
    /// assert_eq!(result.total_return, 0.25);
    /// ```
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn new(
        total_return: f64,
        sharpe_ratio: f64,
        sortino_ratio: f64,
        max_drawdown: f64,
        calmar_ratio: f64,
        win_rate: f64,
        profit_factor: f64,
        daily_returns: Vec<f64>,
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
            daily_returns,
            num_trades,
        }
    }

    /// Creates an empty result with default values.
    ///
    /// All numeric fields are set to 0.0 or 0, and `daily_returns` is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let empty = CrossSectionalResult::empty();
    /// assert_eq!(empty.num_trades, 0);
    /// assert!(empty.daily_returns.is_empty());
    /// ```
    #[inline]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Returns `true` if the strategy had a positive total return.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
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
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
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
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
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
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let result = CrossSectionalResult::default();
    /// assert!(result.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.num_trades == 0
    }

    /// Returns the number of trading days in the backtest.
    ///
    /// This is the length of the `daily_returns` vector.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// assert_eq!(result.trading_days(), 0);
    ///
    /// result.daily_returns = vec![0.01, 0.02, -0.005, 0.01];
    /// assert_eq!(result.trading_days(), 4);
    /// ```
    #[inline]
    pub fn trading_days(&self) -> usize {
        self.daily_returns.len()
    }

    /// Returns the win rate as a percentage (0-100).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// result.win_rate = 0.58;
    /// assert!((result.win_rate_percent() - 58.0).abs() < 1e-10);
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
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// result.total_return = 0.35;
    /// assert!((result.total_return_percent() - 35.0).abs() < 1e-10);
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
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// result.max_drawdown = -0.12;
    /// assert!((result.max_drawdown_percent() - 12.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn max_drawdown_percent(&self) -> f64 {
        self.max_drawdown.abs() * 100.0
    }

    /// Computes the cumulative returns from daily returns.
    ///
    /// The equity curve starts at 1.0 (representing 100% of initial capital)
    /// and each subsequent value is the cumulative product of (1 + daily_return).
    ///
    /// # Returns
    ///
    /// A vector of cumulative return values. Length is `daily_returns.len() + 1`
    /// where the first element is always 1.0.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// result.daily_returns = vec![0.10, -0.05, 0.08]; // +10%, -5%, +8%
    ///
    /// let equity = result.equity_curve();
    /// assert_eq!(equity.len(), 4);
    /// assert!((equity[0] - 1.0).abs() < 1e-10);      // Start at 1.0
    /// assert!((equity[1] - 1.10).abs() < 1e-10);     // 1.0 * 1.10 = 1.10
    /// assert!((equity[2] - 1.045).abs() < 1e-10);    // 1.10 * 0.95 = 1.045
    /// assert!((equity[3] - 1.1286).abs() < 1e-4);    // 1.045 * 1.08 = 1.1286
    /// ```
    #[inline]
    pub fn equity_curve(&self) -> Vec<f64> {
        let mut curve = Vec::with_capacity(self.daily_returns.len() + 1);
        curve.push(1.0);
        
        for &ret in &self.daily_returns {
            let prev = *curve.last().unwrap();
            curve.push(prev * (1.0 + ret));
        }
        
        curve
    }

    /// Computes the average daily return.
    ///
    /// # Returns
    ///
    /// The arithmetic mean of daily returns, or 0.0 if no returns.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::CrossSectionalResult;
    ///
    /// let mut result = CrossSectionalResult::default();
    /// result.daily_returns = vec![0.01, 0.02, -0.01, 0.02];
    ///
    /// let avg = result.avg_daily_return();
    /// assert!((avg - 0.01).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn avg_daily_return(&self) -> f64 {
        if self.daily_returns.is_empty() {
            return 0.0;
        }
        self.daily_returns.iter().sum::<f64>() / self.daily_returns.len() as f64
    }
}

/// PyO3 methods for Python integration.
#[pymethods]
impl CrossSectionalResult {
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
        daily_returns=None,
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
        daily_returns: Option<Vec<f64>>,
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
            daily_returns: daily_returns.unwrap_or_default(),
            num_trades,
        }
    }

    /// Returns a string representation for Python.
    fn __repr__(&self) -> String {
        format!(
            "CrossSectionalResult(total_return={:.4}, sharpe={:.2}, max_dd={:.2}%, trades={}, days={})",
            self.total_return,
            self.sharpe_ratio,
            self.max_drawdown_percent(),
            self.num_trades,
            self.trading_days()
        )
    }

    /// Returns the formatted string for Python str().
    fn __str__(&self) -> String {
        format!("{}", self)
    }
}

impl fmt::Display for CrossSectionalResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "==============================================")?;
        writeln!(f, "     CROSS-SECTIONAL BACKTEST RESULTS")?;
        writeln!(f, "==============================================")?;
        writeln!(f)?;
        writeln!(f, "Returns")?;
        writeln!(f, "   Total Return:    {:>+10.2}%", self.total_return_percent())?;
        writeln!(f, "   Avg Daily:       {:>+10.4}%", self.avg_daily_return() * 100.0)?;
        writeln!(f)?;
        writeln!(f, "Risk-Adjusted")?;
        writeln!(f, "   Sharpe Ratio:    {:>10.2}", self.sharpe_ratio)?;
        writeln!(f, "   Sortino Ratio:   {:>10.2}", self.sortino_ratio)?;
        writeln!(f, "   Calmar Ratio:    {:>10.2}", self.calmar_ratio)?;
        writeln!(f)?;
        writeln!(f, "Risk")?;
        writeln!(f, "   Max Drawdown:    {:>10.2}%", self.max_drawdown_percent())?;
        writeln!(f)?;
        writeln!(f, "Trading")?;
        writeln!(f, "   Trades:          {:>10}", self.num_trades)?;
        writeln!(f, "   Trading Days:    {:>10}", self.trading_days())?;
        writeln!(f, "   Win Rate:        {:>10.1}%", self.win_rate_percent())?;
        writeln!(f, "   Profit Factor:   {:>10.2}", self.profit_factor)?;
        writeln!(f)?;
        writeln!(f, "==============================================")?;
        Ok(())
    }
}

// ============================================================================
// Cross-Sectional Ranking Backtest Function
// ============================================================================

use ndarray::Array2;
use crate::config::CrossSectionalConfig;
use crate::ranking::top_k_indices;

/// Runs a cross-sectional ranking backtest for Korean stocks.
///
/// This implements a long-only (현물 거래) momentum strategy that:
/// 1. Ranks all assets at each timestamp by the provided rankings
/// 2. Selects the top `long_pct` fraction of assets
/// 3. Equal-weights the portfolio among selected assets
/// 4. Rebalances daily, applying transaction costs on sells only
///
/// # Arguments
/// * `prices` - 2D array of prices [n_days x n_assets]
/// * `rankings` - 2D array of ranking scores [n_days x n_assets] (higher = better)
/// * `long_pct` - Fraction of assets to hold long (e.g., 0.1 = top 10%)
/// * `config` - Backtest configuration
///
/// # Returns
/// CrossSectionalResult with all performance metrics
///
/// # Korean Market Features
///
/// - **현물 거래 (Spot Trading)**: Only supports long positions (매수/매도)
/// - **거래세 (Transaction Tax)**: 0.15% tax applied on sells (as of 2024)
/// - **Commission**: Applied to both buys and sells
/// - **Slippage**: Applied to both buys and sells
///
/// # Examples
///
/// ```
/// use ndarray::array;
/// use krx_backtest_core::config::CrossSectionalConfig;
/// use krx_backtest_core::cross_sectional::run_ranking_backtest;
///
/// let prices = array![
///     [100.0, 200.0],
///     [105.0, 195.0],
///     [110.0, 190.0],
/// ];
/// let rankings = array![
///     [1.0, 2.0],  // Asset 1 ranked higher
///     [2.0, 1.0],  // Asset 0 ranked higher
///     [1.0, 2.0],  // Asset 1 ranked higher
/// ];
///
/// let config = CrossSectionalConfig::default();
/// let result = run_ranking_backtest(&prices, &rankings, 0.5, &config);
///
/// assert_eq!(result.daily_returns.len(), 3);
/// ```
pub fn run_ranking_backtest(
    prices: &Array2<f64>,
    rankings: &Array2<f64>,
    long_pct: f64,
    config: &CrossSectionalConfig,
) -> CrossSectionalResult {
    let (n_days, n_assets) = prices.dim();

    if n_days == 0 || n_assets == 0 {
        return CrossSectionalResult::empty();
    }
    if rankings.dim() != (n_days, n_assets) {
        return CrossSectionalResult::empty();
    }

    let k = ((n_assets as f64) * long_pct).ceil() as usize;
    let k = k.max(1).min(n_assets);

    let mut cash = config.initial_cash;
    let mut positions: Vec<f64> = vec![0.0; n_assets];
    let mut daily_returns = Vec::with_capacity(n_days);
    let mut num_trades = 0u32;
    let mut prev_portfolio_value = cash;

    let slippage_mult = config.slippage_bps / 10000.0;
    let commission_rate = config.commission_bps / 10000.0;
    // Korean transaction tax (거래세): 0.15% on sells as of 2024
    let sell_tax_rate = 0.0015;

    for day in 0..n_days {
        let day_rankings: Vec<f64> = rankings.row(day).to_vec();
        let day_prices: Vec<f64> = prices.row(day).to_vec();

        let selected = top_k_indices(&day_rankings, k);
        let selected_set: std::collections::HashSet<usize> = selected.iter().cloned().collect();

        for asset in 0..n_assets {
            if positions[asset] > 0.0 && !selected_set.contains(&asset) {
                let price = day_prices[asset];
                if price > 0.0 && !price.is_nan() {
                    let sell_price = price * (1.0 - slippage_mult);
                    let proceeds = positions[asset] * sell_price;
                    let commission = proceeds * commission_rate;
                    let tax = proceeds * sell_tax_rate;
                    cash += proceeds - commission - tax;
                    positions[asset] = 0.0;
                    num_trades += 1;
                }
            }
        }

        let positions_to_buy: Vec<usize> = selected
            .iter()
            .filter(|&&a| positions[a] == 0.0)
            .cloned()
            .collect();

        if !positions_to_buy.is_empty() {
            let cash_per_position = cash / positions_to_buy.len() as f64;
            for asset in positions_to_buy {
                let price = day_prices[asset];
                if price > 0.0 && !price.is_nan() {
                    let buy_price = price * (1.0 + slippage_mult);
                    let shares = (cash_per_position * (1.0 - commission_rate)) / buy_price;
                    if shares > 0.0 {
                        positions[asset] = shares;
                        let cost = shares * buy_price;
                        let commission = cost * commission_rate;
                        cash -= cost + commission;
                        num_trades += 1;
                    }
                }
            }
        }

        let position_value: f64 = positions
            .iter()
            .zip(day_prices.iter())
            .map(|(&shares, &price)| {
                if price.is_nan() || price <= 0.0 {
                    0.0
                } else {
                    shares * price
                }
            })
            .sum();
        let portfolio_value = cash + position_value;

        let daily_return = if prev_portfolio_value > 0.0 {
            (portfolio_value - prev_portfolio_value) / prev_portfolio_value
        } else {
            0.0
        };
        daily_returns.push(daily_return);
        prev_portfolio_value = portfolio_value;
    }

    let total_return = daily_returns.iter().fold(1.0, |acc, &r| acc * (1.0 + r)) - 1.0;

    let equity_curve: Vec<f64> = daily_returns
        .iter()
        .scan(1.0, |acc, &r| {
            *acc *= 1.0 + r;
            Some(*acc)
        })
        .collect();

    let sharpe = crate::metrics::calculate_sharpe_ratio(&daily_returns, 0.03, 252);
    let sortino = crate::metrics::calculate_sortino_ratio(&daily_returns, 0.03, 252);
    let max_dd = crate::metrics::compute_max_drawdown(&equity_curve);
    let calmar = crate::metrics::calculate_calmar_ratio(total_return, max_dd);

    let wins = daily_returns.iter().filter(|&&r| r > 0.0).count();
    let win_rate = if daily_returns.is_empty() {
        0.0
    } else {
        wins as f64 / daily_returns.len() as f64
    };

    let gains: f64 = daily_returns.iter().filter(|&&r| r > 0.0).sum();
    let losses: f64 = daily_returns
        .iter()
        .filter(|&&r| r < 0.0)
        .map(|r| r.abs())
        .sum();
    let profit_factor = if losses > 0.0 { gains / losses } else { 0.0 };

    CrossSectionalResult::new(
        total_return,
        sharpe,
        sortino,
        max_dd,
        calmar,
        win_rate,
        profit_factor,
        daily_returns,
        num_trades,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================================
    // Constructor tests
    // ============================================================================

    #[test]
    fn test_cross_sectional_result_default() {
        let result = CrossSectionalResult::default();
        assert_eq!(result.total_return, 0.0);
        assert_eq!(result.sharpe_ratio, 0.0);
        assert_eq!(result.sortino_ratio, 0.0);
        assert_eq!(result.max_drawdown, 0.0);
        assert_eq!(result.calmar_ratio, 0.0);
        assert_eq!(result.win_rate, 0.0);
        assert_eq!(result.profit_factor, 0.0);
        assert!(result.daily_returns.is_empty());
        assert_eq!(result.num_trades, 0);
    }

    #[test]
    fn test_cross_sectional_result_new() {
        let returns = vec![0.01, 0.02, -0.01];
        let result = CrossSectionalResult::new(
            0.25, 1.5, 2.0, -0.10, 2.5, 0.55, 1.4,
            returns.clone(),
            100,
        );
        
        assert_eq!(result.total_return, 0.25);
        assert_eq!(result.sharpe_ratio, 1.5);
        assert_eq!(result.sortino_ratio, 2.0);
        assert_eq!(result.max_drawdown, -0.10);
        assert_eq!(result.calmar_ratio, 2.5);
        assert_eq!(result.win_rate, 0.55);
        assert_eq!(result.profit_factor, 1.4);
        assert_eq!(result.daily_returns, returns);
        assert_eq!(result.num_trades, 100);
    }

    #[test]
    fn test_cross_sectional_result_empty() {
        let result = CrossSectionalResult::empty();
        assert_eq!(result, CrossSectionalResult::default());
    }

    // ============================================================================
    // Predicate tests
    // ============================================================================

    #[test]
    fn test_is_profitable() {
        let mut result = CrossSectionalResult::default();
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
        let mut result = CrossSectionalResult::default();
        assert!(!result.has_positive_sharpe());

        result.sharpe_ratio = 1.5;
        assert!(result.has_positive_sharpe());

        result.sharpe_ratio = -0.5;
        assert!(!result.has_positive_sharpe());
    }

    #[test]
    fn test_has_positive_profit_factor() {
        let mut result = CrossSectionalResult::default();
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
        let result = CrossSectionalResult::default();
        assert!(result.is_empty());

        let mut result_with_trades = CrossSectionalResult::default();
        result_with_trades.num_trades = 10;
        assert!(!result_with_trades.is_empty());
    }

    // ============================================================================
    // Accessor tests
    // ============================================================================

    #[test]
    fn test_trading_days() {
        let mut result = CrossSectionalResult::default();
        assert_eq!(result.trading_days(), 0);

        result.daily_returns = vec![0.01, 0.02, -0.005, 0.01];
        assert_eq!(result.trading_days(), 4);
    }

    #[test]
    fn test_win_rate_percent() {
        let mut result = CrossSectionalResult::default();
        result.win_rate = 0.58;
        assert!((result.win_rate_percent() - 58.0).abs() < 1e-10);

        result.win_rate = 0.0;
        assert!((result.win_rate_percent() - 0.0).abs() < 1e-10);

        result.win_rate = 1.0;
        assert!((result.win_rate_percent() - 100.0).abs() < 1e-10);
    }

    #[test]
    fn test_total_return_percent() {
        let mut result = CrossSectionalResult::default();
        result.total_return = 0.35;
        assert!((result.total_return_percent() - 35.0).abs() < 1e-10);

        result.total_return = -0.15;
        assert!((result.total_return_percent() - (-15.0)).abs() < 1e-10);
    }

    #[test]
    fn test_max_drawdown_percent() {
        let mut result = CrossSectionalResult::default();
        result.max_drawdown = -0.12;
        assert!((result.max_drawdown_percent() - 12.0).abs() < 1e-10);

        result.max_drawdown = -0.05;
        assert!((result.max_drawdown_percent() - 5.0).abs() < 1e-10);
    }

    // ============================================================================
    // Equity curve tests
    // ============================================================================

    #[test]
    fn test_equity_curve_empty() {
        let result = CrossSectionalResult::default();
        let curve = result.equity_curve();
        assert_eq!(curve.len(), 1);
        assert!((curve[0] - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_equity_curve_basic() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.10, -0.05, 0.08]; // +10%, -5%, +8%

        let equity = result.equity_curve();
        assert_eq!(equity.len(), 4);
        assert!((equity[0] - 1.0).abs() < 1e-10);      // Start at 1.0
        assert!((equity[1] - 1.10).abs() < 1e-10);     // 1.0 * 1.10 = 1.10
        assert!((equity[2] - 1.045).abs() < 1e-10);    // 1.10 * 0.95 = 1.045
        assert!((equity[3] - 1.1286).abs() < 1e-4);    // 1.045 * 1.08 = 1.1286
    }

    #[test]
    fn test_equity_curve_all_positive() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, 0.02, 0.01, 0.02]; // All positive

        let equity = result.equity_curve();
        assert_eq!(equity.len(), 5);
        
        // Should be monotonically increasing
        for i in 1..equity.len() {
            assert!(equity[i] > equity[i-1]);
        }
    }

    #[test]
    fn test_equity_curve_all_negative() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![-0.01, -0.02, -0.01]; // All negative

        let equity = result.equity_curve();
        assert_eq!(equity.len(), 4);
        
        // Should be monotonically decreasing
        for i in 1..equity.len() {
            assert!(equity[i] < equity[i-1]);
        }
    }

    // ============================================================================
    // Average daily return tests
    // ============================================================================

    #[test]
    fn test_avg_daily_return_empty() {
        let result = CrossSectionalResult::default();
        assert_eq!(result.avg_daily_return(), 0.0);
    }

    #[test]
    fn test_avg_daily_return_basic() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, 0.02, -0.01, 0.02]; // sum = 0.04, avg = 0.01

        let avg = result.avg_daily_return();
        assert!((avg - 0.01).abs() < 1e-10);
    }

    #[test]
    fn test_avg_daily_return_zero_sum() {
        let mut result = CrossSectionalResult::default();
        result.daily_returns = vec![0.01, -0.01, 0.02, -0.02];

        let avg = result.avg_daily_return();
        assert!((avg - 0.0).abs() < 1e-10);
    }

    // ============================================================================
    // Clone and PartialEq tests
    // ============================================================================

    #[test]
    fn test_clone() {
        let result = CrossSectionalResult::new(
            0.25, 1.5, 2.0, -0.10, 2.5, 0.55, 1.4,
            vec![0.01, 0.02, -0.01],
            100,
        );

        let cloned = result.clone();
        assert_eq!(result, cloned);
    }

    #[test]
    fn test_partial_eq() {
        let result1 = CrossSectionalResult::new(
            0.25, 1.5, 2.0, -0.10, 2.5, 0.55, 1.4,
            vec![0.01, 0.02, -0.01],
            100,
        );

        let result2 = result1.clone();
        assert_eq!(result1, result2);

        let mut result3 = result1.clone();
        result3.num_trades = 200;
        assert_ne!(result1, result3);
    }

    // ============================================================================
    // Display tests
    // ============================================================================

    #[test]
    fn test_debug() {
        let result = CrossSectionalResult::default();
        let debug_str = format!("{:?}", result);
        assert!(debug_str.contains("CrossSectionalResult"));
        assert!(debug_str.contains("total_return"));
        assert!(debug_str.contains("sharpe_ratio"));
    }

    #[test]
    fn test_display() {
        let result = CrossSectionalResult::new(
            0.35, 1.5, 2.0, -0.12, 2.92, 0.58, 1.6,
            vec![0.01, -0.005, 0.02, 0.008, -0.003],
            150,
        );

        let display_str = format!("{}", result);
        assert!(display_str.contains("CROSS-SECTIONAL BACKTEST RESULTS"));
        assert!(display_str.contains("Total Return:"));
        assert!(display_str.contains("35.00%"));
        assert!(display_str.contains("Sharpe Ratio:"));
        assert!(display_str.contains("1.50"));
        assert!(display_str.contains("Max Drawdown:"));
        assert!(display_str.contains("12.00%"));
        assert!(display_str.contains("Trades:"));
        assert!(display_str.contains("150"));
        assert!(display_str.contains("Trading Days:"));
        assert!(display_str.contains("5"));
        assert!(display_str.contains("Win Rate:"));
        assert!(display_str.contains("58.0%"));
    }

    // ============================================================================
    // Realistic scenario tests
    // ============================================================================

    #[test]
    fn test_realistic_momentum_backtest() {
        // Simulate a moderately successful momentum strategy
        let result = CrossSectionalResult {
            total_return: 0.45,        // 45% total return over period
            sharpe_ratio: 1.2,         // Above average Sharpe
            sortino_ratio: 1.8,        // Good downside protection
            max_drawdown: -0.15,       // 15% max drawdown
            calmar_ratio: 3.0,         // 0.45 / 0.15 = 3.0
            win_rate: 0.52,            // 52% win rate
            profit_factor: 1.4,        // Good profit factor
            daily_returns: vec![0.01; 252], // ~252 trading days
            num_trades: 120,           // ~10 trades per month
        };

        assert!(result.is_profitable());
        assert!(result.has_positive_sharpe());
        assert!(result.has_positive_profit_factor());
        assert!(!result.is_empty());
        assert_eq!(result.trading_days(), 252);
    }

    #[test]
    fn test_losing_strategy() {
        // Simulate a losing strategy
        let result = CrossSectionalResult {
            total_return: -0.20,       // -20% total return
            sharpe_ratio: -0.5,        // Negative Sharpe
            sortino_ratio: -0.3,       // Negative Sortino
            max_drawdown: -0.30,       // 30% max drawdown
            calmar_ratio: -0.67,       // Negative Calmar
            win_rate: 0.40,            // 40% win rate
            profit_factor: 0.70,       // Poor profit factor
            daily_returns: vec![-0.001; 200], // Consistent losses
            num_trades: 80,
        };

        assert!(!result.is_profitable());
        assert!(!result.has_positive_sharpe());
        assert!(!result.has_positive_profit_factor());
        assert!(!result.is_empty());
    }

    #[test]
    fn test_korean_market_scenario() {
        // Test with KOSPI momentum strategy characteristics
        let result = CrossSectionalResult {
            total_return: 0.25,        // 25% return
            sharpe_ratio: 0.95,        // Close to 1.0
            sortino_ratio: 1.3,        // Better than Sharpe due to positive skew
            max_drawdown: -0.18,       // 18% drawdown (reasonable for momentum)
            calmar_ratio: 1.39,        // 0.25 / 0.18 = 1.39
            win_rate: 0.48,            // Below 50% but profitable due to asymmetric gains
            profit_factor: 1.25,       // Winners bigger than losers
            daily_returns: vec![0.001; 252], // 252 Korean trading days
            num_trades: 240,           // ~20 trades per month (active strategy)
        };

        assert!(result.is_profitable());
        assert_eq!(result.trading_days(), 252);
        assert!((result.win_rate_percent() - 48.0).abs() < 1e-10);
    }

    #[test]
    fn test_run_ranking_backtest_basic() {
        use ndarray::array;

        let prices = array![
            [100.0, 200.0],
            [105.0, 195.0],
            [110.0, 190.0],
        ];
        let rankings = array![
            [1.0, 2.0],
            [2.0, 1.0],
            [1.0, 2.0],
        ];

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        assert_eq!(result.daily_returns.len(), 3);
        assert!(result.num_trades > 0);
    }

    #[test]
    fn test_run_ranking_backtest_empty_prices() {
        use ndarray::Array2;

        let prices: Array2<f64> = Array2::zeros((0, 0));
        let rankings: Array2<f64> = Array2::zeros((0, 0));

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        assert!(result.daily_returns.is_empty());
        assert_eq!(result.num_trades, 0);
    }

    #[test]
    fn test_run_ranking_backtest_mismatched_dimensions() {
        use ndarray::array;

        let prices = array![
            [100.0, 200.0],
            [105.0, 195.0],
        ];
        let rankings = array![
            [1.0, 2.0, 3.0],
            [2.0, 1.0, 3.0],
        ];

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        assert!(result.daily_returns.is_empty());
        assert_eq!(result.num_trades, 0);
    }

    #[test]
    fn test_run_ranking_backtest_single_asset() {
        use ndarray::array;

        let prices = array![
            [100.0],
            [105.0],
            [110.0],
        ];
        let rankings = array![
            [1.0],
            [1.0],
            [1.0],
        ];

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 1.0, &config);

        assert_eq!(result.daily_returns.len(), 3);
        assert!(result.num_trades >= 1);
    }

    #[test]
    fn test_run_ranking_backtest_handles_nan_prices() {
        use ndarray::array;

        let prices = array![
            [100.0, 200.0],
            [f64::NAN, 195.0],
            [110.0, 190.0],
        ];
        let rankings = array![
            [1.0, 2.0],
            [2.0, 1.0],
            [1.0, 2.0],
        ];

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        assert_eq!(result.daily_returns.len(), 3);
    }

    #[test]
    fn test_run_ranking_backtest_top_10_percent() {
        use ndarray::Array2;

        let n_days = 5;
        let n_assets = 10;
        let mut prices = Array2::<f64>::ones((n_days, n_assets)) * 100.0;
        let mut rankings = Array2::<f64>::zeros((n_days, n_assets));

        for day in 0..n_days {
            for asset in 0..n_assets {
                rankings[[day, asset]] = asset as f64;
                prices[[day, asset]] = 100.0 + (day as f64 * 0.5);
            }
        }

        let config = CrossSectionalConfig::default();
        let result = run_ranking_backtest(&prices, &rankings, 0.1, &config);

        assert_eq!(result.daily_returns.len(), n_days);
        assert!(result.num_trades >= 1);
    }

    #[test]
    fn test_run_ranking_backtest_transaction_costs_applied() {
        use ndarray::array;

        let prices = array![
            [100.0, 100.0],
            [100.0, 100.0],
        ];
        let rankings = array![
            [1.0, 2.0],
            [2.0, 1.0],
        ];

        let mut config = CrossSectionalConfig::default();
        config.commission_bps = 0.0;
        config.slippage_bps = 0.0;
        let result_no_costs = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        config.commission_bps = 50.0;
        config.slippage_bps = 50.0;
        let result_with_costs = run_ranking_backtest(&prices, &rankings, 0.5, &config);

        assert!(result_with_costs.total_return < result_no_costs.total_return);
    }
}
