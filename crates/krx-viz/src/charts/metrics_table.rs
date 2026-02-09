//! Terminal metrics table visualization using comfy-table

use comfy_table::{presets::UTF8_FULL, Attribute, Cell, Color, ContentArrangement, Table};
use krx_backtest_core::BacktestMetrics;

use crate::config::MetricsTableConfig;

/// Formats a metrics table for terminal output
///
/// Creates a formatted table showing key backtest metrics with color coding.
/// Positive values are shown in green, negative in red.
pub fn format_metrics_table(metrics: &BacktestMetrics, config: &MetricsTableConfig) -> String {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic);

    table.set_header(vec![
        Cell::new("Metric").add_attribute(Attribute::Bold),
        Cell::new("Value").add_attribute(Attribute::Bold),
    ]);

    let dp = config.decimal_places;

    add_metric_row(
        &mut table,
        "Total Return",
        format_percent(metrics.total_return, dp),
        metrics.total_return,
    );
    add_metric_row(
        &mut table,
        "CAGR",
        format_percent(metrics.cagr, dp),
        metrics.cagr,
    );
    add_metric_row(
        &mut table,
        "Sharpe Ratio",
        format!("{:.dp$}", metrics.sharpe_ratio, dp = dp),
        metrics.sharpe_ratio,
    );
    add_metric_row(
        &mut table,
        "Sortino Ratio",
        format!("{:.dp$}", metrics.sortino_ratio, dp = dp),
        metrics.sortino_ratio,
    );
    add_metric_row(
        &mut table,
        "Max Drawdown",
        format_percent(metrics.max_drawdown, dp),
        metrics.max_drawdown,
    );
    add_metric_row(
        &mut table,
        "Calmar Ratio",
        format!("{:.dp$}", metrics.calmar_ratio, dp = dp),
        metrics.calmar_ratio,
    );
    add_metric_row(
        &mut table,
        "Win Rate",
        format_percent(metrics.win_rate, dp),
        metrics.win_rate - 0.5, // Color: >50% is good
    );
    add_metric_row(
        &mut table,
        "Profit Factor",
        format!("{:.dp$}", metrics.profit_factor, dp = dp),
        metrics.profit_factor - 1.0, // Color: >1.0 is good
    );
    table.add_row(vec![
        Cell::new("Number of Trades"),
        Cell::new(metrics.num_trades.to_string()),
    ]);
    add_metric_row(
        &mut table,
        "Avg Trade Return",
        format_percent(metrics.avg_trade_return, dp),
        metrics.avg_trade_return,
    );

    table.to_string()
}

/// Formats a comparison table showing strategy vs benchmark
///
/// Shows both metrics side by side with difference column.
pub fn format_comparison_table(
    strategy: &BacktestMetrics,
    benchmark: &BacktestMetrics,
    config: &MetricsTableConfig,
) -> String {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic);

    let mut headers = vec![
        Cell::new("Metric").add_attribute(Attribute::Bold),
        Cell::new("Strategy").add_attribute(Attribute::Bold),
    ];

    if config.show_benchmark {
        headers.push(Cell::new("Benchmark").add_attribute(Attribute::Bold));
    }

    if config.show_difference {
        headers.push(Cell::new("Difference").add_attribute(Attribute::Bold));
    }

    table.set_header(headers);

    add_comparison_row(
        &mut table,
        "Total Return",
        strategy.total_return,
        benchmark.total_return,
        config,
        true,
    );
    add_comparison_row(
        &mut table,
        "CAGR",
        strategy.cagr,
        benchmark.cagr,
        config,
        true,
    );
    add_comparison_row(
        &mut table,
        "Sharpe Ratio",
        strategy.sharpe_ratio,
        benchmark.sharpe_ratio,
        config,
        false,
    );
    add_comparison_row(
        &mut table,
        "Sortino Ratio",
        strategy.sortino_ratio,
        benchmark.sortino_ratio,
        config,
        false,
    );
    add_comparison_row(
        &mut table,
        "Max Drawdown",
        strategy.max_drawdown,
        benchmark.max_drawdown,
        config,
        true,
    );
    add_comparison_row(
        &mut table,
        "Calmar Ratio",
        strategy.calmar_ratio,
        benchmark.calmar_ratio,
        config,
        false,
    );
    add_comparison_row(
        &mut table,
        "Win Rate",
        strategy.win_rate,
        benchmark.win_rate,
        config,
        true,
    );
    add_comparison_row(
        &mut table,
        "Profit Factor",
        strategy.profit_factor,
        benchmark.profit_factor,
        config,
        false,
    );

    let mut row = vec![
        Cell::new("Number of Trades"),
        Cell::new(strategy.num_trades.to_string()),
    ];
    if config.show_benchmark {
        row.push(Cell::new(benchmark.num_trades.to_string()));
    }
    if config.show_difference {
        let diff = strategy.num_trades as i64 - benchmark.num_trades as i64;
        row.push(color_cell(&format!("{:+}", diff), diff as f64));
    }
    table.add_row(row);

    add_comparison_row(
        &mut table,
        "Avg Trade Return",
        strategy.avg_trade_return,
        benchmark.avg_trade_return,
        config,
        true,
    );

    table.to_string()
}

