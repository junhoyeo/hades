//! Hades CLI - AI-friendly command-line interface for Korean stock data and backtesting.
//!
//! This CLI is designed for programmatic access by coding agents (LLMs, scripts, etc.)
//! with machine-readable JSON output by default.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result};
use chrono::{Datelike, NaiveDate};
use clap::{Parser, Subcommand, ValueEnum};
use comfy_table::{Table, presets::UTF8_FULL};
use serde::Serialize;

use krx_backtest_core::strategy::{
    BacktestConfig, EntryMethod, FilterPreset, MarketFilter, RotationPeriod, SelectionMethod,
    run_detailed_backtest,
};
use krx_data::{DataProvider, ForeignFlowLoader, OHLCV, ParquetDataProvider, Symbol};

#[derive(Parser)]
#[command(
    name = "hades",
    version,
    about = "AI-friendly CLI for Korean stock data and backtesting",
    long_about = "Hades CLI provides programmatic access to Korean stock (KOSPI/KOSDAQ) data \
                  and backtesting capabilities. Outputs are machine-readable (JSON by default) \
                  for easy integration with coding agents and automation scripts."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Output format
    #[arg(long, short, global = true, default_value = "json")]
    format: OutputFormat,
}

#[derive(Clone, Copy, ValueEnum, Default)]
enum OutputFormat {
    #[default]
    Json,
    Csv,
    Table,
}

#[derive(Subcommand)]
enum Commands {
    /// Sync OHLCV data from KRX (wraps Python script)
    Sync {
        /// Initialize with N years of historical data
        #[arg(long)]
        init: Option<u32>,

        /// Market to sync (KOSPI, KOSDAQ, or ALL)
        #[arg(long, default_value = "ALL")]
        market: String,
    },

    /// Get ticker/symbol information
    Ticker {
        /// Stock symbol (6-digit code, e.g., 005930 for Samsung)
        symbol: String,
    },

    /// Get OHLCV (price) data for a symbol
    Ohlcv {
        /// Stock symbol (6-digit code)
        symbol: String,

        /// Start date (YYYY-MM-DD)
        #[arg(long)]
        from: Option<String>,

        /// End date (YYYY-MM-DD)
        #[arg(long)]
        to: Option<String>,

        /// Limit number of rows (most recent)
        #[arg(long)]
        limit: Option<usize>,
    },

    /// Run a backtest with specified parameters
    Backtest {
        /// Market filter: kospi, kosdaq, or all
        #[arg(long, default_value = "all")]
        market: String,

        /// Strategy: momentum, volume_breakout, mean_reversion, low_volatility, random
        #[arg(long, default_value = "momentum")]
        strategy: String,

        /// Number of top stocks to select
        #[arg(long, default_value = "10")]
        top_k: usize,

        /// Rotation period: weekly or monthly
        #[arg(long, default_value = "monthly")]
        rotation: String,

        /// Filter preset: conservative, moderate, aggressive
        #[arg(long, default_value = "moderate")]
        filter: String,

        /// Entry method: day1 or gapdown
        #[arg(long, default_value = "day1")]
        entry: String,

        /// Start date (YYYY-MM-DD), defaults to 1 year ago
        #[arg(long)]
        from: Option<String>,

        /// End date (YYYY-MM-DD), defaults to today
        #[arg(long)]
        to: Option<String>,
    },

    /// Get foreign investor flow data for a symbol
    ForeignFlow {
        /// Stock symbol (6-digit code)
        symbol: String,

        /// Number of days to look back
        #[arg(long, default_value = "30")]
        days: u32,
    },

    /// List available symbols in the data directory
    List {
        /// Market filter: kospi, kosdaq, or all
        #[arg(long, default_value = "all")]
        market: String,

        /// Limit number of results
        #[arg(long)]
        limit: Option<usize>,
    },

    /// Get current/latest price for a symbol (via pykrx)
    Price {
        /// Stock symbol (6-digit code)
        symbol: String,
    },

