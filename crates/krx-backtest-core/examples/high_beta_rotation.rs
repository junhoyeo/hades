//! High-Beta Monthly Rotation Backtest
//!
//! Tests alternative higher-beta stocks vs the baseline strategy.
//!
//! Baseline (615.07% return):
//! - September: 심텍 (222800) - Semiconductor small cap
//! - October: SK하이닉스 (000660) - Semiconductor leader
//! - November: 에이비엘바이오 (298380) - Biotech
//! - December: 에스피지 (058610) - Robotics
//!
//! High-Beta Alternative:
//! - September: 심텍 (222800) - Keep (already small cap)
//! - October: Wonik IPS (240810) - Semiconductor equipment (beta ~1.74)
//! - November: LigaChem (141080) - Biotech research
//! - December: Rainbow Robotics (277810) - Collaborative robots (beta ~1.74)

#![allow(dead_code)]

use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use krx_data::{DataProvider, OHLCV, ParquetDataProvider, Symbol};

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;

#[derive(Debug, Clone)]
struct RotationPeriod {
    symbol: String,
    name: String,
    start_date: i32,
    end_date: i32,
}

#[derive(Debug, Clone)]
struct MonthResult {
    period: RotationPeriod,
    entry_price: i64,
    exit_price: i64,
    shares: i64,
    net_pnl: i64,
    return_pct: f64,
    portfolio_value_after: i64,
    skipped: bool,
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

fn calculate_commission(notional: i64) -> i64 {
    (notional as f64 * COMMISSION_RATE).round() as i64
}

fn calculate_tax(notional: i64) -> i64 {
    (notional as f64 * TAX_RATE).round() as i64
}

// Baseline rotation (Original strategy - 615% return)
fn get_baseline_periods() -> Vec<RotationPeriod> {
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

// High-beta alternative rotation
fn get_high_beta_periods() -> Vec<RotationPeriod> {
    vec![
        RotationPeriod {
            symbol: "222800".to_string(),
            name: "심텍".to_string(), // Keep - already small cap
            start_date: 20250901,
            end_date: 20250930,
        },
        RotationPeriod {
            symbol: "240810".to_string(),
            name: "원익IPS".to_string(), // Semiconductor equipment (higher beta)
            start_date: 20251001,
            end_date: 20251031,
        },
        RotationPeriod {
            symbol: "141080".to_string(),
            name: "레고켐바이오".to_string(), // Biotech research
            start_date: 20251101,
            end_date: 20251130,
        },
        RotationPeriod {
            symbol: "277810".to_string(),
            name: "레인보우로보틱스".to_string(), // Pure robotics (higher beta)
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

// Alternative 2: Different biotech/robotics
fn get_alternative2_periods() -> Vec<RotationPeriod> {
    vec![
        RotationPeriod {
            symbol: "042700".to_string(),
            name: "한미반도체".to_string(), // Semiconductor equipment
            start_date: 20250901,
            end_date: 20250930,
        },
        RotationPeriod {
            symbol: "319660".to_string(),
            name: "PSK".to_string(), // Semiconductor equipment
            start_date: 20251001,
            end_date: 20251031,
        },
        RotationPeriod {
            symbol: "215600".to_string(),
            name: "신라젠".to_string(), // Biotech (high volatility)
            start_date: 20251101,
            end_date: 20251130,
        },
        RotationPeriod {
            symbol: "454910".to_string(),
            name: "두산로보틱스".to_string(), // Robotics
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

fn execute_strategy(
    bars: &[OHLCV],
    period: &RotationPeriod,
    available_capital: i64,
) -> MonthResult {
    if bars.is_empty() {
        return MonthResult {
            period: period.clone(),
            entry_price: 0,
            exit_price: 0,
            shares: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
        };
    }

    let first_bar = &bars[0];
    let last_bar = &bars[bars.len() - 1];

    let entry_price = first_bar.open;
    let exit_price = last_bar.close;

    if entry_price == 0 {
        return MonthResult {
            period: period.clone(),
            entry_price: 0,
            exit_price,
            shares: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
        };
    }

    let entry_commission = calculate_commission(available_capital);
    let usable_capital = available_capital - entry_commission;
    let shares = usable_capital / entry_price;

    if shares == 0 {
        return MonthResult {
            period: period.clone(),
            entry_price,
            exit_price,
            shares: 0,
            net_pnl: 0,
            return_pct: 0.0,
            portfolio_value_after: available_capital,
            skipped: true,
        };
    }

    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;

    let buy_commission = calculate_commission(entry_notional);
    let sell_commission = calculate_commission(exit_notional);
    let sell_tax = calculate_tax(exit_notional);

    let total_costs = buy_commission + sell_commission + sell_tax;
    let gross_pnl = exit_notional - entry_notional;
    let net_pnl = gross_pnl - total_costs;

    let new_portfolio_value = available_capital + net_pnl;
    let return_pct = if entry_notional > 0 {
        net_pnl as f64 / entry_notional as f64 * 100.0
    } else {
        0.0
    };

    MonthResult {
        period: period.clone(),
        entry_price,
        exit_price,
        shares,
        net_pnl,
        return_pct,
        portfolio_value_after: new_portfolio_value,
        skipped: false,
    }
}

async fn run_strategy(
    provider: &mut ParquetDataProvider,
    periods: &[RotationPeriod],
    strategy_name: &str,
) -> Vec<MonthResult> {
    let mut symbol_data: HashMap<String, Vec<OHLCV>> = HashMap::new();

    for period in periods {
        let symbol = Symbol::new(&period.symbol);
        if provider.load_symbol(&symbol).await.is_ok()
            && let Ok(bars) = provider
                .get_ohlcv(&symbol, period.start_date, period.end_date)
                .await
        {
            symbol_data.insert(period.symbol.clone(), bars);
        }
    }

    println!("\n{}", "=".repeat(90));
    println!("  {} Strategy", strategy_name);
    println!("{}", "=".repeat(90));

    let mut results = Vec::new();
    let mut portfolio_value = INITIAL_CAPITAL;

    for period in periods {
        let bars = symbol_data.get(&period.symbol).cloned().unwrap_or_default();
        let result = execute_strategy(&bars, period, portfolio_value);
        portfolio_value = result.portfolio_value_after;
        results.push(result);
    }

    println!("\n{:-<90}", "");
    println!(
        "| {:^8} | {:^14} | {:^10} | {:^10} | {:^12} | {:^12} | {:^8} |",
        "Month", "Stock", "Entry", "Exit", "Net P&L", "Value", "Return"
    );
    println!("{:-<90}", "");

    for result in &results {
        if result.skipped {
            println!(
                "| {:^8} | {:^14} | {:^10} | {:^10} | {:^12} | {:^12} | {:^8} |",
                get_month(&result.period),
                &result.period.name,
                "SKIP",
                "-",
                "-",
                format_value(result.portfolio_value_after),
                "-"
            );
        } else {
            println!(
                "| {:^8} | {:^14} | {:>10} | {:>10} | {:>12} | {:>12} | {:>7.1}% |",
                get_month(&result.period),
                &result.period.name,
                format_price(result.entry_price),
                format_price(result.exit_price),
                format_pnl(result.net_pnl),
                format_value(result.portfolio_value_after),
                result.return_pct
            );
        }
    }
    println!("{:-<90}", "");

    let final_value = results
        .last()
        .map(|r| r.portfolio_value_after)
        .unwrap_or(INITIAL_CAPITAL);
    let total_return = (final_value as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;

    println!("\n  Initial: {} KRW", format_num(INITIAL_CAPITAL));
    println!("  Final:   {} KRW", format_num(final_value));
    println!("  TOTAL RETURN: {:.2}%", total_return);

    results
}

fn get_month(period: &RotationPeriod) -> &str {
    match (period.start_date / 100) % 100 {
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

fn format_price(n: i64) -> String {
    if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

fn format_pnl(n: i64) -> String {
    let prefix = if n >= 0 { "+" } else { "" };
    if n.abs() >= 1_000_000 {
        format!("{}{:.1}M", prefix, n as f64 / 1_000_000.0)
    } else {
        format!("{}{:.1}K", prefix, n as f64 / 1_000.0)
    }
}

fn format_value(n: i64) -> String {
    format!("{:.1}M", n as f64 / 1_000_000.0)
}

fn format_num(n: i64) -> String {
    let s = n.abs().to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = get_data_dir();
    println!("Data directory: {}", data_dir.display());

    let mut provider = ParquetDataProvider::new(&data_dir);

    let baseline = run_strategy(
        &mut provider,
        &get_baseline_periods(),
        "BASELINE (Original)",
    )
    .await;
    let high_beta = run_strategy(
        &mut provider,
        &get_high_beta_periods(),
        "HIGH-BETA Alternative 1",
    )
    .await;
    let alt2 = run_strategy(
        &mut provider,
        &get_alternative2_periods(),
        "HIGH-BETA Alternative 2",
    )
    .await;

    println!("\n{}", "=".repeat(90));
    println!("  STRATEGY COMPARISON");
    println!("{}", "=".repeat(90));

    let baseline_return =
        (baseline.last().unwrap().portfolio_value_after as f64 / INITIAL_CAPITAL as f64 - 1.0)
            * 100.0;
    let high_beta_return =
        (high_beta.last().unwrap().portfolio_value_after as f64 / INITIAL_CAPITAL as f64 - 1.0)
            * 100.0;
    let alt2_return =
        (alt2.last().unwrap().portfolio_value_after as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;

    println!(
        "\n  | {:^30} | {:^15} | {:^15} |",
        "Strategy", "Final Value", "Total Return"
    );
    println!("  {:-<68}", "");
    println!(
        "  | {:^30} | {:>13}M | {:>13.2}% |",
        "Baseline (Original)",
        baseline.last().unwrap().portfolio_value_after as f64 / 1_000_000.0,
        baseline_return
    );
    println!(
        "  | {:^30} | {:>13}M | {:>13.2}% |",
        "High-Beta Alt 1",
        high_beta.last().unwrap().portfolio_value_after as f64 / 1_000_000.0,
        high_beta_return
    );
    println!(
        "  | {:^30} | {:>13}M | {:>13.2}% |",
        "High-Beta Alt 2",
        alt2.last().unwrap().portfolio_value_after as f64 / 1_000_000.0,
        alt2_return
    );
    println!("  {:-<68}", "");

    let best = if baseline_return >= high_beta_return && baseline_return >= alt2_return {
        ("Baseline", baseline_return)
    } else if high_beta_return >= alt2_return {
        ("High-Beta Alt 1", high_beta_return)
    } else {
        ("High-Beta Alt 2", alt2_return)
    };

    println!("\n  WINNER: {} with {:.2}% return", best.0, best.1);
    println!("{}", "=".repeat(90));

    Ok(())
}
