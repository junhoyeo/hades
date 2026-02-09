//! KRX Volatility Interruption (VI) System.
//!
//! Korea Exchange implements a Volatility Interruption system to prevent extreme
//! price movements during trading. This module provides types for representing
//! VI rules with instrument-type awareness.
//!
//! # VI Thresholds (per KRX regulation)
//!
//! | Category | Dynamic VI (Regular) | Dynamic VI (Closing Auction) | Static VI |
//! |----------|---------------------|------------------------------|-----------|
//! | KOSPI200 constituents | ±3% | ±2% | ±10% |
//! | Other KOSPI stocks | ±6% | ±4% | ±10% |
//! | KOSDAQ stocks | ±6% | ±4% | ±10% |
//!
//! # Cooling Period
//!
//! When VI is triggered, trading is halted for 2 minutes (120 seconds) to allow
//! price discovery through a single-price auction.
//!
//! # Max Triggers
//!
//! Each stock can trigger VI up to 5 times per trading day. After the 5th trigger,
//! trading continues without VI protection.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::calendar::TradingPhase;

// ==================== Error Types ====================

/// Errors that can occur during VI operations.
///
/// # Examples
///
/// ```
/// use krx_market::vi::ViError;
///
/// let err = ViError::DataFileNotFound { path: "kospi200.json".to_string() };
/// assert!(err.to_string().contains("kospi200.json"));
/// ```
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ViError {
    /// Data file not found.
    #[error("VI data file not found: {path}")]
    DataFileNotFound {
        /// Path to the missing file
        path: String,
    },

    /// Failed to parse data file.
    #[error("Failed to parse VI data file: {reason}")]
    ParseError {
        /// Reason for the parse failure
        reason: String,
    },

    /// Invalid date format.
    #[error("Invalid date format: {date} (expected YYYYMMDD)")]
    InvalidDate {
        /// The invalid date value
        date: i32,
    },

    /// No data available for the requested date.
    #[error("No KOSPI200 constituent data available for date {date}")]
    NoDataForDate {
        /// The requested date
        date: i32,
    },
}

// ==================== KOSPI200 Index ====================

/// KOSPI200 index constituent lookup.
///
/// This struct maintains a set of stock codes that are constituents of the
/// KOSPI200 index for a specific date. KOSPI200 constituents have tighter
/// VI thresholds (3%/2%) compared to other stocks (6%/4%).
///
/// The KOSPI200 index is rebalanced quarterly (in March, June, September, December),
/// so the constituent list changes over time.
///
/// # Examples
///
/// ```
/// use krx_market::vi::Kospi200Index;
///
/// // Create an empty index for testing
/// let index = Kospi200Index::empty();
/// assert_eq!(index.count(), 0);
/// assert!(!index.is_constituent("005930"));
///
/// // Create an index with specific constituents
/// let constituents = vec!["005930".to_string(), "000660".to_string()];
/// let index = Kospi200Index::new(20250101, constituents);
/// assert_eq!(index.count(), 2);
/// assert!(index.is_constituent("005930")); // Samsung Electronics
/// assert!(index.is_constituent("000660")); // SK Hynix
/// assert!(!index.is_constituent("035720")); // Kakao (not in this list)
/// ```
#[derive(Clone, Debug, Default)]
pub struct Kospi200Index {
    /// Set of stock codes that are KOSPI200 constituents.
    /// Stock codes are 6-digit strings (e.g., "005930" for Samsung Electronics).
    constituents: HashSet<String>,

    /// The effective date for this constituent list (YYYYMMDD format).
    /// This indicates when this list became valid (typically a quarterly rebalance date).
    effective_date: i32,
}

impl Kospi200Index {
    /// Creates an empty KOSPI200 index.
    ///
    /// This is useful for testing or when no data is available.
    /// An empty index will return `false` for all `is_constituent()` checks.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let index = Kospi200Index::empty();
    /// assert_eq!(index.count(), 0);
    /// assert_eq!(index.effective_date(), 0);
    /// assert!(!index.is_constituent("005930"));
    /// ```
    #[inline]
    pub fn empty() -> Self {
        Self {
            constituents: HashSet::new(),
            effective_date: 0,
        }
    }

