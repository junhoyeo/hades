# Advanced Custom Backtesting System - Implementation Plan

> **Production-grade plan for advanced stock filtering, selection methods, and ensemble strategies**
> 
> Created: 2024-12-31
> Status: Planning Phase

---

## Executive Summary

This plan implements a sophisticated custom backtesting system with:
1. **Advanced Universe Filtering** - Market cap, trading volume, listing age
2. **Foreign Investor Flow Selection** - 외국인 수급 기반 종목 선정
3. **Ensemble Selection with Weights** - Multi-method combination via UI sliders

---

## Phase 1: Advanced Universe Filtering Backend

### 1.1 Data Schema Updates

**File**: `crates/krx-data/src/lib.rs`
**Parallelizable**: NO (foundation for all other tasks)

- [ ] Add `StockMetrics` struct with:
  ```rust
  pub struct StockMetrics {
      pub symbol: String,
      pub market_cap: Option<i64>,           // 시가총액 (원)
      pub avg_trading_value_20d: Option<i64>, // 20일 평균거래대금 (원)
      pub listing_date: Option<i32>,          // 상장일 (YYYYMMDD)
      pub market_cap_rank: Option<i32>,       // 시가총액 순위
  }
  ```
- [ ] Add SQLite table `stock_metrics` for persistent caching
- [ ] Create index on `market_cap_rank` and `avg_trading_value_20d`

### SQLite Migration

```sql
-- stock_metrics table for caching calculated metrics
CREATE TABLE IF NOT EXISTS stock_metrics (
    symbol TEXT PRIMARY KEY,
    market_cap INTEGER,                    -- 시가총액 (원)
    shares_outstanding INTEGER,            -- 상장주식수
    avg_trading_value_20d INTEGER,         -- 20일 평균거래대금 (원)
    listing_date INTEGER,                  -- 상장일 (YYYYMMDD)
    market_cap_rank INTEGER,               -- 시가총액 순위
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_stock_metrics_rank ON stock_metrics(market_cap_rank);
CREATE INDEX IF NOT EXISTS idx_stock_metrics_trading_value ON stock_metrics(avg_trading_value_20d);
```

**File**: `crates/krx-server/src/db.rs` - add to `run_migrations()` function

### 1.2 Metrics Calculation Service

**File**: `crates/krx-data/src/metrics.rs` (NEW)
**Parallelizable**: YES (with 1.1)

### Market Cap Data Source (DECISION MADE)

**Primary Source**: pykrx library
```python
from pykrx import stock
# Get market cap for all stocks on a date
df = stock.get_market_cap_by_date(date, market="ALL")
# Columns: 시가총액, 거래량, 거래대금, 상장주식수
```

**Storage**: `data/market_cap/YYYYMMDD.parquet`
- Columns: symbol, market_cap, shares_outstanding
- Sync daily via sync_krx_data.py

- [ ] Implement `calculate_market_cap_rank()`:
  - Fetch latest prices from OHLCV data
  - Multiply by shares outstanding (from external data or approximation)
  - Rank stocks by market cap
  
- [ ] Implement `calculate_avg_trading_value()`:
  - Read last 20 trading days from OHLCV
  - Calculate: `avg(close * volume)` for 20 days
  
- [ ] Implement `calculate_listing_age()`:
  - Get first available date in OHLCV data as proxy for listing date
  - Calculate months since listing

### 1.3 Filter Presets Configuration

**File**: `crates/krx-backtest-core/src/filter.rs` (NEW)
**Parallelizable**: NO (depends on 1.1, 1.2)

- [ ] Define `UniverseFilter` struct:
  ```rust
  pub struct UniverseFilter {
      pub market_cap_top_n: Option<u32>,        // e.g., 500 = top 500
      pub min_avg_trading_value: Option<i64>,   // e.g., 1_000_000_000 (1B KRW)
      pub min_listing_months: Option<u32>,      // e.g., 13 months
      pub market: MarketType,                    // KOSPI, KOSDAQ, ALL
  }
  ```

- [ ] Implement `apply_universe_filter()`:
  ```rust
  pub fn apply_universe_filter(
      all_stocks: &[StockMetrics],
      filter: &UniverseFilter,
      reference_date: i32,
  ) -> Vec<String>  // Returns filtered symbol list
  ```

- [ ] Pre-built filter presets:
  - `Conservative`: Top 500 market cap, >1B KRW/day, >13 months listed
  - `Moderate`: Top 1000 market cap, >500M KRW/day, >6 months listed
  - `Aggressive`: All stocks, >100M KRW/day, >3 months listed

### 1.4 Backend API for Custom Filters