    /// Generate price chart for a symbol
    Chart {
        /// Stock symbol (6-digit code)
        symbol: String,

        /// Output file path (default: ./charts/<symbol>.png)
        #[arg(long, short)]
        output: Option<String>,

        /// Number of days to show (default: 90)
        #[arg(long, default_value = "90")]
        days: u32,
    },
}

#[derive(Serialize)]
struct TickerInfo {
    symbol: String,
    market: String,
    data_available: bool,
    first_date: Option<i32>,
    last_date: Option<i32>,
    total_bars: usize,
    last_close: Option<i64>,
}

#[derive(Serialize)]
struct OhlcvOutput {
    symbol: String,
    bars: Vec<OhlcvBar>,
}

#[derive(Serialize)]
struct OhlcvBar {
    date: String,
    open: i64,
    high: i64,
    low: i64,
    close: i64,
    volume: i64,
    amount: i64,
}

#[derive(Serialize)]
struct BacktestOutput {
    config: BacktestConfigOutput,
    results: BacktestResults,
}

#[derive(Serialize)]
struct BacktestConfigOutput {
    market: String,
    strategy: String,
    top_k: usize,
    rotation: String,
    filter_preset: String,
    entry: String,
    start_date: String,
    end_date: String,
}

#[derive(Serialize)]
struct BacktestResults {
    total_return_pct: f64,
    final_value: i64,
    initial_capital: i64,
    num_trades: usize,
    avg_stocks_passed: f64,
}

#[derive(Serialize)]
struct ForeignFlowOutput {
    symbol: String,
    period_days: u32,
    metrics: Option<ForeignFlowMetricsOutput>,
}

#[derive(Serialize)]
struct ForeignFlowMetricsOutput {
    total_net_buy_volume: i64,
    total_net_buy_value: i64,
    avg_daily_net_buy_volume: f64,
    avg_daily_net_buy_value: f64,
    consecutive_buy_days: u32,
}

#[derive(Serialize)]
struct SymbolListOutput {
    market: String,
    count: usize,
    symbols: Vec<String>,
}

#[derive(Serialize)]
struct SyncOutput {
    status: String,
    message: String,
}

#[derive(Serialize)]
struct ErrorOutput {
    error: String,
    code: String,
    details: Option<String>,
}

#[derive(Serialize)]
struct PriceOutput {
    symbol: String,
    name: String,
    date: String,
    price: i64,
    open: i64,
    high: i64,
    low: i64,
    close: i64,
    volume: i64,
    change: i64,
    change_pct: f64,
}

#[derive(Serialize)]
struct ChartOutput {
    symbol: String,
    output_path: String,
    days: u32,
    data_points: usize,
}

/// Error codes for structured error handling
#[allow(dead_code)]
mod error_codes {
    pub const DATA_NOT_FOUND: &str = "DATA_NOT_FOUND";
    pub const INVALID_ARGUMENT: &str = "INVALID_ARGUMENT";
    pub const SCRIPT_MISSING: &str = "SCRIPT_MISSING";
    pub const SCRIPT_FAILED: &str = "SCRIPT_FAILED";
    pub const IO_ERROR: &str = "IO_ERROR";
    pub const PARSE_ERROR: &str = "PARSE_ERROR";
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Sync { init, market } => run_sync(init, &market).await,
        Commands::Ticker { symbol } => run_ticker(&symbol, cli.format).await,
        Commands::Ohlcv {
            symbol,
            from,
            to,
            limit,
        } => run_ohlcv(&symbol, from, to, limit, cli.format).await,
        Commands::Backtest {
            market,
            strategy,
            top_k,
            rotation,
            filter,
            entry,
            from,
            to,
        } => {
            run_backtest(
                &market, &strategy, top_k, &rotation, &filter, &entry, from, to, cli.format,
            )
            .await
        }
        Commands::ForeignFlow { symbol, days } => run_foreign_flow(&symbol, days, cli.format).await,
        Commands::List { market, limit } => run_list(&market, limit, cli.format).await,
        Commands::Price { symbol } => run_price(&symbol, cli.format).await,
        Commands::Chart {
            symbol,
            output,
            days,
        } => run_chart(&symbol, output, days, cli.format).await,
    };

    if let Err(e) = result {
        let err = ErrorOutput {
            error: e.to_string(),
            code: error_codes::IO_ERROR.to_string(),
            details: None,
        };
        eprintln!("{}", serde_json::to_string_pretty(&err).unwrap());
        std::process::exit(1);
    }
}

