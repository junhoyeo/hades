# Korean Stock (KOSPI/KOSDAQ) Backtesting System - Implementation Plan

> **Created**: 2025-12-30 01:36:31 KST
> **Machine**: darwin (macOS)
> **Project**: hades/krx-backtest
> **Goal**: Build a production-grade Rust backtesting system for Korean domestic stocks, adopting vibequant's proven architecture
> **Reference**: ~/vibequant/packages/backtesting-core/

---

## Completed Work (Previous Phase)

- [x] Initialize Cargo workspace with crates/ directory structure
- [x] Create tossinvest crate with proper module structure
- [x] Implement core Client with reqwest, cookie support, builder pattern
- [x] Implement type-safe models (Money<Currency>, StockCode, TradeType)
- [x] Implement PriceService (quotes, ticks)
- [x] Implement DashboardService (portfolio)
- [x] Implement OrderService (buy, sell, cancel, pending, completed)

---

## Phase 0: Project Setup & Workspace Configuration

### 0.1 Workspace Initialization
- [ ] **[TASK-001]** Update root `Cargo.toml` to workspace format with members: `tossinvest`, `krx-market`, `krx-data`, `krx-backtest-core`
  - **File**: `Cargo.toml`
  - **Verification**: `cargo check` succeeds with empty crates
  - **Parallelizable**: NO (foundational)

- [ ] **[TASK-002]** Create `crates/krx-market/Cargo.toml` with dependencies: `thiserror`, `chrono`, `rust_decimal`, `serde`
  - **File**: `crates/krx-market/Cargo.toml`
  - **Verification**: File exists with correct dependencies
  - **Parallelizable**: YES (with TASK-003, TASK-004)

- [ ] **[TASK-003]** Create `crates/krx-data/Cargo.toml` with dependencies: `thiserror`, `chrono`, `async-trait`, `tokio`, `parquet`, `arrow`
  - **File**: `crates/krx-data/Cargo.toml`
  - **Verification**: File exists with correct dependencies
  - **Parallelizable**: YES (with TASK-002, TASK-004)

- [ ] **[TASK-004]** Create `crates/krx-backtest-core/Cargo.toml` with dependencies: `pyo3`, `numpy`, `ndarray`, `rayon`, `thiserror`
  - **File**: `crates/krx-backtest-core/Cargo.toml`
  - **Verification**: File exists with correct dependencies
  - **Parallelizable**: YES (with TASK-002, TASK-003)

- [ ] **[TASK-005]** Create initial `lib.rs` stub files for all three new crates with module declarations
  - **Files**: `crates/krx-market/src/lib.rs`, `crates/krx-data/src/lib.rs`, `crates/krx-backtest-core/src/lib.rs`
  - **Verification**: `cargo check --workspace` succeeds
  - **Parallelizable**: NO (depends on TASK-002, TASK-003, TASK-004)

---

## Phase 1: krx-market Crate (Korean Market Rules)

### 1.1 Core Types & Tick Size Rules
- [ ] **[TASK-101]** Implement `KoreaMarket` enum with `Kospi` and `Kosdaq` variants, derive `Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize`
  - **File**: `crates/krx-market/src/market.rs`
  - **Verification**: Unit test `test_korea_market_serialization` passes
  - **Parallelizable**: NO (foundational for this phase)

- [ ] **[TASK-102]** Implement `tick_size_krw(price: i64) -> Result<i64, TickError>` function with **DATA-DRIVEN** KRX tick table
  - **File**: `crates/krx-market/src/tick.rs`
  - **CRITICAL**: Tick table must be **configurable/data-driven** due to conflicting authoritative sources:
    - **Source A** (older): <1000=1, <5000=5, <10000=10, <50000=50, <100000=100, <500000=500, >=500000=1000
    - **Source B** (2023+ possible): <2000=1, <5000=5, <20000=10, <50000=50, <200000=100, <500000=500, >=500000=1000
  - **Implementation**:
    ```rust
    struct TickTier { threshold: i64, tick_size: i64 }
    
    struct TickTable {
      tiers: Vec<TickTier>,  // Sorted by threshold ascending
      effective_from: i32,   // YYYYMMDD
    }
    
    impl TickTable {
      fn load_from_config(path: &Path) -> Result<Self, TickError>;
      fn tick_size(&self, price: i64) -> Result<i64, TickError>;
    }
    ```
  - **Test Cases** (comprehensive boundary tests using DEFAULT table): 
    - `tick_size_krw(500) == 1`
    - `tick_size_krw(1000) == 5`
    - `tick_size_krw(5000) == 10`
    - `tick_size_krw(50000) == 100`
    - `tick_size_krw(500000) == 1000`
    - Boundary tests (1→5): `(999, 1), (1000, 5), (1001, 5)`
    - Boundary tests (5→10): `(4999, 5), (5000, 10), (5001, 10)`
    - Boundary tests (10→50): `(9999, 10), (10000, 50), (10001, 50)`
    - Boundary tests (50→100): `(49999, 50), (50000, 100), (50001, 100)`
    - Boundary tests (100→500): `(99999, 100), (100000, 500), (100001, 500)`
    - Boundary tests (500→1000): `(499999, 500), (500000, 1000), (500001, 1000)`
    - Edge case: `tick_size_krw(0)` should return `Err(TickError::NonPositivePrice(0))`
    - Edge case: `tick_size_krw(-100)` should return `Err(TickError::NonPositivePrice(-100))`
  - **Verification**: All 18+ test cases pass
  - **Parallelizable**: YES (with TASK-103)

- [ ] **[TASK-102a]** Empirically verify current KRX tick table against real market data
  - **File**: `scripts/verify_tick_table.py` (one-time verification script)
  - **Purpose**: Resolve conflicting authoritative sources by checking real prices
  - **Method**:
    1. Fetch recent trade data for stocks at each price tier boundary
    2. Verify that actual execution prices align with expected tick sizes
    3. Document official KRX regulation reference (if found)
  - **Test Stocks**:
    - Price ~1,000 KRW: Check if 999→1000 or 1999→2000 boundary
    - Price ~5,000 KRW: Check tick transitions
    - Price ~10,000 KRW: Check if 9999→10000 or 19999→20000 boundary
  - **Output**: `data/krx_tick_table_verified.json` with documented source
  - **Verification**: Script runs successfully, tick table documented with source
  - **Parallelizable**: YES (independent research task)

- [ ] **[TASK-103]** Implement `PriceRounding` enum (`Down`, `Up`, `Nearest`) and `snap_to_tick(price: i64, rounding: PriceRounding) -> i64` function
  - **File**: `crates/krx-market/src/tick.rs`
  - **Test Cases**:
    - `snap_to_tick(1003, Down) == 1000`
    - `snap_to_tick(1003, Up) == 1005`
    - `snap_to_tick(1003, Nearest) == 1005`
    - `snap_to_tick(1001, Nearest) == 1000`
  - **Verification**: All 4 test cases pass
  - **Parallelizable**: YES (with TASK-102)

- [ ] **[TASK-104]** Implement `validate_tick_aligned(price: i64) -> Result<(), TickError>` that returns error if price not aligned to tick
  - **File**: `crates/krx-market/src/tick.rs`
  - **Test Cases**:
    - `validate_tick_aligned(1000).is_ok()`
    - `validate_tick_aligned(1003).is_err()`
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-102)

### 1.2 Price Limit Rules (가격제한폭)

> **Historical Context** (우리는 2005년 이후 데이터만 사용)
> | Period | Limit | Notes |
> |--------|-------|-------|
> | 2005 ~ 2015-06-14 | ±15% | Pre-VI era |
> | **2015-06-15 ~** | **±30%** | Current + VI introduced |
>
> For accurate backtesting, apply ±15% before 2015-06-15 and ±30% after.

- [ ] **[TASK-105]** Implement `PriceLimits` struct with `lower: i64` and `upper: i64` fields
  - **File**: `crates/krx-market/src/limits.rs`
  - **Verification**: Struct compiles with `Clone, Copy, Debug`
  - **Parallelizable**: YES (with TASK-102, TASK-103)

- [ ] **[TASK-106]** Implement `calculate_daily_limits(reference_price: i64, limit_pct: f64) -> PriceLimits` with ±30% default, snapped to valid ticks (lower rounded UP, upper rounded DOWN)
  - **File**: `crates/krx-market/src/limits.rs`
  - **Test Cases**:
    - `reference_price=100000, limit=0.30 => lower=70000, upper=130000` (both tick-aligned)
    - `reference_price=53000, limit=0.30 => lower=37100, upper=68900` (tick-aligned to 100)
    - Cross-tier snapping test: `reference_price=50000 (tick=100), limit=0.30 => raw_lower=35000 (tick=50), raw_upper=65000 (tick=100)` - snap using tick at TARGET price, not reference
  - **Verification**: All 3 test cases pass (including cross-tier snapping)
  - **Parallelizable**: NO (depends on TASK-102, TASK-103, TASK-105)

- [ ] **[TASK-106a]** Define `ReferencePriceSource` enum for different limit calculation scenarios
  - **File**: `crates/krx-market/src/limits.rs`
  - **Definition**:
    ```rust
    enum ReferencePriceSource {
      PrevClose,
      AdjustedForCA { adjustment_factor: f64 },
      IPOPrice,
      ReopenAfterHalt
    }
    ```
  - **Verification**: Enum compiles with `Clone, Copy, Debug, PartialEq`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-107]** Implement `validate_within_limits(price: i64, limits: &PriceLimits) -> Result<(), LimitError>` 
  - **File**: `crates/krx-market/src/limits.rs`
  - **Test Cases**:
    - `price=100000, limits=(70000,130000) => Ok`
    - `price=69000, limits=(70000,130000) => Err(BelowLowerLimit)`
    - `price=131000, limits=(70000,130000) => Err(AboveUpperLimit)`
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (depends on TASK-105)

