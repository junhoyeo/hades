//! Leader-Follower (2등주) Strategy Backtest
//!
//! Implements the Korean "2등주 매매" concept:
//! - Wait for leader (대장주) to confirm strength
//! - Then buy the follower (2등주) which follows with delay
//! - Or buy leader after confirmation for safer entry
//!
//! Testing multiple variations to beat +615.07% baseline

use std::collections::HashMap;
use std::path::PathBuf;
use krx_data::{DataProvider, ParquetDataProvider, Symbol, OHLCV};

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;

#[derive(Debug, Clone)]
struct SectorPair {
    leader: StockInfo,
    follower: StockInfo,
    start_date: i32,
    end_date: i32,
}

#[derive(Debug, Clone)]
struct StockInfo {
    symbol: String,
    name: String,
}

#[derive(Debug, Clone)]
struct TradeResult {
    sector: String,
    stock_name: String,
    entry_date: i32,
    entry_price: i64,
    exit_date: i32,
    exit_price: i64,
    shares: i64,
    return_pct: f64,
    portfolio_after: i64,
}

fn get_data_dir() -> PathBuf {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = crate_root.join("../../data/ohlcv");
    if data_dir.exists() { data_dir } else { PathBuf::from("./data/ohlcv") }
}

fn get_sector_pairs() -> Vec<SectorPair> {
    vec![
        SectorPair {
            leader: StockInfo { symbol: "222800".into(), name: "심텍".into() },
            follower: StockInfo { symbol: "042700".into(), name: "한미반도체".into() },
            start_date: 20250901,
            end_date: 20250930,
        },
        SectorPair {
            leader: StockInfo { symbol: "000660".into(), name: "SK하이닉스".into() },
            follower: StockInfo { symbol: "240810".into(), name: "원익IPS".into() },
            start_date: 20251001,
            end_date: 20251031,
        },
        SectorPair {
            leader: StockInfo { symbol: "298380".into(), name: "에이비엘바이오".into() },
            follower: StockInfo { symbol: "141080".into(), name: "레고켐바이오".into() },
            start_date: 20251101,
            end_date: 20251130,
        },
        SectorPair {
            leader: StockInfo { symbol: "058610".into(), name: "에스피지".into() },
            follower: StockInfo { symbol: "277810".into(), name: "레인보우로보틱스".into() },
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

fn calculate_costs(notional: i64, is_sell: bool) -> i64 {
    let commission = (notional as f64 * COMMISSION_RATE).round() as i64;
    let tax = if is_sell { (notional as f64 * TAX_RATE).round() as i64 } else { 0 };
    commission + tax
}

fn find_best_entry_day(bars: &[OHLCV]) -> Option<usize> {
    if bars.len() < 3 { return Some(0); }
    
    let first_open = bars[0].open as f64;
    for (i, bar) in bars.iter().enumerate().skip(1) {
        let low_discount = (first_open - bar.low as f64) / first_open;
        if low_discount >= 0.02 { return Some(i); }
    }
    Some(0)
}

fn find_confirmation_entry(bars: &[OHLCV], threshold: f64) -> Option<usize> {
    if bars.is_empty() { return None; }
    let first_open = bars[0].open as f64;
    
    for (i, bar) in bars.iter().enumerate() {
        let gain = (bar.close as f64 - first_open) / first_open;
        if gain >= threshold { return Some(i + 1); }
    }
    None
}

fn execute_trade(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
) -> Option<(i32, i64, i32, i64, i64, f64)> {
    if entry_idx >= bars.len() || bars.is_empty() { return None; }
    
    let entry_bar = &bars[entry_idx];
    let exit_bar = &bars[bars.len() - 1];
    
    let entry_price = entry_bar.open;
    let exit_price = exit_bar.close;
    
    if entry_price == 0 { return None; }
    
    let buy_cost = calculate_costs(capital, false);
    let usable = capital - buy_cost;
    let shares = usable / entry_price;
    
    if shares == 0 { return None; }
    
    let entry_notional = shares * entry_price;
    let exit_notional = shares * exit_price;
    let sell_cost = calculate_costs(exit_notional, true);
    
    let pnl = exit_notional - entry_notional - buy_cost - sell_cost;
    let new_value = capital + pnl;
    let return_pct = pnl as f64 / entry_notional as f64 * 100.0;
    
    Some((entry_bar.date, entry_price, exit_bar.date, exit_price, new_value, return_pct))
}

async fn run_strategy<F>(
    provider: &mut ParquetDataProvider,
    pairs: &[SectorPair],
    strategy_name: &str,
    stock_selector: F,
    entry_finder: fn(&[OHLCV], &[OHLCV]) -> usize,
) -> i64 
where
    F: for<'a> Fn(&'a SectorPair, &'a [OHLCV], &'a [OHLCV]) -> (&'a StockInfo, &'a [OHLCV]),
{
    println!("\n{}", "=".repeat(95));
    println!("  {}", strategy_name);
    println!("{}", "=".repeat(95));
    
    let mut data_cache: HashMap<String, Vec<OHLCV>> = HashMap::new();
    
    for pair in pairs {
        for stock in [&pair.leader, &pair.follower] {
            let sym = Symbol::new(&stock.symbol);
            if provider.load_symbol(&sym).await.is_ok() {
                if let Ok(bars) = provider.get_ohlcv(&sym, pair.start_date, pair.end_date).await {
                    data_cache.insert(stock.symbol.clone(), bars);
                }
            }
        }
    }
    
    let mut portfolio = INITIAL_CAPITAL;
    let mut results: Vec<TradeResult> = Vec::new();
    
    for pair in pairs {
        let leader_bars = data_cache.get(&pair.leader.symbol).map(|v| v.as_slice()).unwrap_or(&[]);
        let follower_bars = data_cache.get(&pair.follower.symbol).map(|v| v.as_slice()).unwrap_or(&[]);
        
        let (selected_stock, selected_bars) = stock_selector(pair, leader_bars, follower_bars);
        let entry_idx = entry_finder(leader_bars, selected_bars);
        
        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) = 
            execute_trade(selected_bars, entry_idx, portfolio) 
        {
            results.push(TradeResult {
                sector: get_month_name(pair.start_date).to_string(),
                stock_name: selected_stock.name.clone(),
                entry_date,
                entry_price,
                exit_date,
                exit_price,
                shares: (portfolio - calculate_costs(portfolio, false)) / entry_price,
                return_pct,
                portfolio_after: new_value,
            });
            portfolio = new_value;
        }
    }
    
    println!("\n{:-<95}", "");
    println!("| {:^6} | {:^12} | {:^10} | {:^10} | {:^10} | {:^10} | {:^8} | {:^10} |",
        "Month", "Stock", "Entry Date", "Entry", "Exit Date", "Exit", "Return", "Value");
    println!("{:-<95}", "");
    
    for r in &results {
        println!("| {:^6} | {:^12} | {:^10} | {:>10} | {:^10} | {:>10} | {:>7.1}% | {:>9.1}M |",
            r.sector, r.stock_name, r.entry_date, format_price(r.entry_price),
            r.exit_date, format_price(r.exit_price), r.return_pct,
            r.portfolio_after as f64 / 1_000_000.0);
    }
    println!("{:-<95}", "");
    
    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    println!("\n  Final: {}M KRW | TOTAL RETURN: {:.2}%", 
        portfolio as f64 / 1_000_000.0, total_return);
    
    portfolio
}

fn get_month_name(date: i32) -> &'static str {
    match (date / 100) % 100 { 9 => "Sep", 10 => "Oct", 11 => "Nov", 12 => "Dec", _ => "???" }
}

