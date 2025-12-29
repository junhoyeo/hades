//! High-performance backtesting engine for Korean stocks (KOSPI/KOSDAQ) with PyO3 bindings.
//!
//! Supports spot trading (현물 거래) only. Uses 252 trading days per year.

use pyo3::prelude::*;

pub mod config;
// pub mod metrics;
pub mod portfolio;
// pub mod ranking;
// pub mod vectorized;
// pub mod cross_sectional;
// pub mod execution;
// pub mod error;

pub use config::{BacktestFidelity, CrossSectionalConfig, VectorizedBacktestConfig};
pub use portfolio::{KrwPortfolio, Position};

#[pymodule]
fn krx_backtest_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<config::BacktestFidelity>()?;
    m.add_class::<config::VectorizedBacktestConfig>()?;
    m.add_class::<config::CrossSectionalConfig>()?;
    Ok(())
}