    /// Creates a new KOSPI200 index with the specified constituents.
    ///
    /// # Arguments
    ///
    /// * `effective_date` - The date this list is valid from (YYYYMMDD format)
    /// * `constituents` - Vector of stock codes that are KOSPI200 constituents
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let constituents = vec![
    ///     "005930".to_string(), // Samsung Electronics
    ///     "000660".to_string(), // SK Hynix
    ///     "005380".to_string(), // Hyundai Motor
    /// ];
    /// let index = Kospi200Index::new(20250101, constituents);
    ///
    /// assert_eq!(index.count(), 3);
    /// assert_eq!(index.effective_date(), 20250101);
    /// assert!(index.is_constituent("005930"));
    /// ```
    pub fn new(effective_date: i32, constituents: Vec<String>) -> Self {
        Self {
            constituents: constituents.into_iter().collect(),
            effective_date,
        }
    }

    /// Creates a KOSPI200 index from a HashSet of constituents.
    ///
    /// This is useful when you already have constituents in a HashSet.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::HashSet;
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let mut constituents = HashSet::new();
    /// constituents.insert("005930".to_string());
    /// constituents.insert("000660".to_string());
    ///
    /// let index = Kospi200Index::from_set(20250101, constituents);
    /// assert_eq!(index.count(), 2);
    /// ```
    pub fn from_set(effective_date: i32, constituents: HashSet<String>) -> Self {
        Self {
            constituents,
            effective_date,
        }
    }

    /// Loads KOSPI200 constituent data from a JSON file.
    ///
    /// The JSON file should have the format:
    /// ```json
    /// {
    ///   "effective_date": 20250101,
    ///   "constituents": ["005930", "000660", ...]
    /// }
    /// ```
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the JSON data file
    ///
    /// # Returns
    ///
    /// * `Ok(Kospi200Index)` - Successfully loaded index
    /// * `Err(ViError)` - If file not found or parse error
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let index = Kospi200Index::load_from_file(Path::new("data/kospi200_constituents.json"));
    /// ```
    pub fn load_from_file(path: &Path) -> Result<Self, ViError> {
        let content = std::fs::read_to_string(path).map_err(|_| ViError::DataFileNotFound {
            path: path.display().to_string(),
        })?;

        Self::load_from_json(&content)
    }

    /// Loads KOSPI200 constituent data from a JSON string.
    ///
    /// # Arguments
    ///
    /// * `json` - JSON string with constituent data
    ///
    /// # Returns
    ///
    /// * `Ok(Kospi200Index)` - Successfully parsed index
    /// * `Err(ViError::ParseError)` - If JSON is invalid
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let json = r#"{
    ///     "effective_date": 20250101,
    ///     "constituents": ["005930", "000660"]
    /// }"#;
    ///
    /// let index = Kospi200Index::load_from_json(json).unwrap();
    /// assert_eq!(index.count(), 2);
    /// assert!(index.is_constituent("005930"));
    /// ```
    pub fn load_from_json(json: &str) -> Result<Self, ViError> {
        #[derive(Deserialize)]
        struct Kospi200Data {
            effective_date: i32,
            constituents: Vec<String>,
        }

        let data: Kospi200Data = serde_json::from_str(json).map_err(|e| ViError::ParseError {
            reason: e.to_string(),
        })?;

        Ok(Self::new(data.effective_date, data.constituents))
    }

    /// Loads KOSPI200 constituent data for a specific date.
    ///
    /// This method attempts to find the appropriate constituent list for the given date.
    /// Currently, this returns an empty index if no data file is found, allowing
    /// graceful degradation (all stocks will use standard VI thresholds).
    ///
    /// In a production environment, this would load from a data directory with
    /// historical constituent lists organized by effective date.
    ///
    /// # Arguments
    ///
    /// * `date` - The date for which to load constituents (YYYYMMDD format)
    ///
    /// # Returns
    ///
    /// * `Ok(Kospi200Index)` - Index with constituents valid for the date
    /// * `Err(ViError)` - If data loading fails (currently returns empty index instead)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// // Currently returns empty index when no data file exists
    /// let index = Kospi200Index::load(20250101).unwrap();
    /// // In production with data: assert!(index.count() == 200);
    /// ```
    pub fn load(date: i32) -> Result<Self, ViError> {
        // Validate date format (basic check)
        if !(19900101..=99991231).contains(&date) {
            return Err(ViError::InvalidDate { date });
        }

        // Try to load from data directory
        // Default data path: data/kospi200_constituents.json
        let data_path = Path::new("data/kospi200_constituents.json");

        if data_path.exists() {
            return Self::load_from_file(data_path);
        }

        // Alternative: try date-specific file
        let date_specific_path = format!("data/kospi200_{}.json", date);
        let date_path = Path::new(&date_specific_path);

        if date_path.exists() {
            return Self::load_from_file(date_path);
        }

        // No data file found - return empty index for graceful degradation
        // This means all stocks will use standard VI thresholds (6%/4%)
        // which is safe but slightly less accurate for KOSPI200 constituents
        Ok(Self::empty())
    }

    /// Returns whether the given stock code is a KOSPI200 constituent.
    ///
    /// This is an O(1) lookup operation using a HashSet.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock code to check (e.g., "005930")
    ///
    /// # Returns
    ///
    /// * `true` - If the stock is a KOSPI200 constituent
    /// * `false` - If the stock is not in the KOSPI200 index
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let constituents = vec!["005930".to_string(), "000660".to_string()];
    /// let index = Kospi200Index::new(20250101, constituents);
    ///
    /// assert!(index.is_constituent("005930"));  // Samsung Electronics
    /// assert!(index.is_constituent("000660"));  // SK Hynix
    /// assert!(!index.is_constituent("035720")); // Not in index
    /// ```
    #[inline]
    pub fn is_constituent(&self, symbol: &str) -> bool {
        self.constituents.contains(symbol)
    }

    /// Returns the effective date of this constituent list.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let index = Kospi200Index::new(20250101, vec!["005930".to_string()]);
    /// assert_eq!(index.effective_date(), 20250101);
    /// ```
    #[inline]
    pub fn effective_date(&self) -> i32 {
        self.effective_date
    }

    /// Returns the number of constituents in this index.
    ///
    /// For a valid KOSPI200 index, this should be 200.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let index = Kospi200Index::empty();
    /// assert_eq!(index.count(), 0);
    ///
    /// let index = Kospi200Index::new(20250101, vec!["005930".to_string(), "000660".to_string()]);
    /// assert_eq!(index.count(), 2);
    /// ```
    #[inline]
    pub fn count(&self) -> usize {
        self.constituents.len()
    }

    /// Returns whether this index is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let empty = Kospi200Index::empty();
    /// assert!(empty.is_empty());
    ///
    /// let with_data = Kospi200Index::new(20250101, vec!["005930".to_string()]);
    /// assert!(!with_data.is_empty());
    /// ```
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.constituents.is_empty()
    }

    /// Returns an iterator over the constituent stock codes.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::Kospi200Index;
    ///
    /// let index = Kospi200Index::new(20250101, vec!["005930".to_string(), "000660".to_string()]);
    /// let codes: Vec<&String> = index.constituents().collect();
    /// assert_eq!(codes.len(), 2);
    /// ```
    pub fn constituents(&self) -> impl Iterator<Item = &String> {
        self.constituents.iter()
    }

    /// Determines the instrument category for a stock based on KOSPI200 membership.
    ///
    /// This is a convenience method that returns `Kospi200` if the stock is a constituent,
    /// or `KospiOther` if it's not. For KOSDAQ stocks, use `InstrumentCategory::Kosdaq` directly.
    ///
    /// # Arguments
    ///
    /// * `symbol` - The stock code to categorize
    ///
    /// # Returns
    ///
    /// * `InstrumentCategory::Kospi200` - If the stock is a KOSPI200 constituent
    /// * `InstrumentCategory::KospiOther` - If the stock is not in the KOSPI200 index
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::{Kospi200Index, InstrumentCategory};
    ///
    /// let constituents = vec!["005930".to_string()];
    /// let index = Kospi200Index::new(20250101, constituents);
    ///
    /// assert_eq!(index.get_category("005930"), InstrumentCategory::Kospi200);
    /// assert_eq!(index.get_category("035720"), InstrumentCategory::KospiOther);
    /// ```
    #[inline]
    pub fn get_category(&self, symbol: &str) -> InstrumentCategory {
        if self.is_constituent(symbol) {
            InstrumentCategory::Kospi200
        } else {
            InstrumentCategory::KospiOther
        }
    }
}

/// Result of a Volatility Interruption check.
///
/// When a price movement triggers VI, this enum indicates whether it was
/// a dynamic VI (based on session reference price) or static VI (based on
/// previous day's close).
///
/// # Examples
///
/// ```
/// use krx_market::vi::ViTrigger;
///
/// // Dynamic VI triggered with 3.5% move (threshold was 3%)
/// let trigger = ViTrigger::Dynamic {
///     threshold_pct: 0.03,
///     actual_pct: 0.035,
/// };
///
/// assert!(trigger.is_dynamic());
/// assert!(!trigger.is_static());
/// assert_eq!(trigger.threshold_pct(), 0.03);
/// assert_eq!(trigger.actual_pct(), 0.035);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViTrigger {
    /// Dynamic VI triggered.
    ///
    /// Dynamic VI is based on price movement from the session reference price
    /// (typically the opening price or the price at the start of continuous trading).
    /// Thresholds vary by instrument category and trading phase.
    Dynamic {
        /// The threshold percentage that was exceeded (e.g., 0.03 for 3%)
        threshold_pct: f64,
        /// The actual percentage move that triggered VI
        actual_pct: f64,
    },

    /// Static VI triggered.
    ///
    /// Static VI is based on price movement from the previous day's closing price.
    /// The threshold is always 10% for all instrument categories.
    Static {
        /// The threshold percentage that was exceeded (always 0.10 for 10%)
        threshold_pct: f64,
        /// The actual percentage move that triggered VI
        actual_pct: f64,
    },
}

impl ViTrigger {
    /// Returns true if this is a Dynamic VI trigger.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViTrigger;
    ///
    /// let dynamic = ViTrigger::Dynamic { threshold_pct: 0.03, actual_pct: 0.035 };
    /// let static_vi = ViTrigger::Static { threshold_pct: 0.10, actual_pct: 0.105 };
    ///
    /// assert!(dynamic.is_dynamic());
    /// assert!(!static_vi.is_dynamic());
    /// ```
    #[inline]
    pub fn is_dynamic(&self) -> bool {
        matches!(self, ViTrigger::Dynamic { .. })
    }

