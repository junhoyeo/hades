//! Portfolio management types for KRW-based Korean stock backtesting.
//!
//! This module provides the [`Position`] struct for tracking individual stock positions
//! and the [`KrwPortfolio`] struct for managing a complete portfolio during backtesting.
//! All monetary values are in KRW (Korean Won) as integers to avoid floating-point
//! precision issues common in financial calculations.
//!
//! # Korean Market Characteristics
//!
//! - All prices are in KRW (integer values, no decimal places)
//! - This framework supports **spot trading (현물 거래)** only:
//!   - 매수 (Buy): Purchase shares with cash to open a position
//!   - 매도 (Sell): Sell shares you own to close a position
//! - **NOT supported**: 공매도 (short selling), 신용거래 (margin trading)
//!
//! # SPOT BUY ONLY Constraint (현물 매수 전용)
//!
//! **CRITICAL**: This portfolio implementation enforces SPOT BUY ONLY semantics:
//!
//! 1. **No negative holdings**: Position quantities (`qty`) must always be >= 0.
//!    - `execute_entry()` only creates/adds to positions (never negative)
//!    - `execute_exit()` only reduces positions (capped at current holding)
//!    - `remove_shares()` is capped to prevent negative quantities
//!
//! 2. **No borrowed cash / margin**: Portfolio cash must be >= 0 for any trade.
//!    - `execute_entry()` rejects orders that would exceed available cash
//!    - No margin or leverage is supported
//!
//! 3. **Sell only what you own**: Cannot sell shares you don't hold.
//!    - `execute_exit()` returns false for non-existent positions
//!    - `remove_shares()` caps sell quantity to current holding
//!
//! These constraints are intentional design decisions to match Korean retail
//! spot trading rules. Any code changes that would allow negative holdings
//! or cash overdraft would violate the fundamental contract of this module.
//!
//! # Example
//!
//! ```
//! use krx_backtest_core::portfolio::{Position, KrwPortfolio};
//!
//! // Create a portfolio with 100 million KRW initial cash
//! let mut portfolio = KrwPortfolio::new(100_000_000);
//! assert_eq!(portfolio.cash, 100_000_000);
//! assert_eq!(portfolio.position_count(), 0);
//!
//! // Create a new position by buying 100 shares at 50,000 KRW
//! let pos = Position::with_entry(100, 50_000);
//! assert_eq!(pos.qty(), 100);
//! assert_eq!(pos.avg_entry_price(), 50_000);
//!
//! // Calculate unrealized P&L if current price is 55,000 KRW
//! let unrealized = pos.unrealized_pnl(55_000);
//! assert_eq!(unrealized, 500_000); // (55,000 - 50,000) * 100 = 500,000 KRW profit
//!
//! // Calculate current market value
//! let market_val = pos.market_value(55_000);
//! assert_eq!(market_val, 5_500_000); // 55,000 * 100 = 5,500,000 KRW
//! ```

use std::collections::HashMap;

/// A single stock position in a portfolio.
///
/// Represents a holding of shares in a single stock, tracking quantity, average entry price,
/// and any realized P&L from partial exits. All monetary values are in KRW (Korean Won)
/// as i64 integers.
///
/// # Fields
///
/// - `qty`: Number of shares held. Positive values indicate long positions.
///   This framework only supports spot trading, so qty should always be >= 0.
/// - `avg_entry_price`: Volume-weighted average entry price in KRW. This is updated
///   when adding to the position and used to calculate unrealized P&L.
/// - `realized_pnl`: Cumulative realized profit/loss in KRW from partial position exits.
///   Updated when shares are sold.
///
/// # Korean Market Context
///
/// In Korean stock trading (현물 거래):
/// - 매수 (Buy): Increases qty, updates avg_entry_price
/// - 매도 (Sell): Decreases qty, updates realized_pnl based on exit price vs avg_entry_price
///
/// # Examples
///
/// ```
/// use krx_backtest_core::portfolio::Position;
///
/// // Empty position (no shares)
/// let empty = Position::new();
/// assert_eq!(empty.qty(), 0);
/// assert!(empty.is_empty());
///
/// // Position with initial entry
/// let pos = Position::with_entry(100, 70_000);
/// assert_eq!(pos.qty(), 100);
/// assert_eq!(pos.avg_entry_price(), 70_000);
/// assert_eq!(pos.realized_pnl(), 0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    /// Number of shares held (positive = long position).
    ///
    /// In spot trading (현물 거래), this should always be >= 0.
    pub qty: i64,

    /// Average entry price in KRW.
    ///
    /// This is the volume-weighted average cost basis per share.
    /// Used to calculate unrealized P&L when comparing to current market price.
    pub avg_entry_price: i64,

    /// Realized P&L from partial exits in KRW.
    ///
    /// Accumulated profit or loss from selling shares. Positive values indicate
    /// net profit from closed trades, negative values indicate net loss.
    pub realized_pnl: i64,
}

impl Position {
    /// Creates a new empty position with zero shares.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::new();
    /// assert_eq!(pos.qty(), 0);
    /// assert_eq!(pos.avg_entry_price(), 0);
    /// assert_eq!(pos.realized_pnl(), 0);
    /// assert!(pos.is_empty());
    /// ```
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a position with an initial entry.
    ///
    /// This is equivalent to buying `qty` shares at `price` KRW per share.
    ///
    /// # Arguments
    ///
    /// * `qty` - Number of shares to buy (should be positive for spot trading)
    /// * `price` - Entry price per share in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// // Buy 100 shares of Samsung at 70,000 KRW
    /// let pos = Position::with_entry(100, 70_000);
    /// assert_eq!(pos.qty(), 100);
    /// assert_eq!(pos.avg_entry_price(), 70_000);
    /// assert_eq!(pos.realized_pnl(), 0);
    ///
    /// // Total cost = 100 * 70,000 = 7,000,000 KRW
    /// assert_eq!(pos.total_cost(), 7_000_000);
    /// ```
    #[inline]
    pub fn with_entry(qty: i64, price: i64) -> Self {
        Self {
            qty,
            avg_entry_price: price,
            realized_pnl: 0,
        }
    }

    /// Returns the number of shares in this position.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(50, 100_000);
    /// assert_eq!(pos.qty(), 50);
    /// ```
    #[inline]
    pub fn qty(&self) -> i64 {
        self.qty
    }

    /// Returns the average entry price in KRW.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(50, 100_000);
    /// assert_eq!(pos.avg_entry_price(), 100_000);
    /// ```
    #[inline]
    pub fn avg_entry_price(&self) -> i64 {
        self.avg_entry_price
    }

    /// Returns the cumulative realized P&L in KRW.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::new();
    /// assert_eq!(pos.realized_pnl(), 0);
    /// ```
    #[inline]
    pub fn realized_pnl(&self) -> i64 {
        self.realized_pnl
    }

    /// Calculates the current market value of this position.
    ///
    /// Market value = qty * current_price
    ///
    /// # Arguments
    ///
    /// * `current_price` - Current market price per share in KRW
    ///
    /// # Returns
    ///
    /// The total market value in KRW.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(100, 50_000);
    ///
    /// // If current price is 55,000 KRW
    /// assert_eq!(pos.market_value(55_000), 5_500_000);
    ///
    /// // If current price is 45,000 KRW
    /// assert_eq!(pos.market_value(45_000), 4_500_000);
    ///
    /// // Empty position has zero market value
    /// let empty = Position::new();
    /// assert_eq!(empty.market_value(55_000), 0);
    /// ```
    #[inline]
    pub fn market_value(&self, current_price: i64) -> i64 {
        self.qty * current_price
    }

    /// Calculates the unrealized P&L at the given current price.
    ///
    /// Unrealized P&L = (current_price - avg_entry_price) * qty
    ///
    /// This represents the paper profit/loss if the position were closed at the
    /// current market price, before transaction costs.
    ///
    /// # Arguments
    ///
    /// * `current_price` - Current market price per share in KRW
    ///
    /// # Returns
    ///
    /// The unrealized P&L in KRW. Positive = profit, negative = loss.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(100, 50_000);
    ///
    /// // Price went up: profit
    /// assert_eq!(pos.unrealized_pnl(55_000), 500_000);  // +5,000 * 100
    ///
    /// // Price went down: loss
    /// assert_eq!(pos.unrealized_pnl(45_000), -500_000); // -5,000 * 100
    ///
    /// // Price unchanged: break even
    /// assert_eq!(pos.unrealized_pnl(50_000), 0);
    ///
    /// // Empty position: no P&L
    /// let empty = Position::new();
    /// assert_eq!(empty.unrealized_pnl(55_000), 0);
    /// ```
    #[inline]
    pub fn unrealized_pnl(&self, current_price: i64) -> i64 {
        (current_price - self.avg_entry_price) * self.qty
    }

