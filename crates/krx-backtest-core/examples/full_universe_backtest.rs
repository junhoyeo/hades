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

use chrono::{Datelike, NaiveDate, Weekday};
use krx_data::{DataProvider, ParquetDataProvider, Symbol, OHLCV};
use krx_market::calendar::KrxCalendar;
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
    if let Ok(content) = fs::read_to_string(&metadata_path) {
        if let Ok(metadata) = serde_json::from_str::<SyncMetadata>(&content) {
            return metadata
                .symbols
                .into_iter()
                .map(|(k, v)| (k, v.name))
                .collect();
        }
    }
    HashMap::new()
}

// =============================================================================
// CONSTANTS
// =============================================================================

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;

const WEEKLY_LOOKBACK_DAYS: usize = 5;
const MONTHLY_LOOKBACK_DAYS: usize = 20;

const BASKET_SIZE: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarketFilter {
    All,
    KospiOnly,
    KosdaqOnly,
}

impl MarketFilter {
    fn matches(&self, symbol: &str) -> bool {
        match self {
            MarketFilter::All => true,
            MarketFilter::KospiOnly => symbol.starts_with('0'),
            MarketFilter::KosdaqOnly => !symbol.starts_with('0'),
        }
    }

    fn name(&self) -> &'static str {
        match self {
            MarketFilter::All => "ALL",
            MarketFilter::KospiOnly => "KOSPI",
            MarketFilter::KosdaqOnly => "KOSDAQ",
        }
    }
}

// =============================================================================
// FILTER PRESETS
// =============================================================================

/// Filter preset type for universe selection
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FilterPreset {
    Conservative,
    Moderate,
    Aggressive,
}

impl FilterPreset {
    fn name(&self) -> &'static str {
        match self {
            FilterPreset::Conservative => "Conservative",
            FilterPreset::Moderate => "Moderate",
            FilterPreset::Aggressive => "Aggressive",
        }
    }

    fn all() -> Vec<FilterPreset> {
        vec![
            FilterPreset::Conservative,
            FilterPreset::Moderate,
            FilterPreset::Aggressive,
        ]
    }
}

/// Filter criteria for stock universe selection
#[derive(Debug, Clone)]
struct StockFilter {
    /// Filter preset name
    pub preset: FilterPreset,
    /// Minimum average daily volume (shares) over lookback period
    pub min_avg_volume: i64,
    /// Minimum average daily trading value (KRW) over lookback period
    pub min_avg_value: i64,
    /// Minimum stock price (KRW) - avoids penny stocks (동전주)
    pub min_price: i64,
    /// Minimum activity ratio - must trade on this fraction of days
    pub min_activity_ratio: f64,
    /// Lookback days for calculating metrics
    pub lookback_days: usize,
}

impl StockFilter {
    /// Conservative filter: High liquidity, established stocks only
    fn conservative() -> Self {
        Self {
            preset: FilterPreset::Conservative,
            min_avg_volume: 500_000,           // 500K shares minimum
            min_avg_value: 5_000_000_000,      // 50억원 minimum
            min_price: 10_000,                 // 10,000원 minimum
            min_activity_ratio: 0.90,          // 90% of days must have trading
            lookback_days: 20,
        }
    }

    /// Moderate filter: Balance between liquidity and universe size
    fn moderate() -> Self {
        Self {
            preset: FilterPreset::Moderate,
            min_avg_volume: 100_000,           // 100K shares minimum
            min_avg_value: 1_000_000_000,      // 10억원 minimum
            min_price: 5_000,                  // 5,000원 minimum
            min_activity_ratio: 0.80,          // 80% of days must have trading
            lookback_days: 20,
        }
    }

    /// Aggressive filter: Maximum universe, minimal filtering
    fn aggressive() -> Self {
        Self {
            preset: FilterPreset::Aggressive,
            min_avg_volume: 50_000,            // 50K shares minimum
            min_avg_value: 500_000_000,        // 5억원 minimum
            min_price: 1_000,                  // 1,000원 minimum
            min_activity_ratio: 0.70,          // 70% of days must have trading
            lookback_days: 20,
        }
    }