fn format_price(n: i64) -> String {
    if n >= 1000 { format!("{:.1}K", n as f64 / 1000.0) } else { n.to_string() }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = get_data_dir();
    let mut provider = ParquetDataProvider::new(&data_dir);
    let pairs = get_sector_pairs();
    
    println!("\n{}", "=".repeat(95));
    println!("  LEADER-FOLLOWER (2등주) STRATEGY COMPARISON");
    println!("  Baseline to beat: +615.07%");
    println!("{}", "=".repeat(95));
    
    let mut all_results: Vec<(&str, i64)> = Vec::new();
    
    let r1 = run_strategy(&mut provider, &pairs, 
        "Strategy 1: BASELINE - Leader Day 1",
        |pair, _, _| (&pair.leader, &[]),
        |leader_bars, _| 0
    ).await;
    all_results.push(("Baseline Leader D1", r1));
    
    let r2 = run_strategy(&mut provider, &pairs,
        "Strategy 2: Leader with Confirmation (wait for +5% then enter next day)",
        |pair, leader_bars, _| (&pair.leader, leader_bars),
        |leader_bars, selected| {
            find_confirmation_entry(leader_bars, 0.05).unwrap_or(0).min(selected.len().saturating_sub(1))
        }
    ).await;
    all_results.push(("Leader +5% Confirm", r2));
    
    let r3 = run_strategy(&mut provider, &pairs,
        "Strategy 3: 2등주 After Leader Confirms (+5%)",
        |pair, _, follower_bars| (&pair.follower, follower_bars),
        |leader_bars, selected| {
            find_confirmation_entry(leader_bars, 0.05).unwrap_or(0).min(selected.len().saturating_sub(1))
        }
    ).await;
    all_results.push(("2등주 After Confirm", r3));
    
    let r4 = run_strategy(&mut provider, &pairs,
        "Strategy 4: Best Dip Entry - Leader (wait for -2% dip)",
        |pair, leader_bars, _| (&pair.leader, leader_bars),
        |_, selected| find_best_entry_day(selected).unwrap_or(0)
    ).await;
    all_results.push(("Leader Dip Entry", r4));
    
    let r5 = run_strategy(&mut provider, &pairs,
        "Strategy 5: 2등주 Day 1 (Pure follower play)",
        |pair, _, follower_bars| (&pair.follower, follower_bars),
        |_, _| 0
    ).await;
    all_results.push(("2등주 Day 1", r5));
    
    let r6 = run_strategy(&mut provider, &pairs,
        "Strategy 6: Dynamic Switch - Start Leader, Switch to 2등주 at +20%",
        |pair, leader_bars, follower_bars| {
            if leader_bars.len() < 5 { return (&pair.leader, leader_bars); }
            let first_open = leader_bars[0].open as f64;
            for (i, bar) in leader_bars.iter().enumerate() {
                let gain = (bar.high as f64 - first_open) / first_open;
                if gain >= 0.20 && i < leader_bars.len() - 5 {
                    return (&pair.follower, follower_bars);
                }
            }
            (&pair.leader, leader_bars)
        },
        |_, _| 0
    ).await;
    all_results.push(("Dynamic Switch +20%", r6));
    
    println!("\n{}", "=".repeat(95));
    println!("  FINAL COMPARISON");
    println!("{}", "=".repeat(95));
    println!("\n  | {:^25} | {:^15} | {:^15} | {:^10} |", "Strategy", "Final Value", "Return", "vs Base");
    println!("  {:-<75}", "");
    
    let baseline_value = 715_065_443i64;
    for (name, value) in &all_results {
        let ret = (*value as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
        let vs_base = ret - 615.07;
        let indicator = if vs_base > 0.0 { "✓" } else { "✗" };
        println!("  | {:^25} | {:>13.1}M | {:>13.2}% | {:>+9.1}% {} |",
            name, *value as f64 / 1_000_000.0, ret, vs_base, indicator);
    }
    println!("  {:-<75}", "");
    
    let best = all_results.iter().max_by_key(|(_, v)| *v).unwrap();
    let best_return = (best.1 as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    
    if best.1 > baseline_value {
        println!("\n  🎉 NEW WINNER: {} with {:.2}% (beat baseline by {:.2}%)", 
            best.0, best_return, best_return - 615.07);
    } else {
        println!("\n  Baseline still wins at +615.07%");
        println!("  Best alternative: {} at {:.2}%", best.0, best_return);
    }
    
    Ok(())
}
