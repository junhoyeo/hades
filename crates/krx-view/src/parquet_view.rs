//! Parquet-backed `MarketView` over per-date universe snapshots.
//!
//! Layout: `<data_dir>/universe/YYYYMMDD.parquet` (one file per trading day,
//! all listed symbols — written by trading-bot/packages/ingest).
//!
//! The view discovers available trading days at open time but only loads a
//! day's snapshot when first requested (lazy, cached) — strategies read only
//! the slices they need.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Mutex;

use arrow::array::{Array, Float64Array, Int32Array, Int64Array, StringArray};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::{Bar, Date, DayRow, MarketView, ViewError};

pub struct ParquetMarketView {
    as_of: Date,
    dir: PathBuf,
    /// All trading days present on disk with date <= as_of, ascending.
    days: Vec<Date>,
    cache: Mutex<BTreeMap<Date, &'static BTreeMap<String, DayRow>>>,
}

impl ParquetMarketView {
    /// Open a view anchored at `as_of`. Days after `as_of` may exist on disk
    /// (in live operation tomorrow's file will appear eventually); they are
    /// excluded from `days` and unreachable through the API.
    pub fn open(data_dir: impl Into<PathBuf>, as_of: Date) -> Result<Self, ViewError> {
        let dir = data_dir.into().join("universe");
        let mut days = Vec::new();
        for entry in std::fs::read_dir(&dir).map_err(|e| ViewError::Io(e.to_string()))? {
            let entry = entry.map_err(|e| ViewError::Io(e.to_string()))?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(stem) = name.strip_suffix(".parquet")
                && let Ok(d) = stem.parse::<Date>()
                && d <= as_of
            {
                days.push(d);
            }
        }
        if days.is_empty() {
            return Err(ViewError::NoData(as_of));
        }
        days.sort_unstable();
        Ok(Self { as_of, dir, days, cache: Mutex::new(BTreeMap::new()) })
    }

    fn load_day(&self, date: Date) -> Result<&'static BTreeMap<String, DayRow>, ViewError> {
        if let Some(snap) = self.cache.lock().unwrap().get(&date) {
            return Ok(snap);
        }
        let path = self.dir.join(format!("{date}.parquet"));
        let file = File::open(&path).map_err(|_| ViewError::NoData(date))?;
        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| ViewError::Io(e.to_string()))?
            .build()
            .map_err(|e| ViewError::Io(e.to_string()))?;
        let mut snap = BTreeMap::new();
        for batch in reader {
            let batch = batch.map_err(|e| ViewError::Io(e.to_string()))?;
            read_batch(&batch, &mut snap)?;
        }
        // Snapshots are immutable once written; leak to get a stable
        // reference for the view's lifetime (a view is per-run, bounded).
        let leaked: &'static BTreeMap<String, DayRow> = Box::leak(Box::new(snap));
        self.cache.lock().unwrap().insert(date, leaked);
        Ok(leaked)
    }
}

