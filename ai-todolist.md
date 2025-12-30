# Backtest Visualization Dashboard - Implementation Plan

## Original User Request
Create a framework + server + frontend app where we can view charts and trading data + Strategy selection with sorting (최종수익률/승률/평균수익/평균손실/최고수익/최대손실 높은순/낮은순), market filter (KOSPI/KOSDAQ/Both), custom backtest configuration (진입타이밍, 유동성 필터, 리밸런싱 주기, 종목선정방식), and run backtests with real-time progress.

## User Decisions
1. **Persistence**: SQLite (Option B)
2. **Pre-computation**: On-demand only, ~30s wait (Option B)
3. **Date Range**: Use current data as-is (Option A)
4. **Deployment**: Local development only (Option A)

# Work Objectives
- Build a full-stack Korean stock backtest visualization platform
- Backend: Rust Axum server integrating with existing krx-backtest-core
- Frontend: Next.js dashboard with TradingView charts
- Features: Strategy sorting, detailed breakdowns, custom backtest execution

# Work Background
The project already has:
- `crates/krx-backtest-core/` - Backtest engine with 36 strategy combinations
- `crates/krx-data/` - Parquet data provider
- `data/ohlcv/` - 2,789 stock OHLCV files
- `full_universe_backtest.rs` - Example that runs all combinations

We need to expose this functionality via a web interface.

# Execution Started
is_execution_started = TRUE

# All Goals Accomplished
is_all_goals_accomplished = FALSE

# Parallel Execution Requested
parallel_requested = TRUE

# Current Work In Progress
- Backend server setup (Phase 1A)
- Frontend skeleton setup (Phase 2A) - COMPLETED ✅

# Prerequisites
- Rust toolchain with Cargo
- Node.js 18+ with npm/pnpm
- Existing krx-backtest-core crate

## File Structure and Roles

### Backend (`crates/krx-server/`)
```
crates/krx-server/
├── Cargo.toml
├── src/
│   ├── main.rs                    # Axum router entry
│   ├── config.rs                  # Environment config
│   ├── state.rs                   # AppState with SQLite + DataProvider
│   ├── error.rs                   # AppError type
│   ├── db.rs                      # SQLite setup + migrations
│   ├── routes/
│   │   ├── mod.rs
│   │   ├── stocks.rs              # GET /api/stocks, /api/stocks/:symbol/ohlcv
│   │   ├── strategies.rs          # GET /api/strategies (sortable)
│   │   ├── backtest.rs            # POST /api/backtest/run, GET /api/backtest/:id
│   │   └── ws.rs                  # WebSocket /ws/backtest/:id
│   ├── models/
│   │   ├── mod.rs
│   │   ├── request.rs             # BacktestRequest
│   │   └── response.rs            # StrategyResult, TradeLog, OhlcvBar
│   └── services/
│       ├── mod.rs
│       ├── data_service.rs        # Wraps ParquetDataProvider
│       └── backtest_service.rs    # Runs backtests, stores in SQLite
```

### Frontend (`frontend/`)
```
frontend/
├── package.json
├── next.config.mjs
├── tailwind.config.ts
├── src/
│   ├── app/
│   │   ├── layout.tsx
│   │   ├── page.tsx               # Dashboard home (strategy list)
│   │   ├── strategies/[id]/page.tsx  # Strategy detail
│   │   └── backtest/page.tsx      # Custom backtest runner
│   ├── components/
│   │   ├── charts/
│   │   │   ├── CandlestickChart.tsx
│   │   │   └── EquityCurveChart.tsx
│   │   ├── tables/
│   │   │   ├── StrategiesTable.tsx
│   │   │   └── TradeLogTable.tsx
│   │   ├── forms/
│   │   │   └── BacktestConfigForm.tsx
│   │   └── ui/
│   │       ├── SortHeader.tsx
│   │       └── ProgressBar.tsx
│   ├── hooks/
│   │   ├── useStrategies.ts
│   │   ├── useBacktest.ts
│   │   └── useWebSocket.ts
│   └── lib/
│       ├── api.ts
│       └── types.ts
```

## Reference Files for Context Understanding

### 1. `crates/krx-backtest-core/examples/full_universe_backtest.rs`
- **Role**: Core backtest logic to extract and refactor
- **Key Sections**: 
  - `BacktestResult` struct (line ~280)
  - `TradeLog` struct (line ~294)
  - `run_backtest()` function (line ~784)
  - `run_detailed_backtest()` function (line ~878)
  - Filter/Selection/Entry/Rotation enums
- **Extract**: Need to make these public in a library module

### 2. `crates/krx-data/src/parquet.rs`
- **Role**: Data loading pattern
- **Key**: `ParquetDataProvider::get_ohlcv()` method

### 3. `data/ohlcv/_sync_metadata.json`
- **Role**: Stock symbol to Korean name mapping
- **Key**: Load this for displaying stock names

---

# Work Plan

## PRDs & Structures

