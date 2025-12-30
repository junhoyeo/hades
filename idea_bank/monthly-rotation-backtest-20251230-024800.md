# Monthly Rotation Strategy Backtest

**Created**: 2025-12-30 02:48:00
**Status**: Complete

## Strategy Overview

**Capital**: 100,000,000 KRW (1억원)
**Period**: 2025-09-01 to 2025-12-29
**Strategy**: Monthly sector rotation with full position allocation

### Monthly Allocations
| Month | Stock | Korean Name | Code | Sector |
|-------|-------|-------------|------|--------|
| September | 심텍 | Simtech | 222800 | 반도체 소부장 (Semiconductor Components) |
| October | SK하이닉스 | SK Hynix | 000660 | 반도체 대장주 (Semiconductor Leader) |
| November | 에이비엘바이오 | ABL Bio | 298380 | 바이오 (Biotech) |
| December | 에스피지 | SPG | 058610 | 로봇주 (Robotics) |

## Implementation Plan

### Phase 1: First Evaluation Cycle (Simple Monthly Rotation)
1. Buy at market open on first trading day of each month
2. Sell at market close on last trading day of each month
3. Roll full position to next month's target stock

### Phase 2: Entry Point Optimization
- **Pullback Detection**: Enter when price dips 3-5% below recent high
- **Moving Average Signals**: Wait for price above 5-day MA before entry
- **Volume Confirmation**: Require volume spike for entry validation
- **Multiple Entry Points**: Scale in with 3-4 smaller entries instead of all-in

### Phase 3: Exit Optimization
- **Trailing Stop Loss**: 7-10% trailing stop
- **Take Profit Levels**: Scale out at 10%, 20% gains
- **Momentum Divergence**: Exit on RSI/MACD divergence

## Data Requirements
- OHLCV data for: 222800, 000660, 298380, [SPG code TBD]
- Date range: 2025-08-01 to 2025-12-29 (include August for lookback)

## Technical Indicators to Research
1. **RSI (Relative Strength Index)** - Overbought/oversold detection
2. **MACD** - Trend and momentum
3. **Bollinger Bands** - Volatility-based entry/exit
4. **Volume Profile** - Key price levels

## Risk Management
- **Max Position Size**: 100% (aggressive single-stock focus)
- **Stop Loss**: -10% per trade (subject to optimization)
- **KRX Price Limits**: ±30% daily limits (built into Hades)
- **Transaction Costs**: 0.15% tax + 0.05% commission (2025 rates)

## Expected Outputs
1. Total return (%)
2. Sharpe ratio
3. Max drawdown
4. Monthly P&L breakdown
5. Trade log with entry/exit prices

## Ideas for Future Improvement
- Add sector ETF correlation analysis
- Implement mean reversion signals within holding period
- Research optimal entry timing within month (first week vs spread)
- Consider partial rotation (keep some position in winners)
- Add fundamental filters (earnings dates, news events)

---

---

## FIRST EVALUATION RESULTS ✅

**Date**: 2025-12-30
**Status**: COMPLETE

### Summary
| Metric | Value |
|--------|-------|
| Initial Capital | 100,000,000 KRW |
| Final Capital | 715,065,086 KRW |
| **Total Return** | **+615.07%** |
| Profit/Loss | +615,065,086 KRW |
| Total Trades | 8 |

### Monthly Performance
| Month | Stock | Entry | Exit | Return | Cumulative |
|-------|-------|-------|------|--------|------------|
| Sep | 심텍 | 24,600 | 42,900 | +73.95% | +73.95% |
| Oct | SK하이닉스 | 351,000 | 559,000 | +58.82% | +176.27% |
| Nov | 에이비엘바이오 | 102,100 | 188,000 | +83.66% | +407.39% |
| Dec | 에스피지 | 60,800 | 85,900 | +40.93% | **+615.07%** |

### Key Observations
1. **All months positive** - Every single monthly rotation was profitable
2. **November best month** - ABL Bio gave +83.66% return (biotech sector rally)
3. **Transaction costs minimal** - Total ~0.20% per round trip didn't impact much
4. **Stock selection was key** - Picked right sectors at right times

---

## Execution Notes

### Stock Symbol Verification (CONFIRMED)
```bash
# Download data for specific symbols - ALL CODES VERIFIED
python scripts/sync_krx_data.py --symbols 222800,000660,298380,058610 --start 20250801

# Stock codes:
# 222800 - 심텍 (Simtech) - KOSDAQ - Semiconductor Components
# 000660 - SK하이닉스 (SK Hynix) - KOSPI - Semiconductor Leader
# 298380 - 에이비엘바이오 (ABL Bio) - KOSDAQ - Biotech
# 058610 - 에스피지 (SPG) - KOSDAQ - Robotics/Motors
```

### Backtest Command (to be implemented)
```bash
# Run monthly rotation backtest (future script)
cargo run --release --bin monthly_rotation -- \
  --start 20250901 \
  --end 20251229 \
  --initial-capital 100000000
```