async fn run_sync(init_years: Option<u32>, market: &str) -> Result<()> {
    let script_path = PathBuf::from("scripts/sync_krx_data.py");

    if !script_path.exists() {
        anyhow::bail!(
            "Sync script not found at {:?}. Run from project root.",
            script_path
        );
    }

    let mut cmd = Command::new("python3");
    cmd.arg(&script_path);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    if let Some(years) = init_years {
        cmd.arg("--init").arg("--years").arg(years.to_string());
    } else {
        cmd.arg("--sync");
    }

    cmd.arg("--market").arg(market.to_uppercase());

    let output = cmd.output().context("Failed to execute sync script")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        let sync_output = SyncOutput {
            status: "success".to_string(),
            message: format!(
                "Sync completed successfully for market {}",
                market.to_uppercase()
            ),
        };
        println!("{}", serde_json::to_string_pretty(&sync_output)?);
        if !stderr.is_empty() {
            eprintln!("{}", stderr);
        }
        Ok(())
    } else {
        let exit_code = output.status.code().unwrap_or(-1);
        anyhow::bail!(
            "Sync script failed (exit code {}): {}",
            exit_code,
            if stderr.is_empty() {
                stdout.to_string()
            } else {
                stderr.to_string()
            }
        );
    }
}

async fn run_ticker(symbol: &str, format: OutputFormat) -> Result<()> {
    let data_dir = PathBuf::from("data/ohlcv");
    let mut provider = ParquetDataProvider::new(&data_dir);
    let sym = Symbol::new(symbol);

    let market = if symbol.starts_with('0') {
        "KOSPI"
    } else {
        "KOSDAQ"
    };

    let (data_available, first_date, last_date, total_bars, last_close) =
        if provider.load_symbol(&sym).await.is_ok() {
            if let Ok(bars) = provider.get_ohlcv(&sym, 0, 99999999).await {
                let first = bars.first().map(|b| b.date);
                let last = bars.last().map(|b| b.date);
                let close = bars.last().map(|b| b.close);
                (true, first, last, bars.len(), close)
            } else {
                (false, None, None, 0, None)
            }
        } else {
            (false, None, None, 0, None)
        };

    let info = TickerInfo {
        symbol: symbol.to_string(),
        market: market.to_string(),
        data_available,
        first_date,
        last_date,
        total_bars,
        last_close,
    };

    output_result(&info, format)?;
    Ok(())
}

