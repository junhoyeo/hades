//! # krx-view — point-in-time market data access
//!
//! The ONLY path through which strategy code may read market data.
//! A `MarketView` is anchored at `as_of`; data after that date is
//! unreachable by construction. Backtests use a past `as_of`, live uses
//! today — same strategy code, same path (backtest–live parity).
//!
//! This is the structural defense against lookahead bias: strategies
//! request only the slices they need at each point in time, and the view
//! physically cannot answer about the future.
//!
//! Data source: per-date universe snapshots (`data/universe/YYYYMMDD.parquet`,
//! built from the marcap dataset — survivorship-correct: delisted names
//! appear on the dates they were listed and vanish afterwards).

mod parquet_view;
pub mod calendar;
pub mod series;

pub use parquet_view::ParquetMarketView;

use std::collections::BTreeMap;
use thiserror::Error;

/// Trading date in YYYYMMDD format (e.g. 20260427), matching krx-data.
pub type Date = i32;

#[derive(Debug, Error)]
pub enum ViewError {
    /// A request crossed `as_of` into the future. Strategies that trigger
    /// this are buggy by definition — fail loudly, never silently clamp.
    #[error("PIT violation: requested {requested} but view is anchored at {as_of}")]
    FutureAccess { requested: Date, as_of: Date },
    #[error("no data for date {0} (holiday or missing snapshot)")]
    NoData(Date),
    #[error("io: {0}")]
    Io(String),
}

/// One stock's row in a daily universe snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct DayRow {
    pub symbol: String,
    pub name: String,
    /// "KOSPI" | "KOSDAQ" (KOSDAQ GLOBAL is normalized to KOSDAQ upstream)
    pub market: String,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    /// Daily change in percent (e.g. 15.91 for +15.91%)
    pub change_ratio: f64,
    pub volume: i64,
    /// Trading value in KRW (거래대금)
    pub amount: i64,
    pub market_cap: i64,
    pub shares: i64,
    /// Market-cap rank across the whole market (1 = largest)
    pub rank: i32,
}

/// A daily bar reconstructed for one symbol from snapshots.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub date: Date,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: i64,
    pub amount: i64,
}

/// Point-in-time market view anchored at `as_of`.
pub trait MarketView {
    /// The anchor date. No data after this date is reachable.
    fn as_of(&self) -> Date;

    /// Trading dates available in `(from, to]`-style lookback: the last
    /// `lookback` trading days up to and including `as_of`.
    fn trading_days(&self, lookback: usize) -> Vec<Date>;

    /// Full universe snapshot for a past trading day (`date <= as_of`).
    fn snapshot(&self, date: Date) -> Result<&BTreeMap<String, DayRow>, ViewError>;

    /// Daily bars for one symbol over the last `lookback` trading days
    /// ending at `as_of`. Days the symbol did not trade (halt, not yet
    /// listed, delisted) are simply absent — callers must not assume
    /// contiguity.
    fn bars(&self, symbol: &str, lookback: usize) -> Vec<Bar>;

    /// Symbols listed on `as_of`.
    fn universe(&self) -> Vec<String>;
}

/// In-memory implementation for unit tests (and synthetic experiments).
pub struct MemoryView {
    as_of: Date,
    /// date -> symbol -> row; may contain dates AFTER as_of on purpose —
    /// the trap tests prove those are unreachable through the trait.
    pub days: BTreeMap<Date, BTreeMap<String, DayRow>>,
}

impl MemoryView {
    pub fn new(as_of: Date, days: BTreeMap<Date, BTreeMap<String, DayRow>>) -> Self {
        Self { as_of, days }
    }

    fn past_days(&self) -> impl Iterator<Item = (&Date, &BTreeMap<String, DayRow>)> {
        self.days.range(..=self.as_of)
    }
}

impl MarketView for MemoryView {
    fn as_of(&self) -> Date {
        self.as_of
    }

    fn trading_days(&self, lookback: usize) -> Vec<Date> {
        let mut d: Vec<Date> = self.past_days().map(|(d, _)| *d).collect();
        let n = d.len().saturating_sub(lookback);
        d.drain(..n);
        d
    }

    fn snapshot(&self, date: Date) -> Result<&BTreeMap<String, DayRow>, ViewError> {
        if date > self.as_of {
            return Err(ViewError::FutureAccess { requested: date, as_of: self.as_of });
        }
        self.days.get(&date).ok_or(ViewError::NoData(date))
    }

    fn bars(&self, symbol: &str, lookback: usize) -> Vec<Bar> {
        let days = self.trading_days(lookback);
        days.iter()
            .filter_map(|d| {
                self.days.get(d).and_then(|snap| snap.get(symbol)).map(|r| Bar {
                    date: *d,
                    open: r.open,
                    high: r.high,
                    low: r.low,
                    close: r.close,
                    volume: r.volume,
                    amount: r.amount,
                })
            })
            .collect()
    }

