//! Execution state management for Korean stock backtesting.
//!
//! This module provides types for tracking trading state during backtest execution,
//! particularly for handling Volatility Interruption (VI) halts and auction phases.
//!
//! # Korean VI System Overview
//!
//! Korea's VI (Volatility Interruption) system is a circuit breaker mechanism
//! that temporarily halts trading when prices move too quickly:
//!
//! | Category | Dynamic VI (Regular) | Dynamic VI (Closing) | Static VI |
//! |----------|---------------------|----------------------|-----------|
//! | KOSPI200 | ±3% | ±2% | ±10% |
//! | Other KOSPI | ±6% | ±4% | ±10% |
//! | KOSDAQ | ±6% | ±4% | ±10% |
//!
//! - **Cooling Period**: 120 seconds (2 minutes)
//! - **Max Triggers**: 5 per day per stock
//! - **Recovery**: Single-price auction after cooling period
//!
//! # Execution Errors
//!
//! The [`ExecutionError`] enum provides detailed error information for order
//! execution failures, including VI-related rejections:
//!
//! ```
//! use krx_backtest_core::execution::{ExecutionError, TradingState};
//!
//! // Create a VI halt error
//! let error = ExecutionError::vi_halt(1735123456, 70000);
//! assert!(error.is_vi_halt());
//!
//! // Create an auction-only error
//! let error = ExecutionError::auction_only();
//! assert!(error.is_auction_only());
//! ```
//!
//! # Usage
//!
//! ```
//! use krx_backtest_core::execution::TradingState;
//!
//! // Normal continuous trading
//! let state = TradingState::Continuous;
//! assert!(state.is_trading_allowed());
//!
//! // During VI halt - trading not allowed
//! let halt_state = TradingState::ViHalt {
//!     until_ts: 1735123456,  // Unix timestamp when halt ends
//!     trigger_price: 70000,  // Price that triggered VI
//! };
//! assert!(!halt_state.is_trading_allowed());
//! assert!(halt_state.is_vi_halt());
//!
//! // During auction phase - limit orders only
//! let auction_state = TradingState::Auction;
//! assert!(auction_state.is_auction());
//! ```

use thiserror::Error;

/// Errors that can occur during order execution.
///
/// These errors represent conditions that prevent order execution,
/// such as VI halts, auction phase restrictions, or insufficient liquidity.
///
/// # Korean Market Context
///
/// - **VI Halt (VI 발동)**: Trading is suspended for a cooling period
/// - **Auction Only (동시호가)**: Only limit orders allowed during auction phases
/// - **Insufficient Liquidity**: Volume constraints prevent full order fill
/// - **Price Out of Limits**: Order price outside daily limits (가격제한폭)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::execution::ExecutionError;
///
/// // VI halt error with details
/// let error = ExecutionError::ViHalt {
///     until_ts: 1735123456,
///     trigger_price: 70000,
/// };
/// assert!(error.is_vi_halt());
/// assert_eq!(error.vi_halt_until_ts(), Some(1735123456));
///
/// // Insufficient liquidity
/// let error = ExecutionError::insufficient_liquidity(1000, 500);
/// assert!(error.is_insufficient_liquidity());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExecutionError {
    /// Order rejected due to Volatility Interruption (VI) halt.
    ///
    /// Trading is suspended until the cooling period ends. Orders should be
    /// queued or rejected until `until_ts` is reached.
    ///
    /// # Fields
    ///
    /// - `until_ts`: Unix timestamp when the halt ends and auction begins
    /// - `trigger_price`: The price (in KRW) that triggered the VI
    #[error("Order rejected: VI halt until timestamp {until_ts}, triggered at {trigger_price} KRW")]
    ViHalt {
        /// Unix timestamp when the halt ends.
        until_ts: i64,
        /// The price that triggered the VI.
        trigger_price: i64,
    },

    /// Order rejected because only auction orders are accepted.
    ///
    /// During opening/closing auctions, market orders are not allowed.
    /// Only limit orders can participate in the single-price auction.
    #[error("Order rejected: Only auction orders (limit orders) accepted during auction phase")]
    AuctionOnly,

    /// Order rejected due to insufficient liquidity.
    ///
    /// The order could not be filled because the available volume was
    /// below the minimum fill threshold.
    #[error(
        "Order rejected: Insufficient liquidity (requested {requested} shares, fillable {fillable})"
    )]
    InsufficientLiquidity {
        /// Number of shares requested.
        requested: i64,
        /// Number of shares that could be filled.
        fillable: i64,
    },

    /// Order rejected because price is outside daily limits (가격제한폭).
    ///
    /// Korean market enforces ±30% daily price limits (since 2015-06-15).
    #[error("Order rejected: Price {price} outside limits [{lower}, {upper}]")]
    PriceOutOfLimits {
        /// The order price that was rejected.
        price: i64,
        /// Lower price limit (하한가).
        lower: i64,
        /// Upper price limit (상한가).
        upper: i64,
    },

    /// Order rejected because price is not tick-aligned (호가단위).
    ///
    /// Korean market has tiered tick sizes based on price range.
    #[error("Order rejected: Price {price} not aligned to tick size {tick_size}")]
    NotTickAligned {
        /// The order price that was rejected.
        price: i64,
        /// The required tick size for this price range.
        tick_size: i64,
    },

    /// Order rejected due to insufficient cash for purchase.
    #[error(
        "Order rejected: Insufficient cash (required {required} KRW, available {available} KRW)"
    )]
    InsufficientCash {
        /// Cash required for the order.
        required: i64,
        /// Cash available in portfolio.
        available: i64,
    },

    /// Order rejected because no position exists to sell.
    #[error("Order rejected: No position exists for asset index {asset_idx}")]
    NoPosition {
        /// The asset index that was not found.
        asset_idx: usize,
    },
}

impl ExecutionError {
    /// Creates a new VI halt error.
    ///
    /// # Arguments
    ///
    /// * `until_ts` - Unix timestamp when the halt ends
    /// * `trigger_price` - The price that triggered the VI
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// let error = ExecutionError::vi_halt(1735123456, 70000);
    /// assert!(error.is_vi_halt());
    /// ```
    #[inline]
    pub fn vi_halt(until_ts: i64, trigger_price: i64) -> Self {
        Self::ViHalt {
            until_ts,
            trigger_price,
        }
    }

    /// Creates a new auction-only error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// let error = ExecutionError::auction_only();
    /// assert!(error.is_auction_only());
    /// ```
    #[inline]
    pub fn auction_only() -> Self {
        Self::AuctionOnly
    }

    /// Creates a new insufficient liquidity error.
    ///
    /// # Arguments
    ///
    /// * `requested` - Number of shares requested
    /// * `fillable` - Number of shares that could be filled
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// let error = ExecutionError::insufficient_liquidity(1000, 500);
    /// assert!(error.is_insufficient_liquidity());
    /// ```
    #[inline]
    pub fn insufficient_liquidity(requested: i64, fillable: i64) -> Self {
        Self::InsufficientLiquidity {
            requested,
            fillable,
        }
    }

    /// Creates a new price out of limits error.
    ///
    /// # Arguments
    ///
    /// * `price` - The rejected order price
    /// * `lower` - Lower price limit (하한가)
    /// * `upper` - Upper price limit (상한가)
    #[inline]
    pub fn price_out_of_limits(price: i64, lower: i64, upper: i64) -> Self {
        Self::PriceOutOfLimits {
            price,
            lower,
            upper,
        }
    }

    /// Creates a new not tick-aligned error.
    ///
    /// # Arguments
    ///
    /// * `price` - The rejected order price
    /// * `tick_size` - The required tick size
    #[inline]
    pub fn not_tick_aligned(price: i64, tick_size: i64) -> Self {
        Self::NotTickAligned { price, tick_size }
    }

