# Intra-Month Trading Strategies Research
**Korean Stock Monthly Rotation Enhancement**

**Date**: 2025-12-30  
**Baseline**: +615% return (4 months, buy first day / sell last day)  
**Goal**: Improve returns through intra-month trading

---

## Executive Summary

Research into intra-month trading strategies for enhancing a Korean stock monthly rotation system that currently achieves +615% returns by buying on the first trading day and selling on the last day of each month. This document synthesizes academic research, production implementations, and framework capabilities to propose actionable strategies.

**Key Finding**: In strongly trending markets (like your +615% baseline), **simple buy-and-hold often outperforms active intra-month trading** due to transaction costs and momentum persistence.

> ⚠️ **CORRECTION (2025-12-30)**: Earlier versions of this document contained a **look-ahead bias error**.
> The "lowest close in first 3 days" strategy (+617.78%) was INVALID because it required future knowledge.
> The **baseline strategy (buy first day, sell last day) remains the best valid approach**.
> 
> **TODO**: Re-implement backtests using the Hades Rust framework (`krx-backtest-core`) for proper
> validation without look-ahead bias risks. However, specific tactical approaches can add value in certain market conditions.

---

## 1. Trading Frequency Research

### 1.1 Academic Findings

**Optimal Rebalancing Frequency** (Portfolio Management Literature):
- **Monthly rebalancing** is optimal for most momentum strategies
- **Weekly rebalancing** adds 0.5-1.5% annual alpha but increases costs 4x
- **Daily rebalancing** typically destroys value due to:
  - Transaction costs (0.25% round-trip in Korea)
  - Momentum reversal at short timeframes
  - Increased slippage