    fn universe(&self) -> Vec<String> {
        self.days
            .get(&self.as_of)
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// A view re-anchored at an EARLIER date, borrowing the parent's storage.
///
/// This is how historical sweeps stay cheap and PIT-safe: open one
/// `ParquetMarketView` at the sweep's end date (snapshot cache shared),
/// then derive a `Clamped` per scan date. Clamping later than the parent
/// is a `FutureAccess` error — a sub-view can only narrow, never widen.
pub struct Clamped<'a, V: MarketView + ?Sized> {
    parent: &'a V,
    as_of: Date,
    /// parent trading days <= self.as_of (cached at construction)
    days: Vec<Date>,
}

/// Re-anchor `parent` at `as_of` (must be <= parent.as_of()).
pub fn clamp<V: MarketView + ?Sized>(parent: &V, as_of: Date) -> Result<Clamped<'_, V>, ViewError> {
    if as_of > parent.as_of() {
        return Err(ViewError::FutureAccess { requested: as_of, as_of: parent.as_of() });
    }
    let days: Vec<Date> = parent
        .trading_days(usize::MAX)
        .into_iter()
        .filter(|d| *d <= as_of)
        .collect();
    if days.is_empty() {
        return Err(ViewError::NoData(as_of));
    }
    Ok(Clamped { parent, as_of, days })
}

impl<V: MarketView + ?Sized> MarketView for Clamped<'_, V> {
    fn as_of(&self) -> Date {
        self.as_of
    }

    fn trading_days(&self, lookback: usize) -> Vec<Date> {
        let n = self.days.len().saturating_sub(lookback);
        self.days[n..].to_vec()
    }

    fn snapshot(&self, date: Date) -> Result<&BTreeMap<String, DayRow>, ViewError> {
        if date > self.as_of {
            return Err(ViewError::FutureAccess { requested: date, as_of: self.as_of });
        }
        self.parent.snapshot(date)
    }

    fn bars(&self, symbol: &str, lookback: usize) -> Vec<Bar> {
        self.trading_days(lookback)
            .into_iter()
            .filter_map(|d| {
                self.parent.snapshot(d).ok().and_then(|snap| snap.get(symbol)).map(|r| Bar {
                    date: d,
                    open: r.open,
                    high: r.high,
                    low: r.low,
                    close: r.close,
                    volume: r.volume,
                    amount: r.amount,
                })
            })
            .collect()
    }

    fn universe(&self) -> Vec<String> {
        let Some(&last) = self.days.last() else { return Vec::new() };
        match self.parent.snapshot(last) {
            Ok(snap) => snap.keys().cloned().collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Convenience constructor for tests.
pub fn row(symbol: &str, close: i64, change_ratio: f64, amount: i64, market_cap: i64) -> DayRow {
    DayRow {
        symbol: symbol.to_string(),
        name: symbol.to_string(),
        market: "KOSPI".to_string(),
        open: close,
        high: close,
        low: close,
        close,
        change_ratio,
        volume: 1,
        amount,
        market_cap,
        shares: 1,
        rank: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_with_future() -> MemoryView {
        let mut days = BTreeMap::new();
        for (d, px) in [(20260101, 100), (20260102, 110), (20260105, 120), (20260106, 999)] {
            let mut snap = BTreeMap::new();
            snap.insert("000001".to_string(), row("000001", px, 0.0, 1000, 10_000));
            days.insert(d, snap);
        }
        // anchored BEFORE the last day — 20260106 exists in storage but must
        // be unreachable
        MemoryView::new(20260105, days)
    }

    #[test]
    fn trap_future_snapshot_is_error() {
        let v = view_with_future();
        match v.snapshot(20260106) {
            Err(ViewError::FutureAccess { requested, as_of }) => {
                assert_eq!(requested, 20260106);
                assert_eq!(as_of, 20260105);
            }
            other => panic!("future access must error, got {other:?}"),
        }
    }

    #[test]
    fn trap_bars_never_cross_as_of() {
        let v = view_with_future();
        let bars = v.bars("000001", 100);
        assert_eq!(bars.len(), 3);
        assert!(bars.iter().all(|b| b.date <= v.as_of()));
        assert_eq!(bars.last().unwrap().close, 120); // not the future 999
    }

    #[test]
    fn trap_trading_days_clamped() {
        let v = view_with_future();
        assert_eq!(v.trading_days(100), vec![20260101, 20260102, 20260105]);
        assert_eq!(v.trading_days(2), vec![20260102, 20260105]);
    }

    #[test]
    fn clamp_narrows_and_never_widens() {
        let v = view_with_future(); // anchored 20260105
        let sub = clamp(&v, 20260102).unwrap();
        assert_eq!(sub.as_of(), 20260102);
        assert_eq!(sub.trading_days(10), vec![20260101, 20260102]);
        let bars = sub.bars("000001", 10);
        assert_eq!(bars.last().unwrap().close, 110); // not 120, not 999
        assert!(matches!(sub.snapshot(20260105), Err(ViewError::FutureAccess { .. })));
        // widening past the parent anchor is a PIT violation
        assert!(matches!(clamp(&v, 20260106), Err(ViewError::FutureAccess { .. })));
    }
}
