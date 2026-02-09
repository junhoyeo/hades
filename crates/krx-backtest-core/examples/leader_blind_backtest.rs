//! Leader-Blind Backtest - Unbiased Strategy Testing (WEEKLY ROTATION)
//! Run: `cargo run --example leader_blind_backtest --release`
//!
//! This version tests WEEKLY rotation instead of monthly rotation.
//! ~17 weekly periods from Sep 1 to Dec 29, 2025.
//!
//! ## Enhancements:
//! 1. **Conditional Rebalancing (Hold Logic)**: Only switch stocks if new signal is
//!    significantly better than current holding's signal (threshold-based).
//! 2. **Systematic Stock Universe Selection**: Filter stocks by liquidity, value,
//!    price, and activity metrics before each period.

#![allow(dead_code)]

use chrono::{Datelike, NaiveDate, Weekday};
use krx_data::{DataProvider, OHLCV, ParquetDataProvider, Symbol};
use krx_market::calendar::KrxCalendar;
use std::collections::HashMap;
use std::path::PathBuf;

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;
const ORACLE_RETURN: f64 = 615.07;
// Adjusted lookback for weekly trading (shorter lookback for faster signals)
const LOOKBACK_DAYS: usize = 5;

// =============================================================================
// ENHANCEMENT 1: CONDITIONAL REBALANCING (HOLD LOGIC)
// =============================================================================

/// Decision on whether to switch to a new stock or hold current
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RebalanceDecision {
    Hold,   // Keep current stock
    Switch, // Switch to new stock
}

/// Determines whether to rebalance based on signal strength comparison.
///
/// Only switches if the new stock's signal is significantly better than
/// the current stock's signal, controlled by the threshold parameter.
///
/// # Arguments
/// * `current_stock` - Symbol of currently held stock
/// * `current_signal` - Current stock's signal strength
/// * `best_stock` - Symbol of best available stock
/// * `best_signal` - Best stock's signal strength
/// * `threshold` - Minimum improvement required (e.g., 0.5 = 50% better)
///
/// # Returns
/// * `RebalanceDecision::Hold` if should keep current stock
/// * `RebalanceDecision::Switch` if should switch to new stock
fn should_rebalance(
    current_stock: &str,
    current_signal: f64,
    best_stock: &str,
    best_signal: f64,
    threshold: f64,
) -> RebalanceDecision {
    // If already holding the best stock, hold
    if current_stock == best_stock {
        return RebalanceDecision::Hold;
    }

    // For momentum-like signals (higher is better):
    // Only switch if new stock's signal is significantly better
    // Handle case where current_signal is zero or negative
    let improvement_ratio = if current_signal.abs() > 1e-10 {
        (best_signal - current_signal) / current_signal.abs()
    } else {
        // If current signal is ~0, any positive signal is better
        if best_signal > current_signal {
            f64::MAX
        } else {
            0.0
        }
    };

    if improvement_ratio > threshold {
        RebalanceDecision::Switch
    } else {
        RebalanceDecision::Hold
    }
}

// =============================================================================
// ENHANCEMENT 2: SYSTEMATIC STOCK UNIVERSE SELECTION
// =============================================================================

/// Filter criteria for stock universe selection
#[derive(Debug, Clone)]
struct StockFilter {
    /// Minimum average daily volume (shares) over lookback period
    pub min_avg_volume: i64,
    /// Minimum average daily trading value (KRW) over lookback period
    pub min_avg_value: i64,
    /// Minimum stock price (KRW) - avoids penny stocks (동전주)
    pub min_price: i64,
    /// Minimum activity ratio - must trade on this fraction of days (e.g., 0.8 = 80%)
    pub min_activity_ratio: f64,
    /// Lookback days for calculating metrics
    pub lookback_days: usize,
}

impl Default for StockFilter {
    fn default() -> Self {
        Self {
            min_avg_volume: 100_000,      // 100K shares minimum
            min_avg_value: 1_000_000_000, // 1 billion KRW (10억원) minimum
            min_price: 5_000,             // 5,000 KRW minimum (avoid 동전주)
            min_activity_ratio: 0.80,     // 80% of days must have trading
            lookback_days: 20,            // 20-day lookback for metrics
        }
    }
}

/// Reason why a stock failed filtering
#[derive(Debug, Clone)]
enum FilterFailReason {
    LowVolume(i64),          // Average volume below threshold
    LowValue(i64),           // Average trading value below threshold
    LowPrice(i64),           // Current price below threshold
    LowActivity(f64),        // Activity ratio below threshold
    InsufficientData(usize), // Not enough historical data
}

/// Result of filtering a single stock
#[derive(Debug, Clone)]
struct FilterResult {
    pub symbol: String,
    pub stock_name: String,
    pub passed: bool,
    pub fail_reason: Option<FilterFailReason>,
    pub avg_volume: i64,
    pub avg_value: i64,
    pub last_price: i64,
    pub activity_ratio: f64,
}