- [ ] **[TASK-107a]** Implement `get_limit_pct_for_date(date: i32) -> f64` for historical backtesting (2005+ only)
  - **File**: `crates/krx-market/src/limits.rs`
  - **Logic**: `if date < 20150615 { 0.15 } else { 0.30 }`
  - **Test Cases**:
    - `get_limit_pct_for_date(20100101) == 0.15`
    - `get_limit_pct_for_date(20150614) == 0.15`
    - `get_limit_pct_for_date(20150615) == 0.30` (transition date)
    - `get_limit_pct_for_date(20250101) == 0.30`
  - **Verification**: All 4 test cases pass
  - **Parallelizable**: YES (simple date check)

### 1.3 Transaction Cost Model (거래세)

> **CRITICAL TAX RATE INFORMATION** (Verified via FSC, broker announcements, Yonhap News Dec 2025)
> 
> Korean transaction tax uses **ADDITIVE model** (rural tax is separate line item, NOT multiplier on STT):
> 
> | Period | Market | STT Rate | Rural Tax | Total | Notes |
> |--------|--------|----------|-----------|-------|-------|
> | Pre-2023 | KOSPI | 0.10% | 0.15% | 0.25% | Legacy rate |
> | Pre-2023 | KOSDAQ | 0.25% | 0.00% | 0.25% | No rural for KOSDAQ |
> | 2023-2024 | KOSPI | 0.05% | 0.15% | 0.20% | Tax reduction phase |
> | 2023-2024 | KOSDAQ | 0.20% | 0.00% | 0.20% | Tax reduction phase |
> | **2025** | **KOSPI** | **0.00%** | **0.15%** | **0.15%** | STT eliminated! |
> | **2025** | **KOSDAQ** | **0.15%** | **0.00%** | **0.15%** | Rural eliminated |
> | 2026+ | KOSPI | 0.05% | 0.15% | 0.20% | STT returns |
> 
> **Sources**: Business Korea Dec 2025, Yonhap News, FSC announcements

- [ ] **[TASK-108]** Implement `Side` enum with `Buy` and `Sell` variants
  - **File**: `crates/krx-market/src/fees.rs`
  - **Verification**: Enum compiles with `Clone, Copy, Debug, PartialEq, Eq`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-109]** Implement `KoreanTransactionCostModel` struct with **ADDITIVE** dated schedule support
  - **File**: `crates/krx-market/src/fees.rs`
  - **Structs**:
    ```rust
    /// Tax rates for a specific period - ADDITIVE model (rural is separate, NOT multiplier)
    struct TaxSchedule {
      effective_from: i32,    // YYYYMMDD
      effective_to: i32,      // YYYYMMDD  
      market: KoreaMarket,
      stt_rate: f64,          // Securities Transaction Tax (on notional)
      rural_tax_rate: f64,    // Agricultural/Rural Tax (SEPARATE on notional, NOT multiplier!)
    }
    
    struct TaxRates {
      stt_rate: f64,
      rural_tax_rate: f64,
    }
    
    impl TaxRates {
      /// Total sell-side tax rate = STT + Rural (ADDITIVE)
      fn total_rate(&self) -> f64 {
        self.stt_rate + self.rural_tax_rate
      }
    }
    
    struct KoreanTransactionCostModel {
      commission_bps: f64,
      tax_schedules: Vec<TaxSchedule>,
      min_commission_krw: i64,
    }
    ```
  - **Historical Tax Schedules** (data-driven, NOT hardcoded rates):
    ```rust
    // Load from config file: data/krx_tax_schedules.json
    vec![
      // Pre-2023
      TaxSchedule { from: 20050101, to: 20221231, market: Kospi, stt: 0.0010, rural: 0.0015 },
      TaxSchedule { from: 20050101, to: 20221231, market: Kosdaq, stt: 0.0025, rural: 0.0000 },
      // 2023-2024
      TaxSchedule { from: 20230101, to: 20241231, market: Kospi, stt: 0.0005, rural: 0.0015 },
      TaxSchedule { from: 20230101, to: 20241231, market: Kosdaq, stt: 0.0020, rural: 0.0000 },
      // 2025 (CURRENT)
      TaxSchedule { from: 20250101, to: 20251231, market: Kospi, stt: 0.0000, rural: 0.0015 },
      TaxSchedule { from: 20250101, to: 20251231, market: Kosdaq, stt: 0.0015, rural: 0.0000 },
      // 2026+ (announced)
      TaxSchedule { from: 20260101, to: 99991231, market: Kospi, stt: 0.0005, rural: 0.0015 },
      TaxSchedule { from: 20260101, to: 99991231, market: Kosdaq, stt: 0.0015, rural: 0.0000 },
    ]
    ```
  - **Method**: `get_tax_rates_for_date(date: i32, market: KoreaMarket) -> Result<TaxRates, FeeError>`
  - **Verification**: Struct compiles, schedule lookup returns correct rates for all periods
  - **Parallelizable**: NO (depends on TASK-108)

- [ ] **[TASK-110]** Implement `KoreanTransactionCostModel::default_2025() -> Self` with **VERIFIED** 2025 rates
  - **File**: `crates/krx-market/src/fees.rs`
  - **2025 Rates** (VERIFIED via FSC Dec 2025):
    - **KOSPI**: `stt_rate: 0.0000` (0.00% - STT eliminated!), `rural_tax_rate: 0.0015` (0.15%)
    - **KOSDAQ**: `stt_rate: 0.0015` (0.15%), `rural_tax_rate: 0.0000` (0.00% - no rural for KOSDAQ)
    - **Total for both**: 0.15% (same, but different composition)
  - **Method**: `get_rates_for_date(yyyymmdd: i32) -> TaxRates` for historical lookups
  - **Test Cases**:
    - `default_2025().get_rates(20250101, Kospi).stt_rate == 0.0000` (STT eliminated)
    - `default_2025().get_rates(20250101, Kospi).rural_tax_rate == 0.0015` (rural remains)
    - `default_2025().get_rates(20250101, Kospi).total_rate() == 0.0015` (0.15% total)
    - `default_2025().get_rates(20250101, Kosdaq).stt_rate == 0.0015` (STT exists)
    - `default_2025().get_rates(20250101, Kosdaq).rural_tax_rate == 0.0000` (no rural)
    - `default_2025().get_rates(20220101, Kospi).stt_rate == 0.0010` (pre-2023 rate)
  - **Verification**: All 6 test cases pass with VERIFIED rates
  - **Parallelizable**: NO (depends on TASK-109)

- [ ] **[TASK-111]** Implement `KoreanTransactionCostModel::total_fee_krw(market: KoreaMarket, side: Side, notional_krw: i64, date: i32) -> i64` with asymmetric tax (sell-only)
  - **File**: `crates/krx-market/src/fees.rs`
  - **Formula** (ADDITIVE model):
    ```rust
    // For SELL orders only (BUY has no tax)
    let rates = self.get_rates_for_date(date, market)?;
    let stt = (notional_krw as f64 * rates.stt_rate) as i64;
    let rural = (notional_krw as f64 * rates.rural_tax_rate) as i64;
    let commission = max(self.min_commission_krw, (notional_krw as f64 * self.commission_bps / 10000.0) as i64);
    total = commission + stt + rural;
    ```
  - **Test Cases** (VERIFIED for 2025 rates):
    - `KOSPI, Buy, 10_000_000, 20250615 => commission only (500 at 5bps)`
    - `KOSPI, Sell, 10_000_000, 20250615 => commission(500) + STT(0) + rural(15000) = 15500`
      - STT = 10M × 0.0000 = 0 (eliminated in 2025!)
      - Rural = 10M × 0.0015 = 15,000
    - `KOSDAQ, Sell, 10_000_000, 20250615 => commission(500) + STT(15000) + rural(0) = 15500`
      - STT = 10M × 0.0015 = 15,000
      - Rural = 10M × 0.0000 = 0 (no rural for KOSDAQ)
    - `KOSPI, Sell, 10_000_000, 20220615 => commission(500) + STT(10000) + rural(15000) = 25500`
      - STT = 10M × 0.0010 = 10,000 (pre-2023 rate)
      - Rural = 10M × 0.0015 = 15,000
  - **Verification**: All 4 test cases pass with VERIFIED rates
  - **Parallelizable**: NO (depends on TASK-109, TASK-110)

### 1.4 Trading Calendar (KRX Holidays)
- [ ] **[TASK-112]** Implement `TradingPhase` enum and `TradingSession` struct with full KRX trading phases
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Definitions**:
    ```rust
    enum TradingPhase {
      PreMarket,        // 08:00-08:30 (order acceptance only)
      OpeningAuction,   // 08:30-09:00 (call auction)
      Continuous,       // 09:00-15:20 (continuous trading)
      ClosingAuction,   // 15:20-15:30 (closing call auction)
      AfterHours,       // 15:40-16:00 (off-exchange trading)
    }
    
    struct TradingSession {
      phases: Vec<(TradingPhase, u16, u16)>,  // (phase, start_minute, end_minute)
    }
    ```
  - **Verification**: All 5 phases defined with correct times
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-113]** Implement `KrxCalendar` struct with `holidays: HashSet<i32>` (YYYYMMDD format), `half_days: HashMap<i32, TradingSession>`
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Verification**: Struct compiles
  - **Parallelizable**: NO (depends on TASK-112)