async fn run_ohlcv(
    symbol: &str,
    from: Option<String>,
    to: Option<String>,
    limit: Option<usize>,
    format: OutputFormat,
) -> Result<()> {
    let data_dir = PathBuf::from("data/ohlcv");
    let mut provider = ParquetDataProvider::new(&data_dir);
    let sym = Symbol::new(symbol);

    provider
        .load_symbol(&sym)
        .await
        .context(format!("Failed to load data for symbol {}", symbol))?;

    let start_date = from.map(|s| parse_date(&s)).transpose()?.unwrap_or(0);
    let end_date = to.map(|s| parse_date(&s)).transpose()?.unwrap_or(99999999);

    let bars = provider
        .get_ohlcv(&sym, start_date, end_date)
        .await
        .context("Failed to get OHLCV data")?;

    let bars: Vec<_> = if let Some(n) = limit {
        bars.into_iter().rev().take(n).rev().collect()
    } else {
        bars
    };

    let output = OhlcvOutput {
        symbol: symbol.to_string(),
        bars: bars
            .iter()
            .map(|b| OhlcvBar {
                date: format_date(b.date),
                open: b.open,
                high: b.high,
                low: b.low,
                close: b.close,
                volume: b.volume,
                amount: b.amount,
            })
            .collect(),
    };

    output_ohlcv(&output, format)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_backtest(
    market: &str,
    strategy: &str,
    top_k: usize,
    rotation: &str,
    filter: &str,
    entry: &str,
    from: Option<String>,
    to: Option<String>,
    format: OutputFormat,
) -> Result<()> {
    let data_dir = PathBuf::from("data/ohlcv");
    let mut provider = ParquetDataProvider::new(&data_dir);

    let symbols = provider
        .list_symbols()
        .await
        .context("Failed to list symbols from data/ohlcv")?;

    let market_filter = match market.to_lowercase().as_str() {
        "kospi" => MarketFilter::KospiOnly,
        "kosdaq" => MarketFilter::KosdaqOnly,
        _ => MarketFilter::All,
    };

    let mut filtered_symbols: Vec<String> = symbols
        .iter()
        .filter(|s| market_filter.matches(s.as_str()))
        .map(|s| s.as_str().to_string())
        .collect();
    filtered_symbols.sort();

    let today = chrono::Local::now().naive_local().date();
    let one_year_ago = today - chrono::Duration::days(365);

    let start_date = from
        .map(|s| parse_date(&s))
        .transpose()?
        .unwrap_or_else(|| {
            one_year_ago.year() * 10000
                + one_year_ago.month() as i32 * 100
                + one_year_ago.day() as i32
        });
    let end_date = to
        .map(|s| parse_date(&s))
        .transpose()?
        .unwrap_or_else(|| today.year() * 10000 + today.month() as i32 * 100 + today.day() as i32);

    let mut all_data: HashMap<String, Vec<OHLCV>> = HashMap::new();
    for sym_str in &filtered_symbols {
        let sym = Symbol::new(sym_str);
        if provider.load_symbol(&sym).await.is_ok()
            && let Ok(bars) = provider.get_ohlcv(&sym, start_date, end_date).await
            && !bars.is_empty()
        {
            all_data.insert(sym_str.clone(), bars);
        }
    }

    if all_data.is_empty() {
        anyhow::bail!("No data available for the specified market");
    }

    let filter_preset = match filter.to_lowercase().as_str() {
        "conservative" => FilterPreset::Conservative,
        "aggressive" => FilterPreset::Aggressive,
        _ => FilterPreset::Moderate,
    };

    let rotation_period = match rotation.to_lowercase().as_str() {
        "weekly" => RotationPeriod::Weekly,
        _ => RotationPeriod::Monthly,
    };

    let selection_method = match strategy.to_lowercase().as_str() {
        "volume_breakout" | "volume" => SelectionMethod::VolumeBreakout,
        "mean_reversion" => SelectionMethod::MeanReversion { lookback: 20 },
        "low_volatility" => SelectionMethod::LowVolatility { lookback: 20 },
        "random" => SelectionMethod::Random,
        _ => SelectionMethod::Momentum,
    };

    let entry_method = match entry.to_lowercase().as_str() {
        "gapdown" | "gap_down" => EntryMethod::GapDown,
        _ => EntryMethod::Day1,
    };

    let mut config = BacktestConfig::new(
        filter_preset,
        rotation_period,
        selection_method,
        entry_method,
        market_filter,
    );
    config.basket_size = top_k;

    let universe: Vec<String> = all_data.keys().cloned().collect();
    let (result, _trades) = run_detailed_backtest(&config, &universe, &all_data);

    let output = BacktestOutput {
        config: BacktestConfigOutput {
            market: market.to_string(),
            strategy: strategy.to_string(),
            top_k,
            rotation: rotation.to_string(),
            filter_preset: filter.to_string(),
            entry: entry.to_string(),
            start_date: format_date(start_date),
            end_date: format_date(end_date),
        },
        results: BacktestResults {
            total_return_pct: result.total_return,
            final_value: result.final_value,
            initial_capital: 100_000_000,
            num_trades: result.num_trades,
            avg_stocks_passed: result.avg_stocks_passed,
        },
    };

    output_result(&output, format)?;
    Ok(())
}

async fn run_foreign_flow(symbol: &str, days: u32, format: OutputFormat) -> Result<()> {
    let flow_dir = PathBuf::from("data/foreign_flow");
    let mut loader = ForeignFlowLoader::new(&flow_dir);

    let today = chrono::Local::now().naive_local().date();
    let start_day = today - chrono::Duration::days(days as i64 * 2);

    let end_date = today.year() * 10000 + today.month() as i32 * 100 + today.day() as i32;
    let start_date =
        start_day.year() * 10000 + start_day.month() as i32 * 100 + start_day.day() as i32;

    let metrics = match loader.load_date_range(start_date, end_date) {
        Ok(flow_data) => {
            ForeignFlowLoader::calculate_n_day_flow(&flow_data, symbol, end_date, days)
        }
        Err(_) => None,
    };

    let output = ForeignFlowOutput {
        symbol: symbol.to_string(),
        period_days: days,
        metrics: metrics.map(|m| ForeignFlowMetricsOutput {
            total_net_buy_volume: m.total_net_buy_volume,
            total_net_buy_value: m.total_net_buy_value,
            avg_daily_net_buy_volume: m.avg_daily_net_buy_volume,
            avg_daily_net_buy_value: m.avg_daily_net_buy_value,
            consecutive_buy_days: m.consecutive_buy_days,
        }),
    };

    output_result(&output, format)?;
    Ok(())
}

async fn run_price(symbol: &str, format: OutputFormat) -> Result<()> {
    let script_path = PathBuf::from("scripts/get_price.py");

    if !script_path.exists() {
        anyhow::bail!(
            "Price script not found at {:?}. Run from project root.",
            script_path
        );
    }

    let mut cmd = Command::new("python3");
    cmd.arg(&script_path);
    cmd.arg(symbol);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let output = cmd.output().context("Failed to execute price script")?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    if output.status.success() {
        let price_data: serde_json::Value =
            serde_json::from_str(&stdout).context("Failed to parse price data")?;

        let price_output = PriceOutput {
            symbol: price_data["symbol"].as_str().unwrap_or(symbol).to_string(),
            name: price_data["name"].as_str().unwrap_or("").to_string(),
            date: price_data["date"].as_str().unwrap_or("").to_string(),
            price: price_data["price"].as_i64().unwrap_or(0),
            open: price_data["open"].as_i64().unwrap_or(0),
            high: price_data["high"].as_i64().unwrap_or(0),
            low: price_data["low"].as_i64().unwrap_or(0),
            close: price_data["close"].as_i64().unwrap_or(0),
            volume: price_data["volume"].as_i64().unwrap_or(0),
            change: price_data["change"].as_i64().unwrap_or(0),
            change_pct: price_data["change_pct"].as_f64().unwrap_or(0.0),
        };

        match format {
            OutputFormat::Json => {
                println!("{}", serde_json::to_string_pretty(&price_output)?);
            }
            OutputFormat::Table => {
                let mut table = Table::new();
                table.load_preset(UTF8_FULL);
                table.set_header(vec!["Field", "Value"]);
                table.add_row(vec!["Symbol", &price_output.symbol]);
                table.add_row(vec!["Name", &price_output.name]);
                table.add_row(vec!["Date", &price_output.date]);
                table.add_row(vec!["Price", &format!("₩{}", price_output.price)]);
                table.add_row(vec![
                    "Change",
                    &format!(
                        "{:+} ({:+.2}%)",
                        price_output.change, price_output.change_pct
                    ),
                ]);
                table.add_row(vec!["Volume", &price_output.volume.to_string()]);
                println!("{table}");
            }
            OutputFormat::Csv => {
                println!("symbol,name,date,price,change,change_pct,volume");
                println!(
                    "{},{},{},{},{},{:.2},{}",
                    price_output.symbol,
                    price_output.name,
                    price_output.date,
                    price_output.price,
                    price_output.change,
                    price_output.change_pct,
                    price_output.volume
                );
            }
        }
        Ok(())
    } else {
        let error_data: serde_json::Value = serde_json::from_str(&stdout)
            .unwrap_or_else(|_| serde_json::json!({"error": stdout.to_string()}));
        anyhow::bail!(
            "Price fetch failed: {}",
            error_data["error"].as_str().unwrap_or(&stdout)
        );
    }
}

async fn run_chart(
    symbol: &str,
    output: Option<String>,
    days: u32,
    format: OutputFormat,
) -> Result<()> {
    let data_dir = PathBuf::from("data/ohlcv");
    let mut provider = ParquetDataProvider::new(&data_dir);
    let sym = Symbol::new(symbol);

    provider
        .load_symbol(&sym)
        .await
        .context(format!("Failed to load data for symbol {}", symbol))?;

    let bars = provider
        .get_ohlcv(&sym, 0, 99999999)
        .await
        .context("Failed to get OHLCV data")?;

    if bars.is_empty() {
        anyhow::bail!("No data available for symbol {}", symbol);
    }

    let bars: Vec<_> = bars.into_iter().rev().take(days as usize).rev().collect();

    if bars.is_empty() {
        anyhow::bail!("No data in the specified date range");
    }

    std::fs::create_dir_all("charts").ok();
    let output_path = output.unwrap_or_else(|| format!("charts/{}.svg", symbol));

    let min_close = bars.iter().map(|b| b.close).min().unwrap_or(0);
    let max_close = bars.iter().map(|b| b.close).max().unwrap_or(1);
    let range = (max_close - min_close).max(1) as f64;

    let width = 800;
    let height = 400;
    let margin = 60;
    let chart_width = width - 2 * margin;
    let chart_height = height - 2 * margin;

    let points: Vec<(f64, f64)> = bars
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let x =
                margin as f64 + (i as f64 / (bars.len() - 1).max(1) as f64) * chart_width as f64;
            let y = (height - margin) as f64
                - ((b.close - min_close) as f64 / range) * chart_height as f64;
            (x, y)
        })
        .collect();

    let path_data: String = points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            if i == 0 {
                format!("M {:.1} {:.1}", x, y)
            } else {
                format!(" L {:.1} {:.1}", x, y)
            }
        })
        .collect();

    let first_date = bars
        .first()
        .map(|b| format_date(b.date))
        .unwrap_or_default();
    let last_date = bars.last().map(|b| format_date(b.date)).unwrap_or_default();

    let y_axis_bottom = height - margin;
    let x_axis_right = width - margin;
    let label_y = height - margin + 15;
    let price_label_x = margin - 5;

    let svg = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">
  <rect width="100%" height="100%" fill="#FAFAFA"/>
  <text x="{title_x}" y="30" text-anchor="middle" font-family="sans-serif" font-size="16" fill="#333">{symbol} Price Chart ({days} days)</text>
  <g stroke="#E0E0E0" stroke-width="1">
    <line x1="{margin}" y1="{margin}" x2="{margin}" y2="{y_axis_bottom}"/>
    <line x1="{margin}" y1="{y_axis_bottom}" x2="{x_axis_right}" y2="{y_axis_bottom}"/>
  </g>
  <path d="{path_data}" fill="none" stroke="#E69F00" stroke-width="2"/>
  <text x="{margin}" y="{label_y}" font-family="sans-serif" font-size="11" fill="#666">{first_date}</text>
  <text x="{x_axis_right}" y="{label_y}" text-anchor="end" font-family="sans-serif" font-size="11" fill="#666">{last_date}</text>
  <text x="{price_label_x}" y="{margin_plus_5}" text-anchor="end" font-family="sans-serif" font-size="11" fill="#666">₩{max_close}</text>
  <text x="{price_label_x}" y="{y_axis_bottom}" text-anchor="end" font-family="sans-serif" font-size="11" fill="#666">₩{min_close}</text>
