//! Stock metrics calculation for universe filtering
//!
//! Calculates market cap rank, average trading value, and listing age
//! for use in advanced stock filtering.

use crate::ohlcv::OHLCV;
use crate::StockMetrics;

/// Calculate N-day average trading value from OHLCV data
///
/// Trading value = close * volume for each day
/// Returns the average in KRW
///
/// # Arguments
///
/// * `bars` - Slice of OHLCV bars (should be sorted by date ascending)
/// * `days` - Number of recent days to average (e.g., 20 for 20-day average)
///
/// # Returns
///
/// * `Some(average)` - Average trading value in KRW
/// * `None` - If bars is empty
///
/// # Examples
///
/// ```
/// use krx_data::{OHLCV, calculate_avg_trading_value};
///
/// let bars = vec![
///     OHLCV::new(20241201, 10000, 10000, 10000, 10000, 1000).with_amount(10_000_000),
///     OHLCV::new(20241202, 10000, 10000, 10000, 10000, 2000).with_amount(20_000_000),
///     OHLCV::new(20241203, 10000, 10000, 10000, 10000, 3000).with_amount(30_000_000),
/// ];
///
/// let avg = calculate_avg_trading_value(&bars, 20).unwrap();
/// assert_eq!(avg, 20_000_000); // (10M + 20M + 30M) / 3
/// ```
pub fn calculate_avg_trading_value(bars: &[OHLCV], days: usize) -> Option<i64> {
    if bars.is_empty() {
        return None;
    }

    // Take the last N days (bars should be sorted by date ascending)
    let recent_bars: Vec<_> = bars.iter().rev().take(days).collect();

    if recent_bars.is_empty() {
        return None;
    }

    let total_value: i64 = recent_bars
        .iter()
        .map(|bar| bar.close * bar.volume)
        .sum();

    Some(total_value / recent_bars.len() as i64)
}

/// Calculate listing age in months from first available OHLCV date
///
/// Uses the first date in OHLCV data as a proxy for listing date
///
/// # Arguments
///
/// * `bars` - Slice of OHLCV bars
/// * `reference_date` - Date to calculate age from, in YYYYMMDD format (e.g., 20250101)
///
/// # Returns
///
/// * `Some(months)` - Number of months since first available data
/// * `None` - If bars is empty
///
/// # Examples
///
/// ```
/// use krx_data::{OHLCV, calculate_listing_age};
///
/// let bars = vec![
///     OHLCV::new(20230101, 10000, 10000, 10000, 10000, 1000),
///     OHLCV::new(20240601, 10000, 10000, 10000, 10000, 1000),
/// ];
///
/// let age = calculate_listing_age(&bars, 20250101).unwrap();
/// assert_eq!(age, 24); // 2 years = 24 months
/// ```
pub fn calculate_listing_age(bars: &[OHLCV], reference_date: i32) -> Option<u32> {
    if bars.is_empty() {
        return None;
    }

    // Find the earliest date in the data
    let first_date = bars.iter().map(|b| b.date).min()?;

    // Calculate months between first_date and reference_date
    let first_year = first_date / 10000;
    let first_month = (first_date / 100) % 100;

    let ref_year = reference_date / 10000;
    let ref_month = (reference_date / 100) % 100;

    let months = (ref_year - first_year) * 12 + (ref_month - first_month);

    Some(months.max(0) as u32)
}

