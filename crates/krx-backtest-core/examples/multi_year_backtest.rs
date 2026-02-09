//! Multi-Year Backtest Example (2022-2024)
//!
//! Run: `cargo run --example multi_year_backtest --release`
//!
//! Compares Momentum vs Mean Reversion strategies across market regimes:
//! - 2022: Bear market
//! - 2023: Recovery
//! - 2024: Bull market

use std::collections::HashMap;
use std::path::PathBuf;

use krx_data::{DataProvider, OHLCV, ParquetDataProvider, Symbol};

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;
const BASKET_SIZE: usize = 10;
const MOMENTUM_LOOKBACK_DAYS: usize = 20;
const MEAN_REVERSION_LOOKBACK_DAYS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionMethod {
    Momentum,
    MeanReversion,
}

impl SelectionMethod {
    fn name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "Momentum",
            SelectionMethod::MeanReversion => "Mean Reversion",
        }
    }

    fn korean_name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "모멘텀",
            SelectionMethod::MeanReversion => "평균회귀",
        }
    }
}

#[derive(Debug, Clone)]
struct Period {
    year: i32,
    month: u32,
    start_date: i32,
    end_date: i32,
}

#[derive(Debug, Clone)]
struct BacktestResult {
    strategy: SelectionMethod,
    total_return: f64,
    final_value: i64,
    sharpe_ratio: f64,
    max_drawdown: f64,
    num_trades: usize,
    monthly_returns: Vec<f64>,
    win_rate: f64,
}

