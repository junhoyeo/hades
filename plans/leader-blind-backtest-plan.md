# Leader-Blind Trading Strategy Backtest Plan (v3 - FINAL)

## Problem Statement

The current baseline (+615.07% return) has **TWO levels of look-ahead bias**:

1. **Stock Selection Bias (CRITICAL)**: We already KNEW which stocks would be "leaders" each month (심텍, SK하이닉스, 에이비엘바이오, 에스피지). This is hindsight - in real trading, we wouldn't know this.

2. **Entry Timing Bias (FIXED)**: Previously had look-ahead bias using `bar.low` - now fixed to use only available data.

## Goal

Create a **truly unbiased backtest** where:
- Stock selection is based on **signals available at decision time** (not future knowledge)
- Entry timing uses **bias-free strategies**
- Results reflect **realistic trading performance**

---

## Global Parameters

| Parameter | Value | Description |
|-----------|-------|-------------|
| Test Period | Sep 1 - Dec 29, 2025 | Matches baseline period |
| Selection K | 1 | Single stock selection per month (concentrated) |
| Benchmark | 069500.parquet | KODEX200 ETF as KOSPI proxy |
| Available Stocks | ~13 | Current inventory in data/ohlcv/ |

---

## Phase 1: Data Infrastructure

### Task 1.1: Verify Available Stock Universe
- [ ] Check `data/ohlcv/*.parquet` for available stocks
- [ ] **Current inventory**: ~13 stocks available (verified: 000660, 000990, 042700, 058610, 069500, 141080, 215600, 222800, 240810, 277810, 298380, 319660, 454910)
- [ ] Document which stocks have complete data for Sep-Dec 2025
- [ ] Exclude 069500 (benchmark) from tradeable universe
- **Acceptance Criteria**: List of 12 tradeable stocks with date coverage documented
- **Parallelizable**: YES (independent)
- **File**: `data/ohlcv/`

### Task 1.2: Create Sector Classification
- [ ] Define sector groups in code:
  - 반도체: 222800 (심텍), 000660 (SK하이닉스), 042700 (한미반도체), 240810 (원익IPS)
  - 바이오: 298380 (에이비엘바이오), 141080 (레고켐바이오)
  - 로봇: 058610 (에스피지), 277810 (레인보우로보틱스)
  - 기타: remaining stocks
- [ ] Map each stock symbol to its sector
- **Acceptance Criteria**: HashMap<Symbol, Sector> with all 12 stocks classified
- **Parallelizable**: YES (with Task 1.1)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 1.3: Implement First Trading Day Helper
- [ ] Create `first_trading_day_of_month(year: i32, month: u32) -> i32`
- [ ] Use `KrxCalendar::load_2025()` for holiday checking (from `krx-market` crate)
- [ ] Algorithm: Start at YYYYMM01, increment until `is_trading_day()` returns true
- [ ] Return date in YYYYMMDD format (i32)
- **Acceptance Criteria**:
  - `first_trading_day_of_month(2025, 9)` returns 20250901 (Monday, not holiday)
  - `first_trading_day_of_month(2025, 1)` returns 20250102 (Jan 1 is holiday)
  - Correctly skips weekends and holidays
- **Parallelizable**: YES (independent)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 1.4: Preload Universe Data
- [ ] Before selection, load all tradeable stocks into provider cache:
  ```rust
  for symbol in &universe {
      provider.load_symbol(&symbol).await?;
  }
  ```
- [ ] After loading, selection functions can use cached data via `provider.get_ohlcv()`
- [ ] Note: `load_symbol(&mut self)` requires mutable access, but `get_ohlcv(&self)` does not
- **Acceptance Criteria**: All 12 stocks cached in provider before selection begins
- **Parallelizable**: NO (must complete before Phase 2)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

---

## Phase 2: Signal-Based Stock Selection

### Selection Parameters (All Methods)
- **K = 1**: Return the single highest-scoring stock from each selection method
- **Lookback**: Uses only data up to selection date - 1 day
- **Selection Date**: First trading day of each month (from Task 1.3)

