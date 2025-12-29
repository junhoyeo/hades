//! Korean market rules: tick sizes, price limits, transaction fees, trading calendar, VI rules.
//!
//! Supports spot trading (현물 거래) only. No short selling (공매도) or margin trading (신용거래).

pub mod calendar;
pub mod fees;
pub mod limits;
pub mod market;
pub mod tick;
pub mod vi;
// pub mod error;

pub use calendar::{
    get_trading_phase, is_order_type_allowed, KrxCalendar, OrderType, TradingPhase, TradingSession,
};
pub use fees::{FeeError, KoreanTransactionCostModel, Side, TaxRates, TaxSchedule};
pub use limits::{
    calculate_daily_limits, get_limit_pct_for_date, validate_within_limits, LimitError,
    PriceLimits, ReferencePriceSource,
};
pub use market::KoreaMarket;
pub use tick::{
    snap_to_tick, tick_size_krw, validate_tick_aligned, PriceRounding, TickError, TickTable,
    TickTier,
};
pub use vi::{
    check_vi_trigger, InstrumentCategory, Kospi200Index, ViError, ViThresholds, ViTrigger,
    VolatilityInterruptionRule,
};