    fn from_preset(preset: FilterPreset) -> Self {
        match preset {
            FilterPreset::Conservative => Self::conservative(),
            FilterPreset::Moderate => Self::moderate(),
            FilterPreset::Aggressive => Self::aggressive(),
        }
    }
}

// =============================================================================
// ROTATION PERIODS
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RotationPeriod {
    Weekly,
    Monthly,
}

impl RotationPeriod {
    fn name(&self) -> &'static str {
        match self {
            RotationPeriod::Weekly => "Weekly",
            RotationPeriod::Monthly => "Monthly",
        }
    }

    fn all() -> Vec<RotationPeriod> {
        vec![RotationPeriod::Weekly, RotationPeriod::Monthly]
    }

    fn lookback_days(&self) -> usize {
        match self {
            RotationPeriod::Weekly => WEEKLY_LOOKBACK_DAYS,
            RotationPeriod::Monthly => MONTHLY_LOOKBACK_DAYS,
        }
    }
}

// =============================================================================
// SELECTION METHODS
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SelectionMethod {
    Momentum,
    VolumeBreakout,
    Random,
}

impl SelectionMethod {
    fn name(&self) -> &'static str {
        match self {
            SelectionMethod::Momentum => "Momentum",
            SelectionMethod::VolumeBreakout => "VolumeBreak",
            SelectionMethod::Random => "Random",
        }
    }

    fn all() -> Vec<SelectionMethod> {
        vec![
            SelectionMethod::Momentum,
            SelectionMethod::VolumeBreakout,
            SelectionMethod::Random,
        ]
    }
}

// =============================================================================
// ENTRY METHODS
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EntryMethod {
    Day1,
    GapDown,
}

impl EntryMethod {
    fn name(&self) -> &'static str {
        match self {
            EntryMethod::Day1 => "Day1",
            EntryMethod::GapDown => "GapDown",
        }
    }

    fn all() -> Vec<EntryMethod> {
        vec![EntryMethod::Day1, EntryMethod::GapDown]
    }
}

// =============================================================================
// PERIOD DEFINITION
// =============================================================================

#[derive(Debug, Clone)]
struct Period {
    label: String,
    start_date: i32,
    end_date: i32,
}

// =============================================================================
// BACKTEST RESULT
// =============================================================================

#[derive(Debug, Clone)]
struct BacktestResult {
    filter_preset: FilterPreset,
    rotation: RotationPeriod,
    selection: SelectionMethod,
    entry: EntryMethod,
    total_return: f64,
    final_value: i64,
    num_trades: usize,
    avg_stocks_passed: f64,
}

#[derive(Debug, Clone)]
struct TradeLog {
    period_label: String,
    symbol: String,
    momentum_or_volume_signal: f64,
    entry_date: i32,
    entry_price: i64,
    exit_date: i32,
    exit_price: i64,
    shares: i64,
    return_pct: f64,
    portfolio_before: i64,
    portfolio_after: i64,
    stocks_in_universe: usize,
}

// =============================================================================
// UTILITY FUNCTIONS
// =============================================================================