**File**: `crates/krx-server/src/routes/backtest.rs`
**Parallelizable**: NO (depends on 1.3)

- [ ] Extend `BacktestConfig` to include:
  ```rust
  pub struct BacktestConfig {
      // Existing fields...
      
      // Advanced filtering
      pub custom_filter: Option<CustomFilterConfig>,
  }

  pub struct CustomFilterConfig {
      pub market_cap_top_n: Option<u32>,
      pub min_avg_trading_value: Option<i64>,  // in KRW
      pub min_listing_months: Option<u32>,
  }
  ```

- [ ] Update backtest service to apply custom filters before selection

---

## Phase 2: Foreign Investor Flow Selection Method

### 2.1 Foreign Investor Data Integration

**File**: `crates/krx-data/src/foreign_flow.rs` (NEW)
**Parallelizable**: YES (independent module)

- [ ] Define data structures:
  ```rust
  pub struct ForeignFlowData {
      pub symbol: String,
      pub date: i32,
      pub net_buy_volume: i64,      // 순매수량
      pub net_buy_value: i64,       // 순매수금액
      pub foreign_holding_ratio: f64, // 외국인 보유비율
  }
  ```

### Foreign Investor Data Source (DECISION MADE)

**Primary Source**: pykrx library
```python
from pykrx import stock
# Get net purchases by foreign investors
df = stock.get_market_net_purchases_of_equities_by_ticker(
    start_date, end_date, market="ALL", investor="외국인"
)
# Columns: 매도거래량, 매수거래량, 순매수거래량, 매도거래대금, 매수거래대금, 순매수거래대금
```

**Storage**: `data/foreign_flow/YYYYMM.parquet`
- Columns: symbol, date, net_buy_volume, net_buy_value
- Sync monthly via new script

**Fallback**: If data unavailable for a stock, assign neutral score (50th percentile)

- [ ] Implement `ForeignFlowLoader`:
  - `load_from_csv(path: &Path) -> Vec<ForeignFlowData>`
  - `calculate_n_day_flow(symbol: &str, days: u32) -> ForeignFlowMetrics`

### 2.2 Foreign Flow Selection Method

**File**: `crates/krx-backtest-core/src/strategy/selection.rs`
**Parallelizable**: NO (depends on 2.1)

- [ ] Add `SelectionMethod::ForeignFlow` variant:
  ```rust
  pub enum SelectionMethod {
      Momentum,
      VolumeBreakout,
      ForeignFlow(ForeignFlowParams),  // NEW
      Random,
  }

  pub struct ForeignFlowParams {
      pub lookback_days: u32,        // 수급 확인 기간 (e.g., 5, 10, 20일)
      pub metric: ForeignFlowMetric, // NetBuyVolume, NetBuyValue, HoldingRatioChange
      pub top_n: u32,                // 상위 N개 종목 선정
  }
  ```

- [ ] Implement selection logic:
  ```rust
  fn select_by_foreign_flow(
      candidates: &[String],
      flow_data: &HashMap<String, ForeignFlowData>,
      params: &ForeignFlowParams,
  ) -> Vec<String>
  ```

### 2.3 Foreign Flow Data Sync Script

**File**: `scripts/sync_foreign_flow.py` (NEW)
**Parallelizable**: YES (with 2.1)

- [ ] Python script to fetch and store foreign flow data:
  - Connect to KRX data portal or alternative source
  - Parse and normalize data format
  - Save to `data/foreign_flow/YYYYMM.parquet`
  
- [ ] Add to data sync cron job or manual trigger

---

## Phase 3: Ensemble Selection with Weight Sliders

### 3.1 Ensemble Selection Backend

**File**: `crates/krx-backtest-core/src/strategy/ensemble.rs` (NEW)
**Parallelizable**: NO (depends on 2.2)

- [ ] Define ensemble configuration:
  ```rust
  pub struct EnsembleConfig {
      pub methods: Vec<WeightedMethod>,
  }

  pub struct WeightedMethod {
      pub method: SelectionMethod,
      pub weight: f64,  // 0.0 to 1.0, all weights must sum to 1.0
  }
  ```

- [ ] Implement ensemble scoring:
  ```rust
  pub fn ensemble_select(
      candidates: &[String],
      config: &EnsembleConfig,
      market_data: &MarketData,
  ) -> Vec<(String, f64)>  // (symbol, combined_score)
  ```

- [ ] Scoring algorithm:
  1. For each method, calculate normalized scores (0-100) for all candidates
  2. Multiply each score by method weight
  3. Sum weighted scores for final ranking
  4. Select top N stocks by combined score

### 3.2 Backend API for Ensemble