/// Calculate market cap rank for a list of stocks
///
/// Requires market_cap to be pre-populated in StockMetrics.
/// Sorts stocks by market cap descending and assigns ranks (1 = highest market cap).
///
/// # Arguments
///
/// * `stocks` - Vector of StockMetrics with market_cap populated
///
/// # Returns
///
/// The same vector with market_cap_rank filled in, sorted by market cap descending
///
/// # Examples
///
/// ```
/// use krx_data::{StockMetrics, calculate_market_cap_ranks};
///
/// let stocks = vec![
///     StockMetrics { symbol: "A".into(), market_cap: Some(100), ..Default::default() },
///     StockMetrics { symbol: "B".into(), market_cap: Some(300), ..Default::default() },
///     StockMetrics { symbol: "C".into(), market_cap: Some(200), ..Default::default() },
/// ];
///
/// let ranked = calculate_market_cap_ranks(stocks);
///
/// assert_eq!(ranked[0].symbol, "B"); // Highest cap
/// assert_eq!(ranked[0].market_cap_rank, Some(1));
/// assert_eq!(ranked[1].symbol, "C");
/// assert_eq!(ranked[1].market_cap_rank, Some(2));
/// assert_eq!(ranked[2].symbol, "A"); // Lowest cap
/// assert_eq!(ranked[2].market_cap_rank, Some(3));
/// ```
pub fn calculate_market_cap_ranks(mut stocks: Vec<StockMetrics>) -> Vec<StockMetrics> {
    // Sort by market cap descending (highest first)
    stocks.sort_by(|a, b| {
        let cap_a = a.market_cap.unwrap_or(0);
        let cap_b = b.market_cap.unwrap_or(0);
        cap_b.cmp(&cap_a)
    });

    // Assign ranks (1 = highest market cap)
    for (idx, stock) in stocks.iter_mut().enumerate() {
        if stock.market_cap.is_some() {
            stock.market_cap_rank = Some((idx + 1) as i32);
        }
    }

    stocks
}