/// Calculate filtering metrics for a stock at a given date
fn calculate_stock_metrics(
    symbol: &str,
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(i64, i64, i64, f64, usize)> {
    let hist = all_data.get(symbol)?;
    let bars: Vec<&OHLCV> = hist.iter().filter(|b| b.date < selection_date).collect();

    if bars.is_empty() {
        return None;
    }

    // Get the most recent bars up to lookback_days
    let start_idx = bars.len().saturating_sub(lookback_days);
    let recent_bars = &bars[start_idx..];

    if recent_bars.is_empty() {
        return None;
    }

    // Calculate average volume
    let avg_volume = recent_bars.iter().map(|b| b.volume).sum::<i64>() / recent_bars.len() as i64;

    // Calculate average trading value (close * volume as proxy)
    let avg_value = recent_bars
        .iter()
        .map(|b| b.close * b.volume / 1000) // Divide by 1000 to avoid overflow
        .sum::<i64>()
        * 1000
        / recent_bars.len() as i64;

    // Get last price
    let last_price = recent_bars.last()?.close;

    // Calculate activity ratio (days with volume > 0)
    let active_days = recent_bars.iter().filter(|b| b.volume > 0).count();
    let activity_ratio = active_days as f64 / recent_bars.len() as f64;

    Some((
        avg_volume,
        avg_value,
        last_price,
        activity_ratio,
        recent_bars.len(),
    ))
}

/// Filter the universe of stocks based on criteria
fn filter_universe_by_criteria(
    universe: &[String],
    filter: &StockFilter,
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
    sector_map: &HashMap<String, (Sector, &'static str)>,
) -> (Vec<String>, Vec<FilterResult>) {
    let mut passed_symbols = Vec::new();
    let mut all_results = Vec::new();

    for symbol in universe {
        let stock_name = sector_map
            .get(symbol)
            .map(|(_, name)| *name)
            .unwrap_or("Unknown");

        let metrics =
            calculate_stock_metrics(symbol, selection_date, filter.lookback_days, all_data);

        let result = match metrics {
            None => FilterResult {
                symbol: symbol.clone(),
                stock_name: stock_name.to_string(),
                passed: false,
                fail_reason: Some(FilterFailReason::InsufficientData(0)),
                avg_volume: 0,
                avg_value: 0,
                last_price: 0,
                activity_ratio: 0.0,
            },
            Some((avg_vol, avg_val, price, activity, data_days)) => {
                // Check each criterion
                let fail_reason = if data_days < filter.lookback_days / 2 {
                    Some(FilterFailReason::InsufficientData(data_days))
                } else if avg_vol < filter.min_avg_volume {
                    Some(FilterFailReason::LowVolume(avg_vol))
                } else if avg_val < filter.min_avg_value {
                    Some(FilterFailReason::LowValue(avg_val))
                } else if price < filter.min_price {
                    Some(FilterFailReason::LowPrice(price))
                } else if activity < filter.min_activity_ratio {
                    Some(FilterFailReason::LowActivity(activity))
                } else {
                    None
                };

                let passed = fail_reason.is_none();

                FilterResult {
                    symbol: symbol.clone(),
                    stock_name: stock_name.to_string(),
                    passed,
                    fail_reason,
                    avg_volume: avg_vol,
                    avg_value: avg_val,
                    last_price: price,
                    activity_ratio: activity,
                }
            }
        };

        if result.passed {
            passed_symbols.push(symbol.clone());
        }
        all_results.push(result);
    }

    (passed_symbols, all_results)
}

#[derive(Debug, Clone)]
struct TradeResult {
    period: String,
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
    if data_dir.exists() {
        data_dir
    } else {
        PathBuf::from("./data/ohlcv")
    }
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

fn date_to_i32(date: NaiveDate) -> i32 {
    date.year() * 10000 + date.month() as i32 * 100 + date.day() as i32
}

fn i32_to_date(yyyymmdd: i32) -> Option<NaiveDate> {
    let year = yyyymmdd / 10000;
    let month = (yyyymmdd / 100) % 100;
    let day = yyyymmdd % 100;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32)
}

fn generate_weekly_periods(start_date: i32, end_date: i32) -> Vec<(i32, i32, String)> {
    let calendar = KrxCalendar::load_2025();
    let mut periods = Vec::new();

    let mut current = match i32_to_date(start_date) {
        Some(d) => d,
        None => return periods,
    };
    let end = match i32_to_date(end_date) {
        Some(d) => d,
        None => return periods,
    };

    let mut week_num = 1;

    while current <= end {
        let week_start = if current.weekday() == Weekday::Mon {
            current
        } else {
            let days_since_monday = current.weekday().num_days_from_monday();
            current + chrono::Duration::days((7 - days_since_monday) as i64)
        };

        if week_start > end {
            break;
        }

        let week_end = week_start + chrono::Duration::days(4);
        let actual_end = if week_end > end { end } else { week_end };

        let start_i32 = date_to_i32(week_start);
        let end_i32 = date_to_i32(actual_end);

        if calendar.is_trading_day(start_i32) || calendar.is_trading_day(end_i32) {
            let week_label = format!("W{:02}", week_num);
            periods.push((start_i32, end_i32, week_label));
            week_num += 1;
        }

        current = week_start + chrono::Duration::days(7);
    }

    periods
}

fn first_trading_day_in_range(start: i32, end: i32) -> i32 {
    let calendar = KrxCalendar::load_2025();
    let mut current = start;
    while current <= end {
        if calendar.is_trading_day(current) {
            return current;
        }
        if let Some(d) = i32_to_date(current) {
            current = date_to_i32(d + chrono::Duration::days(1));
        } else {
            break;
        }
    }
    start
}

fn last_trading_day_in_range(start: i32, end: i32) -> i32 {
    let calendar = KrxCalendar::load_2025();
    let mut current = end;
    while current >= start {
        if calendar.is_trading_day(current) {
            return current;
        }
        if let Some(d) = i32_to_date(current) {
            current = date_to_i32(d - chrono::Duration::days(1));
        } else {
            break;
        }
    }
    end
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
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 31,
    };
    year * 10000 + (month as i32) * 100 + last_day
}

fn assert_no_look_ahead(data: &[OHLCV], selection_date: i32, context: &str) {
    if data.is_empty() {
        return;
    }
    let max_date = data.iter().map(|b| b.date).max().unwrap_or(0);
    assert!(
        max_date < selection_date,
        "LOOK-AHEAD BIAS DETECTED in {}! Selection date: {}, max data date: {}",
        context,
        selection_date,
        max_date
    );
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

fn calculate_return(bars: &[OHLCV], lookback: usize) -> Option<f64> {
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

fn calculate_volume_ratio(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }
    let avg_vol: f64 = recent.iter().map(|b| b.volume as f64).sum::<f64>() / recent.len() as f64;
    let last_vol = recent.last()?.volume as f64;
    if avg_vol == 0.0 {
        return None;
    }
    Some(last_vol / avg_vol)
}

fn calculate_oversold_ratio(bars: &[OHLCV], lookback: usize) -> Option<f64> {
    if bars.len() < lookback {
        return None;
    }
    let recent = &bars[bars.len().saturating_sub(lookback)..];
    if recent.is_empty() {
        return None;
    }
    let max_high = recent.iter().map(|b| b.high).max()? as f64;
    let last_close = recent.last()?.close as f64;
    if max_high == 0.0 {
        return None;
    }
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

        if let Some(ret) = calculate_return(&hist, LOOKBACK_DAYS)
            && (best.is_none() || ret > best.as_ref().unwrap().1)
        {
            best = Some((symbol.clone(), ret));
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

        if let Some(ratio) = calculate_volume_ratio(&hist, LOOKBACK_DAYS)
            && (best.is_none() || ratio > best.as_ref().unwrap().1)
        {
            best = Some((symbol.clone(), ratio));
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

        if let Some(oversold) = calculate_oversold_ratio(&hist, LOOKBACK_DAYS)
            && (best.is_none() || oversold < best.as_ref().unwrap().1)
        {
            best = Some((symbol.clone(), oversold));
        }
    }

    best.map(|(s, o)| (s, format!("MR {:.1}%", o * 100.0)))
}

fn select_random(
    universe: &[String],
    selection_date: i32,
    _all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, String)> {
    if universe.is_empty() {
        return None;
    }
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
        SelectionMethod::RelativeStrength => {
            select_by_relative_strength(universe, selection_date, all_data)
        }
        SelectionMethod::MeanReversion => {
            select_by_mean_reversion(universe, selection_date, all_data)
        }
        SelectionMethod::Random => select_random(universe, selection_date, all_data),
    }
}

fn get_all_signals(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> HashMap<String, f64> {
    let mut signals = HashMap::new();

    for symbol in universe {
        let hist = get_historical_data(all_data, symbol, selection_date);
        if hist.is_empty() {
            continue;
        }

        let signal = match method {
            SelectionMethod::Momentum | SelectionMethod::RelativeStrength => {
                calculate_return(&hist, LOOKBACK_DAYS)
            }
            SelectionMethod::Volume => calculate_volume_ratio(&hist, LOOKBACK_DAYS),
            SelectionMethod::MeanReversion => {
                calculate_oversold_ratio(&hist, LOOKBACK_DAYS).map(|r| -r)
            }
            SelectionMethod::Random => Some((selection_date as usize % 100) as f64 / 100.0),
        };

        if let Some(s) = signal {
            signals.insert(symbol.clone(), s);
        }
    }

    signals
}

fn find_best_from_signals(signals: &HashMap<String, f64>) -> Option<(String, f64)> {
    signals
        .iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(s, v)| (s.clone(), *v))
}

#[derive(Debug, Clone)]
struct HoldBacktestResult {
    strategy_name: String,
    selection_method: String,
    threshold: f64,
    final_value: i64,
    total_return: f64,
    num_trades: usize,
    num_holds: usize,
    trades: Vec<TradeResult>,
}

fn run_hold_strategy_backtest(
    selection: SelectionMethod,
    entry: EntryMethod,
    threshold: f64,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
    sector_map: &HashMap<String, (Sector, &'static str)>,
) -> HoldBacktestResult {
    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();
    let mut current_stock: Option<String> = None;
    let mut num_holds = 0;

    let weekly_periods = generate_weekly_periods(20250901, 20251229);

    for (week_start, week_end, week_label) in weekly_periods {
        let selection_date = first_trading_day_in_range(week_start, week_end);
        let end_date = last_trading_day_in_range(week_start, week_end);

        let signals = get_all_signals(selection, universe, selection_date, all_data);
        let best_result = find_best_from_signals(&signals);

        let selected_symbol = if let Some((best_stock, best_signal)) = best_result {
            if let Some(ref current) = current_stock {
                let current_signal = signals.get(current).copied().unwrap_or(f64::NEG_INFINITY);
                let decision =
                    should_rebalance(current, current_signal, &best_stock, best_signal, threshold);

                match decision {
                    RebalanceDecision::Hold => {
                        num_holds += 1;
                        current.clone()
                    }
                    RebalanceDecision::Switch => best_stock,
                }
            } else {
                best_stock
            }
        } else {
            continue;
        };

        let week_bars: Vec<OHLCV> = all_data
            .get(&selected_symbol)
            .map(|bars| {
                bars.iter()
                    .filter(|b| b.date >= selection_date && b.date <= end_date)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        if week_bars.is_empty() {
            continue;
        }

        let entry_idx = get_entry_day(entry, &week_bars);

        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
            execute_trade(&week_bars, entry_idx, portfolio)
        {
            let (_, stock_name) = sector_map
                .get(&selected_symbol)
                .cloned()
                .unwrap_or((Sector::Other, "Unknown"));

            let signals_val = get_all_signals(selection, universe, selection_date, all_data);
            let reason = format!(
                "{} {:.1}%",
                selection.name(),
                signals_val.get(&selected_symbol).unwrap_or(&0.0) * 100.0
            );

            trades.push(TradeResult {
                period: week_label.clone(),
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
            current_stock = Some(selected_symbol);
        }
    }

    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;

    HoldBacktestResult {
        strategy_name: format!(
            "{} + {} (hold {})",
            selection.name(),
            entry.name(),
            threshold
        ),
        selection_method: selection.name().to_string(),
        threshold,
        final_value: portfolio,
        total_return,
        num_trades: trades.len(),
        num_holds,
        trades,
    }
}

fn run_filtered_universe_backtest(
    selection: SelectionMethod,
    entry: EntryMethod,
    filter: &StockFilter,
    base_universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
    sector_map: &HashMap<String, (Sector, &'static str)>,
) -> (BacktestResult, Vec<(String, Vec<FilterResult>)>) {
    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();
    let mut period_filters: Vec<(String, Vec<FilterResult>)> = Vec::new();

    let weekly_periods = generate_weekly_periods(20250901, 20251229);

    for (week_start, week_end, week_label) in weekly_periods {
        let selection_date = first_trading_day_in_range(week_start, week_end);
        let end_date = last_trading_day_in_range(week_start, week_end);

        let (filtered_universe, filter_results) = filter_universe_by_criteria(
            base_universe,
            filter,
            selection_date,
            all_data,
            sector_map,
        );

        period_filters.push((week_label.clone(), filter_results));

        if filtered_universe.is_empty() {
            continue;
        }

        let selection_result =
            select_stock(selection, &filtered_universe, selection_date, all_data);

        if let Some((selected_symbol, reason)) = selection_result {
            let week_bars: Vec<OHLCV> = all_data
                .get(&selected_symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if week_bars.is_empty() {
                continue;
            }

            let entry_idx = get_entry_day(entry, &week_bars);

            if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
                execute_trade(&week_bars, entry_idx, portfolio)
            {
                let (_, stock_name) = sector_map
                    .get(&selected_symbol)
                    .cloned()
                    .unwrap_or((Sector::Other, "Unknown"));

                trades.push(TradeResult {
                    period: week_label.clone(),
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

    let result = BacktestResult {
        strategy_name: format!("{} + {} (filtered)", selection.name(), entry.name()),
        selection_method: selection.name().to_string(),
        entry_method: entry.name().to_string(),
        final_value: portfolio,
        total_return,
        trades,
    };

    (result, period_filters)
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
    if bars.len() < 3 {
        return Some(0);
    }
    for i in 2..bars.len() {
        if i >= 3 && bars[i - 1].close > bars[i - 2].close && bars[i - 2].close > bars[i - 3].close
        {
            return Some(i);
        }
    }
    Some(0)
}

fn entry_pullback_from_high(
    threshold: f64,
    lookback: usize,
    fallback_day: usize,
) -> impl Fn(&[OHLCV]) -> Option<usize> {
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
    let tax = if is_sell {
        (notional as f64 * TAX_RATE).round() as i64
    } else {
        0
    };
    commission + tax
}

fn execute_trade(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
) -> Option<(i32, i64, i32, i64, i64, f64)> {
    if entry_idx >= bars.len() || bars.is_empty() {
        return None;
    }

    let entry_bar = &bars[entry_idx];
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

    Some((
        entry_bar.date,
        entry_price,
        exit_bar.date,
        exit_price,
        new_value,
        return_pct,
    ))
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

    let weekly_periods = generate_weekly_periods(20250901, 20251229);

    for (week_start, week_end, week_label) in weekly_periods {
        let selection_date = first_trading_day_in_range(week_start, week_end);
        let end_date = last_trading_day_in_range(week_start, week_end);

        let selection_result = select_stock(selection, universe, selection_date, all_data);

        if let Some((selected_symbol, reason)) = selection_result {
            let week_bars: Vec<OHLCV> = all_data
                .get(&selected_symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if week_bars.is_empty() {
                continue;
            }

            let entry_idx = get_entry_day(entry, &week_bars);

            if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
                execute_trade(&week_bars, entry_idx, portfolio)
            {
                let (_, stock_name) = sector_map
                    .get(&selected_symbol)
                    .cloned()
                    .unwrap_or((Sector::Other, "Unknown"));

                trades.push(TradeResult {
                    period: week_label.clone(),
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

        let month_bars: Vec<OHLCV> = all_data
            .get(symbol)
            .map(|bars| {
                bars.iter()
                    .filter(|b| b.date >= selection_date && b.date <= end_date)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        if month_bars.is_empty() {
            continue;
        }

        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
            execute_trade(&month_bars, 0, portfolio)
        {
            let (_, stock_name) = sector_map
                .get(symbol)
                .cloned()
                .unwrap_or((Sector::Other, "Unknown"));

            trades.push(TradeResult {
                period: month_name.to_string(),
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
        strategy_name: "Oracle (Monthly Baseline)".to_string(),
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
    println!("  LEADER-BLIND BACKTEST - WEEKLY ROTATION");
    println!(
        "  Testing {} selection methods x {} entry methods = {} strategies",
        SelectionMethod::all().len(),
        EntryMethod::all().len(),
        SelectionMethod::all().len() * EntryMethod::all().len()
    );
    println!("  Periods: ~17 weeks (Sep 1 - Dec 29, 2025)");
    println!("  Selection lookback: {} days", LOOKBACK_DAYS);
    println!(
        "  Oracle baseline (monthly, perfect hindsight): +{:.2}%",
        ORACLE_RETURN
    );
    println!("{}", "=".repeat(100));

    println!(
        "\nLoading data for {} tradeable stocks + benchmark...",
        universe.len()
    );
    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();

    for symbol in &universe {
        let sym = Symbol::new(symbol);
        if provider.load_symbol(&sym).await.is_ok()
            && let Ok(bars) = provider.get_ohlcv(&sym, 20250701, 20251231).await
        {
            println!("  {} loaded: {} bars", symbol, bars.len());
            all_data.insert(symbol.clone(), bars);
        }
    }

    let bench_sym = Symbol::new(&benchmark);
    if provider.load_symbol(&bench_sym).await.is_ok()
        && let Ok(bars) = provider.get_ohlcv(&bench_sym, 20250701, 20251231).await
    {
        println!("  {} (benchmark) loaded: {} bars", benchmark, bars.len());
        all_data.insert(benchmark.clone(), bars);
    }

    println!("\n  Total: {} symbols loaded", all_data.len());

    println!("\n{}", "-".repeat(100));
    println!("  Running all strategy combinations...");
    println!("{}", "-".repeat(100));

    let mut all_results: Vec<BacktestResult> = Vec::new();

    for selection in SelectionMethod::all() {
        for entry in EntryMethod::all() {
            let result = run_strategy_backtest(selection, entry, &universe, &all_data, &sector_map);
            all_results.push(result);
        }
    }

    let oracle_result = run_oracle_backtest(&all_data, &sector_map);

    let random_result = all_results
        .iter()
        .find(|r| r.selection_method == "Random" && r.entry_method == "Day1")
        .cloned();
    let random_return = random_result
        .as_ref()
        .map(|r| r.total_return)
        .unwrap_or(0.0);

    all_results.sort_by(|a, b| b.total_return.partial_cmp(&a.total_return).unwrap());

    println!("\n{}", "=".repeat(100));
    println!("  WEEKLY ROTATION BACKTEST RESULTS (NO LOOK-AHEAD BIAS)");
    println!("{}", "=".repeat(100));
    println!();
    println!(
        "  {:^20} {:^10} {:>12} {:>12} {:>12} {:^40}",
        "Selection", "Entry", "Return", "vs Oracle", "vs Random", "Selected Stocks"
    );
    println!(
        "  {:-<20} {:-<10} {:-<12} {:-<12} {:-<12} {:-<40}",
        "", "", "", "", "", ""
    );

    for result in &all_results {
        let vs_oracle = result.total_return - oracle_result.total_return;
        let vs_random = result.total_return - random_return;

        let stock_path: String = result
            .trades
            .iter()
            .map(|t| t.stock_name.clone())
            .collect::<Vec<_>>()
            .join(" -> ");

        println!(
            "  {:^20} {:^10} {:>+11.2}% {:>+11.2}% {:>+11.2}%   {}",
            result.selection_method,
            result.entry_method,
            result.total_return,
            vs_oracle,
            vs_random,
            stock_path
        );
    }

    println!(
        "  {:-<20} {:-<10} {:-<12} {:-<12} {:-<12} {:-<40}",
        "", "", "", "", "", ""
    );
    let oracle_stocks: String = oracle_result
        .trades
        .iter()
        .map(|t| t.stock_name.clone())
        .collect::<Vec<_>>()
        .join(" -> ");
    println!(
        "  {:^20} {:^10} {:>+11.2}% {:>12} {:>12}   {}",
        "ORACLE", "Day1", oracle_result.total_return, "---", "---", oracle_stocks
    );

    println!("\n{}", "=".repeat(100));
    println!("  SUMMARY");
    println!("{}", "=".repeat(100));

    let best = &all_results[0];
    let worst = &all_results[all_results.len() - 1];

    println!();
    println!(
        "  Oracle (perfect hindsight):     {:>+10.2}%",
        oracle_result.total_return
    );
    println!(
        "  Best honest strategy:           {:>+10.2}%  ({} + {})",
        best.total_return, best.selection_method, best.entry_method
    );
    println!(
        "  Worst honest strategy:          {:>+10.2}%  ({} + {})",
        worst.total_return, worst.selection_method, worst.entry_method
    );
    println!(
        "  Random baseline:                {:>+10.2}%",
        random_return
    );
    println!();
    println!(
        "  Cost of not knowing the future: {:>+10.2}% (Oracle - Best)",
        oracle_result.total_return - best.total_return
    );
    println!(
        "  Selection alpha of best:        {:>+10.2}% (Best - Random)",
        best.total_return - random_return
    );

    let beats_random = all_results
        .iter()
        .filter(|r| r.total_return > random_return)
        .count();
    let beats_oracle = all_results
        .iter()
        .filter(|r| r.total_return > oracle_result.total_return)
        .count();

    println!();
    println!("  Strategies beating random:      {}/25", beats_random);
    println!("  Strategies beating oracle:      {}/25", beats_oracle);

    println!("\n{}", "=".repeat(100));
    println!("  TOP 5 STRATEGIES - DETAILED TRADES (Weekly)");
    println!("{}", "=".repeat(100));

    for (rank, result) in all_results.iter().take(5).enumerate() {
        println!(
            "\n  #{} {} - Return: {:.2}%",
            rank + 1,
            result.strategy_name,
            result.total_return
        );
        println!("  {:-<80}", "");
        println!(
            "  {:^6} {:^12} {:^12} {:^10} {:^10} {:^10}",
            "Week", "Stock", "Reason", "Entry", "Exit", "Return"
        );
        println!("  {:-<80}", "");

        for trade in &result.trades {
            println!(
                "  {:^6} {:^12} {:^12} {:^10} {:^10} {:>+9.1}%",
                trade.period,
                trade.stock_name,
                &trade.selection_reason[..trade.selection_reason.len().min(12)],
                trade.entry_date,
                trade.exit_date,
                trade.return_pct
            );
        }
        println!(
            "  Final Value: {:.1}M KRW",
            result.final_value as f64 / 1_000_000.0
        );
    }

    println!("\n{}", "=".repeat(100));
    println!("  KEY INSIGHTS - WEEKLY vs MONTHLY ROTATION");
    println!("{}", "=".repeat(100));
    println!();

    println!("  Weekly rotation with {}-day lookback:", LOOKBACK_DAYS);
    println!("  - More frequent trades (~17 weeks vs 4 months)");
    println!("  - Shorter holding periods (5 days vs ~20 days)");
    println!("  - Higher transaction costs due to more trades");
    println!();

    if beats_oracle > 0 {
        println!(
            "  SURPRISING: {} strategies beat the Monthly Oracle!",
            beats_oracle
        );
        println!("  Weekly rebalancing captured intra-month opportunities.");
    } else {
        println!("  No weekly strategy beat the Monthly Oracle.");
        println!("  Monthly holding periods captured larger moves.");
    }

    if best.total_return > random_return * 1.5 {
        println!("  The best weekly strategy significantly outperformed random selection.");
        println!(
            "  Short-term signals ({}-day lookback) provide meaningful edge.",
            LOOKBACK_DAYS
        );
    } else if best.total_return > random_return {
        println!("  The best weekly strategy modestly outperformed random selection.");
        println!("  Short-term signal value is limited.");
    } else {
        println!("  Even the best weekly strategy couldn't reliably beat random selection.");
        println!("  Short-term signals had limited predictive value.");
    }

    println!();
    println!(
        "  Gap between Monthly Oracle (+{:.2}%) and Best Weekly: {:.2}%",
        oracle_result.total_return,
        oracle_result.total_return - best.total_return
    );
    println!("  This represents the cost of weekly vs monthly holding periods.");

    println!("\n{}", "=".repeat(100));
    println!("  UNIVERSE FILTERING ANALYSIS");
    println!("{}", "=".repeat(100));

    let filter = StockFilter::default();
    println!("\n  Filter Criteria:");
    println!(
        "    Min Avg Volume: {:>12} shares/day",
        filter.min_avg_volume
    );
    println!(
        "    Min Avg Value:  {:>12} KRW/day ({}억원)",
        filter.min_avg_value,
        filter.min_avg_value / 100_000_000
    );
    println!("    Min Price:      {:>12} KRW", filter.min_price);
    println!(
        "    Min Activity:   {:>12.0}%",
        filter.min_activity_ratio * 100.0
    );
    println!("    Lookback Days:  {:>12}", filter.lookback_days);

    let (filtered_result, period_filters) = run_filtered_universe_backtest(
        SelectionMethod::Momentum,
        EntryMethod::Day1,
        &filter,
        &universe,
        &all_data,
        &sector_map,
    );

    println!("\n  Filtering Results by Week:");
    println!("  {:-<90}", "");

    for (week_label, filter_results) in &period_filters[..3.min(period_filters.len())] {
        let passed: Vec<_> = filter_results.iter().filter(|r| r.passed).collect();
        let failed: Vec<_> = filter_results.iter().filter(|r| !r.passed).collect();

        println!(
            "\n  {} (passed: {}/{}):",
            week_label,
            passed.len(),
            filter_results.len()
        );

        if !passed.is_empty() {
            let passed_names: Vec<_> = passed.iter().map(|r| r.stock_name.as_str()).collect();
            println!("    Passed: {}", passed_names.join(", "));
        }

        let by_reason: HashMap<&str, Vec<&FilterResult>> =
            failed.iter().fold(HashMap::new(), |mut acc, r| {
                let reason = match &r.fail_reason {
                    Some(FilterFailReason::LowVolume(_)) => "Low Volume",
                    Some(FilterFailReason::LowValue(_)) => "Low Value",
                    Some(FilterFailReason::LowPrice(_)) => "Low Price",
                    Some(FilterFailReason::LowActivity(_)) => "Low Activity",
                    Some(FilterFailReason::InsufficientData(_)) => "No Data",
                    None => "Unknown",
                };
                acc.entry(reason).or_default().push(r);
                acc
            });

        for (reason, stocks) in by_reason {
            let names: Vec<_> = stocks.iter().map(|r| r.stock_name.as_str()).collect();
            println!("    Failed ({}): {}", reason, names.join(", "));
        }
    }

    println!("\n  Filtered vs Unfiltered (Momentum + Day1):");
    let unfiltered_momentum = all_results
        .iter()
        .find(|r| r.selection_method == "Momentum" && r.entry_method == "Day1")
        .map(|r| r.total_return)
        .unwrap_or(0.0);

    println!("    Unfiltered Universe: {:>+10.2}%", unfiltered_momentum);
    println!(
        "    Filtered Universe:   {:>+10.2}%",
        filtered_result.total_return
    );
    println!(
        "    Difference:          {:>+10.2}%",
        filtered_result.total_return - unfiltered_momentum
    );

    println!("\n{}", "=".repeat(100));
    println!("  CONDITIONAL REBALANCING RESULTS");
    println!("{}", "=".repeat(100));

    let thresholds = vec![0.0, 0.25, 0.5, 1.0];
    let test_methods = vec![SelectionMethod::Momentum, SelectionMethod::Volume];

    println!("\n  Testing hold logic with different thresholds:");
    println!("  (Threshold 0.0 = always switch, higher = only switch if signal much better)");
    println!();
    println!(
        "  {:^15} {:^10} {:^8} {:^8} {:^12} {:^15}",
        "Strategy", "Threshold", "Trades", "Holds", "Return", "vs Always-Switch"
    );
    println!(
        "  {:-<15} {:-<10} {:-<8} {:-<8} {:-<12} {:-<15}",
        "", "", "", "", "", ""
    );

    for method in &test_methods {
        let base_result = run_hold_strategy_backtest(
            *method,
            EntryMethod::Day1,
            0.0,
            &universe,
            &all_data,
            &sector_map,
        );
        let base_return = base_result.total_return;

        for &threshold in &thresholds {
            let result = run_hold_strategy_backtest(
                *method,
                EntryMethod::Day1,
                threshold,
                &universe,
                &all_data,
                &sector_map,
            );

            let vs_always_switch = result.total_return - base_return;

            println!(
                "  {:^15} {:^10.2} {:^8} {:^8} {:>+11.2}% {:>+14.2}%",
                method.name(),
                threshold,
                result.num_trades,
                result.num_holds,
                result.total_return,
                vs_always_switch
            );
        }
        println!();
    }

    let mut best_hold_results: Vec<HoldBacktestResult> = Vec::new();
    for method in &test_methods {
        for &t in &thresholds {
            let result = run_hold_strategy_backtest(
                *method,
                EntryMethod::Day1,
                t,
                &universe,
                &all_data,
                &sector_map,
            );
            best_hold_results.push(result);
        }
    }

    let best_hold = best_hold_results
        .iter()
        .max_by(|a, b| a.total_return.partial_cmp(&b.total_return).unwrap())
        .unwrap();

    println!(
        "  Best Hold Strategy: {} with threshold {:.2}",
        best_hold.selection_method, best_hold.threshold
    );
    println!("    Return: {:>+10.2}%", best_hold.total_return);
    println!(
        "    Trades: {}, Holds: {}",
        best_hold.num_trades, best_hold.num_holds
    );

    println!("\n{}", "=".repeat(100));
    println!("  COMBINED: FILTERED UNIVERSE + HOLD LOGIC");
    println!("{}", "=".repeat(100));

    println!("\n  Testing best combinations:");
    println!(
        "  {:^40} {:>12} {:>12}",
        "Configuration", "Return", "Trades"
    );
    println!("  {:-<40} {:-<12} {:-<12}", "", "", "");

    let unfiltered_always = run_hold_strategy_backtest(
        SelectionMethod::Momentum,
        EntryMethod::Day1,
        0.0,
        &universe,
        &all_data,
        &sector_map,
    );
    println!(
        "  {:^40} {:>+11.2}% {:>12}",
        "Unfiltered + Always Switch", unfiltered_always.total_return, unfiltered_always.num_trades
    );

    let unfiltered_hold = run_hold_strategy_backtest(
        SelectionMethod::Momentum,
        EntryMethod::Day1,
        0.5,
        &universe,
        &all_data,
        &sector_map,
    );
    println!(
        "  {:^40} {:>+11.2}% {:>12}",
        "Unfiltered + Hold (0.5)", unfiltered_hold.total_return, unfiltered_hold.num_trades
    );

    let (filtered_always, _) = run_filtered_universe_backtest(
        SelectionMethod::Momentum,
        EntryMethod::Day1,
        &filter,
        &universe,
        &all_data,
        &sector_map,
    );
    println!(
        "  {:^40} {:>+11.2}% {:>12}",
        "Filtered + Always Switch",
        filtered_always.total_return,
        filtered_always.trades.len()
    );

    println!("\n{}", "=".repeat(100));
    println!("  SUMMARY OF ENHANCEMENTS");
    println!("{}", "=".repeat(100));
    println!();
    println!("  1. CONDITIONAL REBALANCING (HOLD LOGIC):");
    println!(
        "     - Reduces unnecessary trades by only switching when signal improves significantly"
    );
    println!("     - Best threshold found: {:.2}", best_hold.threshold);
    println!(
        "     - Trade reduction: {} -> {} trades ({}% fewer)",
        unfiltered_always.num_trades,
        best_hold.num_trades,
        ((unfiltered_always.num_trades as f64 - best_hold.num_trades as f64)
            / unfiltered_always.num_trades as f64
            * 100.0) as i32
    );
    println!();
    println!("  2. SYSTEMATIC UNIVERSE FILTERING:");
    println!("     - Filters out illiquid/low-activity stocks each period");
    let avg_passed = period_filters
        .iter()
        .map(|(_, f)| f.iter().filter(|r| r.passed).count())
        .sum::<usize>() as f64
        / period_filters.len() as f64;
    println!(
        "     - Average stocks passing filter: {:.1}/{} per week",
        avg_passed,
        universe.len()
    );
    println!(
        "     - Filtered vs Unfiltered difference: {:>+.2}%",
        filtered_result.total_return - unfiltered_momentum
    );

    println!("\n{}", "=".repeat(100));

    Ok(())
}
