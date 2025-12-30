# Monthly Rotation Sector Timing Strategy - Research Round 2

**Date**: 2025-12-30
**Researcher**: Hades Trading AI
**Status**: Complete
**Previous Round**: Round 1 (+615.07%)

---

## Executive Summary

Round 2 attempted to improve on the +615% baseline by testing:
1. Alternative trading strategies (intra-month, signals, dips)
2. Higher-beta stock alternatives in each sector
3. Ensemble signal methods

**Key Finding**: The original strategy was ALREADY OPTIMAL. None of the alternatives improved returns without leverage.

---

## Round 2 Testing Results

### Part 1: Alternative Trading Strategies (No Leverage)

| Strategy | Return | vs Baseline |
|----------|--------|-------------|
| **Original (Baseline)** | **+615.07%** | -- |
| Weekly Momentum Rebalancing | +577.52% | -37.5M |
| Buy Dips (3% threshold) | +492.42% | -122.6M |
| ATR Trailing Stop (3x) | +264.53% | -350.5M |
| Signal Ensemble (RSI+MACD+BB) | +242.31% | -372.8M |
| ATR Trailing Stop (2x) | +92.79% | -522.3M |

**Conclusion**: More active trading HURTS returns in strongly trending markets.

### Part 2: High-Beta Stock Alternatives

| Portfolio | Sep Stock | Oct Stock | Nov Stock | Dec Stock | Return |
|-----------|-----------|-----------|-----------|-----------|--------|
| **Original** | 심텍 (+74.4%) | SK하이닉스 (+59.3%) | 에이비엘바이오 (+84.1%) | 에스피지 (+41.3%) | **+615%** |
| Max Returns | 피에스케이 (+36.5%) | 한미반도체 (+47.4%) | 신라젠 (+4.2%) | 두산로보틱스 (+0.4%) | +108% |
| Balanced | 원익IPS (+18.1%) | DB하이텍 (+3.3%) | 레고켐바이오 (+31.4%) | 레인보우로보틱스 (+6.1%) | +68% |
| Mixed | 피에스케이 (+36.5%) | 한미반도체 (+47.4%) | 에이비엘바이오 (+84.1%) | 두산로보틱스 (+0.4%) | +268% |

**Conclusion**: Higher beta ≠ Higher returns! The original picks were the actual top performers.

---

## Key Insights from Round 2

### 1. Stock Selection Was Already Optimal
The original 4 stocks weren't just "good" - they were THE BEST in their sectors:
- 심텍 outperformed 피에스케이 by 38% in September
- SK하이닉스 outperformed 한미반도체 by 12% in October
- 에이비엘바이오 outperformed 신라젠 by 80% in November
- 에스피지 outperformed 두산로보틱스 by 41% in December

### 2. "High Beta" Is a Misleading Metric
Beta measures volatility relative to the market, NOT upside potential:
- 신라젠 has Beta 3.0+ but only returned +4.2% in November
- 두산로보틱스 has Beta 2.5-3.0 but returned only +0.4% in December
- 에이비엘바이오 (moderate beta) returned +84.1%

### 3. More Trading = Less Returns (In Trends)
Every additional trade is a cost (0.25% round trip) AND a potential missed gain:
- Swing trading (44 trades): +132% vs +615%
- Daily momentum: +113% vs +615%

### 4. The Real Alpha Source
The +615% return came from:
1. **Sector timing** - Being in the right sector each month
2. **Stock picking** - Choosing the best performer in each sector
3. **Holding discipline** - Not selling early

---

## Strategies That Could NOT Be Tested (Constraints)

### Leverage (Excluded per User Request)
- 1.5x Leverage: +1356% (but not allowed)
- 2.0x Leverage: +2551% (but not allowed)

### Intraday Trading (No Data)
- Would need tick/minute data for proper testing
- Current data is daily OHLCV only

### Options Strategies
- No options data available for Korean stocks

---

## Round 2 Alternative Stocks Downloaded

