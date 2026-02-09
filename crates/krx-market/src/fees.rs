//! Korean market transaction fees and taxation.
//!
//! Korean transaction tax is **asymmetric** - only charged on the **Sell side**.
//! This is a key characteristic of KRX that differs from some other markets.
//!
//! # Components
//! - Securities Transaction Tax (STT): Charged on sell orders only
//! - Agricultural/Rural Tax: Additional tax on KOSPI sells only (ADDITIVE, not multiplier!)
//! - Brokerage Commission: Charged on both buy and sell orders
//!
//! # Tax Model
//!
//! The Korean transaction tax uses an **ADDITIVE model**:
//! - Total tax = STT + Rural Tax (NOT STT × (1 + rural_rate))
//! - Rural tax is a separate line item on KOSPI sells
//! - KOSDAQ has no rural tax
//!
//! # Historical Tax Rates
//!
//! | Period | Market | STT Rate | Rural Tax | Total |
//! |--------|--------|----------|-----------|-------|
//! | Pre-2023 | KOSPI | 0.10% | 0.15% | 0.25% |
//! | Pre-2023 | KOSDAQ | 0.25% | 0.00% | 0.25% |
//! | 2023-2024 | KOSPI | 0.05% | 0.15% | 0.20% |
//! | 2023-2024 | KOSDAQ | 0.20% | 0.00% | 0.20% |
//! | 2025 | KOSPI | 0.00% | 0.15% | 0.15% |
//! | 2025 | KOSDAQ | 0.15% | 0.00% | 0.15% |
//! | 2026+ | KOSPI | 0.05% | 0.15% | 0.20% |
//! | 2026+ | KOSDAQ | 0.15% | 0.00% | 0.15% |

use crate::market::KoreaMarket;
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

#[derive(Error, Debug, Clone, PartialEq)]
pub enum FeeError {
    #[error("negative notional value: {0}")]
    NegativeNotional(i64),

    #[error("no tax schedule found for date {date} and market {market:?}")]
    NoScheduleFound { date: i32, market: KoreaMarket },

    #[error("invalid tax rate: {0} (must be 0.0 to 1.0)")]
    InvalidRate(String),

    #[error("fee calculation overflow")]
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaxSchedule {
    pub effective_from: i32,
    pub effective_to: i32,
    pub market: KoreaMarket,
    pub stt_rate: f64,
    pub rural_tax_rate: f64,
}

impl TaxSchedule {
    #[inline]
    pub fn new(
        effective_from: i32,
        effective_to: i32,
        market: KoreaMarket,
        stt_rate: f64,
        rural_tax_rate: f64,
    ) -> Self {
        Self {
            effective_from,
            effective_to,
            market,
            stt_rate,
            rural_tax_rate,
        }
    }

    #[inline]
    pub fn contains_date(&self, date: i32) -> bool {
        date >= self.effective_from && date <= self.effective_to
    }

    #[inline]
    pub fn matches(&self, date: i32, market: KoreaMarket) -> bool {
        self.market == market && self.contains_date(date)
    }

    #[inline]
    pub fn to_rates(&self) -> TaxRates {
        TaxRates {
            stt_rate: self.stt_rate,
            rural_tax_rate: self.rural_tax_rate,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct TaxRates {
    pub stt_rate: f64,
    pub rural_tax_rate: f64,
}

impl TaxRates {
    #[inline]
    pub const fn new(stt_rate: f64, rural_tax_rate: f64) -> Self {
        Self {
            stt_rate,
            rural_tax_rate,
        }
    }

    #[inline]
    pub fn total_rate(&self) -> f64 {
        self.stt_rate + self.rural_tax_rate
    }
}

impl fmt::Display for TaxRates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "STT: {:.2}%, Rural: {:.2}%, Total: {:.2}%",
            self.stt_rate * 100.0,
            self.rural_tax_rate * 100.0,
            self.total_rate() * 100.0
        )
    }
}

#[derive(Clone, Debug)]
pub struct KoreanTransactionCostModel {
    pub commission_bps: f64,
    pub tax_schedules: Vec<TaxSchedule>,
    pub min_commission_krw: i64,
}

impl KoreanTransactionCostModel {
    pub fn new(commission_bps: f64, min_commission_krw: i64) -> Self {
        Self {
            commission_bps,
            tax_schedules: Self::default_tax_schedules(),
            min_commission_krw,
        }
    }

    pub fn with_schedules(mut self, schedules: Vec<TaxSchedule>) -> Self {
        self.tax_schedules = schedules;
        self
    }

    pub fn get_tax_rates_for_date(
        &self,
        date: i32,
        market: KoreaMarket,
    ) -> Result<TaxRates, FeeError> {
        self.tax_schedules
            .iter()
            .find(|s| s.matches(date, market))
            .map(|s| s.to_rates())
            .ok_or(FeeError::NoScheduleFound { date, market })
    }

