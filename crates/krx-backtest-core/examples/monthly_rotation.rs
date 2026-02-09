//! Monthly Rotation Backtest
//!
//! Implements a 4-month rotation strategy:
//! - September 2025: 심텍 (222800)
//! - October 2025: SK하이닉스 (000660)
//! - November 2025: 에이비엘바이오 (298380)
//! - December 2025: 에스피지 (058610)
//!
//! Strategies:
//! - original: Buy first day open, sell last day close
//! - limit_order: 2% discount limit order with day 4 fallback
//! - momentum_confirm: Only enter if first 3 days show +2% momentum

#![allow(dead_code, clippy::explicit_counter_loop)]

use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use krx_data::{DataProvider, ParquetDataProvider, Symbol, OHLCV};

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000; // 1억원
const LIMIT_ORDER_DISCOUNT: f64 = 0.02;
const MOMENTUM_THRESHOLD: f64 = 0.02;
const LIMIT_ORDER_FALLBACK_DAY: usize = 3;

#[derive(Debug, Clone)]
struct RotationPeriod {
    symbol: String,
    name: String,
    start_date: i32,
    end_date: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Strategy {
    Original,
    LimitOrder,
    MomentumConfirm,
}

impl Strategy {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "original" => Some(Strategy::Original),
            "limit_order" | "limitorder" | "limit-order" => Some(Strategy::LimitOrder),
            "momentum_confirm" | "momentumconfirm" | "momentum-confirm" | "momentum" => {
                Some(Strategy::MomentumConfirm)
            }
            _ => None,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Strategy::Original => "Original",
            Strategy::LimitOrder => "Limit Order",
            Strategy::MomentumConfirm => "Momentum Confirm",
        }
    }

    fn description(&self) -> &'static str {
        match self {
            Strategy::Original => "Buy first day open, sell last day close",
            Strategy::LimitOrder => "2% discount limit order with day 4 fallback",
            Strategy::MomentumConfirm => "Only enter if first 3 days show +2% momentum",
        }
    }
}

#[derive(Debug, Clone)]
struct MonthResult {
    period: RotationPeriod,
    entry_date: i32,
    entry_price: i64,
    exit_date: i32,
    exit_price: i64,
    shares: i64,
    gross_pnl: i64,
    commission_cost: i64,
    tax_cost: i64,
    net_pnl: i64,
    return_pct: f64,
    portfolio_value_after: i64,
    skipped: bool,
    skip_reason: Option<String>,
}

fn get_data_dir() -> PathBuf {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = crate_root.join("../../data/ohlcv");

    if data_dir.exists() {
        return data_dir;
    }

    PathBuf::from("./data/ohlcv")
}

fn calculate_commission(notional: i64) -> i64 {
    (notional as f64 * COMMISSION_RATE).round() as i64
}

fn calculate_tax(notional: i64) -> i64 {
    (notional as f64 * TAX_RATE).round() as i64
}