- [ ] **[TASK-114]** Implement `KrxCalendar::is_trading_day(yyyymmdd: i32) -> bool` checking weekends and holidays
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Test Cases**:
    - `is_trading_day(20250101) == false` (New Year)
    - `is_trading_day(20250102) == true` (Thursday)
    - `is_trading_day(20250104) == false` (Saturday)
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (depends on TASK-113)

- [ ] **[TASK-115]** Implement `KrxCalendar::add_business_days(date: i32, n: i32) -> i32` for T+2 settlement calculation
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Test Cases**:
    - `add_business_days(20250102, 2) == 20250106` (Thu + 2 = Mon, skipping weekend)
    - `add_business_days(20250103, 2) == 20250107` (Fri + 2 = Tue)
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-114)

- [ ] **[TASK-116]** Implement `KrxCalendar::load_2025() -> Self` with hardcoded 2025 Korean holidays (신정, 설날, 삼일절, 어린이날, 석가탄신일, 현충일, 광복절, 추석, 개천절, 한글날, 성탄절)
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Test Cases**:
    - `!calendar.is_trading_day(20250129)` (설날)
    - `!calendar.is_trading_day(20251003)` (개천절)
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-114)

### 1.5 Volatility Interruption (VI) System

> **CRITICAL**: Korea's VI system prevents extreme price movements during continuous trading.
> 
> **VI Thresholds** (per KRX regulation, varies by instrument type):
> | Category | Dynamic VI (Regular) | Dynamic VI (Closing Auction) | Static VI |
> |----------|---------------------|------------------------------|-----------|
> | KOSPI200 constituents | ±3% | ±2% | ±10% |
> | Other KOSPI stocks | ±6% | ±4% | ±10% |
> | KOSDAQ stocks | ±6% | ±4% | ±10% |
> 
> **Cooling Period**: 2 minutes (120 seconds)
> **Max Triggers**: 5 per day per stock

- [ ] **[TASK-119]** Define `VolatilityInterruptionRule` struct with instrument-type awareness
  - **File**: `crates/krx-market/src/vi.rs`
  - **Definition**:
    ```rust
    /// Instrument classification for VI threshold lookup
    enum InstrumentCategory {
      Kospi200,       // KOSPI 200 index constituents (tighter VI)
      KospiOther,     // Other KOSPI stocks
      Kosdaq,         // KOSDAQ stocks
    }
    
    /// VI thresholds for a specific instrument category
    struct ViThresholds {
      dynamic_regular: f64,    // During continuous trading
      dynamic_closing: f64,    // During closing auction (tighter)
      static_threshold: f64,   // From previous close
    }
    
    struct VolatilityInterruptionRule {
      thresholds: HashMap<InstrumentCategory, ViThresholds>,
      cooling_period_seconds: u16, // 120 seconds
      max_triggers_per_day: u8,    // 5 max
    }
    
    impl VolatilityInterruptionRule {
      fn default() -> Self {
        // KOSPI200: 3%/2%/10%, Other: 6%/4%/10%
      }
      
      fn get_threshold(&self, category: InstrumentCategory, phase: TradingPhase) -> f64;
    }
    ```
  - **Verification**: Unit tests for all threshold combinations
  - **Parallelizable**: NO (depends on TASK-101)

- [ ] **[TASK-119a]** Implement KOSPI200 constituent lookup for VI threshold selection
  - **File**: `crates/krx-market/src/vi.rs`
  - **Purpose**: Determine if a stock is KOSPI200 constituent (uses tighter 3% VI)
  - **Implementation**:
    ```rust
    struct Kospi200Index {
      constituents: HashSet<String>,  // Stock codes
      effective_date: i32,            // When this list is valid
    }
    
    impl Kospi200Index {
      fn load(date: i32) -> Result<Self, ViError>;  // Load from data file
      fn is_constituent(&self, symbol: &str) -> bool;
    }
    ```
  - **Data Source**: `data/kospi200_constituents.json` (historical quarterly updates)
  - **Verification**: Returns correct VI threshold based on KOSPI200 membership
  - **Parallelizable**: NO (depends on TASK-119)

- [ ] **[TASK-120]** Implement `check_vi_trigger` with phase-aware thresholds
  - **File**: `crates/krx-market/src/vi.rs`
  - **Signature**:
    ```rust
    fn check_vi_trigger(
      current_price: i64,
      prev_close: i64,
      session_reference: i64,
      category: InstrumentCategory,
      phase: TradingPhase,
      rules: &VolatilityInterruptionRule,
    ) -> Option<ViTrigger>
    ```
  - **Test Cases**:
    - KOSPI200 stock, 3.1% move in regular session → dynamic VI
    - KOSPI200 stock, 2.1% move in closing auction → dynamic VI
    - Non-KOSPI200 stock, 6.1% move → dynamic VI
    - Any stock, 10.1% move from prev close → static VI
    - Move within threshold → None
  - **Verification**: All 5 test cases pass
  - **Parallelizable**: NO (depends on TASK-119)

### 1.6 Trading Session Phases

- [ ] **[TASK-124]** Implement `get_trading_phase(minute: u16) -> TradingPhase` function
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Phase Boundaries**:
    - PreMarket: 480-510 (08:00-08:30)
    - OpeningAuction: 510-540 (08:30-09:00)
    - Continuous: 540-920 (09:00-15:20)
    - ClosingAuction: 920-930 (15:20-15:30)
    - AfterHours: 940-960 (15:40-16:00)
  - **Test Cases**:
    - `get_trading_phase(540) == Continuous` (09:00)
    - `get_trading_phase(920) == ClosingAuction` (15:20)
  - **Verification**: All phase boundaries correct
  - **Parallelizable**: NO (depends on TASK-112)

- [ ] **[TASK-125]** Implement order type compatibility per phase: `is_order_type_allowed(order_type: OrderType, phase: TradingPhase) -> bool`
  - **File**: `crates/krx-market/src/calendar.rs`
  - **Rules**:
    - Limit orders: allowed in all phases
    - Market orders: Continuous phase only
    - At-auction orders: Auction phases only
  - **Verification**: Order type matrix tested
  - **Parallelizable**: NO (depends on TASK-124)

### 1.7 Short Selling Regime

> **CRITICAL**: Korea has implemented 4 major short selling bans since 2008.
> See `docs/korea_short_selling_timeline.md` for full historical data.

- [ ] **[TASK-126]** Define `ShortSellingRegime` struct in krx-market
  - **File**: `crates/krx-market/src/short_selling.rs`
  - **Definition**:
    ```rust
    struct ShortSellingRegime {
      is_banned: bool,
      scope: BanScope,  // All, FinancialsExempt, IndividualsOnly
      reason: &'static str,
      start_date: i32,  // YYYYMMDD
      end_date: Option<i32>,
    }
    
    enum BanScope { All, FinancialsExempt, IndividualsOnly }
    
    fn get_short_selling_regime(date: i32, market: KoreaMarket) -> ShortSellingRegime
    ```
  - **Verification**: Function returns correct regime for known ban dates
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-127]** Implement short selling ban period data loader
  - **File**: `crates/krx-market/src/short_selling.rs`
  - **Data Source**: `docs/korea_short_selling_timeline.md`
  - **Ban Periods**:
    1. 2008-10-01 to 2009-05-31 (Global Financial Crisis)
    2. 2011-08-10 to 2011-11-09 (EU Debt Crisis)
    3. 2020-03-16 to 2021-05-02 (COVID-19)
    4. 2023-11-06 to 2025-03-30 (Naked short crackdown)
  - **Test Cases**:
    - `is_short_banned(20200401, Kospi) == true`
    - `is_short_banned(20220101, Kospi) == false`
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-126)

- [ ] **[TASK-128]** Implement `validate_short_selling(date: i32, market: KoreaMarket) -> Result<(), ShortError>`
  - **File**: `crates/krx-market/src/short_selling.rs`
  - **Usage**: Called before allowing short positions
  - **Returns**: `Err(ShortError::Banned { date, reason })` during ban periods
  - **Verification**: Returns error during ban periods, Ok during normal periods
  - **Parallelizable**: NO (depends on TASK-127)

### 1.8 Module Integration & Public API
- [ ] **[TASK-117]** Create `crates/krx-market/src/lib.rs` with public re-exports: `pub mod market`, `pub mod tick`, `pub mod limits`, `pub mod fees`, `pub mod calendar`, `pub mod vi`, `pub mod short_selling`
  - **File**: `crates/krx-market/src/lib.rs`
  - **Verification**: `cargo doc --package krx-market` succeeds
  - **Parallelizable**: NO (depends on all TASK-1xx including TASK-119-128)

- [ ] **[TASK-118]** Add integration test `tests/krx_rules_integration.rs` testing full order validation flow: tick alignment + price limits + fee calculation
  - **File**: `crates/krx-market/tests/krx_rules_integration.rs`
  - **Test Scenario**: Validate sell order at 53,500 KRW (prev close 50,000), compute fees
  - **Verification**: `cargo test --package krx-market` all tests pass
  - **Parallelizable**: NO (depends on TASK-117)

---

## Phase 2: krx-data Crate (Data Providers)

### 2.1 Core Traits & Types
- [ ] **[TASK-201]** Implement `Symbol` newtype struct wrapping `String` with validation for 6-digit Korean stock codes
  - **File**: `crates/krx-data/src/types.rs`
  - **Test Cases**:
    - `Symbol::try_from("005930").is_ok()`
    - `Symbol::try_from("5930").is_err()` (too short)
    - `Symbol::try_from("00593A").is_err()` (non-digit)
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (foundational)

- [ ] **[TASK-202]** Implement `Candle` struct with fields: `ts: i64` (epoch seconds), `open: i64`, `high: i64`, `low: i64`, `close: i64`, `volume: u64`
  - **File**: `crates/krx-data/src/types.rs`
  - **Verification**: Struct compiles with `Clone, Copy, Debug, PartialEq`
  - **Parallelizable**: YES (with TASK-201)

