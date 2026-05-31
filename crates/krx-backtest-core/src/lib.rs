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
pub mod signal_backtest;
pub mod strategy;
pub mod vectorized;

pub use config::{BacktestFidelity, CrossSectionalConfig, VectorizedBacktestConfig};
pub use cross_sectional::{CrossSectionalResult, run_ranking_backtest};
pub use execution::{
    ExecutionError, ExecutionModel, TradingState, calculate_fillable_qty, check_trading_allowed,
};
pub use metrics::{
    BacktestMetrics, DEFAULT_RISK_FREE_RATE_KOREA, KOREAN_TRADING_DAYS_PER_YEAR, MetricsConfig,
    calculate_calmar_ratio, calculate_sharpe_ratio, calculate_sortino_ratio, compute_max_drawdown,
    compute_returns, compute_sharpe_ratio,
};
pub use portfolio::{KrwPortfolio, Position};
pub use ranking::{bottom_k_indices, fractional_rank_descending, top_k_indices};
pub use signal_backtest::{
    ClosedTrade, EntryTiming, EquityPoint, SignalBacktestConfig, SignalBacktestResult, SignalEntry,
    run_signal_backtest,
};
pub use vectorized::{
    VectorizedBacktestResult, run_parallel_vectorized_backtests,
    run_sequential_vectorized_backtests, run_vectorized_backtest,
};

pub use strategy::{
    BASKET_SIZE, BacktestConfig, BacktestResult, COMMISSION_RATE, DEFAULT_LOOKBACK_DAYS,
    DualMomentumFilter, EnsembleConfig, EntryMethod, FilterPreset, INITIAL_CAPITAL,
    MONTHLY_LOOKBACK_DAYS, MarketFilter, Period, RotationPeriod, SelectionMethod, StockFilter,
    TAX_RATE, TradeExecution, TradeLog, WEEKLY_LOOKBACK_DAYS, WeightedMethod,
    calculate_listing_months, calculate_momentum_return, ensemble_select, filter_by_dual_momentum,
    filter_by_dual_momentum_with_returns, filter_universe_extended, passes_dual_momentum,
    run_backtest, run_detailed_backtest, select_by_foreign_flow,
    select_by_foreign_flow_with_scores, select_top_n,
};

pub use krx_data::{ForeignFlowMetric, ForeignFlowParams};

pub use filter::{
    FilterableStock, MarketType, UniverseFilter, UniverseFilterPreset, apply_universe_filter,
};

pub use research::{
    SweepConfig, SweepResult, WalkForwardConfig, WalkForwardResult, WalkForwardWindow, WindowRange,
    best_by_return, best_by_sharpe, filter_positive_sharpe, run_parameter_sweep,
    run_parameter_sweep_sequential, run_walk_forward_test, run_walk_forward_test_sequential,
};
