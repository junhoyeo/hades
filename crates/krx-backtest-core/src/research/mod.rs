//! Research module for parameter optimization and strategy analysis.
//!
//! This module provides utilities for systematic backtesting parameter optimization,
//! including grid search (파라미터 스윕) over multiple parameter combinations.
//!
//! # Features
//!
//! - **Parameter Sweep (파라미터 스윕)**: Grid search over lookback periods and top_k values
//! - **Walk-Forward Testing (워크포워드 테스트)**: Rolling window validation with in-sample/out-of-sample periods
//! - **Parallel Execution**: Leverages Rayon for efficient multi-core processing
//! - **Ranked Results**: Returns results sorted by Sharpe ratio descending
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_backtest_core::research::{SweepConfig, run_parameter_sweep};
//!
//! // Create sweep configuration
//! let config = SweepConfig::default_ranges();
//!
//! // Run sweep with custom executor (mock or real backtest)
//! let results = run_parameter_sweep(&config, |lookback, top_k| {
//!     // Run backtest with these parameters
//!     (0.15, 1.2) // (total_return, sharpe_ratio)
//! });
//!
//! // Results are sorted by Sharpe ratio (highest first)
//! println!("Best config: lookback={}, top_k={}, sharpe={:.2}",
//!     results[0].lookback, results[0].top_k, results[0].sharpe_ratio);
//! ```

pub mod parameter_sweep;
pub mod walk_forward;

pub use parameter_sweep::*;
pub use walk_forward::*;