- [ ] **[TASK-203]** Implement `Candle::validate() -> Result<(), CandleError>` checking OHLC invariants: `low <= open <= high`, `low <= close <= high`
  - **File**: `crates/krx-data/src/types.rs`
  - **Test Cases**:
    - Valid candle passes
    - `high < low` returns `Err(HighLowInversion)`
    - `open > high` returns `Err(OpenAboveHigh)`
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (depends on TASK-202)

- [ ] **[TASK-204]** Implement `MarketSlice` struct representing all assets at one timestamp: `ts: i64`, `symbols: Vec<Symbol>`, `prices: Vec<i64>`, `volumes: Vec<u64>`
  - **File**: `crates/krx-data/src/types.rs`
  - **Verification**: Struct compiles with `Clone, Debug`
  - **Parallelizable**: NO (depends on TASK-201)

### 2.2 DataProvider Trait
- [ ] **[TASK-205]** Define `DataProvider` async trait with methods: `async fn symbols(&self) -> Result<Vec<Symbol>>`, `async fn candles(&self, symbol: &Symbol, start: i64, end: i64) -> Result<Vec<Candle>>`
  - **File**: `crates/krx-data/src/traits.rs`
  - **Verification**: Trait compiles with `async-trait`
  - **Parallelizable**: NO (depends on TASK-201, TASK-202)

- [ ] **[TASK-206]** Define `CrossSectionalDataProvider` trait extending `DataProvider` with: `async fn market_slice(&self, ts: i64) -> Result<MarketSlice>`
  - **File**: `crates/krx-data/src/traits.rs`
  - **Verification**: Trait compiles
  - **Parallelizable**: NO (depends on TASK-205, TASK-204)

### 2.3 Corporate Actions (CRITICAL for accurate backtesting)

> **CRITICAL**: Without corporate action handling, backtests will have significant errors
> around stock splits, dividends, and delistings.

- [ ] **[TASK-227]** Define `CorporateAction` enum with all action types
  - **File**: `crates/krx-data/src/corporate_actions.rs`
  - **Definition**:
    ```rust
    enum CorporateAction {
      Split { ratio: (u32, u32) },  // (old_shares, new_shares), e.g., (1, 2) for 2:1 split
      CashDividend { amount_krw: i64, ex_date: i32 },
      StockDividend { ratio: f64 },
      RightsIssue { ratio: f64, subscription_price: i64 },
      Delisting { reason: DelistReason, final_date: i32, final_price: Option<i64> }
    }
    
    enum DelistReason { Merger, Bankruptcy, Voluntary, RegulatoryViolation, Other }
    ```
  - **Verification**: Enum compiles with `Clone, Debug, Serialize, Deserialize`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-228]** Implement `compute_adjustment_factors(events: &[CorporateAction], dates: &[i32]) -> Vec<f64>`
  - **File**: `crates/krx-data/src/corporate_actions.rs`
  - **Algorithm**:
    - Walk backward from most recent date
    - Apply cumulative adjustment for splits and dividends
  - **Test Cases**:
    - 2:1 split produces 0.5 adjustment factor before split date
    - Dividend adjusts by `(price - div) / price`
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-227)

- [ ] **[TASK-229]** Add `PriceSeriesKind` enum and `candles_adjusted()` method to DataProvider
  - **File**: `crates/krx-data/src/traits.rs`
  - **Definition**:
    ```rust
    enum PriceSeriesKind {
      Raw,           // Unadjusted prices as reported
      SplitAdjusted, // Adjusted for splits only
      TotalReturn,   // Adjusted for splits + dividends
    }
    
    // Add to DataProvider trait:
    async fn candles_adjusted(
      &self, 
      symbol: &Symbol, 
      start: i64, 
      end: i64, 
      kind: PriceSeriesKind
    ) -> Result<Vec<Candle>>;
    ```
  - **Verification**: Method signature compiles
  - **Parallelizable**: NO (depends on TASK-228, TASK-205)

- [ ] **[TASK-230]** Define `SymbolLifecycle` struct for tracking symbol existence
  - **File**: `crates/krx-data/src/universe.rs`
  - **Definition**:
    ```rust
    struct SymbolLifecycle {
      symbol: Symbol,
      listed_date: i32,      // YYYYMMDD
      delisted_date: Option<i32>,
      delist_reason: Option<DelistReason>,
      market: KoreaMarket,
    }
    ```
  - **Verification**: Struct compiles with `Clone, Debug, Serialize, Deserialize`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-231]** Implement point-in-time universe provider
  - **File**: `crates/krx-data/src/universe.rs`
  - **Functions**:
    ```rust
    fn symbols_on(date: i32) -> Result<Vec<Symbol>>
    fn was_tradeable(symbol: &Symbol, date: i32) -> bool
    ```
  - **Test Cases**:
    - Delisted stock not returned after delist date
    - IPO stock not returned before listing date
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-230)

- [ ] **[TASK-232]** Implement delisting handling in portfolio
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Definition**:
    ```rust
    enum DelistingPolicy { ForceZero, UseFinalPrice, Warn }
    
    impl KrwPortfolio {
      fn handle_delisting(&mut self, symbol: &Symbol, policy: DelistingPolicy) -> i64
      // Returns realized P&L from forced liquidation
    }
    ```
  - **Verification**: Delisted position liquidated correctly according to policy
  - **Parallelizable**: NO (depends on TASK-308)

### 2.4 CSV/Parquet Data Adapter
- [ ] **[TASK-207]** Implement `CsvDataProvider` struct with `data_dir: PathBuf` field for loading pykrx-exported CSV files
  - **File**: `crates/krx-data/src/csv.rs`
  - **Verification**: Struct compiles
  - **Parallelizable**: YES (with TASK-208)

- [ ] **[TASK-208]** Implement `ParquetDataProvider` struct with `data_dir: PathBuf` field for loading Parquet files
  - **File**: `crates/krx-data/src/parquet.rs`
  - **Verification**: Struct compiles
  - **Parallelizable**: YES (with TASK-207)

- [ ] **[TASK-209]** Implement `DataProvider` trait for `CsvDataProvider` with CSV parsing using `csv` crate
  - **File**: `crates/krx-data/src/csv.rs`
  - **Test Cases**: Load test CSV with 10 rows, verify candle count
  - **Verification**: Test passes with sample data
  - **Parallelizable**: NO (depends on TASK-207, TASK-205)

- [ ] **[TASK-210]** Implement `DataProvider` trait for `ParquetDataProvider` using `parquet` + `arrow` crates
  - **File**: `crates/krx-data/src/parquet.rs`
  - **Test Cases**: Load test Parquet with 10 rows, verify candle count
  - **Verification**: Test passes with sample data
  - **Parallelizable**: NO (depends on TASK-208, TASK-205)

### 2.5 Memory-Mapped Pack Format (Performance)
- [ ] **[TASK-211]** Define `PackHeader` repr(C) struct: `magic: [u8; 8]`, `version: u32`, `time_len: u32`, `asset_len: u32`, `ts_off: u64`, `sym_off: u64`, `data_off: u64`
  - **File**: `crates/krx-data/src/pack.rs`
  - **Verification**: `std::mem::size_of::<PackHeader>() == 48`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-212]** Implement `PackView` struct using `memmap2::Mmap` for zero-copy data access
  - **File**: `crates/krx-data/src/pack.rs`
  - **Verification**: Struct compiles
  - **Parallelizable**: NO (depends on TASK-211)

- [ ] **[TASK-213]** Implement `PackView::open(path: &Path) -> io::Result<Self>` with magic number validation "KRXPACK1"
  - **File**: `crates/krx-data/src/pack.rs`
  - **Test Cases**:
    - Valid pack file opens successfully
    - Invalid magic returns error
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-212)

- [ ] **[TASK-214]** Implement `PackView::row(t: usize) -> &[f32]` returning zero-copy slice of all asset prices at timestamp t
  - **File**: `crates/krx-data/src/pack.rs`
  - **Test Cases**: `row(0).len() == asset_len`
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-213)

- [ ] **[TASK-215]** Implement `PackCompiler` struct with `compile(candles: &[Vec<Candle>], output: &Path) -> io::Result<()>` to create pack files from candle data
  - **File**: `crates/krx-data/src/pack.rs`
  - **Test Cases**: Compile 10 symbols × 100 days, verify roundtrip
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-214)

### 2.6 Market Data Fetchers (API Integration)

> **Data Sources** (우선순위):
> 1. **한국투자증권 Open API** - Official brokerage API (requires account)
> 2. **pykrx** - KRX direct scraping via Python subprocess
> 3. **FinanceDataReader** - Multi-source aggregator via Python subprocess
> 4. **tossinvest** - Existing crate for real-time quotes

- [ ] **[TASK-217]** Implement `KisApiClient` struct for 한국투자증권 Open API with OAuth2 token management
  - **File**: `crates/krx-data/src/fetchers/kis.rs`
  - **Features**:
    - OAuth2 token refresh (24-hour expiry, refresh every 6 hours)
    - Rate limiting (10 req/sec personal, 20 req/sec corporate)
    - Retry with exponential backoff on 429/5xx
  - **Endpoints**:
    - `GET /uapi/domestic-stock/v1/quotations/inquire-daily-price` (daily OHLCV)
    - `GET /uapi/domestic-stock/v1/quotations/inquire-price` (current price)
  - **Verification**: Can fetch Samsung (005930) daily data for last 30 days
  - **Parallelizable**: NO (foundational for fetchers)

