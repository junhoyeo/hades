# Advanced Backtesting Features

## Overview

Hades-2 provides advanced backtesting capabilities for Korean stocks (KOSPI/KOSDAQ) including universe filters, multiple selection methods, and ensemble strategies. This document covers the advanced configuration options available through the API.

## Universe Filters

Filter the stock universe before selection to focus on liquid, established stocks.

### Filter Presets

| Preset | Market Cap | Min Trading Value | Min Listing Age | Description |
|--------|------------|-------------------|-----------------|-------------|
| **Conservative** | Top 500 | ₩1B/day (10억원) | 13 months | High liquidity, established stocks only |
| **Moderate** | Top 1000 | ₩500M/day (5억원) | 6 months | Balance between liquidity and universe size |
| **Aggressive** | All | ₩100M/day (1억원) | 3 months | Maximum universe, minimal filtering |
| **Custom** | User-defined | User-defined | User-defined | Fully customizable parameters |

### Custom Filter Parameters

| Parameter | Description | Unit | Example |
|-----------|-------------|------|---------|
| `market_cap_top_n` | Filter to top N stocks by market cap | Count | `500` = top 500 |
| `min_avg_trading_value` | Minimum 20-day average daily trading value | 억원 (100M KRW) | `10` = 10억원/day |
| `min_listing_months` | Minimum months since IPO | Months | `13` = 13개월 이상 |

### Market Filter

| Value | Description |
|-------|-------------|
| `all` | Include all KOSPI and KOSDAQ stocks |
| `kospi` | KOSPI only (symbols starting with '0') |
| `kosdaq` | KOSDAQ only (symbols not starting with '0') |

## Selection Methods

### Available Methods

| Method | Description | Signal |
|--------|-------------|--------|
| **Momentum** | Ranks stocks by price momentum over lookback period | Higher price change = higher rank |
| **Volume Breakout** | Selects stocks with unusual volume activity | Last day volume / average volume ratio |
| **Foreign Flow** | Ranks by net foreign investor buying pressure (외국인 수급) | Higher net buying = higher rank |
| **Random** | Random selection for baseline comparison | Random score |

### Momentum

Calculates price change over the lookback period:
```
momentum = (end_close - start_close) / start_close
```

Lookback periods:
- Weekly rotation: 5 trading days
- Monthly rotation: 20 trading days

### Volume Breakout

Calculates volume breakout ratio:
```
ratio = last_day_volume / average_volume_over_lookback
```

Stocks with ratios significantly above 1.0 indicate unusual buying interest.

### Foreign Flow

Uses pre-computed foreign investor flow scores based on:
- Net buy volume (순매수량)
- Net buy value (순매수대금)

Configurable parameters:
- `lookback_days`: Number of days to aggregate flow data
- `metric`: `net_buy_volume` or `net_buy_value`
- `top_n`: Number of top stocks to select

## Ensemble Selection

Combine multiple selection methods with weighted scoring for multi-factor stock selection.

### How It Works

1. Each method scores all candidate stocks (normalized 0-100)
2. Scores are combined using weighted average
3. Top N stocks by combined score are selected

### Configuration

```json
{
  "type": "ensemble",
  "methods": [
    { "method": "momentum", "weight": 0.5 },
    { "method": "volume_breakout", "weight": 0.3 },
    { "method": "foreign_flow", "weight": 0.2, "params": { "lookback_days": 10 } }
  ]
}
```

### Weight Normalization

Weights are automatically normalized if they don't sum to 1.0:
- Input: `[0.3, 0.2]` (sum = 0.5)
- Normalized: `[0.6, 0.4]` (sum = 1.0)

### Validation Rules

- All weights must be positive (> 0)
- Method names must be valid: `momentum`, `volume_breakout`, `foreign_flow`, `random`
- Weights should sum to approximately 1.0 (±1% tolerance after normalization)

## Rotation Periods

| Period | Rebalance Frequency | Lookback Days | Use Case |
|--------|---------------------|---------------|----------|
| **Weekly** | Every Monday | 5 days | Active trading, faster rotation |
| **Monthly** | First trading day of month | 20 days | Lower turnover, reduced costs |

## Entry Methods