</svg>"##,
        title_x = width / 2,
        margin_plus_5 = margin + 5,
    );

    std::fs::write(&output_path, svg).context("Failed to write SVG file")?;

    let chart_output = ChartOutput {
        symbol: symbol.to_string(),
        output_path: output_path.clone(),
        days,
        data_points: bars.len(),
    };

    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&chart_output)?);
        }
        OutputFormat::Table | OutputFormat::Csv => {
            println!("Chart saved to: {}", output_path);
            println!("Data points: {}", bars.len());
        }
    }

    Ok(())
}

async fn run_list(market: &str, limit: Option<usize>, format: OutputFormat) -> Result<()> {
    let data_dir = PathBuf::from("data/ohlcv");
    let provider = ParquetDataProvider::new(&data_dir);

    let symbols = provider.list_symbols().await?;

    let market_filter = match market.to_lowercase().as_str() {
        "kospi" => MarketFilter::KospiOnly,
        "kosdaq" => MarketFilter::KosdaqOnly,
        _ => MarketFilter::All,
    };

    let mut filtered: Vec<String> = symbols
        .iter()
        .filter(|s| market_filter.matches(s.as_str()))
        .map(|s| s.as_str().to_string())
        .collect();

    filtered.sort();

    if let Some(n) = limit {
        filtered.truncate(n);
    }

    let output = SymbolListOutput {
        market: market.to_string(),
        count: filtered.len(),
        symbols: filtered,
    };

    output_symbol_list(&output, format)?;
    Ok(())
}

