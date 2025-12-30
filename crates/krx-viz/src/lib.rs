//! krx-viz: Korean Stock Backtesting Visualization
//!
//! High-performance visualization library for Korean stock market backtesting.
//!
//! # Features
//! - Equity curve visualization
//! - Drawdown analysis charts
//! - Monthly returns heatmap
//! - Rolling performance metrics
//! - Trade marker overlays
//! - Terminal-based metrics tables
//! - Full backtest reports
//!
//! # Integration with krx-backtest-core
//! Uses `BacktestMetrics` and `CrossSectionalResult` directly via adapters.
//!
//! # Korean Localization
//! - Number formatting with man/eok/jo units (만/억/조)
//! - Won (KRW) currency symbol
//! - Korean date formatting
//!
//! # Example
//! ```rust,ignore
//! use krx_viz::prelude::*;
//! use krx_backtest_core::BacktestMetrics;
//!
//! // Direct usage with BacktestMetrics
//! let metrics: BacktestMetrics = run_backtest(...);
//! print_metrics_table(&metrics, None);
//!
//! // Or use the report builder
//! BacktestReport::new(&metrics)
//!     .with_cross_sectional(&result)
//!     .generate()?;
//! ```

// Core modules
pub mod colors;       // Task 2: Okabe-Ito color palette
pub mod config;       // Task 5: Chart configuration
pub mod error;        // Task 4: VizError enum
pub mod format;       // Task 3: Korean number/date formatting

// Infrastructure modules
// pub mod render;      // Task 5.5: Shared rendering utilities
// pub mod adapters;    // Task 5.6: Type conversions from krx-backtest-core/krx-data

// Chart modules
// pub mod charts;      // Tasks 6-11: Chart implementations

// Report module
// pub mod report;      // Task 12: BacktestReport combining all visualizations

// Prelude for convenient imports (uncomment when modules are implemented)
// pub mod prelude {
//     pub use crate::colors::*;
//     pub use crate::config::*;
//     pub use crate::error::{VizError, VizResult};
//     pub use crate::format::*;
//     pub use crate::render::{MeshConfig, LegendConfig, LegendPosition};
//     pub use crate::report::{BacktestReport, ReportConfig, ReportCharts, GeneratedReport};
//     pub use crate::adapters::*;
//     pub use crate::charts::{
//         equity_curve::{EquityPointNAV, draw_equity_curve, draw_equity_curve_png, draw_equity_curve_svg},
//         drawdown::{DrawdownPoint, draw_drawdown, calculate_drawdowns},
//         metrics_table::{render_metrics_table, print_metrics_table},
//         monthly_heatmap::{MonthlyReturns, draw_monthly_heatmap},
//         rolling_sharpe::{RollingPoint, calculate_rolling_sharpe, draw_rolling_sharpe},
//         trade_markers::{TradeMarker, TradeType, PricePoint, draw_trade_markers, draw_trade_markers_ohlcv},
//     };
//     
//     // Re-export from sibling crates for convenience
//     pub use krx_backtest_core::BacktestMetrics;
//     pub use krx_data::OHLCV;
// }