/// Prints metrics table to stdout
pub fn print_metrics_table(metrics: &BacktestMetrics) {
    println!(
        "{}",
        format_metrics_table(metrics, &MetricsTableConfig::default())
    );
}

/// Prints comparison table to stdout
pub fn print_comparison_table(strategy: &BacktestMetrics, benchmark: &BacktestMetrics) {
    println!(
        "{}",
        format_comparison_table(strategy, benchmark, &MetricsTableConfig::default())
    );
}

fn add_metric_row(table: &mut Table, name: &str, value: String, color_value: f64) {
    table.add_row(vec![Cell::new(name), color_cell(&value, color_value)]);
}

fn add_comparison_row(
    table: &mut Table,
    name: &str,
    strategy_value: f64,
    benchmark_value: f64,
    config: &MetricsTableConfig,
    is_percent: bool,
) {
    let dp = config.decimal_places;

    let format_value = |v: f64| {
        if is_percent {
            format_percent(v, dp)
        } else {
            format!("{:.dp$}", v, dp = dp)
        }
    };

    let mut row = vec![
        Cell::new(name),
        color_cell(&format_value(strategy_value), strategy_value),
    ];

    if config.show_benchmark {
        row.push(color_cell(&format_value(benchmark_value), benchmark_value));
    }

    if config.show_difference {
        let diff = strategy_value - benchmark_value;
        let diff_str = if is_percent {
            format_percent_signed(diff, dp)
        } else {
            format!("{:+.dp$}", diff, dp = dp)
        };
        // For max_drawdown, less negative is better, so invert the diff coloring
        let color_diff = if name == "Max Drawdown" { -diff } else { diff };
        row.push(color_cell(&diff_str, color_diff));
    }

    table.add_row(row);
}

fn color_cell(text: &str, value: f64) -> Cell {
    let cell = Cell::new(text);
    if value > 0.0 {
        cell.fg(Color::Green)
    } else if value < 0.0 {
        cell.fg(Color::Red)
    } else {
        cell
    }
}

fn format_percent(value: f64, decimals: usize) -> String {
    format!("{:.dp$}%", value * 100.0, dp = decimals)
}