    /// Creates a new insufficient cash error.
    ///
    /// # Arguments
    ///
    /// * `required` - Cash required for the order
    /// * `available` - Cash available in portfolio
    #[inline]
    pub fn insufficient_cash(required: i64, available: i64) -> Self {
        Self::InsufficientCash {
            required,
            available,
        }
    }

    /// Creates a new no position error.
    ///
    /// # Arguments
    ///
    /// * `asset_idx` - The asset index that was not found
    #[inline]
    pub fn no_position(asset_idx: usize) -> Self {
        Self::NoPosition { asset_idx }
    }

    /// Returns `true` if this is a VI halt error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// assert!(ExecutionError::vi_halt(1000, 70000).is_vi_halt());
    /// assert!(!ExecutionError::auction_only().is_vi_halt());
    /// ```
    #[inline]
    pub fn is_vi_halt(&self) -> bool {
        matches!(self, Self::ViHalt { .. })
    }

    /// Returns `true` if this is an auction-only error.
    #[inline]
    pub fn is_auction_only(&self) -> bool {
        matches!(self, Self::AuctionOnly)
    }

    /// Returns `true` if this is an insufficient liquidity error.
    #[inline]
    pub fn is_insufficient_liquidity(&self) -> bool {
        matches!(self, Self::InsufficientLiquidity { .. })
    }

    /// Returns `true` if this is a price out of limits error.
    #[inline]
    pub fn is_price_out_of_limits(&self) -> bool {
        matches!(self, Self::PriceOutOfLimits { .. })
    }

    /// Returns `true` if this is a not tick-aligned error.
    #[inline]
    pub fn is_not_tick_aligned(&self) -> bool {
        matches!(self, Self::NotTickAligned { .. })
    }

    /// Returns `true` if this is an insufficient cash error.
    #[inline]
    pub fn is_insufficient_cash(&self) -> bool {
        matches!(self, Self::InsufficientCash { .. })
    }

    /// Returns `true` if this is a no position error.
    #[inline]
    pub fn is_no_position(&self) -> bool {
        matches!(self, Self::NoPosition { .. })
    }

    /// Returns the VI halt until timestamp, if this is a VI halt error.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// let error = ExecutionError::vi_halt(1735123456, 70000);
    /// assert_eq!(error.vi_halt_until_ts(), Some(1735123456));
    ///
    /// let error = ExecutionError::auction_only();
    /// assert_eq!(error.vi_halt_until_ts(), None);
    /// ```
    #[inline]
    pub fn vi_halt_until_ts(&self) -> Option<i64> {
        match self {
            Self::ViHalt { until_ts, .. } => Some(*until_ts),
            _ => None,
        }
    }

    /// Returns the VI trigger price, if this is a VI halt error.
    #[inline]
    pub fn vi_trigger_price(&self) -> Option<i64> {
        match self {
            Self::ViHalt { trigger_price, .. } => Some(*trigger_price),
            _ => None,
        }
    }

    /// Returns the Korean name for this error type.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionError;
    ///
    /// assert_eq!(ExecutionError::vi_halt(0, 0).korean_name(), "VI 발동");
    /// assert_eq!(ExecutionError::auction_only().korean_name(), "동시호가");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            Self::ViHalt { .. } => "VI 발동",
            Self::AuctionOnly => "동시호가",
            Self::InsufficientLiquidity { .. } => "유동성 부족",
            Self::PriceOutOfLimits { .. } => "가격제한폭 초과",
            Self::NotTickAligned { .. } => "호가단위 불일치",
            Self::InsufficientCash { .. } => "잔고 부족",
            Self::NoPosition { .. } => "보유 종목 없음",
        }
    }

    /// Returns `true` if the error is recoverable (can retry later).
    ///
    /// - VI halt: Recoverable (wait for cooling period)
    /// - Auction only: Recoverable (wait for continuous phase)
    /// - Insufficient liquidity: Not recoverable (volume constraint)
    /// - Price limits: Not recoverable (day's limit reached)
    /// - Other: Not recoverable
    #[inline]
    pub fn is_recoverable(&self) -> bool {
        matches!(self, Self::ViHalt { .. } | Self::AuctionOnly)
    }
}

/// Checks if an order can be executed given the current trading state.
///
/// This function validates that trading is allowed before order execution.
/// It respects the backtest fidelity level:
///
/// - **DailyBars**: Always returns `Ok(())` - VI is modeled as slippage
/// - **Intraday**: Checks trading state and returns appropriate errors
///
/// # Arguments
///
/// * `state` - Current trading state of the stock
/// * `simulate_vi` - Whether to simulate VI halts (from fidelity setting)
///
/// # Returns
///
/// - `Ok(())` if trading is allowed
/// - `Err(ExecutionError::ViHalt)` if stock is in VI halt
/// - `Err(ExecutionError::AuctionOnly)` if in auction phase
///
/// # Examples
///
/// ```
/// use krx_backtest_core::execution::{TradingState, ExecutionError, check_trading_allowed};
///
/// // DailyBars mode: always allowed (VI as slippage)
/// let result = check_trading_allowed(&TradingState::ViHalt { until_ts: 1000, trigger_price: 70000 }, false);
/// assert!(result.is_ok());
///
/// // Intraday mode: VI halt rejected
/// let result = check_trading_allowed(&TradingState::ViHalt { until_ts: 1000, trigger_price: 70000 }, true);
/// assert!(result.is_err());
/// assert!(result.unwrap_err().is_vi_halt());
///
/// // Continuous trading: always allowed
/// let result = check_trading_allowed(&TradingState::Continuous, true);
/// assert!(result.is_ok());
/// ```
#[inline]
pub fn check_trading_allowed(
    state: &TradingState,
    simulate_vi: bool,
) -> Result<(), ExecutionError> {
    // If not simulating VI (DailyBars mode), always allow trading
    // VI impact is already baked into slippage for daily bar backtests
    if !simulate_vi {
        return Ok(());
    }

    // Intraday mode: check actual trading state
    match state {
        TradingState::Continuous => Ok(()),
        TradingState::ViHalt {
            until_ts,
            trigger_price,
        } => Err(ExecutionError::vi_halt(*until_ts, *trigger_price)),
        TradingState::Auction => Err(ExecutionError::auction_only()),
    }
}