fn col<'a, T: 'static>(batch: &'a RecordBatch, name: &str) -> Result<&'a T, ViewError> {
    batch
        .column_by_name(name)
        .and_then(|c| c.as_any().downcast_ref::<T>())
        .ok_or_else(|| ViewError::Io(format!("column {name}: missing or wrong type")))
}

fn read_batch(batch: &RecordBatch, out: &mut BTreeMap<String, DayRow>) -> Result<(), ViewError> {
    let symbol: &StringArray = col(batch, "symbol")?;
    let name: &StringArray = col(batch, "name")?;
    let market: &StringArray = col(batch, "market")?;
    let open: &Int64Array = col(batch, "open")?;
    let high: &Int64Array = col(batch, "high")?;
    let low: &Int64Array = col(batch, "low")?;
    let close: &Int64Array = col(batch, "close")?;
    let change: &Float64Array = col(batch, "change_ratio")?;
    let volume: &Int64Array = col(batch, "volume")?;
    let amount: &Int64Array = col(batch, "amount")?;
    let mcap: &Int64Array = col(batch, "market_cap")?;
    let shares: &Int64Array = col(batch, "shares")?;
    let rank: &Int32Array = col(batch, "rank")?;
    for i in 0..batch.num_rows() {
        let row = DayRow {
            symbol: symbol.value(i).to_string(),
            name: name.value(i).to_string(),
            market: market.value(i).to_string(),
            open: open.value(i),
            high: high.value(i),
            low: low.value(i),
            close: close.value(i),
            change_ratio: if change.is_null(i) { 0.0 } else { change.value(i) },
            volume: volume.value(i),
            amount: amount.value(i),
            market_cap: mcap.value(i),
            shares: shares.value(i),
            rank: rank.value(i),
        };
        out.insert(row.symbol.clone(), row);
    }
    Ok(())
}

impl MarketView for ParquetMarketView {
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
        self.load_day(date)
    }

    fn bars(&self, symbol: &str, lookback: usize) -> Vec<Bar> {
        self.trading_days(lookback)
            .into_iter()
            .filter_map(|d| {
                self.load_day(d).ok().and_then(|snap| snap.get(symbol)).map(|r| Bar {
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
        match self.snapshot(*self.days.last().expect("non-empty by construction")) {
            Ok(snap) => snap.keys().cloned().collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float64Array, Int32Array, Int64Array, StringArray};
    use arrow::datatypes::{DataType, Field, Schema};
    use parquet::arrow::ArrowWriter;
    use std::sync::Arc;

    fn write_day(dir: &std::path::Path, date: Date, rows: &[(&str, i64)]) {
        let schema = Arc::new(Schema::new(vec![
            Field::new("symbol", DataType::Utf8, false),
            Field::new("name", DataType::Utf8, false),
            Field::new("market", DataType::Utf8, false),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("change_ratio", DataType::Float64, true),
            Field::new("volume", DataType::Int64, false),
            Field::new("amount", DataType::Int64, false),
            Field::new("market_cap", DataType::Int64, false),
            Field::new("shares", DataType::Int64, false),
            Field::new("rank", DataType::Int32, false),
            Field::new("date", DataType::Int32, false),
        ]));
        let n = rows.len();
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(rows.iter().map(|r| r.0).collect::<Vec<_>>())),
                Arc::new(StringArray::from(rows.iter().map(|r| r.0).collect::<Vec<_>>())),
                Arc::new(StringArray::from(vec!["KOSPI"; n])),
                Arc::new(Int64Array::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(Int64Array::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(Int64Array::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(Int64Array::from(rows.iter().map(|r| r.1).collect::<Vec<_>>())),
                Arc::new(Float64Array::from(vec![0.0; n])),
                Arc::new(Int64Array::from(vec![100; n])),
                Arc::new(Int64Array::from(vec![1_000_000; n])),
                Arc::new(Int64Array::from(vec![1_000_000_000; n])),
                Arc::new(Int64Array::from(vec![1_000; n])),
                Arc::new(Int32Array::from(vec![1; n])),
                Arc::new(Int32Array::from(vec![date; n])),
            ],
        )
        .unwrap();
        let file = File::create(dir.join(format!("{date}.parquet"))).unwrap();
        let mut w = ArrowWriter::try_new(file, schema, None).unwrap();
        w.write(&batch).unwrap();
        w.close().unwrap();
    }

    #[test]
    fn trap_files_after_as_of_are_invisible() {
        let tmp = tempfile::tempdir().unwrap();
        let uni = tmp.path().join("universe");
        std::fs::create_dir(&uni).unwrap();
        write_day(&uni, 20260101, &[("000001", 100)]);
        write_day(&uni, 20260102, &[("000001", 110)]);
        write_day(&uni, 20260103, &[("000001", 999)]); // the future

        let v = ParquetMarketView::open(tmp.path(), 20260102).unwrap();
        assert_eq!(v.trading_days(10), vec![20260101, 20260102]);
        assert!(matches!(
            v.snapshot(20260103),
            Err(ViewError::FutureAccess { .. })
        ));
        let bars = v.bars("000001", 10);
        assert_eq!(bars.len(), 2);
        assert!(bars.iter().all(|b| b.date <= 20260102 && b.close != 999));
    }

    #[test]
    fn survivorship_membership_is_per_date() {
        let tmp = tempfile::tempdir().unwrap();
        let uni = tmp.path().join("universe");
        std::fs::create_dir(&uni).unwrap();
        // DELIST trades on day 1, gone on day 2 (delisted)
        write_day(&uni, 20260101, &[("AAAAAA", 100), ("DELIST", 50)]);
        write_day(&uni, 20260102, &[("AAAAAA", 110)]);

        let v = ParquetMarketView::open(tmp.path(), 20260102).unwrap();
        assert_eq!(v.universe(), vec!["AAAAAA"]); // as-of universe excludes it
        assert!(v.snapshot(20260101).unwrap().contains_key("DELIST")); // history keeps it
        let bars = v.bars("DELIST", 10);
        assert_eq!(bars.len(), 1); // non-contiguous by design
    }
}
