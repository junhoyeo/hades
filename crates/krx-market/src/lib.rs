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
    KrxCalendar, OrderType, TradingPhase, TradingSession, get_trading_phase, is_order_type_allowed,
};
pub use fees::{FeeError, KoreanTransactionCostModel, Side, TaxRates, TaxSchedule};
pub use limits::{
    LimitError, PriceLimits, ReferencePriceSource, calculate_daily_limits, get_limit_pct_for_date,
    validate_within_limits,
};
pub use market::KoreaMarket;
pub use tick::{
    PriceRounding, TickError, TickTable, TickTier, snap_to_tick, tick_size_krw,
    validate_tick_aligned,
};
pub use vi::{
    InstrumentCategory, Kospi200Index, ViError, ViThresholds, ViTrigger,
    VolatilityInterruptionRule, check_vi_trigger,
};
