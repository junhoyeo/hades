# Hades

High-performance Korean stock (KOSPI/KOSDAQ) backtesting system in Rust with a Next.js web dashboard.

## Features

- **Korean Market Rules**: Price limits (±30%), tick sizes, transaction tax (거래세)
- **VI System**: Volatility Interruption with 3%/6% dynamic and 10% static thresholds
- **Spot Trading**: 현물 거래 only (no short selling, no margin)
- **Cross-Sectional Backtests**: Momentum/ranking strategies across multiple assets
- **Vectorized Backtests**: Single-asset signal-based backtests with Rayon parallelization
- **Web Dashboard**: Real-time backtest execution with equity curves and metrics
- **Advanced Filters**: Universe filtering by market cap, trading value, volatility
- **Ensemble Selection**: Weighted multi-factor stock selection (momentum + foreign flow + volume)
- **Foreign Investor Flow**: Track and rank by 외국인 순매수 (foreign net buying)

## Recent Updates (2024-12)

### 앙상블 구성 상세 보기 (Ensemble Details)
Strategy detail page now shows complete ensemble configuration:
- Each method with Korean name (모멘텀, 거래량 돌파, 외국인 수급)
- Weight percentage with visual bar
- Method parameters (조회 기간, 기준 지표, 선정 종목 수)

### 백테스트 완료 링크 (Completion Link)
When backtest completes, shows "상세 결과 보기 →" button linking directly to strategy detail page.

### 일별 수익률 차트 (Daily Equity Chart)
수익률 비교 chart now displays daily granularity instead of monthly:
- Strategy equity interpolated to daily using benchmark dates
- Clearer visualization of daily price movements
- Stairstep pattern showing equity changes on trade exit days

### Bug Fixes
- Fixed equity curve calculation (average daily returns instead of multiplication)
- Fixed custom filter preset button (no longer clears user values)
- Fixed chart tick formatter (handles all Time types robustly)  
- Added input validation (frontend NaN checks, backend overflow protection)
- Wired up `min_avg_trading_value` custom filter to actually work

## Project Structure

```
hades/
├── crates/
│   ├── krx-market/        # Korean market rules (266 tests)
│   ├── krx-data/          # Data providers & types (253 tests)
│   ├── krx-backtest-core/ # Backtest engines (494 tests)
│   ├── krx-server/        # REST API server (Axum)
│   ├── krx-viz/           # Visualization components
│   └── tossinvest/        # TossInvest API client (16 tests)
├── frontend/              # Next.js web dashboard
│   ├── src/app/           # Pages (/, /backtest, /strategies/[id])
│   ├── src/components/    # React components
│   └── src/lib/           # Types & utilities
├── scripts/
│   ├── sync_krx_data.py   # OHLCV data downloader (pykrx)
│   └── sync_foreign_flow.py # Foreign investor data sync
├── data/
│   ├── ohlcv/             # Parquet files per symbol
│   └── foreign_flow/      # Foreign investor flow data
└── docs/
    └── advanced-backtesting.md  # Advanced features documentation
```

## Quick Start

### 1. Install Dependencies

```bash
git clone https://github.com/junhoyeo/hades
cd hades

# Build Rust backend
cargo build --release

# Install frontend dependencies
cd frontend && npm install && cd ..
```

### 2. Sync Data

```bash
# Install Python dependencies
pip install pykrx pandas pyarrow tqdm

# Download OHLCV data (1 year by default)
python scripts/sync_krx_data.py --sync
```

### 3. Run the Application

```bash
# Terminal 1: Start backend server (from project root!)
./target/release/krx-server

# Terminal 2: Start frontend
cd frontend && npm run dev
```

**Access the dashboard at http://localhost:3000**

Backend API runs at http://localhost:3001

## Web Dashboard Features

### Backtest Configuration
- **Market**: KOSPI, KOSDAQ, or All
- **Filter Presets**: Conservative, Moderate, Aggressive (or Custom)
- **Rotation Period**: Weekly or Monthly
- **Selection Method**: Momentum, Volume Breakout, Foreign Flow, Random
- **Entry Timing**: Day 1 open, Gap down, Day 2-5 entry

### Ensemble Selection
Combine multiple selection methods with custom weights:
```
Momentum: 50%
Foreign Flow: 30%
Volume Breakout: 20%
```

### Results Display
- Equity curve chart with benchmark comparison
- Performance metrics (Return, Sharpe, Sortino, Max DD, Win Rate)
- Monthly returns heatmap
- Trade-by-trade breakdown

## Advanced Backtesting Features

See [docs/advanced-backtesting.md](docs/advanced-backtesting.md) for full documentation.

### Universe Filters

| Preset | Market Cap | Trading Value | Description |
|--------|------------|---------------|-------------|
| Conservative | Top 500 | ≥₩1B/day | Large, liquid stocks |
| Moderate | Top 1000 | ≥₩500M/day | Balanced |
| Aggressive | All | ≥₩100M/day | Maximum universe |

