//! Relative Strength (상대강도) stock selection strategy.
//!
//! Scores stocks by their outperformance versus a benchmark return over a lookback window.

use krx_data::OHLCV;

/// Default lookback period for relative strength calculation (20 trading days)
pub const DEFAULT_RELATIVE_STRENGTH_LOOKBACK: usize = 20;

/// Calculate return over lookback period.
#[inline]
pub fn calculate_return(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if lookback == 0 || bars.len() < lookback {
        return None;
    }

    let recent = &bars[bars.len().saturating_sub(lookback)..];
    let start = recent.first()?.close as f64;
    let end = recent.last()?.close as f64;

    if start == 0.0 {
        return None;
    }

    Some((end - start) / start)
}

/// Score a stock by relative strength against a benchmark.
///
/// Score = stock_return - benchmark_return.
/// Higher is better (greater outperformance).
#[inline]
pub fn score_relative_strength(
    stock_bars: &[OHLCV],
    benchmark_bars: &[OHLCV],
    lookback: usize,
) -> Option<f64> {
    let stock_return = calculate_return(stock_bars, lookback)?;
    let benchmark_return = calculate_return(benchmark_bars, lookback)?;
    Some(stock_return - benchmark_return)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(day: i32, close: i64) -> OHLCV {
        OHLCV::new(day, close, close + 10, close - 10, close, 1_000)
    }

    #[test]
    fn test_calculate_return() {
        let bars = vec![
            bar(20250101, 100),
            bar(20250102, 105),
            bar(20250103, 110),
            bar(20250104, 115),
            bar(20250105, 120),
        ];

        let ret = calculate_return(&bars, 5).unwrap();
        assert!((ret - 0.20).abs() < 1e-10);
    }

    #[test]
    fn test_score_relative_strength_positive_outperformance() {
        let stock = vec![
            bar(20250101, 100),
            bar(20250102, 104),
            bar(20250103, 108),
            bar(20250104, 112),
            bar(20250105, 120),
        ];

        let benchmark = vec![
            bar(20250101, 100),
            bar(20250102, 101),
            bar(20250103, 102),
            bar(20250104, 103),
            bar(20250105, 105),
        ];

        let score = score_relative_strength(&stock, &benchmark, 5).unwrap();
        assert!(score > 0.0);
    }

    #[test]
    fn test_score_relative_strength_negative_outperformance() {
        let stock = vec![
            bar(20250101, 100),
            bar(20250102, 99),
            bar(20250103, 98),
            bar(20250104, 97),
            bar(20250105, 96),
        ];

        let benchmark = vec![
            bar(20250101, 100),
            bar(20250102, 102),
            bar(20250103, 104),
            bar(20250104, 106),
            bar(20250105, 108),
        ];

        let score = score_relative_strength(&stock, &benchmark, 5).unwrap();
        assert!(score < 0.0);
    }
}
