# Hades

High-performance Korean stock (KOSPI/KOSDAQ) backtesting system in Rust.

## Features

- **Korean Market Rules**: Price limits (±30%), tick sizes, transaction tax (거래세)
- **VI System**: Volatility Interruption with 3%/6% dynamic and 10% static thresholds
- **Spot Trading**: 현물 거래 only (no short selling, no margin)
- **Cross-Sectional Backtests**: Momentum/ranking strategies across multiple assets
- **Vectorized Backtests**: Single-asset signal-based backtests with Rayon parallelization
- **932 Tests**: Comprehensive test coverage across all crates

## Project Structure

```
hades/
├── crates/
│   ├── krx-market/        # Korean market rules (266 tests)
│   ├── krx-data/          # Data providers (188 tests)
│   ├── krx-backtest-core/ # Backtest engines (462 tests)
│   └── tossinvest/        # TossInvest API client (16 tests)
├── scripts/
│   └── sync_krx_data.py   # OHLCV data downloader (pykrx)
└── data/
    └── ohlcv/             # Parquet files per symbol
```

## Installation

```bash
git clone https://github.com/junhoyeo/hades
cd hades
cargo build --release
```

## Quick Start

### Run a Vectorized Backtest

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
println!("Max Drawdown: {:.2}%", result.max_drawdown * 100.0);
```

### Run a Cross-Sectional Ranking Backtest

```rust
use ndarray::array;
use krx_backtest_core::{
    run_ranking_backtest, CrossSectionalConfig,
};

// prices[day][asset], rankings[day][asset]
let prices = array![
    [100.0, 200.0, 150.0],
    [105.0, 195.0, 155.0],
    [110.0, 190.0, 160.0],
];
let rankings = array![
    [1.0, 3.0, 2.0],  // Asset 1 ranked highest
    [2.0, 1.0, 3.0],  // Asset 1 ranked highest
    [3.0, 2.0, 1.0],  // Asset 2 ranked highest
];

let config = CrossSectionalConfig::default();
let result = run_ranking_backtest(&prices, &rankings, 0.34, &config);

println!("Trades: {}", result.num_trades);
println!("Sharpe: {:.2}", result.sharpe_ratio);
```

### Parallel Backtests with Rayon

```rust
use krx_backtest_core::{
    run_parallel_vectorized_backtests, VectorizedBacktestConfig,
};

let prices = vec![100.0, 105.0, 103.0, 108.0, 110.0];
let signal_variations: Vec<Vec<f64>> = (0..1000)
    .map(|_| generate_random_signals())
    .collect();

let config = VectorizedBacktestConfig::default();
let results = run_parallel_vectorized_backtests(&prices, &signal_variations, config);

// Process 1000 backtests in parallel
for (i, result) in results.iter().enumerate() {
    println!("Strategy {}: {:.2}%", i, result.total_return * 100.0);
}
```

## Crates

### krx-market

Korean market rules and regulations.

| Module | Description |
|--------|-------------|
| `tick` | Tick size table, `snap_to_tick()` |
| `limits` | ±30% price limits (±15% before 2015-06-15) |
| `fees` | Transaction tax: 0.18% (KOSPI), 0.18% (KOSDAQ) in 2025 |
| `calendar` | Trading hours, holidays, `TradingPhase` enum |
| `vi` | Volatility Interruption: 3%/6% dynamic, 10% static |

```rust
use krx_market::{snap_to_tick, calculate_daily_limits, KoreaMarket};

let price = 54_321;
let snapped = snap_to_tick(price, true);  // 54_300 (buy: round down)

let (lower, upper) = calculate_daily_limits(50_000, KoreaMarket::Kospi);
// lower = 35_000, upper = 65_000 (±30%)
```

### krx-data

Data loading from CSV/Parquet files.

```rust
use krx_data::{ParquetDataProvider, DataProvider, Symbol};

let provider = ParquetDataProvider::new("./data/ohlcv");
let samsung = Symbol::new("005930");

let bars = provider.get_ohlcv(&samsung, 20240101, 20241231).await?;
for bar in &bars {
    println!("{}: close={}", bar.date, bar.close);
}
```

### krx-backtest-core

Backtest engines and metrics.

| Module | Description |
|--------|-------------|
| `vectorized` | Single-asset vectorized backtests |
| `cross_sectional` | Multi-asset ranking backtests |
| `metrics` | Sharpe, Sortino, Calmar, max drawdown |
| `ranking` | `top_k_indices`, `fractional_rank_descending` |
| `execution` | VI halt handling, partial fills |
| `portfolio` | `KrwPortfolio`, position tracking |

### tossinvest

TossInvest (토스증권) API client for real-time quotes.

```rust
use tossinvest::Client;

let client = Client::builder()
    .cookie("your_session_cookie")
    .build()?;

let quotes = client.prices().get_quotes("005930").await?;
println!("Samsung: {}", quotes.current_price);
```

## Data Sync Tool

Download OHLCV data using pykrx (Python).

```bash
# Install dependencies
pip install pykrx pandas pyarrow tqdm

# Initial download (5 years of all KOSPI/KOSDAQ stocks)
python scripts/sync_krx_data.py --init --years 5

# Daily incremental sync
python scripts/sync_krx_data.py --sync

# Check status
python scripts/sync_krx_data.py --status
```

Data is saved to `data/ohlcv/{ticker}.parquet` with columns:
- `date` (i32): YYYYMMDD format
- `open`, `high`, `low`, `close` (i64): Prices in KRW
- `volume` (i64): Share count
- `amount` (i64): Trading value in KRW

## Korean Market Rules Reference

| Rule | Value | Notes |
|------|-------|-------|
| Price Limits | ±30% | ±15% before 2015-06-15 |
| Trading Days/Year | 252 | For annualization |
| Transaction Tax (KOSPI) | 0.15% | STT 0% + Rural 0.15%, Sell-side only (2025) |
| Transaction Tax (KOSDAQ) | 0.15% | STT 0.15% + Rural 0%, Sell-side only (2025) |
| VI Dynamic Threshold | 3% (KOSPI200) / 6% (others) | From session reference |
| VI Static Threshold | 10% | From previous close |
| VI Cooling Period | 2 minutes | Max 5 triggers/day |

### Tick Size Table

| Price Range | Tick Size |
|-------------|-----------|
| < 1,000 | 1 |
| < 5,000 | 5 |
| < 10,000 | 10 |
| < 50,000 | 50 |
| < 100,000 | 100 |
| < 500,000 | 500 |
| ≥ 500,000 | 1,000 |

## Testing

```bash
# Run all tests
cargo test --workspace

# Run specific crate
cargo test --package krx-backtest-core

# Skip PyO3 linking issues (for library tests)
cargo test --package krx-backtest-core --lib
```

## License

MIT
