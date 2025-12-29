//! Price service for fetching market data
//!
//! This service provides access to real-time price data from TossInvest.
//! All endpoints use the INFO API base URL (wts-info-api-dc3.tossinvest.com).

use serde::Serialize;

use crate::client::Client;
use crate::error::TossInvestError;
use crate::types::price::{QuotesResult, Tick};

#[derive(Serialize)]
struct TicksQuery {
    count: u32,
}

/// Service for price and market data operations
///
/// # Example
///
/// ```rust,ignore
/// use tossinvest::Client;
///
/// let client = Client::builder()
///     .with_cookie_jar(jar)
///     .build()?;
///
/// // Get quotes for a stock
/// let quotes = client.prices().quotes("AAPL").await?;
/// println!("Current price: {}", quotes.close);
/// println!("Best bid: {:?}", quotes.best_bid());
/// println!("Best ask: {:?}", quotes.best_ask());
///
/// // Get recent ticks
/// let ticks = client.prices().ticks("AAPL", 10).await?;
/// for tick in ticks {
///     println!("Price: {} at {}", tick.price, tick.time);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct PriceService {
    client: Client,
}

impl PriceService {
    /// Create a new price service
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Get current quotes for a stock
    ///
    /// Returns order book data including current price, bid/ask prices and volumes.
    ///
    /// # Arguments
    ///
    /// * `stock_code` - The stock code (e.g., "AAPL", "TSLA")
    ///
    /// # Returns
    ///
    /// Returns `QuotesResult` containing:
    /// - Current closing price (USD and KRW)
    /// - Order book with bid/ask prices and volumes
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let quotes = client.prices().quotes("AAPL").await?;
    /// println!("Price: ${}", quotes.close);
    /// if let Some(spread) = quotes.spread() {
    ///     println!("Spread: ${}", spread);
    /// }
    /// ```
    ///
    /// # API Endpoint
    ///
    /// `GET /api/v3/stock-prices/{stockCode}/quotes` (INFO API)
    pub async fn quotes(&self, stock_code: &str) -> Result<QuotesResult, TossInvestError> {
        let path = format!("/api/v3/stock-prices/{}/quotes", stock_code);
        self.client.get_info(&path).await
    }

    /// Get recent price ticks for a stock
    ///
    /// Returns recent trade tick data for a stock.
    ///
    /// # Arguments
    ///
    /// * `stock_code` - The stock code (e.g., "AAPL", "TSLA")
    /// * `count` - Number of ticks to retrieve
    ///
    /// # Returns
    ///
    /// Returns a `Vec<Tick>` with recent trade ticks, each containing:
    /// - Timestamp
    /// - Price (USD and KRW)
    /// - Volume
    /// - Trade type
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let ticks = client.prices().ticks("AAPL", 20).await?;
    /// for tick in &ticks {
    ///     println!("{}: ${} x {} shares", tick.time, tick.price, tick.volume);
    /// }
    /// ```
    ///
    /// # API Endpoint
    ///
    /// `GET /api/v2/stock-prices/{stockCode}/ticks?count={count}` (INFO API)
    pub async fn ticks(&self, stock_code: &str, count: u32) -> Result<Vec<Tick>, TossInvestError> {
        let path = format!("/api/v2/stock-prices/{}/ticks", stock_code);
        let query = TicksQuery { count };
        self.client.get_info_with_query(&path, &query).await
    }
}