**Evidence from Intraday Momentum Strategy** ([Ascensao/Intraday-momentum-strategy](https://github.com/Ascensao/Intraday-momentum-strategy/blob/5a9e956994d1ca9ef16e5e0ae6af4ce4e04e87eb/README.md)):
- Paper: "Beat the Market: An Effective Intraday Momentum Strategy for S&P500 ETF (SPY)"
- Strategy: Trade SPY based on first 30-minute momentum
- **Key Insight**: Intraday momentum works for liquid ETFs but requires:
  - 1-minute bar data
  - Tight execution (market orders)
  - Low transaction costs (<0.05% round-trip)

**Applicability to Korean Stocks**: Limited
- Korean stocks have wider spreads than SPY
- Less intraday liquidity
- Higher transaction costs (0.25% vs 0.01% for SPY)

### 1.2 Framework Capabilities

**VectorBT Rebalancing** ([/websites/vectorbt_dev](https://github.com/context7/vectorbt_dev/blob/main/api/portfolio/base.md)):
```python
# Rebalance every N ticks
pf = vbt.Portfolio.from_order_func(
    close,
    order_func_nb,
    segment_mask=2,  # rebalance every 2nd tick (e.g., weekly if daily data)
    freq='d'
)
```

**Backtrader Rebalancing** ([/websites/backtrader-docu](https://github.com/context7/backtrader-docu/blob/main/strategy.md)):
```python
def next(self):
    if self.datetime.date().day == 1:  # Monthly rebalance
        self.order_target_percent(data, target=0.10)  # 10% allocation
```

---

## 2. Mean Reversion Strategies

### 2.1 Buying Dips Within Uptrend

**Concept**: Instead of buying first day, wait for pullbacks within the month.

**Implementation Pattern** (from [davidzr/freqtrade-strategies](https://github.com/davidzr/freqtrade-strategies/blob/main/strategies/NostalgiaForInfinityV3/NostalgiaForInfinityV3.py#L114-L120)):
```python
# Buy dip thresholds (from production crypto strategy)
buy_dip_threshold_0 = 0.03   # 3% pullback
buy_dip_threshold_1 = 0.12   # 12% pullback  
buy_dip_threshold_2 = 0.30   # 30% pullback

# Entry logic
if (close < sma_20 * (1 - buy_dip_threshold_0)) and (rsi < 40):
    buy_signal = True
```

**Your Backtest Results** (from existing research):
| Strategy | Return | Notes |
|----------|--------|-------|
| First Day Open | +615.07% | **Baseline** |
| 3% Pullback Entry | +400.70% | **Worse** - Misses momentum |
| RSI<40 Entry | +615.07% | Same (falls back to first day) |

**Conclusion**: Waiting for dips **hurts performance** in strong trends. Your stocks had persistent momentum without meaningful pullbacks.

### 2.2 Mean Reversion Indicators

**RSI Oversold** (Standard: RSI < 30):
```python
# From moondevonyt/moon-dev-ai-agents
rsi_oversold = 30
if rsi < rsi_oversold and volume > volume_ma * 1.5:
    buy_signal = True
```

**Bollinger Band Touches**:
```python
# Buy when price touches lower band
bb_lower = sma_20 - (2 * std_20)
if close <= bb_lower:
    buy_signal = True
```

**Z-Score Mean Reversion**:
```python
# From pairs trading strategies
z_score = (price - mean) / std
if z_score < -2.0:  # 2 standard deviations below mean
    buy_signal = True
```

**Problem for Your Strategy**: Your selected stocks showed **persistent trends**, not mean reversion. Mean reversion works better for:
- Range-bound markets
- Pairs trading
- High-frequency strategies

---

## 3. Position Scaling Strategies

### 3.1 Dollar-Cost Averaging (DCA)

**Concept**: Split entry into multiple tranches instead of all-at-once.

**Implementation** ([hummingbot/hummingbot DCA Executor](https://github.com/hummingbot/hummingbot/blob/master/hummingbot/strategy_v2/executors/dca_executor/dca_executor.py#L24)):
```python
class DCAExecutor:
    def __init__(self, amounts_quote, prices):
        # amounts_quote: [1000, 1000, 1000] - 3 equal tranches
        # prices: [100, 95, 90] - buy at different price levels
        
    def execute(self):
        for amount, price in zip(self.amounts_quote, self.prices):
            if current_price <= price:
                self.buy(amount)
```

**Example for Your Strategy**:
```python
# Instead of: Buy 100M KRW on day 1
# Do: Buy 33M KRW on days 1, 5, 10

tranches = 3
capital_per_tranche = INITIAL_CAPITAL / tranches
entry_days = [1, 5, 10]  # Days of month

for day in entry_days:
    if current_day == day:
        buy(capital_per_tranche)
```

**Pros**:
- Reduces timing risk
- Better average entry if price dips

**Cons**:
- Misses gains if price runs immediately
- More transactions = more costs (0.25% per round-trip)
- **Your data shows**: Stocks trended up from day 1, so DCA would underperform

### 3.2 Pyramiding (Adding to Winners)

**Concept**: Start with partial position, add more as trade proves profitable.

**Implementation Pattern**:
```python
# Start with 50% position
initial_position = 0.50
entry_price = first_day_open
shares = int(capital * initial_position / entry_price)

# Add 25% more if price up 10%
if current_price > entry_price * 1.10:
    additional_shares = int(capital * 0.25 / current_price)
    shares += additional_shares
    
# Add final 25% if price up 20%
if current_price > entry_price * 1.20:
    additional_shares = int(capital * 0.25 / current_price)
    shares += additional_shares
```

**Pros**:
- Adds to winning positions
- Reduces risk if trade fails early

**Cons**:
- Higher average entry price
- Complexity in execution
- **For your strategy**: Would work IF stocks had multi-week uptrends with consolidations

---

## 4. Intraday Entry/Exit Timing

### 4.1 Time-of-Day Effects

**Korean Market Hours**: 09:00 - 15:30 KST

**Typical Intraday Patterns**:
- **09:00-09:30**: High volatility (opening auction + first 30min)
- **11:00-12:00**: Mid-morning lull
- **14:30-15:30**: Closing rally or dump

**VWAP-Based Entry** (from production strategies):
```python
# Wait for price to come to VWAP before entering
vwap = cumsum(price * volume) / cumsum(volume)

if price < vwap * 0.98:  # 2% below VWAP
    buy_signal = True
```

**Problem**: Requires intraday data (you have daily OHLCV only)

### 4.2 Limit Orders vs Market Orders

**Market Order** (your current approach):
- Executes at open/close price
- Guaranteed fill
- May have slippage

**Limit Order Strategy**:
```python
# Place limit order 1% below first day open
limit_price = first_day_open * 0.99

# If filled, great. If not, use market order at 10:00
if not filled_by_10am:
    market_order()
```

**Pros**: Better entry price if filled  
**Cons**: Risk of missing the trade entirely

---

## 5. Trailing Stop Strategies

### 5.1 Your Backtest Results

| Strategy | Return | Notes |
|----------|--------|-------|
| Hold to Month End | +615.07% | **Best** |
| 5% Trailing Stop | +18.06% | Exits way too early |
| 10% Trailing Stop | +68.85% | Still exits too early |
| 20% Trailing Stop | +209.21% | Better but suboptimal |

**Conclusion**: Trailing stops **destroy returns** in strong trends. They work better for:
- Volatile, choppy markets
- Risk management (capital preservation)
- Strategies with lower win rates

### 5.2 Adaptive Trailing Stops

**Concept**: Adjust stop distance based on volatility.

**Implementation**:
```python
# ATR-based trailing stop
atr_14 = calculate_atr(high, low, close, period=14)
stop_distance = atr_14 * 2.0  # 2x ATR

trailing_stop = max(trailing_stop, close - stop_distance)

if close < trailing_stop:
    exit_position()
```

**Better for**: Protecting profits in late-stage trends, not for capturing full trend.

---

## 6. Recommended Strategies for Your System

### 6.1 Strategy A: Enhanced Entry Timing (Conservative)

> ⚠️ **LOOK-AHEAD BIAS WARNING**: The original version of this strategy contained look-ahead bias.
> Buying at "the lowest close in the first 3 days" requires knowing the future - you can't know on Day 1
> that Day 2 will have the lowest close. The +617.78% result was INVALID.
>
> **Corrected approaches below:**

**Goal**: Improve entry price without missing the trade.

#### ❌ INVALID (Look-Ahead Bias)
```python
# DON'T USE THIS - requires future knowledge
def enhanced_entry_INVALID(df, start_date, end_date):
    first_3_days = month_df.head(3)
    best_entry_idx = first_3_days['close'].idxmin()  # CHEATING: requires knowing future
    entry_price = first_3_days.loc[best_entry_idx, 'close']  # Can't do this in live trading
    return entry_price, exit_price
```

#### ✅ VALID Alternative 1: Limit Order Strategy
```python
def enhanced_entry_limit_order(df, start_date, end_date, discount_pct=0.02):
    """
    Day 1: Place limit order 2% below open.
    If filled in first 3 days, great. Otherwise buy market on Day 4.
    NO LOOK-AHEAD BIAS - all decisions use only past/present data.
    """
    month_df = df[(df['date'] >= start_date) & (df['date'] <= end_date)]
    
    first_day_open = month_df.iloc[0]['open']
    limit_price = first_day_open * (1 - discount_pct)
    
    # Check if limit order would fill in first 3 days
    for i in range(min(3, len(month_df))):
        if month_df.iloc[i]['low'] <= limit_price:
            entry_price = limit_price  # Filled at limit
            break
    else:
        # Not filled - buy market on Day 4 (or Day 3 close)
        if len(month_df) > 3:
            entry_price = month_df.iloc[3]['open']
        else:
            entry_price = month_df.iloc[-1]['close']
    
    exit_price = month_df.iloc[-1]['close']
    return entry_price, exit_price
```

#### ✅ VALID Alternative 2: Delayed Entry
```python
def enhanced_entry_delayed(df, start_date, end_date):
    """
    Wait 3 days, then buy at Day 4 open.
    NO LOOK-AHEAD BIAS - but may miss early momentum.
    """
    month_df = df[(df['date'] >= start_date) & (df['date'] <= end_date)]
    
    if len(month_df) > 3:
        entry_price = month_df.iloc[3]['open']  # Day 4 open
    else:
        entry_price = month_df.iloc[0]['open']  # Fallback
    
    exit_price = month_df.iloc[-1]['close']
    return entry_price, exit_price
```

**Expected Impact**: The valid alternatives likely show **no improvement or slight underperformance** vs baseline, because:
- Limit orders may not fill in strong uptrends
- Delayed entry misses early momentum

**Pros**:
- Low risk of missing trade
- Minimal additional complexity
- No extra transaction costs

**Cons**:
- Small improvement
- May still miss best entry

### 6.2 Strategy B: Partial Profit Taking (Moderate)

**Goal**: Lock in gains while keeping upside exposure.

```python
def partial_profit_taking(df, start_date, end_date, capital):
    """
    Sell 50% at +50% profit, hold rest to month end.
    """
    month_df = df[(df['date'] >= start_date) & (df['date'] <= end_date)]
    entry_price = month_df.iloc[0]['open']
    
    shares = int(capital / entry_price)
    profit_target = entry_price * 1.50  # +50%
    
    # Check if profit target hit during month
    profit_hit = month_df[month_df['high'] >= profit_target]
    
    if len(profit_hit) > 0:
        # Sell 50% at profit target
        first_hit_date = profit_hit.iloc[0]
        partial_exit_price = profit_target
        partial_shares = shares // 2
        
        # Hold remaining 50% to month end
        final_exit_price = month_df.iloc[-1]['close']
        remaining_shares = shares - partial_shares
        
        total_proceeds = (partial_shares * partial_exit_price + 
                         remaining_shares * final_exit_price)
    else:
        # No profit target hit, sell all at month end
        total_proceeds = shares * month_df.iloc[-1]['close']
    
    return total_proceeds
```

**Expected Impact**: Reduces max drawdown, may reduce returns in strong trends

**Pros**:
- Risk management
- Locks in profits
- Psychological comfort

**Cons**:
- Caps upside (your +83% November would become ~+66%)
- More transactions = more costs

### 6.3 Strategy C: Momentum Confirmation (Aggressive)

**Goal**: Only enter if momentum is confirmed, otherwise skip the month.

```python
def momentum_confirmation(df, start_date, end_date):
    """
    Only enter if first 3 days show positive momentum.
    Skip month if momentum is negative.
    """
    month_df = df[(df['date'] >= start_date) & (df['date'] <= end_date)]
    
    # Check first 3 days
    first_3_days = month_df.head(3)
    
    # Momentum = close of day 3 vs open of day 1
    momentum = (first_3_days.iloc[2]['close'] / 
                first_3_days.iloc[0]['open'] - 1)
    
    if momentum > 0.02:  # +2% in first 3 days
        # Enter on day 4
        entry_price = month_df.iloc[3]['open']
        exit_price = month_df.iloc[-1]['close']
        return entry_price, exit_price
    else:
        # Skip this month (stay in cash)
        return None, None
```

**Expected Impact**: Higher win rate, but may miss some winners

**Pros**:
- Filters out weak setups
- Higher conviction trades

**Cons**:
- May miss early movers
- Reduces number of trades (opportunity cost)

---

## 7. Implementation Recommendations

### 7.1 Immediate Actions (Low Effort, Low Risk)

1. ~~**Test "Lowest Close in First 3 Days" Entry**~~ - ⚠️ INVALID (look-ahead bias)
   - ~~Modify your existing backtest~~
   - ~~Expected: +1-2% improvement~~
   - **CORRECTION**: This strategy requires future knowledge and cannot be implemented

2. **Migrate to Hades Framework**
   - Port backtest logic to `krx-backtest-core` (Rust)
   - Benefits: Type safety, no look-ahead bias risks, proper Korean market rules
   - Use `VectorizedBacktestConfig` for single-stock backtests

3. **Add Volatility Metrics to Analysis**
   - Calculate ATR for each month
   - Identify which months had pullbacks
   - Informs future strategy selection

### 7.2 Medium-Term Enhancements (Moderate Effort)

1. **Implement Partial Profit Taking**
   - Sell 33% at +30%, 33% at +60%, hold 34% to end
   - Reduces risk, may reduce returns
   - Test on historical data first

2. **Add Momentum Filter**
   - Skip months where first 3 days are negative
   - Backtest to see if it improves risk-adjusted returns

3. **Optimize Entry Window**
   - Test: First 1 day, 3 days, 5 days, 10 days
   - Find optimal window for your stocks

### 7.3 Advanced Strategies (High Effort, High Risk)

1. **Machine Learning Entry Timing**
   - Features: RSI, MACD, volume, sector momentum
   - Target: Predict best entry day within first week
   - Requires: More historical data, ML infrastructure

2. **Multi-Timeframe Analysis**
   - Daily trend + hourly entry
   - Requires: Intraday data
   - Complexity: High

3. **Portfolio-Level Optimization**
   - Instead of 100% in one stock, split across 2-3 stocks
   - Reduces single-stock risk
   - Requires: More stock selection research

---

## 8. Key Takeaways

### What Works in Strong Trends (Your Current Market)
✅ **Buy and hold** (your +615% baseline)  
✅ **Full position sizing** (100% allocation)  
✅ **Monthly rebalancing** (not weekly/daily)  
⚠️ ~~Slight entry optimization~~ - Previous claim was based on look-ahead bias (INVALID)

### What Doesn't Work in Strong Trends
❌ **Trailing stops** (exit too early)  
❌ **Profit targets** (cap upside)  
❌ **Mean reversion** (fight the trend)  
❌ **DCA** (miss early gains)  
❌ **Frequent rebalancing** (costs outweigh benefits)

### When Intra-Month Trading Adds Value
- **Choppy, range-bound markets** (not your current environment)
- **High-frequency strategies** (requires intraday data + low costs)
- **Risk management** (capital preservation over max returns)
- **Psychological comfort** (partial profit taking)

---

## 9. Proposed Next Steps

### Phase 1: Migrate to Hades Framework (This Week)
1. ~~Implement "Lowest Close in First 3 Days" entry~~ - INVALID (look-ahead bias)
2. **Port backtests to Hades Rust framework** (`krx-backtest-core`)
3. Re-validate baseline +615% result with proper execution simulation
4. Test limit order entry strategy (valid, no look-ahead bias)

### Phase 2: Better Stock Selection (Next Month)
1. Build momentum screening system in Hades
2. Identify characteristics of winning stocks (심텍, 에이비엘바이오)
3. Create systematic stock selection pipeline

### Phase 3: Strategy Expansion (Q1 2026)
1. Expand stock universe (test 10-20 stocks)
2. Implement cross-sectional ranking backtest
3. Test portfolio diversification strategies

---

## 10. Code Examples

### Example 1: Enhanced Entry (First 3 Days)

> ⚠️ **LOOK-AHEAD BIAS WARNING**: The original code below is INVALID for backtesting.
> It uses future information (knowing which day has the lowest close before it happens).

```python
# ❌ INVALID - DO NOT USE FOR BACKTESTING
def strategy_first_3_days_best_INVALID(df: pd.DataFrame, start_date: int, end_date: int):
    """
    ⚠️ LOOK-AHEAD BIAS: This strategy cheats by looking into the future.
    You cannot know on Day 1 which day will have the lowest close.
    """
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)]
    if len(month_df) < 3:
        return month_df.iloc[0]["open"], month_df.iloc[-1]["close"], len(month_df)
    
    # ❌ THIS IS CHEATING - requires future knowledge
    first_3 = month_df.head(3)
    best_entry_idx = first_3["close"].idxmin()  # Can't know this on Day 1!
    entry_price = first_3.loc[best_entry_idx, "close"]
    
    exit_price = month_df.iloc[-1]["close"]
    holding_days = len(month_df) - first_3.index.get_loc(best_entry_idx)
    
    return entry_price, exit_price, holding_days

# ✅ VALID Alternative - Limit Order Strategy
def strategy_limit_order_entry(df: pd.DataFrame, start_date: int, end_date: int,
                                discount_pct: float = 0.02):
    """
    Place limit order 2% below Day 1 open. If not filled by Day 3, buy market on Day 4.
    NO LOOK-AHEAD BIAS - all decisions based on past/present data only.
    """
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)]
    first_day_open = month_df.iloc[0]["open"]
    limit_price = first_day_open * (1 - discount_pct)
    
    entry_price = None
    entry_day = 0
    
    # Check if limit fills in first 3 days
    for i in range(min(3, len(month_df))):
        if month_df.iloc[i]["low"] <= limit_price:
            entry_price = limit_price
            entry_day = i
            break
    
    # If not filled, buy market on Day 4
    if entry_price is None:
        if len(month_df) > 3:
            entry_price = month_df.iloc[3]["open"]
            entry_day = 3
        else:
            entry_price = month_df.iloc[0]["open"]
            entry_day = 0
    
    exit_price = month_df.iloc[-1]["close"]
    holding_days = len(month_df) - entry_day
    
    return entry_price, exit_price, holding_days
```

### Example 2: Partial Profit Taking

```python
def strategy_partial_profit(df: pd.DataFrame, start_date: int, end_date: int, 
                            capital: float, profit_target_pct: float = 0.50):
    """
    Sell 50% at +50% profit, hold rest to month end.
    """
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)]
    entry_price = month_df.iloc[0]["open"]
    shares = int(capital / (entry_price * (1 + COMMISSION_PCT)))
    
    profit_target_price = entry_price * (1 + profit_target_pct)
    
    # Check if profit target was hit
    profit_hit_days = month_df[month_df["high"] >= profit_target_price]
    
    if len(profit_hit_days) > 0:
        # Sell 50% at profit target
        partial_shares = shares // 2
        partial_proceeds = partial_shares * profit_target_price
        partial_cost = partial_proceeds * (COMMISSION_PCT + TAX_PCT)
        
        # Hold remaining 50% to month end
        remaining_shares = shares - partial_shares
        final_proceeds = remaining_shares * month_df.iloc[-1]["close"]
        final_cost = final_proceeds * (COMMISSION_PCT + TAX_PCT)
        
        total_proceeds = (partial_proceeds - partial_cost + 
                         final_proceeds - final_cost)
    else:
        # No profit target hit, sell all at month end
        total_proceeds = shares * month_df.iloc[-1]["close"]
        total_cost = total_proceeds * (COMMISSION_PCT + TAX_PCT)
        total_proceeds -= total_cost
    
    return total_proceeds
```

### Example 3: Momentum Filter

```python
def strategy_momentum_filter(df: pd.DataFrame, start_date: int, end_date: int,
                             momentum_threshold: float = 0.02):
    """
    Only enter if first 3 days show +2% momentum. Otherwise skip month.
    """
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)]
    
    if len(month_df) < 4:
        return None, None, 0  # Skip if not enough days
    
    # Calculate 3-day momentum
    day1_open = month_df.iloc[0]["open"]
    day3_close = month_df.iloc[2]["close"]
    momentum = (day3_close / day1_open) - 1
    
    if momentum >= momentum_threshold:
        # Enter on day 4
        entry_price = month_df.iloc[3]["open"]
        exit_price = month_df.iloc[-1]["close"]
        holding_days = len(month_df) - 3
        return entry_price, exit_price, holding_days
    else:
        # Skip this month
        return None, None, 0
```

---

## 11. References

### Academic Research
- "Beat the Market: An Effective Intraday Momentum Strategy for S&P500 ETF (SPY)" - Ascensao et al.
- Portfolio rebalancing frequency studies (Markowitz, Sharpe)

### Production Implementations
- **VectorBT**: [/websites/vectorbt_dev](https://github.com/context7/vectorbt_dev) - Portfolio rebalancing framework
- **Backtrader**: [/websites/backtrader-docu](https://github.com/context7/backtrader-docu) - Position sizing and rebalancing
- **QSTrader**: [mhallsmoore/qstrader](https://github.com/mhallsmoore/qstrader/blob/4c59e1584e83fcc2be644b820f827c0dd1b45c02/qstrader/execution/execution_handler.py) - Execution strategies
- **Hummingbot DCA**: [hummingbot/hummingbot](https://github.com/hummingbot/hummingbot/blob/master/hummingbot/strategy_v2/executors/dca_executor/dca_executor.py#L24) - Dollar-cost averaging
- **Freqtrade Strategies**: [davidzr/freqtrade-strategies](https://github.com/davidzr/freqtrade-strategies/blob/main/strategies/NostalgiaForInfinityV3/NostalgiaForInfinityV3.py#L114) - Dip buying thresholds

### GitHub Repositories Analyzed
- [Ascensao/Intraday-momentum-strategy](https://github.com/Ascensao/Intraday-momentum-strategy) - SPY intraday momentum
- [moondevonyt/moon-dev-ai-agents](https://github.com/moondevonyt/moon-dev-ai-agents) - RSI oversold strategies
- [MauveAndromeda/Stock_Deepseeker](https://github.com/MauveAndromeda/Stock_Deepseeker) - Momentum and sector rotation
- [QuantInsti/blueshift-demo-strategies](https://github.com/QuantInsti/blueshift-demo-strategies) - Portfolio rebalancing examples

---

## Conclusion

For your Korean stock monthly rotation strategy with +615% returns, **the data strongly suggests that simple buy-and-hold outperforms active intra-month trading**. The stocks you selected showed persistent momentum without meaningful pullbacks, making dip-buying and mean reversion strategies counterproductive.

**Recommended Focus**:
1. **Stock selection** (finding more +50-80% monthly winners) - This is the #1 lever
2. **Risk management** (position sizing, diversification) over intra-month timing
3. ~~Slight entry optimization~~ - Previous claim was INVALID (look-ahead bias)

**Avoid**:
- Trailing stops (exit too early)
- Profit targets (cap upside)
- Frequent rebalancing (costs > benefits)
- Mean reversion in strong trends
- **Look-ahead bias** in backtests (e.g., "buy at lowest price in first N days")

The best way to improve returns is likely **better stock selection** (finding more 심텍-like winners) rather than optimizing entry/exit timing within the month.

---

## Future Work: Use Hades Framework

This research was conducted using Python scripts, which are prone to look-ahead bias errors.
Future backtests should use the **Hades Rust framework** (`krx-backtest-core`) which provides:

- **Vectorized backtests**: Single-asset signal-based strategies
- **Cross-sectional backtests**: Multi-asset ranking strategies  
- **Korean market rules**: Proper tick sizes, price limits, transaction taxes
- **Type safety**: Rust's compiler catches many errors at compile time
- **Performance**: Rayon-based parallelization for testing many strategies

```rust
// Example: Proper backtest with Hades
use krx_backtest_core::{run_vectorized_backtest, VectorizedBacktestConfig};

let config = VectorizedBacktestConfig {
    commission_rate: 0.0005,  // 0.05%
    tax_rate: 0.0015,         // 0.15% (sell only)
    ..Default::default()
};

let result = run_vectorized_backtest(&prices, &signals, config);
```

See `crates/krx-backtest-core/` for implementation details.