fn get_rotation_periods() -> Vec<RotationPeriod> {
    vec![
        RotationPeriod {
            symbol: "222800".to_string(),
            name: "심텍".to_string(),
            start_date: 20250901,
            end_date: 20250930,
        },
        RotationPeriod {
            symbol: "000660".to_string(),
            name: "SK하이닉스".to_string(),
            start_date: 20251001,
            end_date: 20251031,
        },
        RotationPeriod {
            symbol: "298380".to_string(),
            name: "에이비엘바이오".to_string(),
            start_date: 20251101,
            end_date: 20251130,
        },
        RotationPeriod {
            symbol: "058610".to_string(),
            name: "에스피지".to_string(),
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

fn filter_to_period(bars: &[OHLCV], start_date: i32, end_date: i32) -> Vec<OHLCV> {
    bars.iter()
        .filter(|bar| bar.date >= start_date && bar.date <= end_date)
        .cloned()
        .collect()
}

fn calculate_momentum(bars: &[OHLCV], days: usize) -> Option<f64> {
    if bars.len() < days {
        return None;
    }

    let first_open = bars[0].open;
    let nth_close = bars[days - 1].close;

    if first_open == 0 {
        return None;
    }

    Some((nth_close as f64 / first_open as f64) - 1.0)
}

fn execute_original_strategy(
    bars: &[OHLCV],
    period: &RotationPeriod,
    available_capital: i64,
) -> Option<MonthResult> {
    if bars.is_empty() {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: 0,
            entry_price: 0,
            exit_date: 0,
            exit_price: 0,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("No data for period".to_string()),
        });
    }

    let first_bar = &bars[0];
    let last_bar = &bars[bars.len() - 1];

    let entry_price = first_bar.open;
    let exit_price = last_bar.close;

    if entry_price == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: first_bar.date,
            entry_price: 0,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Entry price is zero".to_string()),
        });
    }

    let entry_commission = calculate_commission(available_capital);
    let usable_capital = available_capital - entry_commission;
    let shares = usable_capital / entry_price;

    if shares == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: first_bar.date,
            entry_price,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Insufficient capital for even 1 share".to_string()),
        });
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;

    let buy_commission = calculate_commission(entry_notional);
    let sell_commission = calculate_commission(exit_notional);
    let sell_tax = calculate_tax(exit_notional);

    let total_commission = buy_commission + sell_commission;
    let total_costs = total_commission + sell_tax;

    let gross_pnl = exit_notional - entry_notional;
    let net_pnl = gross_pnl - total_costs;

    let new_portfolio_value = available_capital + net_pnl;
    let return_pct = if entry_notional > 0 {
        net_pnl as f64 / entry_notional as f64 * 100.0
    } else {
        0.0
    };

    Some(MonthResult {
        period: period.clone(),
        entry_date: first_bar.date,
        entry_price,
        exit_date: last_bar.date,
        exit_price,
        shares,
        gross_pnl,
        commission_cost: total_commission,
        tax_cost: sell_tax,
        net_pnl,
        return_pct,
        portfolio_value_after: new_portfolio_value,
        skipped: false,
        skip_reason: None,
    })
}

fn execute_limit_order_strategy(
    bars: &[OHLCV],
    period: &RotationPeriod,
    available_capital: i64,
) -> Option<MonthResult> {
    if bars.is_empty() {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: 0,
            entry_price: 0,
            exit_date: 0,
            exit_price: 0,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("No data for period".to_string()),
        });
    }

    let first_open = bars[0].open;
    let limit_price = (first_open as f64 * (1.0 - LIMIT_ORDER_DISCOUNT)).round() as i64;

    let mut entry_price = 0i64;
    let mut entry_date = 0i32;
    let mut filled = false;

    for (i, bar) in bars.iter().enumerate() {
        if i > LIMIT_ORDER_FALLBACK_DAY {
            break;
        }

        if bar.low <= limit_price {
            entry_price = limit_price;
            entry_date = bar.date;
            filled = true;
            break;
        }

        if i == LIMIT_ORDER_FALLBACK_DAY {
            entry_price = bar.open;
            entry_date = bar.date;
            filled = true;
            break;
        }
    }

    if !filled {
        entry_price = bars[0].open;
        entry_date = bars[0].date;
    }

    let last_bar = &bars[bars.len() - 1];
    let exit_price = last_bar.close;

    if entry_price == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date,
            entry_price: 0,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Entry price is zero".to_string()),
        });
    }

    let entry_commission = calculate_commission(available_capital);
    let usable_capital = available_capital - entry_commission;
    let shares = usable_capital / entry_price;

    if shares == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date,
            entry_price,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Insufficient capital for even 1 share".to_string()),
        });
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;

    let buy_commission = calculate_commission(entry_notional);
    let sell_commission = calculate_commission(exit_notional);
    let sell_tax = calculate_tax(exit_notional);

    let total_commission = buy_commission + sell_commission;
    let total_costs = total_commission + sell_tax;

    let gross_pnl = exit_notional - entry_notional;
    let net_pnl = gross_pnl - total_costs;

    let new_portfolio_value = available_capital + net_pnl;
    let return_pct = if entry_notional > 0 {
        net_pnl as f64 / entry_notional as f64 * 100.0
    } else {
        0.0
    };

    Some(MonthResult {
        period: period.clone(),
        entry_date,
        entry_price,
        exit_date: last_bar.date,
        exit_price,
        shares,
        gross_pnl,
        commission_cost: total_commission,
        tax_cost: sell_tax,
        net_pnl,
        return_pct,
        portfolio_value_after: new_portfolio_value,
        skipped: false,
        skip_reason: None,
    })
}

