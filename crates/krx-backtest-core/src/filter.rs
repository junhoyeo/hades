//! Universe filtering for stock selection
//!
//! Provides configurable filters for narrowing down the stock universe
//! based on market cap, trading volume, and listing age.

use serde::{Deserialize, Serialize};

/// Market type for filtering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarketType {
    #[default]
    All,
    Kospi,
    Kosdaq,
}

/// Universe filter configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniverseFilter {
    /// Filter to top N stocks by market cap (e.g., 500 = top 500)
    pub market_cap_top_n: Option<u32>,

    /// Minimum 20-day average trading value in KRW (e.g., 1_000_000_000 = 1B)
    pub min_avg_trading_value: Option<i64>,

    /// Minimum listing age in months (e.g., 13 = over 1 year)
    pub min_listing_months: Option<u32>,

    /// Market filter (KOSPI, KOSDAQ, or ALL)
    pub market: MarketType,
}

impl UniverseFilter {
    /// Create a new empty filter (no restrictions)
    pub fn new() -> Self {
        Self::default()
    }

    /// Conservative filter: Top 500, >1B KRW/day, >13 months
    pub fn conservative() -> Self {
        Self {
            market_cap_top_n: Some(500),
            min_avg_trading_value: Some(1_000_000_000), // 1B KRW = 10억
            min_listing_months: Some(13),
            market: MarketType::All,
        }
    }

    /// Moderate filter: Top 1000, >500M KRW/day, >6 months
    pub fn moderate() -> Self {
        Self {
            market_cap_top_n: Some(1000),
            min_avg_trading_value: Some(500_000_000), // 500M KRW = 5억
            min_listing_months: Some(6),
            market: MarketType::All,
        }
    }

    /// Aggressive filter: All stocks, >100M KRW/day, >3 months
    pub fn aggressive() -> Self {
        Self {
            market_cap_top_n: None,                   // No cap limit
            min_avg_trading_value: Some(100_000_000), // 100M KRW = 1억
            min_listing_months: Some(3),
            market: MarketType::All,
        }
    }

    /// Builder method: set market cap top N
    pub fn with_market_cap_top_n(mut self, n: u32) -> Self {
        self.market_cap_top_n = Some(n);
        self
    }

    /// Builder method: set minimum trading value
    pub fn with_min_trading_value(mut self, value: i64) -> Self {
        self.min_avg_trading_value = Some(value);
        self
    }

    /// Builder method: set minimum listing months
    pub fn with_min_listing_months(mut self, months: u32) -> Self {
        self.min_listing_months = Some(months);
        self
    }

    /// Builder method: set market type
    pub fn with_market(mut self, market: MarketType) -> Self {
        self.market = market;
        self
    }
}

/// Stock metrics required for filtering (imported from krx-data)
#[derive(Debug, Clone, Default)]
pub struct FilterableStock {
    pub symbol: String,
    pub market: MarketType,
    pub market_cap: Option<i64>,
    pub market_cap_rank: Option<i32>,
    pub avg_trading_value_20d: Option<i64>,
    pub listing_months: Option<u32>,
}

/// Apply universe filter to a list of stocks
///
/// Returns symbols that pass all filter criteria
pub fn apply_universe_filter(stocks: &[FilterableStock], filter: &UniverseFilter) -> Vec<String> {
    stocks
        .iter()
        .filter(|stock| {
            // Market filter
            if filter.market != MarketType::All && stock.market != filter.market {
                return false;
            }

            // Market cap rank filter
            if let Some(top_n) = filter.market_cap_top_n {
                match stock.market_cap_rank {
                    Some(rank) if rank <= top_n as i32 => {}
                    _ => return false,
                }
            }

            // Trading value filter
            if let Some(min_value) = filter.min_avg_trading_value {
                match stock.avg_trading_value_20d {
                    Some(value) if value >= min_value => {}
                    _ => return false,
                }
            }

            // Listing age filter
            if let Some(min_months) = filter.min_listing_months {
                match stock.listing_months {
                    Some(months) if months >= min_months => {}
                    _ => return false,
                }
            }

            true
        })
        .map(|stock| stock.symbol.clone())
        .collect()
}