fn parse_date(s: &str) -> Result<i32> {
    let date = NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .context(format!("Invalid date format: {}. Use YYYY-MM-DD", s))?;
    Ok(date.year() * 10000 + date.month() as i32 * 100 + date.day() as i32)
}

fn format_date(date: i32) -> String {
    let year = date / 10000;
    let month = (date / 100) % 100;
    let day = date % 100;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

fn output_result<T: Serialize>(data: &T, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(data)?);
        }
        OutputFormat::Csv | OutputFormat::Table => {
            println!("{}", serde_json::to_string_pretty(data)?);
        }
    }
    Ok(())
}

fn output_ohlcv(data: &OhlcvOutput, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(data)?);
        }
        OutputFormat::Csv => {
            println!("date,open,high,low,close,volume,amount");
            for bar in &data.bars {
                println!(
                    "{},{},{},{},{},{},{}",
                    bar.date, bar.open, bar.high, bar.low, bar.close, bar.volume, bar.amount
                );
            }
        }
        OutputFormat::Table => {
            let mut table = Table::new();
            table.load_preset(UTF8_FULL);
            table.set_header(vec![
                "Date", "Open", "High", "Low", "Close", "Volume", "Amount",
            ]);
            for bar in &data.bars {
                table.add_row(vec![
                    bar.date.clone(),
                    bar.open.to_string(),
                    bar.high.to_string(),
                    bar.low.to_string(),
                    bar.close.to_string(),
                    bar.volume.to_string(),
                    bar.amount.to_string(),
                ]);
            }
            println!("{table}");
        }
    }
    Ok(())
}

fn output_symbol_list(data: &SymbolListOutput, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(data)?);
        }
        OutputFormat::Csv => {
            println!("symbol");
            for symbol in &data.symbols {
                println!("{}", symbol);
            }
        }
        OutputFormat::Table => {
            let mut table = Table::new();
            table.load_preset(UTF8_FULL);
            table.set_header(vec!["Symbol"]);
            for symbol in &data.symbols {
                table.add_row(vec![symbol.clone()]);
            }
            println!("Market: {} | Count: {}", data.market, data.count);
            println!("{table}");
        }
    }
    Ok(())
}
