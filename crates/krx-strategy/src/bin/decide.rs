//! Single-day decision for the live loop (strategy-spec §7).
//!
//! Same brain as the backtester — `decide()` on a view anchored at --date.
//! Prints the Decision as JSON to stdout; the Python live loop
//! (trading-bot/packages/live/run_daily.py) consumes it.
//!
//! Usage:
//!   decide --date 20260609 --data-dir ~/hades/data \
//!          --sector-map .../corpus/sector_map.json [--portfolio paper.json]

use std::path::PathBuf;

use krx_strategy::{decide, Aux, Portfolio, StrategyConfig};
use krx_view::{calendar::CalendarView, series::ClampedSeries, ParquetMarketView};

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let date: i32 = arg("--date").expect("--date YYYYMMDD required").parse().unwrap();
    let data_dir = PathBuf::from(
        arg("--data-dir").unwrap_or_else(|| format!("{}/hades/data", std::env::var("HOME").unwrap())),
    );
    let sector_map_path = PathBuf::from(arg("--sector-map").expect("--sector-map required"));

    let view = ParquetMarketView::open(&data_dir, date).expect("open view");
    let sector_map = krx_signals::SectorMap::from_json_file(&sector_map_path).expect("sector map");

    let ewy_path = data_dir.join("overseas").join("EWY.parquet");
    let ewy = ewy_path.exists().then(|| ClampedSeries::open(&ewy_path, date).ok()).flatten();
    let cal = CalendarView::open(&data_dir, date).ok();

    let portfolio: Portfolio = match arg("--portfolio") {
        Some(p) => {
            let raw = std::fs::read_to_string(&p).expect("read portfolio");
            // The paper tracker stores extra fields (applied log); deserialize leniently.
            serde_json::from_str(&raw).unwrap_or_else(|e| {
                eprintln!("portfolio parse failed ({e}); starting empty");
                Portfolio::default()
            })
        }
        None => Portfolio::default(),
    };

    let aux = Aux {
        sector_map: &sector_map,
        ewy_series: ewy.as_ref(),
        calendar: cal.as_ref(),
    };
    let decision = decide(&view, &portfolio, &StrategyConfig::default(), &aux);
    println!("{}", serde_json::to_string_pretty(&decision).unwrap());
}
