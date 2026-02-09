//! Corporate actions handling for Korean stock market data.
//!
//! This module provides types and utilities for handling corporate actions
//! that affect stock prices, including splits, dividends, rights offerings,
//! and delistings.
//!
//! # Overview
//!
//! Corporate actions affect the price continuity of stock data. For accurate
//! backtesting, historical prices must be adjusted to account for these events:
//!
//! - **Stock Split (액면분할)**: 1 share becomes N shares, price divides by N
//! - **Reverse Split (액면병합)**: N shares become 1 share, price multiplies by N
//! - **Stock Dividend (주식배당)**: Additional shares issued, price adjusts down
//! - **Cash Dividend (현금배당)**: Cash payment, typically no direct price adjustment
//! - **Rights Offering (유상증자)**: New shares at discount, requires adjustment
//! - **Delisting (상장폐지)**: Stock removed from exchange
//!
//! # Price Adjustment
//!
//! The `adjustment_factor()` method returns a multiplier to convert historical
//! prices to a comparable basis:
//!
//! - Factor < 1.0: Historical prices should be multiplied down (e.g., split)
//! - Factor > 1.0: Historical prices should be multiplied up (e.g., reverse split)
//! - Factor = 1.0: No price adjustment needed
//!
//! # Examples
//!
//! ```
//! use krx_data::{CorporateAction, Symbol, compute_adjustment_factors};
//!
//! // Samsung Electronics (005930) 50:1 stock split on 2018-05-04
//! let samsung = Symbol::new("005930");
//! let split = CorporateAction::Split {
//!     symbol: samsung.clone(),
//!     date: 20180504,
//!     ratio: 50.0,
//! };
//!
//! // Adjustment factor is 1/50 = 0.02
//! // Historical prices before the split should be multiplied by 0.02
//! assert!((split.adjustment_factor() - 0.02).abs() < 1e-9);
//!
//! // Compute cumulative adjustment factors
//! let factors = compute_adjustment_factors(&[split]);
//! let samsung_factors = factors.get(&samsung).unwrap();
//! assert_eq!(samsung_factors.len(), 1);
//! assert_eq!(samsung_factors[0].0, 20180504); // date
//! assert!((samsung_factors[0].1 - 0.02).abs() < 1e-9); // factor
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

use crate::symbol::Symbol;

/// Reason for stock delisting.
///
/// This enum categorizes the various reasons a stock may be delisted
/// from the Korean exchanges (KOSPI/KOSDAQ).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DelistReason {
    /// Delisted due to merger with another company (합병)
    Merger,
    /// Delisted due to bankruptcy or insolvency (파산)
    Bankruptcy,
    /// Voluntarily delisted by the company (자진 상장폐지)
    Voluntary,
    /// Delisted due to regulatory violation (규정 위반)
    RegulatoryViolation,
    /// Other or unspecified reason
    Other(String),
}

impl fmt::Display for DelistReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DelistReason::Merger => write!(f, "Merger (합병)"),
            DelistReason::Bankruptcy => write!(f, "Bankruptcy (파산)"),
            DelistReason::Voluntary => write!(f, "Voluntary (자진 상장폐지)"),
            DelistReason::RegulatoryViolation => write!(f, "Regulatory Violation (규정 위반)"),
            DelistReason::Other(reason) => write!(f, "Other: {}", reason),
        }
    }
}

