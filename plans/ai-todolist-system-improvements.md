# Hades System Improvements - Comprehensive Plan

**Created**: 2025-12-31
**Status**: Active
**Constraint**: SPOT BUY ONLY (No leverage, no short selling)

## Overview

This plan focuses on high-impact improvements to the Hades Korean stock backtesting system based on extensive research and exploration of the current codebase.

---

## Phase 1: Technical Indicators Library (HIGH IMPACT)
**Effort**: 2-3 days | **Parallelizable**: YES (all indicators are independent)

Add technical indicators to Rust for signal-based trading.

### Tasks

- [x] **TASK-IND-001**: Create indicators module structure
  - File: `crates/krx-backtest-core/src/indicators/mod.rs`
  - Create module with submodules: momentum, trend, volatility, volume
  - **Parallelizable**: NO (foundation for all others)

- [x] **TASK-IND-002**: Implement SMA (Simple Moving Average)
  - File: `crates/krx-backtest-core/src/indicators/trend.rs`
  - Function: `sma(prices: &[f64], period: usize) -> Vec<f64>`
  - Tests: Verify against known values
  - **Parallelizable**: YES (with TASK-IND-003, 004, 005, 006, 007, 008)

- [x] **TASK-IND-003**: Implement EMA (Exponential Moving Average)
  - File: `crates/krx-backtest-core/src/indicators/trend.rs`
  - Function: `ema(prices: &[f64], period: usize) -> Vec<f64>`
  - Use smoothing factor: 2 / (period + 1)
  - **Parallelizable**: YES

- [x] **TASK-IND-004**: Implement RSI (Relative Strength Index)
  - File: `crates/krx-backtest-core/src/indicators/momentum.rs`
  - Function: `rsi(prices: &[f64], period: usize) -> Vec<f64>`
  - Use Wilder's smoothing method
  - Bounds: 0-100, NaN for first `period` values
  - **Parallelizable**: YES

- [x] **TASK-IND-005**: Implement MACD
  - File: `crates/krx-backtest-core/src/indicators/momentum.rs`
  - Function: `macd(prices: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>)` // (macd, signal, histogram)
  - Parameters: Fast=12, Slow=26, Signal=9
  - **Parallelizable**: YES (depends on EMA but can use local impl)

- [x] **TASK-IND-006**: Implement Bollinger Bands
  - File: `crates/krx-backtest-core/src/indicators/volatility.rs`
  - Function: `bollinger_bands(prices: &[f64], period: usize, num_std: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>)` // (upper, middle, lower)
  - Default: 20-period, 2 standard deviations
  - **Parallelizable**: YES

- [x] **TASK-IND-007**: Implement ATR (Average True Range)
  - File: `crates/krx-backtest-core/src/indicators/volatility.rs`
  - Function: `atr(high: &[f64], low: &[f64], close: &[f64], period: usize) -> Vec<f64>`
  - Use Wilder's smoothing
  - **Parallelizable**: YES

- [x] **TASK-IND-008**: Implement Stochastic Oscillator
  - File: `crates/krx-backtest-core/src/indicators/momentum.rs`
  - Function: `stochastic(high: &[f64], low: &[f64], close: &[f64], k_period: usize, d_period: usize) -> (Vec<f64>, Vec<f64>)` // (%K, %D)
  - Default: K=14, D=3
  - **Parallelizable**: YES

- [x] **TASK-IND-009**: Export indicators and run tests
  - File: `crates/krx-backtest-core/src/lib.rs`
  - Add: `pub mod indicators;`
  - Run: `cargo test -p krx-backtest-core`
  - **Parallelizable**: NO (depends on all above)

---

## Phase 2: Frontend Visualizations (HIGH IMPACT for UX)
**Effort**: 2-3 days | **Parallelizable**: YES (all components independent)

Add missing visualizations to the dashboard.

### Tasks