- [ ] **[TASK-218]** Implement `KisApiClient::fetch_daily_ohlcv(symbol: &str, start: i32, end: i32) -> Result<Vec<Candle>>`
  - **File**: `crates/krx-data/src/fetchers/kis.rs`
  - **Test Cases**:
    - Fetch 005930 for 20240101-20240131, verify 20+ candles returned
    - Handle pagination for long date ranges
  - **Verification**: Test passes with valid API credentials (skip in CI without creds)
  - **Parallelizable**: NO (depends on TASK-217)

- [ ] **[TASK-219]** Implement `KisApiClient::fetch_stock_list(market: KoreaMarket) -> Result<Vec<StockInfo>>`
  - **File**: `crates/krx-data/src/fetchers/kis.rs`
  - **StockInfo**: `symbol: String, name: String, market: KoreaMarket, listed_date: Option<i32>`
  - **Verification**: Returns 800+ stocks for KOSPI, 1500+ for KOSDAQ
  - **Parallelizable**: NO (depends on TASK-217)

- [ ] **[TASK-220]** Implement `PykrxBridge` struct for calling pykrx Python library via subprocess
  - **File**: `crates/krx-data/src/fetchers/pykrx.rs`
  - **Approach**: 
    - Spawn Python subprocess with inline script
    - Pass parameters via command line args
    - Return JSON via stdout
  - **Requirements**: Python 3.8+ with `pykrx` installed
  - **Verification**: Can execute `stock.get_market_ohlcv()` via bridge
  - **Parallelizable**: YES (independent of TASK-217)

- [ ] **[TASK-221]** Implement `PykrxBridge::fetch_daily_ohlcv(symbol: &str, start: &str, end: &str) -> Result<Vec<Candle>>`
  - **File**: `crates/krx-data/src/fetchers/pykrx.rs`
  - **Python Script**:
    ```python
    from pykrx import stock
    import json
    df = stock.get_market_ohlcv(start, end, symbol)
    print(df.to_json(orient='records'))
    ```
  - **Test Cases**: Fetch 005930 for 2024, verify ~250 trading days
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-220)

- [ ] **[TASK-222]** Implement `PykrxBridge::fetch_all_symbols(date: &str, market: &str) -> Result<Vec<String>>`
  - **File**: `crates/krx-data/src/fetchers/pykrx.rs`
  - **Python Script**:
    ```python
    from pykrx import stock
    tickers = stock.get_market_ticker_list(date, market=market)
    print(json.dumps(tickers))
    ```
  - **Verification**: Returns valid symbol list for given date
  - **Parallelizable**: NO (depends on TASK-220)

- [ ] **[TASK-223]** Implement `DataFetcher` trait unifying all data sources
  - **File**: `crates/krx-data/src/fetchers/mod.rs`
  - **Trait**:
    ```rust
    #[async_trait]
    pub trait DataFetcher: Send + Sync {
        async fn fetch_symbols(&self, market: KoreaMarket, date: i32) -> Result<Vec<String>>;
        async fn fetch_ohlcv(&self, symbol: &str, start: i32, end: i32) -> Result<Vec<Candle>>;
        fn source_name(&self) -> &'static str;
    }
    ```
  - **Verification**: Both `KisApiClient` and `PykrxBridge` implement trait
  - **Parallelizable**: NO (depends on TASK-218, TASK-221)

- [ ] **[TASK-224]** Implement `DataSyncManager` for orchestrating bulk data downloads with progress tracking
  - **File**: `crates/krx-data/src/sync.rs`
  - **Features**:
    - Download all symbols for a market (KOSPI/KOSDAQ)
    - Resume interrupted downloads (checkpoint file)
    - Parallel fetching with configurable concurrency
    - Rate limit compliance
    - Save to Parquet partitioned by symbol/year
  - **CLI**: `krx-data sync --market KOSPI --start 2020 --end 2024 --output ./data`
  - **Verification**: Can sync 10 symbols × 1 year in under 60 seconds
  - **Parallelizable**: NO (depends on TASK-223)

- [ ] **[TASK-225]** Implement incremental update mode for `DataSyncManager`
  - **File**: `crates/krx-data/src/sync.rs`
  - **Features**:
    - Detect last downloaded date per symbol
    - Fetch only new data since last sync
    - Append to existing Parquet files
  - **CLI**: `krx-data sync --incremental --market KOSPI`
  - **Verification**: Incremental sync fetches only missing days
  - **Parallelizable**: NO (depends on TASK-224)

### 2.7 Module Integration
- [ ] **[TASK-226]** Create `crates/krx-data/src/lib.rs` with public re-exports (updated from TASK-216)
  - **File**: `crates/krx-data/src/lib.rs`
  - **Verification**: `cargo doc --package krx-data` succeeds
  - **Parallelizable**: NO (depends on all TASK-2xx)

---

## Phase 3: krx-backtest-core Crate (Engine)

### 3.1 Configuration Types

> **ARCHITECTURE DECISION: Tiered Fidelity Model**
> 
> To avoid over-engineering (e.g., full VI state machine for daily-bar backtests), 
> the engine supports tiered fidelity levels:
> 
> | Fidelity | VI Handling | Partial Fills | Session Phases |
> |----------|-------------|---------------|----------------|
> | `DailyBars` | Slippage proxy (no state machine) | Volume participation only | Ignored |
> | `Intraday` | Full VI halt + auction simulation | Full order book modeling | Phase-aware |
> 
> **Default**: `DailyBars` (most backtests use daily OHLCV data)

- [ ] **[TASK-300]** Implement `BacktestFidelity` enum for tiered simulation fidelity
  - **File**: `crates/krx-backtest-core/src/config.rs`
  - **Definition**:
    ```rust
    /// Backtest simulation fidelity level
    #[pyclass]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    enum BacktestFidelity {
      /// Daily bar simulation - VI as slippage, no session phases
      #[default]
      DailyBars,
      /// Intraday simulation - full VI state machine, session-aware
      Intraday,
    }
    
    impl BacktestFidelity {
      /// Whether to simulate VI halts as actual state transitions
      fn simulate_vi_halts(&self) -> bool {
        matches!(self, Self::Intraday)
      }
      
      /// Whether to enforce session phase order restrictions
      fn enforce_session_phases(&self) -> bool {
        matches!(self, Self::Intraday)
      }
    }
    ```
  - **Verification**: Enum compiles with PyO3 `#[pyclass]`, default is `DailyBars`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-301]** Implement `VectorizedBacktestConfig` struct (adapted from vibequant): `initial_cash: f64`, `commission_bps: f64`, `slippage_bps: f64`, `market: KoreaMarket`, `annualization_days: u32` (default 252), `fidelity: BacktestFidelity`
  - **File**: `crates/krx-backtest-core/src/config.rs`
  - **Verification**: Struct compiles with PyO3 `#[pyclass]`
  - **Parallelizable**: NO (depends on TASK-300)

- [ ] **[TASK-302]** Implement `CrossSectionalConfig` struct (adapted from vibequant): `initial_cash: f64`, `commission_bps: f64`, `slippage_bps: f64`, `position_size_pct: f64`, `market: KoreaMarket`, `annualization_days: u32`, `enforce_price_limits: bool`, `enforce_tick_sizes: bool`, `fidelity: BacktestFidelity`
  - **File**: `crates/krx-backtest-core/src/config.rs`
  - **Verification**: Struct compiles with PyO3 `#[pyclass]`
  - **Parallelizable**: YES (with TASK-301)

### 3.2 Portfolio Management (KRW-Aware)
- [ ] **[TASK-303]** Implement `Position` struct: `qty: i64`, `avg_entry_price: i64` (KRW), `realized_pnl: i64`
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Verification**: Struct compiles with `Clone, Copy, Debug, Default`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-304]** Implement `KrwPortfolio` struct: `cash: i64`, `positions: HashMap<usize, Position>`, `portfolio_value: i64`
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Verification**: Struct compiles
  - **Parallelizable**: NO (depends on TASK-303)

- [ ] **[TASK-305]** Implement `KrwPortfolio::new(initial_cash: i64) -> Self`
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Test Cases**: `new(100_000_000).cash == 100_000_000`
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-304)

- [ ] **[TASK-306]** Implement `KrwPortfolio::execute_entry(asset_idx: usize, price: i64, qty: i64, commission: i64, slippage_bps: f64) -> bool`
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Test Cases**:
    - Entry with sufficient cash succeeds
    - Entry with insufficient cash returns false
    - Weighted average entry price calculated correctly
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (depends on TASK-305)

- [ ] **[TASK-307]** Implement `KrwPortfolio::execute_exit(asset_idx: usize, price: i64, commission: i64, slippage_bps: f64) -> bool`
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Test Cases**:
    - Exit existing position succeeds
    - Exit non-existent position returns false
    - P&L calculated correctly (price - avg_entry) * qty - costs
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: NO (depends on TASK-306)

- [ ] **[TASK-308]** Implement `KrwPortfolio::mark_to_market(prices: &[i64])` updating portfolio_value
  - **File**: `crates/krx-backtest-core/src/portfolio.rs`
  - **Test Cases**: Portfolio with 2 positions, verify total value
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-307)

### 3.3 Metrics Calculation (252-day Annualization)
- [ ] **[TASK-309]** Implement `calculate_sharpe_ratio(returns: &[f64], risk_free_rate: f64, periods_per_year: u32) -> f64` matching vibequant formula but with 252 default
  - **File**: `crates/krx-backtest-core/src/metrics.rs`
  - **Test Cases**:
    - Positive returns array gives positive Sharpe
    - Zero std deviation returns 0.0
    - Empty array returns 0.0
  - **Verification**: All 3 test cases pass
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-310]** Implement `calculate_sortino_ratio(returns: &[f64], risk_free_rate: f64, periods_per_year: u32) -> f64`
  - **File**: `crates/krx-backtest-core/src/metrics.rs`
  - **Test Cases**:
    - All positive returns (no downside) returns 0.0
    - Mixed returns gives valid Sortino
  - **Verification**: Both test cases pass
  - **Parallelizable**: YES (with TASK-309)

