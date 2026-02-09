//! Leader-Follower (2등주) Strategy Backtest - BIAS-FREE Edition
//!
//! Implements the Korean "2등주 매매" concept with NO LOOK-AHEAD BIAS:
//! - All entry decisions use ONLY data available at that moment
//! - At Day N open: we know Days 0..N-1 fully (OHLCV), and Day N open only
//! - We NEVER use Day N's high, low, or close for Day N entry decisions
//!
//! Testing 17+ strategy variations to beat +615.07% baseline

use krx_data::{DataProvider, OHLCV, ParquetDataProvider, Symbol};
use std::collections::HashMap;
use std::path::PathBuf;

const COMMISSION_RATE: f64 = 0.0005;
const TAX_RATE: f64 = 0.0015;
const INITIAL_CAPITAL: i64 = 100_000_000;
const BASELINE_VALUE: i64 = 715_065_443; // +615.07%
const BASELINE_RETURN: f64 = 615.07;

// =============================================================================
// DATA STRUCTURES
// =============================================================================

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
#[allow(dead_code)]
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

#[derive(Debug, Clone)]
struct StrategyResult {
    name: String,
    final_value: i64,
    total_return: f64,
    trades: Vec<TradeResult>,
}

// =============================================================================
// HELPER FUNCTIONS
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

