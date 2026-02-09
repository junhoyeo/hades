//! KRX Trading Calendar and Session Phases.
//!
//! This module provides types for representing KRX trading sessions and phases.
//! The Korean stock market has distinct trading phases throughout the day:
//!
//! | Phase | Time (KST) | Minutes from Midnight | Description |
//! |-------|------------|----------------------|-------------|
//! | PreMarket | 08:00-08:30 | 480-510 | Order acceptance only |
//! | OpeningAuction | 08:30-09:00 | 510-540 | Call auction (random matching) |
//! | Continuous | 09:00-15:20 | 540-920 | Continuous trading |
//! | ClosingAuction | 15:20-15:30 | 920-930 | Closing call auction |
//! | AfterHours | 15:40-16:00 | 940-960 | Off-exchange trading |
//!
//! Note: There's a 10-minute gap between ClosingAuction (ends at 930) and AfterHours (starts at 940).

use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// KRX Trading Phase.
///
/// Represents the distinct trading phases during a KRX trading day.
/// Each phase has different rules for order types, matching mechanisms,
/// and price discovery.
///
/// # Examples
///
/// ```
/// use krx_market::calendar::TradingPhase;
///
/// let phase = TradingPhase::Continuous;
/// assert_eq!(format!("{:?}", phase), "Continuous");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradingPhase {
    /// Pre-market session (08:00-08:30 KST).
    ///
    /// During this phase:
    /// - Orders can be submitted but not executed
    /// - Order book is being built for opening auction
    /// - Limit orders only
    PreMarket,

    /// Opening auction / call auction (08:30-09:00 KST).
    ///
    /// During this phase:
    /// - Orders are accumulated and matched at a single price
    /// - Price discovery mechanism to determine opening price
    /// - Random matching time within the last few seconds
    OpeningAuction,

    /// Continuous trading session (09:00-15:20 KST).
    ///
    /// During this phase:
    /// - Regular continuous matching of orders
    /// - Market orders and limit orders allowed
    /// - Price-time priority matching
    /// - Volatility Interruption (VI) can trigger
    Continuous,

    /// Closing auction (15:20-15:30 KST).
    ///
    /// During this phase:
    /// - Similar to opening auction but for closing price
    /// - Orders accumulated and matched at closing price
    /// - Tighter VI thresholds apply
    ClosingAuction,

    /// After-hours trading (15:40-16:00 KST).
    ///
    /// During this phase:
    /// - Off-exchange trading at closing price only
    /// - Limited order types available
    /// - Fixed price (closing price) only
    AfterHours,
}

impl TradingPhase {
    /// Returns the start time of this phase in minutes from midnight.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingPhase;
    ///
    /// assert_eq!(TradingPhase::PreMarket.start_minute(), 480);  // 08:00
    /// assert_eq!(TradingPhase::Continuous.start_minute(), 540); // 09:00
    /// ```
    pub fn start_minute(&self) -> u16 {
        match self {
            TradingPhase::PreMarket => 480,      // 08:00
            TradingPhase::OpeningAuction => 510, // 08:30
            TradingPhase::Continuous => 540,     // 09:00
            TradingPhase::ClosingAuction => 920, // 15:20
            TradingPhase::AfterHours => 940,     // 15:40
        }
    }

    /// Returns the end time of this phase in minutes from midnight.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingPhase;
    ///
    /// assert_eq!(TradingPhase::PreMarket.end_minute(), 510);     // 08:30
    /// assert_eq!(TradingPhase::Continuous.end_minute(), 920);    // 15:20
    /// assert_eq!(TradingPhase::AfterHours.end_minute(), 960);    // 16:00
    /// ```
    pub fn end_minute(&self) -> u16 {
        match self {
            TradingPhase::PreMarket => 510,      // 08:30
            TradingPhase::OpeningAuction => 540, // 09:00
            TradingPhase::Continuous => 920,     // 15:20
            TradingPhase::ClosingAuction => 930, // 15:30
            TradingPhase::AfterHours => 960,     // 16:00
        }
    }

    /// Returns the Korean name of this trading phase.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingPhase;
    ///
    /// assert_eq!(TradingPhase::Continuous.korean_name(), "정규장");
    /// assert_eq!(TradingPhase::ClosingAuction.korean_name(), "장마감동시호가");
    /// ```
    pub fn korean_name(&self) -> &'static str {
        match self {
            TradingPhase::PreMarket => "장전시간외",
            TradingPhase::OpeningAuction => "장개시동시호가",
            TradingPhase::Continuous => "정규장",
            TradingPhase::ClosingAuction => "장마감동시호가",
            TradingPhase::AfterHours => "장후시간외",
        }
    }

    /// Checks if this phase allows continuous order matching.
    ///
    /// Only the Continuous phase has continuous matching.
    /// Auction phases use batch matching at a single price.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingPhase;
    ///
    /// assert!(TradingPhase::Continuous.is_continuous());
    /// assert!(!TradingPhase::OpeningAuction.is_continuous());
    /// ```
    pub fn is_continuous(&self) -> bool {
        matches!(self, TradingPhase::Continuous)
    }

    /// Checks if this phase is an auction phase.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingPhase;
    ///
    /// assert!(TradingPhase::OpeningAuction.is_auction());
    /// assert!(TradingPhase::ClosingAuction.is_auction());
    /// assert!(!TradingPhase::Continuous.is_auction());
    /// ```
    pub fn is_auction(&self) -> bool {
        matches!(
            self,
            TradingPhase::OpeningAuction | TradingPhase::ClosingAuction
        )
    }
}

impl std::fmt::Display for TradingPhase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.korean_name())
    }
}

/// KRX Order Type.
///
/// Represents the different types of orders that can be placed on the Korean Exchange.
/// Each order type has specific rules about which trading phases it can be used in.
///
/// # Korean Names
///
/// | Variant | Korean | Description |
/// |---------|--------|-------------|
/// | Limit | 지정가 | Order at a specific price |
/// | Market | 시장가 | Order at best available price |
/// | MarketOnOpen | 시초가 | Order to execute at opening price |
/// | MarketOnClose | 종가 | Order to execute at closing price |
///
/// # Phase Restrictions
///
/// Use [`is_order_type_allowed`] to check if an order type can be used in a specific phase:
///
/// | Order Type | PreMarket | OpeningAuction | Continuous | ClosingAuction | AfterHours |
/// |------------|-----------|----------------|------------|----------------|------------|
/// | Limit | ✓ | ✓ | ✓ | ✓ | ✓ |
/// | Market | ✗ | ✗ | ✓ | ✗ | ✗ |
/// | MarketOnOpen | ✗ | ✓ | ✗ | ✗ | ✗ |
/// | MarketOnClose | ✗ | ✗ | ✗ | ✓ | ✗ |
///
/// # Examples
///
/// ```
/// use krx_market::calendar::OrderType;
///
/// let order = OrderType::Limit;
/// assert_eq!(format!("{:?}", order), "Limit");
/// assert_eq!(order.korean_name(), "지정가");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderType {
    /// Limit order (지정가).
    ///
    /// An order to buy or sell at a specific price or better.
    /// - **Allowed phases**: ALL phases (PreMarket, OpeningAuction, Continuous, ClosingAuction, AfterHours)
    /// - Most flexible order type
    Limit,

    /// Market order (시장가).
    ///
    /// An order to buy or sell immediately at the best available price.
    /// - **Allowed phases**: Continuous only
    /// - Cannot be used during auction phases (would disrupt price discovery)
    Market,

    /// Market-on-Open order (시초가).
    ///
    /// An order to execute at the opening auction price.
    /// - **Allowed phases**: OpeningAuction only
    /// - Used to participate in opening price discovery
    MarketOnOpen,

    /// Market-on-Close order (종가).
    ///
    /// An order to execute at the closing auction price.
    /// - **Allowed phases**: ClosingAuction only
    /// - Used to participate in closing price discovery
    MarketOnClose,
}