- [ ] **[TASK-311]** Implement `calculate_max_drawdown(returns: &[f64]) -> f64` returning negative value (e.g., -0.15 for 15% drawdown)
  - **File**: `crates/krx-backtest-core/src/metrics.rs`
  - **Test Cases**:
    - Monotonic increase returns 0.0
    - Known drawdown pattern returns expected value
  - **Verification**: Both test cases pass
  - **Parallelizable**: YES (with TASK-309, TASK-310)

- [ ] **[TASK-312]** Implement `calculate_calmar_ratio(total_return: f64, max_drawdown: f64) -> f64`
  - **File**: `crates/krx-backtest-core/src/metrics.rs`
  - **Test Cases**:
    - `calculate_calmar_ratio(0.5, -0.25) == 2.0`
    - `calculate_calmar_ratio(0.3, 0.0) == 0.0`
  - **Verification**: Both test cases pass
  - **Parallelizable**: YES (with TASK-309, TASK-310, TASK-311)

- [ ] **[TASK-313]** Implement `BacktestMetrics` struct aggregating all metrics + `calculate_from_returns(returns: &[f64], config: &MetricsConfig) -> Self`
  - **File**: `crates/krx-backtest-core/src/metrics.rs`
  - **Verification**: Struct compiles with PyO3 `#[pyclass]`
  - **Parallelizable**: NO (depends on TASK-309 through TASK-312)

### 3.4 Ranking Utilities (Reuse from Vibequant)
- [ ] **[TASK-314]** Implement `top_k_indices(scores: &[f64], k: usize) -> Vec<usize>` selecting highest k scores (NaN goes last)
  - **File**: `crates/krx-backtest-core/src/ranking.rs`
  - **Test Cases**:
    - `top_k_indices(&[0.1, 0.9, 0.5, 0.3], 2) == [1, 2]`
    - `top_k_indices(&[0.5, f64::NAN, 0.9], 2) == [2, 0]`
  - **Verification**: Both test cases pass
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-315]** Implement `bottom_k_indices(scores: &[f64], k: usize) -> Vec<usize>` selecting lowest k scores (NaN excluded)
  - **File**: `crates/krx-backtest-core/src/ranking.rs`
  - **Test Cases**:
    - `bottom_k_indices(&[0.9, 0.1, 0.5, 0.3], 2) == [1, 3]`
  - **Verification**: Test passes
  - **Parallelizable**: YES (with TASK-314)

- [ ] **[TASK-316]** Implement `fractional_rank_descending(values: &[f64]) -> Vec<f64>` matching pandas `rank(method='average', ascending=False)`
  - **File**: `crates/krx-backtest-core/src/ranking.rs`
  - **Test Cases**:
    - `[10.0, 30.0, 20.0, 30.0]` -> `[4.0, 1.5, 3.0, 1.5]` (ties averaged)
  - **Verification**: Test passes with epsilon tolerance
  - **Parallelizable**: YES (with TASK-314, TASK-315)

### 3.5 Vectorized Backtest Engine
- [ ] **[TASK-317]** Implement `VectorizedBacktestResult` struct: `total_return: f64`, `sharpe_ratio: f64`, `sortino_ratio: f64`, `max_drawdown: f64`, `calmar_ratio: f64`, `win_rate: f64`, `profit_factor: f64`, `num_trades: u32`
  - **File**: `crates/krx-backtest-core/src/vectorized.rs`
  - **Verification**: Struct compiles with PyO3 `#[pyclass]`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-318]** Implement `run_vectorized_backtest(prices: &[f64], signals: &[f64], config: VectorizedBacktestConfig) -> VectorizedBacktestResult` core engine loop
  - **File**: `crates/krx-backtest-core/src/vectorized.rs`
  - **Test Cases**:
    - Buy-and-hold signal returns market return minus costs
    - Alternating signals generate expected trades
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-317, TASK-309-312)

- [ ] **[TASK-319]** Implement parallel batch processing `run_parallel_vectorized_backtests(prices: &[f64], signals_batch: &[Vec<f64>], config: VectorizedBacktestConfig) -> Vec<VectorizedBacktestResult>` using Rayon
  - **File**: `crates/krx-backtest-core/src/vectorized.rs`
  - **Test Cases**: 100 signal variations processed in parallel
  - **Verification**: Results match sequential execution
  - **Parallelizable**: NO (depends on TASK-318)

### 3.6 Cross-Sectional Backtest Engine
- [ ] **[TASK-320]** Implement `CrossSectionalResult` struct: all metrics from `BacktestMetrics` + `daily_returns: Vec<f64>`, `num_trades: u32`
  - **File**: `crates/krx-backtest-core/src/cross_sectional.rs`
  - **Verification**: Struct compiles with PyO3 `#[pyclass]`
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-321]** Implement `run_cross_sectional_backtest(prices: &Array2<f64>, rankings: &Array2<f64>, long_pct: f64, short_pct: f64, config: CrossSectionalConfig) -> CrossSectionalResult`
  - **File**: `crates/krx-backtest-core/src/cross_sectional.rs`
  - **Algorithm**:
    1. For each timestamp t, select top `long_pct * n_assets` by ranking
    2. Exit positions no longer in top set
    3. Enter new positions for newly selected assets
    4. Apply Korean market fees (asymmetric)
    5. Track portfolio value and returns
  - **Test Cases**:
    - Simple 2-asset, 5-day backtest with known outcome
    - Long-only (short_pct=0) generates correct trades
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-320, TASK-314, TASK-304-308)

- [ ] **[TASK-322]** Implement `run_ranking_backtest(prices: &Array2<f64>, rankings: &Array2<f64>, long_pct: f64, config: CrossSectionalConfig) -> CrossSectionalResult` as convenience wrapper with `short_pct=0.0`
  - **File**: `crates/krx-backtest-core/src/cross_sectional.rs`
  - **Verification**: Returns same result as `run_cross_sectional_backtest` with `short_pct=0.0`
  - **Parallelizable**: NO (depends on TASK-321)

### 3.7 Volatility Interruption & Trading State Integration

- [ ] **[TASK-121]** Implement `TradingState` enum for VI halt tracking
  - **File**: `crates/krx-backtest-core/src/execution.rs`
  - **Definition**:
    ```rust
    enum TradingState {
      Continuous,
      ViHalt { until_ts: i64, trigger_price: i64 },
      Auction,
    }
    ```
  - **Verification**: State transitions compile correctly
  - **Parallelizable**: YES (independent in Phase 3)

- [ ] **[TASK-122]** Integrate VI checks into cross-sectional execution
  - **File**: `crates/krx-backtest-core/src/cross_sectional.rs`
  - **Logic**:
    - Check VI state before order execution
    - Reject/queue orders during VI halt (return `ExecutionError::ViHalt`)
    - Resume trading after cooling period (120 seconds)
  - **Verification**: Orders during VI halt are rejected with `ViHalt` error
  - **Parallelizable**: NO (depends on TASK-121, TASK-321)

### 3.8 Execution Modeling

- [ ] **[TASK-333]** Implement `ExecutionModel` for volume-based partial fills
  - **File**: `crates/krx-backtest-core/src/execution.rs`
  - **Definition**:
    ```rust
    struct ExecutionModel {
      max_volume_participation: f64,  // default 0.1 (10%)
      min_fill_ratio: f64,            // default 0.5
    }
    
    fn calculate_fillable_qty(
      order_qty: i64, 
      bar_volume: u64, 
      model: &ExecutionModel
    ) -> i64
    ```
  - **Test Cases**:
    - Order 1000 shares, volume 5000, participation 0.1 => fill 500 (max 10% of volume)
    - Order 100 shares, volume 50000 => fill 100 (fully filled)
  - **Verification**: Both test cases pass
  - **Parallelizable**: NO (depends on TASK-321)

### 3.9 Short Selling Integration

- [ ] **[TASK-128a]** Integrate short selling checks in krx-backtest-core
  - **File**: `crates/krx-backtest-core/src/execution.rs`
  - **Logic**:
    - Before short entry: check `is_short_allowed(date, market)` from krx-market
    - If banned: return `ExecutionError::ShortBanned { date }`
    - Add config flag: `strict_short_ban: bool` (default true)
  - **Verification**: Short orders rejected during ban periods
  - **Parallelizable**: NO (depends on TASK-127, Phase 3 foundation)

### 3.10 PyO3 Bindings
- [ ] **[TASK-323]** Implement PyO3 module registration with `#[pymodule]` exposing all config structs, result structs, and backtest functions
  - **File**: `crates/krx-backtest-core/src/lib.rs`
  - **Verification**: `maturin develop` succeeds, module importable in Python
  - **Parallelizable**: NO (depends on all TASK-3xx)

- [ ] **[TASK-324]** Add `py.allow_threads(|| { ... })` wrapper to all backtest functions for GIL release
  - **File**: `crates/krx-backtest-core/src/vectorized.rs`, `crates/krx-backtest-core/src/cross_sectional.rs`
  - **Verification**: Python can run backtests without GIL blocking
  - **Parallelizable**: NO (depends on TASK-323)

---

## Phase 4: Integration & Testing

### 4.1 TossInvest Integration
- [ ] **[TASK-401]** Create `TossInvestDataAdapter` struct in `krx-data` implementing `DataProvider` trait using existing `tossinvest::PriceService`
  - **File**: `crates/krx-data/src/tossinvest.rs`
  - **Verification**: Adapter compiles and can fetch quotes (mock or real)
  - **Parallelizable**: NO (depends on Phase 2)