```mermaid
graph TB
    subgraph Frontend
        UI[Next.js Dashboard]
        Charts[TradingView Charts]
        Tables[TanStack Tables]
        Forms[Backtest Config Form]
    end
    
    subgraph Backend
        API[Axum REST API]
        WS[WebSocket Handler]
        BS[Backtest Service]
        DS[Data Service]
        DB[(SQLite)]
    end
    
    subgraph Existing
        KBC[krx-backtest-core]
        KD[krx-data]
        DATA[data/ohlcv/*.parquet]
    end
    
    UI --> API
    UI --> WS
    Charts --> API
    Tables --> API
    Forms --> API
    
    API --> BS
    API --> DS
    WS --> BS
    BS --> DB
    BS --> KBC
    DS --> KD
    KD --> DATA
```

## API Endpoints

| Method | Path | Description | Response |
|--------|------|-------------|----------|
| GET | `/api/health` | Health check | `{ status: "ok" }` |
| GET | `/api/stocks` | List all stocks | `[{ symbol, name, market }]` |
| GET | `/api/stocks/:symbol/ohlcv` | Get OHLCV data | `[{ date, o, h, l, c, v }]` |
| GET | `/api/strategies` | List strategies (sortable) | `[StrategyResult]` |
| GET | `/api/strategies/:id` | Strategy detail + trades | `{ result, trades[] }` |
| POST | `/api/backtest/run` | Start backtest | `{ job_id }` |
| GET | `/api/backtest/:id` | Get backtest status | `{ status, result? }` |
| WS | `/ws/backtest/:id` | Real-time progress | Stream of progress updates |

## Query Parameters for `/api/strategies`

| Param | Values | Description |
|-------|--------|-------------|
| `market` | `all`, `kospi`, `kosdaq` | Filter by market |
| `sort_by` | `total_return`, `win_rate`, `avg_win`, `avg_loss`, `best_trade`, `worst_trade` | Sort column |
| `sort_order` | `asc`, `desc` | Sort direction |
| `filter_preset` | `conservative`, `moderate`, `aggressive` | Filter preset |
| `rotation` | `weekly`, `monthly` | Rotation period |
| `selection` | `momentum`, `volume_break`, `random` | Selection method |
| `entry` | `day1`, `gap_down` | Entry method |

---

# TODOs

## Phase 1: Backend

- [ ] 1 parallel. **Backend Server Skeleton** (`crates/krx-server/`)
  - [ ] 1.1 Create `crates/krx-server/Cargo.toml` with dependencies:
    ```toml
    [package]
    name = "krx-server"
    version = "0.1.0"
    edition = "2021"

    [dependencies]
    axum = { version = "0.7", features = ["ws", "macros"] }
    tokio = { version = "1", features = ["full"] }
    tower = "0.4"
    tower-http = { version = "0.5", features = ["cors", "trace"] }
    serde = { version = "1", features = ["derive"] }
    serde_json = "1"
    sqlx = { version = "0.7", features = ["runtime-tokio", "sqlite"] }
    tracing = "0.1"
    tracing-subscriber = { version = "0.3", features = ["env-filter"] }
    uuid = { version = "1", features = ["v4", "serde"] }
    chrono = { version = "0.4", features = ["serde"] }
    
    krx-data = { path = "../krx-data" }
    krx-backtest-core = { path = "../krx-backtest-core" }
    ```
  - [ ] 1.2 Create `src/main.rs` with basic Axum server
  - [ ] 1.3 Create `src/config.rs` for environment variables
  - [ ] 1.4 Create `src/state.rs` with AppState
  - [ ] 1.5 Create `src/error.rs` with AppError
  - [ ] 1.6 Create `src/db.rs` with SQLite setup
  - [ ] 1.7 Add to workspace `Cargo.toml`
  - [ ] 1.8 Test: `cargo run -p krx-server` starts on port 3001
  - [ ] Verification: `curl http://localhost:3001/api/health` returns `{"status":"ok"}`

- [ ] 2. **Extract Backtest Library** (refactor krx-backtest-core)
  - [ ] 2.1 Create `crates/krx-backtest-core/src/strategy/mod.rs`
  - [ ] 2.2 Move enums (FilterPreset, RotationPeriod, SelectionMethod, EntryMethod) to library
  - [ ] 2.3 Move BacktestResult, TradeLog structs to library
  - [ ] 2.4 Create public `run_strategy_backtest()` function
  - [ ] 2.5 Update `full_universe_backtest.rs` to use library
  - [ ] 2.6 Test: `cargo test -p krx-backtest-core`
  - [ ] Verification: Existing example still works

- [ ] 3. **Stock Data Endpoints**
  - [ ] 3.1 Create `src/routes/stocks.rs`
  - [ ] 3.2 Implement `GET /api/stocks` - list all symbols with names
  - [ ] 3.3 Implement `GET /api/stocks/:symbol/ohlcv` - OHLCV data
  - [ ] 3.4 Create `src/services/data_service.rs`
  - [ ] 3.5 Test endpoints with curl
  - [ ] Verification: `/api/stocks` returns 2,789 stocks with Korean names

