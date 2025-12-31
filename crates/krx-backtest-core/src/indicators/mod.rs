//! Technical indicators for signal generation in backtesting.
//!
//! This module provides a comprehensive library of technical analysis indicators
//! commonly used for generating trading signals in Korean stock (KOSPI/KOSDAQ) backtests.
//!
//! # Submodules
//!
//! - [`trend`] - Trend-following indicators (SMA, EMA)
//! - [`momentum`] - Momentum oscillators (RSI, MACD, Stochastic)
//! - [`volatility`] - Volatility measures (Bollinger Bands, ATR)
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_backtest_core::indicators::{
//!     trend::{sma, ema},
//!     momentum::{rsi, macd},
//!     volatility::{bollinger_bands, atr},
//! };
//!
//! let prices = vec![100.0, 102.0, 101.0, 103.0, 105.0];
//! let sma_20 = sma(&prices, 20);
//! let rsi_14 = rsi(&prices, 14);
//! ```
//!
//! # Design Philosophy
//!
//! All indicators follow these conventions:
//! - Accept `&[f64]` price slices for flexibility
//! - Return `Vec<f64>` or `Option<f64>` for computed values
//! - Use standard period defaults (e.g., RSI=14, MACD=12/26/9)
//! - Handle edge cases (insufficient data) gracefully
pub mod momentum;
pub mod trend;
pub mod volatility;

// Re-export commonly used types and functions for convenience
pub use momentum::*;
pub use trend::*;
pub use volatility::*;