- [ ] **[TASK-402]** Add conversion functions: `tossinvest::Candle -> krx_data::Candle`, `tossinvest::Money<KRW> -> i64`
  - **File**: `crates/krx-data/src/tossinvest.rs`
  - **Test Cases**: Round-trip conversion preserves values
  - **Verification**: Test passes
  - **Parallelizable**: NO (depends on TASK-401)

### 4.2 End-to-End Integration Tests

> **GOLDEN FIXTURE PROVENANCE SPECIFICATION**
> 
> All expected outputs must have documented provenance to prevent circular validation.
> 
> **Provenance Methods** (in order of preference):
> 1. **Manual Calculation**: Hand-calculated with spreadsheet, documented step-by-step
> 2. **Reference Implementation**: Independent Python implementation (NOT auto-generated from Rust)
> 3. **Verified Third-Party**: Results from established backtesting framework (e.g., zipline, vectorbt)
> 
> **Tolerance Specifications**:
> - KRW integers: Exact match required (no tolerance)
> - Return ratios: ±1e-9 (epsilon for f64)
> - Sharpe/metrics: ±1e-6 (accumulated floating point)
> 
> **Fixture Regeneration**: `scripts/regenerate_golden_fixtures.py` with full audit trail

- [ ] **[TASK-403]** Create integration test with golden fixture: Samsung 005930 SMA crossover backtest
  - **File**: `tests/e2e_vectorized_kospi.rs`
  - **Golden Fixtures**:
    - **Input**: `tests/fixtures/samsung_005930_2024.csv` (100 days OHLCV)
    - **Expected**: `tests/fixtures/samsung_sma_backtest_expected.json`
    - **Provenance**: `tests/fixtures/samsung_sma_backtest_provenance.md`
  - **Provenance Requirements**:
    - Document data source (pykrx date range, API call)
    - Include Python reference implementation script
    - Hand-verify first 5 trades with spreadsheet calculation
    - Document SMA parameters (fast=10, slow=30) and config used
  - **Expected Output Schema**:
    ```json
    {
      "provenance": {
        "method": "python_reference",
        "script": "scripts/generate_samsung_golden.py",
        "generated_at": "2025-01-XX",
        "verified_by": "manual_check_first_5_trades"
      },
      "metrics": {
        "total_return": 0.0XXX,
        "sharpe_ratio": X.XXX,
        "max_drawdown": -0.XXX,
        "num_trades": XX
      },
      "trades": [...],  // All trades with timestamps
      "equity_curve": [...]  // Daily portfolio values
    }
    ```
  - **Invariant Checks**:
    - No trades on non-trading days (check against KRX calendar)
    - All execution prices tick-aligned (validate with tick_size_krw)
    - All prices within daily limits (validate with calculate_daily_limits)
    - Fees charged only on sells (asymmetric tax, 2024 rates)
    - Cash + positions + fees = initial_cash at all times (conservation)
  - **Verification**: Exact match with golden output + all invariants pass
  - **Parallelizable**: NO (depends on Phase 3)

- [ ] **[TASK-404]** Create integration test with golden fixture: KOSPI top 10 momentum backtest
  - **File**: `tests/e2e_cross_sectional_kospi.rs`
  - **Golden Fixtures**:
    - **Input**: `tests/fixtures/kospi_top10_2024.parquet`
    - **Expected**: `tests/fixtures/momentum_backtest_expected.json`
    - **Provenance**: `tests/fixtures/momentum_backtest_provenance.md`
  - **Provenance Requirements**:
    - Document stock selection criteria (top 10 by what? market cap?)
    - Include Python reference implementation (pandas/numpy based)
    - Document momentum calculation (lookback period, rebalance frequency)
    - Hand-verify at least 2 rebalance events
  - **Edge Fixture Pack** (included in same test):
    - `tests/fixtures/edge_cases/vi_trigger_day.csv` - Day with VI halt
    - `tests/fixtures/edge_cases/limit_hit_day.csv` - Day with limit up/down
    - `tests/fixtures/edge_cases/short_ban_period.csv` - During 2020 ban
    - `tests/fixtures/edge_cases/stock_split.csv` - Before/after split
  - **Invariant Checks** (same as TASK-403):
    - No trades on non-trading days
    - All execution prices tick-aligned
    - All prices within daily limits
    - Fees charged only on sells
    - Cash + positions + fees conserved
  - **Verification**: Exact match with golden output + all invariants pass
  - **Parallelizable**: YES (with TASK-403)

- [ ] **[TASK-404a]** Create golden fixture generation scripts with audit trail
  - **Files**: 
    - `scripts/generate_golden_fixtures.py` - Main generation script
    - `scripts/verify_golden_fixtures.py` - Verification against Rust output
  - **Requirements**:
    - Use independent Python implementation (NOT wrapping Rust)
    - Log all parameters, data sources, timestamps
    - Output provenance.md alongside each fixture
    - Support regeneration with `--force` flag
  - **Verification**: Scripts run successfully, provenance files generated
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-405]** Create benchmark suite using `criterion`: measure backtest throughput for various dataset sizes
  - **File**: `benches/backtest_benchmark.rs`
  - **Targets**:
    - Single-asset 2500 days: < 1ms
    - Cross-sectional 100 assets × 2500 days: < 50ms
  - **Verification**: Benchmarks complete within target times
  - **Parallelizable**: NO (depends on TASK-403, TASK-404)

### 4.3 Documentation
- [ ] **[TASK-406]** Add comprehensive rustdoc comments to all public APIs in `krx-market`
  - **File**: All `crates/krx-market/src/*.rs` files
  - **Verification**: `cargo doc --package krx-market --no-deps` generates clean docs
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-407]** Add comprehensive rustdoc comments to all public APIs in `krx-data`
  - **File**: All `crates/krx-data/src/*.rs` files
  - **Verification**: `cargo doc --package krx-data --no-deps` generates clean docs
  - **Parallelizable**: YES (with TASK-406)

- [ ] **[TASK-408]** Add comprehensive rustdoc comments to all public APIs in `krx-backtest-core`
  - **File**: All `crates/krx-backtest-core/src/*.rs` files
  - **Verification**: `cargo doc --package krx-backtest-core --no-deps` generates clean docs
  - **Parallelizable**: YES (with TASK-406, TASK-407)

- [ ] **[TASK-409]** Update project README.md with architecture overview, quick start guide, and API examples
  - **File**: `README.md`
  - **Verification**: README renders correctly on GitHub
  - **Parallelizable**: NO (depends on TASK-406, TASK-407, TASK-408)

### 4.4 Property-Based & Fuzz Testing

- [ ] **[TASK-410]** Add proptest suite for invariant verification
  - **File**: `crates/krx-backtest-core/tests/proptests.rs`
  - **Properties to Test**:
    - Tick snapping always produces aligned prices
    - Daily limits satisfy `lower <= reference <= upper`
    - Portfolio: `cash + sum(positions × prices) + cumulative_fees` conserved
    - Rankings: `top_k_indices` returns exactly k unique indices
  - **Dependencies**: `proptest = "1.4"` in dev-dependencies
  - **Verification**: proptest runs 1000+ cases without failure
  - **Parallelizable**: NO (depends on Phase 3)

- [ ] **[TASK-411]** Add cargo-fuzz targets for robustness testing
  - **File**: `fuzz/fuzz_targets/*.rs`
  - **Targets**:
    - `fuzz_csv_parser`: malformed CSV input
    - `fuzz_parquet_reader`: corrupt Parquet files
    - `fuzz_pack_reader`: corrupt pack files
    - `fuzz_api_response`: invalid JSON from APIs
  - **Setup**: `cargo install cargo-fuzz` required
  - **Verification**: `cargo fuzz run` runs without crashes for 1 minute each
  - **Parallelizable**: NO (depends on Phase 2)

---

## Phase 5: Production Hardening

### 5.1 Error Handling
- [ ] **[TASK-501]** Define comprehensive error types using `thiserror` for each crate
  - **Files**: `crates/*/src/error.rs`
  - **krx-market/src/error.rs**:
    ```rust
    TickError { NonPositivePrice(i64), NotAligned { price: i64, tick: i64 }, Overflow }
    LimitError { InvalidReferencePrice(i64), BelowLower { price: i64, lower: i64 }, AboveUpper { price: i64, upper: i64 } }
    CalendarError { InvalidDate(i32), MissingCalendarYear(i32), WeekendNotHoliday }
    FeeError { NegativeNotional(i64), Overflow, InvalidRate(f64) }
    ViError { InvalidThreshold(f64), ExemptStock(Symbol) }
    ShortError { Banned { date: i32, reason: &'static str } }
    ```
  - **krx-data/src/error.rs**:
    ```rust
    IoError(#[from] std::io::Error)
    ParseError { InvalidSymbol(String), InvalidDate(String), InvalidRow { line: usize, reason: String } }
    DataQualityError { InvalidCandle { reason: String }, NonMonotonicTimestamps, GapBeyondPolicy { gap_days: u32 } }
    CorporateActionError { InvalidSplitRatio((u32, u32)), MissingEvent { symbol: String, date: i32 } }
    FetchError { AuthFailed, RateLimited { retry_after: u64 }, Timeout, NetworkError(String) }
    ```
  - **krx-backtest-core/src/error.rs**:
    ```rust
    ConfigError { InvalidPercent(f64), InvalidCash(i64), InvalidAnnualization(u32) }
    PortfolioError { InsufficientCash { required: i64, available: i64 }, NegativeQuantity(i64), OverLeveraged(f64) }
    ExecutionError { NotFillable { reason: String }, ViHalt { until: i64 }, ShortBanned { date: i32 }, NoLiquidity }
    EngineError { DimensionMismatch { prices: (usize, usize), signals: (usize, usize) }, NaNInInput { location: String } }
    ```
  - **Verification**: All errors implement `std::error::Error + Send + Sync`
  - **Parallelizable**: YES (per crate)

