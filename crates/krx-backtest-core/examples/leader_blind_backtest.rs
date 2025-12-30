//! Leader-Blind Backtest - Unbiased Strategy Testing
//! Run: `cargo run --example leader_blind_backtest --release`

use std::collections::HashMap;
use std::path::PathBuf;
use krx_data::{DataProvider, ParquetDataProvider, Symbol, OHLCV};
use krx_market::calendar::KrxCalendar;

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;
const ORACLE_RETURN: f64 = 615.07;
const LOOKBACK_DAYS: usize = 20;

#[derive(Debug, Clone)]
struct TradeResult {
    month: String,
    selected_stock: String,
    stock_name: String,
    selection_reason: String,
    entry_date: i32,
    entry_price: i64,
    exit_date: i32,
    exit_price: i64,
    return_pct: f64,
}

#[derive(Debug, Clone)]
struct BacktestResult {
    strategy_name: String,
    selection_method: String,
    entry_method: String,
    final_value: i64,
    total_return: f64,
    trades: Vec<TradeResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Sector {
    Semiconductor,
    Biotech,
    Robotics,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionMethod {
    Momentum,
    Volume,
    RelativeStrength,
    MeanReversion,
    Random,
}

impl SelectionMethod {
    fn name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "Momentum",
            SelectionMethod::Volume => "Volume",
            SelectionMethod::RelativeStrength => "RelStrength",
            SelectionMethod::MeanReversion => "MeanRev",
            SelectionMethod::Random => "Random",
        }
    }
    
    fn all() -> Vec<SelectionMethod> {
        vec![
            SelectionMethod::Momentum,
            SelectionMethod::Volume,
            SelectionMethod::RelativeStrength,
            SelectionMethod::MeanReversion,
            SelectionMethod::Random,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryMethod {
    Day1,
    Day3,
    GapDown,
    TwoUpDays,
    Pullback,
}

impl EntryMethod {
    fn name(&self) -> &'static str {
        match self {
            EntryMethod::Day1 => "Day1",
            EntryMethod::Day3 => "Day3",
            EntryMethod::GapDown => "GapDown",
            EntryMethod::TwoUpDays => "2UpDays",
            EntryMethod::Pullback => "Pullback",
        }
    }
    
    fn all() -> Vec<EntryMethod> {
        vec![
            EntryMethod::Day1,
            EntryMethod::Day3,
            EntryMethod::GapDown,
            EntryMethod::TwoUpDays,
            EntryMethod::Pullback,
        ]
    }
}

fn get_data_dir() -> PathBuf {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = crate_root.join("../../data/ohlcv");
    if data_dir.exists() { data_dir } else { PathBuf::from("./data/ohlcv") }
}

fn get_sector_map() -> HashMap<String, (Sector, &'static str)> {
    let mut map = HashMap::new();
    map.insert("222800".to_string(), (Sector::Semiconductor, "심텍"));
    map.insert("000660".to_string(), (Sector::Semiconductor, "SK하이닉스"));
    map.insert("042700".to_string(), (Sector::Semiconductor, "한미반도체"));
    map.insert("240810".to_string(), (Sector::Semiconductor, "원익IPS"));
    map.insert("298380".to_string(), (Sector::Biotech, "에이비엘바이오"));
    map.insert("141080".to_string(), (Sector::Biotech, "레고켐바이오"));
    map.insert("215600".to_string(), (Sector::Biotech, "신라젠"));
    map.insert("058610".to_string(), (Sector::Robotics, "에스피지"));
    map.insert("277810".to_string(), (Sector::Robotics, "레인보우로보틱스"));
    map.insert("454910".to_string(), (Sector::Robotics, "두산로보틱스"));
    map.insert("000990".to_string(), (Sector::Other, "DB하이텍"));
    map.insert("319660".to_string(), (Sector::Other, "PSK"));
    map
}

fn get_tradeable_universe() -> Vec<String> {
    vec![
        "000660".to_string(),
        "000990".to_string(),
        "042700".to_string(),
        "058610".to_string(),
        "141080".to_string(),
        "215600".to_string(),
        "222800".to_string(),
        "240810".to_string(),
        "277810".to_string(),
        "298380".to_string(),
        "319660".to_string(),
        "454910".to_string(),
    ]
}

fn get_benchmark_symbol() -> String {
    "069500".to_string()
}

fn first_trading_day_of_month(year: i32, month: u32) -> i32 {
    let calendar = KrxCalendar::load_2025();
    let mut day = 1u32;
    
    loop {
        let date = year * 10000 + (month as i32) * 100 + (day as i32);
        if calendar.is_trading_day(date) {
            return date;
        }
        day += 1;
        if day > 31 {
            return year * 10000 + (month as i32) * 100 + 1;
        }
    }
}

fn last_day_of_month(year: i32, month: u32) -> i32 {
    let last_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) { 29 } else { 28 },
        _ => 31,
    };
    year * 10000 + (month as i32) * 100 + last_day
}