    /// Returns whether this position is empty (no shares held).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let empty = Position::new();
    /// assert!(empty.is_empty());
    ///
    /// let pos = Position::with_entry(10, 50_000);
    /// assert!(!pos.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.qty == 0
    }

    /// Returns the total cost basis of this position in KRW.
    ///
    /// Total cost = qty * avg_entry_price
    ///
    /// This represents the total amount invested in this position.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(100, 70_000);
    /// assert_eq!(pos.total_cost(), 7_000_000); // 100 * 70,000
    ///
    /// let empty = Position::new();
    /// assert_eq!(empty.total_cost(), 0);
    /// ```
    #[inline]
    pub fn total_cost(&self) -> i64 {
        self.qty * self.avg_entry_price
    }

    /// Calculates the return percentage at the given current price.
    ///
    /// Return % = (current_price - avg_entry_price) / avg_entry_price * 100
    ///
    /// # Arguments
    ///
    /// * `current_price` - Current market price per share in KRW
    ///
    /// # Returns
    ///
    /// The return as a percentage (e.g., 10.0 means +10%). Returns 0.0 if the
    /// position is empty or entry price is zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(100, 50_000);
    ///
    /// // +10% return
    /// let ret = pos.return_pct(55_000);
    /// assert!((ret - 10.0).abs() < 0.0001);
    ///
    /// // -10% return
    /// let ret = pos.return_pct(45_000);
    /// assert!((ret - (-10.0)).abs() < 0.0001);
    ///
    /// // Empty position: 0% return
    /// let empty = Position::new();
    /// assert_eq!(empty.return_pct(55_000), 0.0);
    /// ```
    #[inline]
    pub fn return_pct(&self, current_price: i64) -> f64 {
        if self.avg_entry_price == 0 || self.qty == 0 {
            return 0.0;
        }
        ((current_price - self.avg_entry_price) as f64 / self.avg_entry_price as f64) * 100.0
    }

    /// Creates a new position by adding shares at a given price.
    ///
    /// This updates the average entry price using volume-weighted averaging.
    ///
    /// New avg_price = (old_qty * old_price + add_qty * add_price) / (old_qty + add_qty)
    ///
    /// # Arguments
    ///
    /// * `add_qty` - Number of shares to add
    /// * `add_price` - Purchase price per share in KRW
    ///
    /// # Returns
    ///
    /// A new Position with updated qty and avg_entry_price.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// // Start with 100 shares at 50,000
    /// let pos = Position::with_entry(100, 50_000);
    ///
    /// // Add 100 more shares at 60,000 (averaging up)
    /// let pos = pos.add_shares(100, 60_000);
    /// assert_eq!(pos.qty(), 200);
    /// // New avg = (100*50000 + 100*60000) / 200 = 55,000
    /// assert_eq!(pos.avg_entry_price(), 55_000);
    /// ```
    #[inline]
    pub fn add_shares(&self, add_qty: i64, add_price: i64) -> Self {
        let new_qty = self.qty + add_qty;
        if new_qty == 0 {
            return Self::new();
        }

        let old_total = self.qty * self.avg_entry_price;
        let add_total = add_qty * add_price;
        let new_avg = (old_total + add_total) / new_qty;

        Self {
            qty: new_qty,
            avg_entry_price: new_avg,
            realized_pnl: self.realized_pnl,
        }
    }

    /// Creates a new position by removing shares at a given price.
    ///
    /// This updates realized_pnl based on the difference between exit price
    /// and average entry price.
    ///
    /// Realized P&L += (exit_price - avg_entry_price) * sell_qty
    ///
    /// # Arguments
    ///
    /// * `sell_qty` - Number of shares to sell
    /// * `exit_price` - Sale price per share in KRW
    ///
    /// # Returns
    ///
    /// A new Position with updated qty and realized_pnl. If selling more than
    /// held, returns a position with zero shares.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// // Start with 100 shares at 50,000
    /// let pos = Position::with_entry(100, 50_000);
    ///
    /// // Sell 50 shares at 60,000 (profit)
    /// let pos = pos.remove_shares(50, 60_000);
    /// assert_eq!(pos.qty(), 50);
    /// // Realized P&L = (60,000 - 50,000) * 50 = 500,000
    /// assert_eq!(pos.realized_pnl(), 500_000);
    /// // Avg entry price unchanged for remaining shares
    /// assert_eq!(pos.avg_entry_price(), 50_000);
    ///
    /// // Sell remaining 50 shares at 45,000 (loss)
    /// let pos = pos.remove_shares(50, 45_000);
    /// assert_eq!(pos.qty(), 0);
    /// // Additional realized P&L = (45,000 - 50,000) * 50 = -250,000
    /// // Total realized P&L = 500,000 + (-250,000) = 250,000
    /// assert_eq!(pos.realized_pnl(), 250_000);
    /// ```
    #[inline]
    pub fn remove_shares(&self, sell_qty: i64, exit_price: i64) -> Self {
        let actual_sell = sell_qty.min(self.qty);
        let new_qty = self.qty - actual_sell;
        let pnl = (exit_price - self.avg_entry_price) * actual_sell;

        Self {
            qty: new_qty,
            avg_entry_price: if new_qty > 0 { self.avg_entry_price } else { 0 },
            realized_pnl: self.realized_pnl + pnl,
        }
    }

    /// Closes the entire position at the given price.
    ///
    /// This is equivalent to `remove_shares(self.qty, exit_price)`.
    ///
    /// # Arguments
    ///
    /// * `exit_price` - Sale price per share in KRW
    ///
    /// # Returns
    ///
    /// A new Position with zero shares and updated realized_pnl.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::Position;
    ///
    /// let pos = Position::with_entry(100, 50_000);
    /// let closed = pos.close(55_000);
    ///
    /// assert!(closed.is_empty());
    /// assert_eq!(closed.qty(), 0);
    /// // Realized P&L = (55,000 - 50,000) * 100 = 500,000
    /// assert_eq!(closed.realized_pnl(), 500_000);
    /// ```
    #[inline]
    pub fn close(&self, exit_price: i64) -> Self {
        self.remove_shares(self.qty, exit_price)
    }
}

impl std::fmt::Display for Position {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_empty() {
            write!(f, "Position(empty)")
        } else {
            write!(
                f,
                "Position(qty={}, avg_price={} KRW, realized_pnl={} KRW)",
                self.qty, self.avg_entry_price, self.realized_pnl
            )
        }
    }
}

/// Portfolio with KRW (Korean Won) cash and stock positions.
///
/// Manages cash balance, stock positions by asset index, and tracks total portfolio value.
/// Uses `HashMap<usize, Position>` for O(1) position lookup by asset index.
///
/// # Korean Market Context
///
/// - All monetary values in KRW as i64 (no floating-point)
/// - Supports spot trading (현물 거래) only: 매수 (buy) → 매도 (sell)
/// - NOT supported: 공매도 (short selling), 신용거래 (margin trading)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::portfolio::KrwPortfolio;
///
/// // Create portfolio with 100 million KRW
/// let portfolio = KrwPortfolio::new(100_000_000);
/// assert_eq!(portfolio.cash, 100_000_000);
/// assert_eq!(portfolio.portfolio_value, 100_000_000);
/// assert_eq!(portfolio.position_count(), 0);
/// ```
#[derive(Clone, Debug)]
pub struct KrwPortfolio {
    /// Available cash in KRW.
    pub cash: i64,

    /// Stock positions indexed by asset index.
    /// Uses `usize` key for efficient array-like access patterns in backtesting.
    pub positions: HashMap<usize, Position>,

    /// Total portfolio value in KRW (cash + sum of position market values).
    /// Updated via `mark_to_market()` with current prices.
    pub portfolio_value: i64,
}

impl KrwPortfolio {
    /// Creates a new portfolio with the specified initial cash.
    ///
    /// # Arguments
    ///
    /// * `initial_cash` - Starting cash balance in KRW
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::KrwPortfolio;
    ///
    /// let portfolio = KrwPortfolio::new(100_000_000);
    /// assert_eq!(portfolio.cash, 100_000_000);
    /// assert_eq!(portfolio.portfolio_value, 100_000_000);
    /// assert!(portfolio.positions.is_empty());
    /// ```
    #[inline]
    pub fn new(initial_cash: i64) -> Self {
        Self {
            cash: initial_cash,
            positions: HashMap::new(),
            portfolio_value: initial_cash,
        }
    }

