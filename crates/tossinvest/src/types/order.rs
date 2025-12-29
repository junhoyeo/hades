//! Order types for trading operations
//!
//! Types matching the TossInvest API for order placement and management.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Trade type - buy or sell
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TradeType {
    /// Buy order
    Buy,
    /// Sell order
    Sell,
}

impl fmt::Display for TradeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TradeType::Buy => write!(f, "buy"),
            TradeType::Sell => write!(f, "sell"),
        }
    }
}

/// Currency mode for order execution
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum CurrencyMode {
    /// Trade using US Dollars
    #[default]
    USD,
    /// Trade using Korean Won
    KRW,
}

impl fmt::Display for CurrencyMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CurrencyMode::USD => write!(f, "USD"),
            CurrencyMode::KRW => write!(f, "KRW"),
        }
    }
}

/// Type-safe stock code wrapper
///
/// Wraps a stock symbol string to provide type safety and validation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StockCode(String);

impl StockCode {
    /// Create a new stock code
    ///
    /// # Arguments
    /// * `code` - The stock ticker symbol (e.g., "AAPL", "TSLA")
    pub fn new<S: Into<String>>(code: S) -> Self {
        Self(code.into())
    }

    /// Get the stock code as a string slice
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Convert to owned String
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for StockCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for StockCode {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for StockCode {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl AsRef<str> for StockCode {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Order price type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OrderPriceType {
    /// Limit order - execute at specified price or better
    #[default]
    #[serde(rename = "LIMIT")]
    Limit,
    /// Market order - execute at current market price
    #[serde(rename = "MARKET")]
    Market,
}

/// Request to place an order
///
/// Matches the TossInvest API order request format.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderRequest {
    /// Stock ticker symbol
    pub stock_code: String,
    /// Market code (e.g., "US" for US stocks)
    pub market: String,
    /// Currency mode for the order
    pub currency_mode: CurrencyMode,
    /// Trade type (buy or sell)
    pub trade_type: TradeType,
    /// Order price (for limit orders)
    pub price: Decimal,
    /// Number of shares to trade
    pub quantity: u32,
    /// Total order amount (price × quantity)
    pub order_amount: u32,
    /// Order price type (LIMIT or MARKET)
    pub order_price_type: String,
    /// Whether this is a margin trade
    pub margin_trading: bool,
    /// Whether this is a reservation (after-hours) order
    pub is_reservation_order: bool,
    /// Whether the user agreed to orders over 100 million KRW
    #[serde(default)]
    pub agreed_over_100_million: bool,
    /// Whether to use maximum available quantity
    #[serde(default)]
    pub max: bool,
    /// Whether to allow automatic currency exchange
    #[serde(default)]
    pub allow_auto_exchange: bool,
    /// Open price single price flag
    #[serde(default)]
    pub open_price_single_price_yn: bool,
}

impl OrderRequest {
    /// Create a new limit buy order
    pub fn limit_buy(stock_code: impl Into<String>, price: Decimal, quantity: u32) -> Self {
        Self {
            stock_code: stock_code.into(),
            market: "US".to_string(),
            currency_mode: CurrencyMode::USD,
            trade_type: TradeType::Buy,
            price,
            quantity,
            order_amount: 0, // Will be calculated by API
            order_price_type: "LIMIT".to_string(),
            margin_trading: false,
            is_reservation_order: false,
            agreed_over_100_million: false,
            max: false,
            allow_auto_exchange: false,
            open_price_single_price_yn: false,
        }
    }

    /// Create a new limit sell order
    pub fn limit_sell(stock_code: impl Into<String>, price: Decimal, quantity: u32) -> Self {
        Self {
            stock_code: stock_code.into(),
            market: "US".to_string(),
            currency_mode: CurrencyMode::USD,
            trade_type: TradeType::Sell,
            price,
            quantity,
            order_amount: 0,
            order_price_type: "LIMIT".to_string(),
            margin_trading: false,
            is_reservation_order: false,
            agreed_over_100_million: false,
            max: false,
            allow_auto_exchange: false,
            open_price_single_price_yn: false,
        }
    }

    /// Set the market code
    pub fn with_market(mut self, market: impl Into<String>) -> Self {
        self.market = market.into();
        self
    }

    /// Set the currency mode
    pub fn with_currency_mode(mut self, mode: CurrencyMode) -> Self {
        self.currency_mode = mode;
        self
    }

    /// Set as reservation (after-hours) order
    pub fn as_reservation_order(mut self) -> Self {
        self.is_reservation_order = true;
        self
    }

    /// Set margin trading flag
    pub fn with_margin_trading(mut self, enabled: bool) -> Self {
        self.margin_trading = enabled;
        self
    }
}

/// Result from order placement
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderResult {
    /// Response message from the API
    pub message: String,
    /// Date when the order was placed (YYYYMMDD format)
    pub order_date: String,
    /// Unique order number
    pub order_no: i64,
    /// Whether this is a reserved order
    pub is_reserved: bool,
}

/// Status of an order
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderStatus {
    /// Order is pending execution
    Pending,
    /// Order is partially filled
    PartiallyFilled,
    /// Order is fully filled
    Filled,
    /// Order was cancelled
    Cancelled,
    /// Order was rejected
    Rejected,
}

/// Legacy order response type for compatibility
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderResponse {
    pub order_id: String,
    pub status: OrderStatus,
    pub filled_quantity: u64,
    pub average_price: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagingParam {
    pub number: u32,
    pub size: u32,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub stock_code: Option<String>,
    #[serde(rename = "type", default)]
    pub param_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderHistoryItem {
    pub stock_code: String,
    #[serde(default)]
    pub stock_name: Option<String>,
    #[serde(default)]
    pub symbol: Option<String>,
    #[serde(default)]
    pub logo_image_url: Option<String>,
    pub ordered_at: String,
    #[serde(default)]
    pub last_executed_at: Option<String>,
    pub ordered_date: String,
    pub display_date: String,
    pub order_no: i64,
    pub order_id: String,
    pub trade_type: String,
    pub order_price: i64,
    pub order_usd_price: Decimal,
    pub order_price_type: String,
    pub order_price_type_code: String,
    pub order_type: String,
    pub execution_price: i64,
    pub execution_usd_price: Decimal,
    pub quantity: i32,
    #[serde(default)]
    pub pending_quantity: Option<i32>,
    pub order_amount: i64,
    pub usd_order_amount: Decimal,
    pub is_canceled: bool,
    pub is_fractional_order: bool,
    pub is_after_market_order: bool,
    pub status: String,
    pub cancel_in_progress: bool,
    pub correct_support: bool,
    pub correction_in_progress: bool,
    pub forced_liquidation: bool,
    #[serde(default)]
    pub order_reason_type: Option<String>,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrdersResponse {
    pub paging_param: PagingParam,
    pub body: Vec<OrderHistoryItem>,
    pub last_page: bool,
    #[serde(default)]
    pub range: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelRequest {
    pub stock_code: String,
    pub trade_type: String,
    pub quantity: i32,
    #[serde(default)]
    pub is_after_market_order: bool,
    #[serde(default)]
    pub is_reservation_order: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CancelPrepareRequest {
    pub stock_code: String,
    pub trade_type: String,
    pub quantity: i32,
    pub is_after_market_order: bool,
    pub is_reservation_order: bool,
    pub with_order_key: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CancelPrepareResult {
    #[allow(dead_code)]
    pub delay_cancel_exchange: bool,
    pub order_key: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OrderHistoryQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_code: Option<String>,
    pub number: u32,
    pub size: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub market_division: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trade_type_serialization() {
        let buy = TradeType::Buy;
        let json = serde_json::to_string(&buy).unwrap();
        assert_eq!(json, r#""buy""#);

        let sell = TradeType::Sell;
        let json = serde_json::to_string(&sell).unwrap();
        assert_eq!(json, r#""sell""#);
    }

    #[test]
    fn test_currency_mode_serialization() {
        let usd = CurrencyMode::USD;
        let json = serde_json::to_string(&usd).unwrap();
        assert_eq!(json, r#""USD""#);

        let krw = CurrencyMode::KRW;
        let json = serde_json::to_string(&krw).unwrap();
        assert_eq!(json, r#""KRW""#);
    }

    #[test]
    fn test_stock_code() {
        let code = StockCode::new("AAPL");
        assert_eq!(code.as_str(), "AAPL");
        assert_eq!(code.to_string(), "AAPL");

        let from_str: StockCode = "TSLA".into();
        assert_eq!(from_str.as_str(), "TSLA");
    }

    #[test]
    fn test_order_request_builder() {
        let order = OrderRequest::limit_buy("AAPL", Decimal::new(15000, 2), 10)
            .with_currency_mode(CurrencyMode::KRW)
            .as_reservation_order();

        assert_eq!(order.stock_code, "AAPL");
        assert_eq!(order.trade_type, TradeType::Buy);
        assert_eq!(order.currency_mode, CurrencyMode::KRW);
        assert!(order.is_reservation_order);
    }

    #[test]
    fn test_order_request_serialization() {
        let order = OrderRequest::limit_buy("AAPL", Decimal::new(15000, 2), 10);
        let json = serde_json::to_string(&order).unwrap();

        // Check camelCase serialization
        assert!(json.contains("stockCode"));
        assert!(json.contains("currencyMode"));
        assert!(json.contains("tradeType"));
        assert!(json.contains("orderPriceType"));
        assert!(json.contains("marginTrading"));
        assert!(json.contains("isReservationOrder"));
    }

    #[test]
    fn test_order_result_deserialization() {
        let json = r#"{
            "message": "Order placed successfully",
            "orderDate": "20241230",
            "orderNo": 123456789,
            "isReserved": false
        }"#;

        let result: OrderResult = serde_json::from_str(json).unwrap();
        assert_eq!(result.message, "Order placed successfully");
        assert_eq!(result.order_date, "20241230");
        assert_eq!(result.order_no, 123456789);
        assert!(!result.is_reserved);
    }
}