- [ ] 4. **Strategy Endpoints**
  - [ ] 4.1 Create `src/routes/strategies.rs`
  - [ ] 4.2 Create `src/models/response.rs` with StrategyResult
  - [ ] 4.3 Implement `GET /api/strategies` with sorting
  - [ ] 4.4 Implement `GET /api/strategies/:id` with trade logs
  - [ ] 4.5 Create SQLite tables for caching results
  - [ ] 4.6 Test sorting with all 6 columns
  - [ ] Verification: Sorting works for 높은순/낮은순

- [ ] 5. **Backtest Execution + WebSocket**
  - [ ] 5.1 Create `src/routes/backtest.rs`
  - [ ] 5.2 Create `src/routes/ws.rs` for WebSocket
  - [ ] 5.3 Create `src/services/backtest_service.rs`
  - [ ] 5.4 Implement `POST /api/backtest/run` - starts async job
  - [ ] 5.5 Implement `GET /api/backtest/:id` - job status
  - [ ] 5.6 Implement `/ws/backtest/:id` - progress streaming
  - [ ] 5.7 Store completed results in SQLite
  - [ ] Verification: Can run custom backtest and see progress

## Phase 2: Frontend

- [x] 1 parallel. **Frontend Skeleton** (`frontend/`) ✅ COMPLETED 2025-12-30
  - [x] 1.1 `npx create-next-app@latest frontend --typescript --tailwind --eslint --app --src-dir`
  - [x] 1.2 Install dependencies:
    ```bash
    npm install @tanstack/react-query @tanstack/react-table lightweight-charts react-hook-form zod @hookform/resolvers
    ```
  - [x] 1.3 Setup QueryClientProvider in layout.tsx
  - [x] 1.4 Create `src/lib/api.ts` with fetch wrapper
  - [x] 1.5 Create `src/lib/types.ts` with TypeScript types
  - [x] 1.6 Test: `npm run dev` starts on port 3000
  - [x] Verification: App loads without errors

- [ ] 6. **Charts Component**
  - [ ] 6.1 Create `src/components/charts/CandlestickChart.tsx`
  - [ ] 6.2 Create `src/components/charts/EquityCurveChart.tsx`
  - [ ] 6.3 Add trade markers (buy/sell arrows)
  - [ ] 6.4 Handle chart cleanup in useEffect
  - [ ] Verification: Charts render with sample data

- [ ] 7. **Strategy Table with Sorting**
  - [ ] 7.1 Create `src/components/tables/StrategiesTable.tsx`
  - [ ] 7.2 Create `src/components/ui/SortHeader.tsx` with 높은순/낮은순
  - [ ] 7.3 Implement all 6 sortable columns
  - [ ] 7.4 Create `src/hooks/useStrategies.ts`
  - [ ] 7.5 Style with TailwindCSS
  - [ ] Verification: Clicking headers sorts correctly

- [ ] 8. **Backtest Config Form**
  - [ ] 8.1 Create `src/components/forms/BacktestConfigForm.tsx`
  - [ ] 8.2 Add market filter (KOSPI/KOSDAQ/Both)
  - [ ] 8.3 Add all config options (Entry, Filter, Rotation, Selection)
  - [ ] 8.4 Create `src/components/ui/ProgressBar.tsx`
  - [ ] 8.5 Create `src/hooks/useWebSocket.ts` for progress
  - [ ] Verification: Form submits and shows progress

- [ ] 9. **Pages Integration**
  - [ ] 9.1 Create `src/app/page.tsx` - Dashboard with strategy table
  - [ ] 9.2 Create `src/app/strategies/[id]/page.tsx` - Strategy detail
  - [ ] 9.3 Create `src/app/backtest/page.tsx` - Custom backtest
  - [ ] 9.4 Add navigation between pages
  - [ ] Verification: Full user flow works

## Phase 3: Polish

- [ ] 10. **Final Integration & Testing**
  - [ ] 10.1 Test full E2E flow: list → detail → chart
  - [ ] 10.2 Test custom backtest with WebSocket
  - [ ] 10.3 Error handling and loading states
  - [ ] 10.4 Responsive design check
  - [ ] 10.5 Update README with setup instructions
  - [ ] Verification: All features work seamlessly

---

# Final Work Verification Checklist

- [ ] `cargo run -p krx-server` starts API on localhost:3001
- [ ] `GET /api/strategies?sort_by=total_return&sort_order=desc` returns sorted results
- [ ] `GET /api/stocks` returns 2,789 stocks with Korean names
- [ ] WebSocket `/ws/backtest/:id` shows real-time progress
- [ ] Frontend table sorts by all 6 metrics (높은순/낮은순)
- [ ] Clicking strategy shows detailed trade logs
- [ ] CandlestickChart renders with trade markers
- [ ] Custom backtest form works end-to-end
- [ ] SQLite persists backtest results across restarts
- [ ] No `unwrap()` in production code paths
- [ ] No hardcoded paths - uses environment variables
