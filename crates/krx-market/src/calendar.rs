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
            TradingPhase::PreMarket => 480,        // 08:00
            TradingPhase::OpeningAuction => 510,   // 08:30
            TradingPhase::Continuous => 540,       // 09:00
            TradingPhase::ClosingAuction => 920,   // 15:20
            TradingPhase::AfterHours => 940,       // 15:40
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
            TradingPhase::PreMarket => 510,        // 08:30
            TradingPhase::OpeningAuction => 540,   // 09:00
            TradingPhase::Continuous => 920,       // 15:20
            TradingPhase::ClosingAuction => 930,   // 15:30
            TradingPhase::AfterHours => 960,       // 16:00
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
                (TradingPhase::PreMarket, 480, 510),       // 08:00-08:30
                (TradingPhase::OpeningAuction, 510, 540),  // 08:30-09:00
                (TradingPhase::Continuous, 540, 920),      // 09:00-15:20
                (TradingPhase::ClosingAuction, 920, 930),  // 15:20-15:30
                (TradingPhase::AfterHours, 940, 960),      // 15:40-16:00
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
        self.half_days
            .get(&date)
            .cloned()
            .unwrap_or_default()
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
}

#[cfg(test)]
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
        let cloned = phase.clone();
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
        assert_eq!(format!("{}", TradingPhase::OpeningAuction), "장개시동시호가");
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
        let session = TradingSession::new(vec![
            (TradingPhase::Continuous, 540, 900),
        ]);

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
        assert_eq!(phases[2], (TradingPhase::Continuous, 540, 770));     // Ends at 12:50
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
        assert_eq!(TradingPhase::OpeningAuction.start_minute(), to_minutes(8, 30));
        assert_eq!(TradingPhase::OpeningAuction.end_minute(), to_minutes(9, 0));
        assert_eq!(TradingPhase::Continuous.start_minute(), to_minutes(9, 0));
        assert_eq!(TradingPhase::Continuous.end_minute(), to_minutes(15, 20));
        assert_eq!(TradingPhase::ClosingAuction.start_minute(), to_minutes(15, 20));
        assert_eq!(TradingPhase::ClosingAuction.end_minute(), to_minutes(15, 30));
        assert_eq!(TradingPhase::AfterHours.start_minute(), to_minutes(15, 40));
        assert_eq!(TradingPhase::AfterHours.end_minute(), to_minutes(16, 0));
    }
}