    /// Returns a reference to the position for the given asset index, if it exists.
    ///
    /// # Arguments
    ///
    /// * `asset_idx` - Index of the asset in the universe
    ///
    /// # Returns
    ///
    /// `Some(&Position)` if a position exists for this asset, `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    ///
    /// // No position initially
    /// assert!(portfolio.get_position(0).is_none());
    ///
    /// // Add a position
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    ///
    /// // Now position exists
    /// let pos = portfolio.get_position(0).unwrap();
    /// assert_eq!(pos.qty(), 100);
    /// ```
    #[inline]
    pub fn get_position(&self, asset_idx: usize) -> Option<&Position> {
        self.positions.get(&asset_idx)
    }

    /// Returns a mutable reference to the position for the given asset index, if it exists.
    ///
    /// # Arguments
    ///
    /// * `asset_idx` - Index of the asset in the universe
    ///
    /// # Returns
    ///
    /// `Some(&mut Position)` if a position exists for this asset, `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    ///
    /// // Modify the position
    /// if let Some(pos) = portfolio.get_position_mut(0) {
    ///     *pos = pos.add_shares(50, 55_000);
    /// }
    ///
    /// assert_eq!(portfolio.get_position(0).unwrap().qty(), 150);
    /// ```
    #[inline]
    pub fn get_position_mut(&mut self, asset_idx: usize) -> Option<&mut Position> {
        self.positions.get_mut(&asset_idx)
    }

    /// Calculates the total realized P&L across all positions.
    ///
    /// Sums up the `realized_pnl` field from all positions in the portfolio.
    ///
    /// # Returns
    ///
    /// Total realized profit/loss in KRW.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    ///
    /// // Create positions with realized P&L
    /// let mut pos1 = Position::with_entry(100, 50_000);
    /// pos1 = pos1.remove_shares(50, 55_000); // +250,000 realized
    /// portfolio.positions.insert(0, pos1);
    ///
    /// let mut pos2 = Position::with_entry(200, 30_000);
    /// pos2 = pos2.remove_shares(100, 28_000); // -200,000 realized
    /// portfolio.positions.insert(1, pos2);
    ///
    /// // Total: 250,000 + (-200,000) = 50,000
    /// assert_eq!(portfolio.total_realized_pnl(), 50_000);
    /// ```
    #[inline]
    pub fn total_realized_pnl(&self) -> i64 {
        self.positions.values().map(|p| p.realized_pnl).sum()
    }

    /// Returns the number of positions in the portfolio.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// assert_eq!(portfolio.position_count(), 0);
    ///
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// assert_eq!(portfolio.position_count(), 1);
    ///
    /// portfolio.positions.insert(5, Position::with_entry(200, 30_000));
    /// assert_eq!(portfolio.position_count(), 2);
    /// ```
    #[inline]
    pub fn position_count(&self) -> usize {
        self.positions.len()
    }