### Task 2.1: Implement Momentum Selection
- [ ] Create `select_by_momentum(universe: &[Symbol], lookback: usize, selection_date: i32, provider: &ParquetDataProvider) -> Option<Symbol>`
- [ ] For each stock, get OHLCV data ending before selection_date
- [ ] Calculate N-day return: `(close[date-1] - close[date-lookback]) / close[date-lookback]`
- [ ] Return stock with highest momentum (K=1)
- [ ] **BIAS CHECK**: Assert `max(bar.date) < selection_date` for all accessed data
- **Acceptance Criteria**: 
  - `select_by_momentum(universe, 20, 20250901)` returns stock with highest Aug 2025 return
  - Function only accesses data where `date <= 20250829` (last trading day of Aug)
  - Returns None if insufficient historical data
- **Parallelizable**: NO (depends on Task 1.4)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 2.2: Implement Volume Breakout Selection
- [ ] Create `select_by_volume(universe: &[Symbol], lookback: usize, selection_date: i32, provider: &ParquetDataProvider) -> Option<Symbol>`
- [ ] Calculate average volume over lookback period for each stock
- [ ] Calculate volume ratio: `vol[last_day] / avg_vol`
- [ ] Return stock with highest volume ratio (K=1)
- [ ] **BIAS CHECK**: Only uses data where `bar.date < selection_date`
- **Acceptance Criteria**:
  - Returns stock with volume[last_day] > 1.5 × average
  - If no stock qualifies, return stock with highest volume ratio
- **Parallelizable**: YES (with Task 2.1 after 1.4 complete)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 2.3: Implement Relative Strength Selection
- [ ] Create `select_by_rs(universe: &[Symbol], lookback: usize, selection_date: i32, provider: &ParquetDataProvider) -> Option<Symbol>`
- [ ] **Benchmark**: Use `069500` (KODEX200 ETF) as KOSPI proxy
- [ ] Calculate each stock's N-day return
- [ ] Calculate benchmark's N-day return
- [ ] Relative strength = stock_return - benchmark_return
- [ ] Return stock with highest RS (K=1)
- [ ] **BIAS CHECK**: Only uses data where `bar.date < selection_date`
- **Acceptance Criteria**:
  - If benchmark data unavailable for date range, log warning and return None
  - RS calculation uses same lookback period for stock and benchmark
- **Parallelizable**: YES (with Task 2.1, 2.2)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 2.4: Implement Mean Reversion Selection
- [ ] Create `select_by_oversold(universe: &[Symbol], lookback: usize, selection_date: i32, provider: &ParquetDataProvider) -> Option<Symbol>`
- [ ] For each stock, calculate: `(close[last_day] - max_high[lookback]) / max_high[lookback]`
- [ ] Return stock with lowest (most negative) value - most oversold (K=1)
- [ ] **BIAS CHECK**: Only uses data where `bar.date < selection_date`
- **Acceptance Criteria**:
  - Returns stock that is furthest below its N-day high
  - This is a contrarian bet on reversal
- **Parallelizable**: YES (with Task 2.1, 2.2, 2.3)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 2.5: Implement Random Selection (Benchmark)
- [ ] Create `select_random(universe: &[Symbol], selection_date: i32) -> Option<Symbol>`
- [ ] Use deterministic seed based on date for reproducibility: `seed = selection_date as u64`
- [ ] Return random stock from universe
- **Acceptance Criteria**: Same date always returns same stock (deterministic)
- **Parallelizable**: YES
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

---

## Phase 3: Entry Timing Strategies

### Task 3.1: Copy Bias-Free Entry Functions
- [ ] **COPY** (not import) the following functions from `leader_follower_strategy.rs` into `leader_blind_backtest.rs`:
  - `entry_at_day(day: usize) -> impl Fn(&[OHLCV]) -> Option<usize>` (lines 121-125)
  - `entry_gap_down(threshold: f64, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize>` (lines 129-141)
  - `entry_two_up_days(bars: &[OHLCV]) -> Option<usize>` (lines 161-170)
  - `entry_pullback_from_high(threshold: f64, lookback: usize, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize>` (lines 174-189)
- [ ] These functions are private in the original file (not `pub`), so they cannot be imported
- [ ] All functions use `&[OHLCV]` input and return `Option<usize>` (entry day index)
- [ ] All functions are verified bias-free: only use bar.open for current day, full OHLCV for previous days
- **Acceptance Criteria**: Functions compile in new file with same behavior
- **Parallelizable**: YES (independent)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

---