#[derive(Debug, Clone)]
struct AnnualPerformance {
    year: i32,
    return_pct: f64,
    starting_value: i64,
    ending_value: i64,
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

fn last_day_of_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

fn generate_monthly_periods(start_year: i32, end_year: i32) -> Vec<Period> {
    let mut periods = Vec::new();

    for year in start_year..=end_year {
        for month in 1..=12 {
            let start_date = year * 10000 + month as i32 * 100 + 1;
            let end_date =
                year * 10000 + month as i32 * 100 + last_day_of_month(year, month) as i32;

            periods.push(Period {
                year,
                month,
                start_date,
                end_date,
            });
        }
    }

    periods
}

fn calculate_costs(notional: i64, is_sell: bool) -> i64 {
    let commission = (notional as f64 * COMMISSION_RATE).round() as i64;
    let tax = if is_sell {
        (notional as f64 * TAX_RATE).round() as i64
    } else {
        0
    };
    commission + tax
}

fn get_historical_data(
    all_data: &HashMap<String, Vec<OHLCV>>,
    symbol: &str,
    selection_date: i32,
) -> Vec<OHLCV> {
    all_data
        .get(symbol)
        .map(|bars| {
            bars.iter()
                .filter(|b| b.date < selection_date)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn get_period_data(
    all_data: &HashMap<String, Vec<OHLCV>>,
    symbol: &str,
    start_date: i32,
    end_date: i32,
) -> Vec<OHLCV> {
    all_data
        .get(symbol)
        .map(|bars| {
            bars.iter()
                .filter(|b| b.date >= start_date && b.date <= end_date)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn calculate_momentum(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }
    let start_close = recent.first()?.close as f64;
    let end_close = recent.last()?.close as f64;
    if start_close == 0.0 {
        return None;
    }
    Some((end_close - start_close) / start_close)
}

fn calculate_mean_reversion(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }

    let avg_price: f64 = recent.iter().map(|b| b.close as f64).sum::<f64>() / recent.len() as f64;
    let last_close = recent.last()?.close as f64;

    if avg_price == 0.0 {
        return None;
    }

    Some((avg_price - last_close) / avg_price)
}

fn select_top_k_stocks(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
    k: usize,
) -> Vec<(String, f64)> {
    if universe.is_empty() || k == 0 {
        return Vec::new();
    }

    let mut scored: Vec<(String, f64)> = universe
        .iter()
        .filter_map(|symbol| {
            let hist = get_historical_data(all_data, symbol, selection_date);
            let score = match method {
                SelectionMethod::Momentum => calculate_momentum(&hist, MOMENTUM_LOOKBACK_DAYS),
                SelectionMethod::MeanReversion => {
                    calculate_mean_reversion(&hist, MEAN_REVERSION_LOOKBACK_DAYS)
                }
            };
            score.map(|s| (symbol.clone(), s))
        })
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(k);
    scored
}

fn execute_trade(bars: &[OHLCV], capital: i64) -> Option<(i64, f64)> {
    if bars.is_empty() {
        return None;
    }

    let entry_bar = &bars[0];
    let exit_bar = &bars[bars.len() - 1];

    let entry_price = entry_bar.open;
    let exit_price = exit_bar.close;

    if entry_price == 0 {
        return None;
    }

    let buy_cost = calculate_costs(capital, false);
    let usable = capital - buy_cost;
    let shares = usable / entry_price;

    if shares == 0 {
        return None;
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;
    let sell_cost = calculate_costs(exit_notional, true);

    let pnl = exit_notional - entry_notional - buy_cost - sell_cost;
    let new_value = capital + pnl;
    let return_pct = pnl as f64 / entry_notional as f64 * 100.0;

    Some((new_value, return_pct))
}

fn run_backtest(
    method: SelectionMethod,
    periods: &[Period],
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> BacktestResult {
    let mut portfolio = INITIAL_CAPITAL;
    let mut num_trades = 0;
    let mut monthly_returns = Vec::new();
    let mut equity_curve = vec![INITIAL_CAPITAL];

    for period in periods {
        if period.month == 1 && period.year == 2022 {
            monthly_returns.push(0.0);
            equity_curve.push(portfolio);
            continue;
        }

        let selected =
            select_top_k_stocks(method, universe, period.start_date, all_data, BASKET_SIZE);

        if selected.is_empty() {
            monthly_returns.push(0.0);
            equity_curve.push(portfolio);
            continue;
        }

        let capital_per_stock = portfolio / selected.len() as i64;
        let mut period_end_value = 0i64;
        let mut period_trades = 0;

        for (symbol, _score) in &selected {
            let period_bars = get_period_data(all_data, symbol, period.start_date, period.end_date);

            if period_bars.is_empty() {
                period_end_value += capital_per_stock;
                continue;
            }

            if let Some((new_value, _return_pct)) = execute_trade(&period_bars, capital_per_stock) {
                period_end_value += new_value;
                period_trades += 1;
            } else {
                period_end_value += capital_per_stock;
            }
        }

        let month_return = if portfolio > 0 {
            (period_end_value as f64 / portfolio as f64 - 1.0) * 100.0
        } else {
            0.0
        };

        monthly_returns.push(month_return);
        portfolio = period_end_value;
        equity_curve.push(portfolio);
        num_trades += period_trades;
    }

    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    let sharpe_ratio = calculate_sharpe_ratio(&monthly_returns);
    let max_drawdown = calculate_max_drawdown(&equity_curve);
    let win_rate = calculate_win_rate(&monthly_returns);

    BacktestResult {
        strategy: method,
        total_return,
        final_value: portfolio,
        sharpe_ratio,
        max_drawdown,
        num_trades,
        monthly_returns,
        win_rate,
    }
}

fn calculate_sharpe_ratio(monthly_returns: &[f64]) -> f64 {
    if monthly_returns.is_empty() {
        return 0.0;
    }

    let mean = monthly_returns.iter().sum::<f64>() / monthly_returns.len() as f64;
    let variance = monthly_returns
        .iter()
        .map(|r| (r - mean).powi(2))
        .sum::<f64>()
        / monthly_returns.len() as f64;
    let std_dev = variance.sqrt();

    if std_dev == 0.0 {
        return 0.0;
    }

    let annualized_return = mean * 12.0;
    let annualized_std = std_dev * 12.0_f64.sqrt();
    let risk_free_rate = 3.5;

    (annualized_return - risk_free_rate) / annualized_std
}

fn calculate_max_drawdown(equity_curve: &[i64]) -> f64 {
    if equity_curve.is_empty() {
        return 0.0;
    }

    let mut max_dd = 0.0;
    let mut peak = equity_curve[0] as f64;

    for &value in equity_curve.iter() {
        let value = value as f64;
        if value > peak {
            peak = value;
        }
        let dd = (peak - value) / peak * 100.0;
        if dd > max_dd {
            max_dd = dd;
        }
    }

    max_dd
}

fn calculate_win_rate(monthly_returns: &[f64]) -> f64 {
    if monthly_returns.is_empty() {
        return 0.0;
    }

    let wins = monthly_returns.iter().filter(|&&r| r > 0.0).count();
    wins as f64 / monthly_returns.len() as f64 * 100.0
}

fn calculate_annual_performance(
    periods: &[Period],
    monthly_returns: &[f64],
) -> Vec<AnnualPerformance> {
    let mut annual_perf = Vec::new();
    let mut current_value = INITIAL_CAPITAL;

    for year in 2022..=2024 {
        let year_start_value = current_value;

        for (idx, period) in periods.iter().enumerate() {
            if period.year == year && idx < monthly_returns.len() {
                let return_pct = monthly_returns[idx];
                current_value = (current_value as f64 * (1.0 + return_pct / 100.0)) as i64;
            }
        }

        let year_return = if year_start_value > 0 {
            (current_value as f64 / year_start_value as f64 - 1.0) * 100.0
        } else {
            0.0
        };

        annual_perf.push(AnnualPerformance {
            year,
            return_pct: year_return,
            starting_value: year_start_value,
            ending_value: current_value,
        });
    }

    annual_perf
}

fn format_number(n: i64) -> String {
    let s = n.abs().to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    let formatted: String = result.chars().rev().collect();
    if n < 0 {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

fn print_header() {
    println!();
    println!("{}", "═".repeat(90));
    println!("  MULTI-YEAR BACKTEST: 2022-2024");
    println!("  Korean Stock Monthly Rotation Strategy Comparison");
    println!("{}", "═".repeat(90));
    println!();
    println!("  Test Period: January 2022 - December 2024 (36 months)");
    println!("  Rotation: Monthly rebalancing");
    println!("  Basket Size: {} stocks", BASKET_SIZE);
    println!("  Initial Capital: {} KRW", format_number(INITIAL_CAPITAL));
    println!();
}

fn print_strategy_results(result: &BacktestResult, annual_perf: &[AnnualPerformance]) {
    println!("{}", "─".repeat(90));
    println!(
        "  {} ({}) Strategy Results",
        result.strategy.name(),
        result.strategy.korean_name()
    );
    println!("{}", "─".repeat(90));
    println!();

    println!("  PERFORMANCE METRICS:");
    println!("    Total Return:     {:>+10.2}%", result.total_return);
    println!(
        "    Final Value:      {:>10} KRW",
        format_number(result.final_value)
    );
    println!("    Sharpe Ratio:     {:>10.2}", result.sharpe_ratio);
    println!("    Max Drawdown:     {:>10.2}%", result.max_drawdown);
    println!("    Win Rate:         {:>10.1}%", result.win_rate);
    println!("    Total Trades:     {:>10}", result.num_trades);
    println!();

    println!("  ANNUAL BREAKDOWN:");
    println!(
        "    {:<6} {:>12} {:>12} {:>12}",
        "Year", "Start", "End", "Return"
    );
    println!("    {}", "-".repeat(48));

    for perf in annual_perf {
        println!(
            "    {:<6} {:>10}M {:>10}M {:>+11.2}%",
            perf.year,
            perf.starting_value / 1_000_000,
            perf.ending_value / 1_000_000,
            perf.return_pct
        );
    }
    println!();
}

fn print_comparison(momentum_result: &BacktestResult, mean_rev_result: &BacktestResult) {
    println!("{}", "═".repeat(90));
    println!("  STRATEGY COMPARISON");
    println!("{}", "═".repeat(90));
    println!();

    println!(
        "  {:<20} {:>15} {:>15}",
        "Metric", "Momentum", "Mean Reversion"
    );
    println!("  {}", "-".repeat(55));

    println!(
        "  {:<20} {:>+14.2}% {:>+14.2}%",
        "Total Return", momentum_result.total_return, mean_rev_result.total_return
    );
    println!(
        "  {:<20} {:>15.2} {:>15.2}",
        "Sharpe Ratio", momentum_result.sharpe_ratio, mean_rev_result.sharpe_ratio
    );
    println!(
        "  {:<20} {:>14.2}% {:>14.2}%",
        "Max Drawdown", momentum_result.max_drawdown, mean_rev_result.max_drawdown
    );
    println!(
        "  {:<20} {:>14.1}% {:>14.1}%",
        "Win Rate", momentum_result.win_rate, mean_rev_result.win_rate
    );
    println!(
        "  {:<20} {:>15} {:>15}",
        "Trades", momentum_result.num_trades, mean_rev_result.num_trades
    );
    println!();

    let momentum_score = (momentum_result.sharpe_ratio > mean_rev_result.sharpe_ratio) as i32
        + (momentum_result.total_return > mean_rev_result.total_return) as i32
        + (momentum_result.max_drawdown < mean_rev_result.max_drawdown) as i32;

    let winner = if momentum_score >= 2 {
        "Momentum"
    } else {
        "Mean Reversion"
    };

    println!(
        "  WINNER: {} (better on {}/3 metrics)",
        winner,
        if momentum_score >= 2 {
            momentum_score
        } else {
            3 - momentum_score
        }
    );
    println!();
}

fn print_market_regime_analysis(
    periods: &[Period],
    momentum_returns: &[f64],
    mean_rev_returns: &[f64],
) {
    println!("{}", "═".repeat(90));
    println!("  MARKET REGIME ANALYSIS");
    println!("{}", "═".repeat(90));
    println!();

    for year in 2022..=2024 {
        let regime = match year {
            2022 => "Bear Market",
            2023 => "Recovery",
            2024 => "Bull Market",
            _ => "Unknown",
        };

        let mut momentum_year_returns = Vec::new();
        let mut mean_rev_year_returns = Vec::new();

        for (idx, period) in periods.iter().enumerate() {
            if period.year == year {
                if idx < momentum_returns.len() {
                    momentum_year_returns.push(momentum_returns[idx]);
                }
                if idx < mean_rev_returns.len() {
                    mean_rev_year_returns.push(mean_rev_returns[idx]);
                }
            }
        }

        let momentum_avg = if !momentum_year_returns.is_empty() {
            momentum_year_returns.iter().sum::<f64>() / momentum_year_returns.len() as f64
        } else {
            0.0
        };

        let mean_rev_avg = if !mean_rev_year_returns.is_empty() {
            mean_rev_year_returns.iter().sum::<f64>() / mean_rev_year_returns.len() as f64
        } else {
            0.0
        };

        let better = if momentum_avg > mean_rev_avg {
            "Momentum"
        } else {
            "Mean Reversion"
        };

        println!("  {} ({}):", year, regime);
        println!("    Momentum avg monthly:      {:>+6.2}%", momentum_avg);
        println!("    Mean Reversion avg monthly:{:>+6.2}%", mean_rev_avg);
        println!("    Better performer: {}", better);
        println!();
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    print_header();

    let data_dir = get_data_dir();
    println!("  Data directory: {}", data_dir.display());

    let provider = ParquetDataProvider::new(&data_dir);

    println!("  Scanning for available symbols...");
    let all_symbols = provider.list_symbols().await?;
    println!("  Found {} total symbols", all_symbols.len());

    let universe: Vec<String> = all_symbols
        .iter()
        .map(|s| s.as_str().to_string())
        .filter(|s| s.starts_with('0'))
        .collect();
    println!("  KOSPI symbols: {}", universe.len());

    println!("  Loading OHLCV data (this may take a moment)...");
    let mut provider = ParquetDataProvider::new(&data_dir);
    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();

    for symbol_str in &universe {
        let symbol = Symbol::new(symbol_str);
        if provider.load_symbol(&symbol).await.is_ok()
            && let Ok(bars) = provider.get_ohlcv(&symbol, 20210901, 20241231).await
            && bars.len() >= 100
        {
            all_data.insert(symbol_str.clone(), bars);
        }
    }

    println!("  Loaded {} symbols with sufficient data", all_data.len());
    println!();

    if all_data.is_empty() {
        println!("  WARNING: No data loaded!");
        println!("  To run this example, you need OHLCV data for 2022-2024.");
        println!("  Run: python scripts/sync_krx_data.py --init --years 3");
        println!();
        return Ok(());
    }

    let tradeable_universe: Vec<String> = all_data.keys().cloned().collect();
    println!("  Tradeable universe: {} stocks", tradeable_universe.len());
    println!();

    let periods = generate_monthly_periods(2022, 2024);
    println!("  Generated {} monthly periods", periods.len());
    println!();

    println!("  Running Momentum backtest...");
    let momentum_result = run_backtest(
        SelectionMethod::Momentum,
        &periods,
        &tradeable_universe,
        &all_data,
    );

    println!("  Running Mean Reversion backtest...");
    let mean_rev_result = run_backtest(
        SelectionMethod::MeanReversion,
        &periods,
        &tradeable_universe,
        &all_data,
    );

    println!();

    let momentum_annual = calculate_annual_performance(&periods, &momentum_result.monthly_returns);
    let mean_rev_annual = calculate_annual_performance(&periods, &mean_rev_result.monthly_returns);

    print_strategy_results(&momentum_result, &momentum_annual);
    print_strategy_results(&mean_rev_result, &mean_rev_annual);
    print_comparison(&momentum_result, &mean_rev_result);
    print_market_regime_analysis(
        &periods,
        &momentum_result.monthly_returns,
        &mean_rev_result.monthly_returns,
    );

    println!("{}", "═".repeat(90));
    println!("  BACKTEST COMPLETE");
    println!("{}", "═".repeat(90));
    println!();

    Ok(())
}