fn get_data_dir() -> PathBuf {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data_dir = crate_root.join("../../data/ohlcv");
    if data_dir.exists() {
        data_dir
    } else {
        PathBuf::from("./data/ohlcv")
    }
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

fn first_trading_day_in_range(calendar: &KrxCalendar, start: i32, end: i32) -> i32 {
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

fn last_trading_day_in_range(calendar: &KrxCalendar, start: i32, end: i32) -> i32 {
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

/// Generate weekly periods from Sep 1 to Dec 29, 2025
fn generate_weekly_periods() -> Vec<Period> {
    let calendar = KrxCalendar::load_2025();
    let mut periods = Vec::new();

    let mut current = match i32_to_date(20250901) {
        Some(d) => d,
        None => return periods,
    };
    let end = match i32_to_date(20251229) {
        Some(d) => d,
        None => return periods,
    };

    let mut week_num = 1;

    while current <= end {
        // Find next Monday
        let week_start = if current.weekday() == Weekday::Mon {
            current
        } else {
            let days_since_monday = current.weekday().num_days_from_monday();
            current + chrono::Duration::days((7 - days_since_monday) as i64)
        };

        if week_start > end {
            break;
        }

        let week_end = week_start + chrono::Duration::days(4); // Friday
        let actual_end = if week_end > end { end } else { week_end };

        let start_i32 = date_to_i32(week_start);
        let end_i32 = date_to_i32(actual_end);

        if calendar.is_trading_day(start_i32) || calendar.is_trading_day(end_i32) {
            periods.push(Period {
                label: format!("W{:02}", week_num),
                start_date: start_i32,
                end_date: end_i32,
            });
            week_num += 1;
        }

        current = week_start + chrono::Duration::days(7);
    }

    periods
}

/// Generate monthly periods for Sep, Oct, Nov, Dec 2025
fn generate_monthly_periods() -> Vec<Period> {
    vec![
        Period {
            label: "Sep".to_string(),
            start_date: 20250901,
            end_date: 20250930,
        },
        Period {
            label: "Oct".to_string(),
            start_date: 20251001,
            end_date: 20251031,
        },
        Period {
            label: "Nov".to_string(),
            start_date: 20251101,
            end_date: 20251130,
        },
        Period {
            label: "Dec".to_string(),
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}

// =============================================================================
// FILTERING LOGIC
// =============================================================================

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
        .map(|b| (b.close * b.volume) / 1000) // Divide by 1000 to avoid overflow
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

/// Filter universe based on criteria, return symbols that pass
fn filter_universe(
    universe: &[String],
    filter: &StockFilter,
    selection_date: i32,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Vec<String> {
    let mut passed = Vec::new();

    for symbol in universe {
        let metrics = calculate_stock_metrics(symbol, selection_date, filter.lookback_days, all_data);

        if let Some((avg_vol, avg_val, price, activity, data_days)) = metrics {
            // Check all criteria
            if data_days >= filter.lookback_days / 2
                && avg_vol >= filter.min_avg_volume
                && avg_val >= filter.min_avg_value
                && price >= filter.min_price
                && activity >= filter.min_activity_ratio
            {
                passed.push(symbol.clone());
            }
        }
    }

    passed
}

// =============================================================================
// SELECTION LOGIC
// =============================================================================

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

fn calculate_volume_breakout(bars: &[OHLCV], lookback: usize) -> Option<f64> {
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

fn select_stock(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<String> {
    select_stock_with_signal(method, universe, selection_date, lookback_days, all_data)
        .map(|(s, _)| s)
}

fn select_stock_with_signal(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Option<(String, f64)> {
    if universe.is_empty() {
        return None;
    }

    match method {
        SelectionMethod::Momentum => {
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(mom) = calculate_momentum(&hist, lookback_days) {
                    if best.is_none() || mom > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), mom));
                    }
                }
            }
            best
        }
        SelectionMethod::VolumeBreakout => {
            let mut best: Option<(String, f64)> = None;
            for symbol in universe {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if let Some(ratio) = calculate_volume_breakout(&hist, lookback_days) {
                    if best.is_none() || ratio > best.as_ref().unwrap().1 {
                        best = Some((symbol.clone(), ratio));
                    }
                }
            }
            best
        }
        SelectionMethod::Random => {
            let seed = selection_date as usize;
            let idx = seed % universe.len();
            Some((universe[idx].clone(), 0.0))
        }
    }
}

fn select_top_k_stocks(
    method: SelectionMethod,
    universe: &[String],
    selection_date: i32,
    lookback_days: usize,
    all_data: &HashMap<String, Vec<OHLCV>>,
    k: usize,
) -> Vec<(String, f64)> {
    if universe.is_empty() || k == 0 {
        return Vec::new();
    }

    match method {
        SelectionMethod::Momentum => {
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_momentum(&hist, lookback_days).map(|m| (symbol.clone(), m))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::VolumeBreakout => {
            let mut scored: Vec<(String, f64)> = universe
                .iter()
                .filter_map(|symbol| {
                    let hist = get_historical_data(all_data, symbol, selection_date);
                    calculate_volume_breakout(&hist, lookback_days).map(|v| (symbol.clone(), v))
                })
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            scored
        }
        SelectionMethod::Random => {
            let seed = selection_date as usize;
            let mut indices: Vec<usize> = (0..universe.len()).collect();
            for i in 0..k.min(universe.len()) {
                let j = (seed + i * 7919) % (universe.len() - i) + i;
                indices.swap(i, j);
            }
            indices
                .into_iter()
                .take(k)
                .map(|i| (universe[i].clone(), 0.0))
                .collect()
        }
    }
}

// =============================================================================
// ENTRY LOGIC
// =============================================================================

fn get_entry_day(method: EntryMethod, bars: &[OHLCV]) -> usize {
    match method {
        EntryMethod::Day1 => 0,
        EntryMethod::GapDown => {
            // Wait for 2% gap down from previous close
            for i in 1..bars.len() {
                let prev_close = bars[i - 1].close as f64;
                let today_open = bars[i].open as f64;
                if today_open < prev_close * 0.98 {
                    return i;
                }
            }
            // Fallback to day 2 if no gap down
            2.min(bars.len().saturating_sub(1))
        }
    }
}

// =============================================================================
// TRADE EXECUTION
// =============================================================================

fn calculate_costs(notional: i64, is_sell: bool) -> i64 {
    let commission = (notional as f64 * COMMISSION_RATE).round() as i64;
    let tax = if is_sell {
        (notional as f64 * TAX_RATE).round() as i64
    } else {
        0
    };
    commission + tax
}

struct TradeExecution {
    entry_date: i32,
    entry_price: i64,
    exit_date: i32,
    exit_price: i64,
    shares: i64,
    new_value: i64,
    return_pct: f64,
}

fn execute_trade(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
) -> Option<(i64, f64)> {
    execute_trade_detailed(bars, entry_idx, capital).map(|t| (t.new_value, t.return_pct))
}

fn execute_trade_detailed(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
) -> Option<TradeExecution> {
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

    Some(TradeExecution {
        entry_date: entry_bar.date,
        entry_price,
        exit_date: exit_bar.date,
        exit_price,
        shares,
        new_value,
        return_pct,
    })
}

// =============================================================================
// BACKTEST ENGINE
// =============================================================================

fn run_backtest(
    filter_preset: FilterPreset,
    rotation: RotationPeriod,
    selection: SelectionMethod,
    entry: EntryMethod,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> BacktestResult {
    let calendar = KrxCalendar::load_2025();
    let filter = StockFilter::from_preset(filter_preset);
    let lookback_days = rotation.lookback_days();

    let periods = match rotation {
        RotationPeriod::Weekly => generate_weekly_periods(),
        RotationPeriod::Monthly => generate_monthly_periods(),
    };

    let mut portfolio = INITIAL_CAPITAL;
    let mut num_trades = 0;
    let mut total_stocks_passed = 0usize;
    let mut period_count = 0usize;

    for period in &periods {
        let selection_date = first_trading_day_in_range(&calendar, period.start_date, period.end_date);
        let end_date = last_trading_day_in_range(&calendar, period.start_date, period.end_date);

        let filtered = filter_universe(universe, &filter, selection_date, all_data);
        total_stocks_passed += filtered.len();
        period_count += 1;

        if filtered.is_empty() {
            continue;
        }

        let selected = select_top_k_stocks(selection, &filtered, selection_date, lookback_days, all_data, BASKET_SIZE);
        let actual_k = selected.len();
        
        if actual_k == 0 {
            continue;
        }

        let capital_per_stock = portfolio / actual_k as i64;
        let mut period_end_value = 0i64;
        let mut period_trades = 0;

        for (symbol, _signal) in &selected {
            let period_bars: Vec<OHLCV> = all_data
                .get(symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if period_bars.is_empty() {
                period_end_value += capital_per_stock;
                continue;
            }

            let entry_idx = get_entry_day(entry, &period_bars);

            if let Some((new_value, _)) = execute_trade(&period_bars, entry_idx, capital_per_stock) {
                period_end_value += new_value;
                period_trades += 1;
            } else {
                period_end_value += capital_per_stock;
            }
        }

        portfolio = period_end_value;
        num_trades += period_trades;
    }

    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;
    let avg_stocks_passed = if period_count > 0 {
        total_stocks_passed as f64 / period_count as f64
    } else {
        0.0
    };

    BacktestResult {
        filter_preset,
        rotation,
        selection,
        entry,
        total_return,
        final_value: portfolio,
        num_trades,
        avg_stocks_passed,
    }
}

fn run_detailed_backtest(
    filter_preset: FilterPreset,
    rotation: RotationPeriod,
    selection: SelectionMethod,
    entry: EntryMethod,
    universe: &[String],
    all_data: &HashMap<String, Vec<OHLCV>>,
) -> Vec<TradeLog> {
    let calendar = KrxCalendar::load_2025();
    let filter = StockFilter::from_preset(filter_preset);
    let lookback_days = rotation.lookback_days();

    let periods = match rotation {
        RotationPeriod::Weekly => generate_weekly_periods(),
        RotationPeriod::Monthly => generate_monthly_periods(),
    };

    let mut portfolio = INITIAL_CAPITAL;
    let mut trade_logs: Vec<TradeLog> = Vec::new();

    for period in &periods {
        let selection_date = first_trading_day_in_range(&calendar, period.start_date, period.end_date);
        let end_date = last_trading_day_in_range(&calendar, period.start_date, period.end_date);

        let filtered = filter_universe(universe, &filter, selection_date, all_data);
        let stocks_count = filtered.len();

        if filtered.is_empty() {
            continue;
        }

        let selected = select_top_k_stocks(selection, &filtered, selection_date, lookback_days, all_data, BASKET_SIZE);
        let actual_k = selected.len();
        
        if actual_k == 0 {
            continue;
        }

        let capital_per_stock = portfolio / actual_k as i64;
        let portfolio_before = portfolio;
        let mut period_end_value = 0i64;

        for (symbol, signal_value) in &selected {
            let period_bars: Vec<OHLCV> = all_data
                .get(symbol)
                .map(|bars| {
                    bars.iter()
                        .filter(|b| b.date >= selection_date && b.date <= end_date)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if period_bars.is_empty() {
                period_end_value += capital_per_stock;
                continue;
            }

            let entry_idx = get_entry_day(entry, &period_bars);

            if let Some(exec) = execute_trade_detailed(&period_bars, entry_idx, capital_per_stock) {
                period_end_value += exec.new_value;

                trade_logs.push(TradeLog {
                    period_label: period.label.clone(),
                    symbol: symbol.clone(),
                    momentum_or_volume_signal: signal_value * 100.0,
                    entry_date: exec.entry_date,
                    entry_price: exec.entry_price,
                    exit_date: exec.exit_date,
                    exit_price: exec.exit_price,
                    shares: exec.shares,
                    return_pct: exec.return_pct,
                    portfolio_before: capital_per_stock,
                    portfolio_after: exec.new_value,
                    stocks_in_universe: stocks_count,
                });
            } else {
                period_end_value += capital_per_stock;
            }
        }

        portfolio = period_end_value;
    }

    trade_logs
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

fn print_detailed_markdown(trade_logs: &[TradeLog], strategy_name: &str, stock_names: &HashMap<String, String>) {
    println!("\n# {} - 상세 거래 내역 ({}종목 동일비중)", strategy_name, BASKET_SIZE);
    println!();
    println!("| 기간 | 종목 | 시그널(%) | 매수일 | 매수가 | 매도일 | 매도가 | 수량 | 수익률(%) | 배분자산 |");
    println!("|:----:|:-----|----------:|:------:|-------:|:------:|-------:|-----:|----------:|---------:|");
    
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
        println!("- **시작 자산**: {} ({}종목 × {} 동일배분)", format_krw(initial_capital), BASKET_SIZE, format_krw(initial_capital / BASKET_SIZE as i64));
        println!("- **최종 자산**: {}", format_krw(final_value));
        println!("- **총 수익률**: {:>+.2}%", total_return);
        println!("- **총 거래 횟수**: {}회", trade_logs.len());
        
        let wins = trade_logs.iter().filter(|t| t.return_pct > 0.0).count();
        let losses = trade_logs.iter().filter(|t| t.return_pct < 0.0).count();
        let win_rate = wins as f64 / trade_logs.len() as f64 * 100.0;
        println!("- **승률**: {:.1}% ({}/{})", win_rate, wins, trade_logs.len());
        
        let avg_win = trade_logs.iter()
            .filter(|t| t.return_pct > 0.0)
            .map(|t| t.return_pct)
            .sum::<f64>() / wins.max(1) as f64;
        let avg_loss = trade_logs.iter()
            .filter(|t| t.return_pct < 0.0)
            .map(|t| t.return_pct.abs())
            .sum::<f64>() / losses.max(1) as f64;
        
        println!("- **평균 수익 (승)**: {:>+.2}%", avg_win);
        println!("- **평균 손실 (패)**: {:>-.2}%", avg_loss);
        
        let best = trade_logs.iter().max_by(|a, b| a.return_pct.partial_cmp(&b.return_pct).unwrap()).unwrap();
        let worst = trade_logs.iter().min_by(|a, b| a.return_pct.partial_cmp(&b.return_pct).unwrap()).unwrap();
        println!("- **최고 수익**: {} ({}) {:>+.2}%", format_stock_name(&best.symbol, stock_names), best.period_label, best.return_pct);
        println!("- **최대 손실**: {} ({}) {:>+.2}%", format_stock_name(&worst.symbol, stock_names), worst.period_label, worst.return_pct);
        
        let unique_periods: std::collections::HashSet<&String> = trade_logs.iter().map(|t| &t.period_label).collect();
        println!("- **거래 기간 수**: {}개", unique_periods.len());
        println!("- **기간당 평균 종목수**: {:.1}개", trade_logs.len() as f64 / unique_periods.len() as f64);
    }
}

// =============================================================================
// MAIN
// =============================================================================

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
    println!("After {} filter: {} symbols", market_filter.name(), universe_size);

    // Load all data
    println!("\nLoading OHLCV data for {} symbols (this may take a moment)...", universe_size);
    let mut provider = ParquetDataProvider::new(&data_dir);
    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();
    let mut loaded_count = 0;
    let mut failed_count = 0;

    for symbol_str in &universe {
        let symbol = Symbol::new(symbol_str);
        if provider.load_symbol(&symbol).await.is_ok() {
            // Load from July 2025 for lookback data through Dec 2025
            if let Ok(bars) = provider.get_ohlcv(&symbol, 20250701, 20251231).await {
                if !bars.is_empty() {
                    all_data.insert(symbol_str.clone(), bars);
                    loaded_count += 1;
                }
            }
        } else {
            failed_count += 1;
        }

        // Progress indicator
        if (loaded_count + failed_count) % 500 == 0 {
            println!("  Progress: {}/{} symbols processed...", loaded_count + failed_count, universe_size);
        }
    }

    println!("\nLoaded {} symbols with valid data ({} failed/empty)", loaded_count, failed_count);

    // Get list of loaded symbols
    let loaded_universe: Vec<String> = all_data.keys().cloned().collect();

    println!("\n{}", "=".repeat(100));
    println!("  FULL UNIVERSE BACKTEST - {} {} STOCKS", loaded_universe.len(), market_filter.name());
    println!("{}", "=".repeat(100));
    println!();
    println!("  Test Matrix: {} filters × {} rotations × {} selections × {} entries = {} combinations",
        FilterPreset::all().len(),
        RotationPeriod::all().len(),
        SelectionMethod::all().len(),
        EntryMethod::all().len(),
        FilterPreset::all().len() * RotationPeriod::all().len() * SelectionMethod::all().len() * EntryMethod::all().len()
    );
    println!();

    // Run all backtests
    println!("  Running all strategy combinations...\n");
    let mut all_results: Vec<BacktestResult> = Vec::new();

    for filter_preset in FilterPreset::all() {
        for rotation in RotationPeriod::all() {
            for selection in SelectionMethod::all() {
                for entry in EntryMethod::all() {
                    let result = run_backtest(
                        filter_preset,
                        rotation,
                        selection,
                        entry,
                        &loaded_universe,
                        &all_data,
                    );
                    all_results.push(result);
                }
            }
        }
    }

    // ==========================================================================
    // FILTER COMPARISON
    // ==========================================================================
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
            .filter(|r| r.rotation == RotationPeriod::Weekly && r.selection != SelectionMethod::Random)
            .max_by(|a, b| a.total_return.partial_cmp(&b.total_return).unwrap())
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let monthly_best = preset_results
            .iter()
            .filter(|r| r.rotation == RotationPeriod::Monthly && r.selection != SelectionMethod::Random)
            .max_by(|a, b| a.total_return.partial_cmp(&b.total_return).unwrap())
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let weekly_random = preset_results
            .iter()
            .find(|r| r.rotation == RotationPeriod::Weekly && r.selection == SelectionMethod::Random && r.entry == EntryMethod::Day1)
            .map(|r| r.total_return)
            .unwrap_or(0.0);

        let monthly_random = preset_results
            .iter()
            .find(|r| r.rotation == RotationPeriod::Monthly && r.selection == SelectionMethod::Random && r.entry == EntryMethod::Day1)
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

    // ==========================================================================
    // BEST STRATEGIES BY CONFIGURATION
    // ==========================================================================
    println!("\n{}", "=".repeat(100));
    println!("  BEST STRATEGIES BY CONFIGURATION");
    println!("{}", "-".repeat(100));
    println!(
        "  | {:^12} | {:^8} | {:^12} | {:^8} | {:^10} | {:^13} |",
        "Filter", "Rotation", "Selection", "Entry", "Return", "Stocks Passed"
    );
    println!("{}", "-".repeat(100));

    // Sort by return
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

    // ==========================================================================
    // SUMMARY STATISTICS
    // ==========================================================================
    println!("\n{}", "=".repeat(100));
    println!("  SUMMARY STATISTICS");
    println!("{}", "=".repeat(100));

    let best_overall = sorted_results.first().unwrap();
    let worst_overall = sorted_results.last().unwrap();

    let random_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::Random)
        .collect();
    let avg_random = random_results.iter().map(|r| r.total_return).sum::<f64>() / random_results.len() as f64;

    let momentum_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::Momentum)
        .collect();
    let avg_momentum = momentum_results.iter().map(|r| r.total_return).sum::<f64>() / momentum_results.len() as f64;

    let volume_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.selection == SelectionMethod::VolumeBreakout)
        .collect();
    let avg_volume = volume_results.iter().map(|r| r.total_return).sum::<f64>() / volume_results.len() as f64;

    println!();
    println!("  BEST STRATEGY:");
    println!("    {} {} {} {} → {:>+.2}%",
        best_overall.filter_preset.name(),
        best_overall.rotation.name(),
        best_overall.selection.name(),
        best_overall.entry.name(),
        best_overall.total_return
    );
    println!();
    println!("  WORST STRATEGY:");
    println!("    {} {} {} {} → {:>+.2}%",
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
    let non_random_count = all_results.iter().filter(|r| r.selection != SelectionMethod::Random).count();

    println!("  Strategies beating random average: {}/{}", beats_random, non_random_count);

    // Weekly vs Monthly comparison
    let weekly_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.rotation == RotationPeriod::Weekly)
        .collect();
    let monthly_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.rotation == RotationPeriod::Monthly)
        .collect();

    let avg_weekly = weekly_results.iter().map(|r| r.total_return).sum::<f64>() / weekly_results.len() as f64;
    let avg_monthly = monthly_results.iter().map(|r| r.total_return).sum::<f64>() / monthly_results.len() as f64;

    println!();
    println!("  WEEKLY vs MONTHLY ROTATION:");
    println!("    Weekly average:  {:>+.2}%", avg_weekly);
    println!("    Monthly average: {:>+.2}%", avg_monthly);

    // Day1 vs GapDown comparison
    let day1_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.entry == EntryMethod::Day1)
        .collect();
    let gapdown_results: Vec<&BacktestResult> = all_results
        .iter()
        .filter(|r| r.entry == EntryMethod::GapDown)
        .collect();

    let avg_day1 = day1_results.iter().map(|r| r.total_return).sum::<f64>() / day1_results.len() as f64;
    let avg_gapdown = gapdown_results.iter().map(|r| r.total_return).sum::<f64>() / gapdown_results.len() as f64;

    println!();
    println!("  DAY1 vs GAPDOWN ENTRY:");
    println!("    Day1 average:    {:>+.2}%", avg_day1);
    println!("    GapDown average: {:>+.2}%", avg_gapdown);

    // ==========================================================================
    // KEY INSIGHTS
    // ==========================================================================
    println!("\n{}", "=".repeat(100));
    println!("  KEY INSIGHTS");
    println!("{}", "=".repeat(100));
    println!();

    // Filter insights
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
    println!("    Conservative (high liquidity): {:>+.2}%", conservative_avg);
    println!("    Moderate (balanced):           {:>+.2}%", moderate_avg);
    println!("    Aggressive (max universe):     {:>+.2}%", aggressive_avg);
    println!();

    if avg_momentum > avg_random {
        println!("  ✓ Momentum selection adds {:>+.2}% alpha over random", avg_momentum - avg_random);
    } else {
        println!("  ✗ Momentum selection underperforms random by {:.2}%", avg_random - avg_momentum);
    }

    if avg_volume > avg_random {
        println!("  ✓ Volume breakout adds {:>+.2}% alpha over random", avg_volume - avg_random);
    } else {
        println!("  ✗ Volume breakout underperforms random by {:.2}%", avg_random - avg_volume);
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

    println!("    Conservative filter: ~{:.0} stocks/period", conservative_stocks);
    println!("    Aggressive filter:   ~{:.0} stocks/period", aggressive_stocks);

    println!("\n{}", "=".repeat(100));

    println!("\n\n");
    println!("{}", "=".repeat(100));
    println!("  DETAILED TRADE LOG FOR BEST STRATEGY");
    println!("{}", "=".repeat(100));

    let filtered_results: Vec<&BacktestResult> = if let Some(rot) = rotation_filter {
        sorted_results.iter().filter(|r| r.rotation == rot).collect()
    } else {
        sorted_results.iter().collect()
    };

    if let Some(best) = filtered_results.first() {
        let trade_logs = run_detailed_backtest(
            best.filter_preset,
            best.rotation,
            best.selection,
            best.entry,
            &loaded_universe,
            &all_data,
        );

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

    #[test]
    fn test_filter_presets() {
        let conservative = StockFilter::conservative();
        let moderate = StockFilter::moderate();
        let aggressive = StockFilter::aggressive();

        // Conservative should be stricter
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
        // Should have roughly 17 weeks from Sep to Dec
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
        // 115/100 - 1 = 0.15
        assert!((mom - 0.15).abs() < 0.01);
    }

    #[test]
    fn test_calculate_volume_breakout() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 105, 1000),
            OHLCV::new(20250102, 105, 115, 100, 110, 1000),
            OHLCV::new(20250103, 110, 120, 105, 115, 3000), // 3x volume
        ];

        let ratio = calculate_volume_breakout(&bars, 3).unwrap();
        // 3000 / avg(1000,1000,3000) = 3000 / 1666.67 ≈ 1.8
        assert!(ratio > 1.5 && ratio < 2.0);
    }

    #[test]
    fn test_entry_methods() {
        let bars = vec![
            OHLCV::new(20250101, 100, 110, 95, 100, 1000),
            OHLCV::new(20250102, 99, 105, 94, 98, 1000),  // 1% gap down
            OHLCV::new(20250103, 95, 100, 90, 96, 1000),  // 3% gap down (> 2%)
            OHLCV::new(20250104, 96, 102, 94, 100, 1000),
        ];

        // Day1 should return 0
        assert_eq!(get_entry_day(EntryMethod::Day1, &bars), 0);

        // GapDown should return index 2 (first day with > 2% gap down)
        assert_eq!(get_entry_day(EntryMethod::GapDown, &bars), 2);
    }

    #[test]
    fn test_costs_calculation() {
        let notional = 10_000_000; // 1천만원

        // Buy: only commission
        let buy_cost = calculate_costs(notional, false);
        assert_eq!(buy_cost, 5_000); // 0.05%

        // Sell: commission + tax
        let sell_cost = calculate_costs(notional, true);
        assert_eq!(sell_cost, 20_000); // 0.05% + 0.15%
    }
}