impl OrderType {
    /// Returns the Korean name of this order type.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::OrderType;
    ///
    /// assert_eq!(OrderType::Limit.korean_name(), "지정가");
    /// assert_eq!(OrderType::Market.korean_name(), "시장가");
    /// assert_eq!(OrderType::MarketOnOpen.korean_name(), "시초가");
    /// assert_eq!(OrderType::MarketOnClose.korean_name(), "종가");
    /// ```
    pub fn korean_name(&self) -> &'static str {
        match self {
            OrderType::Limit => "지정가",
            OrderType::Market => "시장가",
            OrderType::MarketOnOpen => "시초가",
            OrderType::MarketOnClose => "종가",
        }
    }

    /// Checks if this order type can only be used during auction phases.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::OrderType;
    ///
    /// assert!(!OrderType::Limit.is_auction_only());
    /// assert!(!OrderType::Market.is_auction_only());
    /// assert!(OrderType::MarketOnOpen.is_auction_only());
    /// assert!(OrderType::MarketOnClose.is_auction_only());
    /// ```
    pub fn is_auction_only(&self) -> bool {
        matches!(self, OrderType::MarketOnOpen | OrderType::MarketOnClose)
    }

    /// Checks if this order type is a market order variant.
    ///
    /// Returns `true` for Market, MarketOnOpen, and MarketOnClose orders.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::OrderType;
    ///
    /// assert!(!OrderType::Limit.is_market_variant());
    /// assert!(OrderType::Market.is_market_variant());
    /// assert!(OrderType::MarketOnOpen.is_market_variant());
    /// assert!(OrderType::MarketOnClose.is_market_variant());
    /// ```
    pub fn is_market_variant(&self) -> bool {
        matches!(
            self,
            OrderType::Market | OrderType::MarketOnOpen | OrderType::MarketOnClose
        )
    }
}

impl std::fmt::Display for OrderType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.korean_name())
    }
}

/// Checks if an order type is allowed in a specific trading phase.
///
/// Different order types have restrictions based on the trading phase:
///
/// | Order Type | PreMarket | OpeningAuction | Continuous | ClosingAuction | AfterHours |
/// |------------|-----------|----------------|------------|----------------|------------|
/// | Limit | ✓ | ✓ | ✓ | ✓ | ✓ |
/// | Market | ✗ | ✗ | ✓ | ✗ | ✗ |
/// | MarketOnOpen | ✗ | ✓ | ✗ | ✗ | ✗ |
/// | MarketOnClose | ✗ | ✗ | ✗ | ✓ | ✗ |
///
/// # Arguments
///
/// * `order_type` - The type of order to check
/// * `phase` - The trading phase to check against
///
/// # Returns
///
/// `true` if the order type is allowed in the given phase, `false` otherwise.
///
/// # Rules
///
/// - **Limit orders**: Allowed in ALL phases. They provide price certainty and don't disrupt price discovery.
/// - **Market orders**: Only allowed during Continuous trading. During auctions, market orders would
///   bypass the price discovery mechanism.
/// - **MarketOnOpen orders**: Only allowed during OpeningAuction. These are specifically designed
///   to participate in the opening price discovery.
/// - **MarketOnClose orders**: Only allowed during ClosingAuction. These are specifically designed
///   to participate in the closing price discovery.
///
/// # Examples
///
/// ```
/// use krx_market::calendar::{is_order_type_allowed, OrderType, TradingPhase};
///
/// // Limit orders are always allowed
/// assert!(is_order_type_allowed(OrderType::Limit, TradingPhase::PreMarket));
/// assert!(is_order_type_allowed(OrderType::Limit, TradingPhase::Continuous));
/// assert!(is_order_type_allowed(OrderType::Limit, TradingPhase::ClosingAuction));
///
/// // Market orders only during continuous trading
/// assert!(is_order_type_allowed(OrderType::Market, TradingPhase::Continuous));
/// assert!(!is_order_type_allowed(OrderType::Market, TradingPhase::OpeningAuction));
///
/// // MarketOnOpen only during opening auction
/// assert!(is_order_type_allowed(OrderType::MarketOnOpen, TradingPhase::OpeningAuction));
/// assert!(!is_order_type_allowed(OrderType::MarketOnOpen, TradingPhase::Continuous));
///
/// // MarketOnClose only during closing auction
/// assert!(is_order_type_allowed(OrderType::MarketOnClose, TradingPhase::ClosingAuction));
/// assert!(!is_order_type_allowed(OrderType::MarketOnClose, TradingPhase::OpeningAuction));
/// ```
#[inline]
pub fn is_order_type_allowed(order_type: OrderType, phase: TradingPhase) -> bool {
    match order_type {
        // Limit orders are allowed in ALL phases
        OrderType::Limit => true,

        // Market orders only during Continuous trading
        OrderType::Market => matches!(phase, TradingPhase::Continuous),

        // MarketOnOpen orders only during OpeningAuction
        OrderType::MarketOnOpen => matches!(phase, TradingPhase::OpeningAuction),

        // MarketOnClose orders only during ClosingAuction
        OrderType::MarketOnClose => matches!(phase, TradingPhase::ClosingAuction),
    }
}

/// KRX Trading Session.
///
/// Represents a complete trading session with all its phases.
/// Each phase is defined by a start and end time in minutes from midnight.
///
/// # Examples
///
/// ```
/// use krx_market::calendar::{TradingSession, TradingPhase};
///
/// let session = TradingSession::default();
/// let phases = session.phases();
/// assert_eq!(phases.len(), 5);
///
/// // First phase is PreMarket starting at 08:00 (480 minutes)
/// assert_eq!(phases[0], (TradingPhase::PreMarket, 480, 510));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradingSession {
    /// List of trading phases with their time boundaries.
    /// Each tuple is (phase, start_minute, end_minute).
    /// Minutes are counted from midnight (0 = 00:00, 540 = 09:00, etc.)
    phases: Vec<(TradingPhase, u16, u16)>,
}

impl TradingSession {
    /// Creates a new TradingSession with custom phases.
    ///
    /// # Arguments
    ///
    /// * `phases` - Vector of (TradingPhase, start_minute, end_minute) tuples
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{TradingSession, TradingPhase};
    ///
    /// // Create a simple session with just continuous trading
    /// let session = TradingSession::new(vec![
    ///     (TradingPhase::Continuous, 540, 920),
    /// ]);
    /// assert_eq!(session.phases().len(), 1);
    /// ```
    pub fn new(phases: Vec<(TradingPhase, u16, u16)>) -> Self {
        Self { phases }
    }

    /// Returns a reference to the phases in this session.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{TradingSession, TradingPhase};
    ///
    /// let session = TradingSession::default();
    /// for (phase, start, end) in session.phases() {
    ///     println!("{:?}: {} - {}", phase, start, end);
    /// }
    /// ```
    pub fn phases(&self) -> &[(TradingPhase, u16, u16)] {
        &self.phases
    }

    /// Returns the total trading minutes in this session.
    ///
    /// Note: This excludes gaps between phases (e.g., 930-940 gap).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::TradingSession;
    ///
    /// let session = TradingSession::default();
    /// // PreMarket(30) + OpeningAuction(30) + Continuous(380) + ClosingAuction(10) + AfterHours(20) = 470
    /// assert_eq!(session.total_trading_minutes(), 470);
    /// ```
    pub fn total_trading_minutes(&self) -> u16 {
        self.phases.iter().map(|(_, start, end)| end - start).sum()
    }

    /// Finds the trading phase for a given minute of the day.
    ///
    /// Returns `None` if the minute falls outside any trading phase
    /// (e.g., before market open or in the gap between closing auction and after-hours).
    ///
    /// # Arguments
    ///
    /// * `minute` - Minutes from midnight (0-1439)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{TradingSession, TradingPhase};
    ///
    /// let session = TradingSession::default();
    ///
    /// assert_eq!(session.phase_at(500), Some(TradingPhase::PreMarket));
    /// assert_eq!(session.phase_at(540), Some(TradingPhase::Continuous));
    /// assert_eq!(session.phase_at(935), None); // Gap between phases
    /// assert_eq!(session.phase_at(300), None); // Before market open
    /// ```
    pub fn phase_at(&self, minute: u16) -> Option<TradingPhase> {
        for (phase, start, end) in &self.phases {
            if minute >= *start && minute < *end {
                return Some(*phase);
            }
        }
        None
    }

