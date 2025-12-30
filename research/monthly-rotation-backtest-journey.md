# Monthly Rotation Backtest Journey

> **This is the evolving research note for the Hades backtesting project.**
> Started: 2025-12-30
> Framework: Hades (Pure Rust KRX Backtesting System)

---

## Initial Prompt (Mission Statement)

```
1억 KRW 가지고 2025년 9월 1일부터 트레이딩 시작해서:
- 9월: 심텍 (222800) - 반도체 소부장/스몰캡
- 10월: SK하이닉스 (000660) - 반도체 대장주
- 11월: 에이비엘바이오 (298380) - 바이오
- 12월: 에스피지 (058610) - 로봇주

수익률 계산 목표일: 2025/12/29

Goals:
1. First evaluation backtest cycle - DONE (615.07% return)
2. 수익률 최대화 시뮬레이션 (눌림목 매수, 인디케이터 기반 진입점 최적화)
3. 아이디어들을 idea_bank/에 저장
4. 개선사항 즉시 적용
```

---

## Round 1: Baseline Evaluation (COMPLETED)

### Strategy: Simple Monthly Rotation
- **Entry**: First trading day of month at OPEN price
- **Exit**: Last trading day of month at CLOSE price
- **Position Sizing**: 100% of available capital per month

### Configuration
```rust
const COMMISSION_RATE: f64 = 0.0005;  // 0.05% (both buy and sell)
const TAX_RATE: f64 = 0.0015;         // 0.15% (sell only, 2025 rates)
const INITIAL_CAPITAL: i64 = 100_000_000;  // 1억원
```

### Results Summary

| Metric | Value |
|--------|-------|
| Initial Capital | 100,000,000 KRW |
| Final Capital | **715,065,086 KRW** |
| **Total Return** | **+615.07%** |
| Profit/Loss | +615,065,086 KRW |
| Total Trades | 8 (4 buy + 4 sell) |

### Monthly Breakdown

| Month | Stock | Sector | Entry Price | Exit Price | Return | Cumulative |
|-------|-------|--------|-------------|------------|--------|------------|
| Sep | 심텍 (222800) | 반도체 소부장 | 24,600 | 42,900 | +73.95% | +73.95% |
| Oct | SK하이닉스 (000660) | 반도체 대장주 | 351,000 | 559,000 | +58.82% | +176.27% |
| Nov | 에이비엘바이오 (298380) | 바이오 | 102,100 | 188,000 | +83.66% | +407.39% |
| Dec | 에스피지 (058610) | 로봇주 | 60,800 | 85,900 | +40.93% | **+615.07%** |

### Rust Implementation
Location: `crates/krx-backtest-core/examples/monthly_rotation.rs`

Key code structure:
```rust
// Strategy variants implemented:
enum Strategy {
    Original,        // Buy first day open, sell last day close (BASELINE)
    LimitOrder,      // 2% discount limit order with day 4 fallback
    MomentumConfirm, // Only enter if first 3 days show +2% momentum
}
```

### Key Insight from Round 1

**In strongly trending markets, HOLDING beats active management!**

- Stock selection was the primary alpha driver
- All 4 stocks had exceptional momentum during their respective months
- Early entry timing provides minimal edge when momentum is strong
- Transaction costs (0.05% commission + 0.15% tax) are minimal at ~0.4% per round trip

---

## Round 2: Higher-Beta Stock Comparison (COMPLETED)

### Hypothesis
Higher-beta stocks in the same sectors might provide even better returns during strong trend months.

### Strategies Tested

| Strategy | Sep | Oct | Nov | Dec | Total Return |
|----------|-----|-----|-----|-----|--------------|
| **Baseline** | 심텍 | SK하이닉스 | 에이비엘바이오 | 에스피지 | **+615.07%** |
| High-Beta 1 | 심텍 | 원익IPS | 레고켐바이오 | 레인보우로보틱스 | +225.42% |
| High-Beta 2 | 한미반도체 | PSK | 신라젠 | 두산로보틱스 | +34.45% |

### Monthly Performance Breakdown

#### Baseline vs High-Beta Alt 1

| Month | Baseline Stock | Return | Alt 1 Stock | Return | Delta |
|-------|---------------|--------|-------------|--------|-------|
| Sep | 심텍 | +74.0% | 심텍 | +74.0% | 0% |
| Oct | SK하이닉스 | +58.9% | 원익IPS | +34.8% | **-24.1%** |
| Nov | 에이비엘바이오 | +83.7% | 레고켐바이오 | +31.1% | **-52.6%** |
| Dec | 에스피지 | +41.0% | 레인보우로보틱스 | +5.9% | **-35.1%** |