**File**: `crates/krx-server/src/routes/backtest.rs`
**Parallelizable**: NO (depends on 3.1)

- [ ] Extend API to accept ensemble configuration:
  ```json
  {
    "selection": {
      "type": "ensemble",
      "methods": [
        { "method": "momentum", "weight": 0.4 },
        { "method": "volume_breakout", "weight": 0.3 },
        { "method": "foreign_flow", "weight": 0.3, "params": { "lookback_days": 10 } }
      ]
    }
  }
  ```

- [ ] Validate weights sum to 1.0 (or normalize automatically)

---

## Phase 4: Frontend UI for Advanced Filtering

### 4.1 Advanced Filter Form Component

**File**: `frontend/src/components/forms/AdvancedFilterForm.tsx` (NEW)
**Parallelizable**: YES (with backend tasks)

- [ ] Create collapsible "고급 필터" section in BacktestConfigForm
- [ ] Add filter inputs:
  ```tsx
  <div className="space-y-4">
    <h3>대상 종목 필터</h3>
    
    {/* Market Cap Filter */}
    <label>시가총액 순위</label>
    <input type="number" placeholder="상위 N위" />
    <span>예: 500 = 상위 500개 종목만</span>
    
    {/* Trading Volume Filter */}
    <label>20일 평균거래대금</label>
    <input type="number" placeholder="최소 금액 (억원)" />
    <span>예: 10 = 10억원 이상</span>
    
    {/* Listing Age Filter */}
    <label>상장 기간</label>
    <input type="number" placeholder="최소 개월" />
    <span>예: 13 = 상장 후 13개월 이상</span>
  </div>
  ```

- [ ] Add preset buttons:
  - "보수적" (Conservative): Top 500, 10억+, 13개월+
  - "중립" (Moderate): Top 1000, 5억+, 6개월+
  - "공격적" (Aggressive): 전체, 1억+, 3개월+

### 4.2 Ensemble Selection UI with Sliders

**File**: `frontend/src/components/forms/EnsembleSelector.tsx` (NEW)
**Parallelizable**: YES (with 4.1)

- [ ] Create selection method picker with weight sliders:
  ```tsx
  <div className="space-y-4">
    <h3>종목 선정 방식</h3>
    
    {/* Single Method vs Ensemble Toggle */}
    <ToggleGroup>
      <Toggle value="single">단일 방식</Toggle>
      <Toggle value="ensemble">앙상블</Toggle>
    </ToggleGroup>
    
    {/* Ensemble Methods with Sliders */}
    {isEnsemble && (
      <div className="space-y-3">
        <MethodSlider 
          method="momentum" 
          label="모멘텀" 
          weight={weights.momentum}
          onChange={...}
        />
        <MethodSlider 
          method="volume_breakout" 
          label="거래량 돌파" 
          weight={weights.volumeBreakout}
          onChange={...}
        />
        <MethodSlider 
          method="foreign_flow" 
          label="외국인 수급" 
          weight={weights.foreignFlow}
          onChange={...}
        />
        
        {/* Weight visualization */}
        <WeightBar weights={weights} />
        <span>합계: {totalWeight}% {totalWeight !== 100 && '⚠️'}</span>
      </div>
    )}
  </div>
  ```

- [ ] Implement auto-normalization when weights don't sum to 100%
- [ ] Add visual weight distribution bar

### 4.3 Types and API Updates

**File**: `frontend/src/lib/types.ts`
**Parallelizable**: YES (with 4.1, 4.2)

- [ ] Add TypeScript types:
  ```typescript
  export interface CustomFilterConfig {
    market_cap_top_n?: number;
    min_avg_trading_value?: number;  // in 억원
    min_listing_months?: number;
  }

  export interface EnsembleMethod {
    method: 'momentum' | 'volume_breakout' | 'foreign_flow';
    weight: number;  // 0-1
    params?: Record<string, unknown>;
  }

  export interface BacktestConfig {
    // Existing...
    custom_filter?: CustomFilterConfig;
    selection_ensemble?: EnsembleMethod[];
  }
  ```

### 4.4 Slider Component

**File**: `frontend/src/components/ui/WeightSlider.tsx` (NEW)
**Parallelizable**: YES (with 4.2)

- [ ] Create reusable slider component:
  ```tsx
  interface WeightSliderProps {
    label: string;
    value: number;        // 0-100
    onChange: (value: number) => void;
    min?: number;
    max?: number;
    step?: number;
    disabled?: boolean;
  }
  ```

- [ ] Features:
  - Smooth dragging with real-time update
  - Number input for precise values
  - Color-coded based on weight (low=gray, high=blue)
  - Tooltip showing exact percentage

