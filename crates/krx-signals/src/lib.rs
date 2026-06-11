//! # krx-signals — 너구리 methodology signal primitives (P-codes)
//!
//! Each signal is computed strictly through a [`MarketView`] (point-in-time;
//! see krx-view) and carries provenance from the trading records it encodes.
//! Spec: trading-bot/docs/strategy-spec.md §1.
//!
//! Implemented: P1 (turnover-rank new entrant), P2 (sector action),
//! P3 (MA state machine), P4 (first candle / base breakout),
//! P5 (relative strength), P6 (failed-breakout detector),
//! P9 (breadth), P10 (mega-cap ATH gap), P11 (Korea ETF volume spike),
//! P12 (group crowding), P13 (calendar risk windows).
//! Also: SectorMap taxonomy.

pub mod p1_new_entrant;
pub mod p2_sector_action;
pub mod p3_ma;
pub mod p4_first_candle;
pub mod p5_relative_strength;
pub mod p6_failed_breakout;
pub mod p9_breadth;
pub mod p10_ath_gap;
pub mod p11_etf_spike;
pub mod p12_crowding;
pub mod p13_calendar;
pub mod sector_map;

pub use p1_new_entrant::{new_entrants, NewEntrant, P1Config};
pub use p2_sector_action::{sector_action, P2Config, SectorAction};
pub use p3_ma::{ma_state, sma, MaState};
pub use p4_first_candle::{first_candles, FirstCandle, P4Config};
pub use p5_relative_strength::{market_return, relative_strength};
pub use p6_failed_breakout::{failed_breakouts, weekly_failure_count, FailedBreakout, P6Config};
pub use p9_breadth::{breadth, Breadth, P9Config};
pub use p10_ath_gap::{ath_gaps, AthGap, P10Config};
pub use p11_etf_spike::{etf_volume_spike, EtfSpike, P11Config};
pub use p12_crowding::{crowding, Crowding, P12Config};
pub use p13_calendar::{risk_windows, P13Config, RiskWindow};
pub use sector_map::SectorMap;