    /// Checks if the portfolio has any open positions.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// assert!(portfolio.is_empty());
    ///
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// assert!(!portfolio.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Returns the total cash plus market value of positions at given prices.
    ///
    /// This is a helper to compute total value without mutating portfolio_value.
    ///
    /// # Arguments
    ///
    /// * `prices` - Slice of current prices indexed by asset_idx
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(50_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.positions.insert(1, Position::with_entry(200, 30_000));
    ///
    /// // Prices: asset 0 = 55,000, asset 1 = 28,000
    /// let prices = vec![55_000, 28_000];
    /// let total = portfolio.total_value(&prices);
    ///
    /// // cash + (100 * 55,000) + (200 * 28,000) = 50M + 5.5M + 5.6M = 61.1M
    /// assert_eq!(total, 61_100_000);
    /// ```
    #[inline]
    pub fn total_value(&self, prices: &[i64]) -> i64 {
        let positions_value: i64 = self
            .positions
            .iter()
            .filter_map(|(&idx, pos)| prices.get(idx).map(|&price| pos.market_value(price)))
            .sum();
        self.cash + positions_value
    }

    /// Calculates total unrealized P&L across all positions at given prices.
    ///
    /// # Arguments
    ///
    /// * `prices` - Slice of current prices indexed by asset_idx
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(50_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.positions.insert(1, Position::with_entry(200, 30_000));
    ///
    /// // Prices: asset 0 = 55,000 (+5k), asset 1 = 28,000 (-2k)
    /// let prices = vec![55_000, 28_000];
    /// let unrealized = portfolio.total_unrealized_pnl(&prices);
    ///
    /// // (100 * 5,000) + (200 * -2,000) = 500,000 - 400,000 = 100,000
    /// assert_eq!(unrealized, 100_000);
    /// ```
    #[inline]
    pub fn total_unrealized_pnl(&self, prices: &[i64]) -> i64 {
        self.positions
            .iter()
            .filter_map(|(&idx, pos)| prices.get(idx).map(|&price| pos.unrealized_pnl(price)))
            .sum()
    }

    /// Returns an iterator over all (asset_idx, Position) pairs.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.positions.insert(5, Position::with_entry(200, 30_000));
    ///
    /// for (idx, pos) in portfolio.iter() {
    ///     println!("Asset {}: {} shares", idx, pos.qty());
    /// }
    /// ```
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (&usize, &Position)> {
        self.positions.iter()
    }

    /// Removes empty positions (qty == 0) from the portfolio.
    ///
    /// Call this after closing positions to clean up the HashMap.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.positions.insert(1, Position::new()); // Empty position
    ///
    /// assert_eq!(portfolio.position_count(), 2);
    ///
    /// portfolio.cleanup_empty_positions();
    /// assert_eq!(portfolio.position_count(), 1);
    /// ```
    #[inline]
    pub fn cleanup_empty_positions(&mut self) {
        self.positions.retain(|_, pos| !pos.is_empty());
    }

    /// Updates the portfolio's market value based on current prices.
    ///
    /// This method recalculates and updates the `portfolio_value` field by summing:
    /// - Current cash balance
    /// - Market value of all positions at the given prices
    ///
    /// # Arguments
    ///
    /// * `prices` - Slice of current prices indexed by asset_idx. Each position's
    ///   value is calculated as `qty * prices[asset_idx]`.
    ///
    /// # Handling Missing Prices
    ///
    /// If a position's asset_idx is out of bounds for the prices slice, that position
    /// is **skipped** (treated as having 0 market value). This allows for graceful
    /// handling of:
    /// - Sparse price data
    /// - Positions in assets not present in the current price universe
    /// - Halted or delisted stocks
    ///
    /// # Korean Market Context
    ///
    /// In Korean stock backtesting, mark-to-market is typically performed daily
    /// using closing prices. This updates the portfolio_value to reflect the
    /// current market value for performance tracking and risk management.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(50_000_000);
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.positions.insert(1, Position::with_entry(200, 30_000));
    ///
    /// // Prices: asset 0 = 55,000, asset 1 = 28,000
    /// let prices = vec![55_000, 28_000];
    /// portfolio.mark_to_market(&prices);
    ///
    /// // portfolio_value = cash + (100 * 55,000) + (200 * 28,000)
    /// //                 = 50M + 5.5M + 5.6M = 61.1M
    /// assert_eq!(portfolio.portfolio_value, 61_100_000);
    /// ```
    ///
    /// ```
    /// use krx_backtest_core::portfolio::KrwPortfolio;
    ///
    /// // Empty portfolio: value equals cash
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    /// portfolio.mark_to_market(&[]);
    /// assert_eq!(portfolio.portfolio_value, 100_000_000);
    /// ```
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// // Position with missing price is skipped
    /// let mut portfolio = KrwPortfolio::new(10_000_000);
    /// portfolio.positions.insert(5, Position::with_entry(100, 50_000));
    ///
    /// // Only 3 prices available, position at index 5 has no price
    /// let prices = vec![55_000, 60_000, 65_000];
    /// portfolio.mark_to_market(&prices);
    ///
    /// // Position 5 skipped (no price), value = cash only
    /// assert_eq!(portfolio.portfolio_value, 10_000_000);
    /// ```
    #[inline]
    pub fn mark_to_market(&mut self, prices: &[i64]) {
        self.portfolio_value = self.total_value(prices);
    }

    /// Executes an entry order (buy) for a position.
    ///
    /// This method handles opening a new position or adding to an existing position.
    /// It calculates the effective price including slippage, validates that sufficient
    /// cash is available, deducts the total cost from cash, and creates/updates the position.
    ///
    /// # Korean Market Context (현물 거래)
    ///
    /// This implements 매수 (buy) order execution for spot trading:
    /// - Slippage represents market impact and execution costs beyond the quoted price
    /// - Commission is added to the total cost separately
    /// - All calculations use KRW integers for precision
    ///
    /// # Arguments
    ///
    /// * `asset_idx` - Index of the asset in the universe
    /// * `price` - Base price per share in KRW (before slippage)
    /// * `qty` - Number of shares to buy (must be positive)
    /// * `commission` - Total commission for the trade in KRW
    /// * `slippage_bps` - Slippage in basis points (e.g., 10.0 = 0.1% = 10 bps)
    ///
    /// # Returns
    ///
    /// `true` if the order was executed successfully, `false` if insufficient cash.
    ///
    /// # Algorithm
    ///
    /// 1. Calculate effective price: `price * (1 + slippage_bps / 10000)`
    /// 2. Calculate total cost: `effective_price * qty + commission`
    /// 3. If `total_cost > cash`, return `false` (no state change)
    /// 4. Deduct cash
    /// 5. Create or update position with weighted average entry price
    /// 6. Return `true`
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::KrwPortfolio;
    ///
    /// let mut portfolio = KrwPortfolio::new(10_000_000); // 10M KRW
    ///
    /// // Buy 100 shares at 50,000 KRW with 5,000 KRW commission and 10bps slippage
    /// let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);
    /// assert!(success);
    ///
    /// // Effective price = 50,000 * 1.001 = 50,050 KRW
    /// // Total cost = 50,050 * 100 + 5,000 = 5,010,000 KRW
    /// assert_eq!(portfolio.cash, 10_000_000 - 5_010_000);
    /// assert_eq!(portfolio.get_position(0).unwrap().qty(), 100);
    /// ```
    ///
    /// ```
    /// use krx_backtest_core::portfolio::KrwPortfolio;
    ///
    /// let mut portfolio = KrwPortfolio::new(1_000_000); // Only 1M KRW
    ///
    /// // Try to buy 100 shares at 50,000 KRW - insufficient cash
    /// let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);
    /// assert!(!success);
    ///
    /// // No state change - cash unchanged, no position created
    /// assert_eq!(portfolio.cash, 1_000_000);
    /// assert!(portfolio.get_position(0).is_none());
    /// ```
    #[inline]
    pub fn execute_entry(
        &mut self,
        asset_idx: usize,
        price: i64,
        qty: i64,
        commission: i64,
        slippage_bps: f64,
    ) -> bool {
        // 1. Calculate effective price with slippage
        // effective_price = price * (1 + slippage_bps / 10000)
        let slippage_multiplier = 1.0 + slippage_bps / 10000.0;
        let effective_price = ((price as f64) * slippage_multiplier).round() as i64;

        // 2. Calculate total cost = effective_price * qty + commission
        let total_cost = effective_price * qty + commission;

        // 3. If total_cost > cash, return false (insufficient funds)
        if total_cost > self.cash {
            return false;
        }

        // 4. Deduct cash
        self.cash -= total_cost;

        // 5. Create or update position with weighted average entry price
        if let Some(existing_position) = self.positions.get(&asset_idx) {
            // Update existing position using add_shares for weighted averaging
            let updated_position = existing_position.add_shares(qty, effective_price);
            self.positions.insert(asset_idx, updated_position);
        } else {
            // Create new position
            let new_position = Position::with_entry(qty, effective_price);
            self.positions.insert(asset_idx, new_position);
        }

        // 6. Return true
        true
    }

    /// Executes an exit (sell) order to close a position.
    ///
    /// This method sells all shares in the specified position, applying slippage
    /// and commission costs. Slippage works against the trader: sellers receive
    /// a lower effective price than the market price.
    ///
    /// # Arguments
    ///
    /// * `asset_idx` - Index of the asset in the universe
    /// * `price` - Market price per share in KRW (before slippage)
    /// * `commission` - Commission fee in KRW for the trade
    /// * `slippage_bps` - Slippage in basis points (e.g., 10.0 = 0.10%)
    ///
    /// # Returns
    ///
    /// Returns `true` if the exit was successful, `false` if:
    /// - No position exists for the asset
    /// - Position has zero quantity
    ///
    /// # Algorithm
    ///
    /// 1. Get position, return false if doesn't exist or qty == 0
    /// 2. Calculate effective price with slippage: `price * (1 - slippage_bps/10000)`
    /// 3. Calculate proceeds: `effective_price * qty - commission`
    /// 4. Calculate realized P&L: `(effective_price - avg_entry_price) * qty - commission`
    /// 5. Add proceeds to cash
    /// 6. Update position's realized_pnl and set qty to 0
    /// 7. Return true
    ///
    /// # Korean Market Context
    ///
    /// - 매도 (Sell): Closes an existing position
    /// - Slippage works against seller (receive lower price)
    /// - Commission is subtracted from proceeds
    /// - Transaction tax (거래세) is NOT included here - that's handled separately
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::portfolio::{KrwPortfolio, Position};
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    ///
    /// // First, set up a position (normally done via execute_entry)
    /// portfolio.positions.insert(0, Position::with_entry(100, 50_000));
    /// portfolio.cash = 95_000_000; // After buying 100 shares at 50,000
    ///
    /// // Exit the position at 55,000 with 10bps slippage and 5,000 KRW commission
    /// let success = portfolio.execute_exit(0, 55_000, 5_000, 10.0);
    /// assert!(success);
    ///
    /// // Effective price = 55,000 * (1 - 10/10000) = 55,000 * 0.999 = 54,945
    /// // Proceeds = 54,945 * 100 - 5,000 = 5,494,500 - 5,000 = 5,489,500
    /// // New cash = 95,000,000 + 5,489,500 = 100,489,500
    /// assert_eq!(portfolio.cash, 100_489_500);
    ///
    /// // Position should be closed (qty = 0)
    /// let pos = portfolio.get_position(0).unwrap();
    /// assert_eq!(pos.qty(), 0);
    ///
    /// // Realized P&L = (54,945 - 50,000) * 100 - 5,000 = 494,500 - 5,000 = 489,500
    /// assert_eq!(pos.realized_pnl(), 489_500);
    /// ```
    ///
    /// ```
    /// use krx_backtest_core::portfolio::KrwPortfolio;
    ///
    /// let mut portfolio = KrwPortfolio::new(100_000_000);
    ///
    /// // Try to exit a non-existent position
    /// let success = portfolio.execute_exit(0, 55_000, 5_000, 10.0);
    /// assert!(!success); // Returns false - no position exists
    /// ```
    #[inline]
    pub fn execute_exit(
        &mut self,
        asset_idx: usize,
        price: i64,
        commission: i64,
        slippage_bps: f64,
    ) -> bool {
        // 1. Get position, return false if doesn't exist or qty == 0
        let position = match self.positions.get(&asset_idx) {
            Some(pos) if pos.qty > 0 => *pos,
            _ => return false,
        };

        let qty = position.qty;
        let avg_entry_price = position.avg_entry_price;

        // 2. Calculate effective price with slippage (seller gets less)
        // effective_price = price * (1 - slippage_bps/10000)
        let slippage_multiplier = 1.0 - slippage_bps / 10000.0;
        let effective_price = ((price as f64) * slippage_multiplier).round() as i64;

        // 3. Calculate proceeds = effective_price * qty - commission
        let gross_proceeds = effective_price * qty;
        let proceeds = gross_proceeds - commission;

        // 4. Calculate realized P&L = (effective_price - avg_entry_price) * qty - commission
        let realized_pnl = (effective_price - avg_entry_price) * qty - commission;

        // 5. Add proceeds to cash
        self.cash += proceeds;

        // 6. Update position's realized_pnl and set qty to 0
        // Preserve any existing realized_pnl from partial exits
        let existing_realized_pnl = position.realized_pnl;
        let new_position = Position {
            qty: 0,
            avg_entry_price: 0,
            realized_pnl: existing_realized_pnl + realized_pnl,
        };
        self.positions.insert(asset_idx, new_position);

        // 7. Return true
        true
    }
}

impl Default for KrwPortfolio {
    fn default() -> Self {
        Self::new(0)
    }
}

impl std::fmt::Display for KrwPortfolio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "KrwPortfolio(cash={} KRW, positions={}, value={} KRW)",
            self.cash,
            self.position_count(),
            self.portfolio_value
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== Constructor Tests ====================

    #[test]
    fn test_position_new_creates_empty() {
        let pos = Position::new();
        assert_eq!(pos.qty, 0);
        assert_eq!(pos.avg_entry_price, 0);
        assert_eq!(pos.realized_pnl, 0);
    }

    #[test]
    fn test_position_default_creates_empty() {
        let pos = Position::default();
        assert_eq!(pos.qty, 0);
        assert_eq!(pos.avg_entry_price, 0);
        assert_eq!(pos.realized_pnl, 0);
    }

    #[test]
    fn test_position_with_entry() {
        let pos = Position::with_entry(100, 70_000);
        assert_eq!(pos.qty, 100);
        assert_eq!(pos.avg_entry_price, 70_000);
        assert_eq!(pos.realized_pnl, 0);
    }

    #[test]
    fn test_position_with_entry_zero_qty() {
        let pos = Position::with_entry(0, 70_000);
        assert_eq!(pos.qty, 0);
        assert_eq!(pos.avg_entry_price, 70_000);
    }

    // ==================== Accessor Tests ====================

    #[test]
    fn test_position_qty_accessor() {
        let pos = Position::with_entry(50, 100_000);
        assert_eq!(pos.qty(), 50);
    }

    #[test]
    fn test_position_avg_entry_price_accessor() {
        let pos = Position::with_entry(50, 100_000);
        assert_eq!(pos.avg_entry_price(), 100_000);
    }

    #[test]
    fn test_position_realized_pnl_accessor() {
        let pos = Position::new();
        assert_eq!(pos.realized_pnl(), 0);
    }

    #[test]
    fn test_position_is_empty() {
        let empty = Position::new();
        assert!(empty.is_empty());

        let pos = Position::with_entry(10, 50_000);
        assert!(!pos.is_empty());
    }

    // ==================== Market Value Tests ====================

    #[test]
    fn test_market_value_basic() {
        let pos = Position::with_entry(100, 50_000);
        assert_eq!(pos.market_value(55_000), 5_500_000);
    }

    #[test]
    fn test_market_value_price_down() {
        let pos = Position::with_entry(100, 50_000);
        assert_eq!(pos.market_value(45_000), 4_500_000);
    }

    #[test]
    fn test_market_value_empty_position() {
        let empty = Position::new();
        assert_eq!(empty.market_value(55_000), 0);
    }

    #[test]
    fn test_market_value_large_position() {
        // Samsung-style: 100 shares at 70,000 KRW
        let pos = Position::with_entry(100, 70_000);
        assert_eq!(pos.market_value(70_000), 7_000_000);
    }

    // ==================== Unrealized P&L Tests ====================

    #[test]
    fn test_unrealized_pnl_profit() {
        let pos = Position::with_entry(100, 50_000);
        assert_eq!(pos.unrealized_pnl(55_000), 500_000);
    }

    #[test]
    fn test_unrealized_pnl_loss() {
        let pos = Position::with_entry(100, 50_000);
        assert_eq!(pos.unrealized_pnl(45_000), -500_000);
    }

    #[test]
    fn test_unrealized_pnl_breakeven() {
        let pos = Position::with_entry(100, 50_000);
        assert_eq!(pos.unrealized_pnl(50_000), 0);
    }

    #[test]
    fn test_unrealized_pnl_empty_position() {
        let empty = Position::new();
        assert_eq!(empty.unrealized_pnl(55_000), 0);
    }

    // ==================== Total Cost Tests ====================

    #[test]
    fn test_total_cost() {
        let pos = Position::with_entry(100, 70_000);
        assert_eq!(pos.total_cost(), 7_000_000);
    }

    #[test]
    fn test_total_cost_empty() {
        let empty = Position::new();
        assert_eq!(empty.total_cost(), 0);
    }

    // ==================== Return Percentage Tests ====================

    #[test]
    fn test_return_pct_profit() {
        let pos = Position::with_entry(100, 50_000);
        let ret = pos.return_pct(55_000);
        assert!((ret - 10.0).abs() < 0.0001);
    }

    #[test]
    fn test_return_pct_loss() {
        let pos = Position::with_entry(100, 50_000);
        let ret = pos.return_pct(45_000);
        assert!((ret - (-10.0)).abs() < 0.0001);
    }

    #[test]
    fn test_return_pct_breakeven() {
        let pos = Position::with_entry(100, 50_000);
        let ret = pos.return_pct(50_000);
        assert!((ret - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_return_pct_empty_position() {
        let empty = Position::new();
        assert_eq!(empty.return_pct(55_000), 0.0);
    }

    #[test]
    fn test_return_pct_zero_entry_price() {
        let pos = Position::with_entry(100, 0);
        assert_eq!(pos.return_pct(50_000), 0.0);
    }

    // ==================== Add Shares Tests ====================

    #[test]
    fn test_add_shares_averaging_up() {
        let pos = Position::with_entry(100, 50_000);
        let pos = pos.add_shares(100, 60_000);
        assert_eq!(pos.qty, 200);
        assert_eq!(pos.avg_entry_price, 55_000);
    }

    #[test]
    fn test_add_shares_averaging_down() {
        let pos = Position::with_entry(100, 60_000);
        let pos = pos.add_shares(100, 40_000);
        assert_eq!(pos.qty, 200);
        assert_eq!(pos.avg_entry_price, 50_000);
    }

    #[test]
    fn test_add_shares_to_empty() {
        let pos = Position::new();
        let pos = pos.add_shares(100, 50_000);
        assert_eq!(pos.qty, 100);
        assert_eq!(pos.avg_entry_price, 50_000);
    }

    #[test]
    fn test_add_shares_preserves_realized_pnl() {
        let mut pos = Position::with_entry(100, 50_000);
        pos.realized_pnl = 100_000; // Some existing realized P&L
        let pos = pos.add_shares(100, 60_000);
        assert_eq!(pos.realized_pnl, 100_000); // Preserved
    }

    // ==================== Remove Shares Tests ====================

    #[test]
    fn test_remove_shares_partial_profit() {
        let pos = Position::with_entry(100, 50_000);
        let pos = pos.remove_shares(50, 60_000);
        assert_eq!(pos.qty, 50);
        assert_eq!(pos.avg_entry_price, 50_000); // Unchanged
        assert_eq!(pos.realized_pnl, 500_000); // (60k - 50k) * 50
    }

    #[test]
    fn test_remove_shares_partial_loss() {
        let pos = Position::with_entry(100, 50_000);
        let pos = pos.remove_shares(50, 40_000);
        assert_eq!(pos.qty, 50);
        assert_eq!(pos.avg_entry_price, 50_000);
        assert_eq!(pos.realized_pnl, -500_000); // (40k - 50k) * 50
    }

    #[test]
    fn test_remove_shares_full_exit() {
        let pos = Position::with_entry(100, 50_000);
        let pos = pos.remove_shares(100, 55_000);
        assert_eq!(pos.qty, 0);
        assert_eq!(pos.avg_entry_price, 0); // Reset to 0
        assert_eq!(pos.realized_pnl, 500_000);
    }

    #[test]
    fn test_remove_shares_more_than_held() {
        let pos = Position::with_entry(100, 50_000);
        let pos = pos.remove_shares(150, 55_000); // Try to sell 150 but only have 100
        assert_eq!(pos.qty, 0);
        assert_eq!(pos.realized_pnl, 500_000); // Only realized on 100 shares
    }

    #[test]
    fn test_remove_shares_cumulative_pnl() {
        let pos = Position::with_entry(100, 50_000);

        // First sale: profit
        let pos = pos.remove_shares(50, 60_000);
        assert_eq!(pos.realized_pnl, 500_000);

        // Second sale: loss
        let pos = pos.remove_shares(50, 45_000);
        assert_eq!(pos.realized_pnl, 250_000); // 500k + (-250k)
    }

    // ==================== Close Tests ====================

    #[test]
    fn test_close_position() {
        let pos = Position::with_entry(100, 50_000);
        let closed = pos.close(55_000);
        assert!(closed.is_empty());
        assert_eq!(closed.realized_pnl, 500_000);
    }

    #[test]
    fn test_close_empty_position() {
        let empty = Position::new();
        let closed = empty.close(55_000);
        assert!(closed.is_empty());
        assert_eq!(closed.realized_pnl, 0);
    }

    // ==================== Derive Traits Tests ====================

    #[test]
    fn test_position_clone() {
        let pos = Position::with_entry(100, 50_000);
        let cloned = pos;
        assert_eq!(pos, cloned);
    }

    #[test]
    fn test_position_copy() {
        let pos = Position::with_entry(100, 50_000);
        let copied = pos;
        assert_eq!(pos.qty, copied.qty);
    }

    #[test]
    fn test_position_debug() {
        let pos = Position::with_entry(100, 50_000);
        let debug = format!("{:?}", pos);
        assert!(debug.contains("Position"));
        assert!(debug.contains("100"));
        assert!(debug.contains("50000"));
    }

    #[test]
    fn test_position_partial_eq() {
        let pos1 = Position::with_entry(100, 50_000);
        let pos2 = Position::with_entry(100, 50_000);
        let pos3 = Position::with_entry(100, 60_000);

        assert_eq!(pos1, pos2);
        assert_ne!(pos1, pos3);
    }

    // ==================== Display Tests ====================

    #[test]
    fn test_position_display_with_shares() {
        let pos = Position::with_entry(100, 50_000);
        let display = format!("{}", pos);
        assert!(display.contains("qty=100"));
        assert!(display.contains("50000 KRW"));
    }

    #[test]
    fn test_position_display_empty() {
        let empty = Position::new();
        let display = format!("{}", empty);
        assert_eq!(display, "Position(empty)");
    }

    // ==================== Real-World Scenario Tests ====================

    #[test]
    fn test_samsung_position_scenario() {
        // Simulating trading Samsung Electronics (005930)
        // Current price around 70,000 KRW per share

        // Buy 100 shares at 70,000
        let pos = Position::with_entry(100, 70_000);
        assert_eq!(pos.total_cost(), 7_000_000);

        // Price goes to 75,000 - check unrealized P&L
        assert_eq!(pos.unrealized_pnl(75_000), 500_000);

        // Add 50 more shares at 72,000
        let pos = pos.add_shares(50, 72_000);
        assert_eq!(pos.qty, 150);
        // New avg = (100*70000 + 50*72000) / 150 = 70,666
        assert_eq!(pos.avg_entry_price, 70_666);

        // Sell 50 shares at 74,000
        let pos = pos.remove_shares(50, 74_000);
        assert_eq!(pos.qty, 100);
        // Realized = (74000 - 70666) * 50 = 166,700
        assert_eq!(pos.realized_pnl, 166_700);

        // Close remaining at 76,000
        let pos = pos.close(76_000);
        assert!(pos.is_empty());
        // Additional realized = (76000 - 70666) * 100 = 533,400
        // Total realized = 166,700 + 533,400 = 700,100
        assert_eq!(pos.realized_pnl, 700_100);
    }

    #[test]
    fn test_kosdaq_small_cap_scenario() {
        // KOSDAQ small cap stock scenario
        // Lower priced stock at 5,000 KRW

        // Buy 1000 shares at 5,000
        let pos = Position::with_entry(1000, 5_000);
        assert_eq!(pos.total_cost(), 5_000_000);

        // Price drops to 4,500 - unrealized loss
        assert_eq!(pos.unrealized_pnl(4_500), -500_000);
        let ret = pos.return_pct(4_500);
        assert!((ret - (-10.0)).abs() < 0.0001);

        // Average down: buy 1000 more at 4,500
        let pos = pos.add_shares(1000, 4_500);
        assert_eq!(pos.qty, 2000);
        assert_eq!(pos.avg_entry_price, 4_750);

        // Price recovers to 5,500
        let profit = pos.unrealized_pnl(5_500);
        assert_eq!(profit, 1_500_000); // (5500 - 4750) * 2000

        // Close entire position
        let pos = pos.close(5_500);
        assert_eq!(pos.realized_pnl, 1_500_000);
    }

    // ==================== KrwPortfolio Tests ====================

    #[test]
    fn test_krwportfolio_new_creates_with_initial_cash() {
        let portfolio = KrwPortfolio::new(100_000_000);
        assert_eq!(portfolio.cash, 100_000_000);
        assert_eq!(portfolio.portfolio_value, 100_000_000);
        assert!(portfolio.positions.is_empty());
    }

    #[test]
    fn test_krwportfolio_empty_has_zero_positions() {
        let portfolio = KrwPortfolio::new(100_000_000);
        assert_eq!(portfolio.position_count(), 0);
    }

    #[test]
    fn test_krwportfolio_get_position_none_when_empty() {
        let portfolio = KrwPortfolio::new(100_000_000);
        assert!(portfolio.get_position(0).is_none());
        assert!(portfolio.get_position(99).is_none());
    }

    #[test]
    fn test_krwportfolio_get_position_some_when_exists() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 100);
        assert_eq!(pos.avg_entry_price(), 50_000);
    }

    #[test]
    fn test_krwportfolio_get_position_mut() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        if let Some(pos) = portfolio.get_position_mut(0) {
            *pos = pos.add_shares(50, 60_000);
        }

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 150);
    }

