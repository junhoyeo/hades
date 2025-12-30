# Indicator Library for krx-backtest-core

**Created**: 2025-12-30 03:00:00  
**Status**: Proposed  
**Priority**: High

## Problem Statement

The monthly rotation backtest achieved +615% return with simple first-day entry. However, entry timing optimization could potentially improve returns or reduce risk. We need a library of technical indicators in Rust to enable more sophisticated trading strategies.

## Proposed Solution

Create an `indicators` module in `krx-backtest-core` with the following:

### Core Indicators to Implement

```rust
// crates/krx-backtest-core/src/indicators.rs

/// Relative Strength Index (RSI)
/// - Period: typically 14
/// - Returns: 0-100 value
/// - Overbought: > 70, Oversold: < 30
pub fn rsi(prices: &[f64], period: usize) -> Vec<f64>;

/// Simple Moving Average
pub fn sma(prices: &[f64], period: usize) -> Vec<f64>;

/// Exponential Moving Average
pub fn ema(prices: &[f64], period: usize) -> Vec<f64>;

/// MACD (Moving Average Convergence Divergence)
/// - Fast period: 12
/// - Slow period: 26
/// - Signal period: 9
pub fn macd(prices: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>); // (macd_line, signal, histogram)

/// Bollinger Bands
pub fn bollinger_bands(prices: &[f64], period: usize, num_std: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>); // (upper, middle, lower)

/// Average True Range (ATR) for volatility
pub fn atr(high: &[f64], low: &[f64], close: &[f64], period: usize) -> Vec<f64>;

/// Volume-weighted Average Price (VWAP)
pub fn vwap(high: &[f64], low: &[f64], close: &[f64], volume: &[f64]) -> Vec<f64>;
```

### Signal Generation

```rust
/// Generate trading signals from indicators
pub enum Signal {
    Buy { strength: f64 },    // strength 0.0-1.0
    Sell { strength: f64 },
    Hold,
}

/// RSI-based signal generator
pub fn rsi_signal(rsi_values: &[f64], oversold: f64, overbought: f64) -> Vec<Signal>;

/// MACD crossover signal generator
pub fn macd_crossover_signal(macd_line: &[f64], signal_line: &[f64]) -> Vec<Signal>;

/// Multi-indicator consensus
pub fn consensus_signal(signals: &[Vec<Signal>]) -> Vec<Signal>;
```

## Implementation Approach

1. **Rolling Window Utilities**
   - Create generic rolling window iterator
   - Reuse for SMA, EMA, RSI, ATR

2. **Vectorized Operations**
   - Use ndarray for batch calculations
   - Parallel computation with rayon for large datasets

3. **SIMD Optimization** (future)
   - Use packed_simd for critical paths
   - Benchmark before/after

## Code Snippet: RSI Implementation

```rust
/// Calculate RSI (Relative Strength Index)
/// 
/// # Arguments
/// * `prices` - Slice of closing prices
/// * `period` - Lookback period (typically 14)
/// 
/// # Returns
/// * Vec<f64> - RSI values (0-100), with NaN for first `period` values
pub fn rsi(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.len() < period + 1 {
        return vec![f64::NAN; prices.len()];
    }
    
    let mut result = vec![f64::NAN; period];
    
    // Calculate price changes
    let changes: Vec<f64> = prices.windows(2)
        .map(|w| w[1] - w[0])
        .collect();
    
    // Initial average gain/loss
    let (mut avg_gain, mut avg_loss) = changes[..period]
        .iter()
        .fold((0.0, 0.0), |(g, l), &c| {
            if c > 0.0 { (g + c, l) } else { (g, l - c) }
        });
    
    avg_gain /= period as f64;
    avg_loss /= period as f64;
    
    // First RSI value
    let rs = if avg_loss == 0.0 { 100.0 } else { avg_gain / avg_loss };
    result.push(100.0 - 100.0 / (1.0 + rs));
    
    // Subsequent values using smoothed average
    for i in period..changes.len() {
        let change = changes[i];
        let (gain, loss) = if change > 0.0 { (change, 0.0) } else { (0.0, -change) };
        
        avg_gain = (avg_gain * (period - 1) as f64 + gain) / period as f64;
        avg_loss = (avg_loss * (period - 1) as f64 + loss) / period as f64;
        
        let rs = if avg_loss == 0.0 { 100.0 } else { avg_gain / avg_loss };
        result.push(100.0 - 100.0 / (1.0 + rs));
    }
    
    result
}
```

## Testing Strategy

1. **Unit Tests**: Known input/output pairs
2. **Property Tests**: RSI always 0-100, SMA always between min/max
3. **Reference Tests**: Compare with pandas-ta or ta-lib output
4. **Performance Benchmarks**: Criterion benchmarks for 10K+ data points

## Dependencies

- `ndarray` (already in Cargo.toml)
- `rayon` (already in Cargo.toml)
- No new dependencies needed

## Integration with Monthly Rotation

```rust
// In monthly_rotation.rs
use krx_backtest_core::indicators::{rsi, rsi_signal, Signal};

fn execute_rsi_strategy(bars: &[OHLCV], period: &RotationPeriod, capital: i64) -> MonthResult {
    let closes: Vec<f64> = bars.iter().map(|b| b.close as f64).collect();
    let rsi_values = rsi(&closes, 14);
    let signals = rsi_signal(&rsi_values, 30.0, 70.0);
    
    // Find first buy signal in the month
    let entry_idx = signals.iter().position(|s| matches!(s, Signal::Buy { .. }));
    
    // ... execute trade at entry_idx or fallback to first day
}
```

## Success Criteria

- [ ] RSI matches pandas-ta output within 0.01%
- [ ] SMA/EMA calculations verified
- [ ] MACD histogram matches reference
- [ ] Benchmark: 10K prices in < 1ms
- [ ] All indicators work with OHLCV struct

## Related Ideas

- entry-exit-optimization-20251230-025500.md
- monthly-rotation-backtest-20251230-024800.md