fn execute_momentum_confirm_strategy(
    bars: &[OHLCV],
    period: &RotationPeriod,
    available_capital: i64,
) -> Option<MonthResult> {
    if bars.is_empty() {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: 0,
            entry_price: 0,
            exit_date: 0,
            exit_price: 0,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("No data for period".to_string()),
        });
    }

    if bars.len() < 4 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: 0,
            entry_price: 0,
            exit_date: 0,
            exit_price: 0,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Insufficient data for momentum check".to_string()),
        });
    }

    let momentum = match calculate_momentum(bars, 3) {
        Some(m) => m,
        None => {
            return Some(MonthResult {
                period: period.clone(),
                entry_date: 0,
                entry_price: 0,
                exit_date: 0,
                exit_price: 0,
                shares: 0,
                gross_pnl: 0,
                commission_cost: 0,
                tax_cost: 0,
                net_pnl: 0,
                return_pct: 0.0,
                portfolio_value_after: available_capital,
                skipped: true,
                skip_reason: Some("Could not calculate momentum".to_string()),
            });
        }
    };

    if momentum < MOMENTUM_THRESHOLD {
        return Some(MonthResult {
            period: period.clone(),
            entry_date: 0,
            entry_price: 0,
            exit_date: 0,
            exit_price: 0,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some(format!(
                "Momentum {:.2}% below threshold {:.2}%",
                momentum * 100.0,
                MOMENTUM_THRESHOLD * 100.0
            )),
        });
    }

    let entry_bar = &bars[3];
    let entry_price = entry_bar.open;
    let entry_date = entry_bar.date;

    let last_bar = &bars[bars.len() - 1];
    let exit_price = last_bar.close;

    if entry_price == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date,
            entry_price: 0,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Entry price is zero".to_string()),
        });
    }

    let entry_commission = calculate_commission(available_capital);
    let usable_capital = available_capital - entry_commission;
    let shares = usable_capital / entry_price;

    if shares == 0 {
        return Some(MonthResult {
            period: period.clone(),
            entry_date,
            entry_price,
            exit_date: last_bar.date,
            exit_price,
            shares: 0,
            gross_pnl: 0,
            commission_cost: 0,
            tax_cost: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
            skip_reason: Some("Insufficient capital for even 1 share".to_string()),
        });
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;

    let buy_commission = calculate_commission(entry_notional);
    let sell_commission = calculate_commission(exit_notional);
    let sell_tax = calculate_tax(exit_notional);

    let total_commission = buy_commission + sell_commission;
    let total_costs = total_commission + sell_tax;

    let gross_pnl = exit_notional - entry_notional;
    let net_pnl = gross_pnl - total_costs;

    let new_portfolio_value = available_capital + net_pnl;
    let return_pct = if entry_notional > 0 {
        net_pnl as f64 / entry_notional as f64 * 100.0
    } else {
        0.0
    };

    Some(MonthResult {
        period: period.clone(),
        entry_date,
        entry_price,
        exit_date: last_bar.date,
        exit_price,
        shares,
        gross_pnl,
        commission_cost: total_commission,
        tax_cost: sell_tax,
        net_pnl,
        return_pct,
        portfolio_value_after: new_portfolio_value,
        skipped: false,
        skip_reason: None,
    })
}

fn print_header(strategy: &Strategy) {
    println!("\n{}", "=".repeat(100));
    println!(
        "  MONTHLY ROTATION BACKTEST - {} Strategy",
        strategy.name()
    );
    println!("  {}", strategy.description());
    println!("{}", "=".repeat(100));
    println!();
    println!(
        "  Initial Capital: {:>20} KRW ({:.2}B)",
        format_number(INITIAL_CAPITAL),
        INITIAL_CAPITAL as f64 / 1_000_000_000.0
    );
    println!(
        "  Commission Rate: {:>20}",
        format!("{:.2}%", COMMISSION_RATE * 100.0)
    );
    println!(
        "  Tax Rate (Sell): {:>20}",
        format!("{:.2}%", TAX_RATE * 100.0)
    );
    println!();
}

