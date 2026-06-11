//! P11 — Korea ETF volume spike (단기 매도 시그널).
//!
//! Provenance: "미국 상장 한국 ETF의 거래량 폭증 = 단기 매도 시그널,
//! 마지막 호구 입장 신호... 레버리지 축소 시점"
//! (EWY 2/26→3/3, DRAM 5/11→5/15).
//!
//! When the Korea-focused ETF (e.g. EWY, DRAM) sees volume ≥ `mult` × the
//! 20-day average, it is a D+2~5 weakness warning: cut leverage.
//!
//! Input: a `ClampedSeries` (see `krx_view::series`) anchored at the same
//! `as_of` as the domestic `MarketView`, already loaded by the caller.

use krx_view::series::ClampedSeries;

/// Configuration for P11.
#[derive(Clone, Debug)]
pub struct P11Config {
    /// Volume spike multiplier (default 2.0×).
    pub mult: f64,
    /// Prior bars to average (default 20).
    pub avg_days: usize,
}

impl Default for P11Config {
    fn default() -> Self {
        Self { mult: 2.0, avg_days: 20 }
    }
}

/// A detected ETF volume spike.
#[derive(Clone, Debug, PartialEq)]
pub struct EtfSpike {
    /// Date of the spike (last bar in the series).
    pub date: i32,
    pub volume: i64,
    pub avg_volume: f64,
    pub ratio: f64,
}

/// Check whether the last bar of `series` constitutes a volume spike.
///
/// Returns `None` when:
/// - fewer than `avg_days + 1` bars are available (short history), or
/// - today's volume < `mult` × mean(prior `avg_days` bars).
pub fn etf_volume_spike(series: &ClampedSeries, cfg: &P11Config) -> Option<EtfSpike> {
    let bars = series.bars();
    // Need today + avg_days prior bars.
    if bars.len() < cfg.avg_days + 1 {
        return None;
    }

    let today = bars.last()?;
    let prior = &bars[bars.len() - 1 - cfg.avg_days..bars.len() - 1];
    debug_assert_eq!(prior.len(), cfg.avg_days);

    let avg_volume = prior.iter().map(|b| b.volume).sum::<i64>() as f64 / prior.len() as f64;
    if avg_volume <= 0.0 {
        return None;
    }

    let ratio = today.volume as f64 / avg_volume;
    if ratio < cfg.mult {
        return None;
    }

    Some(EtfSpike { date: today.date, volume: today.volume, avg_volume, ratio })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Write a minimal parquet and open it as ClampedSeries.  Reuse the
    /// parquet writer from the series module's tests.
    fn make_series(volumes: &[i64], as_of: i32) -> ClampedSeries {
        use arrow::array::{Float64Array, Int32Array, Int64Array};
        use arrow::datatypes::{DataType, Field, Schema};
        use parquet::arrow::ArrowWriter;
        use std::fs::File;
        use std::sync::Arc;

        let tmp = tempfile::NamedTempFile::new().unwrap();
        let n = volumes.len();
        let dates: Vec<i32> = (0..n as i32).map(|i| 20260101 + i).collect();

        let schema = Arc::new(Schema::new(vec![
            Field::new("date", DataType::Int32, false),
            Field::new("open", DataType::Float64, false),
            Field::new("high", DataType::Float64, false),
            Field::new("low", DataType::Float64, false),
            Field::new("close", DataType::Float64, false),
            Field::new("volume", DataType::Int64, false),
        ]));
        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int32Array::from(dates.clone())),
                Arc::new(Float64Array::from(vec![50.0f64; n])),
                Arc::new(Float64Array::from(vec![51.0f64; n])),
                Arc::new(Float64Array::from(vec![49.0f64; n])),
                Arc::new(Float64Array::from(vec![50.5f64; n])),
                Arc::new(Int64Array::from(volumes.to_vec())),
            ],
        )
        .unwrap();

        let path = tmp.path().to_path_buf();
        {
            let file = File::create(&path).unwrap();
            let mut w = ArrowWriter::try_new(file, schema, None).unwrap();
            w.write(&batch).unwrap();
            w.close().unwrap();
        }

        ClampedSeries::open(&path, as_of).unwrap()
    }

    #[test]
    fn spike_2_5x_fires() {
        // 20 prior bars at volume 1_000_000; today = 2_500_000 → ratio 2.5 >= 2.0
        let mut vols = vec![1_000_000i64; 20];
        vols.push(2_500_000);
        let as_of = 20260101 + vols.len() as i32 - 1;
        let series = make_series(&vols, as_of);
        let hit = etf_volume_spike(&series, &P11Config::default());
        assert!(hit.is_some(), "2.5× spike should fire");
        let hit = hit.unwrap();
        assert!((hit.ratio - 2.5).abs() < 0.01, "ratio={}", hit.ratio);
    }

    #[test]
    fn spike_1_5x_does_not_fire() {
        // ratio = 1.5 < 2.0
        let mut vols = vec![1_000_000i64; 20];
        vols.push(1_500_000);
        let as_of = 20260101 + vols.len() as i32 - 1;
        let series = make_series(&vols, as_of);
        let hit = etf_volume_spike(&series, &P11Config::default());
        assert!(hit.is_none(), "1.5× should not fire");
    }

    #[test]
    fn short_history_does_not_fire() {
        // Only 10 bars (< avg_days=20 + 1 = 21 required).
        let vols = vec![5_000_000i64; 10];
        let as_of = 20260101 + vols.len() as i32 - 1;
        let series = make_series(&vols, as_of);
        let hit = etf_volume_spike(&series, &P11Config::default());
        assert!(hit.is_none(), "short history should not fire");
    }
}