/// Trading state for a stock during backtest execution.
///
/// Tracks whether a stock is in normal continuous trading, VI halt, or auction phase.
/// This is essential for realistic backtesting of intraday strategies that need to
/// respect KRX trading rules.
///
/// # State Transitions
///
/// ```text
///                  ┌─────────────────────┐
///                  │                     │
///                  ▼                     │
///    ┌────────────────────────┐          │
///    │      Auction           │◀─────────┤
///    │  (Opening/Closing)     │          │
///    └───────────┬────────────┘          │
///                │                       │
///                │ session starts        │ session ends
///                ▼                       │
///    ┌────────────────────────┐          │
///    │     Continuous         │──────────┘
///    │   (Normal Trading)     │
///    └───────────┬────────────┘
///                │
///                │ VI triggered
///                ▼
///    ┌────────────────────────┐
///    │       ViHalt           │
///    │  (120s cooling period) │
///    └───────────┬────────────┘
///                │
///                │ cooling period ends
///                ▼
///    ┌────────────────────────┐
///    │      Auction           │
///    │  (Single-price match)  │
///    └───────────┬────────────┘
///                │
///                │ match completes
///                ▼
///    ┌────────────────────────┐
///    │     Continuous         │
///    │  (Resume trading)      │
///    └────────────────────────┘
/// ```
///
/// # Examples
///
/// ```
/// use krx_backtest_core::execution::TradingState;
///
/// // Check if trading is currently allowed
/// let state = TradingState::Continuous;
/// if state.is_trading_allowed() {
///     println!("Can execute market orders");
/// }
///
/// // Handle VI halt state
/// let vi_state = TradingState::ViHalt {
///     until_ts: 1735123456,
///     trigger_price: 70000,
/// };
/// if vi_state.is_vi_halt() {
///     println!("Trading halted until timestamp {}", vi_state.vi_until_ts().unwrap());
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TradingState {
    /// Normal continuous trading.
    ///
    /// During this phase:
    /// - Market orders and limit orders are allowed
    /// - Price discovery happens through continuous matching
    /// - VI monitoring is active
    ///
    /// This is the default state for most of the trading day (09:00-15:20 KST).
    Continuous,

    /// Volatility Interruption (VI) halt.
    ///
    /// When triggered, trading is suspended for a cooling period:
    /// - **Cooling period**: 120 seconds (2 minutes)
    /// - **Recovery**: Single-price auction after cooling period
    /// - **Max triggers**: 5 per day per stock
    ///
    /// # Fields
    ///
    /// - `until_ts`: Unix timestamp (seconds since epoch) when the halt ends
    /// - `trigger_price`: The price (in KRW) that triggered the VI
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let halt = TradingState::ViHalt {
    ///     until_ts: 1735123456,
    ///     trigger_price: 70000,
    /// };
    /// assert!(halt.is_vi_halt());
    /// assert!(!halt.is_trading_allowed());
    /// ```
    ViHalt {
        /// Unix timestamp when the halt ends and auction begins.
        until_ts: i64,
        /// The price (in KRW) that triggered the VI.
        trigger_price: i64,
    },

    /// Auction phase (opening, closing, or post-VI).
    ///
    /// During auction phases:
    /// - Only limit orders are accepted
    /// - Orders are matched at a single clearing price
    /// - No immediate execution
    ///
    /// This state represents:
    /// - **Opening auction**: 08:30-09:00 KST
    /// - **Closing auction**: 15:20-15:30 KST
    /// - **Post-VI auction**: After VI cooling period ends
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let auction = TradingState::Auction;
    /// assert!(auction.is_auction());
    /// // Limit orders are allowed during auctions, but market orders are not
    /// ```
    Auction,
}

impl TradingState {
    /// Returns `true` if market orders can be executed immediately.
    ///
    /// Trading is only allowed during `Continuous` phase. During `ViHalt`
    /// and `Auction` phases, market orders would either be rejected or
    /// queued for later execution.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert!(TradingState::Continuous.is_trading_allowed());
    /// assert!(!TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.is_trading_allowed());
    /// assert!(!TradingState::Auction.is_trading_allowed());
    /// ```
    #[inline]
    pub fn is_trading_allowed(&self) -> bool {
        matches!(self, TradingState::Continuous)
    }

    /// Returns `true` if the stock is currently in VI halt.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert!(!TradingState::Continuous.is_vi_halt());
    /// assert!(TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.is_vi_halt());
    /// assert!(!TradingState::Auction.is_vi_halt());
    /// ```
    #[inline]
    pub fn is_vi_halt(&self) -> bool {
        matches!(self, TradingState::ViHalt { .. })
    }

    /// Returns `true` if currently in an auction phase.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert!(!TradingState::Continuous.is_auction());
    /// assert!(!TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.is_auction());
    /// assert!(TradingState::Auction.is_auction());
    /// ```
    #[inline]
    pub fn is_auction(&self) -> bool {
        matches!(self, TradingState::Auction)
    }

    /// Returns `true` if currently in continuous trading.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert!(TradingState::Continuous.is_continuous());
    /// assert!(!TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.is_continuous());
    /// assert!(!TradingState::Auction.is_continuous());
    /// ```
    #[inline]
    pub fn is_continuous(&self) -> bool {
        matches!(self, TradingState::Continuous)
    }

    /// Returns the timestamp when VI halt ends, if in VI halt state.
    ///
    /// # Returns
    ///
    /// - `Some(i64)` - Unix timestamp when halt ends
    /// - `None` - If not in VI halt state
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let halt = TradingState::ViHalt { until_ts: 1735123456, trigger_price: 70000 };
    /// assert_eq!(halt.vi_until_ts(), Some(1735123456));
    ///
    /// assert_eq!(TradingState::Continuous.vi_until_ts(), None);
    /// assert_eq!(TradingState::Auction.vi_until_ts(), None);
    /// ```
    #[inline]
    pub fn vi_until_ts(&self) -> Option<i64> {
        match self {
            TradingState::ViHalt { until_ts, .. } => Some(*until_ts),
            _ => None,
        }
    }

    /// Returns the price that triggered VI halt, if in VI halt state.
    ///
    /// # Returns
    ///
    /// - `Some(i64)` - Trigger price in KRW
    /// - `None` - If not in VI halt state
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let halt = TradingState::ViHalt { until_ts: 1735123456, trigger_price: 70000 };
    /// assert_eq!(halt.vi_trigger_price(), Some(70000));
    ///
    /// assert_eq!(TradingState::Continuous.vi_trigger_price(), None);
    /// assert_eq!(TradingState::Auction.vi_trigger_price(), None);
    /// ```
    #[inline]
    pub fn vi_trigger_price(&self) -> Option<i64> {
        match self {
            TradingState::ViHalt { trigger_price, .. } => Some(*trigger_price),
            _ => None,
        }
    }

    /// Returns the Korean name for this trading state.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert_eq!(TradingState::Continuous.korean_name(), "정규장");
    /// assert_eq!(TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.korean_name(), "VI 발동");
    /// assert_eq!(TradingState::Auction.korean_name(), "동시호가");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            TradingState::Continuous => "정규장",
            TradingState::ViHalt { .. } => "VI 발동",
            TradingState::Auction => "동시호가",
        }
    }

    /// Returns a descriptive name for this trading state.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// assert_eq!(TradingState::Continuous.name(), "continuous");
    /// assert_eq!(TradingState::ViHalt { until_ts: 0, trigger_price: 0 }.name(), "vi_halt");
    /// assert_eq!(TradingState::Auction.name(), "auction");
    /// ```
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            TradingState::Continuous => "continuous",
            TradingState::ViHalt { .. } => "vi_halt",
            TradingState::Auction => "auction",
        }
    }

    /// Checks if trading can resume at the given timestamp.
    ///
    /// For `ViHalt` state, returns `true` if the current timestamp is >= halt end time.
    /// For other states, always returns `true`.
    ///
    /// # Arguments
    ///
    /// * `current_ts` - Current Unix timestamp to check against
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let halt = TradingState::ViHalt { until_ts: 1000, trigger_price: 70000 };
    ///
    /// // Before halt ends
    /// assert!(!halt.can_resume_at(500));
    /// assert!(!halt.can_resume_at(999));
    ///
    /// // At or after halt ends
    /// assert!(halt.can_resume_at(1000));
    /// assert!(halt.can_resume_at(1001));
    ///
    /// // Non-halt states always can "resume"
    /// assert!(TradingState::Continuous.can_resume_at(0));
    /// assert!(TradingState::Auction.can_resume_at(0));
    /// ```
    #[inline]
    pub fn can_resume_at(&self, current_ts: i64) -> bool {
        match self {
            TradingState::ViHalt { until_ts, .. } => current_ts >= *until_ts,
            _ => true,
        }
    }

    /// Creates a VI halt state with the given duration.
    ///
    /// This is a convenience constructor that calculates the halt end time
    /// from the current timestamp and cooling period.
    ///
    /// # Arguments
    ///
    /// * `current_ts` - Current Unix timestamp when VI triggered
    /// * `cooling_seconds` - Duration of the cooling period (typically 120)
    /// * `trigger_price` - The price that triggered the VI
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// // Create VI halt at timestamp 1000 with 120 second cooling period
    /// let halt = TradingState::vi_halt_for(1000, 120, 70000);
    /// assert!(halt.is_vi_halt());
    /// assert_eq!(halt.vi_until_ts(), Some(1120));  // 1000 + 120
    /// assert_eq!(halt.vi_trigger_price(), Some(70000));
    /// ```
    #[inline]
    pub fn vi_halt_for(current_ts: i64, cooling_seconds: i64, trigger_price: i64) -> Self {
        TradingState::ViHalt {
            until_ts: current_ts + cooling_seconds,
            trigger_price,
        }
    }

    /// Standard VI cooling period in seconds (2 minutes).
    pub const VI_COOLING_PERIOD_SECONDS: i64 = 120;

    /// Maximum VI triggers per day per stock.
    pub const MAX_VI_TRIGGERS_PER_DAY: u8 = 5;
}