/// Corporate action event affecting stock prices.
///
/// This enum represents various corporate actions that affect the price
/// continuity and ownership structure of Korean stocks.
///
/// # Adjustment Factors
///
/// Each corporate action type has an associated `adjustment_factor()` that
/// determines how historical prices should be adjusted:
///
/// | Action Type | Factor Formula | Example |
/// |-------------|----------------|---------|
/// | Split | 1 / ratio | 50:1 split → 0.02 |
/// | ReverseSplit | ratio | 10:1 reverse → 10.0 |
/// | StockDividend | 1 / (1 + ratio) | 10% dividend → 0.909... |
/// | CashDividend | 1.0 | No direct price adjustment |
/// | RightsOffering | 1.0 | Complex adjustment (not implemented) |
/// | Delisting | 1.0 | No adjustment |
///
/// # Examples
///
/// ```
/// use krx_data::{CorporateAction, Symbol};
///
/// let samsung = Symbol::new("005930");
///
/// // 50:1 stock split
/// let split = CorporateAction::Split {
///     symbol: samsung.clone(),
///     date: 20180504,
///     ratio: 50.0,
/// };
/// assert!((split.adjustment_factor() - 0.02).abs() < 1e-9);
///
/// // 10% stock dividend
/// let stock_div = CorporateAction::StockDividend {
///     symbol: samsung.clone(),
///     date: 20200101,
///     ratio: 0.10,
/// };
/// assert!((stock_div.adjustment_factor() - 0.909090909).abs() < 1e-6);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CorporateAction {
    /// Stock split (액면분할): 1 share becomes N shares.
    ///
    /// - `ratio`: Number of new shares per old share (e.g., 50.0 for 50:1 split)
    /// - Adjustment factor: 1 / ratio
    Split {
        /// Affected stock symbol
        symbol: Symbol,
        /// Effective date in YYYYMMDD format
        date: i32,
        /// Split ratio (new shares per old share)
        ratio: f64,
    },

    /// Reverse split (액면병합): N shares become 1 share.
    ///
    /// - `ratio`: Ratio of old shares to new shares (e.g., 10.0 for 10:1 reverse)
    /// - Adjustment factor: ratio
    ReverseSplit {
        /// Affected stock symbol
        symbol: Symbol,
        /// Effective date in YYYYMMDD format
        date: i32,
        /// Reverse split ratio (old shares per new share)
        ratio: f64,
    },

    /// Cash dividend (현금배당): Cash payment to shareholders.
    ///
    /// Cash dividends typically don't require direct price adjustment in
    /// price-only analysis, but are needed for total return calculations.
    ///
    /// - Adjustment factor: 1.0 (no price adjustment)
    CashDividend {
        /// Affected stock symbol
        symbol: Symbol,
        /// Ex-dividend date in YYYYMMDD format (배당락일)
        ex_date: i32,
        /// Record date in YYYYMMDD format (배당 기준일)
        record_date: i32,
        /// Payment date in YYYYMMDD format (배당금 지급일)
        payment_date: i32,
        /// Dividend amount per share in KRW
        amount_per_share: i64,
    },

    /// Stock dividend (주식배당): Additional shares issued to shareholders.
    ///
    /// - `ratio`: Ratio of new shares to existing shares (e.g., 0.10 for 10%)
    /// - Adjustment factor: 1 / (1 + ratio)
    StockDividend {
        /// Affected stock symbol
        symbol: Symbol,
        /// Effective date in YYYYMMDD format
        date: i32,
        /// Dividend ratio (new shares / existing shares)
        ratio: f64,
    },

    /// Rights offering (유상증자): New shares offered at a discount.
    ///
    /// Rights offerings have complex adjustment calculations that depend on
    /// the subscription price and take-up rate. Currently returns 1.0.
    ///
    /// - `ratio`: Ratio of new shares to existing shares
    /// - `subscription_price`: Price at which new shares are offered
    /// - Adjustment factor: 1.0 (complex calculation not implemented)
    RightsOffering {
        /// Affected stock symbol
        symbol: Symbol,
        /// Effective date in YYYYMMDD format
        date: i32,
        /// Offering ratio (new shares / existing shares)
        ratio: f64,
        /// Subscription price per share in KRW
        subscription_price: i64,
    },

    /// Stock delisting (상장폐지): Stock removed from exchange.
    ///
    /// - Adjustment factor: 1.0
    Delisting {
        /// Affected stock symbol
        symbol: Symbol,
        /// Final trading date in YYYYMMDD format
        date: i32,
        /// Reason for delisting
        reason: DelistReason,
        /// Final trading price in KRW (if available)
        final_price: Option<i64>,
    },
}

impl CorporateAction {
    /// Returns the stock symbol affected by this corporate action.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{CorporateAction, Symbol};
    ///
    /// let samsung = Symbol::new("005930");
    /// let action = CorporateAction::Split {
    ///     symbol: samsung.clone(),
    ///     date: 20180504,
    ///     ratio: 50.0,
    /// };
    /// assert_eq!(action.symbol(), &samsung);
    /// ```
    #[inline]
    pub fn symbol(&self) -> &Symbol {
        match self {
            CorporateAction::Split { symbol, .. } => symbol,
            CorporateAction::ReverseSplit { symbol, .. } => symbol,
            CorporateAction::CashDividend { symbol, .. } => symbol,
            CorporateAction::StockDividend { symbol, .. } => symbol,
            CorporateAction::RightsOffering { symbol, .. } => symbol,
            CorporateAction::Delisting { symbol, .. } => symbol,
        }
    }

    /// Returns the effective date of this corporate action in YYYYMMDD format.
    ///
    /// For cash dividends, this returns the ex-dividend date.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{CorporateAction, Symbol};
    ///
    /// let samsung = Symbol::new("005930");
    /// let action = CorporateAction::Split {
    ///     symbol: samsung,
    ///     date: 20180504,
    ///     ratio: 50.0,
    /// };
    /// assert_eq!(action.date(), 20180504);
    /// ```
    #[inline]
    pub fn date(&self) -> i32 {
        match self {
            CorporateAction::Split { date, .. } => *date,
            CorporateAction::ReverseSplit { date, .. } => *date,
            CorporateAction::CashDividend { ex_date, .. } => *ex_date,
            CorporateAction::StockDividend { date, .. } => *date,
            CorporateAction::RightsOffering { date, .. } => *date,
            CorporateAction::Delisting { date, .. } => *date,
        }
    }

