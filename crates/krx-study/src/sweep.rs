//! Sweep harness: enumerates all anchor dates from SWEEP_START onward.
//!
//! Opens ONE ParquetMarketView at the last available date (snapshot cache shared),
//! derives a Clamped sub-view per anchor date for signal evaluation,
//! and provides the parent view + full trading-day list for forward-return
//! computation (evaluation side).

use krx_view::{clamp, Clamped, Date, MarketView, ParquetMarketView, ViewError};
use std::path::Path;

/// Open the parent view anchored at the last available date.
pub fn open_parent(data_dir: &Path) -> Result<ParquetMarketView, ViewError> {
    // Scan universe/ for the most recent parquet file.
    let uni_dir = data_dir.join("universe");
    let mut dates: Vec<Date> = Vec::new();
    for entry in std::fs::read_dir(&uni_dir).map_err(|e| ViewError::Io(e.to_string()))? {
        let entry = entry.map_err(|e| ViewError::Io(e.to_string()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(stem) = name.strip_suffix(".parquet") {
            if let Ok(d) = stem.parse::<Date>() {
                dates.push(d);
            }
        }
    }
    if dates.is_empty() {
        return Err(ViewError::NoData(0));
    }
    dates.sort_unstable();
    let last = *dates.last().unwrap();
    ParquetMarketView::open(data_dir, last)
}

/// All trading days in the parent view from SWEEP_START inclusive.
pub fn sweep_dates(view: &dyn MarketView, start: Date) -> Vec<Date> {
    view.trading_days(usize::MAX)
        .into_iter()
        .filter(|&d| d >= start)
        .collect()
}

/// Clamp the parent view at `anchor`. Propagates errors.
pub fn clamp_at<'a>(
    view: &'a dyn MarketView,
    anchor: Date,
) -> Result<Clamped<'a, dyn MarketView + 'a>, ViewError> {
    clamp(view, anchor)
}

/// IPO guard: returns true if `symbol` had a row on the day BEFORE `t`.
/// `all_days` is the full sorted trading-day list from the parent view.
pub fn ipo_guard(view: &dyn MarketView, symbol: &str, t: Date, all_days: &[Date]) -> bool {
    let idx = all_days.iter().position(|&d| d == t);
    let Some(i) = idx else { return false };
    if i == 0 {
        return false; // no prior day
    }
    let prev = all_days[i - 1];
    view.snapshot(prev)
        .ok()
        .map(|snap| snap.contains_key(symbol))
        .unwrap_or(false)
}