    /// Returns true if this is a Static VI trigger.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViTrigger;
    ///
    /// let static_vi = ViTrigger::Static { threshold_pct: 0.10, actual_pct: 0.105 };
    /// let dynamic = ViTrigger::Dynamic { threshold_pct: 0.06, actual_pct: 0.065 };
    ///
    /// assert!(static_vi.is_static());
    /// assert!(!dynamic.is_static());
    /// ```
    #[inline]
    pub fn is_static(&self) -> bool {
        matches!(self, ViTrigger::Static { .. })
    }

    /// Returns the threshold percentage that was exceeded.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViTrigger;
    ///
    /// let trigger = ViTrigger::Dynamic { threshold_pct: 0.03, actual_pct: 0.035 };
    /// assert_eq!(trigger.threshold_pct(), 0.03);
    /// ```
    #[inline]
    pub fn threshold_pct(&self) -> f64 {
        match self {
            ViTrigger::Dynamic { threshold_pct, .. } => *threshold_pct,
            ViTrigger::Static { threshold_pct, .. } => *threshold_pct,
        }
    }

    /// Returns the actual percentage move that triggered VI.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViTrigger;
    ///
    /// let trigger = ViTrigger::Static { threshold_pct: 0.10, actual_pct: 0.105 };
    /// assert_eq!(trigger.actual_pct(), 0.105);
    /// ```
    #[inline]
    pub fn actual_pct(&self) -> f64 {
        match self {
            ViTrigger::Dynamic { actual_pct, .. } => *actual_pct,
            ViTrigger::Static { actual_pct, .. } => *actual_pct,
        }
    }

    /// Returns the Korean name of this VI trigger type.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViTrigger;
    ///
    /// let dynamic = ViTrigger::Dynamic { threshold_pct: 0.03, actual_pct: 0.035 };
    /// let static_vi = ViTrigger::Static { threshold_pct: 0.10, actual_pct: 0.105 };
    ///
    /// assert_eq!(dynamic.korean_name(), "동적VI");
    /// assert_eq!(static_vi.korean_name(), "정적VI");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            ViTrigger::Dynamic { .. } => "동적VI",
            ViTrigger::Static { .. } => "정적VI",
        }
    }
}

impl std::fmt::Display for ViTrigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViTrigger::Dynamic {
                threshold_pct,
                actual_pct,
            } => write!(
                f,
                "Dynamic VI (threshold: {:.2}%, actual: {:.2}%)",
                threshold_pct * 100.0,
                actual_pct * 100.0
            ),
            ViTrigger::Static {
                threshold_pct,
                actual_pct,
            } => write!(
                f,
                "Static VI (threshold: {:.2}%, actual: {:.2}%)",
                threshold_pct * 100.0,
                actual_pct * 100.0
            ),
        }
    }
}

/// Checks if the current price movement triggers a Volatility Interruption.
///
/// This function checks both static VI (from previous close) and dynamic VI
/// (from session reference) and returns the appropriate trigger type if
/// thresholds are exceeded.
///
/// # Arguments
///
/// * `current_price` - The current trading price in KRW
/// * `prev_close` - Previous day's closing price (for static VI check)
/// * `session_reference` - Session reference price (for dynamic VI check), typically
///   the opening price or the price at the start of the current trading segment
/// * `category` - The instrument category (Kospi200, KospiOther, Kosdaq)
/// * `phase` - The current trading phase (Continuous, ClosingAuction, etc.)
/// * `rules` - The VI rules containing thresholds for each category
///
/// # Returns
///
/// * `Some(ViTrigger::Static{..})` - If static VI threshold is exceeded (10% from prev close)
/// * `Some(ViTrigger::Dynamic{..})` - If dynamic VI threshold is exceeded (from session reference)
/// * `None` - If no VI threshold is exceeded, or if VI is not applicable for this phase
///
/// # VI Priority
///
/// Static VI is checked first. If static VI is triggered, dynamic VI is NOT checked.
/// This is because static VI represents a more severe price movement.
///
/// # Examples
///
/// ```
/// use krx_market::vi::{check_vi_trigger, InstrumentCategory, VolatilityInterruptionRule, ViTrigger};
/// use krx_market::calendar::TradingPhase;
///
/// let rules = VolatilityInterruptionRule::default();
///
/// // KOSPI200 stock with 3.1% move in regular session → Dynamic VI
/// let trigger = check_vi_trigger(
///     103100, // current price
///     100000, // prev close
///     100000, // session reference
///     InstrumentCategory::Kospi200,
///     TradingPhase::Continuous,
///     &rules,
/// );
/// assert!(trigger.is_some());
/// assert!(trigger.unwrap().is_dynamic());
///
/// // Move within threshold → None
/// let trigger = check_vi_trigger(
///     102000, // 2% move (below 3% threshold)
///     100000,
///     100000,
///     InstrumentCategory::Kospi200,
///     TradingPhase::Continuous,
///     &rules,
/// );
/// assert!(trigger.is_none());
/// ```
#[inline]
pub fn check_vi_trigger(
    current_price: i64,
    prev_close: i64,
    session_reference: i64,
    category: InstrumentCategory,
    phase: TradingPhase,
    rules: &VolatilityInterruptionRule,
) -> Option<ViTrigger> {
    // VI is only applicable during Continuous and ClosingAuction phases
    // get_threshold returns None for non-VI phases
    let dynamic_threshold = rules.get_threshold(category, phase)?;

    // Get static threshold (always 10%)
    let static_threshold = rules.static_threshold(category)?;

    // Calculate percentage moves
    // Use absolute value to detect both up and down movements
    let static_pct = if prev_close > 0 {
        ((current_price - prev_close) as f64 / prev_close as f64).abs()
    } else {
        0.0
    };

    let dynamic_pct = if session_reference > 0 {
        ((current_price - session_reference) as f64 / session_reference as f64).abs()
    } else {
        0.0
    };

    // Check static VI first (more severe)
    // Use > (strictly greater) because threshold is the maximum allowed move
    if static_pct > static_threshold {
        return Some(ViTrigger::Static {
            threshold_pct: static_threshold,
            actual_pct: static_pct,
        });
    }

    // Check dynamic VI
    if dynamic_pct > dynamic_threshold {
        return Some(ViTrigger::Dynamic {
            threshold_pct: dynamic_threshold,
            actual_pct: dynamic_pct,
        });
    }

    // No VI triggered
    None
}

/// Instrument classification for VI threshold lookup.
///
/// KOSPI200 constituents have tighter VI thresholds (3%/2%) compared to
/// other stocks (6%/4%) because they are more liquid and heavily traded.
///
/// # Examples
///
/// ```
/// use krx_market::vi::InstrumentCategory;
///
/// let category = InstrumentCategory::Kospi200;
/// assert_eq!(category.korean_name(), "코스피200");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstrumentCategory {
    /// KOSPI 200 index constituents.
    ///
    /// These are the 200 largest and most liquid stocks on the KOSPI market.
    /// They have tighter VI thresholds (3% regular, 2% closing auction, 10% static).
    Kospi200,

    /// Other KOSPI stocks (non-KOSPI200).
    ///
    /// Standard VI thresholds apply (6% regular, 4% closing auction, 10% static).
    KospiOther,

    /// KOSDAQ stocks.
    ///
    /// Standard VI thresholds apply (6% regular, 4% closing auction, 10% static).
    Kosdaq,
}