---

## Phase 5: Integration & Testing

### 5.1 End-to-End Integration

**Parallelizable**: NO (final integration)

- [ ] Wire up frontend form to backend API
- [ ] Add validation for filter ranges
- [ ] Add loading states during backtest
- [ ] Display filter criteria in strategy results

### 5.2 Unit Tests

**File**: `crates/krx-backtest-core/src/tests/` (NEW)
**Parallelizable**: YES

- [ ] Test `UniverseFilter`:
  - Filter by market cap rank
  - Filter by trading volume
  - Filter by listing age
  - Combined filters
  
- [ ] Test `ForeignFlowSelection`:
  - Top N selection by net buy
  - Edge cases (missing data, all negative)
  
- [ ] Test `EnsembleSelection`:
  - Weight normalization
  - Score aggregation
  - Tie-breaking

### 5.3 Documentation

**File**: `docs/advanced-backtesting.md` (NEW)
**Parallelizable**: YES

- [ ] Document filter parameters and their effects
- [ ] Document selection methods and scoring
- [ ] Document ensemble configuration
- [ ] Add example configurations with expected results

### Verification Commands

```bash
# Test market cap data sync
python scripts/sync_krx_data.py --market-cap --date 20241231

# Test foreign flow data sync  
python scripts/sync_foreign_flow.py --month 202412

# Test backend filtering API
curl -X POST http://localhost:3001/api/backtest/run \
  -H "Content-Type: application/json" \
  -d '{"custom_filter": {"market_cap_top_n": 500, "min_avg_trading_value": 1000000000}}'

# Run unit tests
cargo test -p krx-backtest-core filter
cargo test -p krx-backtest-core foreign
cargo test -p krx-backtest-core ensemble
```

---

## Implementation Order (Critical Path)

```
Phase 1 (Backend Filtering)
├── 1.1 Data Schema ────────────────┐
├── 1.2 Metrics Calculation ────────┤
│   └── 1.3 Filter Presets ─────────┤
│       └── 1.4 Backend API ────────┘

Phase 2 (Foreign Flow) - Can start parallel with Phase 1
├── 2.1 Data Integration ───────────┐
├── 2.3 Sync Script ────────────────┤
│   └── 2.2 Selection Method ───────┘

Phase 3 (Ensemble) - Depends on Phase 2
├── 3.1 Ensemble Backend ───────────┐
│   └── 3.2 Ensemble API ───────────┘

Phase 4 (Frontend) - Can start parallel with Phase 1
├── 4.3 Types ──────────────────────┐
├── 4.4 Slider Component ───────────┤
├── 4.1 Filter Form ────────────────┤
│   └── 4.2 Ensemble Selector ──────┘

Phase 5 (Integration)
├── 5.1 E2E Integration ────────────┐
├── 5.2 Unit Tests ─────────────────┤
│   └── 5.3 Documentation ──────────┘
```

---

## Estimated Timeline

| Phase | Tasks | Estimated Time | Dependencies |
|-------|-------|----------------|--------------|
| 1 | Backend Filtering | 4-6 hours | None |
| 2 | Foreign Flow | 4-6 hours | Partial Phase 1 |
| 3 | Ensemble | 2-3 hours | Phase 2 |
| 4 | Frontend UI | 4-6 hours | Phase 1-3 Types |
| 5 | Integration | 2-3 hours | All |

**Total: ~16-24 hours**

---

## Data Sources

### Foreign Investor Data
1. **KRX 정보데이터시스템** (data.krx.co.kr)
   - API access for institutional investors
   - Daily foreign investor trading data
   
2. **KOSCOM CHECK** (check.koscom.co.kr)
   - Real-time foreign ownership data
   
3. **Alternative: Naver Finance**
   - `https://finance.naver.com/item/frgn.naver?code={symbol}`
   - Parse HTML for foreign trading data

### Market Cap Data
1. Calculate from OHLCV: `close_price * total_shares`
2. Source for shares outstanding:
   - KRX listing info
   - Company financial reports (DART)

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| Foreign data unavailable | Graceful fallback to other methods |
| Market cap calculation inaccurate | Use official KRX market cap if available |
| Slider UX complexity | Add preset buttons for common configurations |
| Performance with large universe | Pre-calculate and cache metrics daily |

---

## Success Criteria

- [ ] Users can configure custom stock universe filters
- [ ] Foreign investor flow is a selectable method
- [ ] Ensemble selection works with weight sliders
- [ ] All weights auto-normalize to 100%
- [ ] Backtest results show applied filters
- [ ] UI is intuitive with Korean labels
- [ ] System handles missing data gracefully