fn assert_no_look_ahead(data: &[OHLCV], selection_date: i32, context: &str) {
    if data.is_empty() { return; }
    let max_date = data.iter().map(|b| b.date).max().unwrap_or(0);
    assert!(
        max_date < selection_date,
        "LOOK-AHEAD BIAS DETECTED in {}! Selection date: {}, max data date: {}",
        context, selection_date, max_date
    );
}

fn get_historical_data(
    all_data: &HashMap<String, Vec<OHLCV>>,
    symbol: &str,
    selection_date: i32,
) -> Vec<OHLCV> {
    all_data.get(symbol)
        .map(|bars| bars.iter()
            .filter(|b| b.date < selection_date)
            .cloned()
            .collect())
        .unwrap_or_default()
}

fn calculate_return(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback { return None; }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() { return None; }
    let start_close = recent.first()?.close as f64;
    let end_close = recent.last()?.close as f64;
    if start_close == 0.0 { return None; }
    Some((end_close - start_close) / start_close)
}

fn calculate_volume_ratio(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback { return None; }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() { return None; }
    let avg_vol: f64 = recent.iter().map(|b| b.volume as f64).sum::<f64>() / recent.len() as f64;
    let last_vol = recent.last()?.volume as f64;
    if avg_vol == 0.0 { return None; }
    Some(last_vol / avg_vol)
}

fn calculate_oversold_ratio(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback { return None; }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() { return None; }
    let max_high = recent.iter().map(|b| b.high).max()? as f64;
    let last_close = recent.last()?.close as f64;
    if max_high == 0.0 { return None; }
    Some((last_close - max_high) / max_high)
}

fn select_by_momentum(
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    let mut best: Option<(String, f64)> = None;
    
    for symbol in universe {
        let hist = get_historical_data(all_data, symbol, selection_date);
        assert_no_look_ahead(&hist, selection_date, "Momentum selection");
        
        if let Some(ret) = calculate_return(&hist, LOOKBACK_DAYS) {
            if best.is_none() || ret > best.as_ref().unwrap().1 {
                best = Some((symbol.clone(), ret));
            }
        }
    }
    
    best.map(|(s, r)| (s, format!("Mom {:.1}%", r * 100.0)))
}

fn select_by_volume(
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    let mut best: Option<(String, f64)> = None;
    
    for symbol in universe {
        let hist = get_historical_data(all_data, symbol, selection_date);
        assert_no_look_ahead(&hist, selection_date, "Volume selection");
        
        if let Some(ratio) = calculate_volume_ratio(&hist, LOOKBACK_DAYS) {
            if best.is_none() || ratio > best.as_ref().unwrap().1 {
                best = Some((symbol.clone(), ratio));
            }
        }
    }
    
    best.map(|(s, r)| (s, format!("Vol {:.2}x", r)))
}