fn print_results_table(results: &[MonthResult]) {
    println!("{:-<100}", "");
    println!(
        "| {:^8} | {:^12} | {:^10} | {:^10} | {:^12} | {:^10} | {:^12} | {:^8} |",
        "Month", "Symbol", "Entry", "Exit", "Shares", "Net P&L", "Value After", "Return"
    );
    println!("{:-<100}", "");

    for result in results {
        if result.skipped {
            println!(
                "| {:^8} | {:^12} | {:^10} | {:^10} | {:^12} | {:^10} | {:^12} | {:^8} |",
                get_month_name(result.period.start_date),
                result.period.name,
                "SKIPPED",
                "-",
                "-",
                "-",
                format_number_short(result.portfolio_value_after),
                "-"
            );
        } else {
            println!(
                "| {:^8} | {:^12} | {:>10} | {:>10} | {:>12} | {:>10} | {:>12} | {:>7.2}% |",
                get_month_name(result.period.start_date),
                result.period.name,
                format_number_short(result.entry_price),
                format_number_short(result.exit_price),
                format_number_short(result.shares),
                format_pnl_short(result.net_pnl),
                format_number_short(result.portfolio_value_after),
                result.return_pct
            );
        }
    }

    println!("{:-<100}", "");
}

fn print_summary(results: &[MonthResult], strategy: &Strategy) {
    let initial = INITIAL_CAPITAL;
    let final_value = results
        .last()
        .map(|r| r.portfolio_value_after)
        .unwrap_or(initial);

    let total_gross_pnl: i64 = results.iter().map(|r| r.gross_pnl).sum();
    let total_commission: i64 = results.iter().map(|r| r.commission_cost).sum();
    let total_tax: i64 = results.iter().map(|r| r.tax_cost).sum();
    let total_net_pnl: i64 = results.iter().map(|r| r.net_pnl).sum();

    let total_return = (final_value as f64 / initial as f64 - 1.0) * 100.0;
    let trades_executed = results.iter().filter(|r| !r.skipped).count();
    let trades_skipped = results.iter().filter(|r| r.skipped).count();

    println!();
    println!("{}", "=".repeat(100));
    println!("  SUMMARY - {} Strategy", strategy.name());
    println!("{}", "=".repeat(100));
    println!();
    println!(
        "  Initial Capital:     {:>20} KRW",
        format_number(initial)
    );
    println!(
        "  Final Value:         {:>20} KRW",
        format_number(final_value)
    );
    println!();
    println!(
        "  Gross P&L:           {:>20} KRW",
        format_pnl(total_gross_pnl)
    );
    println!(
        "  Commission Costs:    {:>20} KRW",
        format_number(total_commission)
    );
    println!(
        "  Tax Costs:           {:>20} KRW",
        format_number(total_tax)
    );
    println!(
        "  Net P&L:             {:>20} KRW",
        format_pnl(total_net_pnl)
    );
    println!();
    println!("  Total Return:        {:>19.2}%", total_return);
    println!("  Trades Executed:     {:>20}", trades_executed);
    println!("  Trades Skipped:      {:>20}", trades_skipped);
    println!();

    let skipped_results: Vec<_> = results.iter().filter(|r| r.skipped).collect();
    if !skipped_results.is_empty() {
        println!("  Skipped Trades:");
        for r in skipped_results {
            println!(
                "    - {} ({}): {}",
                r.period.name,
                get_month_name(r.period.start_date),
                r.skip_reason.as_ref().unwrap_or(&"Unknown".to_string())
            );
        }
        println!();
    }

    println!("{}", "=".repeat(100));
}

