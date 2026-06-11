//! # krx-signals — 너구리 methodology signal primitives (P-codes)
//!
//! Each signal is computed strictly through a [`MarketView`] (point-in-time;
//! see krx-view) and carries provenance from the trading records it encodes.
//! Spec: trading-bot/docs/strategy-spec.md §1.
//!
//! Implemented: P1 (turnover-rank new entrant), P3 (MA state machine),
//! P5 (relative strength), P9 (breadth). Remaining P-codes land with their
//! event studies.

pub mod p1_new_entrant;
pub mod p3_ma;
pub mod p5_relative_strength;
pub mod p9_breadth;

pub use p1_new_entrant::{new_entrants, NewEntrant, P1Config};
pub use p3_ma::{ma_state, sma, MaState};
pub use p5_relative_strength::{market_return, relative_strength};
pub use p9_breadth::{breadth, Breadth, P9Config};