    /// Creates a half-day session with adjusted closing times.
    ///
    /// On half-day trading days (usually before holidays), the market closes early:
    /// - Continuous: 09:00-12:50 (540-770)
    /// - ClosingAuction: 12:50-13:00 (770-780)
    /// - No AfterHours session
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{TradingSession, TradingPhase};
    ///
    /// let session = TradingSession::half_day();
    /// let phases = session.phases();
    ///
    /// // Should end earlier
    /// assert_eq!(phases.len(), 4); // No AfterHours
    ///
    /// // Continuous ends at 12:50 (770 minutes)
    /// let continuous = phases.iter().find(|(p, _, _)| *p == TradingPhase::Continuous);
    /// assert_eq!(continuous, Some(&(TradingPhase::Continuous, 540, 770)));
    /// ```
    pub fn half_day() -> Self {
        Self {
            phases: vec![
                (TradingPhase::PreMarket, 480, 510),      // 08:00-08:30
                (TradingPhase::OpeningAuction, 510, 540), // 08:30-09:00
                (TradingPhase::Continuous, 540, 770),     // 09:00-12:50
                (TradingPhase::ClosingAuction, 770, 780), // 12:50-13:00
                                                          // No AfterHours on half days
            ],
        }
    }
}

impl Default for TradingSession {
    /// Returns the standard KRX trading session.
    ///
    /// Standard trading hours:
    /// - PreMarket: 08:00-08:30 (480-510)
    /// - OpeningAuction: 08:30-09:00 (510-540)
    /// - Continuous: 09:00-15:20 (540-920)
    /// - ClosingAuction: 15:20-15:30 (920-930)
    /// - AfterHours: 15:40-16:00 (940-960)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{TradingSession, TradingPhase};
    ///
    /// let session = TradingSession::default();
    /// assert_eq!(session.phases().len(), 5);
    /// ```
    fn default() -> Self {
        Self {
            phases: vec![
                (TradingPhase::PreMarket, 480, 510),      // 08:00-08:30
                (TradingPhase::OpeningAuction, 510, 540), // 08:30-09:00
                (TradingPhase::Continuous, 540, 920),     // 09:00-15:20
                (TradingPhase::ClosingAuction, 920, 930), // 15:20-15:30
                (TradingPhase::AfterHours, 940, 960),     // 15:40-16:00
            ],
        }
    }
}

/// KRX Trading Calendar.
///
/// Manages holidays and special trading days for the Korean Exchange.
/// This struct tracks:
/// - **Holidays**: Days when the market is completely closed (공휴일)
/// - **Half Days**: Days with shortened trading hours (단축거래일)
///
/// Dates are stored in YYYYMMDD integer format (e.g., 20250101 for January 1, 2025).
///
/// # Examples
///
/// ```
/// use krx_market::calendar::{KrxCalendar, TradingSession};
///
/// let mut calendar = KrxCalendar::new();
///
/// // Add New Year's Day as a holiday
/// calendar.add_holiday(20250101);
///
/// // Add a half-day before a holiday
/// calendar.add_half_day(20251224, TradingSession::half_day());
///
/// assert!(calendar.is_holiday(20250101));
/// assert!(calendar.is_half_day(20251224));
/// ```
#[derive(Clone, Debug, Default)]
pub struct KrxCalendar {
    /// Set of holiday dates in YYYYMMDD format.
    ///
    /// On these days, the market is completely closed.
    /// Examples: 신정 (New Year), 설날 (Lunar New Year), 추석 (Chuseok), etc.
    pub holidays: HashSet<i32>,

    /// Map of half-day dates to their special trading sessions.
    ///
    /// On these days, the market closes early (typically 13:00 instead of 15:30).
    /// Usually occurs before major holidays.
    pub half_days: HashMap<i32, TradingSession>,
}

/// Returns the trading phase for a given minute of the day using the standard KRX session.
///
/// This is a convenience function that uses the default [`TradingSession`] to determine
/// which trading phase corresponds to the given time. It returns `None` if the minute
/// falls outside any trading phase (e.g., before market open, after market close, or
/// during the gap between closing auction and after-hours).
///
/// # Arguments
///
/// * `minute` - Minutes from midnight (0-1439). For example:
///   - 540 = 09:00 (market open)
///   - 720 = 12:00 (noon)
///   - 920 = 15:20 (closing auction start)
///
/// # Returns
///
/// - `Some(TradingPhase)` if the minute falls within a trading phase
/// - `None` if outside trading hours or in a gap between phases
///
/// # Phase Boundaries
///
/// | Phase | Start | End | Minutes |
/// |-------|-------|-----|---------|
/// | PreMarket | 08:00 | 08:30 | 480-509 |
/// | OpeningAuction | 08:30 | 09:00 | 510-539 |
/// | Continuous | 09:00 | 15:20 | 540-919 |
/// | ClosingAuction | 15:20 | 15:30 | 920-929 |
/// | (Gap) | 15:30 | 15:40 | 930-939 |
/// | AfterHours | 15:40 | 16:00 | 940-959 |
///
/// # Examples
///
/// ```
/// use krx_market::calendar::{get_trading_phase, TradingPhase};
///
/// // 09:00 is start of continuous trading
/// assert_eq!(get_trading_phase(540), Some(TradingPhase::Continuous));
///
/// // 15:20 is start of closing auction
/// assert_eq!(get_trading_phase(920), Some(TradingPhase::ClosingAuction));
///
/// // 15:35 is in the gap between closing auction and after-hours
/// assert_eq!(get_trading_phase(935), None);
///
/// // 07:00 is before market opens
/// assert_eq!(get_trading_phase(420), None);
///
/// // 16:30 is after market closes
/// assert_eq!(get_trading_phase(990), None);
/// ```
#[inline]
pub fn get_trading_phase(minute: u16) -> Option<TradingPhase> {
    TradingSession::default().phase_at(minute)
}

impl KrxCalendar {
    /// Creates a new empty KRX calendar.
    ///
    /// The calendar starts with no holidays or half-days defined.
    /// Use [`add_holiday`](Self::add_holiday) and [`add_half_day`](Self::add_half_day)
    /// to populate the calendar.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let calendar = KrxCalendar::new();
    /// assert!(calendar.holidays.is_empty());
    /// assert!(calendar.half_days.is_empty());
    /// ```
    #[inline]
    pub fn new() -> Self {
        Self {
            holidays: HashSet::new(),
            half_days: HashMap::new(),
        }
    }

    /// Adds a holiday to the calendar.
    ///
    /// On holidays, the KRX market is completely closed with no trading.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format (e.g., 20250101 for January 1, 2025)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    ///
    /// // Add Korean holidays for 2025
    /// calendar.add_holiday(20250101);  // 신정 (New Year's Day)
    /// calendar.add_holiday(20250128);  // 설날 연휴
    /// calendar.add_holiday(20250129);  // 설날 (Lunar New Year)
    /// calendar.add_holiday(20250130);  // 설날 연휴
    ///
    /// assert_eq!(calendar.holidays.len(), 4);
    /// assert!(calendar.is_holiday(20250129));
    /// ```
    #[inline]
    pub fn add_holiday(&mut self, date: i32) {
        self.holidays.insert(date);
    }