| Method | Description | Trigger |
|--------|-------------|---------|
| **Day1** | Enter on first day of period | Market open on rebalance day |
| **GapDown** | Wait for 2% gap down | Open price < 98% of previous close |

## API Reference

### Backtest Request

```json
{
  "market": "kospi",
  "filter_preset": "conservative",
  "rotation": "monthly",
  "selection": "momentum",
  "entry": "day1",
  "custom_filter": {
    "market_cap_top_n": 500,
    "min_avg_trading_value": 10,
    "min_listing_months": 13
  },
  "selection_config": {
    "type": "ensemble",
    "methods": [
      { "method": "momentum", "weight": 0.5 },
      { "method": "foreign_flow", "weight": 0.3 },
      { "method": "volume_breakout", "weight": 0.2 }
    ]
  }
}
```

### Field Reference

| Field | Required | Type | Values |
|-------|----------|------|--------|
| `market` | Yes | string | `all`, `kospi`, `kosdaq` |
| `filter_preset` | Yes | string | `conservative`, `moderate`, `aggressive`, `custom` |
| `rotation` | Yes | string | `weekly`, `monthly` |
| `selection` | Yes | string | `momentum`, `volume_breakout`, `foreign_flow`, `random` |
| `entry` | Yes | string | `day1`, `gapdown` |
| `custom_filter` | No | object | Custom filter parameters |
| `selection_config` | No | object | Single or ensemble selection config |

### Selection Config Types

**Single Method:**
```json
{
  "type": "single",
  "method": "momentum"
}
```

**Ensemble Method:**
```json
{
  "type": "ensemble",
  "methods": [
    { "method": "momentum", "weight": 0.6 },
    { "method": "volume_breakout", "weight": 0.4 }
  ]
}
```

### Response

```json
{
  "job_id": "uuid-string"
}
```

### WebSocket Progress Updates

Connect to `/ws/backtest/{job_id}` for real-time progress:

```json
{
  "type": "progress",
  "job_id": "uuid-string",
  "data": {
    "progress": 0.5,
    "message": "Processing period 2 of 4"
  }
}
```

## Transaction Costs

The backtesting engine accounts for realistic Korean market costs:

| Cost Type | Rate | Applied To |
|-----------|------|------------|
| Commission | 0.05% (5 bps) | Buy and Sell |
| Transaction Tax | 0.15% | Sell only |
| Slippage | 0.05% (5 bps) | Estimated market impact |

## Example Configurations

### Conservative Momentum Strategy

```json
{
  "market": "kospi",
  "filter_preset": "conservative",
  "rotation": "monthly",
  "selection": "momentum",
  "entry": "day1"
}
```

### Multi-Factor Ensemble with Custom Filters

```json
{
  "market": "all",
  "filter_preset": "custom",
  "rotation": "weekly",
  "selection": "momentum",
  "entry": "gapdown",
  "custom_filter": {
    "market_cap_top_n": 200,
    "min_avg_trading_value": 20,
    "min_listing_months": 24
  },
  "selection_config": {
    "type": "ensemble",
    "methods": [
      { "method": "momentum", "weight": 0.4 },
      { "method": "foreign_flow", "weight": 0.4, "params": { "lookback_days": 10 } },
      { "method": "volume_breakout", "weight": 0.2 }
    ]
  }
}
```

### KOSDAQ Small-Cap Strategy

```json
{
  "market": "kosdaq",
  "filter_preset": "aggressive",
  "rotation": "weekly",
  "selection": "volume_breakout",
  "entry": "day1"
}
```

## Best Practices

1. **Start with presets**: Use Conservative or Moderate presets before customizing
2. **Validate weights**: Ensure ensemble weights sum to 1.0 for predictable behavior
3. **Consider costs**: Weekly rotation incurs more transaction costs than monthly
4. **Test baselines**: Compare against Random selection to validate strategy alpha
5. **Use appropriate filters**: Higher liquidity filters reduce slippage risk

## Korean Market Considerations

- **Price Limits**: ±30% daily limits (since 2015-06-15)
- **Trading Days**: 252 days/year for annualization
- **Settlement**: T+2 settlement cycle
- **VI (Volatility Interruption)**: 3%/6% dynamic, 10% static thresholds