/// Build StockMetrics from OHLCV data for a single stock
///
/// Creates a StockMetrics struct with calculated values from OHLCV data.
/// Note: market_cap, shares_outstanding, and market_cap_rank require external data.
///
/// # Arguments
///
/// * `symbol` - Stock symbol (e.g., "005930")
/// * `bars` - OHLCV data for the stock
/// * `reference_date` - Reference date in YYYYMMDD format for calculating listing age
///
/// # Returns
///
/// StockMetrics with avg_trading_value_20d and listing_date populated
///
/// # Examples
///
/// ```
/// use krx_data::{OHLCV, build_stock_metrics};
///
/// let bars = vec![
///     OHLCV::new(20241201, 10000, 10000, 10000, 10000, 1000),
///     OHLCV::new(20241202, 10000, 10000, 10000, 10000, 2000),
/// ];
///
/// let metrics = build_stock_metrics("005930", &bars, 20250101);
/// assert_eq!(metrics.symbol, "005930");
/// assert!(metrics.avg_trading_value_20d.is_some());
/// assert_eq!(metrics.listing_date, Some(20241201));
/// ```
pub fn build_stock_metrics(symbol: &str, bars: &[OHLCV], _reference_date: i32) -> StockMetrics {
    StockMetrics {
        symbol: symbol.to_string(),
        market_cap: None,              // Requires external data
        shares_outstanding: None,      // Requires external data
        avg_trading_value_20d: calculate_avg_trading_value(bars, 20),
        listing_date: bars.iter().map(|b| b.date).min(),
        market_cap_rank: None,         // Set after ranking all stocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_bar(date: i32, close: i64, volume: i64) -> OHLCV {
        OHLCV::new(date, close, close, close, close, volume)
    }

    // ==========================================================================
    // Average Trading Value Tests
    // ==========================================================================

    #[test]
    fn test_avg_trading_value_basic() {
        let bars = vec![
            make_bar(20241201, 10000, 1000),  // 10M
            make_bar(20241202, 10000, 2000),  // 20M
            make_bar(20241203, 10000, 3000),  // 30M
        ];

        let avg = calculate_avg_trading_value(&bars, 20).unwrap();
        assert_eq!(avg, 20_000_000); // (10M + 20M + 30M) / 3
    }

    #[test]
    fn test_avg_trading_value_empty_bars() {
        let bars: Vec<OHLCV> = vec![];
        assert!(calculate_avg_trading_value(&bars, 20).is_none());
    }

    #[test]
    fn test_avg_trading_value_single_bar() {
        let bars = vec![make_bar(20241201, 50000, 1000)]; // 50M

        let avg = calculate_avg_trading_value(&bars, 20).unwrap();
        assert_eq!(avg, 50_000_000);
    }

    #[test]
    fn test_avg_trading_value_limited_days() {
        // Only take last 2 days
        let bars = vec![
            make_bar(20241201, 10000, 1000),  // 10M - should be excluded
            make_bar(20241202, 10000, 2000),  // 20M - included
            make_bar(20241203, 10000, 3000),  // 30M - included
        ];

        let avg = calculate_avg_trading_value(&bars, 2).unwrap();
        assert_eq!(avg, 25_000_000); // (20M + 30M) / 2
    }

    #[test]
    fn test_avg_trading_value_more_days_than_bars() {
        let bars = vec![
            make_bar(20241201, 10000, 1000),  // 10M
            make_bar(20241202, 10000, 2000),  // 20M
        ];

        let avg = calculate_avg_trading_value(&bars, 100).unwrap();
        assert_eq!(avg, 15_000_000); // (10M + 20M) / 2
    }

    // ==========================================================================
    // Listing Age Tests
    // ==========================================================================

    #[test]
    fn test_listing_age_two_years() {
        let bars = vec![
            make_bar(20230101, 10000, 1000),
            make_bar(20240601, 10000, 1000),
        ];

        let age = calculate_listing_age(&bars, 20250101).unwrap();
        assert_eq!(age, 24); // 2 years = 24 months
    }

    #[test]
    fn test_listing_age_empty_bars() {
        let bars: Vec<OHLCV> = vec![];
        assert!(calculate_listing_age(&bars, 20250101).is_none());
    }

    #[test]
    fn test_listing_age_single_month() {
        let bars = vec![make_bar(20241201, 10000, 1000)];

        let age = calculate_listing_age(&bars, 20250101).unwrap();
        assert_eq!(age, 1); // 1 month
    }

    #[test]
    fn test_listing_age_same_month() {
        let bars = vec![make_bar(20250101, 10000, 1000)];

        let age = calculate_listing_age(&bars, 20250115).unwrap();
        assert_eq!(age, 0); // 0 months (same month)
    }

    #[test]
    fn test_listing_age_unsorted_bars() {
        // Should find minimum date even if unsorted
        let bars = vec![
            make_bar(20240601, 10000, 1000),
            make_bar(20230101, 10000, 1000),  // Earlier date
            make_bar(20240301, 10000, 1000),
        ];

        let age = calculate_listing_age(&bars, 20250101).unwrap();
        assert_eq!(age, 24); // Uses 20230101 as first date
    }

    #[test]
    fn test_listing_age_reference_before_first() {
        // Reference date before first bar date should return 0
        let bars = vec![make_bar(20250601, 10000, 1000)];

        let age = calculate_listing_age(&bars, 20250101).unwrap();
        assert_eq!(age, 0); // max(0, negative) = 0
    }

    // ==========================================================================
    // Market Cap Rank Tests
    // ==========================================================================

    #[test]
    fn test_market_cap_ranks_basic() {
        let stocks = vec![
            StockMetrics {
                symbol: "A".into(),
                market_cap: Some(100),
                ..Default::default()
            },
            StockMetrics {
                symbol: "B".into(),
                market_cap: Some(300),
                ..Default::default()
            },
            StockMetrics {
                symbol: "C".into(),
                market_cap: Some(200),
                ..Default::default()
            },
        ];

        let ranked = calculate_market_cap_ranks(stocks);

        assert_eq!(ranked[0].symbol, "B"); // Highest cap
        assert_eq!(ranked[0].market_cap_rank, Some(1));
        assert_eq!(ranked[1].symbol, "C");
        assert_eq!(ranked[1].market_cap_rank, Some(2));
        assert_eq!(ranked[2].symbol, "A"); // Lowest cap
        assert_eq!(ranked[2].market_cap_rank, Some(3));
    }

    #[test]
    fn test_market_cap_ranks_empty() {
        let stocks: Vec<StockMetrics> = vec![];
        let ranked = calculate_market_cap_ranks(stocks);
        assert!(ranked.is_empty());
    }

    #[test]
    fn test_market_cap_ranks_single() {
        let stocks = vec![StockMetrics {
            symbol: "A".into(),
            market_cap: Some(1000),
            ..Default::default()
        }];

        let ranked = calculate_market_cap_ranks(stocks);

        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].market_cap_rank, Some(1));
    }

    #[test]
    fn test_market_cap_ranks_with_none() {
        let stocks = vec![
            StockMetrics {
                symbol: "A".into(),
                market_cap: Some(100),
                ..Default::default()
            },
            StockMetrics {
                symbol: "B".into(),
                market_cap: None, // No market cap
                ..Default::default()
            },
            StockMetrics {
                symbol: "C".into(),
                market_cap: Some(200),
                ..Default::default()
            },
        ];

        let ranked = calculate_market_cap_ranks(stocks);

        // B should be last (None treated as 0)
        assert_eq!(ranked[0].symbol, "C"); // 200
        assert_eq!(ranked[0].market_cap_rank, Some(1));
        assert_eq!(ranked[1].symbol, "A"); // 100
        assert_eq!(ranked[1].market_cap_rank, Some(2));
        assert_eq!(ranked[2].symbol, "B"); // None
        assert!(ranked[2].market_cap_rank.is_none()); // No rank for None
    }

    #[test]
    fn test_market_cap_ranks_equal_caps() {
        let stocks = vec![
            StockMetrics {
                symbol: "A".into(),
                market_cap: Some(100),
                ..Default::default()
            },
            StockMetrics {
                symbol: "B".into(),
                market_cap: Some(100), // Same as A
                ..Default::default()
            },
        ];

        let ranked = calculate_market_cap_ranks(stocks);

        // Both should have ranks (1, 2) based on stable sort order
        assert!(ranked[0].market_cap_rank == Some(1));
        assert!(ranked[1].market_cap_rank == Some(2));
    }

    // ==========================================================================
    // Build Stock Metrics Tests
    // ==========================================================================

    #[test]
    fn test_build_stock_metrics_basic() {
        let bars = vec![
            make_bar(20241201, 10000, 1000),
            make_bar(20241202, 10000, 2000),
        ];

        let metrics = build_stock_metrics("005930", &bars, 20250101);

        assert_eq!(metrics.symbol, "005930");
        assert!(metrics.avg_trading_value_20d.is_some());
        assert_eq!(metrics.listing_date, Some(20241201));
        assert!(metrics.market_cap.is_none()); // Requires external data
        assert!(metrics.market_cap_rank.is_none()); // Set after ranking
    }

    #[test]
    fn test_build_stock_metrics_empty_bars() {
        let bars: Vec<OHLCV> = vec![];

        let metrics = build_stock_metrics("005930", &bars, 20250101);

        assert_eq!(metrics.symbol, "005930");
        assert!(metrics.avg_trading_value_20d.is_none());
        assert!(metrics.listing_date.is_none());
    }

    // ==========================================================================
    // Real-World Example Tests
    // ==========================================================================

    #[test]
    fn test_samsung_example() {
        // Samsung Electronics hypothetical data
        let bars: Vec<OHLCV> = (1..=20)
            .map(|day| {
                OHLCV::new(
                    20241200 + day,
                    70000,
                    71000,
                    69000,
                    70000,
                    15_000_000, // 15M shares
                )
            })
            .collect();

        let avg = calculate_avg_trading_value(&bars, 20).unwrap();
        // close * volume = 70000 * 15000000 = 1,050,000,000,000 (1.05조원)
        assert_eq!(avg, 1_050_000_000_000);
    }

    #[test]
    fn test_small_cap_example() {
        // Small cap stock with lower volume
        let bars: Vec<OHLCV> = (1..=10)
            .map(|day| {
                OHLCV::new(
                    20241200 + day,
                    5000,
                    5500,
                    4500,
                    5000,
                    100_000, // 100K shares
                )
            })
            .collect();

        let avg = calculate_avg_trading_value(&bars, 20).unwrap();
        // close * volume = 5000 * 100000 = 500,000,000 (5억원)
        assert_eq!(avg, 500_000_000);
    }
}