    /// Adds a half-day trading session to the calendar.
    ///
    /// On half-days, the market operates with shortened hours, typically closing at 13:00.
    /// This usually occurs on the day before major holidays.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    /// * `session` - The trading session configuration for this half-day
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession, TradingPhase};
    ///
    /// let mut calendar = KrxCalendar::new();
    ///
    /// // Add Christmas Eve as a half-day
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// assert!(calendar.is_half_day(20251224));
    ///
    /// // Get the session for the half-day
    /// let session = calendar.get_session(20251224);
    /// assert_eq!(session.phases().len(), 4); // No AfterHours on half days
    /// ```
    #[inline]
    pub fn add_half_day(&mut self, date: i32, session: TradingSession) {
        self.half_days.insert(date, session);
    }

    /// Checks if a date is a holiday.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    ///
    /// # Returns
    ///
    /// `true` if the date is a holiday (market closed), `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101);
    ///
    /// assert!(calendar.is_holiday(20250101));
    /// assert!(!calendar.is_holiday(20250102));
    /// ```
    #[inline]
    pub fn is_holiday(&self, date: i32) -> bool {
        self.holidays.contains(&date)
    }

    /// Checks if a date is a half-day trading session.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    ///
    /// # Returns
    ///
    /// `true` if the date has a special half-day session, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession};
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// assert!(calendar.is_half_day(20251224));
    /// assert!(!calendar.is_half_day(20251225));
    /// ```
    #[inline]
    pub fn is_half_day(&self, date: i32) -> bool {
        self.half_days.contains_key(&date)
    }

    /// Gets the trading session for a specific date.
    ///
    /// Returns the half-day session if one is defined for the date,
    /// otherwise returns the standard trading session.
    ///
    /// Note: This does not check if the date is a holiday.
    /// Use [`is_holiday`](Self::is_holiday) first to check if trading is possible.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    ///
    /// # Returns
    ///
    /// The trading session for the date (either half-day or standard).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession};
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// // Half-day session
    /// let session = calendar.get_session(20251224);
    /// assert_eq!(session.phases().len(), 4);
    ///
    /// // Standard session
    /// let session = calendar.get_session(20251225);
    /// assert_eq!(session.phases().len(), 5);
    /// ```
    pub fn get_session(&self, date: i32) -> TradingSession {
        self.half_days.get(&date).cloned().unwrap_or_default()
    }

    /// Removes a holiday from the calendar.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    ///
    /// # Returns
    ///
    /// `true` if the holiday was present and removed, `false` if it wasn't present.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101);
    ///
    /// assert!(calendar.remove_holiday(20250101));
    /// assert!(!calendar.is_holiday(20250101));
    /// assert!(!calendar.remove_holiday(20250101)); // Already removed
    /// ```
    #[inline]
    pub fn remove_holiday(&mut self, date: i32) -> bool {
        self.holidays.remove(&date)
    }

    /// Removes a half-day from the calendar.
    ///
    /// # Arguments
    ///
    /// * `date` - Date in YYYYMMDD format
    ///
    /// # Returns
    ///
    /// The removed `TradingSession` if present, `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession};
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// let removed = calendar.remove_half_day(20251224);
    /// assert!(removed.is_some());
    /// assert!(!calendar.is_half_day(20251224));
    /// ```
    #[inline]
    pub fn remove_half_day(&mut self, date: i32) -> Option<TradingSession> {
        self.half_days.remove(&date)
    }

    /// Returns the number of holidays in the calendar.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101);
    /// calendar.add_holiday(20250301);
    ///
    /// assert_eq!(calendar.holiday_count(), 2);
    /// ```
    #[inline]
    pub fn holiday_count(&self) -> usize {
        self.holidays.len()
    }

    /// Returns the number of half-days in the calendar.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession};
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// assert_eq!(calendar.half_day_count(), 1);
    /// ```
    #[inline]
    pub fn half_day_count(&self) -> usize {
        self.half_days.len()
    }

    /// Checks if a date is a trading day.
    ///
    /// A date is a trading day if:
    /// - It is NOT in the holidays set
    /// - It is NOT a Saturday or Sunday (weekend)
    ///
    /// # Arguments
    ///
    /// * `yyyymmdd` - Date in YYYYMMDD format (e.g., 20250102)
    ///
    /// # Returns
    ///
    /// `true` if the date is a trading day, `false` otherwise.
    ///
    /// # Note
    ///
    /// This method returns `false` for invalid dates (e.g., 20251301).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101); // New Year's Day (Wednesday)
    ///
    /// // Not a trading day - it's a holiday
    /// assert!(!calendar.is_trading_day(20250101));
    ///
    /// // Trading day - Thursday, not a holiday
    /// assert!(calendar.is_trading_day(20250102));
    ///
    /// // Not a trading day - Saturday
    /// assert!(!calendar.is_trading_day(20250104));
    ///
    /// // Not a trading day - Sunday
    /// assert!(!calendar.is_trading_day(20250105));
    /// ```
    #[inline]
    pub fn is_trading_day(&self, yyyymmdd: i32) -> bool {
        if self.holidays.contains(&yyyymmdd) {
            return false;
        }

        let year = yyyymmdd / 10000;
        let month = (yyyymmdd / 100) % 100;
        let day = yyyymmdd % 100;

        let Some(date) = NaiveDate::from_ymd_opt(year, month as u32, day as u32) else {
            return false;
        };

        let weekday = date.weekday();
        !matches!(weekday, Weekday::Sat | Weekday::Sun)
    }

    /// Clears all holidays and half-days from the calendar.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::{KrxCalendar, TradingSession};
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101);
    /// calendar.add_half_day(20251224, TradingSession::half_day());
    ///
    /// calendar.clear();
    ///
    /// assert!(calendar.holidays.is_empty());
    /// assert!(calendar.half_days.is_empty());
    /// ```
    pub fn clear(&mut self) {
        self.holidays.clear();
        self.half_days.clear();
    }

    /// Adds or subtracts business days (trading days) from a given date.
    ///
    /// This method is useful for T+2 settlement calculations and other trading-day
    /// based date arithmetic. It skips weekends and holidays when counting days.
    ///
    /// # Arguments
    ///
    /// * `date` - Starting date in YYYYMMDD format (e.g., 20250102)
    /// * `days` - Number of business days to add (positive) or subtract (negative)
    ///
    /// # Returns
    ///
    /// The resulting date in YYYYMMDD format after adding/subtracting business days.
    /// Returns the input date unchanged if:
    /// - `days` is 0
    /// - The input date is invalid
    ///
    /// # Algorithm
    ///
    /// - For positive `days`: moves forward, counting only trading days
    /// - For negative `days`: moves backward, counting only trading days
    /// - Uses [`is_trading_day`](Self::is_trading_day) to determine trading days
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let mut calendar = KrxCalendar::new();
    /// calendar.add_holiday(20250101); // New Year's Day (Wednesday)
    ///
    /// // Thursday Jan 2 + 2 business days = Monday Jan 6 (skipping weekend)
    /// assert_eq!(calendar.add_business_days(20250102, 2), 20250106);
    ///
    /// // Friday Jan 3 + 2 business days = Tuesday Jan 7 (skipping weekend)
    /// assert_eq!(calendar.add_business_days(20250103, 2), 20250107);
    ///
    /// // Monday Jan 6 - 1 business day = Friday Jan 3 (skipping weekend)
    /// assert_eq!(calendar.add_business_days(20250106, -1), 20250103);
    ///
    /// // Zero days returns the same date
    /// assert_eq!(calendar.add_business_days(20250102, 0), 20250102);
    /// ```
    ///
    /// # T+2 Settlement Example
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let calendar = KrxCalendar::new();
    ///
    /// // Trade on Thursday Jan 2, 2025
    /// let trade_date = 20250102;
    /// // Settlement is T+2 = Monday Jan 6, 2025 (skipping Sat/Sun)
    /// let settlement_date = calendar.add_business_days(trade_date, 2);
    /// assert_eq!(settlement_date, 20250106);
    /// ```
    #[inline]
    pub fn add_business_days(&self, date: i32, days: i32) -> i32 {
        if days == 0 {
            return date;
        }

        let year = date / 10000;
        let month = (date / 100) % 100;
        let day = date % 100;

        let Some(mut current_date) = NaiveDate::from_ymd_opt(year, month as u32, day as u32) else {
            return date;
        };

        let direction = if days > 0 {
            chrono::Duration::days(1)
        } else {
            chrono::Duration::days(-1)
        };

        let mut remaining = days.abs();

        while remaining > 0 {
            current_date += direction;

            let current_yyyymmdd = current_date.year() * 10000
                + current_date.month() as i32 * 100
                + current_date.day() as i32;

            if self.is_trading_day(current_yyyymmdd) {
                remaining -= 1;
            }
        }

        current_date.year() * 10000 + current_date.month() as i32 * 100 + current_date.day() as i32
    }

    /// Creates a KRX calendar pre-loaded with 2025 Korean holidays.
    ///
    /// This method creates a calendar with all official Korean public holidays
    /// for the year 2025 when the KRX market is closed.
    ///
    /// # 2025 Korean Public Holidays (공휴일)
    ///
    /// | Date | Holiday (Korean) | English |
    /// |------|------------------|---------|
    /// | 2025-01-01 | 신정 | New Year's Day |
    /// | 2025-01-28 | 설날 연휴 | Lunar New Year Holiday |
    /// | 2025-01-29 | 설날 | Lunar New Year |
    /// | 2025-01-30 | 설날 연휴 | Lunar New Year Holiday |
    /// | 2025-03-01 | 삼일절 | Independence Movement Day |
    /// | 2025-05-05 | 어린이날 | Children's Day |
    /// | 2025-05-06 | 석가탄신일 | Buddha's Birthday |
    /// | 2025-06-06 | 현충일 | Memorial Day |
    /// | 2025-08-15 | 광복절 | Liberation Day |
    /// | 2025-10-03 | 개천절 | National Foundation Day |
    /// | 2025-10-06 | 추석 연휴 | Chuseok Holiday |
    /// | 2025-10-07 | 추석 | Chuseok |
    /// | 2025-10-08 | 추석 연휴 | Chuseok Holiday |
    /// | 2025-10-09 | 한글날 | Hangul Day |
    /// | 2025-12-25 | 성탄절 | Christmas |
    ///
    /// # Half Days (단축거래일)
    ///
    /// | Date | Holiday | Notes |
    /// |------|---------|-------|
    /// | 2025-01-27 | 설날 전날 | Lunar New Year Eve (early close at 13:00) |
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::calendar::KrxCalendar;
    ///
    /// let calendar = KrxCalendar::load_2025();
    ///
    /// // Verify holidays
    /// assert!(!calendar.is_trading_day(20250101)); // New Year's Day
    /// assert!(!calendar.is_trading_day(20250129)); // Lunar New Year
    /// assert!(!calendar.is_trading_day(20251003)); // National Foundation Day
    /// assert!(!calendar.is_trading_day(20251007)); // Chuseok
    /// assert!(!calendar.is_trading_day(20251225)); // Christmas
    ///
    /// // Verify half day
    /// assert!(calendar.is_half_day(20250127)); // Lunar New Year Eve
    ///
    /// // Regular trading day
    /// assert!(calendar.is_trading_day(20250102)); // Thursday, not a holiday
    /// ```
    #[inline]
    pub fn load_2025() -> Self {
        let mut calendar = Self::new();

        // 신정 (New Year's Day)
        calendar.add_holiday(20250101);

        // 설날 (Lunar New Year) - 3-day holiday
        calendar.add_holiday(20250128); // 설날 연휴
        calendar.add_holiday(20250129); // 설날
        calendar.add_holiday(20250130); // 설날 연휴

        // 삼일절 (Independence Movement Day)
        calendar.add_holiday(20250301);

        // 어린이날 (Children's Day)
        calendar.add_holiday(20250505);

        // 석가탄신일 (Buddha's Birthday)
        calendar.add_holiday(20250506);

        // 현충일 (Memorial Day)
        calendar.add_holiday(20250606);

        // 광복절 (Liberation Day)
        calendar.add_holiday(20250815);

        // 개천절 (National Foundation Day)
        calendar.add_holiday(20251003);

        // 추석 (Chuseok) - 3-day holiday
        calendar.add_holiday(20251006); // 추석 연휴
        calendar.add_holiday(20251007); // 추석
        calendar.add_holiday(20251008); // 추석 연휴

        // 한글날 (Hangul Day)
        calendar.add_holiday(20251009);

        // 성탄절 (Christmas)
        calendar.add_holiday(20251225);

        // 설날 전날 (Lunar New Year Eve) - Half day, early close at 13:00
        calendar.add_half_day(20250127, TradingSession::half_day());

        calendar
    }
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;

    #[test]
    fn test_krx_calendar_new_is_empty() {
        let calendar = KrxCalendar::new();
        assert!(calendar.holidays.is_empty());
        assert!(calendar.half_days.is_empty());
    }

    #[test]
    fn test_krx_calendar_default_is_empty() {
        let calendar = KrxCalendar::default();
        assert!(calendar.holidays.is_empty());
        assert!(calendar.half_days.is_empty());
    }

    #[test]
    fn test_krx_calendar_add_holiday() {
        let mut calendar = KrxCalendar::new();

        calendar.add_holiday(20250101);
        assert!(calendar.is_holiday(20250101));
        assert!(!calendar.is_holiday(20250102));

        calendar.add_holiday(20250129);
        assert!(calendar.is_holiday(20250129));
        assert_eq!(calendar.holiday_count(), 2);
    }

    #[test]
    fn test_krx_calendar_add_half_day() {
        let mut calendar = KrxCalendar::new();
        let session = TradingSession::half_day();

        calendar.add_half_day(20251224, session);
        assert!(calendar.is_half_day(20251224));
        assert!(!calendar.is_half_day(20251225));
        assert_eq!(calendar.half_day_count(), 1);
    }

    #[test]
    fn test_krx_calendar_get_session_half_day() {
        let mut calendar = KrxCalendar::new();
        calendar.add_half_day(20251224, TradingSession::half_day());

        let session = calendar.get_session(20251224);
        assert_eq!(session.phases().len(), 4);
    }

    #[test]
    fn test_krx_calendar_get_session_standard() {
        let calendar = KrxCalendar::new();
        let session = calendar.get_session(20250102);
        assert_eq!(session.phases().len(), 5);
    }

    #[test]
    fn test_krx_calendar_remove_holiday() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250101);

        assert!(calendar.remove_holiday(20250101));
        assert!(!calendar.is_holiday(20250101));
        assert!(!calendar.remove_holiday(20250101));
    }

    #[test]
    fn test_krx_calendar_remove_half_day() {
        let mut calendar = KrxCalendar::new();
        calendar.add_half_day(20251224, TradingSession::half_day());

        let removed = calendar.remove_half_day(20251224);
        assert!(removed.is_some());
        assert!(!calendar.is_half_day(20251224));
        assert!(calendar.remove_half_day(20251224).is_none());
    }

    #[test]
    fn test_krx_calendar_clear() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250101);
        calendar.add_holiday(20250301);
        calendar.add_half_day(20251224, TradingSession::half_day());

        assert_eq!(calendar.holiday_count(), 2);
        assert_eq!(calendar.half_day_count(), 1);

        calendar.clear();

        assert!(calendar.holidays.is_empty());
        assert!(calendar.half_days.is_empty());
    }

    #[test]
    fn test_krx_calendar_clone() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250101);
        calendar.add_half_day(20251224, TradingSession::half_day());

        let cloned = calendar.clone();
        assert!(cloned.is_holiday(20250101));
        assert!(cloned.is_half_day(20251224));
    }

    #[test]
    fn test_krx_calendar_duplicate_holiday() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250101);
        calendar.add_holiday(20250101);
        assert_eq!(calendar.holiday_count(), 1);
    }

    #[test]
    fn test_krx_calendar_overwrite_half_day() {
        let mut calendar = KrxCalendar::new();
        calendar.add_half_day(20251224, TradingSession::half_day());
        calendar.add_half_day(20251224, TradingSession::default());

        let session = calendar.get_session(20251224);
        assert_eq!(session.phases().len(), 5);
        assert_eq!(calendar.half_day_count(), 1);
    }

    #[test]
    fn test_trading_phase_times() {
        // PreMarket: 08:00-08:30 (480-510)
        assert_eq!(TradingPhase::PreMarket.start_minute(), 480);
        assert_eq!(TradingPhase::PreMarket.end_minute(), 510);

        // OpeningAuction: 08:30-09:00 (510-540)
        assert_eq!(TradingPhase::OpeningAuction.start_minute(), 510);
        assert_eq!(TradingPhase::OpeningAuction.end_minute(), 540);

        // Continuous: 09:00-15:20 (540-920)
        assert_eq!(TradingPhase::Continuous.start_minute(), 540);
        assert_eq!(TradingPhase::Continuous.end_minute(), 920);

        // ClosingAuction: 15:20-15:30 (920-930)
        assert_eq!(TradingPhase::ClosingAuction.start_minute(), 920);
        assert_eq!(TradingPhase::ClosingAuction.end_minute(), 930);

        // AfterHours: 15:40-16:00 (940-960)
        assert_eq!(TradingPhase::AfterHours.start_minute(), 940);
        assert_eq!(TradingPhase::AfterHours.end_minute(), 960);
    }

    #[test]
    fn test_trading_phase_derive_traits() {
        // Test Clone
        let phase = TradingPhase::Continuous;
        let cloned = phase;
        assert_eq!(phase, cloned);

        // Test Copy
        let copied = phase;
        assert_eq!(phase, copied);

        // Test Debug
        assert_eq!(format!("{:?}", TradingPhase::PreMarket), "PreMarket");
        assert_eq!(format!("{:?}", TradingPhase::Continuous), "Continuous");

        // Test PartialEq and Eq
        assert_eq!(TradingPhase::Continuous, TradingPhase::Continuous);
        assert_ne!(TradingPhase::Continuous, TradingPhase::PreMarket);

        // Test Hash
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(TradingPhase::PreMarket);
        set.insert(TradingPhase::Continuous);
        set.insert(TradingPhase::PreMarket); // duplicate
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_trading_phase_serialization() {
        let phase = TradingPhase::Continuous;
        let json = serde_json::to_string(&phase).unwrap();
        assert_eq!(json, "\"continuous\"");

        let deserialized: TradingPhase = serde_json::from_str("\"closing_auction\"").unwrap();
        assert_eq!(deserialized, TradingPhase::ClosingAuction);
    }

    #[test]
    fn test_trading_phase_korean_name() {
        assert_eq!(TradingPhase::PreMarket.korean_name(), "장전시간외");
        assert_eq!(TradingPhase::OpeningAuction.korean_name(), "장개시동시호가");
        assert_eq!(TradingPhase::Continuous.korean_name(), "정규장");
        assert_eq!(TradingPhase::ClosingAuction.korean_name(), "장마감동시호가");
        assert_eq!(TradingPhase::AfterHours.korean_name(), "장후시간외");
    }

    #[test]
    fn test_trading_phase_is_continuous() {
        assert!(TradingPhase::Continuous.is_continuous());
        assert!(!TradingPhase::PreMarket.is_continuous());
        assert!(!TradingPhase::OpeningAuction.is_continuous());
        assert!(!TradingPhase::ClosingAuction.is_continuous());
        assert!(!TradingPhase::AfterHours.is_continuous());
    }

    #[test]
    fn test_trading_phase_is_auction() {
        assert!(TradingPhase::OpeningAuction.is_auction());
        assert!(TradingPhase::ClosingAuction.is_auction());
        assert!(!TradingPhase::PreMarket.is_auction());
        assert!(!TradingPhase::Continuous.is_auction());
        assert!(!TradingPhase::AfterHours.is_auction());
    }

    #[test]
    fn test_trading_phase_display() {
        assert_eq!(format!("{}", TradingPhase::Continuous), "정규장");
        assert_eq!(
            format!("{}", TradingPhase::OpeningAuction),
            "장개시동시호가"
        );
    }

    #[test]
    fn test_trading_session_default() {
        let session = TradingSession::default();
        let phases = session.phases();

        assert_eq!(phases.len(), 5);

        // Verify all 5 phases with correct times
        assert_eq!(phases[0], (TradingPhase::PreMarket, 480, 510));
        assert_eq!(phases[1], (TradingPhase::OpeningAuction, 510, 540));
        assert_eq!(phases[2], (TradingPhase::Continuous, 540, 920));
        assert_eq!(phases[3], (TradingPhase::ClosingAuction, 920, 930));
        assert_eq!(phases[4], (TradingPhase::AfterHours, 940, 960));
    }

    #[test]
    fn test_trading_session_custom() {
        let session = TradingSession::new(vec![(TradingPhase::Continuous, 540, 900)]);

        assert_eq!(session.phases().len(), 1);
        assert_eq!(session.phases()[0], (TradingPhase::Continuous, 540, 900));
    }

    #[test]
    fn test_trading_session_total_minutes() {
        let session = TradingSession::default();
        // PreMarket(30) + OpeningAuction(30) + Continuous(380) + ClosingAuction(10) + AfterHours(20) = 470
        assert_eq!(session.total_trading_minutes(), 470);
    }

    #[test]
    fn test_trading_session_phase_at() {
        let session = TradingSession::default();

        // PreMarket: 480-510
        assert_eq!(session.phase_at(480), Some(TradingPhase::PreMarket));
        assert_eq!(session.phase_at(500), Some(TradingPhase::PreMarket));
        assert_eq!(session.phase_at(509), Some(TradingPhase::PreMarket));

        // OpeningAuction: 510-540
        assert_eq!(session.phase_at(510), Some(TradingPhase::OpeningAuction));
        assert_eq!(session.phase_at(525), Some(TradingPhase::OpeningAuction));
        assert_eq!(session.phase_at(539), Some(TradingPhase::OpeningAuction));

        // Continuous: 540-920
        assert_eq!(session.phase_at(540), Some(TradingPhase::Continuous));
        assert_eq!(session.phase_at(720), Some(TradingPhase::Continuous));
        assert_eq!(session.phase_at(919), Some(TradingPhase::Continuous));

        // ClosingAuction: 920-930
        assert_eq!(session.phase_at(920), Some(TradingPhase::ClosingAuction));
        assert_eq!(session.phase_at(925), Some(TradingPhase::ClosingAuction));
        assert_eq!(session.phase_at(929), Some(TradingPhase::ClosingAuction));

        // Gap: 930-940 (no trading)
        assert_eq!(session.phase_at(930), None);
        assert_eq!(session.phase_at(935), None);
        assert_eq!(session.phase_at(939), None);

        // AfterHours: 940-960
        assert_eq!(session.phase_at(940), Some(TradingPhase::AfterHours));
        assert_eq!(session.phase_at(950), Some(TradingPhase::AfterHours));
        assert_eq!(session.phase_at(959), Some(TradingPhase::AfterHours));

        // After market close
        assert_eq!(session.phase_at(960), None);
        assert_eq!(session.phase_at(1000), None);

        // Before market open
        assert_eq!(session.phase_at(0), None);
        assert_eq!(session.phase_at(300), None);
        assert_eq!(session.phase_at(479), None);
    }

    #[test]
    fn test_trading_session_half_day() {
        let session = TradingSession::half_day();
        let phases = session.phases();

        assert_eq!(phases.len(), 4); // No AfterHours

        // Verify times
        assert_eq!(phases[0], (TradingPhase::PreMarket, 480, 510));
        assert_eq!(phases[1], (TradingPhase::OpeningAuction, 510, 540));
        assert_eq!(phases[2], (TradingPhase::Continuous, 540, 770)); // Ends at 12:50
        assert_eq!(phases[3], (TradingPhase::ClosingAuction, 770, 780)); // 12:50-13:00

        // Total trading minutes should be less than full day
        let full_day = TradingSession::default();
        assert!(session.total_trading_minutes() < full_day.total_trading_minutes());
    }

    #[test]
    fn test_trading_session_clone_and_eq() {
        let session1 = TradingSession::default();
        let session2 = session1.clone();

        assert_eq!(session1, session2);
    }

    #[test]
    fn test_phase_time_calculations() {
        // Verify time calculations using hours and minutes
        fn to_minutes(hours: u16, minutes: u16) -> u16 {
            hours * 60 + minutes
        }

        assert_eq!(TradingPhase::PreMarket.start_minute(), to_minutes(8, 0));
        assert_eq!(TradingPhase::PreMarket.end_minute(), to_minutes(8, 30));
        assert_eq!(
            TradingPhase::OpeningAuction.start_minute(),
            to_minutes(8, 30)
        );
        assert_eq!(TradingPhase::OpeningAuction.end_minute(), to_minutes(9, 0));
        assert_eq!(TradingPhase::Continuous.start_minute(), to_minutes(9, 0));
        assert_eq!(TradingPhase::Continuous.end_minute(), to_minutes(15, 20));
        assert_eq!(
            TradingPhase::ClosingAuction.start_minute(),
            to_minutes(15, 20)
        );
        assert_eq!(
            TradingPhase::ClosingAuction.end_minute(),
            to_minutes(15, 30)
        );
        assert_eq!(TradingPhase::AfterHours.start_minute(), to_minutes(15, 40));
        assert_eq!(TradingPhase::AfterHours.end_minute(), to_minutes(16, 0));
    }

    #[test]
    fn test_is_trading_day_holiday() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250101);
        assert!(!calendar.is_trading_day(20250101));
    }

    #[test]
    fn test_is_trading_day_weekday_not_holiday() {
        let calendar = KrxCalendar::new();
        assert!(calendar.is_trading_day(20250102));
    }

    #[test]
    fn test_is_trading_day_saturday() {
        let calendar = KrxCalendar::new();
        assert!(!calendar.is_trading_day(20250104));
    }

    #[test]
    fn test_is_trading_day_sunday() {
        let calendar = KrxCalendar::new();
        assert!(!calendar.is_trading_day(20250105));
    }

    #[test]
    fn test_is_trading_day_invalid_date() {
        let calendar = KrxCalendar::new();
        assert!(!calendar.is_trading_day(20251301));
        assert!(!calendar.is_trading_day(20250230));
    }

    #[test]
    fn test_is_trading_day_full_week() {
        let calendar = KrxCalendar::new();
        assert!(calendar.is_trading_day(20250106));
        assert!(calendar.is_trading_day(20250107));
        assert!(calendar.is_trading_day(20250108));
        assert!(calendar.is_trading_day(20250109));
        assert!(calendar.is_trading_day(20250110));
        assert!(!calendar.is_trading_day(20250111));
        assert!(!calendar.is_trading_day(20250112));
    }

    #[test]
    fn test_get_trading_phase_continuous_at_540() {
        assert_eq!(get_trading_phase(540), Some(TradingPhase::Continuous));
    }

    #[test]
    fn test_get_trading_phase_closing_auction_at_920() {
        assert_eq!(get_trading_phase(920), Some(TradingPhase::ClosingAuction));
    }

    #[test]
    fn test_get_trading_phase_premarket_boundaries() {
        assert_eq!(get_trading_phase(480), Some(TradingPhase::PreMarket));
        assert_eq!(get_trading_phase(490), Some(TradingPhase::PreMarket));
        assert_eq!(get_trading_phase(509), Some(TradingPhase::PreMarket));
        assert_eq!(get_trading_phase(510), Some(TradingPhase::OpeningAuction));
    }

    #[test]
    fn test_get_trading_phase_opening_auction_boundaries() {
        assert_eq!(get_trading_phase(510), Some(TradingPhase::OpeningAuction));
        assert_eq!(get_trading_phase(525), Some(TradingPhase::OpeningAuction));
        assert_eq!(get_trading_phase(539), Some(TradingPhase::OpeningAuction));
        assert_eq!(get_trading_phase(540), Some(TradingPhase::Continuous));
    }

    #[test]
    fn test_get_trading_phase_continuous_boundaries() {
        assert_eq!(get_trading_phase(540), Some(TradingPhase::Continuous));
        assert_eq!(get_trading_phase(720), Some(TradingPhase::Continuous));
        assert_eq!(get_trading_phase(800), Some(TradingPhase::Continuous));
        assert_eq!(get_trading_phase(919), Some(TradingPhase::Continuous));
        assert_eq!(get_trading_phase(920), Some(TradingPhase::ClosingAuction));
    }

    #[test]
    fn test_get_trading_phase_closing_auction_boundaries() {
        assert_eq!(get_trading_phase(920), Some(TradingPhase::ClosingAuction));
        assert_eq!(get_trading_phase(925), Some(TradingPhase::ClosingAuction));
        assert_eq!(get_trading_phase(929), Some(TradingPhase::ClosingAuction));
        assert_eq!(get_trading_phase(930), None);
    }

    #[test]
    fn test_get_trading_phase_gap_930_to_940() {
        assert_eq!(get_trading_phase(930), None);
        assert_eq!(get_trading_phase(935), None);
        assert_eq!(get_trading_phase(939), None);
    }

    #[test]
    fn test_get_trading_phase_after_hours_boundaries() {
        assert_eq!(get_trading_phase(940), Some(TradingPhase::AfterHours));
        assert_eq!(get_trading_phase(950), Some(TradingPhase::AfterHours));
        assert_eq!(get_trading_phase(959), Some(TradingPhase::AfterHours));
        assert_eq!(get_trading_phase(960), None);
    }

    #[test]
    fn test_get_trading_phase_before_market_open() {
        assert_eq!(get_trading_phase(0), None);
        assert_eq!(get_trading_phase(300), None);
        assert_eq!(get_trading_phase(420), None);
        assert_eq!(get_trading_phase(479), None);
    }

    #[test]
    fn test_get_trading_phase_after_market_close() {
        assert_eq!(get_trading_phase(960), None);
        assert_eq!(get_trading_phase(990), None);
        assert_eq!(get_trading_phase(1080), None);
        assert_eq!(get_trading_phase(1439), None);
    }

    #[test]
    fn test_get_trading_phase_all_phase_starts() {
        assert_eq!(get_trading_phase(480), Some(TradingPhase::PreMarket));
        assert_eq!(get_trading_phase(510), Some(TradingPhase::OpeningAuction));
        assert_eq!(get_trading_phase(540), Some(TradingPhase::Continuous));
        assert_eq!(get_trading_phase(920), Some(TradingPhase::ClosingAuction));
        assert_eq!(get_trading_phase(940), Some(TradingPhase::AfterHours));
    }

    #[test]
    fn test_get_trading_phase_consistency_with_session_phase_at() {
        let session = TradingSession::default();
        for minute in 0..1440 {
            assert_eq!(
                get_trading_phase(minute),
                session.phase_at(minute),
                "Mismatch at minute {}",
                minute
            );
        }
    }

    #[test]
    fn test_add_business_days_forward_skip_weekend() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250102, 2), 20250106);
    }

    #[test]
    fn test_add_business_days_friday_plus_two() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250103, 2), 20250107);
    }

    #[test]
    fn test_add_business_days_backward_skip_weekend() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250106, -1), 20250103);
    }

    #[test]
    fn test_add_business_days_zero_days() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250102, 0), 20250102);
    }

    #[test]
    fn test_add_business_days_skip_holiday() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250103);
        assert_eq!(calendar.add_business_days(20250102, 1), 20250106);
    }

    #[test]
    fn test_add_business_days_backward_skip_holiday() {
        let mut calendar = KrxCalendar::new();
        calendar.add_holiday(20250103);
        assert_eq!(calendar.add_business_days(20250106, -1), 20250102);
    }

    #[test]
    fn test_add_business_days_multiple_forward() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250102, 5), 20250109);
    }

    #[test]
    fn test_add_business_days_multiple_backward() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250110, -5), 20250103);
    }

    #[test]
    fn test_add_business_days_invalid_date() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20251301, 1), 20251301);
    }

    #[test]
    fn test_add_business_days_single_forward() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250102, 1), 20250103);
    }

    #[test]
    fn test_add_business_days_cross_month() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250131, 1), 20250203);
    }

    #[test]
    fn test_add_business_days_t_plus_2_settlement() {
        let calendar = KrxCalendar::new();
        assert_eq!(calendar.add_business_days(20250102, 2), 20250106);
        assert_eq!(calendar.add_business_days(20250103, 2), 20250107);
        assert_eq!(calendar.add_business_days(20250106, 2), 20250108);
    }

    #[test]
    fn test_load_2025_holiday_count() {
        let calendar = KrxCalendar::load_2025();
        assert_eq!(calendar.holiday_count(), 15);
    }

    #[test]
    fn test_load_2025_half_day_count() {
        let calendar = KrxCalendar::load_2025();
        assert_eq!(calendar.half_day_count(), 1);
    }

    #[test]
    fn test_load_2025_new_years_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250101));
        assert!(calendar.is_holiday(20250101));
    }

    #[test]
    fn test_load_2025_lunar_new_year() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250128));
        assert!(!calendar.is_trading_day(20250129));
        assert!(!calendar.is_trading_day(20250130));
        assert!(calendar.is_holiday(20250128));
        assert!(calendar.is_holiday(20250129));
        assert!(calendar.is_holiday(20250130));
    }

    #[test]
    fn test_load_2025_lunar_new_year_eve_half_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(calendar.is_half_day(20250127));
        assert!(calendar.is_trading_day(20250127));

        let session = calendar.get_session(20250127);
        assert_eq!(session.phases().len(), 4);
    }

    #[test]
    fn test_load_2025_independence_movement_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250301));
        assert!(calendar.is_holiday(20250301));
    }

    #[test]
    fn test_load_2025_childrens_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250505));
        assert!(calendar.is_holiday(20250505));
    }

    #[test]
    fn test_load_2025_buddhas_birthday() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250506));
        assert!(calendar.is_holiday(20250506));
    }

    #[test]
    fn test_load_2025_memorial_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250606));
        assert!(calendar.is_holiday(20250606));
    }

    #[test]
    fn test_load_2025_liberation_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250815));
        assert!(calendar.is_holiday(20250815));
    }

    #[test]
    fn test_load_2025_national_foundation_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20251003));
        assert!(calendar.is_holiday(20251003));
    }

    #[test]
    fn test_load_2025_chuseok() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20251006));
        assert!(!calendar.is_trading_day(20251007));
        assert!(!calendar.is_trading_day(20251008));
        assert!(calendar.is_holiday(20251006));
        assert!(calendar.is_holiday(20251007));
        assert!(calendar.is_holiday(20251008));
    }

    #[test]
    fn test_load_2025_hangul_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20251009));
        assert!(calendar.is_holiday(20251009));
    }

    #[test]
    fn test_load_2025_christmas() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20251225));
        assert!(calendar.is_holiday(20251225));
    }

    #[test]
    fn test_load_2025_regular_trading_day() {
        let calendar = KrxCalendar::load_2025();
        assert!(calendar.is_trading_day(20250102));
        assert!(calendar.is_trading_day(20250303));
        assert!(calendar.is_trading_day(20250701));
    }

    #[test]
    fn test_load_2025_weekend_still_not_trading() {
        let calendar = KrxCalendar::load_2025();
        assert!(!calendar.is_trading_day(20250104));
        assert!(!calendar.is_trading_day(20250105));
    }

    #[test]
    fn test_load_2025_all_holidays_listed() {
        let calendar = KrxCalendar::load_2025();
        let expected_holidays = vec![
            20250101, // 신정
            20250128, 20250129, 20250130, // 설날
            20250301, // 삼일절
            20250505, // 어린이날
            20250506, // 석가탄신일
            20250606, // 현충일
            20250815, // 광복절
            20251003, // 개천절
            20251006, 20251007, 20251008, // 추석
            20251009, // 한글날
            20251225, // 성탄절
        ];

        for holiday in expected_holidays {
            assert!(
                calendar.is_holiday(holiday),
                "Expected {} to be a holiday",
                holiday
            );
        }
    }

    #[test]
    fn test_order_type_korean_name() {
        assert_eq!(OrderType::Limit.korean_name(), "지정가");
        assert_eq!(OrderType::Market.korean_name(), "시장가");
        assert_eq!(OrderType::MarketOnOpen.korean_name(), "시초가");
        assert_eq!(OrderType::MarketOnClose.korean_name(), "종가");
    }

    #[test]
    fn test_order_type_is_auction_only() {
        assert!(!OrderType::Limit.is_auction_only());
        assert!(!OrderType::Market.is_auction_only());
        assert!(OrderType::MarketOnOpen.is_auction_only());
        assert!(OrderType::MarketOnClose.is_auction_only());
    }

    #[test]
    fn test_order_type_is_market_variant() {
        assert!(!OrderType::Limit.is_market_variant());
        assert!(OrderType::Market.is_market_variant());
        assert!(OrderType::MarketOnOpen.is_market_variant());
        assert!(OrderType::MarketOnClose.is_market_variant());
    }

    #[test]
    fn test_order_type_display() {
        assert_eq!(format!("{}", OrderType::Limit), "지정가");
        assert_eq!(format!("{}", OrderType::Market), "시장가");
        assert_eq!(format!("{}", OrderType::MarketOnOpen), "시초가");
        assert_eq!(format!("{}", OrderType::MarketOnClose), "종가");
    }

    #[test]
    fn test_order_type_debug() {
        assert_eq!(format!("{:?}", OrderType::Limit), "Limit");
        assert_eq!(format!("{:?}", OrderType::Market), "Market");
        assert_eq!(format!("{:?}", OrderType::MarketOnOpen), "MarketOnOpen");
        assert_eq!(format!("{:?}", OrderType::MarketOnClose), "MarketOnClose");
    }

    #[test]
    fn test_order_type_serialization() {
        let limit = OrderType::Limit;
        let json = serde_json::to_string(&limit).unwrap();
        assert_eq!(json, "\"limit\"");

        let market: OrderType = serde_json::from_str("\"market\"").unwrap();
        assert_eq!(market, OrderType::Market);

        let on_open: OrderType = serde_json::from_str("\"market_on_open\"").unwrap();
        assert_eq!(on_open, OrderType::MarketOnOpen);

        let on_close: OrderType = serde_json::from_str("\"market_on_close\"").unwrap();
        assert_eq!(on_close, OrderType::MarketOnClose);
    }

    #[test]
    fn test_order_type_clone_copy_eq() {
        let order = OrderType::Limit;
        let cloned = order;
        let copied = order;

        assert_eq!(order, cloned);
        assert_eq!(order, copied);
        assert_ne!(OrderType::Limit, OrderType::Market);
    }

    #[test]
    fn test_order_type_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(OrderType::Limit);
        set.insert(OrderType::Market);
        set.insert(OrderType::Limit);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_is_order_type_allowed_limit_in_premarket() {
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::PreMarket
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_in_continuous() {
        assert!(is_order_type_allowed(
            OrderType::Market,
            TradingPhase::Continuous
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_in_opening_auction() {
        assert!(!is_order_type_allowed(
            OrderType::Market,
            TradingPhase::OpeningAuction
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_on_close_in_closing_auction() {
        assert!(is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::ClosingAuction
        ));
    }

    #[test]
    fn test_is_order_type_allowed_limit_all_phases() {
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::PreMarket
        ));
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::OpeningAuction
        ));
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::Continuous
        ));
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::ClosingAuction
        ));
        assert!(is_order_type_allowed(
            OrderType::Limit,
            TradingPhase::AfterHours
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_only_continuous() {
        assert!(!is_order_type_allowed(
            OrderType::Market,
            TradingPhase::PreMarket
        ));
        assert!(!is_order_type_allowed(
            OrderType::Market,
            TradingPhase::OpeningAuction
        ));
        assert!(is_order_type_allowed(
            OrderType::Market,
            TradingPhase::Continuous
        ));
        assert!(!is_order_type_allowed(
            OrderType::Market,
            TradingPhase::ClosingAuction
        ));
        assert!(!is_order_type_allowed(
            OrderType::Market,
            TradingPhase::AfterHours
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_on_open_only_opening_auction() {
        assert!(!is_order_type_allowed(
            OrderType::MarketOnOpen,
            TradingPhase::PreMarket
        ));
        assert!(is_order_type_allowed(
            OrderType::MarketOnOpen,
            TradingPhase::OpeningAuction
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnOpen,
            TradingPhase::Continuous
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnOpen,
            TradingPhase::ClosingAuction
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnOpen,
            TradingPhase::AfterHours
        ));
    }

    #[test]
    fn test_is_order_type_allowed_market_on_close_only_closing_auction() {
        assert!(!is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::PreMarket
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::OpeningAuction
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::Continuous
        ));
        assert!(is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::ClosingAuction
        ));
        assert!(!is_order_type_allowed(
            OrderType::MarketOnClose,
            TradingPhase::AfterHours
        ));
    }
}