impl InstrumentCategory {
    /// Returns the Korean name of this instrument category.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::InstrumentCategory;
    ///
    /// assert_eq!(InstrumentCategory::Kospi200.korean_name(), "코스피200");
    /// assert_eq!(InstrumentCategory::KospiOther.korean_name(), "코스피(기타)");
    /// assert_eq!(InstrumentCategory::Kosdaq.korean_name(), "코스닥");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            InstrumentCategory::Kospi200 => "코스피200",
            InstrumentCategory::KospiOther => "코스피(기타)",
            InstrumentCategory::Kosdaq => "코스닥",
        }
    }

    /// Returns whether this category uses tighter VI thresholds.
    ///
    /// Only KOSPI200 constituents have tighter thresholds (3%/2% vs 6%/4%).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::InstrumentCategory;
    ///
    /// assert!(InstrumentCategory::Kospi200.has_tight_thresholds());
    /// assert!(!InstrumentCategory::KospiOther.has_tight_thresholds());
    /// assert!(!InstrumentCategory::Kosdaq.has_tight_thresholds());
    /// ```
    #[inline]
    pub fn has_tight_thresholds(&self) -> bool {
        matches!(self, InstrumentCategory::Kospi200)
    }

    /// Returns all possible instrument categories.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::InstrumentCategory;
    ///
    /// let categories = InstrumentCategory::all();
    /// assert_eq!(categories.len(), 3);
    /// ```
    #[inline]
    pub fn all() -> [InstrumentCategory; 3] {
        [
            InstrumentCategory::Kospi200,
            InstrumentCategory::KospiOther,
            InstrumentCategory::Kosdaq,
        ]
    }
}

impl std::fmt::Display for InstrumentCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.korean_name())
    }
}

/// VI thresholds for a specific instrument category.
///
/// Contains three threshold types:
/// - **Dynamic Regular**: Applied during continuous trading (09:00-15:20)
/// - **Dynamic Closing**: Applied during closing auction (15:20-15:30), tighter than regular
/// - **Static**: Applied relative to previous close price (constant 10% for all categories)
///
/// # Examples
///
/// ```
/// use krx_market::vi::ViThresholds;
///
/// // KOSPI200 thresholds
/// let thresholds = ViThresholds::new(0.03, 0.02, 0.10);
/// assert_eq!(thresholds.dynamic_regular(), 0.03);
/// assert_eq!(thresholds.dynamic_closing(), 0.02);
/// assert_eq!(thresholds.static_threshold(), 0.10);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViThresholds {
    /// Dynamic VI threshold during continuous trading (regular session).
    ///
    /// KOSPI200: 3%, Others: 6%
    dynamic_regular: f64,

    /// Dynamic VI threshold during closing auction (tighter than regular).
    ///
    /// KOSPI200: 2%, Others: 4%
    dynamic_closing: f64,

    /// Static VI threshold from previous close price.
    ///
    /// Always 10% for all instrument categories.
    static_threshold: f64,
}

impl ViThresholds {
    /// Creates new VI thresholds with the specified values.
    ///
    /// # Arguments
    ///
    /// * `dynamic_regular` - Threshold during continuous trading (e.g., 0.03 for 3%)
    /// * `dynamic_closing` - Threshold during closing auction (e.g., 0.02 for 2%)
    /// * `static_threshold` - Threshold from previous close (e.g., 0.10 for 10%)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::new(0.06, 0.04, 0.10);
    /// assert_eq!(thresholds.dynamic_regular(), 0.06);
    /// ```
    #[inline]
    pub const fn new(dynamic_regular: f64, dynamic_closing: f64, static_threshold: f64) -> Self {
        Self {
            dynamic_regular,
            dynamic_closing,
            static_threshold,
        }
    }

    /// Returns the dynamic VI threshold during continuous trading.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::kospi200();
    /// assert_eq!(thresholds.dynamic_regular(), 0.03);
    /// ```
    #[inline]
    pub const fn dynamic_regular(&self) -> f64 {
        self.dynamic_regular
    }

    /// Returns the dynamic VI threshold during closing auction.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::kospi200();
    /// assert_eq!(thresholds.dynamic_closing(), 0.02);
    /// ```
    #[inline]
    pub const fn dynamic_closing(&self) -> f64 {
        self.dynamic_closing
    }

    /// Returns the static VI threshold from previous close.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::kospi200();
    /// assert_eq!(thresholds.static_threshold(), 0.10);
    /// ```
    #[inline]
    pub const fn static_threshold(&self) -> f64 {
        self.static_threshold
    }

    /// Creates KOSPI200 thresholds (3% regular, 2% closing, 10% static).
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::kospi200();
    /// assert_eq!(thresholds.dynamic_regular(), 0.03);
    /// assert_eq!(thresholds.dynamic_closing(), 0.02);
    /// assert_eq!(thresholds.static_threshold(), 0.10);
    /// ```
    #[inline]
    pub const fn kospi200() -> Self {
        Self::new(0.03, 0.02, 0.10)
    }

    /// Creates standard thresholds for non-KOSPI200 stocks (6% regular, 4% closing, 10% static).
    ///
    /// Used by both KospiOther and Kosdaq categories.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    ///
    /// let thresholds = ViThresholds::standard();
    /// assert_eq!(thresholds.dynamic_regular(), 0.06);
    /// assert_eq!(thresholds.dynamic_closing(), 0.04);
    /// assert_eq!(thresholds.static_threshold(), 0.10);
    /// ```
    #[inline]
    pub const fn standard() -> Self {
        Self::new(0.06, 0.04, 0.10)
    }

    /// Returns the appropriate threshold for a given trading phase.
    ///
    /// - Continuous: returns dynamic_regular threshold
    /// - ClosingAuction: returns dynamic_closing threshold
    /// - Other phases: returns None (VI not applicable)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::ViThresholds;
    /// use krx_market::calendar::TradingPhase;
    ///
    /// let thresholds = ViThresholds::kospi200();
    ///
    /// assert_eq!(thresholds.threshold_for_phase(TradingPhase::Continuous), Some(0.03));
    /// assert_eq!(thresholds.threshold_for_phase(TradingPhase::ClosingAuction), Some(0.02));
    /// assert_eq!(thresholds.threshold_for_phase(TradingPhase::OpeningAuction), None);
    /// ```
    #[inline]
    pub fn threshold_for_phase(&self, phase: TradingPhase) -> Option<f64> {
        match phase {
            TradingPhase::Continuous => Some(self.dynamic_regular),
            TradingPhase::ClosingAuction => Some(self.dynamic_closing),
            // VI is not applicable during opening auction, pre-market, or after-hours
            TradingPhase::PreMarket | TradingPhase::OpeningAuction | TradingPhase::AfterHours => {
                None
            }
        }
    }
}

impl Default for ViThresholds {
    /// Returns standard thresholds (6%/4%/10%) as the default.
    fn default() -> Self {
        Self::standard()
    }
}

/// Volatility Interruption (VI) rules with instrument-type awareness.
///
/// This struct contains the complete VI rule configuration including:
/// - Per-category thresholds (KOSPI200 vs others)
/// - Cooling period duration (120 seconds)
/// - Maximum triggers per day (5)
///
/// # Examples
///
/// ```
/// use krx_market::vi::{VolatilityInterruptionRule, InstrumentCategory};
/// use krx_market::calendar::TradingPhase;
///
/// let rules = VolatilityInterruptionRule::default();
///
/// // KOSPI200 has tighter thresholds
/// assert_eq!(rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::Continuous), Some(0.03));
///
/// // Other stocks have standard thresholds
/// assert_eq!(rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::Continuous), Some(0.06));
/// assert_eq!(rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::Continuous), Some(0.06));
///
/// // Cooling period is 120 seconds
/// assert_eq!(rules.cooling_period_seconds(), 120);
///
/// // Max 5 triggers per day
/// assert_eq!(rules.max_triggers_per_day(), 5);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct VolatilityInterruptionRule {
    /// VI thresholds per instrument category.
    thresholds: HashMap<InstrumentCategory, ViThresholds>,

    /// Cooling period in seconds (typically 120 seconds / 2 minutes).
    cooling_period_seconds: u16,

    /// Maximum number of VI triggers per stock per day (typically 5).
    max_triggers_per_day: u8,
}