- [x] **TASK-UI-001**: Create Drawdown Chart component
  - File: `frontend/src/components/charts/DrawdownChart.tsx`
  - Show peak-to-trough declines as area chart
  - Red fill for negative drawdown
  - Use Recharts AreaChart
  - **Parallelizable**: YES (with TASK-UI-002, 003, 004)

- [x] **TASK-UI-002**: Create Monthly Returns Heatmap
  - File: `frontend/src/components/charts/MonthlyHeatmap.tsx`
  - Grid layout: Months (rows) x Years (columns)
  - Color scale: Red (negative) to Green (positive)
  - Use CSS Grid or table layout
  - **Parallelizable**: YES

- [x] **TASK-UI-003**: Create Strategy Comparison Chart
  - File: `frontend/src/components/charts/ComparisonChart.tsx`
  - Overlay multiple strategy equity curves
  - Legend with strategy names and final returns
  - Support up to 5 strategies
  - **Parallelizable**: YES

- [x] **TASK-UI-004**: Add Save/Load Configuration
  - File: `frontend/src/hooks/useConfigStorage.ts`
  - Save config to localStorage with name
  - Load saved configs in dropdown
  - Export/import as JSON
  - **Parallelizable**: YES

- [x] **TASK-UI-005**: Add Returns Distribution Chart
  - File: `frontend/src/components/charts/ReturnsDistribution.tsx`
  - Histogram of daily/monthly returns
  - Show mean, std dev, skewness
  - **Parallelizable**: YES

- [x] **TASK-UI-006**: Integrate new charts into Strategy Detail page
  - File: `frontend/src/app/strategies/[id]/page.tsx`
  - Add tabs: Overview, Charts, Trades, Analysis
  - Include DrawdownChart, MonthlyHeatmap, ReturnsDistribution
  - **Parallelizable**: NO (depends on above components)

---

## Phase 3: New Strategies (MEDIUM-HIGH IMPACT)
**Effort**: 2-3 days | **Parallelizable**: YES (strategies are independent)

Implement additional selection and rotation strategies.

### Tasks

- [x] **TASK-STR-001**: Add Mean Reversion Selection
  - File: `crates/krx-backtest-core/src/strategy/mean_reversion.rs`
  - Select stocks with largest Z-score deviations from SMA
  - Parameters: lookback period, z-score threshold
  - **Parallelizable**: YES (with TASK-STR-002, 003, 004)

- [x] **TASK-STR-002**: Add Relative Strength Selection
  - File: `crates/krx-backtest-core/src/strategy/relative_strength.rs`
  - Compare stock momentum vs sector/market benchmark
  - Rank by outperformance (relative momentum)
  - **Parallelizable**: YES

- [x] **TASK-STR-003**: Add Low Volatility Selection
  - File: `crates/krx-backtest-core/src/strategy/low_volatility.rs`
  - Select stocks with lowest ATR or std dev
  - Inverse volatility weighting for portfolio
  - **Parallelizable**: YES

- [x] **TASK-STR-004**: Add Dual Momentum Filter
  - File: `crates/krx-backtest-core/src/strategy/dual_momentum.rs`
  - Absolute momentum: asset vs cash (positive returns)
  - Relative momentum: asset vs benchmark
  - Only invest if BOTH are positive
  - **Parallelizable**: YES

- [x] **TASK-STR-005**: Add SelectionMethod variants to enum
  - File: `crates/krx-backtest-core/src/strategy/mod.rs`
  - Add: `MeanReversion`, `RelativeStrength`, `LowVolatility`
  - Update scoring functions
  - **Parallelizable**: NO (depends on above)

- [x] **TASK-STR-006**: Update API to accept new selection methods
  - File: `crates/krx-server/src/routes/backtest.rs`
  - Parse new selection method names
  - Add to frontend dropdown
  - **Parallelizable**: NO (depends on TASK-STR-005)
  - **COMPLETED**: 2025-12-31 - Wired mean_reversion and low_volatility to backend API

---

## Phase 4: Research Infrastructure (MEDIUM IMPACT)
**Effort**: 2-3 days | **Parallelizable**: PARTIAL