## Phase 4: Combined Strategy Framework

### Task 4.0: Define Result Structures
- [ ] Define `BacktestResult` struct:
  ```rust
  #[derive(Debug, Clone)]
  struct BacktestResult {
      strategy_name: String,
      selection_method: String,
      entry_method: String,
      final_value: i64,       // Final portfolio value in KRW
      total_return: f64,      // Total return as percentage
      trades: Vec<TradeResult>,
  }
  
  #[derive(Debug, Clone)]
  struct TradeResult {
      month: String,          // "Sep", "Oct", etc.
      selected_stock: String, // Symbol code
      stock_name: String,     // Korean name
      entry_date: i32,
      entry_price: i64,
      exit_date: i32,
      exit_price: i64,
      return_pct: f64,
  }
  ```
- **Acceptance Criteria**: Structs compile and can hold all required backtest outputs
- **Parallelizable**: YES (independent)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 4.1: Create Strategy Combination Matrix
- [ ] Define `SelectionMethod` enum: 
  - `Momentum` (Task 2.1)
  - `Volume` (Task 2.2)
  - `RelativeStrength` (Task 2.3)
  - `MeanReversion` (Task 2.4)
  - `Random` (Task 2.5 - benchmark)
- [ ] Define `EntryMethod` enum:
  - `Day1` - entry_at_day(0)
  - `Day3` - entry_at_day(2)
  - `GapDown` - entry_gap_down(0.02, 2)
  - `TwoUpDays` - entry_two_up_days()
  - `Pullback` - entry_pullback_from_high(0.03, 5, 3)
- [ ] Create all combinations: 5 selection × 5 entry = 25 strategies
- **Acceptance Criteria**: Enum definitions compile, all 25 combinations enumerable
- **Parallelizable**: NO (depends on Phase 2 and 3)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 4.2: Implement Backtest Runner
- [ ] Create `run_leader_blind_backtest(selection: SelectionMethod, entry: EntryMethod, universe: &[Symbol], provider: &ParquetDataProvider) -> BacktestResult`
- [ ] For each month (Sep, Oct, Nov, Dec 2025):
  1. **Selection Date**: Call `first_trading_day_of_month(2025, month)`
  2. **Selection**: Call selection method with selection_date
  3. **Load Data**: Get OHLCV for selected stock from selection_date to month end
  4. **Entry**: Call entry method to determine entry day index within the month
  5. **Execute**: Enter at `bars[entry_idx].open`, exit at **last bar's close** (last trading day of month in data)
  6. **Record**: Store trade result in TradeResult struct, update portfolio
- [ ] Calculate total return: `(final_value / initial_value - 1.0) * 100.0`
- **Acceptance Criteria**: 
  - Returns BacktestResult with all fields populated
  - Each trade has valid entry_date, entry_price, exit_date, exit_price, return_pct
  - Exit is at the close price of the last trading day of each month as present in loaded data
- **Parallelizable**: NO (sequential dependency)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 4.3: Add Oracle Baseline Comparison
- [ ] Include "Oracle" baseline: hand-picked stocks (심텍→SK하이닉스→에이비엘바이오→에스피지) + Day 1 entry = +615.07%
- [ ] Calculate "selection alpha" for each strategy = strategy_return - random_return
- [ ] Calculate "vs oracle gap" = oracle_return - strategy_return
- **Acceptance Criteria**: Comparison table shows both metrics for each strategy
- **Parallelizable**: NO (depends on Task 4.2)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

---

## Phase 5: Validation & Reporting

### Task 5.1: Bias Detection Validation
- [ ] Add runtime date assertions in selection functions:
  ```rust
  // At selection time T, assert all accessed data is historical
  let max_date = data.iter().map(|b| b.date).max().unwrap_or(0);
  assert!(max_date < selection_date, 
          "Look-ahead bias detected! Selection date: {}, max data date: {}", 
          selection_date, max_date);
  ```
- [ ] Add logging: `println!("Selection for {}: using data up to {}", month, max_date)`
- [ ] In entry functions, verify only bar.open used for current day (code review - already verified in original)
- **Acceptance Criteria**: 
  - Assertion fails loudly if future data accessed
  - Log output shows data cutoff for each selection