/// Filter preset names for API
///
/// Note: Named `UniverseFilterPreset` to avoid collision with `strategy::FilterPreset`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UniverseFilterPreset {
    Conservative,
    Moderate,
    Aggressive,
    Custom,
}

impl UniverseFilterPreset {
    /// Convert preset to UniverseFilter
    pub fn to_filter(self) -> UniverseFilter {
        match self {
            UniverseFilterPreset::Conservative => UniverseFilter::conservative(),
            UniverseFilterPreset::Moderate => UniverseFilter::moderate(),
            UniverseFilterPreset::Aggressive => UniverseFilter::aggressive(),
            UniverseFilterPreset::Custom => UniverseFilter::new(),
        }
    }

    /// Korean name for display
    pub fn korean_name(&self) -> &'static str {
        match self {
            UniverseFilterPreset::Conservative => "보수적",
            UniverseFilterPreset::Moderate => "중립",
            UniverseFilterPreset::Aggressive => "공격적",
            UniverseFilterPreset::Custom => "사용자 정의",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_stock(
        symbol: &str,
        market: MarketType,
        rank: i32,
        trading_value: i64,
        months: u32,
    ) -> FilterableStock {
        FilterableStock {
            symbol: symbol.to_string(),
            market,
            market_cap: Some(rank as i64 * 1_000_000_000),
            market_cap_rank: Some(rank),
            avg_trading_value_20d: Some(trading_value),
            listing_months: Some(months),
        }
    }

    #[test]
    fn test_conservative_filter() {
        let filter = UniverseFilter::conservative();
        assert_eq!(filter.market_cap_top_n, Some(500));
        assert_eq!(filter.min_avg_trading_value, Some(1_000_000_000));
        assert_eq!(filter.min_listing_months, Some(13));
    }

    #[test]
    fn test_moderate_filter() {
        let filter = UniverseFilter::moderate();
        assert_eq!(filter.market_cap_top_n, Some(1000));
        assert_eq!(filter.min_avg_trading_value, Some(500_000_000));
        assert_eq!(filter.min_listing_months, Some(6));
    }

    #[test]
    fn test_aggressive_filter() {
        let filter = UniverseFilter::aggressive();
        assert_eq!(filter.market_cap_top_n, None);
        assert_eq!(filter.min_avg_trading_value, Some(100_000_000));
        assert_eq!(filter.min_listing_months, Some(3));
    }

    #[test]
    fn test_apply_filter_market_cap() {
        let stocks = vec![
            make_stock("A", MarketType::Kospi, 100, 2_000_000_000, 24),
            make_stock("B", MarketType::Kospi, 600, 2_000_000_000, 24), // Outside top 500
            make_stock("C", MarketType::Kospi, 500, 2_000_000_000, 24), // Exactly top 500
        ];

        let filter = UniverseFilter::conservative();
        let result = apply_universe_filter(&stocks, &filter);

        assert_eq!(result.len(), 2);
        assert!(result.contains(&"A".to_string()));
        assert!(result.contains(&"C".to_string()));
        assert!(!result.contains(&"B".to_string()));
    }

    #[test]
    fn test_apply_filter_trading_value() {
        let stocks = vec![
            make_stock("A", MarketType::Kospi, 100, 2_000_000_000, 24),
            make_stock("B", MarketType::Kospi, 100, 500_000_000, 24), // Below 1B
        ];

        let filter = UniverseFilter::conservative();
        let result = apply_universe_filter(&stocks, &filter);

        assert_eq!(result.len(), 1);
        assert!(result.contains(&"A".to_string()));
    }

    #[test]
    fn test_apply_filter_listing_age() {
        let stocks = vec![
            make_stock("A", MarketType::Kospi, 100, 2_000_000_000, 24),
            make_stock("B", MarketType::Kospi, 100, 2_000_000_000, 6), // Only 6 months
        ];

        let filter = UniverseFilter::conservative();
        let result = apply_universe_filter(&stocks, &filter);

        assert_eq!(result.len(), 1);
        assert!(result.contains(&"A".to_string()));
    }

    #[test]
    fn test_apply_filter_market_type() {
        let stocks = vec![
            make_stock("A", MarketType::Kospi, 100, 2_000_000_000, 24),
            make_stock("B", MarketType::Kosdaq, 100, 2_000_000_000, 24),
        ];

        let filter = UniverseFilter::conservative().with_market(MarketType::Kospi);
        let result = apply_universe_filter(&stocks, &filter);

        assert_eq!(result.len(), 1);
        assert!(result.contains(&"A".to_string()));
    }

    #[test]
    fn test_filter_preset_korean_names() {
        assert_eq!(UniverseFilterPreset::Conservative.korean_name(), "보수적");
        assert_eq!(UniverseFilterPreset::Moderate.korean_name(), "중립");
        assert_eq!(UniverseFilterPreset::Aggressive.korean_name(), "공격적");
    }

    #[test]
    fn test_filter_preset_to_filter() {
        let conservative = UniverseFilterPreset::Conservative.to_filter();
        assert_eq!(conservative.market_cap_top_n, Some(500));

        let moderate = UniverseFilterPreset::Moderate.to_filter();
        assert_eq!(moderate.market_cap_top_n, Some(1000));

        let aggressive = UniverseFilterPreset::Aggressive.to_filter();
        assert_eq!(aggressive.market_cap_top_n, None);

        let custom = UniverseFilterPreset::Custom.to_filter();
        assert_eq!(custom.market_cap_top_n, None);
        assert_eq!(custom.min_avg_trading_value, None);
    }

    #[test]
    fn test_builder_pattern() {
        let filter = UniverseFilter::new()
            .with_market_cap_top_n(200)
            .with_min_trading_value(2_000_000_000)
            .with_min_listing_months(24)
            .with_market(MarketType::Kosdaq);

        assert_eq!(filter.market_cap_top_n, Some(200));
        assert_eq!(filter.min_avg_trading_value, Some(2_000_000_000));
        assert_eq!(filter.min_listing_months, Some(24));
        assert_eq!(filter.market, MarketType::Kosdaq);
    }

    #[test]
    fn test_empty_filter_passes_all() {
        let stocks = vec![
            make_stock("A", MarketType::Kospi, 100, 100, 1),
            make_stock("B", MarketType::Kosdaq, 9999, 1, 0),
        ];

        let filter = UniverseFilter::new();
        let result = apply_universe_filter(&stocks, &filter);

        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_filter_with_missing_data() {
        let stocks = vec![
            FilterableStock {
                symbol: "A".to_string(),
                market: MarketType::Kospi,
                market_cap: None, // Missing market cap
                market_cap_rank: None,
                avg_trading_value_20d: Some(2_000_000_000),
                listing_months: Some(24),
            },
            make_stock("B", MarketType::Kospi, 100, 2_000_000_000, 24),
        ];

        let filter = UniverseFilter::conservative();
        let result = apply_universe_filter(&stocks, &filter);

        // A should be filtered out due to missing market cap rank
        assert_eq!(result.len(), 1);
        assert!(result.contains(&"B".to_string()));
    }

    #[test]
    fn test_market_type_serialization() {
        let market = MarketType::Kospi;
        let json = serde_json::to_string(&market).unwrap();
        assert_eq!(json, "\"kospi\"");

        let deserialized: MarketType = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, MarketType::Kospi);
    }

    #[test]
    fn test_universe_filter_serialization() {
        let filter = UniverseFilter::conservative();
        let json = serde_json::to_string(&filter).unwrap();
        let deserialized: UniverseFilter = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.market_cap_top_n, filter.market_cap_top_n);
        assert_eq!(
            deserialized.min_avg_trading_value,
            filter.min_avg_trading_value
        );
        assert_eq!(deserialized.min_listing_months, filter.min_listing_months);
        assert_eq!(deserialized.market, filter.market);
    }
}