Add tools for multi-year testing and parameter optimization.

### Tasks

- [x] **TASK-RES-001**: Add date range validation for multi-year backtests
  - File: `crates/krx-backtest-core/src/config.rs`
  - Allow start_date from 2020-01-01
  - Handle data gaps gracefully
  - **Parallelizable**: YES (with TASK-RES-002)

- [x] **TASK-RES-002**: Implement parameter sweep utility
  - File: `crates/krx-backtest-core/src/research/parameter_sweep.rs`
  - Grid search over parameter combinations
  - Return sorted results by Sharpe ratio
  - **Parallelizable**: YES

- [x] **TASK-RES-003**: Add walk-forward testing
  - File: `crates/krx-backtest-core/src/research/walk_forward.rs`
  - Rolling window: in-sample (train) + out-of-sample (test)
  - Aggregate out-of-sample results
  - **Parallelizable**: YES

- [x] **TASK-RES-004**: Create multi-year backtest example
  - File: `crates/krx-backtest-core/examples/multi_year_backtest.rs`
  - Test 2022-2024 with monthly rotation
  - Compare strategies across market regimes
  - **Parallelizable**: NO (needs above infrastructure)

---

## Phase 5: Polish & Integration (LOW IMPACT but important)
**Effort**: 1-2 days | **Parallelizable**: YES

Final integration and cleanup.

### Tasks

- [x] **TASK-POL-001**: Add comprehensive indicator tests
  - File: `crates/krx-backtest-core/src/indicators/tests.rs`
  - Property tests: RSI always 0-100, SMA always in range
  - Golden value tests: compare with pandas-ta output
  - **Parallelizable**: YES

- [x] **TASK-POL-002**: Update frontend types for new features
  - File: `frontend/src/lib/types.ts`
  - Add new selection method types
  - Add chart data types for new visualizations
  - **Parallelizable**: YES

- [x] **TASK-POL-003**: Add Korean labels for new features
  - Files: Various frontend components
  - Selection methods: 평균회귀, 상대강도, 저변동성
  - Charts: 드로다운, 월별수익률, 분포도
  - **Parallelizable**: YES

- [x] **TASK-POL-004**: Run full build and test suite
  - Commands: `cargo test --workspace`, `npm run build`
  - Fix any warnings or errors
  - **Parallelizable**: NO (final verification)

---

## Effort Summary

| Phase | Tasks | Estimated Days | Parallelizable |
|-------|-------|----------------|----------------|
| Phase 1: Indicators | 9 | 2-3 | YES (8 of 9) |
| Phase 2: Frontend | 6 | 2-3 | YES (5 of 6) |
| Phase 3: Strategies | 6 | 2-3 | YES (4 of 6) |
| Phase 4: Research | 4 | 2-3 | PARTIAL |
| Phase 5: Polish | 4 | 1-2 | YES (3 of 4) |
| **TOTAL** | **29** | **9-14 days** | |

With parallel execution: **5-7 days**

---

## Success Criteria

- [x] All 7 technical indicators implemented and tested
- [x] 5 new frontend visualizations working
- [x] 3 new selection strategies available in UI (MeanReversion, LowVolatility, DualMomentum)
- [x] Multi-year backtesting works (2022-2024)
- [x] Full test suite passes: `cargo test --workspace`
- [x] Frontend builds: `npm run build`
- [x] No clippy warnings: `cargo clippy --workspace`

---

## Key Constraints

1. **SPOT BUY ONLY** - No leverage, no short selling, no margin
2. **Korean Market Rules** - All existing VI, tick size, transaction cost rules apply
3. **Backwards Compatible** - Existing API endpoints must continue working
4. **No Breaking Changes** - Existing frontend routes must work

---

## References

- idea_bank/indicator-library-20251230-030000.md - RSI implementation details
- research/monthly-rotation-sector-timing-research-round-2.md - Strategy findings
- Librarian research on trading signals and UI patterns