- **Parallelizable**: YES (with Task 4.2)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 5.2: Generate Results Report
- [ ] Print comprehensive comparison table:
  ```
  ===========================================================================
  LEADER-BLIND BACKTEST RESULTS (NO LOOK-AHEAD BIAS)
  ===========================================================================
  | Selection      | Entry     | Return  | vs Oracle | vs Random | Selected Stocks  |
  |----------------|-----------|---------|-----------|-----------|------------------|
  | Momentum       | Day1      | +X.XX%  | -Y.YY%    | +Z.ZZ%    | A -> B -> C -> D |
  | Volume         | GapDown   | +X.XX%  | -Y.YY%    | +Z.ZZ%    | E -> F -> G -> H |
  | ...            | ...       | ...     | ...       | ...       | ...              |
  ---------------------------------------------------------------------------
  Oracle (perfect selection + Day1): +615.07%
  Random baseline (avg of Random selections): +XX.XX%
  Best honest strategy: [name] at +XX.XX%
  Selection alpha of best: +XX.XX% vs random
  ```
- [ ] Sort by total return descending
- [ ] Show which stocks each strategy selected for each month
- **Acceptance Criteria**: Table printed with all 25 strategies, readable format
- **Parallelizable**: NO (depends on Task 4.2)
- **File**: `crates/krx-backtest-core/examples/leader_blind_backtest.rs`

### Task 5.3: Run and Analyze
- [ ] Execute: `cargo run --example leader_blind_backtest --release`
- [ ] Document findings in notepad.md under new section "## Leader-Blind Backtest Results"
- [ ] Commit working code with message: `feat(backtest): add leader-blind unbiased strategy testing`
- **Acceptance Criteria**: 
  - Command runs without errors or panics
  - Results documented in notepad.md
  - Code committed to repository
- **Parallelizable**: NO (final step)
- **File**: Terminal output + `notepad.md`

---

## Critical Constraints

### Data Availability Rules

| Decision Point | Available Data |
|----------------|----------------|
| Month N Stock Selection (First trading day of Month N) | All OHLCV for all stocks up to Month N-1 last trading day |
| Day D Entry Decision | All OHLCV up to Day D-1 close, plus Day D open only |
| Exit Decision | Always at month-end close (last bar in loaded data for that month) |

### Forbidden (Look-Ahead Bias)
- ❌ Using Month N performance to select Month N stocks
- ❌ Using Day D high/low/close for Day D entry
- ❌ Knowing which stocks will be "leaders" in advance
- ❌ Using any data from the future

### Required (Bias-Free)
- ✅ Stock selection based on historical performance only (verified by assertions)
- ✅ Entry timing based on historical + current open only
- ✅ Exit at predetermined time (month end close)

---

## Success Criteria

1. **Bias-Free Verification**: All 25 strategies pass runtime look-ahead bias assertions
2. **Realistic Universe**: Test on all 12 available tradeable stocks
3. **Fair Comparison**: Compare signal-based selection vs oracle (perfect) and random selection
4. **Honest Assessment**: Document the "cost of not knowing the future" = oracle_return - best_honest_return
5. **Actionable Results**: Identify if any honest strategy beats random selection significantly

---

## File Structure

```
crates/krx-backtest-core/examples/
├── leader_follower_strategy.rs  (existing - oracle baseline with bias-free entry)
├── leader_blind_backtest.rs     (NEW - fully unbiased test)
```

---

## Estimated Effort

| Phase | Tasks | Effort | Dependencies |
|-------|-------|--------|--------------|
| Phase 1 | 4 | 30 min | None |
| Phase 2 | 5 | 45 min | Phase 1 |
| Phase 3 | 1 | 10 min | None (copy) |
| Phase 4 | 4 | 50 min | Phase 2, 3 |
| Phase 5 | 3 | 20 min | Phase 4 |
| **Total** | **17** | **~2.5 hours** | |

---

## Key Insight

The baseline +615.07% assumes **perfect foresight** in stock selection. A realistic strategy using signals will likely underperform because:
1. Momentum signals lag - by the time a stock shows momentum, some gains are already captured
2. Stock selection is hard - predicting which stock will outperform is the core challenge

**The real questions this plan answers**:
1. How much return do we lose by not knowing the future? (oracle_return - best_honest_return)
2. Can any signal beat random selection? (signal_return vs random_return)
3. Which selection method works best for Korean stocks?