    fn default_tax_schedules() -> Vec<TaxSchedule> {
        vec![
            // Pre-2023: KOSPI (stt=0.10%, rural=0.15%)
            TaxSchedule::new(20050101, 20221231, KoreaMarket::Kospi, 0.0010, 0.0015),
            // Pre-2023: KOSDAQ (stt=0.25%, rural=0%)
            TaxSchedule::new(20050101, 20221231, KoreaMarket::Kosdaq, 0.0025, 0.0000),
            // 2023-2024: KOSPI (stt=0.05%, rural=0.15%)
            TaxSchedule::new(20230101, 20241231, KoreaMarket::Kospi, 0.0005, 0.0015),
            // 2023-2024: KOSDAQ (stt=0.20%, rural=0%)
            TaxSchedule::new(20230101, 20241231, KoreaMarket::Kosdaq, 0.0020, 0.0000),
            // 2025: KOSPI (stt=0.00%, rural=0.15%) - STT eliminated!
            TaxSchedule::new(20250101, 20251231, KoreaMarket::Kospi, 0.0000, 0.0015),
            // 2025: KOSDAQ (stt=0.15%, rural=0%)
            TaxSchedule::new(20250101, 20251231, KoreaMarket::Kosdaq, 0.0015, 0.0000),
            // 2026+: KOSPI (stt=0.05%, rural=0.15%) - STT returns
            TaxSchedule::new(20260101, 99991231, KoreaMarket::Kospi, 0.0005, 0.0015),
            // 2026+: KOSDAQ (stt=0.15%, rural=0%)
            TaxSchedule::new(20260101, 99991231, KoreaMarket::Kosdaq, 0.0015, 0.0000),
        ]
    }
}

impl KoreanTransactionCostModel {
    /// Creates a transaction cost model configured for 2025 Korean market rates.
    ///
    /// This constructor provides a model with verified 2025 tax rates:
    ///
    /// **KOSPI** (2025):
    /// - STT (Securities Transaction Tax): 0.00% (eliminated!)
    /// - Rural Tax: 0.15%
    /// - **Total: 0.15%**
    ///
    /// **KOSDAQ** (2025):
    /// - STT (Securities Transaction Tax): 0.15%
    /// - Rural Tax: 0.00% (no rural tax for KOSDAQ)
    /// - **Total: 0.15%**
    ///
    /// Uses 5.0 bps (0.05%) default commission rate with no minimum commission.
    ///
    /// # Historical Context
    ///
    /// 2025 is a special year for KOSPI as the STT was completely eliminated,
    /// leaving only the agricultural/rural tax. This is part of Korea's gradual
    /// reduction of transaction taxes to boost market participation.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::KoreanTransactionCostModel;
    /// use krx_market::market::KoreaMarket;
    ///
    /// let model = KoreanTransactionCostModel::default_2025();
    ///
    /// // Verify 2025 KOSPI rates (STT eliminated!)
    /// let kospi_rates = model.get_tax_rates_for_date(20250101, KoreaMarket::Kospi).unwrap();
    /// assert!((kospi_rates.stt_rate - 0.0000).abs() < 1e-10);
    /// assert!((kospi_rates.rural_tax_rate - 0.0015).abs() < 1e-10);
    /// assert!((kospi_rates.total_rate() - 0.0015).abs() < 1e-10);
    ///
    /// // Verify 2025 KOSDAQ rates
    /// let kosdaq_rates = model.get_tax_rates_for_date(20250101, KoreaMarket::Kosdaq).unwrap();
    /// assert!((kosdaq_rates.stt_rate - 0.0015).abs() < 1e-10);
    /// assert!((kosdaq_rates.rural_tax_rate - 0.0000).abs() < 1e-10);
    /// assert!((kosdaq_rates.total_rate() - 0.0015).abs() < 1e-10);
    ///
    /// // Commission: 5.0 bps (0.05%)
    /// assert!((model.commission_bps - 5.0).abs() < 1e-10);
    /// ```
    #[inline]
    pub fn default_2025() -> Self {
        Self::new(5.0, 0)
    }
}

impl Default for KoreanTransactionCostModel {
    fn default() -> Self {
        Self::new(5.0, 0)
    }
}

impl KoreanTransactionCostModel {
    /// Calculates the total transaction fee in KRW for a given trade.
    ///
    /// This method computes the complete cost of a transaction including:
    /// - **Brokerage commission**: Applied to both buy and sell orders
    /// - **Transaction tax (거래세)**: Applied ONLY to sell orders (asymmetric)
    ///
    /// # Arguments
    ///
    /// * `notional` - The transaction notional value in KRW
    /// * `side` - Trading side (Buy or Sell)
    /// * `date` - Trade date in YYYYMMDD format (e.g., 20250615)
    /// * `market` - Target market (Kospi or Kosdaq)
    ///
    /// # Formula
    ///
    /// ```text
    /// commission = max(notional × commission_bps / 10000, min_commission_krw)
    /// tax = notional × total_tax_rate (SELL only)
    /// total = commission + tax
    /// ```
    ///
    /// # Korean Market Tax Asymmetry
    ///
    /// Korean transaction tax is **asymmetric** - it only applies to sell orders:
    /// - **Buy orders**: Commission only
    /// - **Sell orders**: Commission + STT (Securities Transaction Tax) + Rural Tax (KOSPI only)
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_market::fees::{KoreanTransactionCostModel, Side};
    /// use krx_market::market::KoreaMarket;
    ///
    /// let model = KoreanTransactionCostModel::default_2025();
    /// let notional = 10_000_000; // 10M KRW
    ///
    /// // Buy 10M KRW KOSPI 2025: commission only (5bps = 5000 KRW)
    /// let buy_fee = model.total_fee_krw(notional, Side::Buy, 20250615, KoreaMarket::Kospi).unwrap();
    /// assert_eq!(buy_fee, 5000);
    ///
    /// // Sell 10M KRW KOSPI 2025: commission (5000) + tax (15000) = 20000 KRW
    /// let sell_fee = model.total_fee_krw(notional, Side::Sell, 20250615, KoreaMarket::Kospi).unwrap();
    /// assert_eq!(sell_fee, 20000);
    ///
    /// // Sell 10M KRW KOSDAQ 2025: commission (5000) + tax (15000) = 20000 KRW
    /// let sell_kosdaq = model.total_fee_krw(notional, Side::Sell, 20250615, KoreaMarket::Kosdaq).unwrap();
    /// assert_eq!(sell_kosdaq, 20000);
    /// ```
    #[inline]
    pub fn total_fee_krw(
        &self,
        notional: i64,
        side: Side,
        date: i32,
        market: KoreaMarket,
    ) -> Result<i64, FeeError> {
        if notional < 0 {
            return Err(FeeError::NegativeNotional(notional));
        }

        let commission_raw = (notional as f64 * self.commission_bps / 10000.0).round() as i64;
        let commission = commission_raw.max(self.min_commission_krw);

        let tax = if side.is_taxable() {
            let rates = self.get_tax_rates_for_date(date, market)?;
            (notional as f64 * rates.total_rate()).round() as i64
        } else {
            0
        };

        Ok(commission + tax)
    }
}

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
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_side_derive_traits() {
        let buy = Side::Buy;
        let buy_clone = buy;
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

    #[test]
    fn test_tax_rates_total_rate_additive() {
        let rates = TaxRates::new(0.0010, 0.0015);
        assert!((rates.total_rate() - 0.0025).abs() < 1e-10);

        let rates_no_rural = TaxRates::new(0.0025, 0.0000);
        assert!((rates_no_rural.total_rate() - 0.0025).abs() < 1e-10);

        let rates_zero_stt = TaxRates::new(0.0000, 0.0015);
        assert!((rates_zero_stt.total_rate() - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_tax_rates_display() {
        let rates = TaxRates::new(0.0010, 0.0015);
        let display = format!("{}", rates);
        assert!(display.contains("STT: 0.10%"));
        assert!(display.contains("Rural: 0.15%"));
        assert!(display.contains("Total: 0.25%"));
    }

    #[test]
    fn test_tax_schedule_matches() {
        let schedule = TaxSchedule::new(20230101, 20241231, KoreaMarket::Kospi, 0.0005, 0.0015);

        assert!(schedule.matches(20230101, KoreaMarket::Kospi));
        assert!(schedule.matches(20240615, KoreaMarket::Kospi));
        assert!(schedule.matches(20241231, KoreaMarket::Kospi));

        assert!(!schedule.matches(20221231, KoreaMarket::Kospi));
        assert!(!schedule.matches(20250101, KoreaMarket::Kospi));
        assert!(!schedule.matches(20230601, KoreaMarket::Kosdaq));
    }

    #[test]
    fn test_pre_2023_kospi_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20220101, KoreaMarket::Kospi)
            .unwrap();

        assert!((rates.stt_rate - 0.0010).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0015).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0025).abs() < 1e-10);
    }

