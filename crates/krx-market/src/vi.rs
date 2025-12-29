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

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::calendar::TradingPhase;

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
            TradingPhase::PreMarket
            | TradingPhase::OpeningAuction
            | TradingPhase::AfterHours => None,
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
        self.thresholds
            .get(&category)
            .map(|t| t.static_threshold())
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
mod tests {
    use super::*;

    // ==================== InstrumentCategory Tests ====================

    #[test]
    fn test_instrument_category_derive_traits() {
        // Test Clone
        let category = InstrumentCategory::Kospi200;
        let cloned = category.clone();
        assert_eq!(category, cloned);

        // Test Copy
        let copied = category;
        assert_eq!(category, copied);

        // Test Debug
        assert_eq!(format!("{:?}", InstrumentCategory::Kospi200), "Kospi200");
        assert_eq!(format!("{:?}", InstrumentCategory::KospiOther), "KospiOther");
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
        assert_eq!(rules.static_threshold(InstrumentCategory::Kospi200), Some(0.10));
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
        assert_eq!(rules.static_threshold(InstrumentCategory::Kosdaq), Some(0.10));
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
        thresholds.insert(InstrumentCategory::Kospi200, ViThresholds::new(0.05, 0.03, 0.15));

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
            (InstrumentCategory::Kospi200, TradingPhase::Continuous, Some(0.03)),
            (InstrumentCategory::Kospi200, TradingPhase::ClosingAuction, Some(0.02)),
            (InstrumentCategory::Kospi200, TradingPhase::OpeningAuction, None),
            (InstrumentCategory::Kospi200, TradingPhase::PreMarket, None),
            (InstrumentCategory::Kospi200, TradingPhase::AfterHours, None),
            // KospiOther
            (InstrumentCategory::KospiOther, TradingPhase::Continuous, Some(0.06)),
            (InstrumentCategory::KospiOther, TradingPhase::ClosingAuction, Some(0.04)),
            (InstrumentCategory::KospiOther, TradingPhase::OpeningAuction, None),
            (InstrumentCategory::KospiOther, TradingPhase::PreMarket, None),
            (InstrumentCategory::KospiOther, TradingPhase::AfterHours, None),
            // Kosdaq
            (InstrumentCategory::Kosdaq, TradingPhase::Continuous, Some(0.06)),
            (InstrumentCategory::Kosdaq, TradingPhase::ClosingAuction, Some(0.04)),
            (InstrumentCategory::Kosdaq, TradingPhase::OpeningAuction, None),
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
}