fn select_by_relative_strength(
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    let benchmark = get_benchmark_symbol();
    let bench_hist = get_historical_data(all_data, &benchmark, selection_date);
    let bench_return = calculate_return(&bench_hist, LOOKBACK_DAYS).unwrap_or(0.0);
    
    let mut best: Option<(String, f64)> = None;
    
    for symbol in universe {
        let hist = get_historical_data(all_data, symbol, selection_date);
        assert_no_look_ahead(&hist, selection_date, "RS selection");
        
        if let Some(ret) = calculate_return(&hist, LOOKBACK_DAYS) {
            let rs = ret - bench_return;
            if best.is_none() || rs > best.as_ref().unwrap().1 {
                best = Some((symbol.clone(), rs));
            }
        }
    }
    
    best.map(|(s, rs)| (s, format!("RS {:.1}%", rs * 100.0)))
}

fn select_by_mean_reversion(
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    let mut best: Option<(String, f64)> = None;
    
    for symbol in universe {
        let hist = get_historical_data(all_data, symbol, selection_date);
        assert_no_look_ahead(&hist, selection_date, "MeanRev selection");
        
        if let Some(oversold) = calculate_oversold_ratio(&hist, LOOKBACK_DAYS) {
            if best.is_none() || oversold < best.as_ref().unwrap().1 {
                best = Some((symbol.clone(), oversold));
            }
        }
    }
    
    best.map(|(s, o)| (s, format!("MR {:.1}%", o * 100.0)))
}

fn select_random(
    universe: &[String],
    selection_date: i32,
    _all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    if universe.is_empty() { return None; }
    let seed = selection_date as usize;
    let idx = seed % universe.len();
    Some((universe[idx].clone(), "Random".to_string()))
}

fn select_stock(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    match method {
        SelectionMethod::Momentum => select_by_momentum(universe, selection_date, all_data),
        SelectionMethod::Volume => select_by_volume(universe, selection_date, all_data),
        SelectionMethod::RelativeStrength => select_by_relative_strength(universe, selection_date, all_data),
        SelectionMethod::MeanReversion => select_by_mean_reversion(universe, selection_date, all_data),
        SelectionMethod::Random => select_random(universe, selection_date, all_data),
    }
}

fn entry_at_day(day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        if bars.len() > day { Some(day) } else { Some(0) }
    }
}

