//! `CalendarView` — public market-event calendar.
//!
//! Schema: `date int32, kind string, label string, approx bool`
//!
//! # INTENTIONAL EXCEPTION to the as_of clamp
//! Calendar events are **static public schedules** (expiry dates, FOMC
//! meeting dates, index-rebalance windows, etc.) that were known in advance.
//! Therefore FUTURE events relative to `as_of` ARE visible through this API —
//! that is the entire point: a D−n warning requires knowing the event is
//! approaching.
//!
//! Contrast with earnings dates or disclosure-driven events: those are
//! **announcement-dated** (the exact date of an earnings surprise is not
//! known until it is announced) and must NOT be stored here.  Only events
//! whose schedule was public knowledge well before `as_of` belong in
//! `calendar/events.parquet`.

use std::fs::File;
use std::path::Path;

use arrow::array::{BooleanArray, Int32Array, StringArray};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::{Date, ViewError};

/// One public-calendar event.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEvent {
    pub date: Date,
    /// Event kind: "krx_expiry", "fomc", "index_rebalance", "msci_rebalance", …
    pub kind: String,
    /// Human-readable label (e.g. "2026-03 KOSPI 200 선물 만기").
    pub label: String,
    /// True when the exact date is approximate (e.g. MSCI effective date may shift ±1).
    pub approx: bool,
}

/// A loaded calendar, intentionally NOT clamped to `as_of`.
pub struct CalendarView {
    pub as_of: Date,
    events: Vec<CalendarEvent>,
}

fn col<'a, T: 'static>(batch: &'a RecordBatch, name: &str) -> Result<&'a T, ViewError> {
    batch
        .column_by_name(name)
        .and_then(|c| c.as_any().downcast_ref::<T>())
        .ok_or_else(|| ViewError::Io(format!("calendar column {name}: missing or wrong type")))
}

impl CalendarView {
    /// Load the calendar from `<data_dir>/calendar/events.parquet`, retaining
    /// ALL events (past and future — see module doc).
    pub fn open(data_dir: &Path, as_of: Date) -> Result<Self, ViewError> {
        let path = data_dir.join("calendar").join("events.parquet");
        let file = File::open(&path).map_err(|e| ViewError::Io(e.to_string()))?;
        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| ViewError::Io(e.to_string()))?
            .build()
            .map_err(|e| ViewError::Io(e.to_string()))?;

        let mut events = Vec::new();
        for batch in reader {
            let batch = batch.map_err(|e| ViewError::Io(e.to_string()))?;
            let date_col: &Int32Array = col(&batch, "date")?;
            let kind_col: &StringArray = col(&batch, "kind")?;
            let label_col: &StringArray = col(&batch, "label")?;
            let approx_col: &BooleanArray = col(&batch, "approx")?;

            for i in 0..batch.num_rows() {
                events.push(CalendarEvent {
                    date: date_col.value(i),
                    kind: kind_col.value(i).to_string(),
                    label: label_col.value(i).to_string(),
                    approx: approx_col.value(i),
                });
            }
        }

        events.sort_by_key(|e| e.date);
        Ok(Self { as_of, events })
    }

    /// All events (past and future relative to `as_of`).
    pub fn events(&self) -> &[CalendarEvent] {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{BooleanArray, Int32Array, StringArray};
    use arrow::datatypes::{DataType, Field, Schema};
    use parquet::arrow::ArrowWriter;
    use std::fs::File;
    use std::sync::Arc;

    /// Write a synthetic `calendar/events.parquet` for testing.
    pub fn write_calendar(
        data_dir: &Path,
        rows: &[(i32, &str, &str, bool)],
    ) {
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
    fn future_events_are_visible() {
        let tmp = tempfile::tempdir().unwrap();
        write_calendar(
            tmp.path(),
            &[
                (20260101, "fomc", "FOMC Jan", false),
                (20260115, "krx_expiry", "Jan expiry", false),
                (20260201, "fomc", "FOMC Feb", false),
            ],
        );
        let cal = CalendarView::open(tmp.path(), 20260110).unwrap();
        // as_of = 20260110; the 20260115 and 20260201 events are in the future
        // but must be visible.
        assert_eq!(cal.events().len(), 3);
        assert!(cal.events().iter().any(|e| e.date == 20260201));
    }

    #[test]
    fn events_sorted_ascending() {
        let tmp = tempfile::tempdir().unwrap();
        write_calendar(
            tmp.path(),
            &[
                (20260301, "fomc", "Mar FOMC", false),
                (20260101, "krx_expiry", "Jan expiry", false),
                (20260201, "fomc", "Feb FOMC", false),
            ],
        );
        let cal = CalendarView::open(tmp.path(), 20260101).unwrap();
        let dates: Vec<i32> = cal.events().iter().map(|e| e.date).collect();
        assert_eq!(dates, vec![20260101, 20260201, 20260301]);
    }
}
