# Entry/Exit Optimization Analysis

**Created**: 2025-12-30 02:55:00
**Status**: Complete

## Key Finding

**In strongly trending markets, HOLDING beats active exit management!**

The original simple strategy (buy first day, sell last day) was nearly optimal.

## Strategy Comparison Results

### Best Strategies Ranked

| Rank | Strategy | Final Capital | Return | vs Baseline |
|------|----------|---------------|--------|-------------|
| 1 | RSI<40 Entry + Hold to End | 725,307,064 KRW | +625.31% | +10.2M |
| 2 | Original (First Day→End) | 715,065,086 KRW | +615.07% | baseline |
| 3 | RSI<40 + 70% Profit Target | 643,278,728 KRW | +543.28% | -71.8M |
| 4 | RSI<40 + 60% Profit Target | 572,624,141 KRW | +472.62% | -142.4M |
| 5 | RSI<40 + 50% Profit Target | 501,104,880 KRW | +401.10% | -214M |

### Trailing Stop Analysis

| Stop % | Final Capital | Return |
|--------|---------------|--------|
| 5% | 118,062,660 KRW | +18.06% |
| 7% | 136,187,284 KRW | +36.19% |
| 10% | 168,849,376 KRW | +68.85% |
| 15% | 273,391,203 KRW | +173.39% |
| 20% | 309,209,622 KRW | +209.21% |

**Conclusion**: Trailing stops significantly HURT returns in trending markets!

### Profit Target Analysis

| Target % | Final Capital | Return |
|----------|---------------|--------|
| 20% | 205,202,389 KRW | +105.20% |
| 30% | 282,668,692 KRW | +182.67% |
| 40% | 380,112,415 KRW | +280.11% |
| 50% | 501,104,880 KRW | +401.10% |
| 60% | 572,624,141 KRW | +472.62% |
| 70% | 643,278,728 KRW | +543.28% |

**Conclusion**: Even generous profit targets cap upside and hurt returns!

## Insights

1. **Stock selection > Entry/Exit timing**
   - Picking the right sectors at the right time was the key alpha driver
   - Entry optimization only added ~10M KRW (1.6% of total profit)

2. **Momentum favors holding**
   - All 4 stocks were in strong uptrends
   - Early exits (stops/targets) left significant money on the table

3. **RSI<40 entry provides small edge**
   - Waiting for oversold conditions slightly improved entry prices
   - But didn't fundamentally change the strategy's performance

4. **Hindsight bias warning**
   - These stocks were pre-selected knowing they would go up
   - In real trading, stock selection is the hardest part

## Future Ideas

1. **Sector rotation signals** - How to identify when to rotate sectors
2. **Momentum confirmation** - Use multiple indicators for entry timing
3. **Volatility-based position sizing** - Larger positions in lower vol environments
4. **Alternative stocks** - Test same strategy with different stock picks

## Scripts Used

The optimization analysis was performed inline and results saved in this document.
For reproducible backtesting, use: `python3 scripts/monthly_rotation_backtest.py --strategy optimal`

---

## Raw Data: Monthly RSI<40 Entry Details

| Month | Stock | Entry Price | Exit Price | Return | Holding Days |
|-------|-------|-------------|------------|--------|--------------|
| Sep | 심텍 | 24,250 | 42,900 | +76.91% | 22 |
| Oct | SK하이닉스 | 351,000 | 559,000 | +59.26% | 18 |
| Nov | 에이비엘바이오 | 102,100 | 188,000 | +84.13% | 20 |
| Dec | 에스피지 | 60,800 | 85,900 | +41.28% | 20 |
