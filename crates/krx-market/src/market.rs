//! Korean stock market types.
//!
//! Defines the `KoreaMarket` enum distinguishing between KOSPI (main board)
//! and KOSDAQ (tech/growth board) markets. This is foundational for all
//! market-specific rules (different taxes, VI thresholds, etc.).

use serde::{Deserialize, Serialize};

/// Korean stock exchange market classification.
///
/// Korea Exchange (KRX) operates two main equity markets:
/// - **KOSPI**: Korea Composite Stock Price Index - main board for large-cap companies
/// - **KOSDAQ**: Korea Securities Dealers Automated Quotations - tech/growth companies
///
/// These markets have different rules for:
/// - Transaction taxes (거래세)
/// - Volatility Interruption (VI) thresholds
/// - Price limit calculations
/// - Listing requirements
///
/// # Examples
///
/// ```
/// use krx_market::market::KoreaMarket;
///
/// let market = KoreaMarket::Kospi;
/// assert_eq!(format!("{:?}", market), "Kospi");
///
/// // Serializes to lowercase JSON
/// let json = serde_json::to_string(&market).unwrap();
/// assert_eq!(json, "\"kospi\"");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KoreaMarket {
    /// KOSPI (Korea Composite Stock Price Index) - Main board market.
    ///
    /// The primary stock market for large-cap, established companies.
    /// Subject to different transaction tax rates than KOSDAQ.
    Kospi,

    /// KOSDAQ (Korea Securities Dealers Automated Quotations) - Tech/growth market.
    ///
    /// Secondary market focused on technology and growth companies.
    /// Has different VI thresholds and tax treatment compared to KOSPI.
    Kosdaq,
}

impl KoreaMarket {
    /// Returns the market code as used by KRX APIs.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::market::KoreaMarket;
    ///
    /// assert_eq!(KoreaMarket::Kospi.code(), "KOSPI");
    /// assert_eq!(KoreaMarket::Kosdaq.code(), "KOSDAQ");
    /// ```
    pub fn code(&self) -> &'static str {
        match self {
            KoreaMarket::Kospi => "KOSPI",
            KoreaMarket::Kosdaq => "KOSDAQ",
        }
    }

    /// Returns the Korean name of the market.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::market::KoreaMarket;
    ///
    /// assert_eq!(KoreaMarket::Kospi.korean_name(), "코스피");
    /// assert_eq!(KoreaMarket::Kosdaq.korean_name(), "코스닥");
    /// ```
    pub fn korean_name(&self) -> &'static str {
        match self {
            KoreaMarket::Kospi => "코스피",
            KoreaMarket::Kosdaq => "코스닥",
        }
    }
}

impl std::fmt::Display for KoreaMarket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code())
    }
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;

    #[test]
    fn test_korea_market_serialization() {
        // Test serialization to JSON (lowercase)
        let kospi = KoreaMarket::Kospi;
        let kosdaq = KoreaMarket::Kosdaq;

        let kospi_json = serde_json::to_string(&kospi).unwrap();
        let kosdaq_json = serde_json::to_string(&kosdaq).unwrap();

        assert_eq!(kospi_json, "\"kospi\"");
        assert_eq!(kosdaq_json, "\"kosdaq\"");

        // Test deserialization from JSON
        let kospi_back: KoreaMarket = serde_json::from_str("\"kospi\"").unwrap();
        let kosdaq_back: KoreaMarket = serde_json::from_str("\"kosdaq\"").unwrap();

        assert_eq!(kospi_back, KoreaMarket::Kospi);
        assert_eq!(kosdaq_back, KoreaMarket::Kosdaq);

        // Test roundtrip
        let kospi_roundtrip: KoreaMarket = serde_json::from_str(&kospi_json).unwrap();
        let kosdaq_roundtrip: KoreaMarket = serde_json::from_str(&kosdaq_json).unwrap();

        assert_eq!(kospi_roundtrip, kospi);
        assert_eq!(kosdaq_roundtrip, kosdaq);
    }

    #[test]
    fn test_korea_market_derive_traits() {
        // Test Clone
        let market = KoreaMarket::Kospi;
        let cloned = market;
        assert_eq!(market, cloned);

        // Test Copy (implicit by value assignment)
        let copied = market;
        assert_eq!(market, copied);

        // Test Debug
        assert_eq!(format!("{:?}", KoreaMarket::Kospi), "Kospi");
        assert_eq!(format!("{:?}", KoreaMarket::Kosdaq), "Kosdaq");

        // Test PartialEq and Eq
        assert_eq!(KoreaMarket::Kospi, KoreaMarket::Kospi);
        assert_ne!(KoreaMarket::Kospi, KoreaMarket::Kosdaq);

        // Test Hash (use in HashSet)
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(KoreaMarket::Kospi);
        set.insert(KoreaMarket::Kosdaq);
        set.insert(KoreaMarket::Kospi); // duplicate
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_korea_market_code() {
        assert_eq!(KoreaMarket::Kospi.code(), "KOSPI");
        assert_eq!(KoreaMarket::Kosdaq.code(), "KOSDAQ");
    }

    #[test]
    fn test_korea_market_korean_name() {
        assert_eq!(KoreaMarket::Kospi.korean_name(), "코스피");
        assert_eq!(KoreaMarket::Kosdaq.korean_name(), "코스닥");
    }

    #[test]
    fn test_korea_market_display() {
        assert_eq!(format!("{}", KoreaMarket::Kospi), "KOSPI");
        assert_eq!(format!("{}", KoreaMarket::Kosdaq), "KOSDAQ");
    }
}