### Key Learning: Higher Beta ≠ Higher Returns

**The original stock selection captured SECTOR LEADERS that were experiencing their momentum runs.**

1. **SK하이닉스 vs 원익IPS** (Oct): The memory leader rode AI demand. Equipment makers lagged.
2. **에이비엘바이오 vs 레고켐바이오** (Nov): ABL Bio had specific catalysts. Higher beta didn't help.
3. **에스피지 vs 레인보우로보틱스** (Dec): SPG motors had industrial demand. Pure robotics stalled.

**Conclusion**: Stock selection alpha >> Beta exposure. Identifying the RIGHT stock matters more than picking "higher beta" alternatives.

---

## Round 3: Entry Strategy Comparison (COMPLETED)

### Strategies Tested

| Strategy | Description | Total Return | Trades |
|----------|-------------|--------------|--------|
| **Original** | Buy first day OPEN, sell last day CLOSE | **+615.07%** | 4/4 |
| Limit Order | Buy at 2% discount, fallback day 4 | +505.56% | 4/4 |
| Momentum Confirm | Enter only if 3-day momentum > 2% | +82.01% | 2/4 |

### Why Limit Order Underperformed (-109.51%)

The limit order strategy tried to buy at a 2% discount from first day open:

| Month | Original Entry | Limit Entry | Outcome |
|-------|---------------|-------------|---------|
| Sep | 24,600 | 24,108 (limit hit) | ✓ Got better price |
| Oct | 351,000 | **405,500** (fallback) | ✗ Missed dip, entered higher |
| Nov | 102,100 | 100,058 (limit hit) | ✓ Got better price |
| Dec | 60,800 | **64,700** (fallback) | ✗ Missed dip, entered higher |

**Learning**: In strongly trending months, waiting for dips can mean entering at HIGHER prices when fallback triggers.

### Why Momentum Confirm FAILED (-533.06%)

The momentum strategy required +2% in first 3 days to enter:

| Month | 3-Day Momentum | Threshold | Action | Result |
|-------|---------------|-----------|--------|--------|
| Sep | +0.20% | 2.00% | **SKIPPED** | Missed +74% |
| Oct | N/A (entered) | - | Entered | +37.5% |
| Nov | +1.67% | 2.00% | **SKIPPED** | Missed +84% |
| Dec | N/A (entered) | - | Entered | +32.5% |

**Learning**: Momentum filters can cause MISSED ENTRIES on the biggest winners. The first 3 days don't always reflect the month's potential.

### Key Insights

1. **Simple beats complex** in trending markets
2. **Early entry matters** when trends are strong
3. **Filters hurt** when you have high-conviction picks
4. **Transaction costs minimal** (~0.4% round trip)

---

## Round 4: Improvement Ideas (FUTURE)

### Category A: Entry Timing Optimization

1. **Dip Buying (눌림목 매수)**
   - Wait for 2-3% pullback from month's high before entering
   - Risk: Miss the entire move if no pullback occurs
   - Implementation: Limit order at -2% from first day open

2. **RSI/Momentum Confirmation**
   - Only enter when RSI < 40 (oversold) OR
   - Wait for 3-day positive momentum (+2%)
   - Already implemented in `Strategy::MomentumConfirm`

3. **Volume Confirmation**
   - Enter only when volume > 150% of 20-day average
   - Indicates institutional interest

### Category B: Exit Optimization

4. **Trailing Stop**
   - Implement trailing stop at -5% from peak
   - Risk: May exit too early in volatile months

5. **Profit Target**
   - Take partial profits at +30% gain
   - Risk: Caps upside in monster months (Nov was +83%)

6. **End-of-Month Momentum Exit**
   - If momentum turns negative in last week, exit early
   - Use 5-day RSI or MACD signal

### Category C: Stock Selection

7. **Higher Beta Stocks (2등주)**
   - Replace leaders with higher-beta alternatives:
     - Instead of SK Hynix (000660) → 삼성전자 (005930) or smaller 반도체
     - Look for stocks with beta > 1.5

8. **Same-Sector Alternatives**
   - 반도체: 심텍, 리노공업, 테크윙
   - 바이오: 에이비엘, 셀트리온, 삼성바이오
   - 로봇: 에스피지, 레인보우로보틱스, 두산로보틱스

9. **Sector Momentum Timing**
   - Enter sector when relative strength vs KOSPI is positive
   - Use sector ETFs as proxy

### Category D: Trading Frequency

10. **Intra-Month Rebalancing**
    - Weekly rotation instead of monthly
    - Higher transaction costs but more responsive