// =============================================================================
// Execution Model for Volume-Based Partial Fills
// =============================================================================

/// Configuration for volume-based execution modeling.
///
/// This model limits order fills based on available bar volume to simulate
/// realistic market impact and liquidity constraints in backtesting.
///
/// # Volume Participation
///
/// The `max_volume_participation` parameter limits how much of a bar's volume
/// an order can consume. For example, with 10% participation:
/// - Bar volume: 100,000 shares
/// - Max fillable: 10,000 shares (10% of 100,000)
///
/// This prevents unrealistic fills where a single order would consume
/// all available liquidity.
///
/// # Minimum Fill Ratio
///
/// The `min_fill_ratio` parameter sets a threshold for order execution.
/// If the fillable quantity is less than `order_qty * min_fill_ratio`,
/// the order is rejected (returns 0) rather than partially filled.
///
/// This prevents tiny fills that aren't worth the transaction costs.
///
/// # Usage
///
/// ```
/// use krx_backtest_core::execution::{ExecutionModel, calculate_fillable_qty};
///
/// // Default model: 10% participation, 50% minimum fill
/// let model = ExecutionModel::default();
///
/// // Order 1000 shares with 5000 volume
/// // Max fill = 5000 * 0.1 = 500 shares (10% of volume)
/// // 500 >= 1000 * 0.5 = 500, so order is executed
/// let fill = calculate_fillable_qty(1000, 5000, &model);
/// assert_eq!(fill, 500);
///
/// // Order 100 shares with 50000 volume
/// // Max fill = 50000 * 0.1 = 5000 shares
/// // min(100, 5000) = 100 (fully filled)
/// let fill = calculate_fillable_qty(100, 50000, &model);
/// assert_eq!(fill, 100);
/// ```
///
/// # Korean Market Context
///
/// - Korean retail stocks can have low liquidity (few million KRW/day)
/// - KOSPI large caps (Samsung, SK Hynix) have deep liquidity
/// - 10% participation is conservative for Korean market
/// - VI (Volatility Interruption) can further reduce liquidity during halts
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecutionModel {
    /// Maximum percentage of bar volume that can be filled.
    ///
    /// Default: 0.1 (10%)
    /// Range: 0.0 to 1.0 (0% to 100%)
    ///
    /// Example: With 10% participation and 100,000 volume bar,
    /// maximum fillable quantity is 10,000 shares.
    pub max_volume_participation: f64,

    /// Minimum ratio of order that must be fillable for execution.
    ///
    /// Default: 0.5 (50%)
    /// Range: 0.0 to 1.0 (0% to 100%)
    ///
    /// If fillable_qty < order_qty * min_fill_ratio, order is rejected.
    /// This prevents tiny partial fills that aren't worth transaction costs.
    pub min_fill_ratio: f64,
}

impl ExecutionModel {
    /// Creates a new execution model with custom parameters.
    ///
    /// # Arguments
    ///
    /// * `max_volume_participation` - Maximum fraction of bar volume to fill (0.0 to 1.0)
    /// * `min_fill_ratio` - Minimum fill ratio to execute order (0.0 to 1.0)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// // Conservative model: 5% participation, 75% minimum fill
    /// let model = ExecutionModel::new(0.05, 0.75);
    /// assert_eq!(model.max_volume_participation(), 0.05);
    /// assert_eq!(model.min_fill_ratio(), 0.75);
    /// ```
    #[inline]
    pub const fn new(max_volume_participation: f64, min_fill_ratio: f64) -> Self {
        Self {
            max_volume_participation,
            min_fill_ratio,
        }
    }

    /// Creates an execution model with no volume limits.
    ///
    /// This is useful for backtests that assume infinite liquidity,
    /// or when testing strategy logic without execution constraints.
    ///
    /// - `max_volume_participation`: 1.0 (100% of volume)
    /// - `min_fill_ratio`: 0.0 (any fill ratio accepted)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::{ExecutionModel, calculate_fillable_qty};
    ///
    /// let model = ExecutionModel::no_limit();
    ///
    /// // Can fill entire order regardless of volume
    /// let fill = calculate_fillable_qty(10000, 5000, &model);
    /// assert_eq!(fill, 5000);  // Limited only by available volume
    /// ```
    #[inline]
    pub const fn no_limit() -> Self {
        Self {
            max_volume_participation: 1.0,
            min_fill_ratio: 0.0,
        }
    }

    /// Creates a conservative execution model for low-liquidity stocks.
    ///
    /// - `max_volume_participation`: 0.05 (5% of volume)
    /// - `min_fill_ratio`: 0.7 (70% minimum fill)
    ///
    /// Suitable for KOSDAQ small caps and illiquid KOSPI stocks.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// let model = ExecutionModel::conservative();
    /// assert_eq!(model.max_volume_participation(), 0.05);
    /// assert_eq!(model.min_fill_ratio(), 0.7);
    /// ```
    #[inline]
    pub const fn conservative() -> Self {
        Self {
            max_volume_participation: 0.05,
            min_fill_ratio: 0.7,
        }
    }

    /// Creates an aggressive execution model for high-liquidity stocks.
    ///
    /// - `max_volume_participation`: 0.2 (20% of volume)
    /// - `min_fill_ratio`: 0.3 (30% minimum fill)
    ///
    /// Suitable for KOSPI large caps (Samsung, SK Hynix, POSCO, etc.).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// let model = ExecutionModel::aggressive();
    /// assert_eq!(model.max_volume_participation(), 0.2);
    /// assert_eq!(model.min_fill_ratio(), 0.3);
    /// ```
    #[inline]
    pub const fn aggressive() -> Self {
        Self {
            max_volume_participation: 0.2,
            min_fill_ratio: 0.3,
        }
    }

    /// Returns the maximum volume participation rate.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// let model = ExecutionModel::default();
    /// assert_eq!(model.max_volume_participation(), 0.1);
    /// ```
    #[inline]
    pub const fn max_volume_participation(&self) -> f64 {
        self.max_volume_participation
    }

    /// Returns the minimum fill ratio.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// let model = ExecutionModel::default();
    /// assert_eq!(model.min_fill_ratio(), 0.5);
    /// ```
    #[inline]
    pub const fn min_fill_ratio(&self) -> f64 {
        self.min_fill_ratio
    }