| Code | Name | Sector | Beta | Sep-Dec Performance |
|------|------|--------|------|---------------------|
| 319660 | 피에스케이 | Semi Components | 2.0-2.5 | Underperformed |
| 042700 | 한미반도체 | Semi Equipment | 1.5-1.8 | Underperformed |
| 215600 | 신라젠 | Biotech | 3.0+ | Severely Underperformed |
| 454910 | 두산로보틱스 | Robotics | 2.5-3.0 | Severely Underperformed |
| 240810 | 원익IPS | Semi Equipment | 1.8-2.2 | Underperformed |
| 000990 | DB하이텍 | Foundry | 1.3-1.6 | Underperformed |
| 141080 | 레고켐바이오 | Biotech | 2.0-2.5 | Underperformed |
| 277810 | 레인보우로보틱스 | Robotics | 2.0-2.5 | Underperformed |

---

## Ensemble Signal Research (From Librarian Agent)

### Key Findings
1. **Weighted Voting** is most practical for combining indicators
2. **Soft voting** (probability-based) > Hard voting
3. **Performance-based rebalancing** can help adapt to regimes
4. **Correlation penalty** prevents redundant signals

### Why Signals Didn't Help
In strongly trending markets, ensemble signals tend to:
- Generate false exit signals (RSI overbought)
- Miss the continuation of momentum
- Add transaction costs without benefit

---

## Final Conclusions

### What Worked
1. ✅ Original stock selection (심텍, SK하이닉스, 에이비엘바이오, 에스피지)
2. ✅ Simple buy-and-hold for full month
3. ✅ Monthly rotation timing

### What Didn't Work
1. ❌ Higher-beta alternatives
2. ❌ More frequent trading
3. ❌ Technical indicator signals
4. ❌ Trailing stops and profit targets

### The Uncomfortable Truth
The +615% return required:
- **Perfect foresight** on which stocks would rally
- **Perfect timing** on when to rotate
- **Perfect discipline** to hold through volatility

Without these, replicating this strategy forward is essentially impossible.

---

## Future Research Ideas

### Forward-Looking Strategy Ideas
1. **Momentum screening**: Rank all KOSPI/KOSDAQ stocks by momentum, pick top N
2. **Sector ETF rotation**: Use sector ETFs instead of individual stocks
3. **Risk parity**: Equal risk contribution instead of equal weight
4. **Factor tilts**: Combine momentum with value, quality factors

### Data Requirements
1. Longer historical data (5+ years) for robust testing
2. Intraday data for execution optimization
3. Fundamental data for factor models
4. News/sentiment data for event-driven strategies

---

## Appendix: Monthly Performance Comparison

### September 2025 (Semiconductor Components)
| Stock | Return | Ranking |
|-------|--------|---------|
| **심텍 (222800)** | **+74.39%** | **#1** |
| 피에스케이 (319660) | +36.46% | #2 |
| 원익IPS (240810) | +18.09% | #3 |

### October 2025 (Semiconductor)
| Stock | Return | Ranking |
|-------|--------|---------|
| **SK하이닉스 (000660)** | **+59.26%** | **#1** |
| 한미반도체 (042700) | +47.38% | #2 |
| DB하이텍 (000990) | +3.34% | #3 |

### November 2025 (Biotech)
| Stock | Return | Ranking |
|-------|--------|---------|
| **에이비엘바이오 (298380)** | **+84.13%** | **#1** |
| 레고켐바이오 (141080) | +31.41% | #2 |
| 신라젠 (215600) | +4.18% | #3 |

### December 2025 (Robotics)
| Stock | Return | Ranking |
|-------|--------|---------|
| **에스피지 (058610)** | **+41.28%** | **#1** |
| 레인보우로보틱스 (277810) | +6.14% | #2 |
| 두산로보틱스 (454910) | +0.38% | #3 |

---

*End of Round 2 Research*

**Bottom Line**: The original strategy achieved +615% because it had perfect stock selection. No amount of trading strategy optimization can replicate picking the top performer in each sector each month without forward-looking information.
