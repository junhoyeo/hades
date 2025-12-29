//! Dashboard and portfolio types
//!
//! Types for the asset sections API endpoint that returns portfolio data.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::currency::DualCurrency;

/// Request body for asset sections API
///
/// # Example
///
/// ```rust,ignore
/// let request = AssetSectionsRequest {
///     types: vec!["OVERVIEW".to_string()],
/// };
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct AssetSectionsRequest {
    /// Types of sections to request (e.g., ["OVERVIEW"])
    pub types: Vec<String>,
}

impl AssetSectionsRequest {
    /// Create a new request for the given section types
    pub fn new(types: Vec<String>) -> Self {
        Self { types }
    }

    /// Create a request for the OVERVIEW section
    pub fn overview() -> Self {
        Self {
            types: vec!["OVERVIEW".to_string()],
        }
    }
}

/// Response from asset sections API
///
/// Contains a list of sections with portfolio data.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetSectionsResult {
    /// List of portfolio sections
    pub sections: Vec<Section>,
}

/// Individual section in asset sections response
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Section data containing portfolio information
    pub data: SectionData,
    /// Type of section (e.g., "OVERVIEW")
    #[serde(rename = "type")]
    pub section_type: String,
}

/// Portfolio section data
///
/// Contains overall portfolio amounts and holdings by market (KR/US).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionData {
    /// Total principal (invested) amount
    pub principal_amount: DualCurrency,
    /// Current evaluated (market) value
    pub evaluated_amount: DualCurrency,
    /// Total profit/loss amount
    pub profit_loss_amount: DualCurrency,
    /// Profit/loss rate as percentage
    pub profit_loss_rate: DualCurrency,
    /// Daily profit/loss amount
    #[serde(default)]
    pub daily_profit_loss_amount: DualCurrency,
    /// Daily profit/loss rate as percentage
    #[serde(default)]
    pub daily_profit_loss_rate: DualCurrency,
    /// Korean market holdings
    pub kr: MarketHoldings,
    /// US market holdings
    pub us: MarketHoldings,
}

/// Holdings in a specific market (KR or US)
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketHoldings {
    /// List of individual stock holdings
    pub items: Vec<Holding>,
    /// Total principal amount for this market
    pub principal_amount: DualCurrency,
    /// Total evaluated amount for this market
    pub evaluated_amount: DualCurrency,
    /// Total profit/loss amount for this market
    pub profit_loss_amount: DualCurrency,
}

/// Individual stock holding
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Holding {
    /// Stock symbol/code
    pub stock_code: String,
    /// Stock name
    pub stock_name: String,
    /// Number of shares held
    pub quantity: Decimal,
    /// Current market price
    pub current_price: DualCurrency,
    /// Average purchase price
    pub purchase_price: DualCurrency,
    /// Current evaluated (market) value
    pub evaluated_amount: DualCurrency,
    /// Profit/loss amount
    pub profit_loss_amount: DualCurrency,
    /// Profit/loss rate as percentage
    pub profit_loss_rate: DualCurrency,
}

// Legacy types kept for backwards compatibility
// TODO: Consider removing in future version

/// User's portfolio information (legacy type)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Portfolio {
    /// Total portfolio value
    pub total_value: Decimal,
    /// Cash balance
    pub cash_balance: Decimal,
    /// Total invested amount
    pub invested_amount: Decimal,
    /// Total profit/loss
    pub profit_loss: Decimal,
    /// Profit/loss percentage
    pub profit_loss_percent: Decimal,
    /// List of holdings
    pub holdings: Vec<LegacyHolding>,
}

/// Individual stock holding (legacy type)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegacyHolding {
    /// Stock symbol
    pub symbol: String,
    /// Stock name
    pub name: String,
    /// Number of shares held
    pub quantity: u64,
    /// Average purchase price
    pub average_price: Decimal,
    /// Current market price
    pub current_price: Decimal,
    /// Current value of holding
    pub market_value: Decimal,
    /// Profit/loss on this holding
    pub profit_loss: Decimal,
    /// Profit/loss percentage
    pub profit_loss_percent: Decimal,
}

/// Account balance information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalance {
    /// Available cash for trading
    pub available_cash: Decimal,
    /// Cash reserved for pending orders
    pub reserved_cash: Decimal,
    /// Total cash (available + reserved)
    pub total_cash: Decimal,
}
