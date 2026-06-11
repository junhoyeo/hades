//! P13 — calendar risk windows.
//!
//! Provenance: "일정 플레이"; "실적시즌 마감 → 테마 ON".
//! Expiry/FOMC/rebalance dates within the next `horizon_days` calendar days
//! are flagged as risk windows — cut gross exposure and avoid new entries
//! on high-conviction leverage plays.
//!
//! Calendar events are intentionally forward-looking (see `krx_view::calendar`
//! module doc for the justification): the schedule was public knowledge before
//! `as_of`, so it is safe and correct to show upcoming events.

use serde::{Deserialize, Serialize};
use krx_view::calendar::CalendarView;

/// Configuration for P13.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct P13Config {
    /// Calendar days after as_of to look ahead (default 5).
    pub horizon_days: i32,
    /// Event kinds to include (default: krx_expiry, fomc, index_rebalance, msci_rebalance).
    pub kinds: Vec<String>,
}

impl Default for P13Config {
    fn default() -> Self {
        Self {
            horizon_days: 5,
            kinds: vec![
                "krx_expiry".to_string(),
                "fomc".to_string(),
                "index_rebalance".to_string(),
                "msci_rebalance".to_string(),
            ],
        }
    }
}

/// An upcoming risk event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RiskWindow {
    pub date: i32,
    pub kind: String,
    pub label: String,
    /// Calendar days until the event from as_of.
    pub days_until: i32,
}

/// Convert a YYYYMMDD integer to a day-count for simple calendar arithmetic.
/// We use a naive conversion: days since an epoch, good enough for ±10 day
/// comparisons without pulling in a full date library.
fn yyyymmdd_to_days(d: i32) -> i32 {
    let y = d / 10000;
    let m = (d / 100) % 100;
    let day = d % 100;
    // Days from year 0: Gregorian approximation.
    let yy = y - 1;
    let days_y = 365 * yy + yy / 4 - yy / 100 + yy / 400;
    let days_m = [0i32, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 1 } else { 0 };
    let extra = if m > 2 { leap } else { 0 };
    days_y + days_m[(m - 1) as usize] + extra + day
}

/// Risk windows within `cfg.horizon_days` calendar days after as_of.
pub fn risk_windows(cal: &CalendarView, cfg: &P13Config) -> Vec<RiskWindow> {
    let as_of = cal.as_of;
    let as_of_days = yyyymmdd_to_days(as_of);

    cal.events()
        .iter()
        .filter(|e| {
            if !cfg.kinds.iter().any(|k| k == &e.kind) {
                return false;
            }
            let event_days = yyyymmdd_to_days(e.date);
            let diff = event_days - as_of_days;
            diff >= 0 && diff <= cfg.horizon_days
        })
        .map(|e| {
            let days_until = yyyymmdd_to_days(e.date) - as_of_days;
            RiskWindow {
                date: e.date,
                kind: e.kind.clone(),
                label: e.label.clone(),
                days_until,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{BooleanArray, Int32Array, StringArray};
    use arrow::datatypes::{DataType, Field, Schema};
    use krx_view::calendar::CalendarView;
    use parquet::arrow::ArrowWriter;
    use std::fs::File;
    use std::path::Path;
    use std::sync::Arc;

    fn write_calendar(data_dir: &Path, rows: &[(i32, &str, &str, bool)]) {
        let cal_dir = data_dir.join("calendar");
        std::fs::create_dir_all(&cal_dir).unwrap();
        let path = cal_dir.join("events.parquet");
        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("kind", DataType::Utf8, false),
            Field::new("label", DataType::Utf8, false),
            Field::new("approx", DataType::Boolean, false),
        ]));
        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int32Array::from(rows.iter().map(|r| r.0).collect::<Vec<_>>())),
                Arc::new(StringArray::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(StringArray::from(rows.iter().map(|r| r.2).collect::<Vec<_>>())),
                Arc::new(BooleanArray::from(rows.iter().map(|r| r.3).collect::<Vec<_>>())),
            ],
        )
        .unwrap();
        let file = File::create(&path).unwrap();
        let mut w = ArrowWriter::try_new(file, schema, None).unwrap();
        w.write(&batch).unwrap();
        w.close().unwrap();
    }

    #[test]
    fn events_within_horizon_returned() {
        let tmp = tempfile::tempdir().unwrap();
        write_calendar(
            tmp.path(),
            &[
                (20260110, "krx_expiry", "Jan expiry", false),
                (20260113, "fomc", "FOMC Jan", false),
                (20260120, "fomc", "FOMC Jan late", false), // beyond 5-day horizon
                (20260109, "krx_expiry", "yesterday expiry", false), // past
            ],
        );
        let cal = CalendarView::open(tmp.path(), 20260110).unwrap();
        let windows = risk_windows(
            &cal,
            &P13Config { horizon_days: 5, kinds: vec!["krx_expiry".into(), "fomc".into()] },
        );
        // as_of=20260110, horizon=[110..115].
        // 20260110 (diff=0 ✓), 20260113 (diff=3 ✓), 20260120 (diff=10 ✗), 20260109 (diff=-1 ✗)
        assert_eq!(windows.len(), 2, "windows={windows:?}");
        assert!(windows.iter().any(|w| w.date == 20260110 && w.days_until == 0));
        assert!(windows.iter().any(|w| w.date == 20260113 && w.days_until == 3));
    }

    #[test]
    fn unknown_kind_filtered_out() {
        let tmp = tempfile::tempdir().unwrap();
        write_calendar(
            tmp.path(),
            &[(20260111, "earnings_season", "Q4 earnings open", false)],
        );
        let cal = CalendarView::open(tmp.path(), 20260110).unwrap();
        let windows = risk_windows(&cal, &P13Config::default());
        assert!(
            windows.is_empty(),
            "earnings_season is not in default kinds, should be filtered"
        );
    }

    #[test]
    fn past_events_not_returned() {
        let tmp = tempfile::tempdir().unwrap();
        write_calendar(
            tmp.path(),
            &[(20260105, "fomc", "Past FOMC", false)],
        );
        let cal = CalendarView::open(tmp.path(), 20260110).unwrap();
        let windows = risk_windows(&cal, &P13Config::default());
        assert!(windows.is_empty(), "past event should not appear");
    }
}