11. **Multi-Asset Portfolio**
    - Instead of 100% in one stock, split across 2-3 stocks
    - Reduces concentration risk

12. **Dynamic Position Sizing**
    - Increase size when momentum strong
    - Decrease when volatility high (VIX equivalent for KOSPI)

### Category E: Technical Indicators to Add

13. **Moving Averages**
    - Enter when price > 20-day SMA
    - Use 5/20 SMA crossover for timing

14. **Bollinger Bands**
    - Enter when price touches lower band
    - Exit when touches upper band

15. **MACD**
    - Enter on MACD bullish crossover
    - Exit on bearish crossover

16. **Volume Profile**
    - Enter near high-volume nodes
    - These act as support levels

---

## Implementation Roadmap

### Phase 1: Add Indicators to Rust Crate (Priority: High)
- [ ] Implement RSI calculation in krx-backtest-core
- [ ] Implement SMA/EMA calculations
- [ ] Add MACD indicator
- [ ] Add volume-based signals

### Phase 2: Test Alternative Strategies
- [ ] Run limit order strategy comparison
- [ ] Run momentum confirmation strategy comparison
- [ ] Implement and test trailing stop

### Phase 3: Backtest Alternative Stocks
- [ ] Identify higher-beta alternatives for each sector
- [ ] Run same strategy on alternative stocks
- [ ] Compare returns and risk metrics

### Phase 4: Multi-Year Validation
- [ ] Extend backtest to 2024 data (if available)
- [ ] Test strategy robustness across market regimes
- [ ] Calculate Sharpe ratio, max drawdown, etc.

---

## Trade Learnings

### What Worked (CONFIRMED)
1. **Sector rotation timing was excellent** - Each sector had its month
2. **Full position sizing** - 100% allocation maximized gains in trending markets
3. **Simple entry/exit rules** - First day open, last day close avoided complexity
4. **Low transaction costs** - Korean 2025 tax rates favorable (0.15%)
5. **RIGHT stock selection** - Sector leaders outperformed higher-beta alternatives

### What We Tested (DISPROVED)
1. ~~No entry optimization~~ - Dip buying (limit orders) actually HURT returns
2. ~~No momentum confirmation~~ - Momentum filters caused MISSED entries
3. ~~Higher-beta alternatives~~ - Sector leaders beat higher-beta stocks

### What Remains Unknown
1. **Multi-year validation** - Would this work in 2024? 2023?
2. **Different market regimes** - Bear market, sideways market
3. **Stop losses** - Could protect in reversals but might hurt in volatility
4. **Position sizing** - Kelly criterion, volatility-based sizing

### Market Context (Sept-Dec 2025)
- Semiconductor sector rally (AI/memory demand)
- Biotech sector momentum (M&A activity)
- Robot sector surge (automation trends)
- Overall KOSPI bullish environment

---

## Ideas Generated (See idea_bank/)

| Idea | File | Status |
|------|------|--------|
| Entry/Exit Optimization | entry-exit-optimization-20251230-025500.md | Draft |
| Monthly Rotation Backtest | monthly-rotation-backtest-20251230-024800.md | Draft |

---

## Next Steps

1. **Implement indicator calculations in Rust**
   - Create `indicators` module in krx-backtest-core
   - Add RSI, SMA, MACD functions

2. **Run strategy comparison**
   - Compare Original vs LimitOrder vs MomentumConfirm
   - Document results in Round 2 section

3. **Explore higher-beta alternatives**
   - Research 2등주 for each sector
   - Backtest with same rotation strategy

4. **Add visualization**
   - Use krx-viz crate for equity curves
   - Generate monthly return heatmap

---

## Session Log

### 2025-12-30 (Initial)
- Created this research document
- Documented Round 1 baseline: +615.07% return
- Outlined improvement ideas (16 strategies across 5 categories)
- Set implementation roadmap

### 2025-12-30 (Round 2)
- Created `high_beta_rotation.rs` example for strategy comparison
- Tested 3 strategies: Baseline, High-Beta Alt 1, High-Beta Alt 2
- **Result**: Baseline wins decisively (615% vs 225% vs 34%)
- **Key Learning**: Stock selection alpha > Beta exposure
- Higher-beta alternatives UNDERPERFORMED the original picks
- The original stocks were sector leaders during their momentum periods

### 2025-12-30 (Round 3)
- Tested existing strategies in monthly_rotation.rs
- Limit Order: +505.56% (missed dips, entered higher on fallback)
- Momentum Confirm: +82.01% (skipped 2/4 trades due to momentum filter)
- **Key Learning**: Simple first-day entry WINS in trending markets
- **Original strategy remains optimal at +615.07%**