### Selection Methods

| Method | Description |
|--------|-------------|
| **Momentum** | Rank by price change over lookback period |
| **Volume Breakout** | Select stocks with unusual volume spikes |
| **Foreign Flow** | Rank by 외국인 순매수 (foreign net buying) |
| **Random** | Random selection for baseline comparison |

### API Example

```bash
curl -X POST http://localhost:3001/api/backtest/run \
  -H "Content-Type: application/json" \
  -d '{
    "start_date": "2024-01-01",
    "end_date": "2024-12-31",
    "initial_capital": 100000000,
    "market": "kospi",
    "filter": "conservative",
    "rotation": "monthly",
    "selection": "momentum",
    "top_k": 10,
    "selection_config": {
      "type": "ensemble",
      "methods": [
        {"method": "momentum", "weight": 0.5},
        {"method": "foreign_flow", "weight": 0.3},
        {"method": "volume_breakout", "weight": 0.2}
      ]
    }
  }'
```

## Rust Library Usage

### Vectorized Backtest

```rust
use krx_backtest_core::{
    run_vectorized_backtest, VectorizedBacktestConfig,
};

let prices = vec![100.0, 105.0, 103.0, 108.0, 110.0];
let signals = vec![1.0, 1.0, 0.0, 1.0, 1.0];  // 1 = long, 0 = flat

let config = VectorizedBacktestConfig::default();
let result = run_vectorized_backtest(&prices, &signals, config);

println!("Total Return: {:.2}%", result.total_return * 100.0);
println!("Sharpe Ratio: {:.2}", result.sharpe_ratio);
```

### Cross-Sectional Ranking Backtest

```rust
use ndarray::array;
use krx_backtest_core::{
    run_ranking_backtest, CrossSectionalConfig,
};

let prices = array![
    [100.0, 200.0, 150.0],
    [105.0, 195.0, 155.0],
    [110.0, 190.0, 160.0],
];
let rankings = array![
    [1.0, 3.0, 2.0],
    [2.0, 1.0, 3.0],
    [3.0, 2.0, 1.0],
];

let config = CrossSectionalConfig::default();
let result = run_ranking_backtest(&prices, &rankings, 0.34, &config);
println!("Sharpe: {:.2}", result.sharpe_ratio);
```

### Universe Filtering

```rust
use krx_backtest_core::filter::{UniverseFilter, FilterPreset, apply_universe_filter};

// Use a preset
let filter = UniverseFilter::from_preset(FilterPreset::Conservative);

// Or customize
let filter = UniverseFilter {
    min_market_cap: Some(100_000_000_000),  // ₩100B
    min_trading_value: Some(1_000_000_000), // ₩1B/day
    max_volatility: Some(50.0),             // 50%
    ..Default::default()
};

let filtered_stocks = apply_universe_filter(&all_stocks, &filter);
```

## Crates

| Crate | Description | Tests |
|-------|-------------|-------|
| `krx-market` | Korean market rules (ticks, limits, VI, fees) | 266 |
| `krx-data` | Data providers, types, foreign flow | 253 |
| `krx-backtest-core` | Backtest engines, filters, ensemble | 494 |
| `krx-server` | Axum REST API, WebSocket progress | 25 |
| `krx-viz` | Visualization components | - |
| `tossinvest` | TossInvest API client | 16 |

## Korean Market Rules Reference

| Rule | Value | Notes |
|------|-------|-------|
| Price Limits | ±30% | ±15% before 2015-06-15 |
| Trading Days/Year | 252 | For annualization |
| Transaction Tax | 0.15% | Sell-side only (2025) |
| VI Dynamic | 3%/6% | KOSPI200 / others |
| VI Static | 10% | From previous close |

### Tick Size Table

| Price Range | Tick Size |
|-------------|-----------|
| < ₩1,000 | ₩1 |
| < ₩5,000 | ₩5 |
| < ₩10,000 | ₩10 |
| < ₩50,000 | ₩50 |
| < ₩100,000 | ₩100 |
| < ₩500,000 | ₩500 |
| ≥ ₩500,000 | ₩1,000 |

## Data Sync

```bash
# Initial download (5 years)
python scripts/sync_krx_data.py --init --years 5

# Daily incremental sync
python scripts/sync_krx_data.py --sync

# Sync foreign investor data
python scripts/sync_foreign_flow.py --days 30
```

## Development

```bash
# Run all tests
cargo test --workspace

# Run specific crate tests
cargo test -p krx-backtest-core

# Check for issues
cargo clippy --workspace

# Frontend dev
cd frontend && npm run dev

# Frontend build
cd frontend && npm run build
```

## Tech Stack

- **Backend**: Rust, Axum, SQLite, Parquet
- **Frontend**: Next.js 16, React, TypeScript, Tailwind CSS, Recharts
- **Data**: pykrx (Python), Parquet files

## License

MIT