fn format_number(n: i64) -> String {
    let s = n.abs().to_string();
    let mut result = String::new();
    let mut count = 0;

    for c in s.chars().rev() {
        if count > 0 && count % 3 == 0 {
            result.push(',');
        }
        result.push(c);
        count += 1;
    }

    let formatted: String = result.chars().rev().collect();
    if n < 0 {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

fn format_number_short(n: i64) -> String {
    if n.abs() >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n.abs() >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n.abs() >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn format_pnl(n: i64) -> String {
    if n >= 0 {
        format!("+{}", format_number(n))
    } else {
        format_number(n)
    }
}

fn format_pnl_short(n: i64) -> String {
    let prefix = if n >= 0 { "+" } else { "" };
    if n.abs() >= 1_000_000_000 {
        format!("{}{:.2}B", prefix, n as f64 / 1_000_000_000.0)
    } else if n.abs() >= 1_000_000 {
        format!("{}{:.2}M", prefix, n as f64 / 1_000_000.0)
    } else if n.abs() >= 1_000 {
        format!("{}{:.1}K", prefix, n as f64 / 1_000.0)
    } else {
        format!("{}{}", prefix, n)
    }
}

fn get_month_name(date: i32) -> &'static str {
    let month = (date / 100) % 100;
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let strategy = if args.len() > 1 {
        match Strategy::from_str(&args[1]) {
            Some(s) => s,
            None => {
                eprintln!("Unknown strategy: {}", args[1]);
                eprintln!("Available strategies: original, limit_order, momentum_confirm");
                std::process::exit(1);
            }
        }
    } else {
        Strategy::Original
    };

    let data_dir = get_data_dir();
    println!("Data directory: {}", data_dir.display());

    let mut provider = ParquetDataProvider::new(&data_dir);

    let periods = get_rotation_periods();

    let mut symbol_data: HashMap<String, Vec<OHLCV>> = HashMap::new();
    let mut missing_symbols = Vec::new();

    for period in &periods {
        let symbol = Symbol::new(&period.symbol);
        match provider.load_symbol(&symbol).await {
            Ok(()) => {
                match provider
                    .get_ohlcv(&symbol, period.start_date, period.end_date)
                    .await
                {
                    Ok(bars) => {
                        println!(
                            "Loaded {} bars for {} ({}) [{} - {}]",
                            bars.len(),
                            period.name,
                            period.symbol,
                            period.start_date,
                            period.end_date
                        );
                        symbol_data.insert(period.symbol.clone(), bars);
                    }
                    Err(e) => {
                        eprintln!(
                            "Warning: Could not get data for {} ({}): {}",
                            period.name, period.symbol, e
                        );
                        missing_symbols.push(period.symbol.clone());
                    }
                }
            }
            Err(e) => {
                eprintln!(
                    "Warning: Could not load {} ({}): {}",
                    period.name, period.symbol, e
                );
                missing_symbols.push(period.symbol.clone());
            }
        }
    }

    if !missing_symbols.is_empty() {
        eprintln!();
        eprintln!(
            "Note: {} symbol(s) could not be loaded. They will be skipped in the backtest.",
            missing_symbols.len()
        );
        eprintln!("Missing: {:?}", missing_symbols);
        eprintln!();
    }

    print_header(&strategy);

    let mut results = Vec::new();
    let mut portfolio_value = INITIAL_CAPITAL;

    for period in &periods {
        let bars = symbol_data.get(&period.symbol).cloned().unwrap_or_default();

        let result = match strategy {
            Strategy::Original => execute_original_strategy(&bars, period, portfolio_value),
            Strategy::LimitOrder => execute_limit_order_strategy(&bars, period, portfolio_value),
            Strategy::MomentumConfirm => {
                execute_momentum_confirm_strategy(&bars, period, portfolio_value)
            }
        };

        if let Some(r) = result {
            portfolio_value = r.portfolio_value_after;
            results.push(r);
        }
    }

    print_results_table(&results);
    print_summary(&results, &strategy);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_commission() {
        assert_eq!(calculate_commission(1_000_000), 500);
        assert_eq!(calculate_commission(10_000_000), 5_000);
    }

    #[test]
    fn test_calculate_tax() {
        assert_eq!(calculate_tax(1_000_000), 1_500);
        assert_eq!(calculate_tax(10_000_000), 15_000);
    }

    #[test]
    fn test_strategy_from_str() {
        assert_eq!(Strategy::from_str("original"), Some(Strategy::Original));
        assert_eq!(
            Strategy::from_str("limit_order"),
            Some(Strategy::LimitOrder)
        );
        assert_eq!(
            Strategy::from_str("momentum_confirm"),
            Some(Strategy::MomentumConfirm)
        );
        assert_eq!(Strategy::from_str("unknown"), None);
    }

    #[test]
    fn test_calculate_momentum() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 105, 1000),
            OHLCV::new(20250102, 105, 115, 100, 108, 1000),
            OHLCV::new(20250103, 108, 120, 105, 115, 1000),
        ];

        let momentum = calculate_momentum(&bars, 3).unwrap();
        assert!((momentum - 0.15).abs() < 0.001);
    }

    #[test]
    fn test_format_number() {
        assert_eq!(format_number(1234567), "1,234,567");
        assert_eq!(format_number(-1234567), "-1,234,567");
        assert_eq!(format_number(0), "0");
    }

    #[test]
    fn test_get_month_name() {
        assert_eq!(get_month_name(20250901), "Sep");
        assert_eq!(get_month_name(20251001), "Oct");
        assert_eq!(get_month_name(20251101), "Nov");
        assert_eq!(get_month_name(20251201), "Dec");
    }
}
