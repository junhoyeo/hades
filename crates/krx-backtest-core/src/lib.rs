//! High-performance backtesting engine for Korean stocks (KOSPI/KOSDAQ) with PyO3 bindings.
//!
//! Supports spot trading (현물 거래) only. Uses 252 trading days per year.

use pyo3::prelude::*;

pub mod config;
pub mod cross_sectional;
pub mod execution;
pub mod metrics;
pub mod portfolio;
pub mod ranking;
pub mod vectorized;
// pub mod error;

pub use config::{BacktestFidelity, CrossSectionalConfig, VectorizedBacktestConfig};
pub use metrics::{
    calculate_calmar_ratio, calculate_sharpe_ratio, calculate_sortino_ratio, compute_max_drawdown,
    compute_returns, compute_sharpe_ratio, BacktestMetrics, MetricsConfig,
    DEFAULT_RISK_FREE_RATE_KOREA, KOREAN_TRADING_DAYS_PER_YEAR,
};
pub use portfolio::{KrwPortfolio, Position};
pub use ranking::{bottom_k_indices, fractional_rank_descending, top_k_indices};
pub use execution::{calculate_fillable_qty, check_trading_allowed, ExecutionError, ExecutionModel, TradingState};
pub use cross_sectional::{run_ranking_backtest, CrossSectionalResult};
pub use vectorized::{
    run_parallel_vectorized_backtests, run_sequential_vectorized_backtests,
    run_vectorized_backtest, VectorizedBacktestResult,
};

#[pymodule]
fn krx_backtest_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<config::BacktestFidelity>()?;
    m.add_class::<config::VectorizedBacktestConfig>()?;
    m.add_class::<config::CrossSectionalConfig>()?;
    m.add_class::<BacktestMetrics>()?;
    m.add_class::<MetricsConfig>()?;
    m.add_class::<VectorizedBacktestResult>()?;
    m.add_class::<CrossSectionalResult>()?;
    Ok(())
}