    /// Returns the price adjustment factor for this corporate action.
    ///
    /// The adjustment factor is a multiplier to convert historical prices
    /// to a comparable basis with current prices. Prices BEFORE the action
    /// date should be multiplied by this factor.
    ///
    /// # Factor Interpretation
    ///
    /// - Factor < 1.0: Historical prices should be scaled down
    /// - Factor > 1.0: Historical prices should be scaled up
    /// - Factor = 1.0: No adjustment needed
    ///
    /// # Formulas
    ///
    /// | Action | Formula | Example |
    /// |--------|---------|---------|
    /// | Split (N:1) | 1/N | 50:1 → 0.02 |
    /// | ReverseSplit (N:1) | N | 10:1 → 10.0 |
    /// | StockDividend (R%) | 1/(1+R) | 10% → 0.909 |
    /// | CashDividend | 1.0 | - |
    /// | RightsOffering | 1.0 | - |
    /// | Delisting | 1.0 | - |
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{CorporateAction, Symbol};
    ///
    /// let samsung = Symbol::new("005930");
    ///
    /// // Samsung 50:1 split on 2018-05-04
    /// // Pre-split price: 2,650,000 KRW
    /// // Post-split price: 53,000 KRW
    /// // Adjustment: 2,650,000 * 0.02 = 53,000 ✓
    /// let split = CorporateAction::Split {
    ///     symbol: samsung.clone(),
    ///     date: 20180504,
    ///     ratio: 50.0,
    /// };
    /// assert!((split.adjustment_factor() - 0.02).abs() < 1e-9);
    ///
    /// // 10% stock dividend
    /// // Shareholder with 100 shares gets 10 more shares
    /// // Price adjusts: 10000 / 1.10 = 9090.91
    /// let stock_div = CorporateAction::StockDividend {
    ///     symbol: samsung,
    ///     date: 20200101,
    ///     ratio: 0.10,
    /// };
    /// assert!((stock_div.adjustment_factor() - 0.909090909).abs() < 1e-6);
    /// ```
    #[inline]
    pub fn adjustment_factor(&self) -> f64 {
        match self {
            // Split: 1 share becomes N shares, price divides by N
            CorporateAction::Split { ratio, .. } => {
                if *ratio <= 0.0 {
                    1.0 // Safety: invalid ratio returns no adjustment
                } else {
                    1.0 / ratio
                }
            }
            // Reverse split: N shares become 1, price multiplies by N
            CorporateAction::ReverseSplit { ratio, .. } => {
                if *ratio <= 0.0 {
                    1.0 // Safety: invalid ratio returns no adjustment
                } else {
                    *ratio
                }
            }
            // Stock dividend: ratio% new shares, price adjusts down
            CorporateAction::StockDividend { ratio, .. } => {
                if *ratio < 0.0 {
                    1.0 // Safety: invalid ratio returns no adjustment
                } else {
                    1.0 / (1.0 + ratio)
                }
            }
            // Cash dividend: no direct price adjustment in this model
            CorporateAction::CashDividend { .. } => 1.0,
            // Rights offering: complex calculation not implemented
            CorporateAction::RightsOffering { .. } => 1.0,
            // Delisting: no adjustment
            CorporateAction::Delisting { .. } => 1.0,
        }
    }

    /// Returns true if this action requires price adjustment.
    ///
    /// Actions that change the number of shares outstanding typically
    /// require price adjustment for backtesting accuracy.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{CorporateAction, Symbol, DelistReason};
    ///
    /// let samsung = Symbol::new("005930");
    ///
    /// let split = CorporateAction::Split {
    ///     symbol: samsung.clone(),
    ///     date: 20180504,
    ///     ratio: 50.0,
    /// };
    /// assert!(split.requires_price_adjustment());
    ///
    /// let delisting = CorporateAction::Delisting {
    ///     symbol: samsung,
    ///     date: 20200101,
    ///     reason: DelistReason::Voluntary,
    ///     final_price: Some(10000),
    /// };
    /// assert!(!delisting.requires_price_adjustment());
    /// ```
    #[inline]
    pub fn requires_price_adjustment(&self) -> bool {
        match self {
            CorporateAction::Split { .. } => true,
            CorporateAction::ReverseSplit { .. } => true,
            CorporateAction::StockDividend { .. } => true,
            CorporateAction::CashDividend { .. } => false,
            CorporateAction::RightsOffering { .. } => false, // Complex, not auto-adjusted
            CorporateAction::Delisting { .. } => false,
        }
    }

    /// Returns the Korean name for this type of corporate action.
    ///
    /// # Examples
    ///
    /// ```
    /// use krx_data::{CorporateAction, Symbol};
    ///
    /// let samsung = Symbol::new("005930");
    /// let split = CorporateAction::Split {
    ///     symbol: samsung,
    ///     date: 20180504,
    ///     ratio: 50.0,
    /// };
    /// assert_eq!(split.korean_name(), "액면분할");
    /// ```
    #[inline]
    pub fn korean_name(&self) -> &'static str {
        match self {
            CorporateAction::Split { .. } => "액면분할",
            CorporateAction::ReverseSplit { .. } => "액면병합",
            CorporateAction::CashDividend { .. } => "현금배당",
            CorporateAction::StockDividend { .. } => "주식배당",
            CorporateAction::RightsOffering { .. } => "유상증자",
            CorporateAction::Delisting { .. } => "상장폐지",
        }
    }

    /// Returns true if this is a split action.
    #[inline]
    pub fn is_split(&self) -> bool {
        matches!(self, CorporateAction::Split { .. })
    }

    /// Returns true if this is a reverse split action.
    #[inline]
    pub fn is_reverse_split(&self) -> bool {
        matches!(self, CorporateAction::ReverseSplit { .. })
    }

    /// Returns true if this is a cash dividend action.
    #[inline]
    pub fn is_cash_dividend(&self) -> bool {
        matches!(self, CorporateAction::CashDividend { .. })
    }

    /// Returns true if this is a stock dividend action.
    #[inline]
    pub fn is_stock_dividend(&self) -> bool {
        matches!(self, CorporateAction::StockDividend { .. })
    }

    /// Returns true if this is a rights offering action.
    #[inline]
    pub fn is_rights_offering(&self) -> bool {
        matches!(self, CorporateAction::RightsOffering { .. })
    }

    /// Returns true if this is a delisting action.
    #[inline]
    pub fn is_delisting(&self) -> bool {
        matches!(self, CorporateAction::Delisting { .. })
    }
}

