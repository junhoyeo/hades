# Hades

AI-friendly CLI for Korean stock (KOSPI/KOSDAQ) data and backtesting. Outputs machine-readable JSON by default.

## Web Dashboard

```bash
# Terminal 1: Start backend API server
cargo run -p krx-server  # Runs on port 3001

# Terminal 2: Start frontend
cd frontend && npm run dev  # Runs on port 3000
```

Open http://localhost:3000 for the dashboard with stock search, charts, and backtest UI.

## Installation

```bash
git clone https://github.com/junhoyeo/hades
cd hades
cargo build --release

# Binary available at ./target/release/hades
```

## Quick Start

```bash
# Sync OHLCV data
pip install pykrx pandas pyarrow tqdm
hades sync

# List available symbols
hades list --limit 10

# Get ticker info
hades ticker 005930

# Get OHLCV data
hades ohlcv 005930 --from 2024-01-01 --to 2024-12-31

# Run backtest
hades backtest --market kospi --strategy momentum --top-k 10

# Get foreign investor flow
hades foreign-flow 005930 --days 30
```

## Commands

### `hades sync`

Sync OHLCV data from KRX. Wraps the Python sync script.

```bash
hades sync              # Incremental sync
hades sync --init 1     # Initialize with 1 year of data
hades sync --init 3     # Initialize with 3 years of data
```

### `hades list`

List available symbols with OHLCV data.

```bash
hades list
hades list --limit 20
hades list --format table
```

**Output (JSON):**
```json
{
  "market": "all",
  "count": 5,
  "symbols": ["000020", "000040", "000050", "000060", "000070"]
}
```

### `hades ticker <symbol>`

Get ticker information and data availability for a symbol.

```bash
hades ticker 005930
hades ticker 005930 --format table
```

**Output (JSON):**
```json
{
  "symbol": "005930",
  "market": "KOSPI",
  "data_available": true,
  "first_date": "2024-01-02",
  "last_date": "2025-01-31",
  "total_bars": 260,
  "last_close": 53400
}
```

### `hades ohlcv <symbol>`

Get OHLCV (Open, High, Low, Close, Volume) data.

```bash
hades ohlcv 005930
hades ohlcv 005930 --from 2024-01-01 --to 2024-06-30
hades ohlcv 005930 --limit 30
hades ohlcv 005930 --format csv
```

**Output (JSON):**
```json
{
  "symbol": "005930",
  "bars": [
    {
      "date": "2024-01-02",
      "open": 74200,
      "high": 74500,
      "low": 73800,
      "close": 74300,
      "volume": 12345678,
      "amount": 912345678000
    }
  ]
}
```

### `hades backtest`

Run cross-sectional momentum backtests.

```bash
# Basic backtest
hades backtest --market kospi --strategy momentum --top-k 10

# With date range
hades backtest --market kosdaq --strategy momentum --top-k 5 \
  --from 2023-01-01 --to 2024-12-31

# With rotation period
hades backtest --market all --strategy momentum --top-k 20 \
  --rotation monthly

# With filter preset
hades backtest --market kospi --strategy momentum --top-k 10 \
  --filter conservative

# With entry timing
hades backtest --market kospi --strategy momentum --top-k 10 \
  --entry day2
```

**Options:**
| Option | Values | Default | Description |
|--------|--------|---------|-------------|
| `--market` | kospi, kosdaq, all | all | Market to trade |
| `--strategy` | momentum, volume_breakout, mean_reversion, low_volatility, random | momentum | Selection strategy |
| `--top-k` | 1-100 | 10 | Number of stocks to hold |
| `--rotation` | weekly, monthly | monthly | Rebalancing frequency |
| `--filter` | conservative, moderate, aggressive | moderate | Universe filter |
| `--entry` | day1, gapdown | day1 | Entry timing |
| `--from` | YYYY-MM-DD | 1 year ago | Start date |
| `--to` | YYYY-MM-DD | today | End date |

**Output (JSON):**
```json
{
  "config": {
    "market": "kospi",
    "strategy": "momentum",
    "top_k": 10,
    "rotation": "monthly",
    "filter_preset": "moderate",
    "entry": "day1",
    "start_date": "2024-01-01",
    "end_date": "2024-12-31"
  },
  "results": {
    "total_return_pct": 25.34,
    "final_value": 125340000,
    "initial_capital": 100000000,
    "num_trades": 120,
    "avg_stocks_passed": 45.5
  }
}
```

### `hades foreign-flow <symbol>`

Get foreign investor flow data.

```bash
hades foreign-flow 005930
hades foreign-flow 005930 --days 60
hades foreign-flow 005930 --format table
```

**Output (JSON):**
```json
{
  "symbol": "005930",
  "period_days": 30,
  "metrics": {
    "total_net_buy_volume": 45678901,
    "total_net_buy_value": 2500000000000,
    "avg_daily_net_buy_volume": 1522630.0,
    "avg_daily_net_buy_value": 83333333333.3,
    "consecutive_buy_days": 5
  }
}
```

## Output Formats

All commands support `--format` option:

| Format | Description |
|--------|-------------|
| `json` | Machine-readable JSON (default) |
| `csv` | Comma-separated values |
| `table` | Human-readable table |

```bash
hades ohlcv 005930 --format json   # Default
hades ohlcv 005930 --format csv    # For spreadsheets
hades ohlcv 005930 --format table  # For humans
```

## Project Structure

```
hades/
├── crates/
│   ├── hades-cli/         # CLI binary (this tool)
│   ├── krx-market/        # Korean market rules (266 tests)
│   ├── krx-data/          # Data providers & types (253 tests)
│   ├── krx-backtest-core/ # Backtest engines (494 tests)
│   ├── krx-server/        # REST API server (Axum)
│   ├── krx-viz/           # Visualization components
│   └── tossinvest/        # TossInvest API client (16 tests)
├── scripts/
│   ├── sync_krx_data.py       # OHLCV data downloader (pykrx)
│   └── sync_foreign_flow.py   # Foreign investor data sync
└── data/
    ├── ohlcv/             # Parquet files per symbol
    └── foreign_flow/      # Foreign investor flow data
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

## Crates

| Crate | Description | Tests |
|-------|-------------|-------|
| `hades-cli` | AI-friendly CLI for stock data and backtesting | - |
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

## Development

```bash
# Run all tests
cargo test --workspace

# Run specific crate tests
cargo test -p krx-backtest-core

# Build CLI
cargo build --release -p hades-cli

# Check for issues
cargo clippy --workspace
```

## License

MIT