fn format_percent_signed(value: f64, decimals: usize) -> String {
    format!("{:+.dp$}%", value * 100.0, dp = decimals)
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    fn sample_metrics() -> BacktestMetrics {
        BacktestMetrics {
            total_return: 0.25,
            cagr: 0.12,
            sharpe_ratio: 1.5,
            sortino_ratio: 2.1,
            max_drawdown: -0.15,
            calmar_ratio: 0.8,
            win_rate: 0.55,
            profit_factor: 1.8,
            num_trades: 42,
            avg_trade_return: 0.006,
        }
    }

    fn sample_benchmark() -> BacktestMetrics {
        BacktestMetrics {
            total_return: 0.10,
            cagr: 0.05,
            sharpe_ratio: 0.8,
            sortino_ratio: 1.0,
            max_drawdown: -0.20,
            calmar_ratio: 0.25,
            win_rate: 0.50,
            profit_factor: 1.2,
            num_trades: 12,
            avg_trade_return: 0.008,
        }
    }

    #[test]
    fn test_format_metrics_table_basic() {
        let metrics = sample_metrics();
        let config = MetricsTableConfig::default();
        let output = format_metrics_table(&metrics, &config);

        assert!(output.contains("Total Return"));
        assert!(output.contains("25.00%"));
        assert!(output.contains("Sharpe Ratio"));
        assert!(output.contains("1.50"));
        assert!(output.contains("Max Drawdown"));
        assert!(output.contains("-15.00%"));
        assert!(output.contains("42"));
    }

    #[test]
    fn test_format_metrics_table_decimal_places() {
        let metrics = sample_metrics();
        let mut config = MetricsTableConfig::default();
        config.decimal_places = 1;
        let output = format_metrics_table(&metrics, &config);

        assert!(output.contains("25.0%"));
        assert!(output.contains("1.5"));
    }

    #[test]
    fn test_format_comparison_table_basic() {
        let strategy = sample_metrics();
        let benchmark = sample_benchmark();
        let config = MetricsTableConfig::default();
        let output = format_comparison_table(&strategy, &benchmark, &config);

        assert!(output.contains("Strategy"));
        assert!(output.contains("Benchmark"));
        assert!(output.contains("Difference"));
        assert!(output.contains("25.00%"));
        assert!(output.contains("10.00%"));
        assert!(output.contains("+15.00%"));
    }

    #[test]
    fn test_format_comparison_table_without_benchmark() {
        let strategy = sample_metrics();
        let benchmark = sample_benchmark();
        let mut config = MetricsTableConfig::default();
        config.show_benchmark = false;
        let output = format_comparison_table(&strategy, &benchmark, &config);

        assert!(output.contains("Strategy"));
        assert!(!output.contains("Benchmark"));
        assert!(output.contains("Difference"));
    }

    #[test]
    fn test_format_comparison_table_without_difference() {
        let strategy = sample_metrics();
        let benchmark = sample_benchmark();
        let mut config = MetricsTableConfig::default();
        config.show_difference = false;
        let output = format_comparison_table(&strategy, &benchmark, &config);

        assert!(output.contains("Strategy"));
        assert!(output.contains("Benchmark"));
        assert!(!output.contains("Difference"));
    }

    #[test]
    fn test_format_metrics_zero_values() {
        let metrics = BacktestMetrics::default();
        let config = MetricsTableConfig::default();
        let output = format_metrics_table(&metrics, &config);

        assert!(output.contains("0.00%"));
        assert!(output.contains("0.00"));
        assert!(output.contains("0"));
    }

    #[test]
    fn test_format_metrics_negative_values() {
        let metrics = BacktestMetrics {
            total_return: -0.10,
            cagr: -0.05,
            sharpe_ratio: -0.5,
            sortino_ratio: -0.3,
            max_drawdown: -0.30,
            calmar_ratio: -0.2,
            win_rate: 0.35,
            profit_factor: 0.7,
            num_trades: 10,
            avg_trade_return: -0.01,
        };
        let config = MetricsTableConfig::default();
        let output = format_metrics_table(&metrics, &config);

        assert!(output.contains("-10.00%"));
        assert!(output.contains("-0.50"));
        assert!(output.contains("-30.00%"));
    }

    #[test]
    fn test_print_functions_no_panic() {
        let metrics = sample_metrics();
        let benchmark = sample_benchmark();

        // These should not panic
        let _ = format_metrics_table(&metrics, &MetricsTableConfig::default());
        let _ = format_comparison_table(&metrics, &benchmark, &MetricsTableConfig::default());
    }
}