impl fmt::Display for CorporateAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CorporateAction::Split {
                symbol,
                date,
                ratio,
            } => {
                write!(f, "{}: {} {}:1 split", date, symbol, ratio)
            }
            CorporateAction::ReverseSplit {
                symbol,
                date,
                ratio,
            } => {
                write!(f, "{}: {} {}:1 reverse split", date, symbol, ratio)
            }
            CorporateAction::CashDividend {
                symbol,
                ex_date,
                amount_per_share,
                ..
            } => {
                write!(
                    f,
                    "{}: {} ₩{} cash dividend",
                    ex_date, symbol, amount_per_share
                )
            }
            CorporateAction::StockDividend {
                symbol,
                date,
                ratio,
            } => {
                write!(f, "{}: {} {}% stock dividend", date, symbol, ratio * 100.0)
            }
            CorporateAction::RightsOffering {
                symbol,
                date,
                ratio,
                subscription_price,
            } => {
                write!(
                    f,
                    "{}: {} {}% rights offering @ ₩{}",
                    date,
                    symbol,
                    ratio * 100.0,
                    subscription_price
                )
            }
            CorporateAction::Delisting {
                symbol,
                date,
                reason,
                ..
            } => {
                write!(f, "{}: {} delisted ({})", date, symbol, reason)
            }
        }
    }
}

/// Computes cumulative price adjustment factors from corporate actions.
///
/// This function takes a slice of corporate actions and computes the cumulative
/// adjustment factors needed to convert historical prices to a comparable basis.
/// The factors are computed per-symbol and sorted by date descending (most recent first).
///
/// # Algorithm
///
/// 1. Group actions by symbol
/// 2. Sort each group by date descending (newest first)
/// 3. Compute cumulative product of adjustment factors
/// 4. Return map of symbol → [(date, cumulative_factor), ...]
///
/// # Cumulative Calculation
///
/// Factors are cumulative: to adjust a price on date D, multiply by the
/// cumulative factor for the first action date after D.
///
/// Example with Samsung (005930):
/// - 2020-01-01: 10% stock dividend → factor 0.909...
/// - 2018-05-04: 50:1 split → factor 0.02
///
/// Cumulative factors (newest first):
/// - 2020-01-01: 0.909... (just this action)
/// - 2018-05-04: 0.909... × 0.02 = 0.01818... (both actions)
///
/// To adjust a price from 2017:
/// - Multiply by 0.01818... (cumulative factor before split)
///
/// # Arguments
///
/// * `actions` - Slice of corporate actions to process
///
/// # Returns
///
/// HashMap where:
/// - Key: Stock symbol
/// - Value: Vec of (date, cumulative_factor) tuples, sorted by date descending
///
/// # Examples
///
/// ```
/// use krx_data::{CorporateAction, Symbol, compute_adjustment_factors};
///
/// let samsung = Symbol::new("005930");
///
/// // Single 50:1 split
/// let actions = vec![CorporateAction::Split {
///     symbol: samsung.clone(),
///     date: 20180504,
///     ratio: 50.0,
/// }];
///
/// let factors = compute_adjustment_factors(&actions);
/// let samsung_factors = factors.get(&samsung).unwrap();
///
/// assert_eq!(samsung_factors.len(), 1);
/// assert_eq!(samsung_factors[0].0, 20180504);
/// assert!((samsung_factors[0].1 - 0.02).abs() < 1e-9);
/// ```
///
/// ```
/// use krx_data::{CorporateAction, Symbol, compute_adjustment_factors};
///
/// let samsung = Symbol::new("005930");
///
/// // Multiple actions: split and stock dividend
/// let actions = vec![
///     CorporateAction::Split {
///         symbol: samsung.clone(),
///         date: 20180504,
///         ratio: 50.0,
///     },
///     CorporateAction::StockDividend {
///         symbol: samsung.clone(),
///         date: 20200101,
///         ratio: 0.10,
///     },
/// ];
///
/// let factors = compute_adjustment_factors(&actions);
/// let samsung_factors = factors.get(&samsung).unwrap();
///
/// // Factors are sorted by date descending (newest first)
/// assert_eq!(samsung_factors.len(), 2);
/// assert_eq!(samsung_factors[0].0, 20200101); // Stock dividend (newest)
/// assert_eq!(samsung_factors[1].0, 20180504); // Split (older)
///
/// // Cumulative factors:
/// // - 2020-01-01: 0.909... (just stock dividend)
/// // - 2018-05-04: 0.909... × 0.02 = 0.01818... (both)
/// assert!((samsung_factors[0].1 - 0.909090909).abs() < 1e-6);
/// assert!((samsung_factors[1].1 - 0.01818181818).abs() < 1e-6);
/// ```
///
/// ```
/// use krx_data::{CorporateAction, Symbol, compute_adjustment_factors};
///
/// // No actions → empty map
/// let factors = compute_adjustment_factors(&[]);
/// assert!(factors.is_empty());
/// ```
pub fn compute_adjustment_factors(actions: &[CorporateAction]) -> HashMap<Symbol, Vec<(i32, f64)>> {
    // Step 1: Group actions by symbol
    let mut by_symbol: HashMap<Symbol, Vec<&CorporateAction>> = HashMap::new();

    for action in actions {
        // Only include actions that require price adjustment
        if action.requires_price_adjustment() {
            by_symbol
                .entry(action.symbol().clone())
                .or_default()
                .push(action);
        }
    }

    // Step 2: For each symbol, sort by date descending and compute cumulative factors
    let mut result: HashMap<Symbol, Vec<(i32, f64)>> = HashMap::new();

    for (symbol, mut actions_for_symbol) in by_symbol {
        // Sort by date descending (newest first)
        actions_for_symbol.sort_by_key(|a| std::cmp::Reverse(a.date()));

        // Compute cumulative product of adjustment factors
        let mut cumulative_factor = 1.0;
        let mut factors: Vec<(i32, f64)> = Vec::with_capacity(actions_for_symbol.len());

        for action in actions_for_symbol {
            cumulative_factor *= action.adjustment_factor();
            factors.push((action.date(), cumulative_factor));
        }

        result.insert(symbol, factors);
    }

    result
}

