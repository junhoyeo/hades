//! High-performance backtesting engine for Korean stocks (KOSPI/KOSDAQ).
//!
//! Supports spot trading (현물 거래) only. Uses 252 trading days per year.

pub mod config;
pub mod cross_sectional;
pub mod execution;
pub mod filter;
pub mod indicators;
pub mod metrics;
pub mod portfolio;
pub mod ranking;
pub mod research;
pub mod strategy;
pub mod vectorized;

pub use config::{BacktestFidelity, CrossSectionalConfig, VectorizedBacktestConfig};
pub use cross_sectional::{run_ranking_backtest, CrossSectionalResult};
pub use execution::{
    calculate_fillable_qty, check_trading_allowed, ExecutionError, ExecutionModel, TradingState,
};
pub use metrics::{
    calculate_calmar_ratio, calculate_sharpe_ratio, calculate_sortino_ratio, compute_max_drawdown,
    compute_returns, compute_sharpe_ratio, BacktestMetrics, MetricsConfig,
    DEFAULT_RISK_FREE_RATE_KOREA, KOREAN_TRADING_DAYS_PER_YEAR,
};
pub use portfolio::{KrwPortfolio, Position};
pub use ranking::{bottom_k_indices, fractional_rank_descending, top_k_indices};
pub use vectorized::{
    run_parallel_vectorized_backtests, run_sequential_vectorized_backtests,
    run_vectorized_backtest, VectorizedBacktestResult,
};

pub use strategy::{
    BacktestConfig, BacktestResult, EntryMethod, FilterPreset, MarketFilter, Period,
    RotationPeriod, SelectionMethod, StockFilter, TradeExecution, TradeLog,
    run_backtest, run_detailed_backtest, select_by_foreign_flow, select_by_foreign_flow_with_scores,
    filter_universe_extended, calculate_listing_months,
    BASKET_SIZE, COMMISSION_RATE, INITIAL_CAPITAL, MONTHLY_LOOKBACK_DAYS, TAX_RATE,
    WEEKLY_LOOKBACK_DAYS,
    EnsembleConfig, WeightedMethod, ensemble_select, select_top_n,
    DualMomentumFilter, calculate_momentum_return, filter_by_dual_momentum,
    filter_by_dual_momentum_with_returns, passes_dual_momentum, DEFAULT_LOOKBACK_DAYS,
};

pub use krx_data::{ForeignFlowMetric, ForeignFlowParams};

pub use filter::{
    apply_universe_filter, FilterableStock, MarketType, UniverseFilter, UniverseFilterPreset,
};

pub use research::{
    best_by_return, best_by_sharpe, filter_positive_sharpe, run_parameter_sweep,
    run_parameter_sweep_sequential, SweepConfig, SweepResult,
    run_walk_forward_test, run_walk_forward_test_sequential,
    WalkForwardConfig, WalkForwardResult, WalkForwardWindow, WindowRange,
};
