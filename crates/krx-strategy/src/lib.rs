//! # krx-strategy — 너구리 strategy layer
//!
//! Implements the regime dial (R1/R2), composite strategies (S1–S4), portfolio
//! types, and the single shared `decide()` brain that drives both the backtester
//! and the episode replayer.
//!
//! Spec: trading-bot/docs/strategy-spec.md §2 (R-codes) §3 (S-codes) §5.3 §6 §7.

pub mod types;
pub mod decide;
pub mod backtest;
pub mod replay;
pub mod agent_backtest;

pub use types::*;
pub use decide::decide;