impl VolatilityInterruptionRule {
    /// Creates a new VI rule with custom settings.
    ///
    /// # Arguments
    ///
    /// * `thresholds` - Map of category to VI thresholds
    /// * `cooling_period_seconds` - How long trading halts after VI trigger
    /// * `max_triggers_per_day` - Maximum VI triggers per stock per day
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::HashMap;
    /// use krx_market::vi::{VolatilityInterruptionRule, InstrumentCategory, ViThresholds};
    ///
    /// let mut thresholds = HashMap::new();
    /// thresholds.insert(InstrumentCategory::Kospi200, ViThresholds::kospi200());
    ///
    /// let rules = VolatilityInterruptionRule::new(thresholds, 120, 5);
    /// assert_eq!(rules.cooling_period_seconds(), 120);
    /// ```
    pub fn new(
        thresholds: HashMap<InstrumentCategory, ViThresholds>,
        cooling_period_seconds: u16,
        max_triggers_per_day: u8,
    ) -> Self {
        Self {
            thresholds,
            cooling_period_seconds,
            max_triggers_per_day,
        }
    }

    /// Returns the VI threshold for a given instrument category and trading phase.
    ///
    /// # Arguments
    ///
    /// * `category` - The instrument category (Kospi200, KospiOther, Kosdaq)
    /// * `phase` - The current trading phase
    ///
    /// # Returns
    ///
    /// * `Some(threshold)` - The applicable VI threshold (e.g., 0.03 for 3%)
    /// * `None` - If VI is not applicable for this category/phase combination
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::{VolatilityInterruptionRule, InstrumentCategory};
    /// use krx_market::calendar::TradingPhase;
    ///
    /// let rules = VolatilityInterruptionRule::default();
    ///
    /// // KOSPI200 during continuous trading: 3%
    /// assert_eq!(rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::Continuous), Some(0.03));
    ///
    /// // KOSPI200 during closing auction: 2%
    /// assert_eq!(rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::ClosingAuction), Some(0.02));
    ///
    /// // KOSDAQ during continuous trading: 6%
    /// assert_eq!(rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::Continuous), Some(0.06));
    ///
    /// // No VI during pre-market
    /// assert_eq!(rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::PreMarket), None);
    /// ```
    #[inline]
    pub fn get_threshold(&self, category: InstrumentCategory, phase: TradingPhase) -> Option<f64> {
        self.thresholds
            .get(&category)
            .and_then(|t| t.threshold_for_phase(phase))
    }

    /// Returns the VI thresholds for a given instrument category.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::{VolatilityInterruptionRule, InstrumentCategory, ViThresholds};
    ///
    /// let rules = VolatilityInterruptionRule::default();
    /// let thresholds = rules.thresholds_for(InstrumentCategory::Kospi200);
    ///
    /// assert!(thresholds.is_some());
    /// assert_eq!(thresholds.unwrap().dynamic_regular(), 0.03);
    /// ```
    #[inline]
    pub fn thresholds_for(&self, category: InstrumentCategory) -> Option<&ViThresholds> {
        self.thresholds.get(&category)
    }

    /// Returns the cooling period in seconds.
    ///
    /// After VI is triggered, trading is halted for this duration to allow
    /// price discovery through a single-price auction.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::VolatilityInterruptionRule;
    ///
    /// let rules = VolatilityInterruptionRule::default();
    /// assert_eq!(rules.cooling_period_seconds(), 120); // 2 minutes
    /// ```
    #[inline]
    pub const fn cooling_period_seconds(&self) -> u16 {
        self.cooling_period_seconds
    }

    /// Returns the maximum number of VI triggers per stock per day.
    ///
    /// After this limit is reached, trading continues without VI protection.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::VolatilityInterruptionRule;
    ///
    /// let rules = VolatilityInterruptionRule::default();
    /// assert_eq!(rules.max_triggers_per_day(), 5);
    /// ```
    #[inline]
    pub const fn max_triggers_per_day(&self) -> u8 {
        self.max_triggers_per_day
    }

    /// Returns the static VI threshold (always 10% for all categories).
    ///
    /// Static VI is triggered when price moves more than 10% from
    /// the previous day's closing price.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::{VolatilityInterruptionRule, InstrumentCategory};
    ///
    /// let rules = VolatilityInterruptionRule::default();
    ///
    /// // Static threshold is always 10% regardless of category
    /// assert_eq!(rules.static_threshold(InstrumentCategory::Kospi200), Some(0.10));
    /// assert_eq!(rules.static_threshold(InstrumentCategory::KospiOther), Some(0.10));
    /// assert_eq!(rules.static_threshold(InstrumentCategory::Kosdaq), Some(0.10));
    /// ```
    #[inline]
    pub fn static_threshold(&self, category: InstrumentCategory) -> Option<f64> {
        self.thresholds.get(&category).map(|t| t.static_threshold())
    }

    /// Returns a reference to the thresholds map.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::VolatilityInterruptionRule;
    ///
    /// let rules = VolatilityInterruptionRule::default();
    /// assert_eq!(rules.thresholds().len(), 3);
    /// ```
    #[inline]
    pub fn thresholds(&self) -> &HashMap<InstrumentCategory, ViThresholds> {
        &self.thresholds
    }
}

impl Default for VolatilityInterruptionRule {
    /// Creates the default KRX VI rules.
    ///
    /// Thresholds:
    /// - KOSPI200: dynamic_regular=3%, dynamic_closing=2%, static=10%
    /// - KospiOther: dynamic_regular=6%, dynamic_closing=4%, static=10%
    /// - Kosdaq: dynamic_regular=6%, dynamic_closing=4%, static=10%
    ///
    /// Settings:
    /// - Cooling period: 120 seconds (2 minutes)
    /// - Max triggers per day: 5
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::vi::VolatilityInterruptionRule;
    ///
    /// let rules = VolatilityInterruptionRule::default();
    /// assert_eq!(rules.cooling_period_seconds(), 120);
    /// assert_eq!(rules.max_triggers_per_day(), 5);
    /// ```
    fn default() -> Self {
        let mut thresholds = HashMap::new();
        thresholds.insert(InstrumentCategory::Kospi200, ViThresholds::kospi200());
        thresholds.insert(InstrumentCategory::KospiOther, ViThresholds::standard());
        thresholds.insert(InstrumentCategory::Kosdaq, ViThresholds::standard());

        Self {
            thresholds,
            cooling_period_seconds: 120, // 2 minutes
            max_triggers_per_day: 5,
        }
    }
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;

    // ==================== InstrumentCategory Tests ====================

