//! Korean market transaction fees and taxation.
//!
//! Korean transaction tax is **asymmetric** - only charged on the **Sell side**.
//! This is a key characteristic of KRX that differs from some other markets.
//!
//! # Components
//! - Securities Transaction Tax (STT): Charged on sell orders only
//! - Agricultural/Rural Tax: Additional tax on KOSPI sells only
//! - Brokerage Commission: Charged on both buy and sell orders

use serde::{Deserialize, Serialize};
use std::fmt;

/// Trading side for order execution.
///
/// Korean transaction tax is asymmetric:
/// - **Buy**: Only commission charged
/// - **Sell**: Commission + Securities Transaction Tax (STT) + Rural Tax (KOSPI only)
///
/// # Examples
///
/// ```
/// use krx_market::fees::Side;
///
/// let buy = Side::Buy;
/// let sell = Side::Sell;
///
/// assert_eq!(buy.is_buy(), true);
/// assert_eq!(sell.is_sell(), true);
/// assert_eq!(format!("{}", buy), "Buy");
/// assert_eq!(format!("{}", sell), "Sell");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Buy order - open or add to position
    Buy,
    /// Sell order - close or reduce position (subject to transaction tax)
    Sell,
}

impl Side {
    /// Returns `true` if this is a buy order.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::Side;
    ///
    /// assert!(Side::Buy.is_buy());
    /// assert!(!Side::Sell.is_buy());
    /// ```
    #[inline]
    pub fn is_buy(&self) -> bool {
        matches!(self, Side::Buy)
    }

    /// Returns `true` if this is a sell order.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::Side;
    ///
    /// assert!(Side::Sell.is_sell());
    /// assert!(!Side::Buy.is_sell());
    /// ```
    #[inline]
    pub fn is_sell(&self) -> bool {
        matches!(self, Side::Sell)
    }

    /// Returns `true` if transaction tax applies to this side.
    ///
    /// In Korean markets, transaction tax (STT + rural tax) only applies to sell orders.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::Side;
    ///
    /// assert!(!Side::Buy.is_taxable());
    /// assert!(Side::Sell.is_taxable());
    /// ```
    #[inline]
    pub fn is_taxable(&self) -> bool {
        matches!(self, Side::Sell)
    }

    /// Returns the opposite side.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::Side;
    ///
    /// assert_eq!(Side::Buy.opposite(), Side::Sell);
    /// assert_eq!(Side::Sell.opposite(), Side::Buy);
    /// ```
    #[inline]
    pub fn opposite(&self) -> Side {
        match self {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Side::Buy => write!(f, "Buy"),
            Side::Sell => write!(f, "Sell"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_side_derive_traits() {
        let buy = Side::Buy;
        let buy_clone = buy.clone();
        assert_eq!(buy, buy_clone);

        let sell = Side::Sell;
        let sell_copy = sell;
        assert_eq!(sell, sell_copy);

        assert_eq!(format!("{:?}", Side::Buy), "Buy");
        assert_eq!(format!("{:?}", Side::Sell), "Sell");

        assert_eq!(Side::Buy, Side::Buy);
        assert_eq!(Side::Sell, Side::Sell);
        assert_ne!(Side::Buy, Side::Sell);

        let mut set = HashSet::new();
        set.insert(Side::Buy);
        set.insert(Side::Sell);
        set.insert(Side::Buy);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_side_serialization() {
        let buy_json = serde_json::to_string(&Side::Buy).unwrap();
        let sell_json = serde_json::to_string(&Side::Sell).unwrap();
        assert_eq!(buy_json, "\"buy\"");
        assert_eq!(sell_json, "\"sell\"");

        let buy: Side = serde_json::from_str("\"buy\"").unwrap();
        let sell: Side = serde_json::from_str("\"sell\"").unwrap();
        assert_eq!(buy, Side::Buy);
        assert_eq!(sell, Side::Sell);
    }

    #[test]
    fn test_side_display() {
        assert_eq!(format!("{}", Side::Buy), "Buy");
        assert_eq!(format!("{}", Side::Sell), "Sell");
    }

    #[test]
    fn test_side_is_buy() {
        assert!(Side::Buy.is_buy());
        assert!(!Side::Sell.is_buy());
    }

    #[test]
    fn test_side_is_sell() {
        assert!(Side::Sell.is_sell());
        assert!(!Side::Buy.is_sell());
    }

    #[test]
    fn test_side_is_taxable() {
        assert!(!Side::Buy.is_taxable());
        assert!(Side::Sell.is_taxable());
    }

    #[test]
    fn test_side_opposite() {
        assert_eq!(Side::Buy.opposite(), Side::Sell);
        assert_eq!(Side::Sell.opposite(), Side::Buy);
        assert_eq!(Side::Buy.opposite().opposite(), Side::Buy);
    }
}
