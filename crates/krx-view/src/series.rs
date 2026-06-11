//! `ClampedSeries` — point-in-time OHLCV series for foreign-listed ETFs and
//! any overseas instrument with f64 prices.
//!
//! Schema: `date int32, open f64, high f64, low f64, close f64, volume int64`.
//! Rows with `date > as_of` are **silently excluded** (PIT clamp), consistent
//! with the `MarketView` contract for the domestic universe.

use std::fs::File;
use std::path::Path;

use arrow::array::{Float64Array, Int32Array, Int64Array};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::{Date, ViewError};

/// One OHLCV bar from a foreign-listed series (f64 prices, e.g. ETF NAV / USD).
#[derive(Clone, Debug, PartialEq)]
pub struct FBar {
    pub date: Date,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: i64,
}

/// A PIT-clamped OHLCV series loaded from a single parquet file.
///
/// Rows with `date > as_of` are excluded at load time.  The remaining bars
/// are stored in ascending date order.
pub struct ClampedSeries {
    as_of: Date,
    bars: Vec<FBar>,
}

fn col<'a, T: 'static>(batch: &'a RecordBatch, name: &str) -> Result<&'a T, ViewError> {
    batch
        .column_by_name(name)
        .and_then(|c| c.as_any().downcast_ref::<T>())
        .ok_or_else(|| ViewError::Io(format!("series column {name}: missing or wrong type")))
}

impl ClampedSeries {
    /// Open and parse a parquet file, retaining only rows with `date <= as_of`.
    pub fn open(path: &Path, as_of: Date) -> Result<Self, ViewError> {
        let file = File::open(path).map_err(|e| ViewError::Io(e.to_string()))?;
        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| ViewError::Io(e.to_string()))?
            .build()
            .map_err(|e| ViewError::Io(e.to_string()))?;

        let mut bars = Vec::new();
        for batch in reader {
            let batch = batch.map_err(|e| ViewError::Io(e.to_string()))?;
            let date_col: &Int32Array = col(&batch, "date")?;
            let open_col: &Float64Array = col(&batch, "open")?;
            let high_col: &Float64Array = col(&batch, "high")?;
            let low_col: &Float64Array = col(&batch, "low")?;
            let close_col: &Float64Array = col(&batch, "close")?;
            let vol_col: &Int64Array = col(&batch, "volume")?;

            for i in 0..batch.num_rows() {
                let date = date_col.value(i);
                if date > as_of {
                    continue; // PIT clamp: exclude future rows
                }
                bars.push(FBar {
                    date,
                    open: open_col.value(i),
                    high: high_col.value(i),
                    low: low_col.value(i),
                    close: close_col.value(i),
                    volume: vol_col.value(i),
                });
            }
        }

        bars.sort_by_key(|b| b.date);
        Ok(Self { as_of, bars })
    }

    /// Bars in ascending date order, all with `date <= as_of`.
    pub fn bars(&self) -> &[FBar] {
        &self.bars
    }

    /// The anchor date this series is clamped to.
    pub fn as_of(&self) -> Date {
        self.as_of
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float64Array, Int32Array, Int64Array};
    use arrow::datatypes::{DataType, Field, Schema};
    use parquet::arrow::ArrowWriter;
    use std::sync::Arc;

    fn write_series_parquet(path: &Path, rows: &[(i32, f64, f64, f64, f64, i64)]) {
        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("open", DataType::Float64, false),
            Field::new("high", DataType::Float64, false),
            Field::new("low", DataType::Float64, false),
            Field::new("close", DataType::Float64, false),
            Field::new("volume", DataType::Int64, false),
        ]));
        let n = rows.len();
        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int32Array::from(rows.iter().map(|r| r.0).collect::<Vec<_>>())),
                Arc::new(Float64Array::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(Float64Array::from(rows.iter().map(|r| r.2).collect::<Vec<_>>())),
                Arc::new(Float64Array::from(rows.iter().map(|r| r.3).collect::<Vec<_>>())),
                Arc::new(Float64Array::from(rows.iter().map(|r| r.4).collect::<Vec<_>>())),
                Arc::new(Int64Array::from(rows.iter().map(|r| r.5).collect::<Vec<_>>())),
            ],
        )
        .unwrap();
        let _ = n;
        let file = File::create(path).unwrap();
        let mut w = ArrowWriter::try_new(file, schema, None).unwrap();
        w.write(&batch).unwrap();
        w.close().unwrap();
    }

    #[test]
    fn future_rows_are_excluded() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("EWY.parquet");
        write_series_parquet(
            &path,
            &[
                (20260101, 50.0, 51.0, 49.0, 50.5, 1_000_000),
                (20260102, 51.0, 52.0, 50.5, 51.5, 1_200_000),
                (20260103, 55.0, 56.0, 54.0, 55.5, 2_000_000), // future
            ],
        );

        let series = ClampedSeries::open(&path, 20260102).unwrap();
        let bars = series.bars();
        assert_eq!(bars.len(), 2, "future row must be excluded");
        assert!(bars.iter().all(|b| b.date <= 20260102));
        assert_eq!(bars.last().unwrap().close, 51.5);
    }

    #[test]
    fn bars_sorted_ascending() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("EWY.parquet");
        // Write out-of-order.
        write_series_parquet(
            &path,
            &[
                (20260103, 55.0, 56.0, 54.0, 55.0, 1_000_000),
                (20260101, 50.0, 51.0, 49.0, 50.0, 800_000),
                (20260102, 51.0, 52.0, 50.0, 51.0, 900_000),
            ],
        );
        let series = ClampedSeries::open(&path, 20260103).unwrap();
        let dates: Vec<i32> = series.bars().iter().map(|b| b.date).collect();
        assert_eq!(dates, vec![20260101, 20260102, 20260103]);
    }
}