    #[test]
    fn test_pre_2023_kosdaq_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20220101, KoreaMarket::Kosdaq)
            .unwrap();

        assert!((rates.stt_rate - 0.0025).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0000).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0025).abs() < 1e-10);
    }

    #[test]
    fn test_2023_2024_kospi_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20230615, KoreaMarket::Kospi)
            .unwrap();

        assert!((rates.stt_rate - 0.0005).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0015).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0020).abs() < 1e-10);
    }

    #[test]
    fn test_2023_2024_kosdaq_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20240101, KoreaMarket::Kosdaq)
            .unwrap();

        assert!((rates.stt_rate - 0.0020).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0000).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0020).abs() < 1e-10);
    }

    #[test]
    fn test_2025_kospi_stt_eliminated() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20250615, KoreaMarket::Kospi)
            .unwrap();

        assert!((rates.stt_rate - 0.0000).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0015).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_2025_kosdaq_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20250615, KoreaMarket::Kosdaq)
            .unwrap();

        assert!((rates.stt_rate - 0.0015).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0000).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_2026_kospi_stt_returns() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20260101, KoreaMarket::Kospi)
            .unwrap();

        assert!((rates.stt_rate - 0.0005).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0015).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0020).abs() < 1e-10);
    }

    #[test]
    fn test_2026_kosdaq_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20260101, KoreaMarket::Kosdaq)
            .unwrap();

        assert!((rates.stt_rate - 0.0015).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0000).abs() < 1e-10);
        assert!((rates.total_rate() - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_far_future_rates() {
        let model = KoreanTransactionCostModel::default();
        let rates = model
            .get_tax_rates_for_date(20501231, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.total_rate() - 0.0020).abs() < 1e-10);
    }

    #[test]
    fn test_date_before_2005_no_schedule() {
        let model = KoreanTransactionCostModel::default();
        let result = model.get_tax_rates_for_date(20040101, KoreaMarket::Kospi);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            FeeError::NoScheduleFound { .. }
        ));
    }

    #[test]
    fn test_fee_error_display() {
        let err = FeeError::NoScheduleFound {
            date: 20000101,
            market: KoreaMarket::Kospi,
        };
        let msg = format!("{}", err);
        assert!(msg.contains("20000101"));
        assert!(msg.contains("Kospi"));
    }

    #[test]
    fn test_model_with_custom_schedules() {
        let custom_schedule =
            TaxSchedule::new(20200101, 20201231, KoreaMarket::Kospi, 0.0001, 0.0002);
        let model =
            KoreanTransactionCostModel::new(10.0, 1000).with_schedules(vec![custom_schedule]);

        let rates = model
            .get_tax_rates_for_date(20200601, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.stt_rate - 0.0001).abs() < 1e-10);
        assert!((rates.rural_tax_rate - 0.0002).abs() < 1e-10);
    }

    #[test]
    fn test_model_default_commission() {
        let model = KoreanTransactionCostModel::default();
        assert!((model.commission_bps - 5.0).abs() < 1e-10);
        assert_eq!(model.min_commission_krw, 0);
    }

    #[test]
    fn test_default_2025_kospi_stt_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20250101, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.stt_rate - 0.0000).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_kospi_rural_tax_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20250101, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.rural_tax_rate - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_kospi_total_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20250101, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.total_rate() - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_kosdaq_stt_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20250101, KoreaMarket::Kosdaq)
            .unwrap();
        assert!((rates.stt_rate - 0.0015).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_kosdaq_rural_tax_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20250101, KoreaMarket::Kosdaq)
            .unwrap();
        assert!((rates.rural_tax_rate - 0.0000).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_pre2023_kospi_stt_rate() {
        let model = KoreanTransactionCostModel::default_2025();
        let rates = model
            .get_tax_rates_for_date(20220101, KoreaMarket::Kospi)
            .unwrap();
        assert!((rates.stt_rate - 0.0010).abs() < 1e-10);
    }

    #[test]
    fn test_default_2025_commission_bps() {
        let model = KoreanTransactionCostModel::default_2025();
        assert!((model.commission_bps - 5.0).abs() < 1e-10);
        assert_eq!(model.min_commission_krw, 0);
    }

    #[test]
    fn test_total_fee_krw_buy_kospi_2025() {
        let model = KoreanTransactionCostModel::default_2025();
        let fee = model
            .total_fee_krw(10_000_000, Side::Buy, 20250615, KoreaMarket::Kospi)
            .unwrap();
        assert_eq!(fee, 5000);
    }

    #[test]
    fn test_total_fee_krw_sell_kospi_2025() {
        let model = KoreanTransactionCostModel::default_2025();
        let fee = model
            .total_fee_krw(10_000_000, Side::Sell, 20250615, KoreaMarket::Kospi)
            .unwrap();
        assert_eq!(fee, 20000);
    }

    #[test]
    fn test_total_fee_krw_sell_kosdaq_2025() {
        let model = KoreanTransactionCostModel::default_2025();
        let fee = model
            .total_fee_krw(10_000_000, Side::Sell, 20250615, KoreaMarket::Kosdaq)
            .unwrap();
        assert_eq!(fee, 20000);
    }
}