    #[test]
    fn test_instrument_category_derive_traits() {
        // Test Clone
        let category = InstrumentCategory::Kospi200;
        let cloned = category;
        assert_eq!(category, cloned);

        // Test Copy
        let copied = category;
        assert_eq!(category, copied);

        // Test Debug
        assert_eq!(format!("{:?}", InstrumentCategory::Kospi200), "Kospi200");
        assert_eq!(
            format!("{:?}", InstrumentCategory::KospiOther),
            "KospiOther"
        );
        assert_eq!(format!("{:?}", InstrumentCategory::Kosdaq), "Kosdaq");

        // Test PartialEq and Eq
        assert_eq!(InstrumentCategory::Kospi200, InstrumentCategory::Kospi200);
        assert_ne!(InstrumentCategory::Kospi200, InstrumentCategory::Kosdaq);

        // Test Hash
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(InstrumentCategory::Kospi200);
        set.insert(InstrumentCategory::KospiOther);
        set.insert(InstrumentCategory::Kospi200); // duplicate
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_instrument_category_serialization() {
        let category = InstrumentCategory::Kospi200;
        let json = serde_json::to_string(&category).unwrap();
        assert_eq!(json, "\"kospi200\"");

        let deserialized: InstrumentCategory = serde_json::from_str("\"kosdaq\"").unwrap();
        assert_eq!(deserialized, InstrumentCategory::Kosdaq);

        let deserialized: InstrumentCategory = serde_json::from_str("\"kospi_other\"").unwrap();
        assert_eq!(deserialized, InstrumentCategory::KospiOther);
    }

    #[test]
    fn test_instrument_category_korean_name() {
        assert_eq!(InstrumentCategory::Kospi200.korean_name(), "코스피200");
        assert_eq!(InstrumentCategory::KospiOther.korean_name(), "코스피(기타)");
        assert_eq!(InstrumentCategory::Kosdaq.korean_name(), "코스닥");
    }

    #[test]
    fn test_instrument_category_has_tight_thresholds() {
        assert!(InstrumentCategory::Kospi200.has_tight_thresholds());
        assert!(!InstrumentCategory::KospiOther.has_tight_thresholds());
        assert!(!InstrumentCategory::Kosdaq.has_tight_thresholds());
    }

    #[test]
    fn test_instrument_category_all() {
        let all = InstrumentCategory::all();
        assert_eq!(all.len(), 3);
        assert!(all.contains(&InstrumentCategory::Kospi200));
        assert!(all.contains(&InstrumentCategory::KospiOther));
        assert!(all.contains(&InstrumentCategory::Kosdaq));
    }

    #[test]
    fn test_instrument_category_display() {
        assert_eq!(format!("{}", InstrumentCategory::Kospi200), "코스피200");
        assert_eq!(format!("{}", InstrumentCategory::Kosdaq), "코스닥");
    }

    // ==================== ViThresholds Tests ====================

    #[test]
    fn test_vi_thresholds_new() {
        let thresholds = ViThresholds::new(0.03, 0.02, 0.10);
        assert_eq!(thresholds.dynamic_regular(), 0.03);
        assert_eq!(thresholds.dynamic_closing(), 0.02);
        assert_eq!(thresholds.static_threshold(), 0.10);
    }

    #[test]
    fn test_vi_thresholds_kospi200() {
        let thresholds = ViThresholds::kospi200();
        assert_eq!(thresholds.dynamic_regular(), 0.03);
        assert_eq!(thresholds.dynamic_closing(), 0.02);
        assert_eq!(thresholds.static_threshold(), 0.10);
    }

    #[test]
    fn test_vi_thresholds_standard() {
        let thresholds = ViThresholds::standard();
        assert_eq!(thresholds.dynamic_regular(), 0.06);
        assert_eq!(thresholds.dynamic_closing(), 0.04);
        assert_eq!(thresholds.static_threshold(), 0.10);
    }

    #[test]
    fn test_vi_thresholds_default() {
        let thresholds = ViThresholds::default();
        // Default should be standard thresholds
        assert_eq!(thresholds.dynamic_regular(), 0.06);
        assert_eq!(thresholds.dynamic_closing(), 0.04);
        assert_eq!(thresholds.static_threshold(), 0.10);
    }

    #[test]
    fn test_vi_thresholds_for_phase() {
        let thresholds = ViThresholds::kospi200();

        // Continuous trading: use dynamic_regular
        assert_eq!(
            thresholds.threshold_for_phase(TradingPhase::Continuous),
            Some(0.03)
        );

        // Closing auction: use dynamic_closing
        assert_eq!(
            thresholds.threshold_for_phase(TradingPhase::ClosingAuction),
            Some(0.02)
        );

        // Opening auction: VI not applicable
        assert_eq!(
            thresholds.threshold_for_phase(TradingPhase::OpeningAuction),
            None
        );

        // Pre-market: VI not applicable
        assert_eq!(
            thresholds.threshold_for_phase(TradingPhase::PreMarket),
            None
        );

        // After-hours: VI not applicable
        assert_eq!(
            thresholds.threshold_for_phase(TradingPhase::AfterHours),
            None
        );
    }

    #[test]
    fn test_vi_thresholds_serialization() {
        let thresholds = ViThresholds::kospi200();
        let json = serde_json::to_string(&thresholds).unwrap();

        // Verify JSON contains expected fields
        assert!(json.contains("\"dynamic_regular\":0.03"));
        assert!(json.contains("\"dynamic_closing\":0.02"));
        assert!(json.contains("\"static_threshold\":0.1"));

        // Test deserialization
        let deserialized: ViThresholds = serde_json::from_str(&json).unwrap();
        assert_eq!(thresholds, deserialized);
    }

    // ==================== VolatilityInterruptionRule Tests ====================

    #[test]
    fn test_vi_rule_default() {
        let rules = VolatilityInterruptionRule::default();

        // Verify cooling period
        assert_eq!(rules.cooling_period_seconds(), 120);

        // Verify max triggers
        assert_eq!(rules.max_triggers_per_day(), 5);

        // Verify all categories have thresholds
        assert_eq!(rules.thresholds().len(), 3);
    }

    #[test]
    fn test_vi_rule_kospi200_thresholds() {
        let rules = VolatilityInterruptionRule::default();

        // KOSPI200 during continuous: 3%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::Continuous),
            Some(0.03)
        );

        // KOSPI200 during closing auction: 2%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::ClosingAuction),
            Some(0.02)
        );

