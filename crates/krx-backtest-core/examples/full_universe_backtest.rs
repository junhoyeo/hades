//! Full Universe Backtest - Comprehensive KOSPI/KOSDAQ Testing
//!
//! Tests strategies on the FULL universe (~2,789 stocks) with various filter combinations.
//!
//! Run: `cargo run --example full_universe_backtest --release`
//!
//! ## Filter Presets
//! | Filter         | Conservative | Moderate  | Aggressive |
//! |----------------|-------------|-----------|------------|
//! | Min Avg Volume | 500K        | 100K      | 50K        |
//! | Min Avg Value  | 50억원      | 10억원    | 5억원      |
//! | Min Price      | 10,000원    | 5,000원   | 1,000원    |
//! | Min Activity   | 90%         | 80%       | 70%        |
//!
//! ## Test Matrix: 36 combinations
//! - 3 Filter Presets (Conservative, Moderate, Aggressive)
//! - 2 Rotation Periods (Weekly ~17, Monthly 4)
//! - 3 Selection Methods (Momentum, VolumeBreakout, Random)
//! - 2 Entry Methods (Day1, GapDown)

#![allow(clippy::ptr_arg)]

use krx_backtest_core::strategy::{
    BASKET_SIZE, BacktestConfig, BacktestResult, EntryMethod, FilterPreset, INITIAL_CAPITAL,
    MarketFilter, RotationPeriod, SelectionMethod, TradeLog, run_backtest, run_detailed_backtest,
};
use krx_data::{DataProvider, OHLCV, ParquetDataProvider, Symbol};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
struct SymbolMeta {
    name: String,
}

#[derive(Debug, Deserialize)]
struct SyncMetadata {
    symbols: HashMap<String, SymbolMeta>,
}

fn load_stock_names(data_dir: &PathBuf) -> HashMap<String, String> {
    let metadata_path = data_dir.join("_sync_metadata.json");
    if let Ok(content) = fs::read_to_string(&metadata_path)
        && let Ok(metadata) = serde_json::from_str::<SyncMetadata>(&content)
    {
        return metadata
            .symbols
            .into_iter()
            .map(|(k, v)| (k, v.name))
            .collect();
    }
    HashMap::new()
}

fn get_data_dir() -> PathBuf {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = crate_root.join("../../data/ohlcv");
    if data_dir.exists() {
        data_dir
    } else {
        PathBuf::from("./data/ohlcv")
    }
}