- [ ] **[TASK-502]** Replace all `unwrap()` and `expect()` with proper error propagation
  - **Files**: All source files
  - **Verification**: `cargo clippy -- -D clippy::unwrap_used` passes
  - **Parallelizable**: NO (depends on TASK-501)

### 5.2 Performance Optimization
- [ ] **[TASK-503]** Add `#[inline]` attributes to hot-path functions (tick_size, metrics calculations)
  - **Files**: `crates/krx-market/src/tick.rs`, `crates/krx-backtest-core/src/metrics.rs`
  - **Verification**: Benchmarks show improvement or no regression
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-504]** Configure release profile in workspace `Cargo.toml`: `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`
  - **File**: `Cargo.toml`
  - **Verification**: Release build completes successfully
  - **Parallelizable**: YES (independent)

### 5.3 CI/CD Setup
- [ ] **[TASK-505]** Create GitHub Actions workflow for CI: `cargo check`, `cargo test`, `cargo clippy`, `cargo fmt --check`
  - **File**: `.github/workflows/ci.yml`
  - **Verification**: Workflow runs successfully on push
  - **Parallelizable**: YES (independent)

- [ ] **[TASK-506]** Add `cargo deny` configuration for license and vulnerability checking
  - **Files**: `deny.toml`, `.github/workflows/ci.yml`
  - **Verification**: `cargo deny check` passes
  - **Parallelizable**: YES (with TASK-505)

---

## Dependency Graph

```
Phase 0 (Setup)
    │
    ├── TASK-001 (workspace)
    │       │
    │       ├── TASK-002 ─┐
    │       ├── TASK-003 ─┼── TASK-005
    │       └── TASK-004 ─┘
    │
Phase 1 (krx-market)                  Phase 2 (krx-data)              Phase 3 (krx-backtest-core)
    │                                      │                                │
    ├── TASK-101 ◄─────────────────────────┼────────────────────────────────┤
    │   │                                  │                                │
    │   ├── TASK-102 (tick boundaries)     │                                │
    │   ├── TASK-103                       │                                │
    │   └── TASK-104                       │                                │
    │                                      │                                │
    ├── TASK-105                           │                                │
    │   └── TASK-106 (reference_price)     │                                │
    │       ├── TASK-106a (ReferencePriceSource)                            │
    │       └── TASK-107                   │                                │
    │                                      │                                │
    ├── TASK-108                           │                                │
    │   └── TASK-109 (TaxSchedule)         │                                │
    │       └── TASK-110 (CORRECT 2025 rates)                               │
    │           └── TASK-111 (corrected fees)                               │
    │                                      │                                │
    ├── TASK-112 (TradingPhase)            │                                │
    │   └── TASK-124 (get_trading_phase)   │                                │
    │       └── TASK-125 (order type compat)│                               │
    │   └── TASK-113                       │                                │
    │       └── TASK-114                   │                                │
    │           ├── TASK-115               │                                │
    │           └── TASK-116               │                                │
    │                                      │                                │
    ├── TASK-119 (VI rules) ◄──────────────┼────────────────────────────────┤
    │   └── TASK-120 (check_vi_trigger)    │                                │
    │                                      │           ┌── TASK-121 (TradingState)
    │                                      │           │   │
    │                                      │           │   └── TASK-122 (VI integration)
    │                                      │           │
    ├── TASK-126 (ShortSellingRegime) ─────┼───────────┼── TASK-128a (short check in backtest)
    │   └── TASK-127 (ban periods)         │           │
    │       └── TASK-128 (validate_short)  │           │
    │                                      │           │
    └── TASK-117 ─► TASK-118               │           │
                                           │           │
                                      ├── TASK-201     ├── TASK-301 ─┐
                                      │   ├── TASK-202 ├── TASK-302 ─┼── TASK-321
                                      │   │   │        │             │
                                      │   │   └─203    ├── TASK-303  │
                                      │   └── TASK-204 │   └── 304   │
                                      │                │       └─305 │
                                      ├── TASK-205     │         │   │
                                      │   └── TASK-206 │         └306│
                                      │                │          │  │
                                      ├── TASK-227 (CorporateAction)│ │
                                      │   └── TASK-228 (adj factors)│ │
                                      │       └── TASK-229 (candles_adjusted)
                                      │                │            │
                                      ├── TASK-230     │            │
                                      │   └── TASK-231 │            │
                                      │                │            │
                                      ├── TASK-207 ─┐  │     └──307─┤
                                      ├── TASK-208 ─┼──│        │   │
                                      │             │  │        └308│
                                      └── TASK-211 ─┘  │            │
                                          └── 212-215  ├── TASK-309-312 ─► TASK-313
                                          │            │
                                      ├── TASK-217-226 ├── TASK-314-316 ─► TASK-321
                                          │            │
                                      └── TASK-226     ├── TASK-317 ─► 318 ─► 319
                                                       │
                                                       ├── TASK-320 ─► TASK-321
                                                       │               │
                                                       │   TASK-232 ◄──┤ (delisting policy)
                                                       │               │
                                                       ├── TASK-333 ◄──┤ (partial fills)
                                                       │               │
                                                       └── TASK-322 ─► 323 ─► 324
                                                                         │
Phase 4 (Integration)                                                    │
    │                                                                    │
    ├── TASK-401 ◄───────────────────────────────────────────────────────┘
    │   └── TASK-402
    │
    ├── TASK-403 (golden fixture: Samsung)
    ├── TASK-404 (golden fixture: KOSPI 10) ─► TASK-405 (benchmarks)
    │
    ├── TASK-406 ─┐
    ├── TASK-407 ─┼── TASK-409
    └── TASK-408 ─┘
    │
    ├── TASK-410 (proptest) ◄── Phase 3
    └── TASK-411 (cargo-fuzz) ◄── Phase 2

Phase 5 (Hardening)
    │
    ├── TASK-501 (comprehensive error types)
    │   └── TASK-502
    │
    ├── TASK-503
    ├── TASK-504
    ├── TASK-505 ─┐
    └── TASK-506 ─┘

NEW CRITICAL DEPENDENCIES:
==========================
VI System:       TASK-119 → 120 → [Phase 3: 121 → 122] → TASK-321
Corporate Acts:  TASK-227 → 228 → 229 → TASK-205
                 TASK-230 → 231
                 TASK-232 → TASK-308
Short Selling:   TASK-126 → 127 → 128 → [Phase 3: 128a] → TASK-321
Trading Session: TASK-112 → 124 → 125
Tax Rates:       TASK-109 (TaxSchedule) → 110 (correct 2025) → 111
```

---

## Effort Estimates

| Phase | Tasks | Estimated Days | Parallelizable |
|-------|-------|----------------|----------------|
| Phase 0 | 5 | 0.5 | Partial |
| Phase 1 | 30 | 5-7 | Partial |
| Phase 2 | 31 | 6-8 | Partial |
| Phase 3 | 29 | 6-8 | Partial |
| Phase 4 | 13 | 3-5 | Partial |
| Phase 5 | 6 | 2-3 | Yes |
| **Total** | **114** | **26-33** | |

> **Revision History**:
> - **Round 1**: Added VI system, corporate actions, short selling, transaction tax (89 → 108 tasks)
> - **Round 2**: Fixed tax rates (ADDITIVE model, 2025 KOSPI STT=0%), added tick verification, BacktestFidelity config, golden fixture provenance, KOSPI200 VI thresholds (108 → 114 tasks)
> 
> **Critical Fixes in Round 2**:
> - 2025 KOSPI transaction tax: 0.00% STT + 0.15% rural (NOT 0.08%!)
> - Tick table made data-driven with verification script
> - Golden fixtures require documented provenance
> - VI thresholds differentiated for KOSPI200 vs other stocks

---

## Success Criteria

1. **Functional**: All 114 tasks completed with passing tests
2. **Performance**: Cross-sectional backtest (100 assets × 2500 days) < 50ms
3. **Correctness**: Metrics match vibequant reference implementation within 0.01% tolerance
4. **Korean Market Compliance**: All tick sizes, price limits, taxes, VI rules, and short selling bans correctly applied
5. **Tax Accuracy**: 2025 rates verified (KOSPI: 0% STT + 0.15% rural, KOSDAQ: 0.15% STT + 0% rural)
6. **Corporate Actions**: All splits, dividends, and delistings handled correctly
7. **Documentation**: All public APIs documented with examples
8. **Testing**: Property-based tests pass 1000+ cases, fuzz tests run without crashes
9. **Golden Fixtures**: All test fixtures have documented provenance
10. **CI/CD**: All checks pass on every commit

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| PyO3/maturin build issues | Test Python bindings early (TASK-323) |
| Performance regression | Establish baseline benchmarks (TASK-405) |
| Korean market rule changes | Make rates configurable via TaxSchedule, not hardcoded (TASK-109) |
| Memory issues with large datasets | Use memory-mapped packs (TASK-211-215) |
| Vibequant API changes | Pin reference commit hash |
| VI rule complexity | Comprehensive tests with edge cases (TASK-119-122) |
| Corporate action data gaps | Use multiple data sources, validate with golden fixtures |
| Short selling regime changes | Load from config file, check `docs/korea_short_selling_timeline.md` |
| Transaction tax rate errors | Use dated TaxSchedule with verified 2025 rates (TASK-110) |
| Test data quality | Create golden fixtures with known good outputs (TASK-403-404) |
