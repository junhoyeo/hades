//! Price and quote types
//!
//! Types for real-time price data, quotes, and market information.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Real-time quotes result from the API
///
/// Contains current price and order book information.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotesResult {
    /// Current closing/last price (USD)
    pub close: Decimal,
    /// Current price in Korean Won
    pub close_krw: i64,
    /// Ask prices (sell side of order book)
    #[serde(default)]
    pub offer_prices: Vec<Decimal>,
    /// Bid prices (buy side of order book)
    #[serde(default)]
    pub bid_prices: Vec<Decimal>,
    /// Ask volumes at each price level
    #[serde(default)]
    pub offer_volumes: Vec<i64>,
    /// Bid volumes at each price level
    #[serde(default)]
    pub bid_volumes: Vec<i64>,
    /// Ask prices in Korean Won
    #[serde(default)]
    pub offer_prices_krw: Vec<i64>,
    /// Bid prices in Korean Won
    #[serde(default)]
    pub bid_prices_krw: Vec<i64>,
    /// Total offer (ask) volume
    #[serde(default)]
    pub offer_volume: i64,
    /// Total bid volume
    #[serde(default)]
    pub bid_volume: i64,
}

impl QuotesResult {
    /// Get the best ask (lowest sell price)
    pub fn best_ask(&self) -> Option<Decimal> {
        self.offer_prices.first().copied()
    }

    /// Get the best bid (highest buy price)
    pub fn best_bid(&self) -> Option<Decimal> {
        self.bid_prices.first().copied()
    }

    /// Get the spread between best bid and ask
    pub fn spread(&self) -> Option<Decimal> {
        match (self.best_ask(), self.best_bid()) {
            (Some(ask), Some(bid)) => Some(ask - bid),
            _ => None,
        }
    }
}

/// Individual price tick from real-time feed
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tick {
    /// Timestamp of the tick
    pub time: String,
    /// Stock code
    pub code: String,
    /// Price at this tick (USD)
    pub price: Decimal,
    /// Price in Korean Won
    pub price_krw: i64,
    /// Volume traded at this tick
    pub volume: i64,
    /// Trade type indicator
    pub trade_type: String,
    /// Base price (USD)
    #[serde(default)]
    pub base: Decimal,
    /// Base price in Korean Won
    #[serde(default)]
    pub base_krw: i64,
    /// Cumulative volume for the day
    #[serde(default)]
    pub cumulative_volume: i64,
}

/// Price quote for a security
///
/// Standard quote format with price and change information.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// Stock symbol
    pub symbol: String,
    /// Current price
    pub price: Decimal,
    /// Price change from previous close
    pub change: Decimal,
    /// Percentage change
    pub change_percent: Decimal,
    /// Trading volume
    pub volume: u64,
    /// Timestamp of the quote
    pub timestamp: DateTime<Utc>,
}

impl Quote {
    /// Check if the price change is positive
    pub fn is_positive_change(&self) -> bool {
        self.change.is_sign_positive() && !self.change.is_zero()
    }

    /// Check if the price change is negative
    pub fn is_negative_change(&self) -> bool {
        self.change.is_sign_negative()
    }
}

/// OHLCV candle data for charting
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candle {
    /// Opening price
    pub open: Decimal,
    /// High price
    pub high: Decimal,
    /// Low price
    pub low: Decimal,
    /// Closing price
    pub close: Decimal,
    /// Volume
    pub volume: u64,
    /// Candle start time
    pub timestamp: DateTime<Utc>,
}

impl Candle {
    /// Check if this is a bullish (green) candle
    pub fn is_bullish(&self) -> bool {
        self.close > self.open
    }

    /// Check if this is a bearish (red) candle
    pub fn is_bearish(&self) -> bool {
        self.close < self.open
    }

    /// Get the candle body size (absolute difference between open and close)
    pub fn body_size(&self) -> Decimal {
        (self.close - self.open).abs()
    }

    /// Get the full range (high - low)
    pub fn range(&self) -> Decimal {
        self.high - self.low
    }
}

/// Price alert configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceAlert {
    /// Stock code
    pub stock_code: String,
    /// Target price
    pub target_price: Decimal,
    /// Alert direction (above or below)
    pub direction: AlertDirection,
    /// Whether the alert is active
    pub is_active: bool,
}

/// Direction for price alerts
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlertDirection {
    /// Alert when price goes above target
    Above,
    /// Alert when price goes below target
    Below,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quotes_result_deserialization() {
        let json = r#"{
            "close": 150.25,
            "closeKrw": 195325,
            "offerPrices": [150.30, 150.35, 150.40],
            "bidPrices": [150.20, 150.15, 150.10],
            "offerVolumes": [100, 200, 150],
            "bidVolumes": [120, 180, 250]
        }"#;

        let result: QuotesResult = serde_json::from_str(json).unwrap();
        assert_eq!(result.close, Decimal::new(15025, 2));
        assert_eq!(result.close_krw, 195325);
        assert_eq!(result.offer_prices.len(), 3);
        assert_eq!(result.bid_prices.len(), 3);
    }

    #[test]
    fn test_quotes_result_best_prices() {
        let quotes = QuotesResult {
            close: Decimal::new(15025, 2),
            close_krw: 195325,
            offer_prices: vec![
                Decimal::new(15030, 2),
                Decimal::new(15035, 2),
            ],
            bid_prices: vec![
                Decimal::new(15020, 2),
                Decimal::new(15015, 2),
            ],
            offer_volumes: vec![100, 200],
            bid_volumes: vec![120, 180],
            offer_prices_krw: vec![195390, 195455],
            bid_prices_krw: vec![195260, 195195],
            offer_volume: 300,
            bid_volume: 300,
        };

        assert_eq!(quotes.best_ask(), Some(Decimal::new(15030, 2)));
        assert_eq!(quotes.best_bid(), Some(Decimal::new(15020, 2)));
        assert_eq!(quotes.spread(), Some(Decimal::new(10, 2))); // 0.10
    }

    #[test]
    fn test_tick_deserialization() {
        let json = r#"{
            "time": "2024-12-30T10:30:00",
            "code": "AAPL",
            "price": 150.25,
            "priceKrw": 195325,
            "volume": 1000,
            "tradeType": "BUY"
        }"#;

        let tick: Tick = serde_json::from_str(json).unwrap();
        assert_eq!(tick.code, "AAPL");
        assert_eq!(tick.price, Decimal::new(15025, 2));
        assert_eq!(tick.price_krw, 195325);
        assert_eq!(tick.volume, 1000);
    }

    #[test]
    fn test_candle_analysis() {
        let bullish = Candle {
            open: Decimal::new(100, 0),
            high: Decimal::new(110, 0),
            low: Decimal::new(95, 0),
            close: Decimal::new(108, 0),
            volume: 10000,
            timestamp: Utc::now(),
        };

        assert!(bullish.is_bullish());
        assert!(!bullish.is_bearish());
        assert_eq!(bullish.body_size(), Decimal::new(8, 0));
        assert_eq!(bullish.range(), Decimal::new(15, 0));
    }
}