    /// Validates the model parameters.
    ///
    /// Returns a list of validation errors (empty if valid).
    ///
    /// # Validation Rules
    ///
    /// - `max_volume_participation` must be between 0.0 and 1.0
    /// - `min_fill_ratio` must be between 0.0 and 1.0
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// // Valid model
    /// let model = ExecutionModel::default();
    /// assert!(model.validate().is_empty());
    ///
    /// // Invalid model
    /// let invalid = ExecutionModel::new(1.5, -0.1);
    /// let errors = invalid.validate();
    /// assert_eq!(errors.len(), 2);
    /// ```
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        if self.max_volume_participation < 0.0 || self.max_volume_participation > 1.0 {
            errors.push(format!(
                "max_volume_participation must be between 0.0 and 1.0, got {}",
                self.max_volume_participation
            ));
        }

        if self.min_fill_ratio < 0.0 || self.min_fill_ratio > 1.0 {
            errors.push(format!(
                "min_fill_ratio must be between 0.0 and 1.0, got {}",
                self.min_fill_ratio
            ));
        }

        errors
    }

    /// Checks if the model parameters are valid.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// assert!(ExecutionModel::default().is_valid());
    /// assert!(!ExecutionModel::new(1.5, 0.5).is_valid());
    /// ```
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.validate().is_empty()
    }
}

impl Default for ExecutionModel {
    /// Creates the default execution model.
    ///
    /// - `max_volume_participation`: 0.1 (10%)
    /// - `min_fill_ratio`: 0.5 (50%)
    ///
    /// These defaults are conservative and suitable for most Korean stocks.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::ExecutionModel;
    ///
    /// let model = ExecutionModel::default();
    /// assert_eq!(model.max_volume_participation, 0.1);
    /// assert_eq!(model.min_fill_ratio, 0.5);
    /// ```
    fn default() -> Self {
        Self {
            max_volume_participation: 0.1,
            min_fill_ratio: 0.5,
        }
    }
}

impl std::fmt::Display for ExecutionModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ExecutionModel(participation={:.1}%, min_fill={:.1}%)",
            self.max_volume_participation * 100.0,
            self.min_fill_ratio * 100.0
        )
    }
}

/// Calculates the fillable quantity based on volume participation constraints.
///
/// This function implements realistic execution modeling by limiting order fills
/// based on available bar volume. It prevents unrealistic backtests where orders
/// consume more liquidity than would be available in actual trading.
///
/// # Algorithm
///
/// 1. Calculate max_fill = bar_volume × max_volume_participation
/// 2. Calculate fillable = min(order_qty, max_fill)
/// 3. If fillable >= order_qty × min_fill_ratio, return fillable
/// 4. Otherwise, return 0 (order rejected due to insufficient liquidity)
///
/// # Arguments
///
/// * `order_qty` - Desired order quantity (shares)
/// * `bar_volume` - Available volume in the bar (shares)
/// * `model` - Execution model parameters
///
/// # Returns
///
/// * Fillable quantity (0 if order should be rejected)
///
/// # Examples
///
/// ```
/// use krx_backtest_core::execution::{ExecutionModel, calculate_fillable_qty};
///
/// let model = ExecutionModel::default();  // 10% participation, 50% min fill
///
/// // Test case 1: Order 1000, volume 5000
/// // Max fill = 5000 * 0.1 = 500
/// // 500 >= 1000 * 0.5 = 500 ✓, return 500
/// assert_eq!(calculate_fillable_qty(1000, 5000, &model), 500);
///
/// // Test case 2: Order 100, volume 50000
/// // Max fill = 50000 * 0.1 = 5000
/// // min(100, 5000) = 100 (fully filled)
/// assert_eq!(calculate_fillable_qty(100, 50000, &model), 100);
///
/// // Test case 3: Order 1000, volume 1000
/// // Max fill = 1000 * 0.1 = 100
/// // 100 < 1000 * 0.5 = 500 ✗, rejected
/// assert_eq!(calculate_fillable_qty(1000, 1000, &model), 0);
/// ```
///
/// # Edge Cases
///
/// - Zero order quantity: Returns 0
/// - Zero bar volume: Returns 0
/// - Negative order quantity: Returns 0
///
/// # Korean Market Notes
///
/// - Volume is in shares (주)
/// - 10% participation is conservative for KOSPI large caps
/// - Consider using `ExecutionModel::conservative()` for KOSDAQ small caps
#[inline]
pub fn calculate_fillable_qty(order_qty: i64, bar_volume: u64, model: &ExecutionModel) -> i64 {
    if order_qty <= 0 || bar_volume == 0 {
        return 0;
    }

    let max_fill = (bar_volume as f64 * model.max_volume_participation).floor() as i64;
    let fillable = order_qty.min(max_fill);
    let min_required = (order_qty as f64 * model.min_fill_ratio).ceil() as i64;

    if fillable >= min_required {
        fillable
    } else {
        0
    }
}

// =============================================================================
// Trading State (existing implementation)
// =============================================================================

impl Default for TradingState {
    /// Default state is `Continuous` (normal trading).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_backtest_core::execution::TradingState;
    ///
    /// let state = TradingState::default();
    /// assert_eq!(state, TradingState::Continuous);
    /// assert!(state.is_trading_allowed());
    /// ```
    fn default() -> Self {
        TradingState::Continuous
    }
}