fn format_krw(price: i64) -> String {
    let s = price.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

fn format_date(yyyymmdd: i32) -> String {
    let month = (yyyymmdd / 100) % 100;
    let day = yyyymmdd % 100;
    format!("{:02}/{:02}", month, day)
}

fn format_stock_name(symbol: &str, stock_names: &HashMap<String, String>) -> String {
    match stock_names.get(symbol) {
        Some(name) => format!("{} ({})", name, symbol),
        None => symbol.to_string(),
    }
}

fn print_detailed_markdown(
    trade_logs: &[TradeLog],
    strategy_name: &str,
    stock_names: &HashMap<String, String>,
) {
    println!(
        "\n# {} - 상세 거래 내역 ({}종목 동일비중)",
        strategy_name, BASKET_SIZE
    );
    println!();
    println!(
        "| 기간 | 종목 | 시그널(%) | 매수일 | 매수가 | 매도일 | 매도가 | 수량 | 수익률(%) | 배분자산 |"
    );
    println!(
        "|:----:|:-----|----------:|:------:|-------:|:------:|-------:|-----:|----------:|---------:|"
    );

    for log in trade_logs {
        println!(
            "| {} | {} | {:>+.1}% | {} | {:>10} | {} | {:>10} | {:>6} | {:>+.2}% | {:>12} |",
            log.period_label,
            format_stock_name(&log.symbol, stock_names),
            log.momentum_or_volume_signal,
            format_date(log.entry_date),
            format_krw(log.entry_price),
            format_date(log.exit_date),
            format_krw(log.exit_price),
            log.shares,
            log.return_pct,
            format_krw(log.portfolio_before),
        );
    }

    println!();

    if !trade_logs.is_empty() {
        let initial_capital = INITIAL_CAPITAL;
        let final_value: i64 = trade_logs
            .iter()
            .filter(|t| t.period_label == trade_logs.last().unwrap().period_label)
            .map(|t| t.portfolio_after)
            .sum();

        let total_return = (final_value as f64 / initial_capital as f64 - 1.0) * 100.0;

        println!("## 요약");
        println!();
        println!(
            "- **시작 자산**: {} ({}종목 × {} 동일배분)",
            format_krw(initial_capital),
            BASKET_SIZE,
            format_krw(initial_capital / BASKET_SIZE as i64)
        );
        println!("- **최종 자산**: {}", format_krw(final_value));
        println!("- **총 수익률**: {:>+.2}%", total_return);
        println!("- **총 거래 횟수**: {}회", trade_logs.len());

        let wins = trade_logs.iter().filter(|t| t.return_pct > 0.0).count();
        let losses = trade_logs.iter().filter(|t| t.return_pct < 0.0).count();
        let win_rate = wins as f64 / trade_logs.len() as f64 * 100.0;
        println!(
            "- **승률**: {:.1}% ({}/{})",
            win_rate,
            wins,
            trade_logs.len()
        );

        let avg_win = trade_logs
            .iter()
            .filter(|t| t.return_pct > 0.0)
            .map(|t| t.return_pct)
            .sum::<f64>()
            / wins.max(1) as f64;
        let avg_loss = trade_logs
            .iter()
            .filter(|t| t.return_pct < 0.0)
            .map(|t| t.return_pct.abs())
            .sum::<f64>()
            / losses.max(1) as f64;

        println!("- **평균 수익 (승)**: {:>+.2}%", avg_win);
        println!("- **평균 손실 (패)**: {:>-.2}%", avg_loss);

        let best = trade_logs
            .iter()
            .max_by(|a, b| a.return_pct.partial_cmp(&b.return_pct).unwrap())
            .unwrap();
        let worst = trade_logs
            .iter()
            .min_by(|a, b| a.return_pct.partial_cmp(&b.return_pct).unwrap())
            .unwrap();
        println!(
            "- **최고 수익**: {} ({}) {:>+.2}%",
            format_stock_name(&best.symbol, stock_names),
            best.period_label,
            best.return_pct
        );
        println!(
            "- **최대 손실**: {} ({}) {:>+.2}%",
            format_stock_name(&worst.symbol, stock_names),
            worst.period_label,
            worst.return_pct
        );

        let unique_periods: std::collections::HashSet<&String> =
            trade_logs.iter().map(|t| &t.period_label).collect();
        println!("- **거래 기간 수**: {}개", unique_periods.len());
        println!(
            "- **기간당 평균 종목수**: {:.1}개",
            trade_logs.len() as f64 / unique_periods.len() as f64
        );
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let market_filter = if args.len() > 1 {
        match args[1].to_uppercase().as_str() {
            "KOSPI" => MarketFilter::KospiOnly,
            "KOSDAQ" => MarketFilter::KosdaqOnly,
            _ => MarketFilter::All,
        }
    } else {
        MarketFilter::All
    };

    let rotation_filter: Option<RotationPeriod> = if args.len() > 2 {
        match args[2].to_uppercase().as_str() {
            "WEEKLY" => Some(RotationPeriod::Weekly),
            "MONTHLY" => Some(RotationPeriod::Monthly),
            _ => None,
        }
    } else {
        None
    };

    let data_dir = get_data_dir();
    println!("Data directory: {}", data_dir.display());
    println!("Market filter: {}", market_filter.name());

    let stock_names = load_stock_names(&data_dir);
    println!("Loaded {} stock names from metadata", stock_names.len());

    let provider = ParquetDataProvider::new(&data_dir);

    println!("\nScanning for available symbols...");
    let all_symbols = provider.list_symbols().await?;
    println!("Found {} total symbols in data/ohlcv/", all_symbols.len());

    let universe: Vec<String> = all_symbols
        .iter()
        .map(|s| s.as_str().to_string())
        .filter(|s| market_filter.matches(s))
        .collect();
    let universe_size = universe.len();
    println!(
        "After {} filter: {} symbols",
        market_filter.name(),
        universe_size
    );

    println!(
        "\nLoading OHLCV data for {} symbols (this may take a moment)...",
        universe_size
    );
    let mut provider = ParquetDataProvider::new(&data_dir);
    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();
    let mut loaded_count = 0;
    let mut failed_count = 0;

    for symbol_str in &universe {
        let symbol = Symbol::new(symbol_str);
        if provider.load_symbol(&symbol).await.is_ok() {
            if let Ok(bars) = provider.get_ohlcv(&symbol, 20250701, 20251231).await
                && !bars.is_empty()
            {
                all_data.insert(symbol_str.clone(), bars);
                loaded_count += 1;
            }
        } else {
            failed_count += 1;
        }

        if (loaded_count + failed_count) % 500 == 0 {
            println!(
                "  Progress: {}/{} symbols processed...",
                loaded_count + failed_count,
                universe_size
            );
        }
    }

    println!(
        "\nLoaded {} symbols with valid data ({} failed/empty)",
        loaded_count, failed_count
    );

    let loaded_universe: Vec<String> = all_data.keys().cloned().collect();

    println!("\n{}", "=".repeat(100));
    println!(
        "  FULL UNIVERSE BACKTEST - {} {} STOCKS",
        loaded_universe.len(),
        market_filter.name()
    );
    println!("{}", "=".repeat(100));
    println!();
    println!(
        "  Test Matrix: {} filters × {} rotations × {} selections × {} entries = {} combinations",
        FilterPreset::all().len(),
        RotationPeriod::all().len(),
        SelectionMethod::all().len(),
        EntryMethod::all().len(),
        FilterPreset::all().len()
            * RotationPeriod::all().len()
            * SelectionMethod::all().len()
            * EntryMethod::all().len()
    );
    println!();

    println!("  Running all strategy combinations...\n");
    let mut all_results: Vec<BacktestResult> = Vec::new();

    for filter_preset in FilterPreset::all() {
        for rotation in RotationPeriod::all() {
            for selection in SelectionMethod::all() {
                for entry in EntryMethod::all() {
                    let config = BacktestConfig::new(
                        filter_preset,
                        rotation,
                        selection.clone(),
                        entry,
                        market_filter,
                    );
                    let result = run_backtest(&config, &loaded_universe, &all_data);
                    all_results.push(result);
                }
            }
        }
    }

    println!("\n{}", "=".repeat(100));
    println!("  FILTER COMPARISON");
    println!("{}", "-".repeat(100));
    println!(
        "  {:^15} | {:^8} | {:^12} | {:^12} | {:^14} | {:^14}",
        "Filter Preset", "Stocks", "Weekly Best", "Monthly Best", "Weekly Random", "Monthly Random"
    );
    println!("{}", "-".repeat(100));

    for preset in FilterPreset::all() {
        let preset_results: Vec<&BacktestResult> = all_results
            .iter()
            .filter(|r| r.filter_preset == preset)
            .collect();

        let weekly_best = preset_results
            .iter()
            .filter(|r| {
                r.rotation == RotationPeriod::Weekly && r.selection != SelectionMethod::Random
            })
            .max_by(|a, b| a.total_return.partial_cmp(&b.total_return).unwrap())
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let monthly_best = preset_results
            .iter()
            .filter(|r| {
                r.rotation == RotationPeriod::Monthly && r.selection != SelectionMethod::Random
            })
            .max_by(|a, b| a.total_return.partial_cmp(&b.total_return).unwrap())
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let weekly_random = preset_results
            .iter()
            .find(|r| {
                r.rotation == RotationPeriod::Weekly
                    && r.selection == SelectionMethod::Random
                    && r.entry == EntryMethod::Day1
            })
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let monthly_random = preset_results
            .iter()
            .find(|r| {
                r.rotation == RotationPeriod::Monthly
                    && r.selection == SelectionMethod::Random
                    && r.entry == EntryMethod::Day1
            })
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let avg_stocks = preset_results
            .first()
            .map(|r| r.avg_stocks_passed)
            .unwrap_or(0.0);

        println!(
            "  {:^15} | {:^8.0} | {:>+11.2}% | {:>+11.2}% | {:>+13.2}% | {:>+13.2}%",
            preset.name(),
            avg_stocks,
            weekly_best,
            monthly_best,
            weekly_random,
            monthly_random
        );
    }
    println!("{}", "-".repeat(100));

    println!("\n{}", "=".repeat(100));
    println!("  BEST STRATEGIES BY CONFIGURATION");
    println!("{}", "-".repeat(100));
    println!(
        "  | {:^12} | {:^8} | {:^12} | {:^8} | {:^10} | {:^13} |",
        "Filter", "Rotation", "Selection", "Entry", "Return", "Stocks Passed"
    );
    println!("{}", "-".repeat(100));

    let mut sorted_results = all_results.clone();
    sorted_results.sort_by(|a, b| b.total_return.partial_cmp(&a.total_return).unwrap());

    for result in sorted_results.iter().take(15) {
        println!(
            "  | {:^12} | {:^8} | {:^12} | {:^8} | {:>+9.2}% | {:>13.0} |",
            result.filter_preset.name(),
            result.rotation.name(),
            result.selection.name(),
            result.entry.name(),
            result.total_return,
            result.avg_stocks_passed
        );
    }
    println!("{}", "-".repeat(100));

    println!("\n{}", "=".repeat(100));
    println!("  SUMMARY STATISTICS");
    println!("{}", "=".repeat(100));

    let best_overall = sorted_results.first().unwrap();
    let worst_overall = sorted_results.last().unwrap();

    let random_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::Random)
        .collect();
    let avg_random =
        random_results.iter().map(|r| r.total_return).sum::<f64>() / random_results.len() as f64;

    let momentum_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::Momentum)
        .collect();
    let avg_momentum = momentum_results.iter().map(|r| r.total_return).sum::<f64>()
        / momentum_results.len() as f64;

    let volume_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::VolumeBreakout)
        .collect();
    let avg_volume =
        volume_results.iter().map(|r| r.total_return).sum::<f64>() / volume_results.len() as f64;

    println!();
    println!("  BEST STRATEGY:");
    println!(
        "    {} {} {} {} → {:>+.2}%",
        best_overall.filter_preset.name(),
        best_overall.rotation.name(),
        best_overall.selection.name(),
        best_overall.entry.name(),
        best_overall.total_return
    );
    println!();
    println!("  WORST STRATEGY:");
    println!(
        "    {} {} {} {} → {:>+.2}%",
        worst_overall.filter_preset.name(),
        worst_overall.rotation.name(),
        worst_overall.selection.name(),
        worst_overall.entry.name(),
        worst_overall.total_return
    );
    println!();
    println!("  AVERAGE RETURNS BY SELECTION METHOD:");
    println!("    Momentum:       {:>+.2}%", avg_momentum);
    println!("    VolumeBreakout: {:>+.2}%", avg_volume);
    println!("    Random:         {:>+.2}%", avg_random);
    println!();

    let beats_random = all_results
        .iter()
        .filter(|r| r.selection != SelectionMethod::Random && r.total_return > avg_random)
        .count();
    let non_random_count = all_results
        .iter()
        .filter(|r| r.selection != SelectionMethod::Random)
        .count();

    println!(
        "  Strategies beating random average: {}/{}",
        beats_random, non_random_count
    );

    let weekly_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.rotation == RotationPeriod::Weekly)
        .collect();
    let monthly_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.rotation == RotationPeriod::Monthly)
        .collect();

    let avg_weekly =
        weekly_results.iter().map(|r| r.total_return).sum::<f64>() / weekly_results.len() as f64;
    let avg_monthly =
        monthly_results.iter().map(|r| r.total_return).sum::<f64>() / monthly_results.len() as f64;

    println!();
    println!("  WEEKLY vs MONTHLY ROTATION:");
    println!("    Weekly average:  {:>+.2}%", avg_weekly);
    println!("    Monthly average: {:>+.2}%", avg_monthly);

    let day1_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.entry == EntryMethod::Day1)
        .collect();
    let gapdown_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.entry == EntryMethod::GapDown)
        .collect();

    let avg_day1 =
        day1_results.iter().map(|r| r.total_return).sum::<f64>() / day1_results.len() as f64;
    let avg_gapdown =
        gapdown_results.iter().map(|r| r.total_return).sum::<f64>() / gapdown_results.len() as f64;

    println!();
    println!("  DAY1 vs GAPDOWN ENTRY:");
    println!("    Day1 average:    {:>+.2}%", avg_day1);
    println!("    GapDown average: {:>+.2}%", avg_gapdown);

    println!("\n{}", "=".repeat(100));
    println!("  KEY INSIGHTS");
    println!("{}", "=".repeat(100));
    println!();

    let conservative_avg = all_results
        .iter()
        .filter(|r| r.filter_preset == FilterPreset::Conservative)
        .map(|r| r.total_return)
        .sum::<f64>()
        / all_results
            .iter()
            .filter(|r| r.filter_preset == FilterPreset::Conservative)
            .count() as f64;

    let moderate_avg = all_results
        .iter()
        .filter(|r| r.filter_preset == FilterPreset::Moderate)
        .map(|r| r.total_return)
        .sum::<f64>()
        / all_results
            .iter()
            .filter(|r| r.filter_preset == FilterPreset::Moderate)
            .count() as f64;

    let aggressive_avg = all_results
        .iter()
        .filter(|r| r.filter_preset == FilterPreset::Aggressive)
        .map(|r| r.total_return)
        .sum::<f64>()
        / all_results
            .iter()
            .filter(|r| r.filter_preset == FilterPreset::Aggressive)
            .count() as f64;

    println!("  FILTER PRESET PERFORMANCE:");
    println!(
        "    Conservative (high liquidity): {:>+.2}%",
        conservative_avg
    );
    println!("    Moderate (balanced):           {:>+.2}%", moderate_avg);
    println!(
        "    Aggressive (max universe):     {:>+.2}%",
        aggressive_avg
    );
    println!();

    if avg_momentum > avg_random {
        println!(
            "  ✓ Momentum selection adds {:>+.2}% alpha over random",
            avg_momentum - avg_random
        );
    } else {
        println!(
            "  ✗ Momentum selection underperforms random by {:.2}%",
            avg_random - avg_momentum
        );
    }

    if avg_volume > avg_random {
        println!(
            "  ✓ Volume breakout adds {:>+.2}% alpha over random",
            avg_volume - avg_random
        );
    } else {
        println!(
            "  ✗ Volume breakout underperforms random by {:.2}%",
            avg_random - avg_volume
        );
    }

    println!();
    println!("  UNIVERSE SIZE EFFECT:");
    let conservative_stocks = all_results
        .iter()
        .find(|r| r.filter_preset == FilterPreset::Conservative)
        .map(|r| r.avg_stocks_passed)
        .unwrap_or(0.0);
    let aggressive_stocks = all_results
        .iter()
        .find(|r| r.filter_preset == FilterPreset::Aggressive)
        .map(|r| r.avg_stocks_passed)
        .unwrap_or(0.0);

    println!(
        "    Conservative filter: ~{:.0} stocks/period",
        conservative_stocks
    );
    println!(
        "    Aggressive filter:   ~{:.0} stocks/period",
        aggressive_stocks
    );

    println!("\n{}", "=".repeat(100));

    println!("\n\n");
    println!("{}", "=".repeat(100));
    println!("  DETAILED TRADE LOG FOR BEST STRATEGY");
    println!("{}", "=".repeat(100));

    let filtered_results: Vec<&BacktestResult> = if let Some(rot) = rotation_filter {
        sorted_results
            .iter()
            .filter(|r| r.rotation == rot)
            .collect()
    } else {
        sorted_results.iter().collect()
    };

    if let Some(best) = filtered_results.first() {
        let config = BacktestConfig::new(
            best.filter_preset,
            best.rotation,
            best.selection.clone(),
            best.entry,
            market_filter,
        );
        let (_, trade_logs) = run_detailed_backtest(&config, &loaded_universe, &all_data);

        let strategy_name = format!(
            "{} {} {} {}",
            best.filter_preset.name(),
            best.rotation.name(),
            best.selection.name(),
            best.entry.name()
        );

        print_detailed_markdown(&trade_logs, &strategy_name, &stock_names);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use krx_backtest_core::strategy::{
        StockFilter, calculate_costs, calculate_momentum, calculate_volume_breakout,
        generate_monthly_periods, generate_weekly_periods, get_entry_day,
    };

    #[test]
    fn test_filter_presets() {
        let conservative = StockFilter::conservative();
        let moderate = StockFilter::moderate();
        let aggressive = StockFilter::aggressive();

        assert!(conservative.min_avg_volume > moderate.min_avg_volume);
        assert!(moderate.min_avg_volume > aggressive.min_avg_volume);

        assert!(conservative.min_avg_value > moderate.min_avg_value);
        assert!(moderate.min_avg_value > aggressive.min_avg_value);

        assert!(conservative.min_price > moderate.min_price);
        assert!(moderate.min_price > aggressive.min_price);

        assert!(conservative.min_activity_ratio > moderate.min_activity_ratio);
        assert!(moderate.min_activity_ratio > aggressive.min_activity_ratio);
    }

    #[test]
    fn test_generate_weekly_periods() {
        let periods = generate_weekly_periods();
        assert!(!periods.is_empty());
        assert!(periods.len() >= 15 && periods.len() <= 20);
    }

    #[test]
    fn test_generate_monthly_periods() {
        let periods = generate_monthly_periods();
        assert_eq!(periods.len(), 4);
        assert_eq!(periods[0].label, "Sep");
        assert_eq!(periods[1].label, "Oct");
        assert_eq!(periods[2].label, "Nov");
        assert_eq!(periods[3].label, "Dec");
    }

    #[test]
    fn test_calculate_momentum() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 100, 115, 98, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 1000),
        ];

        let mom = calculate_momentum(&bars, 3).unwrap();
        assert!((mom - 0.15).abs() < 0.01);
    }

    #[test]
    fn test_calculate_volume_breakout() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 105, 1000),
            OHLCV::new(20250102, 105, 115, 100, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 3000),
        ];

        let ratio = calculate_volume_breakout(&bars, 3).unwrap();
        assert!(ratio > 1.5 && ratio < 2.0);
    }

    #[test]
    fn test_entry_methods() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 99, 105, 94, 98, 1000),
            OHLCV::new(20250103, 95, 100, 90, 96, 1000),
            OHLCV::new(20250104, 96, 102, 94, 100, 1000),
        ];

        assert_eq!(get_entry_day(EntryMethod::Day1, &bars), 0);
        assert_eq!(get_entry_day(EntryMethod::GapDown, &bars), 2);
    }

    #[test]
    fn test_costs_calculation() {
        let notional = 10_000_000;

        let buy_cost = calculate_costs(notional, false);
        assert_eq!(buy_cost, 5_000);

        let sell_cost = calculate_costs(notional, true);
        assert_eq!(sell_cost, 20_000);
    }
}