    #[test]
    fn test_krwportfolio_total_realized_pnl_empty() {
        let portfolio = KrwPortfolio::new(100_000_000);
        assert_eq!(portfolio.total_realized_pnl(), 0);
    }

    #[test]
    fn test_krwportfolio_total_realized_pnl_multiple_positions() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        let mut pos1 = Position::with_entry(100, 50_000);
        pos1 = pos1.remove_shares(50, 55_000);
        portfolio.positions.insert(0, pos1);

        let mut pos2 = Position::with_entry(200, 30_000);
        pos2 = pos2.remove_shares(100, 28_000);
        portfolio.positions.insert(1, pos2);

        assert_eq!(portfolio.total_realized_pnl(), 50_000);
    }

    #[test]
    fn test_krwportfolio_position_count() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        assert_eq!(portfolio.position_count(), 0);

        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        assert_eq!(portfolio.position_count(), 1);

        portfolio
            .positions
            .insert(5, Position::with_entry(200, 30_000));
        assert_eq!(portfolio.position_count(), 2);
    }

    #[test]
    fn test_krwportfolio_is_empty() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        assert!(portfolio.is_empty());

        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        assert!(!portfolio.is_empty());
    }

    #[test]
    fn test_krwportfolio_total_value() {
        let mut portfolio = KrwPortfolio::new(50_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(1, Position::with_entry(200, 30_000));

        let prices = vec![55_000, 28_000];
        let total = portfolio.total_value(&prices);

        assert_eq!(total, 61_100_000);
    }

    #[test]
    fn test_krwportfolio_total_value_empty() {
        let portfolio = KrwPortfolio::new(100_000_000);
        let prices: Vec<i64> = vec![];
        assert_eq!(portfolio.total_value(&prices), 100_000_000);
    }

    #[test]
    fn test_krwportfolio_total_unrealized_pnl() {
        let mut portfolio = KrwPortfolio::new(50_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(1, Position::with_entry(200, 30_000));

        let prices = vec![55_000, 28_000];
        let unrealized = portfolio.total_unrealized_pnl(&prices);

        assert_eq!(unrealized, 100_000);
    }

    #[test]
    fn test_krwportfolio_iter() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(5, Position::with_entry(200, 30_000));

        let mut count = 0;
        let mut total_qty = 0;
        for (_, pos) in portfolio.iter() {
            count += 1;
            total_qty += pos.qty();
        }

        assert_eq!(count, 2);
        assert_eq!(total_qty, 300);
    }

    #[test]
    fn test_krwportfolio_cleanup_empty_positions() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.positions.insert(1, Position::new());
        portfolio.positions.insert(2, Position::with_entry(0, 0));

        assert_eq!(portfolio.position_count(), 3);

        portfolio.cleanup_empty_positions();
        assert_eq!(portfolio.position_count(), 1);
        assert!(portfolio.get_position(0).is_some());
    }

    #[test]
    fn test_krwportfolio_default() {
        let portfolio = KrwPortfolio::default();
        assert_eq!(portfolio.cash, 0);
        assert_eq!(portfolio.portfolio_value, 0);
        assert!(portfolio.positions.is_empty());
    }

    #[test]
    fn test_krwportfolio_display() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        let display = format!("{}", portfolio);
        assert!(display.contains("KrwPortfolio"));
        assert!(display.contains("100000000"));
        assert!(display.contains("positions=1"));
    }

    #[test]
    fn test_krwportfolio_clone() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        let cloned = portfolio.clone();
        assert_eq!(cloned.cash, portfolio.cash);
        assert_eq!(cloned.position_count(), portfolio.position_count());
    }

    #[test]
    fn test_krwportfolio_debug() {
        let portfolio = KrwPortfolio::new(100_000_000);
        let debug = format!("{:?}", portfolio);
        assert!(debug.contains("KrwPortfolio"));
        assert!(debug.contains("cash: 100000000"));
    }

    #[test]
    fn test_krwportfolio_sparse_indices() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(100, Position::with_entry(200, 30_000));
        portfolio
            .positions
            .insert(999, Position::with_entry(300, 20_000));

        assert_eq!(portfolio.position_count(), 3);
        assert!(portfolio.get_position(0).is_some());
        assert!(portfolio.get_position(50).is_none());
        assert!(portfolio.get_position(100).is_some());
        assert!(portfolio.get_position(999).is_some());
    }

    #[test]
    fn test_krwportfolio_total_value_with_missing_prices() {
        let mut portfolio = KrwPortfolio::new(50_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(5, Position::with_entry(200, 30_000));

        let prices = vec![55_000, 60_000, 70_000];
        let total = portfolio.total_value(&prices);

        assert_eq!(total, 55_500_000);
    }

    #[test]
    fn test_krwportfolio_real_world_scenario() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        portfolio
            .positions
            .insert(0, Position::with_entry(100, 70_000));
        portfolio.cash -= 100 * 70_000;
        assert_eq!(portfolio.cash, 93_000_000);

        portfolio
            .positions
            .insert(1, Position::with_entry(500, 5_000));
        portfolio.cash -= 500 * 5_000;
        assert_eq!(portfolio.cash, 90_500_000);

        let prices = vec![75_000, 4_800];
        assert_eq!(portfolio.total_value(&prices), 100_400_000);
        assert_eq!(portfolio.total_unrealized_pnl(&prices), 400_000);

        let pos0 = portfolio.get_position_mut(0).unwrap();
        *pos0 = pos0.close(75_000);
        portfolio.cash += 100 * 75_000;

        assert_eq!(portfolio.cash, 98_000_000);
        assert_eq!(portfolio.total_realized_pnl(), 500_000);

        portfolio.cleanup_empty_positions();
        assert_eq!(portfolio.position_count(), 1);
    }

    // ==================== execute_entry Tests ====================

    #[test]
    fn test_execute_entry_sufficient_cash_success() {
        let mut portfolio = KrwPortfolio::new(10_000_000);

        let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);

        assert!(success);
        // effective_price = 50_000 * 1.001 = 50_050
        // total_cost = 50_050 * 100 + 5_000 = 5_010_000
        assert_eq!(portfolio.cash, 10_000_000 - 5_010_000);
        assert_eq!(portfolio.cash, 4_990_000);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 100);
        assert_eq!(pos.avg_entry_price(), 50_050);
    }

    #[test]
    fn test_execute_entry_insufficient_cash_fails() {
        let mut portfolio = KrwPortfolio::new(1_000_000);

        let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);

        assert!(!success);
        assert_eq!(portfolio.cash, 1_000_000);
        assert!(portfolio.get_position(0).is_none());
        assert_eq!(portfolio.position_count(), 0);
    }

    #[test]
    fn test_execute_entry_multiple_entries_weighted_average() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        let success1 = portfolio.execute_entry(0, 50_000, 100, 0, 0.0);
        assert!(success1);
        assert_eq!(portfolio.cash, 95_000_000);

        let pos1 = portfolio.get_position(0).unwrap();
        assert_eq!(pos1.qty(), 100);
        assert_eq!(pos1.avg_entry_price(), 50_000);

        let success2 = portfolio.execute_entry(0, 60_000, 100, 0, 0.0);
        assert!(success2);
        assert_eq!(portfolio.cash, 89_000_000);

        let pos2 = portfolio.get_position(0).unwrap();
        assert_eq!(pos2.qty(), 200);
        // weighted avg = (100 * 50_000 + 100 * 60_000) / 200 = 55_000
        assert_eq!(pos2.avg_entry_price(), 55_000);
    }

    #[test]
    fn test_execute_entry_zero_slippage() {
        let mut portfolio = KrwPortfolio::new(10_000_000);

        let success = portfolio.execute_entry(0, 50_000, 100, 1_000, 0.0);

        assert!(success);
        assert_eq!(portfolio.cash, 4_999_000);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 100);
        assert_eq!(pos.avg_entry_price(), 50_000);
    }

    #[test]
    fn test_execute_entry_large_slippage() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        let success = portfolio.execute_entry(0, 50_000, 100, 0, 100.0);

        assert!(success);
        // effective_price = 50_000 * 1.01 = 50_500
        // total_cost = 50_500 * 100 = 5_050_000
        assert_eq!(portfolio.cash, 94_950_000);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.avg_entry_price(), 50_500);
    }

    #[test]
    fn test_execute_entry_exact_cash_amount() {
        let mut portfolio = KrwPortfolio::new(5_010_000);

        let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);

        assert!(success);
        assert_eq!(portfolio.cash, 0);
    }

    #[test]
    fn test_execute_entry_one_krw_short() {
        let mut portfolio = KrwPortfolio::new(5_009_999);

        let success = portfolio.execute_entry(0, 50_000, 100, 5_000, 10.0);

        assert!(!success);
        assert_eq!(portfolio.cash, 5_009_999);
        assert!(portfolio.get_position(0).is_none());
    }

    #[test]
    fn test_execute_entry_multiple_assets() {
        let mut portfolio = KrwPortfolio::new(20_000_000);

        let success1 = portfolio.execute_entry(0, 50_000, 100, 0, 0.0);
        assert!(success1);

        let success2 = portfolio.execute_entry(5, 30_000, 200, 0, 0.0);
        assert!(success2);

        assert_eq!(portfolio.position_count(), 2);
        assert_eq!(portfolio.get_position(0).unwrap().qty(), 100);
        assert_eq!(portfolio.get_position(5).unwrap().qty(), 200);
        assert_eq!(portfolio.cash, 9_000_000);
    }

    #[test]
    fn test_execute_entry_commission_only() {
        let mut portfolio = KrwPortfolio::new(10_000);

        let success = portfolio.execute_entry(0, 50_000, 0, 5_000, 0.0);

        assert!(success);
        assert_eq!(portfolio.cash, 5_000);
        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 0);
    }

    // ==================== execute_exit Tests ====================

    #[test]
    fn test_execute_exit_existing_position_succeeds() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.cash = 95_000_000;

        let success = portfolio.execute_exit(0, 55_000, 5_000, 10.0);
        assert!(success);

        assert_eq!(portfolio.cash, 100_489_500);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 0);
    }

    #[test]
    fn test_execute_exit_nonexistent_position_returns_false() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        let success = portfolio.execute_exit(0, 55_000, 5_000, 10.0);
        assert!(!success);

        assert_eq!(portfolio.cash, 100_000_000);
    }

    #[test]
    fn test_execute_exit_pnl_calculated_correctly() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.cash = 95_000_000;

        portfolio.execute_exit(0, 55_000, 5_000, 10.0);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.realized_pnl(), 489_500);
    }

    #[test]
    fn test_execute_exit_zero_qty_position_returns_false() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio.positions.insert(0, Position::new());

        let success = portfolio.execute_exit(0, 55_000, 5_000, 10.0);
        assert!(!success);
    }

    #[test]
    fn test_execute_exit_preserves_existing_realized_pnl() {
        let mut portfolio = KrwPortfolio::new(100_000_000);

        let mut pos = Position::with_entry(200, 50_000);
        pos = pos.remove_shares(100, 55_000);
        portfolio.positions.insert(0, pos);
        portfolio.cash = 90_000_000;

        let existing_pnl = portfolio.get_position(0).unwrap().realized_pnl();
        assert_eq!(existing_pnl, 500_000);

        portfolio.execute_exit(0, 60_000, 5_000, 10.0);

        let final_pnl = portfolio.get_position(0).unwrap().realized_pnl();
        assert_eq!(final_pnl, 1_489_000);
    }

    #[test]
    fn test_execute_exit_with_loss() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.cash = 95_000_000;

        let success = portfolio.execute_exit(0, 45_000, 5_000, 10.0);
        assert!(success);

        let pos = portfolio.get_position(0).unwrap();
        assert!(pos.realized_pnl() < 0);
    }

    #[test]
    fn test_execute_exit_zero_slippage() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.cash = 95_000_000;

        let success = portfolio.execute_exit(0, 55_000, 0, 0.0);
        assert!(success);

        assert_eq!(portfolio.cash, 100_500_000);

        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.realized_pnl(), 500_000);
    }

    // ==================== mark_to_market Tests ====================

    #[test]
    fn test_mark_to_market_two_positions() {
        let mut portfolio = KrwPortfolio::new(50_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(1, Position::with_entry(200, 30_000));

        let prices = vec![55_000, 28_000];
        portfolio.mark_to_market(&prices);

        // cash=50M + (100*55,000) + (200*28,000) = 50M + 5.5M + 5.6M = 61.1M
        assert_eq!(portfolio.portfolio_value, 61_100_000);
    }

    #[test]
    fn test_mark_to_market_empty_portfolio() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        portfolio.mark_to_market(&[]);
        assert_eq!(portfolio.portfolio_value, 100_000_000);
    }

    #[test]
    fn test_mark_to_market_empty_portfolio_with_prices() {
        let mut portfolio = KrwPortfolio::new(100_000_000);
        let prices = vec![55_000, 60_000, 65_000];
        portfolio.mark_to_market(&prices);
        assert_eq!(portfolio.portfolio_value, 100_000_000);
    }

    #[test]
    fn test_mark_to_market_missing_price_skipped() {
        let mut portfolio = KrwPortfolio::new(10_000_000);
        portfolio
            .positions
            .insert(5, Position::with_entry(100, 50_000));

        let prices = vec![55_000, 60_000, 65_000];
        portfolio.mark_to_market(&prices);

        // Position at index 5 has no price (only 3 prices), so it's skipped
        assert_eq!(portfolio.portfolio_value, 10_000_000);
    }

    #[test]
    fn test_mark_to_market_partial_prices() {
        let mut portfolio = KrwPortfolio::new(20_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio
            .positions
            .insert(5, Position::with_entry(200, 30_000));

        // Only price for index 0 available
        let prices = vec![60_000];
        portfolio.mark_to_market(&prices);

        // Only position 0 is valued, position 5 is skipped
        // cash=20M + (100*60,000) = 20M + 6M = 26M
        assert_eq!(portfolio.portfolio_value, 26_000_000);
    }

    #[test]
    fn test_mark_to_market_updates_portfolio_value() {
        let mut portfolio = KrwPortfolio::new(50_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        // Initial portfolio_value is just cash (not updated yet)
        assert_eq!(portfolio.portfolio_value, 50_000_000);

        // Price goes up
        portfolio.mark_to_market(&[60_000]);
        assert_eq!(portfolio.portfolio_value, 56_000_000);

        // Price goes down
        portfolio.mark_to_market(&[40_000]);
        assert_eq!(portfolio.portfolio_value, 54_000_000);

        // Multiple updates work correctly
        portfolio.mark_to_market(&[55_000]);
        assert_eq!(portfolio.portfolio_value, 55_500_000);
    }

    #[test]
    fn test_mark_to_market_with_zero_price() {
        let mut portfolio = KrwPortfolio::new(10_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        // Zero price (e.g., delisted stock)
        portfolio.mark_to_market(&[0]);
        assert_eq!(portfolio.portfolio_value, 10_000_000);
    }

    #[test]
    fn test_mark_to_market_matches_total_value() {
        let mut portfolio = KrwPortfolio::new(25_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 70_000));
        portfolio
            .positions
            .insert(2, Position::with_entry(50, 30_000));

        let prices = vec![75_000, 0, 35_000];

        // Verify mark_to_market produces same result as total_value
        let expected = portfolio.total_value(&prices);
        portfolio.mark_to_market(&prices);
        assert_eq!(portfolio.portfolio_value, expected);
    }

    // ==================== SPOT BUY ONLY Constraint Tests ====================
    //
    // These tests verify the fundamental SPOT BUY ONLY (현물 매수 전용) constraint:
    // 1. Position quantities (qty) must always be >= 0 (no short selling)
    // 2. Cash must always be >= 0 for trades (no margin/borrowed cash)
    // 3. Cannot sell more shares than currently held
    //
    // These are defensive tests to ensure the constraint cannot be accidentally
    // violated by future code changes.

    #[test]
    fn test_portfolio_prevents_negative_holdings_via_execute_exit() {
        // SPOT BUY ONLY: execute_exit cannot create negative holdings
        let mut portfolio = KrwPortfolio::new(10_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(50, 100_000));
        portfolio.cash = 5_000_000;

        // Execute exit on the position
        let success = portfolio.execute_exit(0, 100_000, 0, 0.0);
        assert!(success);

        // Position qty should be 0, NOT negative
        let pos = portfolio.get_position(0).unwrap();
        assert_eq!(pos.qty(), 0);
        assert!(pos.qty() >= 0, "SPOT BUY ONLY: Position qty must be >= 0");
    }

    #[test]
    fn test_portfolio_prevents_negative_holdings_via_remove_shares() {
        // SPOT BUY ONLY: remove_shares caps sell qty to current holding
        let pos = Position::with_entry(100, 50_000);

        // Try to sell MORE than we hold (150 > 100)
        let after_oversell = pos.remove_shares(150, 55_000);

        // Should result in 0 shares, NOT -50 shares
        assert_eq!(after_oversell.qty(), 0);
        assert!(
            after_oversell.qty() >= 0,
            "SPOT BUY ONLY: Position qty must be >= 0 after oversell attempt"
        );

        // Realized P&L should only reflect the 100 shares we actually held
        // (55,000 - 50,000) * 100 = 500,000
        assert_eq!(after_oversell.realized_pnl(), 500_000);
    }

    #[test]
    fn test_portfolio_prevents_negative_holdings_multiple_exits() {
        // SPOT BUY ONLY: Multiple exits cannot drive qty negative
        let mut portfolio = KrwPortfolio::new(10_000_000);
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));
        portfolio.cash = 5_000_000;

        // First exit succeeds
        let success1 = portfolio.execute_exit(0, 55_000, 0, 0.0);
        assert!(success1);
        assert_eq!(portfolio.get_position(0).unwrap().qty(), 0);

        // Second exit on empty position should fail (return false)
        let success2 = portfolio.execute_exit(0, 55_000, 0, 0.0);
        assert!(
            !success2,
            "SPOT BUY ONLY: Cannot exit a position with 0 qty"
        );

        // Qty is still 0, not negative
        assert_eq!(portfolio.get_position(0).unwrap().qty(), 0);
    }

    #[test]
    fn test_portfolio_prevents_borrowed_cash_insufficient_funds() {
        // SPOT BUY ONLY: execute_entry rejects orders exceeding available cash
        let mut portfolio = KrwPortfolio::new(1_000_000); // Only 1M KRW

        // Try to buy shares costing 5M KRW (way more than we have)
        let success = portfolio.execute_entry(0, 50_000, 100, 0, 0.0);

        // Order should be REJECTED (not create negative cash)
        assert!(
            !success,
            "SPOT BUY ONLY: Should reject order exceeding cash"
        );

        // Cash should remain unchanged at 1M (NOT go negative)
        assert_eq!(portfolio.cash, 1_000_000);
        assert!(portfolio.cash >= 0, "SPOT BUY ONLY: Cash must be >= 0");

        // No position should be created
        assert!(portfolio.get_position(0).is_none());
    }

    #[test]
    fn test_portfolio_prevents_borrowed_cash_exact_boundary() {
        // SPOT BUY ONLY: Order that costs exactly 1 KRW more than available is rejected
        let mut portfolio = KrwPortfolio::new(5_000_000);

        // Try to buy 100 shares at 50,001 KRW = 5,000,100 KRW (100 KRW over budget)
        let success = portfolio.execute_entry(0, 50_001, 100, 0, 0.0);

        // Should be rejected
        assert!(
            !success,
            "SPOT BUY ONLY: Should reject order exceeding cash by even 1 KRW"
        );
        assert_eq!(portfolio.cash, 5_000_000);
    }

    #[test]
    fn test_portfolio_prevents_borrowed_cash_with_commission() {
        // SPOT BUY ONLY: Commission is included in affordability check
        let mut portfolio = KrwPortfolio::new(5_000_000);

        // 100 shares at 49,000 = 4,900,000 KRW
        // Commission = 100,001 KRW
        // Total = 5,000,001 KRW (1 KRW over budget)
        let success = portfolio.execute_entry(0, 49_000, 100, 100_001, 0.0);

        assert!(
            !success,
            "SPOT BUY ONLY: Commission must be included in cash check"
        );
        assert_eq!(portfolio.cash, 5_000_000);
    }

    #[test]
    fn test_portfolio_cash_never_negative_after_successful_entry() {
        // SPOT BUY ONLY: After successful entry, cash remains >= 0
        let mut portfolio = KrwPortfolio::new(10_000_000);

        // Buy shares for exactly 5M KRW
        let success = portfolio.execute_entry(0, 50_000, 100, 0, 0.0);
        assert!(success);

        assert!(
            portfolio.cash >= 0,
            "SPOT BUY ONLY: Cash must be >= 0 after entry"
        );
        assert_eq!(portfolio.cash, 5_000_000);
    }

    #[test]
    fn test_all_positions_have_non_negative_qty() {
        // SPOT BUY ONLY: All positions in portfolio must have qty >= 0
        let mut portfolio = KrwPortfolio::new(100_000_000);

        // Create multiple positions
        portfolio.execute_entry(0, 50_000, 100, 0, 0.0);
        portfolio.execute_entry(1, 30_000, 200, 0, 0.0);
        portfolio.execute_entry(2, 70_000, 50, 0, 0.0);

        // Partially exit some
        portfolio.execute_exit(0, 55_000, 0, 0.0);
        portfolio.execute_exit(1, 35_000, 0, 0.0);

        // Verify ALL positions have qty >= 0
        for (asset_idx, pos) in portfolio.iter() {
            assert!(
                pos.qty() >= 0,
                "SPOT BUY ONLY: Position {} has negative qty: {}",
                asset_idx,
                pos.qty()
            );
        }
    }

    #[test]
    fn test_spot_buy_only_no_short_selling_via_direct_insert() {
        // SPOT BUY ONLY: Even direct HashMap insert should not create short positions
        // Note: This test documents that users should NOT manually insert negative positions
        let mut portfolio = KrwPortfolio::new(10_000_000);

        // Create a normal position
        portfolio
            .positions
            .insert(0, Position::with_entry(100, 50_000));

        // Execute exit should not result in negative
        let pos = portfolio.get_position(0).unwrap();
        let after_exit = pos.remove_shares(100, 55_000);
        assert_eq!(after_exit.qty(), 0);
        assert!(after_exit.qty() >= 0, "SPOT BUY ONLY: qty must be >= 0");
    }
}