impl std::fmt::Display for TradingState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TradingState::Continuous => write!(f, "Continuous"),
            TradingState::ViHalt {
                until_ts,
                trigger_price,
            } => {
                write!(f, "ViHalt(until={}, trigger={})", until_ts, trigger_price)
            }
            TradingState::Auction => write!(f, "Auction"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== Basic Construction Tests ====================

    #[test]
    fn test_trading_state_continuous() {
        let state = TradingState::Continuous;
        assert!(state.is_continuous());
        assert!(!state.is_vi_halt());
        assert!(!state.is_auction());
    }

    #[test]
    fn test_trading_state_vi_halt() {
        let state = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert!(!state.is_continuous());
        assert!(state.is_vi_halt());
        assert!(!state.is_auction());
    }

    #[test]
    fn test_trading_state_auction() {
        let state = TradingState::Auction;
        assert!(!state.is_continuous());
        assert!(!state.is_vi_halt());
        assert!(state.is_auction());
    }

    // ==================== is_trading_allowed Tests ====================

    #[test]
    fn test_is_trading_allowed_continuous() {
        assert!(TradingState::Continuous.is_trading_allowed());
    }

    #[test]
    fn test_is_trading_allowed_vi_halt() {
        let halt = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert!(!halt.is_trading_allowed());
    }

    #[test]
    fn test_is_trading_allowed_auction() {
        assert!(!TradingState::Auction.is_trading_allowed());
    }

    // ==================== is_vi_halt Tests ====================

    #[test]
    fn test_is_vi_halt_continuous() {
        assert!(!TradingState::Continuous.is_vi_halt());
    }

    #[test]
    fn test_is_vi_halt_vi_halt() {
        let halt = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert!(halt.is_vi_halt());
    }

    #[test]
    fn test_is_vi_halt_auction() {
        assert!(!TradingState::Auction.is_vi_halt());
    }

    // ==================== VI Field Accessor Tests ====================

    #[test]
    fn test_vi_until_ts() {
        let halt = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert_eq!(halt.vi_until_ts(), Some(1735123456));
        assert_eq!(TradingState::Continuous.vi_until_ts(), None);
        assert_eq!(TradingState::Auction.vi_until_ts(), None);
    }

    #[test]
    fn test_vi_trigger_price() {
        let halt = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert_eq!(halt.vi_trigger_price(), Some(70000));
        assert_eq!(TradingState::Continuous.vi_trigger_price(), None);
        assert_eq!(TradingState::Auction.vi_trigger_price(), None);
    }

    // ==================== can_resume_at Tests ====================

    #[test]
    fn test_can_resume_at_before_halt_ends() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        assert!(!halt.can_resume_at(500));
        assert!(!halt.can_resume_at(999));
    }

    #[test]
    fn test_can_resume_at_when_halt_ends() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        assert!(halt.can_resume_at(1000));
    }

    #[test]
    fn test_can_resume_at_after_halt_ends() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        assert!(halt.can_resume_at(1001));
        assert!(halt.can_resume_at(9999));
    }

    #[test]
    fn test_can_resume_at_non_halt_states() {
        assert!(TradingState::Continuous.can_resume_at(0));
        assert!(TradingState::Continuous.can_resume_at(999999));
        assert!(TradingState::Auction.can_resume_at(0));
        assert!(TradingState::Auction.can_resume_at(999999));
    }

    // ==================== vi_halt_for Constructor Tests ====================

    #[test]
    fn test_vi_halt_for() {
        let halt = TradingState::vi_halt_for(1000, 120, 70000);
        assert!(halt.is_vi_halt());
        assert_eq!(halt.vi_until_ts(), Some(1120));
        assert_eq!(halt.vi_trigger_price(), Some(70000));
    }

    #[test]
    fn test_vi_halt_for_standard_cooling() {
        let halt = TradingState::vi_halt_for(1000, TradingState::VI_COOLING_PERIOD_SECONDS, 70000);
        assert_eq!(halt.vi_until_ts(), Some(1120)); // 1000 + 120
    }

    #[test]
    fn test_vi_halt_for_zero_cooling() {
        let halt = TradingState::vi_halt_for(1000, 0, 70000);
        assert_eq!(halt.vi_until_ts(), Some(1000));
    }

    // ==================== Name Tests ====================

    #[test]
    fn test_name() {
        assert_eq!(TradingState::Continuous.name(), "continuous");
        assert_eq!(
            TradingState::ViHalt {
                until_ts: 0,
                trigger_price: 0
            }
            .name(),
            "vi_halt"
        );
        assert_eq!(TradingState::Auction.name(), "auction");
    }

    #[test]
    fn test_korean_name() {
        assert_eq!(TradingState::Continuous.korean_name(), "정규장");
        assert_eq!(
            TradingState::ViHalt {
                until_ts: 0,
                trigger_price: 0
            }
            .korean_name(),
            "VI 발동"
        );
        assert_eq!(TradingState::Auction.korean_name(), "동시호가");
    }

    // ==================== Default Tests ====================

    #[test]
    fn test_default() {
        let state = TradingState::default();
        assert_eq!(state, TradingState::Continuous);
        assert!(state.is_trading_allowed());
    }

    // ==================== Display Tests ====================

    #[test]
    fn test_display_continuous() {
        let state = TradingState::Continuous;
        assert_eq!(format!("{}", state), "Continuous");
    }

    #[test]
    fn test_display_vi_halt() {
        let state = TradingState::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert_eq!(
            format!("{}", state),
            "ViHalt(until=1735123456, trigger=70000)"
        );
    }

    #[test]
    fn test_display_auction() {
        let state = TradingState::Auction;
        assert_eq!(format!("{}", state), "Auction");
    }

    // ==================== Derive Trait Tests ====================

    #[test]
    fn test_clone() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        let cloned = halt;
        assert_eq!(halt, cloned);
    }

    #[test]
    fn test_copy() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        let copied = halt; // Copy, not move
        assert_eq!(halt, copied); // Original still valid
    }

    #[test]
    fn test_debug() {
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        let debug_str = format!("{:?}", halt);
        assert!(debug_str.contains("ViHalt"));
        assert!(debug_str.contains("1000"));
        assert!(debug_str.contains("70000"));
    }

    #[test]
    fn test_eq() {
        assert_eq!(TradingState::Continuous, TradingState::Continuous);
        assert_eq!(TradingState::Auction, TradingState::Auction);
        assert_eq!(
            TradingState::ViHalt {
                until_ts: 1000,
                trigger_price: 70000
            },
            TradingState::ViHalt {
                until_ts: 1000,
                trigger_price: 70000
            }
        );

        // Different variants
        assert_ne!(TradingState::Continuous, TradingState::Auction);
        assert_ne!(
            TradingState::Continuous,
            TradingState::ViHalt {
                until_ts: 0,
                trigger_price: 0
            }
        );

        // Different field values
        assert_ne!(
            TradingState::ViHalt {
                until_ts: 1000,
                trigger_price: 70000
            },
            TradingState::ViHalt {
                until_ts: 2000,
                trigger_price: 70000
            }
        );
        assert_ne!(
            TradingState::ViHalt {
                until_ts: 1000,
                trigger_price: 70000
            },
            TradingState::ViHalt {
                until_ts: 1000,
                trigger_price: 80000
            }
        );
    }

    #[test]
    fn test_hash() {
        use std::collections::HashSet;

        let mut set = HashSet::new();
        set.insert(TradingState::Continuous);
        set.insert(TradingState::Auction);
        set.insert(TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        });

        assert_eq!(set.len(), 3);

        // Duplicate insertion
        set.insert(TradingState::Continuous);
        assert_eq!(set.len(), 3);

        // Contains checks
        assert!(set.contains(&TradingState::Continuous));
        assert!(set.contains(&TradingState::Auction));
        assert!(set.contains(&TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000
        }));

        // Different VI halt not in set
        assert!(!set.contains(&TradingState::ViHalt {
            until_ts: 2000,
            trigger_price: 70000
        }));
    }

    // ==================== Constants Tests ====================

    #[test]
    fn test_vi_cooling_period_constant() {
        assert_eq!(TradingState::VI_COOLING_PERIOD_SECONDS, 120);
    }

    #[test]
    fn test_max_vi_triggers_constant() {
        assert_eq!(TradingState::MAX_VI_TRIGGERS_PER_DAY, 5);
    }

    // ==================== State Transition Tests ====================

    #[test]
    fn test_state_transition_continuous_to_vi_halt() {
        // Simulate VI trigger during continuous trading
        let _continuous = TradingState::Continuous;

        // VI triggered - create halt state
        let halt = TradingState::vi_halt_for(1000, TradingState::VI_COOLING_PERIOD_SECONDS, 70000);

        assert!(halt.is_vi_halt());
        assert!(!halt.is_trading_allowed());
        assert_eq!(halt.vi_until_ts(), Some(1120));
    }

    #[test]
    fn test_state_transition_vi_halt_to_auction() {
        // After cooling period ends, move to auction
        let halt = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };

        // Check if can resume at various times
        assert!(!halt.can_resume_at(999));
        assert!(halt.can_resume_at(1000));

        // Once can_resume_at returns true, system would transition to Auction
        let _auction = TradingState::Auction;
    }

    #[test]
    fn test_state_transition_auction_to_continuous() {
        // After auction matching completes, resume continuous trading
        let _auction = TradingState::Auction;
        let continuous = TradingState::Continuous;

        assert!(continuous.is_trading_allowed());
    }

    // ==================== Real-World Scenario Tests ====================

    #[test]
    fn test_samsung_vi_scenario() {
        // Simulate Samsung (005930) VI trigger
        // Stock trading at 70,000 KRW, VI triggered at 72,100 (3%+ for KOSPI200)

        let trigger_time = 1735120000i64; // Some timestamp during trading
        let trigger_price = 72100i64;

        // Create VI halt
        let halt = TradingState::vi_halt_for(
            trigger_time,
            TradingState::VI_COOLING_PERIOD_SECONDS,
            trigger_price,
        );

        assert!(halt.is_vi_halt());
        assert_eq!(halt.vi_trigger_price(), Some(72100));
        assert_eq!(halt.vi_until_ts(), Some(trigger_time + 120));

        // During cooling period
        assert!(!halt.can_resume_at(trigger_time + 60));

        // After cooling period
        assert!(halt.can_resume_at(trigger_time + 120));
        assert!(halt.can_resume_at(trigger_time + 180));
    }

    #[test]
    fn test_multiple_vi_triggers() {
        // Test that we can create multiple VI states (for tracking multiple triggers)
        let halts: Vec<TradingState> = (0..TradingState::MAX_VI_TRIGGERS_PER_DAY)
            .map(|i| {
                TradingState::vi_halt_for(
                    1000 + (i as i64 * 300), // Each trigger 5 minutes apart
                    TradingState::VI_COOLING_PERIOD_SECONDS,
                    70000 + (i as i64 * 100), // Price increasing
                )
            })
            .collect();

        assert_eq!(halts.len(), 5);

        // Each halt should be unique
        for (i, halt) in halts.iter().enumerate() {
            assert!(halt.is_vi_halt());
            assert_eq!(halt.vi_trigger_price(), Some(70000 + (i as i64 * 100)));
        }
    }

    // ==================== ExecutionModel Tests ====================

    #[test]
    fn test_execution_model_default() {
        let model = ExecutionModel::default();
        assert_eq!(model.max_volume_participation, 0.1);
        assert_eq!(model.min_fill_ratio, 0.5);
    }

    #[test]
    fn test_execution_model_new() {
        let model = ExecutionModel::new(0.05, 0.75);
        assert_eq!(model.max_volume_participation(), 0.05);
        assert_eq!(model.min_fill_ratio(), 0.75);
    }

    #[test]
    fn test_execution_model_no_limit() {
        let model = ExecutionModel::no_limit();
        assert_eq!(model.max_volume_participation(), 1.0);
        assert_eq!(model.min_fill_ratio(), 0.0);
    }

    #[test]
    fn test_execution_model_conservative() {
        let model = ExecutionModel::conservative();
        assert_eq!(model.max_volume_participation(), 0.05);
        assert_eq!(model.min_fill_ratio(), 0.7);
    }

    #[test]
    fn test_execution_model_aggressive() {
        let model = ExecutionModel::aggressive();
        assert_eq!(model.max_volume_participation(), 0.2);
        assert_eq!(model.min_fill_ratio(), 0.3);
    }

    #[test]
    fn test_execution_model_validate_valid() {
        let model = ExecutionModel::default();
        assert!(model.validate().is_empty());
        assert!(model.is_valid());
    }

    #[test]
    fn test_execution_model_validate_invalid() {
        let invalid = ExecutionModel::new(1.5, -0.1);
        let errors = invalid.validate();
        assert_eq!(errors.len(), 2);
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_execution_model_display() {
        let model = ExecutionModel::default();
        let display = format!("{}", model);
        assert!(display.contains("10.0%"));
        assert!(display.contains("50.0%"));
    }

    #[test]
    fn test_execution_model_derive_traits() {
        let model = ExecutionModel::default();
        let cloned = model;
        assert_eq!(model, cloned);

        let debug_str = format!("{:?}", model);
        assert!(debug_str.contains("ExecutionModel"));
    }

    // ==================== calculate_fillable_qty Tests ====================

    #[test]
    fn test_fillable_qty_required_case_1() {
        let model = ExecutionModel::default();
        let fill = calculate_fillable_qty(1000, 5000, &model);
        assert_eq!(fill, 500);
    }

    #[test]
    fn test_fillable_qty_required_case_2() {
        let model = ExecutionModel::default();
        let fill = calculate_fillable_qty(100, 50000, &model);
        assert_eq!(fill, 100);
    }

    #[test]
    fn test_fillable_qty_rejected_insufficient_volume() {
        let model = ExecutionModel::default();
        let fill = calculate_fillable_qty(1000, 1000, &model);
        assert_eq!(fill, 0);
    }

    #[test]
    fn test_fillable_qty_zero_order() {
        let model = ExecutionModel::default();
        assert_eq!(calculate_fillable_qty(0, 5000, &model), 0);
    }

    #[test]
    fn test_fillable_qty_negative_order() {
        let model = ExecutionModel::default();
        assert_eq!(calculate_fillable_qty(-100, 5000, &model), 0);
    }

    #[test]
    fn test_fillable_qty_zero_volume() {
        let model = ExecutionModel::default();
        assert_eq!(calculate_fillable_qty(1000, 0, &model), 0);
    }

    #[test]
    fn test_fillable_qty_no_limit_model() {
        let model = ExecutionModel::no_limit();
        let fill = calculate_fillable_qty(10000, 5000, &model);
        assert_eq!(fill, 5000);
    }

    #[test]
    fn test_fillable_qty_no_limit_full_fill() {
        let model = ExecutionModel::no_limit();
        let fill = calculate_fillable_qty(1000, 50000, &model);
        assert_eq!(fill, 1000);
    }

    #[test]
    fn test_fillable_qty_conservative() {
        let model = ExecutionModel::conservative();
        let fill = calculate_fillable_qty(1000, 10000, &model);
        assert_eq!(fill, 0);
    }

    #[test]
    fn test_fillable_qty_aggressive() {
        let model = ExecutionModel::aggressive();
        let fill = calculate_fillable_qty(1000, 5000, &model);
        assert_eq!(fill, 1000);
    }

    #[test]
    fn test_fillable_qty_exact_min_fill_boundary() {
        let model = ExecutionModel::new(0.1, 0.5);
        let fill = calculate_fillable_qty(1000, 5000, &model);
        assert_eq!(fill, 500);
    }

    #[test]
    fn test_fillable_qty_just_below_min_fill() {
        let model = ExecutionModel::new(0.1, 0.5);
        let fill = calculate_fillable_qty(1001, 5000, &model);
        assert_eq!(fill, 0);
    }

    #[test]
    fn test_fillable_qty_large_order() {
        let model = ExecutionModel::default();
        let fill = calculate_fillable_qty(1_000_000, 10_000_000, &model);
        assert_eq!(fill, 1_000_000);
    }

    #[test]
    fn test_fillable_qty_samsung_scenario() {
        let model = ExecutionModel::default();
        let fill = calculate_fillable_qty(500, 100_000, &model);
        assert_eq!(fill, 500);
    }

    #[test]
    fn test_fillable_qty_illiquid_stock_rejected() {
        let model = ExecutionModel::conservative();
        let fill = calculate_fillable_qty(100, 1000, &model);
        assert_eq!(fill, 0);
    }

    #[test]
    fn test_fillable_qty_illiquid_stock_accepted() {
        let model = ExecutionModel::conservative();
        let fill = calculate_fillable_qty(50, 1000, &model);
        assert_eq!(fill, 50);
    }

    // ==================== ExecutionError Tests ====================

    #[test]
    fn test_execution_error_vi_halt_constructor() {
        let error = ExecutionError::vi_halt(1735123456, 70000);
        assert!(error.is_vi_halt());
        assert_eq!(error.vi_halt_until_ts(), Some(1735123456));
        assert_eq!(error.vi_trigger_price(), Some(70000));
    }

    #[test]
    fn test_execution_error_auction_only_constructor() {
        let error = ExecutionError::auction_only();
        assert!(error.is_auction_only());
        assert!(!error.is_vi_halt());
    }

    #[test]
    fn test_execution_error_insufficient_liquidity_constructor() {
        let error = ExecutionError::insufficient_liquidity(1000, 500);
        assert!(error.is_insufficient_liquidity());
        assert!(!error.is_vi_halt());
        assert!(!error.is_auction_only());
    }

    #[test]
    fn test_execution_error_price_out_of_limits_constructor() {
        let error = ExecutionError::price_out_of_limits(140000, 70000, 130000);
        assert!(error.is_price_out_of_limits());
    }

    #[test]
    fn test_execution_error_not_tick_aligned_constructor() {
        let error = ExecutionError::not_tick_aligned(70003, 5);
        assert!(error.is_not_tick_aligned());
    }

    #[test]
    fn test_execution_error_insufficient_cash_constructor() {
        let error = ExecutionError::insufficient_cash(10_000_000, 5_000_000);
        assert!(error.is_insufficient_cash());
    }

    #[test]
    fn test_execution_error_no_position_constructor() {
        let error = ExecutionError::no_position(5);
        assert!(error.is_no_position());
    }

    #[test]
    fn test_execution_error_vi_halt_accessors() {
        let error = ExecutionError::ViHalt {
            until_ts: 1735123456,
            trigger_price: 70000,
        };
        assert_eq!(error.vi_halt_until_ts(), Some(1735123456));
        assert_eq!(error.vi_trigger_price(), Some(70000));
    }

    #[test]
    fn test_execution_error_vi_halt_accessors_on_other_variant() {
        let error = ExecutionError::auction_only();
        assert_eq!(error.vi_halt_until_ts(), None);
        assert_eq!(error.vi_trigger_price(), None);
    }

    #[test]
    fn test_execution_error_korean_name_vi_halt() {
        let error = ExecutionError::vi_halt(0, 0);
        assert_eq!(error.korean_name(), "VI 발동");
    }

    #[test]
    fn test_execution_error_korean_name_auction_only() {
        let error = ExecutionError::auction_only();
        assert_eq!(error.korean_name(), "동시호가");
    }

    #[test]
    fn test_execution_error_korean_name_insufficient_liquidity() {
        let error = ExecutionError::insufficient_liquidity(1000, 500);
        assert_eq!(error.korean_name(), "유동성 부족");
    }

    #[test]
    fn test_execution_error_korean_name_price_out_of_limits() {
        let error = ExecutionError::price_out_of_limits(0, 0, 0);
        assert_eq!(error.korean_name(), "가격제한폭 초과");
    }

    #[test]
    fn test_execution_error_korean_name_not_tick_aligned() {
        let error = ExecutionError::not_tick_aligned(0, 0);
        assert_eq!(error.korean_name(), "호가단위 불일치");
    }

    #[test]
    fn test_execution_error_korean_name_insufficient_cash() {
        let error = ExecutionError::insufficient_cash(0, 0);
        assert_eq!(error.korean_name(), "잔고 부족");
    }

    #[test]
    fn test_execution_error_korean_name_no_position() {
        let error = ExecutionError::no_position(0);
        assert_eq!(error.korean_name(), "보유 종목 없음");
    }

    #[test]
    fn test_execution_error_is_recoverable_vi_halt() {
        let error = ExecutionError::vi_halt(1000, 70000);
        assert!(error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_recoverable_auction_only() {
        let error = ExecutionError::auction_only();
        assert!(error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_not_recoverable_insufficient_liquidity() {
        let error = ExecutionError::insufficient_liquidity(1000, 500);
        assert!(!error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_not_recoverable_price_out_of_limits() {
        let error = ExecutionError::price_out_of_limits(140000, 70000, 130000);
        assert!(!error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_not_recoverable_not_tick_aligned() {
        let error = ExecutionError::not_tick_aligned(70003, 5);
        assert!(!error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_not_recoverable_insufficient_cash() {
        let error = ExecutionError::insufficient_cash(10_000_000, 5_000_000);
        assert!(!error.is_recoverable());
    }

    #[test]
    fn test_execution_error_is_not_recoverable_no_position() {
        let error = ExecutionError::no_position(5);
        assert!(!error.is_recoverable());
    }

    #[test]
    fn test_execution_error_display_vi_halt() {
        let error = ExecutionError::vi_halt(1735123456, 70000);
        let display = format!("{}", error);
        assert!(display.contains("VI halt"));
        assert!(display.contains("1735123456"));
        assert!(display.contains("70000"));
    }

    #[test]
    fn test_execution_error_display_auction_only() {
        let error = ExecutionError::auction_only();
        let display = format!("{}", error);
        assert!(display.contains("auction"));
    }

    #[test]
    fn test_execution_error_display_insufficient_liquidity() {
        let error = ExecutionError::insufficient_liquidity(1000, 500);
        let display = format!("{}", error);
        assert!(display.contains("1000"));
        assert!(display.contains("500"));
    }

    #[test]
    fn test_execution_error_clone() {
        let error = ExecutionError::vi_halt(1000, 70000);
        let cloned = error.clone();
        assert_eq!(error, cloned);
    }

    #[test]
    fn test_execution_error_eq() {
        let e1 = ExecutionError::vi_halt(1000, 70000);
        let e2 = ExecutionError::vi_halt(1000, 70000);
        let e3 = ExecutionError::vi_halt(2000, 70000);
        assert_eq!(e1, e2);
        assert_ne!(e1, e3);
    }

    // ==================== check_trading_allowed Tests ====================

    #[test]
    fn test_check_trading_allowed_continuous_no_vi_simulation() {
        let result = check_trading_allowed(&TradingState::Continuous, false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_check_trading_allowed_continuous_with_vi_simulation() {
        let result = check_trading_allowed(&TradingState::Continuous, true);
        assert!(result.is_ok());
    }

    #[test]
    fn test_check_trading_allowed_vi_halt_no_vi_simulation() {
        // DailyBars mode: VI modeled as slippage, orders allowed
        let state = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        let result = check_trading_allowed(&state, false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_check_trading_allowed_vi_halt_with_vi_simulation() {
        // Intraday mode: VI halt rejects orders
        let state = TradingState::ViHalt {
            until_ts: 1000,
            trigger_price: 70000,
        };
        let result = check_trading_allowed(&state, true);
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(error.is_vi_halt());
        assert_eq!(error.vi_halt_until_ts(), Some(1000));
        assert_eq!(error.vi_trigger_price(), Some(70000));
    }

    #[test]
    fn test_check_trading_allowed_auction_no_vi_simulation() {
        // DailyBars mode: auctions modeled as slippage, orders allowed
        let result = check_trading_allowed(&TradingState::Auction, false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_check_trading_allowed_auction_with_vi_simulation() {
        // Intraday mode: auction phase rejects market orders
        let result = check_trading_allowed(&TradingState::Auction, true);
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(error.is_auction_only());
    }

    #[test]
    fn test_check_trading_allowed_all_states_no_simulation() {
        // DailyBars mode: all states allow trading
        assert!(check_trading_allowed(&TradingState::Continuous, false).is_ok());
        assert!(check_trading_allowed(&TradingState::Auction, false).is_ok());
        assert!(
            check_trading_allowed(
                &TradingState::ViHalt {
                    until_ts: 1000,
                    trigger_price: 70000
                },
                false
            )
            .is_ok()
        );
    }

    #[test]
    fn test_check_trading_allowed_only_continuous_with_simulation() {
        // Intraday mode: only continuous trading allows market orders
        assert!(check_trading_allowed(&TradingState::Continuous, true).is_ok());
        assert!(check_trading_allowed(&TradingState::Auction, true).is_err());
        assert!(
            check_trading_allowed(
                &TradingState::ViHalt {
                    until_ts: 1000,
                    trigger_price: 70000
                },
                true
            )
            .is_err()
        );
    }
}
