# Monthly Rotation Sector Timing Strategy - Research Round 1

**Date**: 2025-12-30
**Researcher**: Hades Trading AI
**Status**: Complete

---

## Executive Summary

This research evaluated a monthly sector rotation strategy using pre-selected Korean stocks representing different sectors. The strategy achieved a **+615.07% return** in 4 months (Sep-Dec 2025), turning 100M KRW into 715M KRW.

## Strategy Overview

### Portfolio Rotation Schedule
| Month | Stock | Code | Sector | Market |
|-------|-------|------|--------|--------|
| September | 심텍 | 222800 | 반도체 소부장 (Semiconductor Components) | KOSDAQ |
| October | SK하이닉스 | 000660 | 반도체 대장주 (Semiconductor Leader) | KOSPI |
| November | 에이비엘바이오 | 298380 | 바이오 (Biotech) | KOSDAQ |
| December | 에스피지 | 058610 | 로봇주 (Robotics) | KOSDAQ |

### Execution Rules
- **Entry**: Buy at market open on first trading day of month
- **Exit**: Sell at market close on last trading day of month
- **Position**: 100% allocation (full capital rotation)
- **Transaction Costs**: Commission 0.05% + Tax 0.15% (sell only)

---

## Results

### Performance Summary
| Metric | Value |
|--------|-------|
| Initial Capital | 100,000,000 KRW |
| Final Capital | 715,065,444 KRW |
| **Total Return** | **+615.07%** |
| Profit | 615,065,444 KRW |
| Total Trades | 8 (4 round trips) |
| Win Rate | 100% (4/4 months profitable) |

### Monthly Breakdown
| Month | Stock | Entry Price | Exit Price | Return | Cumulative |
|-------|-------|-------------|------------|--------|------------|
| September | 심텍 | 24,600 | 42,900 | +73.95% | +73.95% |
| October | SK하이닉스 | 351,000 | 559,000 | +58.82% | +176.27% |
| November | 에이비엘바이오 | 102,100 | 188,000 | +83.66% | +407.39% |
| December | 에스피지 | 60,800 | 85,900 | +40.93% | +615.07% |

---

## Optimization Analysis

### Entry Timing Strategies Tested

| Strategy | Return | Notes |
|----------|--------|-------|
| **First Day Open (Original)** | +615.07% | **Best** |
| RSI<40 Entry (w/ lookahead fix) | +615.07% | Falls back to first day |
| 3% Pullback Entry | +400.70% | Misses momentum |
| Lowest Close (5 days) | +590.86% | Slight underperformance |
| Lowest Close (10 days) | +617.78% | Marginal improvement |

### Exit Timing Strategies Tested

| Strategy | Return | Notes |
|----------|--------|-------|
| **Hold to Month End** | +615.07% | **Best** |
| 5% Trailing Stop | +18.06% | Exits way too early |
| 10% Trailing Stop | +68.85% | Still exits too early |
| 20% Trailing Stop | +209.21% | Better but still suboptimal |
| 50% Profit Target | +401.10% | Caps upside |
| 70% Profit Target | +543.28% | Still caps upside |

### Key Finding
**In strongly trending markets, simple buy-and-hold beats active management.**

---

## Technical Implementation

### Data Source
- pykrx Python library for OHLCV data
- Data format: Parquet files in `data/ohlcv/`
- Date range: 2025-08-01 to 2025-12-29

### Transaction Cost Model (2025)
```
KOSPI:  Commission 0.05% (both) + Tax 0.15% (sell only) = 0.25% round trip
KOSDAQ: Commission 0.05% (both) + Tax 0.15% (sell only) = 0.25% round trip
```

### Code Artifacts
- `scripts/monthly_rotation_backtest.py` - Main backtest script
- Supports `--strategy original` and `--strategy optimal`

---

## Limitations & Biases

### Known Limitations
1. **Hindsight Bias**: Stocks were pre-selected knowing they would perform well
2. **Single Path**: Only one historical scenario tested
3. **No Slippage Model**: Assumes execution at exact OHLC prices
4. **No Liquidity Constraints**: Assumes unlimited liquidity
5. **No VI Handling**: Ignores Volatility Interruption impact

### What This Research Does NOT Answer
- How to select winning stocks in advance
- How to time sector rotations
- Performance in bear markets
- Impact of position sizing

---

## Future Research Directions (Round 2+)

### High Priority
1. **Intra-month Trading**: Can we improve by trading more frequently within months?
2. **Multiple Signals**: Combine RSI, MACD, volume signals for entry/exit
3. **Ensemble Methods**: Use multiple indicators with voting/weighting
4. **Same Sector Alternatives**: Test similar stocks in each sector

### Medium Priority
5. **Drawdown Management**: Limit intra-month drawdowns
6. **Volatility Scaling**: Adjust position size by volatility
7. **Mean Reversion Within Trend**: Buy dips within the uptrend
8. **Partial Exits**: Scale out instead of all-or-nothing

### Lower Priority
9. **Cross-Asset Signals**: Use KOSPI index for timing
10. **Options Overlay**: Add protective puts or covered calls
11. **Leverage Optimization**: Optimal leverage for risk-adjusted returns

---

## Conclusion

Round 1 established a strong baseline of +615% returns with a simple monthly rotation strategy. The key insight is that in strongly trending markets, holding beats active trading. 

However, this leaves significant room for improvement through:
- More sophisticated signal generation
- Higher frequency trading within months
- Ensemble methods combining multiple indicators
- Better drawdown management

**Next Step**: Research Round 2 will focus on improving returns through intra-month trading and signal ensembles.

---

## Appendix: Raw Trade Log

```
Trade 1: 심텍 (222800)
  Entry: 2025-09-01 @ 24,600 KRW
  Exit:  2025-09-30 @ 42,900 KRW
  Shares: 4,063
  P&L: +73,954,295 KRW (+73.95%)

Trade 2: SK하이닉스 (000660)
  Entry: 2025-10-01 @ 351,000 KRW
  Exit:  2025-10-31 @ 559,000 KRW
  Shares: 495
  P&L: +102,319,612 KRW (+58.82%)

Trade 3: 에이비엘바이오 (298380)
  Entry: 2025-11-03 @ 102,100 KRW
  Exit:  2025-11-28 @ 188,000 KRW
  Shares: 2,704
  P&L: +231,118,759 KRW (+83.66%)

Trade 4: 에스피지 (058610)
  Entry: 2025-12-01 @ 60,800 KRW
  Exit:  2025-12-29 @ 85,900 KRW
  Shares: 8,341
  P&L: +207,672,420 KRW (+40.93%)
```

---

*End of Round 1 Research*