/// Applies adjustment factors to a price at a given date.
///
/// Finds the appropriate cumulative adjustment factor for the given date
/// and applies it to the price. Returns the adjusted price.
///
/// # Arguments
///
/// * `price` - The raw historical price
/// * `date` - The date of the price in YYYYMMDD format
/// * `factors` - The cumulative adjustment factors (date descending)
///
/// # Returns
///
/// The adjusted price as f64.
///
/// # Algorithm
///
/// Finds the first factor with date > given date and applies it.
/// If no such factor exists, returns the price unchanged.
///
/// # Examples
///
/// ```
/// use krx_data::apply_adjustment_factor;
///
/// // Samsung 50:1 split on 2018-05-04
/// // Factors: [(20180504, 0.02)]
/// let factors = vec![(20180504, 0.02)];
///
/// // Price before split (2018-01-01): should be adjusted
/// let adjusted = apply_adjustment_factor(2_650_000, 20180101, &factors);
/// assert!((adjusted - 53_000.0).abs() < 0.01);
///
/// // Price after split (2019-01-01): should NOT be adjusted
/// let not_adjusted = apply_adjustment_factor(55_000, 20190101, &factors);
/// assert!((not_adjusted - 55_000.0).abs() < 0.01);
/// ```
#[inline]
pub fn apply_adjustment_factor(price: i64, date: i32, factors: &[(i32, f64)]) -> f64 {
    // Factors are sorted by date descending (newest first)
    // We need to find the OLDEST action that happened AFTER the price date
    // because cumulative factors include all actions from that date onward.
    //
    // Example: factors = [(20200101, 0.909), (20180504, 0.01818)]
    // - Price from 2017: needs factor at 2018 (cumulative of both actions)
    // - Price from 2019: needs factor at 2020 (only the dividend action)
    // - Price from 2021: no adjustment needed
    let mut applicable_factor: Option<f64> = None;

    for &(action_date, factor) in factors {
        if action_date > date {
            // This action happened after the price date, so we need to adjust
            // Keep updating - since factors are date-descending, the LAST match
            // will be the OLDEST action, which has the full cumulative factor
            applicable_factor = Some(factor);
        }
    }

    match applicable_factor {
        Some(factor) => price as f64 * factor,
        None => price as f64, // No adjustment needed - price is after all actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==========================================================================
    // CorporateAction Tests
    // ==========================================================================

    #[test]
    fn test_split_adjustment_factor_50_to_1() {
        // REQUIRED: Single split: 50:1 → factor 0.02
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };
        assert!((split.adjustment_factor() - 0.02).abs() < 1e-9);
    }

    #[test]
    fn test_split_adjustment_factor_2_to_1() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20200101,
            ratio: 2.0,
        };
        assert!((split.adjustment_factor() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_split_adjustment_factor_zero_ratio() {
        // Edge case: zero ratio should return 1.0 (no adjustment)
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20200101,
            ratio: 0.0,
        };
        assert!((split.adjustment_factor() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_reverse_split_adjustment_factor() {
        let samsung = Symbol::new("005930");
        let reverse = CorporateAction::ReverseSplit {
            symbol: samsung,
            date: 20200101,
            ratio: 10.0,
        };
        assert!((reverse.adjustment_factor() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn test_stock_dividend_adjustment_factor_10_percent() {
        let samsung = Symbol::new("005930");
        let dividend = CorporateAction::StockDividend {
            symbol: samsung,
            date: 20200101,
            ratio: 0.10,
        };
        // 1 / (1 + 0.10) = 1 / 1.10 = 0.909090909...
        assert!((dividend.adjustment_factor() - 0.909090909).abs() < 1e-6);
    }

    #[test]
    fn test_stock_dividend_adjustment_factor_20_percent() {
        let samsung = Symbol::new("005930");
        let dividend = CorporateAction::StockDividend {
            symbol: samsung,
            date: 20200101,
            ratio: 0.20,
        };
        // 1 / (1 + 0.20) = 1 / 1.20 = 0.833333...
        assert!((dividend.adjustment_factor() - 0.833333333).abs() < 1e-6);
    }

    #[test]
    fn test_cash_dividend_adjustment_factor() {
        let samsung = Symbol::new("005930");
        let dividend = CorporateAction::CashDividend {
            symbol: samsung,
            ex_date: 20200101,
            record_date: 20200103,
            payment_date: 20200401,
            amount_per_share: 1500,
        };
        assert!((dividend.adjustment_factor() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_rights_offering_adjustment_factor() {
        let samsung = Symbol::new("005930");
        let rights = CorporateAction::RightsOffering {
            symbol: samsung,
            date: 20200101,
            ratio: 0.25,
            subscription_price: 50000,
        };
        assert!((rights.adjustment_factor() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_delisting_adjustment_factor() {
        let symbol = Symbol::new("123456");
        let delisting = CorporateAction::Delisting {
            symbol,
            date: 20200101,
            reason: DelistReason::Bankruptcy,
            final_price: Some(100),
        };
        assert!((delisting.adjustment_factor() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_corporate_action_symbol() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        };
        assert_eq!(split.symbol(), &samsung);
    }

    #[test]
    fn test_corporate_action_date() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };
        assert_eq!(split.date(), 20180504);
    }

    #[test]
    fn test_cash_dividend_returns_ex_date() {
        let samsung = Symbol::new("005930");
        let dividend = CorporateAction::CashDividend {
            symbol: samsung,
            ex_date: 20200101,
            record_date: 20200103,
            payment_date: 20200401,
            amount_per_share: 1500,
        };
        assert_eq!(dividend.date(), 20200101);
    }

    #[test]
    fn test_requires_price_adjustment() {
        let samsung = Symbol::new("005930");

        let split = CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        };
        assert!(split.requires_price_adjustment());

        let reverse = CorporateAction::ReverseSplit {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 10.0,
        };
        assert!(reverse.requires_price_adjustment());

        let stock_div = CorporateAction::StockDividend {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 0.10,
        };
        assert!(stock_div.requires_price_adjustment());

        let cash_div = CorporateAction::CashDividend {
            symbol: samsung.clone(),
            ex_date: 20200101,
            record_date: 20200103,
            payment_date: 20200401,
            amount_per_share: 1500,
        };
        assert!(!cash_div.requires_price_adjustment());

        let delisting = CorporateAction::Delisting {
            symbol: samsung,
            date: 20200101,
            reason: DelistReason::Voluntary,
            final_price: None,
        };
        assert!(!delisting.requires_price_adjustment());
    }

    #[test]
    fn test_korean_name() {
        let samsung = Symbol::new("005930");

        let split = CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        };
        assert_eq!(split.korean_name(), "액면분할");

        let cash_div = CorporateAction::CashDividend {
            symbol: samsung,
            ex_date: 20200101,
            record_date: 20200103,
            payment_date: 20200401,
            amount_per_share: 1500,
        };
        assert_eq!(cash_div.korean_name(), "현금배당");
    }

    #[test]
    fn test_is_predicates() {
        let samsung = Symbol::new("005930");

        let split = CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        };
        assert!(split.is_split());
        assert!(!split.is_cash_dividend());
    }

    #[test]
    fn test_display() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };
        let display = format!("{}", split);
        assert!(display.contains("20180504"));
        assert!(display.contains("005930"));
        assert!(display.contains("50"));
    }

    #[test]
    fn test_clone() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };
        let cloned = split.clone();
        assert_eq!(split, cloned);
    }

    // ==========================================================================
    // compute_adjustment_factors Tests
    // ==========================================================================

    #[test]
    fn test_compute_adjustment_factors_single_split() {
        // REQUIRED: Single split: 50:1 → factor 0.02
        let samsung = Symbol::new("005930");
        let actions = vec![CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        }];

        let factors = compute_adjustment_factors(&actions);
        let samsung_factors = factors.get(&samsung).unwrap();

        assert_eq!(samsung_factors.len(), 1);
        assert_eq!(samsung_factors[0].0, 20180504);
        assert!((samsung_factors[0].1 - 0.02).abs() < 1e-9);
    }

    #[test]
    fn test_compute_adjustment_factors_multiple_actions() {
        // REQUIRED: Multiple actions: cumulative product
        let samsung = Symbol::new("005930");
        let actions = vec![
            CorporateAction::Split {
                symbol: samsung.clone(),
                date: 20180504,
                ratio: 50.0,
            },
            CorporateAction::StockDividend {
                symbol: samsung.clone(),
                date: 20200101,
                ratio: 0.10, // 10% stock dividend
            },
        ];

        let factors = compute_adjustment_factors(&actions);
        let samsung_factors = factors.get(&samsung).unwrap();

        // Should be sorted by date descending (newest first)
        assert_eq!(samsung_factors.len(), 2);
        assert_eq!(samsung_factors[0].0, 20200101); // Stock dividend (newer)
        assert_eq!(samsung_factors[1].0, 20180504); // Split (older)

        // Stock dividend factor: 1 / (1 + 0.10) = 0.909090909...
        assert!((samsung_factors[0].1 - 0.909090909).abs() < 1e-6);

        // Cumulative: 0.909090909 * 0.02 = 0.01818181818...
        assert!((samsung_factors[1].1 - 0.01818181818).abs() < 1e-6);
    }

    #[test]
    fn test_compute_adjustment_factors_empty() {
        // REQUIRED: No actions → empty map
        let factors = compute_adjustment_factors(&[]);
        assert!(factors.is_empty());
    }

    #[test]
    fn test_compute_adjustment_factors_multiple_symbols() {
        let samsung = Symbol::new("005930");
        let hynix = Symbol::new("000660");

        let actions = vec![
            CorporateAction::Split {
                symbol: samsung.clone(),
                date: 20180504,
                ratio: 50.0,
            },
            CorporateAction::Split {
                symbol: hynix.clone(),
                date: 20190101,
                ratio: 2.0,
            },
        ];

        let factors = compute_adjustment_factors(&actions);

        assert_eq!(factors.len(), 2);
        assert!(factors.contains_key(&samsung));
        assert!(factors.contains_key(&hynix));

        let samsung_factors = factors.get(&samsung).unwrap();
        assert_eq!(samsung_factors.len(), 1);
        assert!((samsung_factors[0].1 - 0.02).abs() < 1e-9);

        let hynix_factors = factors.get(&hynix).unwrap();
        assert_eq!(hynix_factors.len(), 1);
        assert!((hynix_factors[0].1 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_compute_adjustment_factors_ignores_cash_dividends() {
        let samsung = Symbol::new("005930");
        let actions = vec![CorporateAction::CashDividend {
            symbol: samsung.clone(),
            ex_date: 20200101,
            record_date: 20200103,
            payment_date: 20200401,
            amount_per_share: 1500,
        }];

        let factors = compute_adjustment_factors(&actions);

        // Cash dividends don't require price adjustment, so empty map
        assert!(factors.is_empty());
    }

    #[test]
    fn test_compute_adjustment_factors_mixed_adjustable_and_non() {
        let samsung = Symbol::new("005930");
        let actions = vec![
            CorporateAction::Split {
                symbol: samsung.clone(),
                date: 20180504,
                ratio: 50.0,
            },
            CorporateAction::CashDividend {
                symbol: samsung.clone(),
                ex_date: 20190101,
                record_date: 20190103,
                payment_date: 20190401,
                amount_per_share: 1500,
            },
        ];

        let factors = compute_adjustment_factors(&actions);
        let samsung_factors = factors.get(&samsung).unwrap();

        // Only split should be included
        assert_eq!(samsung_factors.len(), 1);
        assert_eq!(samsung_factors[0].0, 20180504);
    }

    #[test]
    fn test_compute_adjustment_factors_three_actions() {
        let samsung = Symbol::new("005930");
        let actions = vec![
            CorporateAction::Split {
                symbol: samsung.clone(),
                date: 20150101,
                ratio: 2.0, // factor 0.5
            },
            CorporateAction::Split {
                symbol: samsung.clone(),
                date: 20180504,
                ratio: 50.0, // factor 0.02
            },
            CorporateAction::StockDividend {
                symbol: samsung.clone(),
                date: 20200101,
                ratio: 0.10, // factor 0.909...
            },
        ];

        let factors = compute_adjustment_factors(&actions);
        let samsung_factors = factors.get(&samsung).unwrap();

        assert_eq!(samsung_factors.len(), 3);

        // Sorted by date descending
        assert_eq!(samsung_factors[0].0, 20200101);
        assert_eq!(samsung_factors[1].0, 20180504);
        assert_eq!(samsung_factors[2].0, 20150101);

        // Cumulative factors:
        // 2020: 0.909...
        // 2018: 0.909... * 0.02 = 0.01818...
        // 2015: 0.01818... * 0.5 = 0.00909...
        assert!((samsung_factors[0].1 - 0.909090909).abs() < 1e-6);
        assert!((samsung_factors[1].1 - 0.01818181818).abs() < 1e-6);
        assert!((samsung_factors[2].1 - 0.00909090909).abs() < 1e-6);
    }

    // ==========================================================================
    // apply_adjustment_factor Tests
    // ==========================================================================

    #[test]
    fn test_apply_adjustment_factor_before_split() {
        // Samsung 50:1 split on 2018-05-04
        let factors = vec![(20180504, 0.02)];

        // Price before split: 2,650,000 KRW
        let adjusted = apply_adjustment_factor(2_650_000, 20180101, &factors);
        assert!((adjusted - 53_000.0).abs() < 0.01);
    }

    #[test]
    fn test_apply_adjustment_factor_after_split() {
        let factors = vec![(20180504, 0.02)];

        // Price after split: should NOT be adjusted
        let not_adjusted = apply_adjustment_factor(55_000, 20190101, &factors);
        assert!((not_adjusted - 55_000.0).abs() < 0.01);
    }

    #[test]
    fn test_apply_adjustment_factor_on_split_date() {
        let factors = vec![(20180504, 0.02)];

        // Price on split date: should NOT be adjusted (action date is not > price date)
        let not_adjusted = apply_adjustment_factor(55_000, 20180504, &factors);
        assert!((not_adjusted - 55_000.0).abs() < 0.01);
    }

    #[test]
    fn test_apply_adjustment_factor_multiple_actions() {
        // Samsung: split on 2018-05-04, stock dividend on 2020-01-01
        let factors = vec![
            (20200101, 0.909090909),   // stock dividend
            (20180504, 0.01818181818), // cumulative with split
        ];

        // Price before both: adjust by cumulative factor
        let adjusted = apply_adjustment_factor(2_650_000, 20170101, &factors);
        assert!((adjusted - 48_181.82).abs() < 0.01);

        // Price between split and dividend: adjust by stock dividend factor only
        let adjusted2 = apply_adjustment_factor(55_000, 20190101, &factors);
        assert!((adjusted2 - 50_000.0).abs() < 0.01);

        // Price after both: no adjustment
        let not_adjusted = apply_adjustment_factor(55_000, 20210101, &factors);
        assert!((not_adjusted - 55_000.0).abs() < 0.01);
    }

    #[test]
    fn test_apply_adjustment_factor_empty_factors() {
        let factors: Vec<(i32, f64)> = vec![];
        let not_adjusted = apply_adjustment_factor(55_000, 20210101, &factors);
        assert!((not_adjusted - 55_000.0).abs() < 0.01);
    }

    // ==========================================================================
    // DelistReason Tests
    // ==========================================================================

    #[test]
    fn test_delist_reason_display() {
        assert!(DelistReason::Merger.to_string().contains("Merger"));
        assert!(DelistReason::Bankruptcy.to_string().contains("Bankruptcy"));
        assert!(DelistReason::Voluntary.to_string().contains("Voluntary"));
        assert!(
            DelistReason::RegulatoryViolation
                .to_string()
                .contains("Regulatory")
        );
        assert!(
            DelistReason::Other("test".to_string())
                .to_string()
                .contains("test")
        );
    }

    #[test]
    fn test_delist_reason_clone() {
        let reason = DelistReason::Merger;
        let cloned = reason.clone();
        assert_eq!(reason, cloned);
    }

    // ==========================================================================
    // Serialization Tests
    // ==========================================================================

    #[test]
    fn test_corporate_action_serialization() {
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };

        let json = serde_json::to_string(&split).unwrap();
        assert!(json.contains("Split"));
        assert!(json.contains("005930"));
        assert!(json.contains("20180504"));
    }

    #[test]
    fn test_corporate_action_deserialization() {
        let json = r#"{"Split":{"symbol":"005930","date":20180504,"ratio":50.0}}"#;
        let action: CorporateAction = serde_json::from_str(json).unwrap();

        assert!(action.is_split());
        assert_eq!(action.date(), 20180504);
        assert!((action.adjustment_factor() - 0.02).abs() < 1e-9);
    }

    #[test]
    fn test_corporate_action_roundtrip() {
        let samsung = Symbol::new("005930");
        let original = CorporateAction::Split {
            symbol: samsung,
            date: 20180504,
            ratio: 50.0,
        };

        let json = serde_json::to_string(&original).unwrap();
        let deserialized: CorporateAction = serde_json::from_str(&json).unwrap();

        assert_eq!(original, deserialized);
    }

    // ==========================================================================
    // Real-World Example Tests
    // ==========================================================================

    #[test]
    fn test_samsung_50_to_1_split_2018() {
        // Real-world: Samsung Electronics 50:1 split on May 4, 2018
        // Pre-split price: ~2,650,000 KRW
        // Post-split price: ~53,000 KRW
        let samsung = Symbol::new("005930");
        let split = CorporateAction::Split {
            symbol: samsung.clone(),
            date: 20180504,
            ratio: 50.0,
        };

        let factors = compute_adjustment_factors(&[split]);
        let samsung_factors = factors.get(&samsung).unwrap();

        // Historical price from 2017
        let historical_price = 2_650_000i64;
        let adjusted = apply_adjustment_factor(historical_price, 20170101, samsung_factors);

        // Should be approximately 53,000
        assert!((adjusted - 53_000.0).abs() < 100.0);
    }
}