fn get_sector_pairs() -> Vec<SectorPair> {
    vec![
        SectorPair {
            leader: StockInfo {
                symbol: "222800".into(),
                name: "심텍".into(),
            },
            follower: StockInfo {
                symbol: "042700".into(),
                name: "한미반도체".into(),
            },
            start_date: 20250901,
            end_date: 20250930,
        },
        SectorPair {
            leader: StockInfo {
                symbol: "000660".into(),
                name: "SK하이닉스".into(),
            },
            follower: StockInfo {
                symbol: "240810".into(),
                name: "원익IPS".into(),
            },
            start_date: 20251001,
            end_date: 20251031,
        },
        SectorPair {
            leader: StockInfo {
                symbol: "298380".into(),
                name: "에이비엘바이오".into(),
            },
            follower: StockInfo {
                symbol: "141080".into(),
                name: "레고켐바이오".into(),
            },
            start_date: 20251101,
            end_date: 20251130,
        },
        SectorPair {
            leader: StockInfo {
                symbol: "058610".into(),
                name: "에스피지".into(),
            },
            follower: StockInfo {
                symbol: "277810".into(),
                name: "레인보우로보틱스".into(),
            },
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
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

fn get_month_name(date: i32) -> &'static str {
    match (date / 100) % 100 {
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

fn format_price(n: i64) -> String {
    if n >= 1000 {
        format!("{:.1}K", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

// =============================================================================
// BIAS-FREE ENTRY SIGNAL FUNCTIONS
// =============================================================================
// CRITICAL: These functions only use data available at decision time!
// At Day N open, we know: Days 0..N-1 full OHLCV, Day N open only

/// Entry at a specific day index (0-indexed)
/// BIAS-FREE: Simply enters at Day N's open - no future data needed
fn entry_at_day(day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        if bars.len() > day { Some(day) } else { Some(0) }
    }
}

/// Gap down entry: Enter when today's open < yesterday's close * (1 - threshold)
/// BIAS-FREE: Uses previous day's close (known) and today's open (known)
fn entry_gap_down(threshold: f64, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in 1..bars.len() {
            let prev_close = bars[i - 1].close as f64;
            let today_open = bars[i].open as f64;
            if today_open < prev_close * (1.0 - threshold) {
                return Some(i);
            }
        }
        // Fallback to specified day if no gap found
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

/// Gap up entry: Enter when today's open > yesterday's close * (1 + threshold)
/// BIAS-FREE: Uses previous day's close (known) and today's open (known)
#[allow(dead_code)]
fn entry_gap_up(threshold: f64, fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in 1..bars.len() {
            let prev_close = bars[i - 1].close as f64;
            let today_open = bars[i].open as f64;
            if today_open > prev_close * (1.0 + threshold) {
                return Some(i);
            }
        }
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

/// Two consecutive up closes entry: Enter next day after 2 consecutive closes > prev close
/// BIAS-FREE: Uses only historical closes (days 0..N-1), enters at Day N open
fn entry_two_up_days(bars: &[OHLCV]) -> Option<usize> {
    if bars.len() < 3 {
        return Some(0);
    }
    for i in 2..bars.len() {
        // Check if day i-1 close > day i-2 close AND day i-2 close > day i-3 close
        if i >= 3 && bars[i - 1].close > bars[i - 2].close && bars[i - 2].close > bars[i - 3].close
        {
            return Some(i); // Enter at day i's open (after seeing 2 up days)
        }
    }
    Some(0) // Fallback to day 1
}

/// Pullback from previous high entry: Enter when today's open < max(prev_highs) * (1 - threshold)
/// BIAS-FREE: Uses historical highs (days 0..N-1), today's open (known)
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

/// Momentum confirmation: Wait for N-day return > threshold, then enter next day
/// BIAS-FREE: Uses historical closes only
fn entry_momentum_confirm(days: usize, threshold: f64) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        if bars.len() < days + 1 {
            return Some(0);
        }
        for i in days..bars.len() {
            let start_open = bars[0].open as f64;
            let prev_close = bars[i - 1].close as f64;
            let momentum = (prev_close - start_open) / start_open;
            if momentum >= threshold {
                return Some(i); // Enter at day i's open
            }
        }
        Some(0) // Fallback
    }
}

/// VWAP approximation entry: Enter when open < previous day's typical price
/// BIAS-FREE: Uses previous day's high/low/close (all known)
fn entry_below_vwap(fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in 1..bars.len() {
            let prev_typical =
                (bars[i - 1].high + bars[i - 1].low + bars[i - 1].close) as f64 / 3.0;
            let today_open = bars[i].open as f64;
            if today_open < prev_typical {
                return Some(i);
            }
        }
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

/// First bearish day reversal: Enter after first down day (close < open)
/// BIAS-FREE: Uses completed day's data to detect bearish, enters next day
fn entry_after_bearish(bars: &[OHLCV]) -> Option<usize> {
    for i in 1..bars.len() {
        if bars[i - 1].close < bars[i - 1].open {
            return Some(i); // Enter at day after bearish day
        }
    }
    Some(0) // Fallback
}

/// Strong open entry: Enter when today's open > yesterday's high
/// BIAS-FREE: Yesterday's high is known
fn entry_strong_open(fallback_day: usize) -> impl Fn(&[OHLCV]) -> Option<usize> {
    move |bars| {
        for i in 1..bars.len() {
            if bars[i].open > bars[i - 1].high {
                return Some(i);
            }
        }
        Some(fallback_day.min(bars.len().saturating_sub(1)))
    }
}

// =============================================================================
// EXECUTION ENGINE
// =============================================================================

fn execute_trade(
    bars: &[OHLCV],
    entry_idx: usize,
    capital: i64,
    exit_offset: Option<usize>, // None = end of period, Some(n) = entry + n days
) -> Option<(i32, i64, i32, i64, i64, f64)> {
    if entry_idx >= bars.len() || bars.is_empty() {
        return None;
    }

    let entry_bar = &bars[entry_idx];
    let exit_idx = match exit_offset {
        Some(n) => (entry_idx + n).min(bars.len() - 1),
        None => bars.len() - 1,
    };
    let exit_bar = &bars[exit_idx];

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

/// Execute split entry strategy - enter with fractions of capital at different days
fn execute_split_trade(
    bars: &[OHLCV],
    entries: &[(usize, f64)], // (day, capital_fraction)
    total_capital: i64,
) -> Option<(i32, i64, i32, i64, i64, f64)> {
    if bars.is_empty() {
        return None;
    }

    let exit_bar = &bars[bars.len() - 1];
    let exit_price = exit_bar.close;

    let mut total_shares = 0i64;
    let mut total_entry_cost = 0i64;
    let mut first_entry_date = 0i32;
    let mut weighted_entry_price = 0i64;

    for (day, fraction) in entries {
        if *day >= bars.len() {
            continue;
        }

        let capital_portion = (total_capital as f64 * fraction).round() as i64;
        let entry_bar = &bars[*day];
        let entry_price = entry_bar.open;

        if entry_price == 0 {
            continue;
        }

        let buy_cost = calculate_costs(capital_portion, false);
        let usable = capital_portion - buy_cost;
        let shares = usable / entry_price;

        if shares > 0 {
            total_shares += shares;
            total_entry_cost += shares * entry_price + buy_cost;
            if first_entry_date == 0 {
                first_entry_date = entry_bar.date;
            }
            weighted_entry_price = if total_shares > 0 {
                (total_entry_cost - buy_cost) / total_shares
            } else {
                0
            };
        }
    }

    if total_shares == 0 {
        return None;
    }

    let exit_notional = total_shares * exit_price;
    let sell_cost = calculate_costs(exit_notional, true);
    let entry_notional = total_shares * weighted_entry_price;

    let pnl = exit_notional - entry_notional - sell_cost;
    let new_value = total_capital + pnl;
    let return_pct = pnl as f64 / entry_notional as f64 * 100.0;

    Some((
        first_entry_date,
        weighted_entry_price,
        exit_bar.date,
        exit_price,
        new_value,
        return_pct,
    ))
}

// =============================================================================
// STRATEGY RUNNER
// =============================================================================

async fn run_single_strategy<F>(
    provider: &mut ParquetDataProvider,
    pairs: &[SectorPair],
    strategy_name: &str,
    entry_finder: F,
    use_follower: bool,
    exit_offset: Option<usize>,
) -> StrategyResult
where
    F: Fn(&[OHLCV], &[OHLCV]) -> Option<usize>,
{
    let mut data_cache: HashMap<String, Vec<OHLCV>> = HashMap::new();

    for pair in pairs {
        for stock in [&pair.leader, &pair.follower] {
            let sym = Symbol::new(&stock.symbol);
            if provider.load_symbol(&sym).await.is_ok()
                && let Ok(bars) = provider
                    .get_ohlcv(&sym, pair.start_date, pair.end_date)
                    .await
            {
                data_cache.insert(stock.symbol.clone(), bars);
            }
        }
    }

    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();

    for pair in pairs {
        let leader_bars = data_cache
            .get(&pair.leader.symbol)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let follower_bars = data_cache
            .get(&pair.follower.symbol)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let (selected_stock, selected_bars) = if use_follower {
            (&pair.follower, follower_bars)
        } else {
            (&pair.leader, leader_bars)
        };

        let entry_idx = entry_finder(leader_bars, selected_bars).unwrap_or(0);

        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
            execute_trade(selected_bars, entry_idx, portfolio, exit_offset)
        {
            trades.push(TradeResult {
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

    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;

    StrategyResult {
        name: strategy_name.to_string(),
        final_value: portfolio,
        total_return,
        trades,
    }
}

async fn run_split_strategy(
    provider: &mut ParquetDataProvider,
    pairs: &[SectorPair],
    strategy_name: &str,
    entries: &[(usize, f64)],
    use_follower: bool,
) -> StrategyResult {
    let mut data_cache: HashMap<String, Vec<OHLCV>> = HashMap::new();

    for pair in pairs {
        for stock in [&pair.leader, &pair.follower] {
            let sym = Symbol::new(&stock.symbol);
            if provider.load_symbol(&sym).await.is_ok()
                && let Ok(bars) = provider
                    .get_ohlcv(&sym, pair.start_date, pair.end_date)
                    .await
            {
                data_cache.insert(stock.symbol.clone(), bars);
            }
        }
    }

    let mut portfolio = INITIAL_CAPITAL;
    let mut trades: Vec<TradeResult> = Vec::new();

    for pair in pairs {
        let selected_stock = if use_follower {
            &pair.follower
        } else {
            &pair.leader
        };
        let selected_bars = data_cache
            .get(&selected_stock.symbol)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        if let Some((entry_date, entry_price, exit_date, exit_price, new_value, return_pct)) =
            execute_split_trade(selected_bars, entries, portfolio)
        {
            trades.push(TradeResult {
                sector: get_month_name(pair.start_date).to_string(),
                stock_name: selected_stock.name.clone(),
                entry_date,
                entry_price,
                exit_date,
                exit_price,
                shares: 0, // Multiple entries, complex
                return_pct,
                portfolio_after: new_value,
            });
            portfolio = new_value;
        }
    }

    let total_return = (portfolio as f64 / INITIAL_CAPITAL as f64 - 1.0) * 100.0;

    StrategyResult {
        name: strategy_name.to_string(),
        final_value: portfolio,
        total_return,
        trades,
    }
}

// =============================================================================
// MAIN - RUN ALL STRATEGIES
// =============================================================================

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = get_data_dir();
    let mut provider = ParquetDataProvider::new(&data_dir);
    let pairs = get_sector_pairs();

    println!("\n{}", "=".repeat(100));
    println!("  LEADER-FOLLOWER (2등주) COMPREHENSIVE STRATEGY TEST - BIAS-FREE EDITION");
    println!(
        "  Baseline to beat: +{:.2}% ({} KRW)",
        BASELINE_RETURN, BASELINE_VALUE
    );
    println!(
        "  CRITICAL: All strategies use ONLY data available at decision time (NO LOOK-AHEAD BIAS)"
    );
    println!("{}", "=".repeat(100));

    let mut all_results: Vec<StrategyResult> = Vec::new();

    // =========================================================================
    // CATEGORY 1: ENTRY TIMING VARIATIONS (Leader stock)
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 1: Entry Timing Variations (Leader)");
    println!("{}", "-".repeat(100));

    // Strategy 1: Day 1 Entry (Baseline)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "1. Leader Day 1 (Baseline)",
        |_, _| Some(0),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 2: Day 2 Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "2. Leader Day 2 Entry",
        |_, leader| entry_at_day(1)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 3: Day 3 Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "3. Leader Day 3 Entry",
        |_, leader| entry_at_day(2)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 4: Day 5 Entry (Week 2 start)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "4. Leader Day 5 Entry",
        |_, leader| entry_at_day(4)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 5: Mid-Month Entry (Day 10)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "5. Leader Mid-Month (Day 10)",
        |_, leader| entry_at_day(9)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // CATEGORY 2: GAP/MOMENTUM BASED ENTRIES (BIAS-FREE)
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 2: Gap/Momentum Based Entries (Bias-Free)");
    println!("{}", "-".repeat(100));

    // Strategy 6: Gap Down 2% Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "6. Gap Down 2% Entry",
        |_, leader| entry_gap_down(0.02, 2)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 7: Gap Down 1% Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "7. Gap Down 1% Entry",
        |_, leader| entry_gap_down(0.01, 2)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 8: Two Up Days Then Enter
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "8. After 2 Up Days Entry",
        |_, leader| entry_two_up_days(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 9: Pullback 3% from High
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "9. Pullback 3% from 5-day High",
        |_, leader| entry_pullback_from_high(0.03, 5, 3)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 10: Momentum +5% Confirmation
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "10. Momentum +5% Confirm",
        |_, leader| entry_momentum_confirm(3, 0.05)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 11: Below VWAP Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "11. Below VWAP Entry",
        |_, leader| entry_below_vwap(2)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 12: After First Bearish Day
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "12. After Bearish Day",
        |_, leader| entry_after_bearish(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 13: Strong Open (> prev high)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "13. Strong Open Entry",
        |_, leader| entry_strong_open(2)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // CATEGORY 3: FOLLOWER (2등주) STRATEGIES
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 3: Follower (2등주) Strategies");
    println!("{}", "-".repeat(100));

    // Strategy 14: Follower Day 1
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "14. Follower Day 1",
        |_, _| Some(0),
        true,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 15: Follower after Leader +5%
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "15. Follower After Leader +5%",
        |leader, _| entry_momentum_confirm(2, 0.05)(leader),
        true,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 16: Follower Gap Down Entry
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "16. Follower Gap Down 2%",
        |_, follower| entry_gap_down(0.02, 1)(follower),
        true,
        None,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // CATEGORY 4: SPLIT ENTRY STRATEGIES
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 4: Split Entry Strategies");
    println!("{}", "-".repeat(100));

    // Strategy 17: 50/50 Split Day 1 & 5
    let r = run_split_strategy(
        &mut provider,
        &pairs,
        "17. Split 50/50 Day 1&5",
        &[(0, 0.5), (4, 0.5)],
        false,
    )
    .await;
    all_results.push(r);

    // Strategy 18: 33/33/33 Split Day 1, 3, 5
    let r = run_split_strategy(
        &mut provider,
        &pairs,
        "18. Split 33/33/33 D1,3,5",
        &[(0, 0.333), (2, 0.333), (4, 0.334)],
        false,
    )
    .await;
    all_results.push(r);

    // Strategy 19: 25/25/25/25 Weekly
    let r = run_split_strategy(
        &mut provider,
        &pairs,
        "19. Weekly 25% Each",
        &[(0, 0.25), (4, 0.25), (9, 0.25), (14, 0.25)],
        false,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // CATEGORY 5: TIMEFRAME VARIATIONS
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 5: Timeframe Variations");
    println!("{}", "-".repeat(100));

    // Strategy 20: Early Exit (Day 15)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "20. Early Exit Day 15",
        |_, _| Some(0),
        false,
        Some(14),
    )
    .await;
    all_results.push(r);

    // Strategy 21: Very Early Exit (Day 10)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "21. Very Early Exit Day 10",
        |_, _| Some(0),
        false,
        Some(9),
    )
    .await;
    all_results.push(r);

    // Strategy 22: Late Entry + Full Hold
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "22. Late Entry Day 7",
        |_, leader| entry_at_day(6)(leader),
        false,
        None,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // CATEGORY 6: COMBINATION STRATEGIES
    // =========================================================================
    println!("\n{}", "-".repeat(100));
    println!("  CATEGORY 6: Combination Strategies");
    println!("{}", "-".repeat(100));

    // Strategy 23: Gap Down OR Day 3 (whichever first)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "23. Gap Down OR Day 3",
        |_, leader| {
            let gap = entry_gap_down(0.02, 100)(leader).unwrap_or(100);
            let day3 = 2;
            Some(gap.min(day3))
        },
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 24: Adaptive - Day 2 if gap up, Day 1 otherwise
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "24. Adaptive Gap Entry",
        |_, leader| {
            if leader.len() < 2 {
                return Some(0);
            }
            // If day 1 gaps up from day 0, wait for day 2
            if leader[1].open > leader[0].close {
                Some(1) // Enter day 2
            } else {
                Some(0) // Enter day 1
            }
        },
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 25: Leader confirmation then Follower
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "25. Leader +3% -> Follower",
        |leader, _| entry_momentum_confirm(2, 0.03)(leader),
        true,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 26: Volume spike entry (using high/low as volatility proxy)
    // Note: At day N open we know day N-1's full bar including volume
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "26. High Volume Day Entry",
        |_, leader| {
            if leader.len() < 3 {
                return Some(0);
            }
            for i in 2..leader.len() {
                let avg_vol = (leader[i - 1].volume + leader[i - 2].volume) as f64 / 2.0;
                if leader[i - 1].volume as f64 > avg_vol * 1.5 {
                    return Some(i); // Enter after high volume day
                }
            }
            Some(2) // Fallback
        },
        false,
        None,
    )
    .await;
    all_results.push(r);

    // Strategy 27: RSI-like entry (3-day down, then up)
    let r = run_single_strategy(
        &mut provider,
        &pairs,
        "27. 3-Day Down Reversal",
        |_, leader| {
            if leader.len() < 4 {
                return Some(0);
            }
            for i in 3..leader.len() {
                let d1_down = leader[i - 3].close > leader[i - 2].close;
                let d2_down = leader[i - 2].close > leader[i - 1].close;
                let d3_up = leader[i - 1].close > leader[i - 2].close;
                if d1_down && d2_down && d3_up {
                    return Some(i); // Reversal after 2 down + 1 up
                }
            }
            Some(0)
        },
        false,
        None,
    )
    .await;
    all_results.push(r);

    // =========================================================================
    // RESULTS SUMMARY
    // =========================================================================
    println!("\n{}", "=".repeat(100));
    println!(
        "  COMPREHENSIVE RESULTS - ALL {} STRATEGIES",
        all_results.len()
    );
    println!("{}", "=".repeat(100));

    // Sort by return (descending)
    let mut sorted_results = all_results.clone();
    sorted_results.sort_by(|a, b| b.total_return.partial_cmp(&a.total_return).unwrap());

    println!(
        "\n  {:<35} {:>15} {:>12} {:>12}",
        "Strategy", "Final Value", "Return", "vs Baseline"
    );
    println!("  {:-<80}", "");

    let mut winners = 0;
    for r in &sorted_results {
        let vs_base = r.total_return - BASELINE_RETURN;
        let _indicator = if vs_base > 0.0 { "+" } else { "" };
        let emoji = if vs_base > 0.0 { "W" } else { " " };
        if vs_base > 0.0 {
            winners += 1;
        }

        println!(
            "  {:<35} {:>13.1}M {:>11.2}% {:>11.2}%  {}",
            r.name,
            r.final_value as f64 / 1_000_000.0,
            r.total_return,
            vs_base,
            emoji
        );
    }

    println!("  {:-<80}", "");
    println!(
        "\n  STRATEGIES THAT BEAT BASELINE: {}/{}",
        winners,
        sorted_results.len()
    );

    // Show top 5 strategies in detail
    println!("\n{}", "=".repeat(100));
    println!("  TOP 5 STRATEGIES - DETAILED TRADES");
    println!("{}", "=".repeat(100));

    for (rank, r) in sorted_results.iter().take(5).enumerate() {
        println!(
            "\n  #{} {} - Return: {:.2}%",
            rank + 1,
            r.name,
            r.total_return
        );
        println!("  {:-<75}", "");
        println!(
            "  {:^6} {:^12} {:^10} {:^10} {:^10} {:^10} {:>10}",
            "Month", "Stock", "Entry Date", "Entry", "Exit Date", "Exit", "Return"
        );
        println!("  {:-<75}", "");

        for trade in &r.trades {
            println!(
                "  {:^6} {:^12} {:^10} {:>10} {:^10} {:>10} {:>9.1}%",
                trade.sector,
                trade.stock_name,
                trade.entry_date,
                format_price(trade.entry_price),
                trade.exit_date,
                format_price(trade.exit_price),
                trade.return_pct
            );
        }
        println!("  {:-<75}", "");
        println!(
            "  Final Value: {:.1}M KRW",
            r.final_value as f64 / 1_000_000.0
        );
    }

    // Final verdict
    println!("\n{}", "=".repeat(100));
    let best = &sorted_results[0];
    if best.total_return > BASELINE_RETURN {
        println!("  NEW BEST STRATEGY FOUND!");
        println!(
            "  {}: {:.2}% (beats baseline by {:.2}%)",
            best.name,
            best.total_return,
            best.total_return - BASELINE_RETURN
        );
    } else {
        println!(
            "  No strategy beat the baseline of +{:.2}%",
            BASELINE_RETURN
        );
        println!("  Best attempt: {} at {:.2}%", best.name, best.total_return);
    }
    println!("{}", "=".repeat(100));

    Ok(())
}
