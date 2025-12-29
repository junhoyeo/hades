//! Currency and money types
//!
//! Type-safe representation of monetary values with currency support.
//! Uses phantom typing to prevent mixing KRW and USD at compile time.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;
use std::ops::{Add, Sub};

/// Private module to seal the Currency trait
mod private {
    /// Sealed trait marker - prevents external implementations of Currency
    pub trait Sealed {}
}

/// Marker trait for currency types.
///
/// This trait is sealed - it cannot be implemented outside this crate.
/// This ensures type safety by limiting currencies to KRW and USD only.
pub trait Currency: private::Sealed + Copy + Clone {
    /// Currency code (e.g., "KRW", "USD")
    const CODE: &'static str;
    /// Currency symbol (e.g., "₩", "$")
    const SYMBOL: &'static str;
    /// Number of decimal places typically used
    const DECIMALS: u32;
}

/// Korean Won marker type (uninhabited - used only as phantom type parameter)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KRW {}

impl private::Sealed for KRW {}

impl Currency for KRW {
    const CODE: &'static str = "KRW";
    const SYMBOL: &'static str = "₩";
    const DECIMALS: u32 = 0;
}

/// US Dollar marker type (uninhabited - used only as phantom type parameter)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum USD {}

impl private::Sealed for USD {}

impl Currency for USD {
    const CODE: &'static str = "USD";
    const SYMBOL: &'static str = "$";
    const DECIMALS: u32 = 2;
}

/// Type-safe money representation
///
/// Uses a phantom type parameter to ensure currency safety at compile time.
/// This prevents accidentally mixing KRW and USD amounts.
///
/// # Example
///
/// ```rust,ignore
/// use tossinvest::types::currency::{Money, KRW, USD};
/// use rust_decimal::Decimal;
///
/// let krw_amount: Money<KRW> = Money::new(Decimal::new(50000, 0));
/// let usd_amount: Money<USD> = Money::new(Decimal::new(10050, 2)); // $100.50
///
/// // This would NOT compile - type safety prevents mixing currencies:
/// // let invalid = krw_amount + usd_amount; // Error!
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money<C: Currency> {
    amount: Decimal,
    _currency: PhantomData<C>,
}

impl<C: Currency> Money<C> {
    /// Create a new money value
    pub fn new(amount: Decimal) -> Self {
        Self {
            amount,
            _currency: PhantomData,
        }
    }

    /// Create money from an integer amount (no decimal places)
    pub fn from_int(amount: i64) -> Self {
        Self::new(Decimal::new(amount, 0))
    }

    /// Get the amount as Decimal
    pub fn amount(&self) -> Decimal {
        self.amount
    }

    /// Get the currency code
    pub fn currency_code(&self) -> &'static str {
        C::CODE
    }

    /// Get the currency symbol
    pub fn currency_symbol(&self) -> &'static str {
        C::SYMBOL
    }

    /// Check if the amount is zero
    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }

    /// Check if the amount is positive
    pub fn is_positive(&self) -> bool {
        self.amount.is_sign_positive() && !self.amount.is_zero()
    }

    /// Check if the amount is negative
    pub fn is_negative(&self) -> bool {
        self.amount.is_sign_negative()
    }
}

impl<C: Currency> Default for Money<C> {
    fn default() -> Self {
        Self::new(Decimal::ZERO)
    }
}

impl<C: Currency> Add for Money<C> {
    type Output = Self;

    fn add(self, other: Self) -> Self::Output {
        Self::new(self.amount + other.amount)
    }
}

impl<C: Currency> Sub for Money<C> {
    type Output = Self;

    fn sub(self, other: Self) -> Self::Output {
        Self::new(self.amount - other.amount)
    }
}

impl<C: Currency> Serialize for Money<C> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        <Decimal as Serialize>::serialize(&self.amount, serializer)
    }
}

impl<'de, C: Currency> Deserialize<'de> for Money<C> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let amount = <Decimal as Deserialize>::deserialize(deserializer)?;
        Ok(Self::new(amount))
    }
}

/// Dual currency amounts for API responses that return both KRW and USD values.
///
/// Many TossInvest API responses include both the native currency amount
/// and its converted value in the other currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DualCurrency {
    /// Amount in Korean Won
    pub krw: Decimal,
    /// Amount in US Dollars
    pub usd: Decimal,
}

impl DualCurrency {
    /// Create a new dual currency amount
    pub fn new(krw: Decimal, usd: Decimal) -> Self {
        Self { krw, usd }
    }

    /// Create dual currency with zero amounts
    pub fn zero() -> Self {
        Self {
            krw: Decimal::ZERO,
            usd: Decimal::ZERO,
        }
    }

    /// Get as type-safe Money<KRW>
    pub fn as_krw(&self) -> Money<KRW> {
        Money::new(self.krw)
    }

    /// Get as type-safe Money<USD>
    pub fn as_usd(&self) -> Money<USD> {
        Money::new(self.usd)
    }
}

impl Default for DualCurrency {
    fn default() -> Self {
        Self::zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_money_creation() {
        let krw: Money<KRW> = Money::new(Decimal::new(50000, 0));
        assert_eq!(krw.amount(), Decimal::new(50000, 0));
        assert_eq!(krw.currency_code(), "KRW");
        assert_eq!(krw.currency_symbol(), "₩");
    }

    #[test]
    fn test_money_from_int() {
        let usd: Money<USD> = Money::from_int(100);
        assert_eq!(usd.amount(), Decimal::new(100, 0));
    }

    #[test]
    fn test_money_arithmetic() {
        let a: Money<KRW> = Money::from_int(1000);
        let b: Money<KRW> = Money::from_int(500);

        let sum = a + b;
        assert_eq!(sum.amount(), Decimal::new(1500, 0));

        let diff = a - b;
        assert_eq!(diff.amount(), Decimal::new(500, 0));
    }

    #[test]
    fn test_money_comparison() {
        let zero: Money<USD> = Money::default();
        let positive: Money<USD> = Money::from_int(100);
        let negative: Money<USD> = Money::new(Decimal::new(-50, 0));

        assert!(zero.is_zero());
        assert!(positive.is_positive());
        assert!(negative.is_negative());
    }

    #[test]
    fn test_dual_currency() {
        let dual = DualCurrency::new(Decimal::new(130000, 0), Decimal::new(100, 0));

        assert_eq!(dual.as_krw().amount(), Decimal::new(130000, 0));
        assert_eq!(dual.as_usd().amount(), Decimal::new(100, 0));
    }

    #[test]
    fn test_money_serialization() {
        let money: Money<KRW> = Money::from_int(50000);
        let json = serde_json::to_string(&money).unwrap();
        assert_eq!(json, "\"50000\"");

        let deserialized: Money<KRW> = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.amount(), money.amount());
    }
}