fn entry_gap_down(threshold: f64, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in 1..bars.len() {
            let prev_close = bars[i - 1].close as f64;
            let today_open = bars[i].open as f64;
            if today_open < prev_close * (1.0 - threshold) {
                return Some(i);
            }
        }
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

fn entry_two_up_days(bars: &[OHLCV]) -> Option<usize> {
    if bars.len() < 3 { return Some(0); }
    for i in 2..bars.len() {
        if i >= 3 && bars[i - 1].close > bars[i - 2].close && bars[i - 2].close > bars[i - 3].close {
            return Some(i);
        }
    }
    Some(0)
}

fn entry_pullback_from_high(threshold: f64, lookback: usize, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in lookback..bars.len() {
            let max_high = bars[i.saturating_sub(lookback)..i]
                .iter()
                .map(|b| b.high)
                .max()
                .unwrap_or(0) as f64;
            let today_open = bars[i].open as f64;
            if today_open < max_high * (1.0 - threshold) {
                return Some(i);
            }
        }
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

fn get_entry_day(method: EntryMethod, bars: &[OHLCV]) -> usize {
    match method {
        EntryMethod::Day1 => entry_at_day(0)(bars).unwrap_or(0),
        EntryMethod::Day3 => entry_at_day(2)(bars).unwrap_or(0),
        EntryMethod::GapDown => entry_gap_down(0.02, 2)(bars).unwrap_or(0),
        EntryMethod::TwoUpDays => entry_two_up_days(bars).unwrap_or(0),
        EntryMethod::Pullback => entry_pullback_from_high(0.03, 5, 3)(bars).unwrap_or(0),
    }
}

fn calculate_costs(notional: i64, is_sell: bool) -> i64 {
    let commission = (notional as f64 * COMMISSION_RATE).round() as i64;
    let tax = if is_sell { (notional as f64 * TAX_RATE).round() as i64 } else { 0 };
    commission + tax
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

fn run_strategy_backtest(
    selection: SelectionMethod,
    entry: EntryMethod,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
    sector_map: &HashMap<String, (Sector, &'static str)>,
) -> BacktestResult {
    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();
    
    let periods = vec![
        (2025, 9, "Sep"),
        (2025, 10, "Oct"),
        (2025, 11, "Nov"),
        (2025, 12, "Dec"),
    ];
    
    for (year, month, month_name) in periods {
        let selection_date = first_trading_day_of_month(year, month);
        let end_date = last_day_of_month(year, month);
        
        let selection_result = select_stock(selection, universe, selection_date, all_data);
        
        if let Some((selected_symbol, reason)) = selection_result {
            let month_bars: Vec<OHLCV> = all_data.get(&selected_symbol)
                .map(|bars| bars.iter()
                    .filter(|b| b.date >= selection_date && b.date <= end_date)
                    .cloned()
                    .collect())
                .unwrap_or_default();
            
            if month_bars.is_empty() { continue; }
            
            let entry_idx = get_entry_day(entry, &month_bars);
            
            if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
                execute_trade(&month_bars, entry_idx, portfolio)
            {
                let (_, stock_name) = sector_map.get(&selected_symbol)
                    .cloned()
                    .unwrap_or((Sector::Other, "Unknown"));
                
                trades.push(TradeResult {
                    month: month_name.to_string(),
                    selected_stock: selected_symbol.clone(),
                    stock_name: stock_name.to_string(),
                    selection_reason: reason,
                    entry_date,
                    entry_price,
                    exit_date,
                    exit_price,
                    return_pct,
                });
                portfolio = new_value;
            }
        }
    }
    
    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    
    BacktestResult {
        strategy_name: format!("{} + {}", selection.name(), entry.name()),
        selection_method: selection.name().to_string(),
        entry_method: entry.name().to_string(),
        final_value: portfolio,
        total_return,
        trades,
    }
}

fn run_oracle_backtest(
    all_data: &HashMap<String, Vec<OHLCV>>,
    sector_map: &HashMap<String, (Sector, &'static str)>,
) -> BacktestResult {
    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();
    
    let oracle_picks = vec![
        (2025, 9, "Sep", "222800"),
        (2025, 10, "Oct", "000660"),
        (2025, 11, "Nov", "298380"),
        (2025, 12, "Dec", "058610"),
    ];
    
    for (year, month, month_name, symbol) in oracle_picks {
        let selection_date = first_trading_day_of_month(year, month);
        let end_date = last_day_of_month(year, month);
        
        let month_bars: Vec<OHLCV> = all_data.get(symbol)
            .map(|bars| bars.iter()
                .filter(|b| b.date >= selection_date && b.date <= end_date)
                .cloned()
                .collect())
            .unwrap_or_default();
        
        if month_bars.is_empty() { continue; }
        
        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
            execute_trade(&month_bars, 0, portfolio)
        {
            let (_, stock_name) = sector_map.get(symbol)
                .cloned()
                .unwrap_or((Sector::Other, "Unknown"));
            
            trades.push(TradeResult {
                month: month_name.to_string(),
                selected_stock: symbol.to_string(),
                stock_name: stock_name.to_string(),
                selection_reason: "Oracle".to_string(),
                entry_date,
                entry_price,
                exit_date,
                exit_price,
                return_pct,
            });
            portfolio = new_value;
        }
    }
    
    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    
    BacktestResult {
        strategy_name: "Oracle (Perfect Hindsight)".to_string(),
        selection_method: "Oracle".to_string(),
        entry_method: "Day1".to_string(),
        final_value: portfolio,
        total_return,
        trades,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = get_data_dir();
    let mut provider = ParquetDataProvider::new(&data_dir);
    let sector_map = get_sector_map();
    let universe = get_tradeable_universe();
    let benchmark = get_benchmark_symbol();
    
    println!("\n{}", "=".repeat(100));
    println!("  LEADER-BLIND BACKTEST - NO LOOK-AHEAD BIAS");
    println!("  Testing {} selection methods x {} entry methods = {} strategies",
        SelectionMethod::all().len(),
        EntryMethod::all().len(),
        SelectionMethod::all().len() * EntryMethod::all().len());
    println!("  Oracle baseline (perfect hindsight): +{:.2}%", ORACLE_RETURN);
    println!("{}", "=".repeat(100));
    
    println!("\nLoading data for {} tradeable stocks + benchmark...", universe.len());
    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();
    
    for symbol in &universe {
        let sym = Symbol::new(symbol);
        if provider.load_symbol(&sym).await.is_ok() {
            if let Ok(bars) = provider.get_ohlcv(&sym, 20250701, 20251231).await {
                println!("  {} loaded: {} bars", symbol, bars.len());
                all_data.insert(symbol.clone(), bars);
            }
        }
    }
    
    let bench_sym = Symbol::new(&benchmark);
    if provider.load_symbol(&bench_sym).await.is_ok() {
        if let Ok(bars) = provider.get_ohlcv(&bench_sym, 20250701, 20251231).await {
            println!("  {} (benchmark) loaded: {} bars", benchmark, bars.len());
            all_data.insert(benchmark.clone(), bars);
        }
    }
    
    println!("\n  Total: {} symbols loaded", all_data.len());
    
    println!("\n{}", "-".repeat(100));
    println!("  Running all strategy combinations...");
    println!("{}", "-".repeat(100));
    
    let mut all_results: Vec<BacktestResult> = Vec::new();
    
    for selection in SelectionMethod::all() {
        for entry in EntryMethod::all() {
            let result = run_strategy_backtest(
                selection, entry, &universe, &all_data, &sector_map
            );
            all_results.push(result);
        }
    }
    
    let oracle_result = run_oracle_backtest(&all_data, &sector_map);
    
    let random_result = all_results.iter()
        .find(|r| r.selection_method == "Random" && r.entry_method == "Day1")
        .cloned();
    let random_return = random_result.as_ref().map(|r| r.total_return).unwrap_or(0.0);
    
    all_results.sort_by(|a, b| b.total_return.partial_cmp(&a.total_return).unwrap());
    
    println!("\n{}", "=".repeat(100));
    println!("  LEADER-BLIND BACKTEST RESULTS (NO LOOK-AHEAD BIAS)");
    println!("{}", "=".repeat(100));
    println!();
    println!("  {:^20} {:^10} {:>12} {:>12} {:>12} {:^40}",
        "Selection", "Entry", "Return", "vs Oracle", "vs Random", "Selected Stocks");
    println!("  {:-<20} {:-<10} {:-<12} {:-<12} {:-<12} {:-<40}", "", "", "", "", "", "");
    
    for result in &all_results {
        let vs_oracle = result.total_return - oracle_result.total_return;
        let vs_random = result.total_return - random_return;
        
        let stock_path: String = result.trades.iter()
            .map(|t| t.stock_name.clone())
            .collect::<Vec<_>>()
            .join(" -> ");
        
        println!("  {:^20} {:^10} {:>+11.2}% {:>+11.2}% {:>+11.2}%   {}",
            result.selection_method,
            result.entry_method,
            result.total_return,
            vs_oracle,
            vs_random,
            stock_path);
    }
    
    println!("  {:-<20} {:-<10} {:-<12} {:-<12} {:-<12} {:-<40}", "", "", "", "", "", "");
    let oracle_stocks: String = oracle_result.trades.iter()
        .map(|t| t.stock_name.clone())
        .collect::<Vec<_>>()
        .join(" -> ");
    println!("  {:^20} {:^10} {:>+11.2}% {:>12} {:>12}   {}",
        "ORACLE", "Day1", oracle_result.total_return, "---", "---", oracle_stocks);
    
    println!("\n{}", "=".repeat(100));
    println!("  SUMMARY");
    println!("{}", "=".repeat(100));
    
    let best = &all_results[0];
    let worst = &all_results[all_results.len() - 1];
    
    println!();
    println!("  Oracle (perfect hindsight):     {:>+10.2}%", oracle_result.total_return);
    println!("  Best honest strategy:           {:>+10.2}%  ({} + {})",
        best.total_return, best.selection_method, best.entry_method);
    println!("  Worst honest strategy:          {:>+10.2}%  ({} + {})",
        worst.total_return, worst.selection_method, worst.entry_method);
    println!("  Random baseline:                {:>+10.2}%", random_return);
    println!();
    println!("  Cost of not knowing the future: {:>+10.2}% (Oracle - Best)",
        oracle_result.total_return - best.total_return);
    println!("  Selection alpha of best:        {:>+10.2}% (Best - Random)",
        best.total_return - random_return);
    
    let beats_random = all_results.iter().filter(|r| r.total_return > random_return).count();
    let beats_oracle = all_results.iter().filter(|r| r.total_return > oracle_result.total_return).count();
    
    println!();
    println!("  Strategies beating random:      {}/25", beats_random);
    println!("  Strategies beating oracle:      {}/25", beats_oracle);
    
    println!("\n{}", "=".repeat(100));
    println!("  TOP 5 STRATEGIES - DETAILED TRADES");
    println!("{}", "=".repeat(100));
    
    for (rank, result) in all_results.iter().take(5).enumerate() {
        println!("\n  #{} {} - Return: {:.2}%", rank + 1, result.strategy_name, result.total_return);
        println!("  {:-<80}", "");
        println!("  {:^6} {:^12} {:^12} {:^10} {:^10} {:^10}",
            "Month", "Stock", "Reason", "Entry", "Exit", "Return");
        println!("  {:-<80}", "");
        
        for trade in &result.trades {
            println!("  {:^6} {:^12} {:^12} {:^10} {:^10} {:>+9.1}%",
                trade.month,
                trade.stock_name,
                &trade.selection_reason[..trade.selection_reason.len().min(12)],
                trade.entry_date,
                trade.exit_date,
                trade.return_pct);
        }
        println!("  Final Value: {:.1}M KRW", result.final_value as f64 / 1_000_000.0);
    }
    
    println!("\n{}", "=".repeat(100));
    println!("  KEY INSIGHTS");
    println!("{}", "=".repeat(100));
    println!();
    
    if beats_oracle > 0 {
        println!("  SURPRISING: {} strategies beat the Oracle!", beats_oracle);
        println!("  Entry timing can sometimes offset poor stock selection.");
    } else {
        println!("  No honest strategy beat the Oracle.");
        println!("  Stock selection was the primary driver of returns.");
    }
    
    if best.total_return > random_return * 1.5 {
        println!("  The best strategy significantly outperformed random selection.");
        println!("  Signal-based selection provides meaningful edge.");
    } else if best.total_return > random_return {
        println!("  The best strategy modestly outperformed random selection.");
        println!("  Some signal value exists but edge is limited.");
    } else {
        println!("  Even the best strategy couldn't reliably beat random selection.");
        println!("  Stock selection signals had limited predictive value.");
    }
    
    println!();
    println!("  The {:.0}% gap between Oracle and Best honest strategy is",
        oracle_result.total_return - best.total_return);
    println!("  the 'cost of not knowing the future' - the value of perfect information.");
    
    println!("\n{}", "=".repeat(100));
    
    Ok(())
}