        // KOSPI200 static: 10%
        assert_eq!(
            rules.static_threshold(InstrumentCategory::Kospi200),
            Some(0.10)
        );
    }

    #[test]
    fn test_vi_rule_kospi_other_thresholds() {
        let rules = VolatilityInterruptionRule::default();

        // KospiOther during continuous: 6%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::Continuous),
            Some(0.06)
        );

        // KospiOther during closing auction: 4%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::ClosingAuction),
            Some(0.04)
        );

        // KospiOther static: 10%
        assert_eq!(
            rules.static_threshold(InstrumentCategory::KospiOther),
            Some(0.10)
        );
    }

    #[test]
    fn test_vi_rule_kosdaq_thresholds() {
        let rules = VolatilityInterruptionRule::default();

        // Kosdaq during continuous: 6%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::Continuous),
            Some(0.06)
        );

        // Kosdaq during closing auction: 4%
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::ClosingAuction),
            Some(0.04)
        );

        // Kosdaq static: 10%
        assert_eq!(
            rules.static_threshold(InstrumentCategory::Kosdaq),
            Some(0.10)
        );
    }

    #[test]
    fn test_vi_rule_no_threshold_during_opening_auction() {
        let rules = VolatilityInterruptionRule::default();

        // VI is NOT applicable during opening auction for any category
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::OpeningAuction),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::OpeningAuction),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::OpeningAuction),
            None
        );
    }

    #[test]
    fn test_vi_rule_no_threshold_during_pre_market() {
        let rules = VolatilityInterruptionRule::default();

        // VI is NOT applicable during pre-market for any category
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::PreMarket),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::PreMarket),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::PreMarket),
            None
        );
    }

    #[test]
    fn test_vi_rule_no_threshold_during_after_hours() {
        let rules = VolatilityInterruptionRule::default();

        // VI is NOT applicable during after-hours for any category
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::AfterHours),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::KospiOther, TradingPhase::AfterHours),
            None
        );
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::AfterHours),
            None
        );
    }

    #[test]
    fn test_vi_rule_thresholds_for() {
        let rules = VolatilityInterruptionRule::default();

        let kospi200_thresholds = rules.thresholds_for(InstrumentCategory::Kospi200).unwrap();
        assert_eq!(kospi200_thresholds.dynamic_regular(), 0.03);

        let kosdaq_thresholds = rules.thresholds_for(InstrumentCategory::Kosdaq).unwrap();
        assert_eq!(kosdaq_thresholds.dynamic_regular(), 0.06);
    }

    #[test]
    fn test_vi_rule_custom() {
        let mut thresholds = HashMap::new();
        thresholds.insert(
            InstrumentCategory::Kospi200,
            ViThresholds::new(0.05, 0.03, 0.15),
        );

        let rules = VolatilityInterruptionRule::new(thresholds, 180, 3);

        assert_eq!(rules.cooling_period_seconds(), 180);
        assert_eq!(rules.max_triggers_per_day(), 3);
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kospi200, TradingPhase::Continuous),
            Some(0.05)
        );

        // Category not in custom rules returns None
        assert_eq!(
            rules.get_threshold(InstrumentCategory::Kosdaq, TradingPhase::Continuous),
            None
        );
    }

    #[test]
    fn test_vi_rule_clone_and_eq() {
        let rules1 = VolatilityInterruptionRule::default();
        let rules2 = rules1.clone();

        assert_eq!(rules1, rules2);
    }

    // ==================== All Threshold Combinations ====================

    #[test]
    fn test_all_threshold_combinations() {
        let rules = VolatilityInterruptionRule::default();

        // Define expected thresholds: (category, phase, expected_threshold)
        let test_cases = [
            // KOSPI200
            (
                InstrumentCategory::Kospi200,
                TradingPhase::Continuous,
                Some(0.03),
            ),
            (
                InstrumentCategory::Kospi200,
                TradingPhase::ClosingAuction,
                Some(0.02),
            ),
            (
                InstrumentCategory::Kospi200,
                TradingPhase::OpeningAuction,
                None,
            ),
            (InstrumentCategory::Kospi200, TradingPhase::PreMarket, None),
            (InstrumentCategory::Kospi200, TradingPhase::AfterHours, None),
            // KospiOther
            (
                InstrumentCategory::KospiOther,
                TradingPhase::Continuous,
                Some(0.06),
            ),
            (
                InstrumentCategory::KospiOther,
                TradingPhase::ClosingAuction,
                Some(0.04),
            ),
            (
                InstrumentCategory::KospiOther,
                TradingPhase::OpeningAuction,
                None,
            ),
            (
                InstrumentCategory::KospiOther,
                TradingPhase::PreMarket,
                None,
            ),
            (
                InstrumentCategory::KospiOther,
                TradingPhase::AfterHours,
                None,
            ),
            // Kosdaq
            (
                InstrumentCategory::Kosdaq,
                TradingPhase::Continuous,
                Some(0.06),
            ),
            (
                InstrumentCategory::Kosdaq,
                TradingPhase::ClosingAuction,
                Some(0.04),
            ),
            (
                InstrumentCategory::Kosdaq,
                TradingPhase::OpeningAuction,
                None,
            ),
            (InstrumentCategory::Kosdaq, TradingPhase::PreMarket, None),
            (InstrumentCategory::Kosdaq, TradingPhase::AfterHours, None),
        ];

        for (category, phase, expected) in test_cases {
            let actual = rules.get_threshold(category, phase);
            assert_eq!(
                actual, expected,
                "Failed for {:?} during {:?}: expected {:?}, got {:?}",
                category, phase, expected, actual
            );
        }
    }

    #[test]
    fn test_all_static_thresholds() {
        let rules = VolatilityInterruptionRule::default();

        // Static threshold is always 10% for all categories
        for category in InstrumentCategory::all() {
            assert_eq!(
                rules.static_threshold(category),
                Some(0.10),
                "Static threshold for {:?} should be 10%",
                category
            );
        }
    }

    // ==================== ViTrigger Tests ====================

    #[test]
    fn test_vi_trigger_dynamic() {
        let trigger = ViTrigger::Dynamic {
            threshold_pct: 0.03,
            actual_pct: 0.035,
        };

        assert!(trigger.is_dynamic());
        assert!(!trigger.is_static());
        assert_eq!(trigger.threshold_pct(), 0.03);
        assert_eq!(trigger.actual_pct(), 0.035);
        assert_eq!(trigger.korean_name(), "동적VI");
    }

    #[test]
    fn test_vi_trigger_static() {
        let trigger = ViTrigger::Static {
            threshold_pct: 0.10,
            actual_pct: 0.105,
        };

        assert!(!trigger.is_dynamic());
        assert!(trigger.is_static());
        assert_eq!(trigger.threshold_pct(), 0.10);
        assert_eq!(trigger.actual_pct(), 0.105);
        assert_eq!(trigger.korean_name(), "정적VI");
    }

    #[test]
    fn test_vi_trigger_display() {
        let dynamic = ViTrigger::Dynamic {
            threshold_pct: 0.03,
            actual_pct: 0.035,
        };
        let static_vi = ViTrigger::Static {
            threshold_pct: 0.10,
            actual_pct: 0.105,
        };

        assert_eq!(
            format!("{}", dynamic),
            "Dynamic VI (threshold: 3.00%, actual: 3.50%)"
        );
        assert_eq!(
            format!("{}", static_vi),
            "Static VI (threshold: 10.00%, actual: 10.50%)"
        );
    }

    #[test]
    fn test_vi_trigger_derive_traits() {
        let trigger1 = ViTrigger::Dynamic {
            threshold_pct: 0.03,
            actual_pct: 0.035,
        };
        let trigger2 = trigger1;

        assert_eq!(trigger1, trigger2);

        let trigger1_copy = trigger1;
        assert_eq!(trigger1, trigger1_copy);

        assert_eq!(
            format!("{:?}", trigger1),
            "Dynamic { threshold_pct: 0.03, actual_pct: 0.035 }"
        );
    }

    // ==================== check_vi_trigger Tests ====================

    #[test]
    fn test_check_vi_trigger_kospi200_regular_session_dynamic() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            103100,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_dynamic());
        assert_eq!(trigger.threshold_pct(), 0.03);
        assert!((trigger.actual_pct() - 0.031).abs() < 0.0001);
    }

    #[test]
    fn test_check_vi_trigger_kospi200_closing_auction_dynamic() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            102100,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::ClosingAuction,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_dynamic());
        assert_eq!(trigger.threshold_pct(), 0.02);
        assert!((trigger.actual_pct() - 0.021).abs() < 0.0001);
    }

    #[test]
    fn test_check_vi_trigger_non_kospi200_dynamic() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            106100,
            100000,
            100000,
            InstrumentCategory::KospiOther,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_dynamic());
        assert_eq!(trigger.threshold_pct(), 0.06);
        assert!((trigger.actual_pct() - 0.061).abs() < 0.0001);

        let trigger_kosdaq = check_vi_trigger(
            106100,
            100000,
            100000,
            InstrumentCategory::Kosdaq,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger_kosdaq.is_some());
        assert!(trigger_kosdaq.unwrap().is_dynamic());
    }

    #[test]
    fn test_check_vi_trigger_static_vi() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            110100,
            100000,
            109000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_static());
        assert_eq!(trigger.threshold_pct(), 0.10);
        assert!((trigger.actual_pct() - 0.101).abs() < 0.0001);
    }

    #[test]
    fn test_check_vi_trigger_within_threshold_none() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            102000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_none());

        let trigger2 = check_vi_trigger(
            105000,
            100000,
            100000,
            InstrumentCategory::KospiOther,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger2.is_none());
    }

    #[test]
    fn test_check_vi_trigger_non_vi_phase_returns_none() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            150000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::OpeningAuction,
            &rules,
        );

        assert!(trigger.is_none());

        let trigger2 = check_vi_trigger(
            150000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::PreMarket,
            &rules,
        );

        assert!(trigger2.is_none());

        let trigger3 = check_vi_trigger(
            150000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::AfterHours,
            &rules,
        );

        assert!(trigger3.is_none());
    }

    #[test]
    fn test_check_vi_trigger_downward_move() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            96900,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_dynamic());
        assert!((trigger.actual_pct() - 0.031).abs() < 0.0001);
    }

    #[test]
    fn test_check_vi_trigger_static_priority_over_dynamic() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            115000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_some());
        let trigger = trigger.unwrap();
        assert!(trigger.is_static());
        assert_eq!(trigger.threshold_pct(), 0.10);
    }

    #[test]
    fn test_check_vi_trigger_at_exact_threshold_no_trigger() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            103000,
            100000,
            100000,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_none());
    }

    #[test]
    fn test_check_vi_trigger_zero_reference_price() {
        let rules = VolatilityInterruptionRule::default();

        let trigger = check_vi_trigger(
            100000,
            0,
            0,
            InstrumentCategory::Kospi200,
            TradingPhase::Continuous,
            &rules,
        );

        assert!(trigger.is_none());
    }

    // ==================== ViError Tests ====================

    #[test]
    fn test_vi_error_data_file_not_found() {
        let err = ViError::DataFileNotFound {
            path: "kospi200.json".to_string(),
        };
        assert!(err.to_string().contains("kospi200.json"));
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn test_vi_error_parse_error() {
        let err = ViError::ParseError {
            reason: "invalid JSON".to_string(),
        };
        assert!(err.to_string().contains("invalid JSON"));
    }

    #[test]
    fn test_vi_error_invalid_date() {
        let err = ViError::InvalidDate { date: 12345 };
        assert!(err.to_string().contains("12345"));
    }

    #[test]
    fn test_vi_error_no_data_for_date() {
        let err = ViError::NoDataForDate { date: 20250101 };
        assert!(err.to_string().contains("20250101"));
    }

    #[test]
    fn test_vi_error_derive_traits() {
        let err1 = ViError::DataFileNotFound {
            path: "test.json".to_string(),
        };
        let err2 = err1.clone();
        assert_eq!(err1, err2);

        let debug_str = format!("{:?}", err1);
        assert!(debug_str.contains("DataFileNotFound"));
    }

    // ==================== Kospi200Index Tests ====================

    #[test]
    fn test_kospi200_index_empty() {
        let index = Kospi200Index::empty();
        assert_eq!(index.count(), 0);
        assert_eq!(index.effective_date(), 0);
        assert!(index.is_empty());
        assert!(!index.is_constituent("005930"));
    }

    #[test]
    fn test_kospi200_index_new() {
        let constituents = vec![
            "005930".to_string(),
            "000660".to_string(),
            "005380".to_string(),
        ];
        let index = Kospi200Index::new(20250101, constituents);

        assert_eq!(index.count(), 3);
        assert_eq!(index.effective_date(), 20250101);
        assert!(!index.is_empty());
        assert!(index.is_constituent("005930"));
        assert!(index.is_constituent("000660"));
        assert!(index.is_constituent("005380"));
        assert!(!index.is_constituent("035720"));
    }

    #[test]
    fn test_kospi200_index_from_set() {
        let mut set = HashSet::new();
        set.insert("005930".to_string());
        set.insert("000660".to_string());

        let index = Kospi200Index::from_set(20250101, set);
        assert_eq!(index.count(), 2);
        assert!(index.is_constituent("005930"));
    }

    #[test]
    fn test_kospi200_index_is_constituent_o1_lookup() {
        let mut constituents = Vec::new();
        for i in 0..200 {
            constituents.push(format!("{:06}", i));
        }
        let index = Kospi200Index::new(20250101, constituents);

        assert!(index.is_constituent("000000"));
        assert!(index.is_constituent("000199"));
        assert!(!index.is_constituent("000200"));
    }

    #[test]
    fn test_kospi200_index_constituents_iterator() {
        let constituents = vec!["005930".to_string(), "000660".to_string()];
        let index = Kospi200Index::new(20250101, constituents);

        let codes: Vec<&String> = index.constituents().collect();
        assert_eq!(codes.len(), 2);
    }

    #[test]
    fn test_kospi200_index_get_category() {
        let constituents = vec!["005930".to_string()];
        let index = Kospi200Index::new(20250101, constituents);

        assert_eq!(index.get_category("005930"), InstrumentCategory::Kospi200);
        assert_eq!(index.get_category("035720"), InstrumentCategory::KospiOther);
        assert_eq!(index.get_category("000000"), InstrumentCategory::KospiOther);
    }

    #[test]
    fn test_kospi200_index_load_from_json() {
        let json = r#"{
            "effective_date": 20250101,
            "constituents": ["005930", "000660", "005380"]
        }"#;

        let index = Kospi200Index::load_from_json(json).unwrap();
        assert_eq!(index.count(), 3);
        assert_eq!(index.effective_date(), 20250101);
        assert!(index.is_constituent("005930"));
    }

    #[test]
    fn test_kospi200_index_load_from_json_error() {
        let invalid_json = "{ invalid json }";
        let result = Kospi200Index::load_from_json(invalid_json);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), ViError::ParseError { .. }));
    }

    #[test]
    fn test_kospi200_index_load_returns_empty_when_no_file() {
        let result = Kospi200Index::load(20250101);
        assert!(result.is_ok());
        let index = result.unwrap();
        assert!(index.is_empty());
    }

    #[test]
    fn test_kospi200_index_load_invalid_date() {
        let result = Kospi200Index::load(123);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            ViError::InvalidDate { date: 123 }
        ));

        let result2 = Kospi200Index::load(99999999);
        assert!(result2.is_err());
    }

    #[test]
    fn test_kospi200_index_default() {
        let index = Kospi200Index::default();
        assert!(index.is_empty());
        assert_eq!(index.effective_date(), 0);
    }

    #[test]
    fn test_kospi200_index_clone_and_debug() {
        let index1 = Kospi200Index::new(20250101, vec!["005930".to_string()]);
        let index2 = index1.clone();

        assert_eq!(index1.count(), index2.count());
        assert_eq!(index1.effective_date(), index2.effective_date());
        assert!(index2.is_constituent("005930"));

        let debug_str = format!("{:?}", index1);
        assert!(debug_str.contains("Kospi200Index"));
    }
}
