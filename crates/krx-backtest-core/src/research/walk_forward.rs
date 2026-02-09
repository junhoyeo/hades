//! Walk-forward testing (워크포워드 테스트) for backtest validation.
//!
//! Walk-forward testing is a technique to validate trading strategies by dividing
//! data into rolling windows with in-sample (training) and out-of-sample (testing) periods.
//!
//! # Concept
//!
//! ```text
//! |-------- in-sample --------| out-sample |
//!                       |-------- in-sample --------| out-sample |
//!                                             |-------- in-sample --------| out-sample |
//! ```
//!
//! For each window:
//! 1. Optimize/train on in-sample period
//! 2. Test on out-of-sample period (no lookahead)
//! 3. Aggregate out-of-sample results for realistic performance estimate
//!
//! # Features
//!
//! - **Rolling Windows**: Configurable in-sample and out-of-sample periods
//! - **Parallel Execution**: Leverages Rayon for efficient multi-core processing
//! - **Aggregated Metrics**: Average return, Sharpe, stability ratio, etc.
//!
//! # Example
//!
//! ```rust,ignore
//! use krx_backtest_core::research::{WalkForwardConfig, run_walk_forward_test};
//!
//! let config = WalkForwardConfig::new(12, 3); // 12-month in-sample, 3-month out-sample
//!
//! let result = run_walk_forward_test(&config, |in_start, in_end, out_start, out_end| {
//!     // Run backtest with these date ranges
//!     // Return (in_sample_return, in_sample_sharpe, out_sample_return, out_sample_sharpe)
//!     (0.15, 1.2, 0.05, 0.8)
//! });
//!
//! println!("Avg OOS Return: {:.2}%", result.avg_out_sample_return * 100.0);
//! println!("Stability Ratio: {:.2}", result.stability_ratio);
//! ```

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Configuration for walk-forward testing.
///
/// # Fields
///
/// - `in_sample_months`: Number of months for in-sample (training) period
/// - `out_sample_months`: Number of months for out-of-sample (testing) period
/// - `total_windows`: Optional limit on number of windows (None = all possible)
/// - `start_date`: Optional start date in YYYYMMDD format
/// - `end_date`: Optional end date in YYYYMMDD format
/// - `step_months`: Number of months to step forward between windows (default: out_sample_months)
///
/// # Example
///
/// ```rust
/// use krx_backtest_core::research::WalkForwardConfig;
///
/// // 12-month in-sample, 3-month out-sample, sliding by 3 months
/// let config = WalkForwardConfig::new(12, 3);
///
/// assert_eq!(config.in_sample_months, 12);
/// assert_eq!(config.out_sample_months, 3);
/// assert_eq!(config.step_months, 3); // defaults to out_sample_months
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WalkForwardConfig {
    /// Number of months for in-sample (training) period
    pub in_sample_months: usize,
    /// Number of months for out-of-sample (testing) period
    pub out_sample_months: usize,
    /// Optional limit on number of windows
    pub total_windows: Option<usize>,
    /// Optional start date (YYYYMMDD format).
    ///
    /// **Best practice**: Use first-of-month dates (e.g., 20230101, 20230201) for
    /// predictable window generation. When `start_date` is set, windows are filtered
    /// such that `in_sample_start >= start_date`. Mid-month dates will exclude
    /// any window whose in-sample period would start before this date.
    pub start_date: Option<i32>,
    /// Optional end date (YYYYMMDD format).
    ///
    /// **Best practice**: Use first-of-month dates (e.g., 20231201) for predictable
    /// window generation. When `end_date` is set, windows are filtered such that
    /// `out_sample_end <= end_date`. Mid-month dates (e.g., 20231215) will behave
    /// identically to the first-of-month they fall into, since window boundaries
    /// are always aligned to month start dates from `month_starts`.
    ///
    /// **Note on the `break` optimization**: The `generate_windows()` method uses
    /// `break` when `out_end > end_date` because:
    /// 1. `sorted_months` is sorted ascending
    /// 2. `step_months > 0` (protected by debug_assert)
    /// 3. `idx` monotonically increases
    /// 4. Therefore `out_end` is strictly increasing, making further iterations pointless
    pub end_date: Option<i32>,
    /// Number of months to step forward between windows (default: out_sample_months)
    pub step_months: usize,
}

impl WalkForwardConfig {
    /// Creates a new walk-forward configuration.
    ///
    /// Step months defaults to `out_sample_months` for non-overlapping out-of-sample periods.
    ///
    /// # Arguments
    ///
    /// * `in_sample_months` - Number of months for training period
    /// * `out_sample_months` - Number of months for testing period
    ///
    /// # Example
    ///
    /// ```rust
    /// use krx_backtest_core::research::WalkForwardConfig;
    ///
    /// let config = WalkForwardConfig::new(12, 3);
    /// assert_eq!(config.in_sample_months, 12);
    /// assert_eq!(config.out_sample_months, 3);
    /// ```
    pub fn new(in_sample_months: usize, out_sample_months: usize) -> Self {
        Self {
            in_sample_months,
            out_sample_months,
            total_windows: None,
            start_date: None,
            end_date: None,
            step_months: out_sample_months, // Non-overlapping by default
        }
    }

    /// Creates a configuration with custom step size.
    ///
    /// Use `step_months < out_sample_months` for overlapping windows.
    ///
    /// # Example
    ///
    /// ```rust
    /// use krx_backtest_core::research::WalkForwardConfig;
    ///
    /// // 12-month in-sample, 3-month out-sample, sliding by 1 month
    /// let config = WalkForwardConfig::with_step(12, 3, 1);
    /// assert_eq!(config.step_months, 1);
    /// ```
    pub fn with_step(
        in_sample_months: usize,
        out_sample_months: usize,
        step_months: usize,
    ) -> Self {
        Self {
            in_sample_months,
            out_sample_months,
            total_windows: None,
            start_date: None,
            end_date: None,
            step_months,
        }
    }

    /// Sets the maximum number of windows.
    ///
    /// # Example
    ///
    /// ```rust
    /// use krx_backtest_core::research::WalkForwardConfig;
    ///
    /// let config = WalkForwardConfig::new(12, 3).with_max_windows(10);
    /// assert_eq!(config.total_windows, Some(10));
    /// ```
    pub fn with_max_windows(mut self, max: usize) -> Self {
        self.total_windows = Some(max);
        self
    }

    /// Sets the date range.
    ///
    /// # Example
    ///
    /// ```rust
    /// use krx_backtest_core::research::WalkForwardConfig;
    ///
    /// let config = WalkForwardConfig::new(12, 3)
    ///     .with_date_range(20200101, 20241231);
    /// assert_eq!(config.start_date, Some(20200101));
    /// assert_eq!(config.end_date, Some(20241231));
    /// ```
    pub fn with_date_range(mut self, start: i32, end: i32) -> Self {
        self.start_date = Some(start);
        self.end_date = Some(end);
        self
    }

    /// Returns the total window size in months (in-sample + out-sample).
    #[inline]
    pub fn window_size_months(&self) -> usize {
        self.in_sample_months + self.out_sample_months
    }

    /// Generates window date ranges given a list of available month boundaries.
    ///
    /// Month boundaries are expected as YYYYMMDD dates representing the first trading day of each month.
    /// The input is automatically sorted if not already sorted.
    ///
    /// # Date Boundary Enforcement
    ///
    /// If `start_date` is set, only windows where `in_sample_start >= start_date` are included.
    /// If `end_date` is set, only windows where `out_sample_end <= end_date` are included.
    ///
    /// Returns a vector of (in_start, in_end, out_start, out_end) tuples.
    ///
    /// # Example
    ///
    /// ```rust
    /// use krx_backtest_core::research::WalkForwardConfig;
    ///
    /// let config = WalkForwardConfig::new(3, 1)
    ///     .with_date_range(20200301, 20200601);
    ///
    /// let months = vec![
    ///     20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
    /// ];
    ///
    /// let windows = config.generate_windows(&months);
    ///
    /// // Only windows within the date range are included
    /// assert!(windows.iter().all(|w| w.in_sample_start >= 20200301));
    /// assert!(windows.iter().all(|w| w.out_sample_end <= 20200601));
    /// ```
    pub fn generate_windows(&self, month_starts: &[i32]) -> Vec<WindowRange> {
        // Runtime guards: prevent infinite loop if any of these are 0
        // (debug_assert! is compiled out in release builds, so we need real checks)
        if self.step_months == 0 || self.in_sample_months == 0 || self.out_sample_months == 0 {
            return Vec::new();
        }

        debug_assert!(
            self.step_months > 0,
            "step_months must be > 0 for the break optimization to be correct"
        );

        if month_starts.len() < self.window_size_months() + 1 {
            return vec![];
        }

        let mut sorted_months: Vec<i32> = month_starts.to_vec();
        sorted_months.sort_unstable();
        sorted_months.dedup();

        if sorted_months.len() < self.window_size_months() + 1 {
            return vec![];
        }

        let mut windows = Vec::new();
        let mut idx = 0;

        while idx + self.window_size_months() < sorted_months.len() {
            let in_start = sorted_months[idx];
            let in_end = sorted_months[idx + self.in_sample_months];
            let out_start = sorted_months[idx + self.in_sample_months];
            let out_end = sorted_months[idx + self.in_sample_months + self.out_sample_months];

            if let Some(start_date) = self.start_date
                && in_start < start_date
            {
                idx += self.step_months;
                continue;
            }

            if let Some(end_date) = self.end_date
                && out_end > end_date
            {
                break;
            }

            windows.push(WindowRange {
                window_index: windows.len(),
                in_sample_start: in_start,
                in_sample_end: in_end,
                out_sample_start: out_start,
                out_sample_end: out_end,
            });

            idx += self.step_months;

            if let Some(max) = self.total_windows
                && windows.len() >= max
            {
                break;
            }
        }

        windows
    }
}

impl Default for WalkForwardConfig {
    /// Default configuration: 12-month in-sample, 3-month out-sample.
    fn default() -> Self {
        Self::new(12, 3)
    }
}

/// Date range for a single walk-forward window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRange {
    /// Zero-based index of this window
    pub window_index: usize,
    /// Start date of in-sample period (YYYYMMDD)
    pub in_sample_start: i32,
    /// End date of in-sample period (YYYYMMDD, exclusive - first day of out-sample)
    pub in_sample_end: i32,
    /// Start date of out-of-sample period (YYYYMMDD)
    pub out_sample_start: i32,
    /// End date of out-of-sample period (YYYYMMDD, exclusive)
    pub out_sample_end: i32,
}

impl WindowRange {
    /// Creates a new window range.
    pub fn new(
        window_index: usize,
        in_sample_start: i32,
        in_sample_end: i32,
        out_sample_start: i32,
        out_sample_end: i32,
    ) -> Self {
        Self {
            window_index,
            in_sample_start,
            in_sample_end,
            out_sample_start,
            out_sample_end,
        }
    }
}

/// Result from a single walk-forward window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WalkForwardWindow {
    /// Zero-based index of this window
    pub window_index: usize,
    /// Start date of in-sample period (YYYYMMDD)
    pub in_sample_start: i32,
    /// End date of in-sample period (YYYYMMDD)
    pub in_sample_end: i32,
    /// Start date of out-of-sample period (YYYYMMDD)
    pub out_sample_start: i32,
    /// End date of out-of-sample period (YYYYMMDD)
    pub out_sample_end: i32,
    /// In-sample total return
    pub in_sample_return: f64,
    /// In-sample Sharpe ratio
    pub in_sample_sharpe: f64,
    /// Out-of-sample total return
    pub out_sample_return: f64,
    /// Out-of-sample Sharpe ratio
    pub out_sample_sharpe: f64,
}

impl WalkForwardWindow {
    /// Creates a new window result.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        window_index: usize,
        in_sample_start: i32,
        in_sample_end: i32,
        out_sample_start: i32,
        out_sample_end: i32,
        in_sample_return: f64,
        in_sample_sharpe: f64,
        out_sample_return: f64,
        out_sample_sharpe: f64,
    ) -> Self {
        Self {
            window_index,
            in_sample_start,
            in_sample_end,
            out_sample_start,
            out_sample_end,
            in_sample_return,
            in_sample_sharpe,
            out_sample_return,
            out_sample_sharpe,
        }
    }

    /// Returns the efficiency ratio (out-sample return / in-sample return).
    ///
    /// Values close to 1.0 indicate consistent performance.
    /// Values < 1.0 suggest overfitting to in-sample data.
    #[inline]
    pub fn efficiency_ratio(&self) -> f64 {
        if self.in_sample_return.abs() < 1e-10 {
            0.0
        } else {
            self.out_sample_return / self.in_sample_return
        }
    }

    /// Returns the Sharpe decay (in-sample Sharpe - out-sample Sharpe).
    ///
    /// Higher values indicate potential overfitting.
    #[inline]
    pub fn sharpe_decay(&self) -> f64 {
        self.in_sample_sharpe - self.out_sample_sharpe
    }
}

impl Default for WalkForwardWindow {
    fn default() -> Self {
        Self {
            window_index: 0,
            in_sample_start: 0,
            in_sample_end: 0,
            out_sample_start: 0,
            out_sample_end: 0,
            in_sample_return: 0.0,
            in_sample_sharpe: 0.0,
            out_sample_return: 0.0,
            out_sample_sharpe: 0.0,
        }
    }
}

/// Aggregated results from walk-forward testing.
///
/// Contains both individual window results and aggregate statistics
/// that help assess strategy robustness and potential overfitting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WalkForwardResult {
    /// Individual window results
    pub windows: Vec<WalkForwardWindow>,
    /// Average in-sample return across all windows
    pub avg_in_sample_return: f64,
    /// Average out-of-sample return across all windows
    pub avg_out_sample_return: f64,
    /// Average in-sample Sharpe ratio
    pub avg_in_sample_sharpe: f64,
    /// Average out-of-sample Sharpe ratio
    pub avg_out_sample_sharpe: f64,
    /// Stability ratio: avg OOS return / avg IS return (values near 1.0 indicate robust strategy)
    pub stability_ratio: f64,
    /// Sharpe stability: avg OOS Sharpe / avg IS Sharpe
    pub sharpe_stability: f64,
    /// Percentage of windows with positive out-of-sample return
    pub pct_positive_oos: f64,
    /// Standard deviation of out-of-sample returns
    pub oos_return_std: f64,
    /// Total number of windows
    pub num_windows: usize,
}

impl WalkForwardResult {
    /// Creates a new aggregated result from individual window results.
    pub fn from_windows(windows: Vec<WalkForwardWindow>) -> Self {
        if windows.is_empty() {
            return Self::default();
        }

        let num_windows = windows.len();
        let n = num_windows as f64;

        // Calculate averages
        let avg_in_sample_return: f64 = windows.iter().map(|w| w.in_sample_return).sum::<f64>() / n;
        let avg_out_sample_return: f64 =
            windows.iter().map(|w| w.out_sample_return).sum::<f64>() / n;
        let avg_in_sample_sharpe: f64 = windows.iter().map(|w| w.in_sample_sharpe).sum::<f64>() / n;
        let avg_out_sample_sharpe: f64 =
            windows.iter().map(|w| w.out_sample_sharpe).sum::<f64>() / n;

        // Stability ratio: how well does IS performance translate to OOS
        let stability_ratio = if avg_in_sample_return.abs() < 1e-10 {
            0.0
        } else {
            avg_out_sample_return / avg_in_sample_return
        };

        // Sharpe stability
        let sharpe_stability = if avg_in_sample_sharpe.abs() < 1e-10 {
            0.0
        } else {
            avg_out_sample_sharpe / avg_in_sample_sharpe
        };

        // Percentage positive OOS
        let positive_count = windows.iter().filter(|w| w.out_sample_return > 0.0).count();
        let pct_positive_oos = positive_count as f64 / n;

        // OOS return standard deviation
        let variance: f64 = windows
            .iter()
            .map(|w| (w.out_sample_return - avg_out_sample_return).powi(2))
            .sum::<f64>()
            / n;
        let oos_return_std = variance.sqrt();

        Self {
            windows,
            avg_in_sample_return,
            avg_out_sample_return,
            avg_in_sample_sharpe,
            avg_out_sample_sharpe,
            stability_ratio,
            sharpe_stability,
            pct_positive_oos,
            oos_return_std,
            num_windows,
        }
    }

    /// Returns the total compounded out-of-sample return.
    ///
    /// This represents what an investor would have earned by following
    /// the strategy through all out-of-sample periods sequentially.
    #[inline]
    pub fn compounded_oos_return(&self) -> f64 {
        self.windows
            .iter()
            .fold(1.0, |acc, w| acc * (1.0 + w.out_sample_return))
            - 1.0
    }

    /// Returns true if the strategy shows signs of robustness.
    ///
    /// Criteria:
    /// - Stability ratio >= 0.5 (OOS performance at least 50% of IS)
    /// - At least 50% of windows are profitable
    /// - Average OOS Sharpe > 0
    #[inline]
    pub fn is_robust(&self) -> bool {
        self.stability_ratio >= 0.5
            && self.pct_positive_oos >= 0.5
            && self.avg_out_sample_sharpe > 0.0
    }

    /// Returns true if the strategy shows signs of overfitting.
    ///
    /// Criteria:
    /// - Stability ratio < 0.3 (OOS < 30% of IS)
    /// - OR Sharpe stability < 0.3
    #[inline]
    pub fn is_overfit(&self) -> bool {
        self.stability_ratio < 0.3 || self.sharpe_stability < 0.3
    }
}

impl Default for WalkForwardResult {
    fn default() -> Self {
        Self {
            windows: vec![],
            avg_in_sample_return: 0.0,
            avg_out_sample_return: 0.0,
            avg_in_sample_sharpe: 0.0,
            avg_out_sample_sharpe: 0.0,
            stability_ratio: 0.0,
            sharpe_stability: 0.0,
            pct_positive_oos: 0.0,
            oos_return_std: 0.0,
            num_windows: 0,
        }
    }
}

/// Runs walk-forward testing in parallel over all windows.
///
/// The `executor` function receives (in_start, in_end, out_start, out_end) date ranges
/// and returns (in_sample_return, in_sample_sharpe, out_sample_return, out_sample_sharpe).
///
/// # Arguments
///
/// * `config` - Walk-forward configuration
/// * `month_starts` - List of month boundary dates (YYYYMMDD, first trading day of each month)
/// * `executor` - Function that runs backtest for given date ranges
///
/// # Returns
///
/// `WalkForwardResult` containing all window results and aggregated statistics.
///
/// # Example
///
/// ```rust,ignore
/// use krx_backtest_core::research::{WalkForwardConfig, run_walk_forward_test};
///
/// let config = WalkForwardConfig::new(12, 3);
/// let months = vec![20200101, 20200201, 20200301, /* ... */ 20241201, 20250101];
///
/// let result = run_walk_forward_test(&config, &months, |in_start, in_end, out_start, out_end| {
///     // Run strategy optimization on in_start..in_end
///     // Test on out_start..out_end
///     (0.15, 1.2, 0.05, 0.8) // (is_return, is_sharpe, oos_return, oos_sharpe)
/// });
///
/// println!("Windows: {}", result.num_windows);
/// println!("Avg OOS Return: {:.2}%", result.avg_out_sample_return * 100.0);
/// ```
pub fn run_walk_forward_test<F>(
    config: &WalkForwardConfig,
    month_starts: &[i32],
    executor: F,
) -> WalkForwardResult
where
    F: Fn(i32, i32, i32, i32) -> (f64, f64, f64, f64) + Sync,
{
    let window_ranges = config.generate_windows(month_starts);

    if window_ranges.is_empty() {
        return WalkForwardResult::default();
    }

    let windows: Vec<WalkForwardWindow> = window_ranges
        .par_iter()
        .map(|range| {
            let (is_return, is_sharpe, oos_return, oos_sharpe) = executor(
                range.in_sample_start,
                range.in_sample_end,
                range.out_sample_start,
                range.out_sample_end,
            );
            WalkForwardWindow::new(
                range.window_index,
                range.in_sample_start,
                range.in_sample_end,
                range.out_sample_start,
                range.out_sample_end,
                is_return,
                is_sharpe,
                oos_return,
                oos_sharpe,
            )
        })
        .collect();

    WalkForwardResult::from_windows(windows)
}

/// Runs walk-forward testing sequentially (for testing/debugging).
///
/// Same as [`run_walk_forward_test`] but without parallelization.
pub fn run_walk_forward_test_sequential<F>(
    config: &WalkForwardConfig,
    month_starts: &[i32],
    executor: F,
) -> WalkForwardResult
where
    F: Fn(i32, i32, i32, i32) -> (f64, f64, f64, f64),
{
    let window_ranges = config.generate_windows(month_starts);

    if window_ranges.is_empty() {
        return WalkForwardResult::default();
    }

    let windows: Vec<WalkForwardWindow> = window_ranges
        .iter()
        .map(|range| {
            let (is_return, is_sharpe, oos_return, oos_sharpe) = executor(
                range.in_sample_start,
                range.in_sample_end,
                range.out_sample_start,
                range.out_sample_end,
            );
            WalkForwardWindow::new(
                range.window_index,
                range.in_sample_start,
                range.in_sample_end,
                range.out_sample_start,
                range.out_sample_end,
                is_return,
                is_sharpe,
                oos_return,
                oos_sharpe,
            )
        })
        .collect();

    WalkForwardResult::from_windows(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // WalkForwardConfig tests
    // =========================================================================

    #[test]
    fn test_walk_forward_config_new() {
        let config = WalkForwardConfig::new(12, 3);
        assert_eq!(config.in_sample_months, 12);
        assert_eq!(config.out_sample_months, 3);
        assert_eq!(config.step_months, 3); // Defaults to out_sample_months
        assert!(config.total_windows.is_none());
        assert!(config.start_date.is_none());
        assert!(config.end_date.is_none());
    }

    #[test]
    fn test_walk_forward_config_with_step() {
        let config = WalkForwardConfig::with_step(12, 3, 1);
        assert_eq!(config.in_sample_months, 12);
        assert_eq!(config.out_sample_months, 3);
        assert_eq!(config.step_months, 1);
    }

    #[test]
    fn test_walk_forward_config_with_max_windows() {
        let config = WalkForwardConfig::new(12, 3).with_max_windows(5);
        assert_eq!(config.total_windows, Some(5));
    }

    #[test]
    fn test_walk_forward_config_with_date_range() {
        let config = WalkForwardConfig::new(12, 3).with_date_range(20200101, 20241231);
        assert_eq!(config.start_date, Some(20200101));
        assert_eq!(config.end_date, Some(20241231));
    }

    #[test]
    fn test_walk_forward_config_window_size_months() {
        let config = WalkForwardConfig::new(12, 3);
        assert_eq!(config.window_size_months(), 15);
    }

    #[test]
    fn test_walk_forward_config_default() {
        let config = WalkForwardConfig::default();
        assert_eq!(config.in_sample_months, 12);
        assert_eq!(config.out_sample_months, 3);
    }

    #[test]
    fn test_walk_forward_config_generate_windows_basic() {
        let config = WalkForwardConfig::new(3, 1); // 3-month IS, 1-month OOS
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        // With 7 months and window size of 4, step size 1:
        // Window 0: [0..3] IS, [3..4] OOS
        // Window 1: [1..4] IS, [4..5] OOS
        // Window 2: [2..5] IS, [5..6] OOS
        assert_eq!(windows.len(), 3);

        assert_eq!(windows[0].in_sample_start, 20200101);
        assert_eq!(windows[0].in_sample_end, 20200401);
        assert_eq!(windows[0].out_sample_start, 20200401);
        assert_eq!(windows[0].out_sample_end, 20200501);

        assert_eq!(windows[1].in_sample_start, 20200201);
        assert_eq!(windows[2].in_sample_start, 20200301);
    }

    #[test]
    fn test_walk_forward_config_generate_windows_with_max() {
        let config = WalkForwardConfig::new(3, 1).with_max_windows(2);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);
        assert_eq!(windows.len(), 2); // Limited by max_windows
    }

    #[test]
    fn test_walk_forward_config_generate_windows_insufficient_data() {
        let config = WalkForwardConfig::new(12, 3); // Needs 16 months
        let months: Vec<i32> = vec![20200101, 20200201, 20200301]; // Only 3 months

        let windows = config.generate_windows(&months);
        assert!(windows.is_empty());
    }

    #[test]
    fn test_generate_windows_zero_step_months_returns_empty() {
        let config = WalkForwardConfig::with_step(12, 3, 0);
        let months: Vec<i32> = (0..24).map(|i| 20200101 + i * 100).collect();

        let windows = config.generate_windows(&months);
        assert!(windows.is_empty());
    }

    #[test]
    fn test_generate_windows_zero_in_sample_months_returns_empty() {
        let config = WalkForwardConfig {
            in_sample_months: 0,
            out_sample_months: 3,
            total_windows: None,
            start_date: None,
            end_date: None,
            step_months: 3,
        };
        let months: Vec<i32> = (0..24).map(|i| 20200101 + i * 100).collect();

        let windows = config.generate_windows(&months);
        assert!(windows.is_empty());
    }

    #[test]
    fn test_generate_windows_zero_out_sample_months_returns_empty() {
        let config = WalkForwardConfig {
            in_sample_months: 12,
            out_sample_months: 0,
            total_windows: None,
            start_date: None,
            end_date: None,
            step_months: 3,
        };
        let months: Vec<i32> = (0..24).map(|i| 20200101 + i * 100).collect();

        let windows = config.generate_windows(&months);
        assert!(windows.is_empty());
    }

    #[test]
    fn test_walk_forward_config_serialization() {
        let config = WalkForwardConfig::new(12, 3).with_max_windows(10);
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: WalkForwardConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }

    #[test]
    fn test_generate_windows_with_start_date_boundary() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20200301, 20201231);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        assert!(!windows.is_empty());
        for window in &windows {
            assert!(
                window.in_sample_start >= 20200301,
                "in_sample_start {} should be >= 20200301",
                window.in_sample_start
            );
        }
        assert_eq!(windows[0].in_sample_start, 20200301);
    }

    #[test]
    fn test_generate_windows_with_end_date_boundary() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20200101, 20200501);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        assert!(!windows.is_empty());
        for window in &windows {
            assert!(
                window.out_sample_end <= 20200501,
                "out_sample_end {} should be <= 20200501",
                window.out_sample_end
            );
        }
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].out_sample_end, 20200501);
    }

    #[test]
    fn test_generate_windows_with_both_date_boundaries() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20200201, 20200701);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701, 20200801,
        ];

        let windows = config.generate_windows(&months);

        assert!(!windows.is_empty());
        for window in &windows {
            assert!(
                window.in_sample_start >= 20200201,
                "in_sample_start {} should be >= 20200201",
                window.in_sample_start
            );
            assert!(
                window.out_sample_end <= 20200701,
                "out_sample_end {} should be <= 20200701",
                window.out_sample_end
            );
        }
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].in_sample_start, 20200201);
        assert_eq!(windows[0].out_sample_end, 20200601);
        assert_eq!(windows[1].in_sample_start, 20200301);
        assert_eq!(windows[1].out_sample_end, 20200701);
    }

    #[test]
    fn test_generate_windows_with_unsorted_month_starts() {
        let config = WalkForwardConfig::new(3, 1);
        let unsorted_months: Vec<i32> = vec![
            20200301, 20200101, 20200501, 20200201, 20200401, 20200701, 20200601,
        ];

        let windows = config.generate_windows(&unsorted_months);

        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].in_sample_start, 20200101);
        assert_eq!(windows[0].out_sample_end, 20200501);
        assert_eq!(windows[1].in_sample_start, 20200201);
        assert_eq!(windows[2].in_sample_start, 20200301);
    }

    #[test]
    fn test_generate_windows_with_duplicate_month_starts() {
        let config = WalkForwardConfig::new(3, 1);
        let months_with_dupes: Vec<i32> = vec![
            20200101, 20200101, 20200201, 20200301, 20200301, 20200401, 20200501, 20200601,
            20200701,
        ];

        let windows = config.generate_windows(&months_with_dupes);

        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].in_sample_start, 20200101);
    }

    #[test]
    fn test_generate_windows_date_range_excludes_all() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20210101, 20210601);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        assert!(windows.is_empty());
    }

    #[test]
    fn test_generate_windows_date_range_too_narrow() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20200301, 20200401);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        assert!(windows.is_empty());
    }

    #[test]
    fn test_generate_windows_with_midmonth_end_date() {
        let config = WalkForwardConfig::new(3, 1).with_date_range(20200101, 20200515);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let windows = config.generate_windows(&months);

        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].in_sample_start, 20200101);
        assert_eq!(windows[0].out_sample_end, 20200501);

        let config_first_of_month =
            WalkForwardConfig::new(3, 1).with_date_range(20200101, 20200501);
        let windows_fom = config_first_of_month.generate_windows(&months);
        assert_eq!(windows.len(), windows_fom.len());
        assert_eq!(windows[0].out_sample_end, windows_fom[0].out_sample_end);
    }

    // =========================================================================
    // WindowRange tests
    // =========================================================================

    #[test]
    fn test_window_range_new() {
        let range = WindowRange::new(0, 20200101, 20210101, 20210101, 20210401);
        assert_eq!(range.window_index, 0);
        assert_eq!(range.in_sample_start, 20200101);
        assert_eq!(range.in_sample_end, 20210101);
        assert_eq!(range.out_sample_start, 20210101);
        assert_eq!(range.out_sample_end, 20210401);
    }

    // =========================================================================
    // WalkForwardWindow tests
    // =========================================================================

    #[test]
    fn test_walk_forward_window_new() {
        let window = WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        );
        assert_eq!(window.window_index, 0);
        assert!((window.in_sample_return - 0.20).abs() < 1e-10);
        assert!((window.in_sample_sharpe - 1.5).abs() < 1e-10);
        assert!((window.out_sample_return - 0.10).abs() < 1e-10);
        assert!((window.out_sample_sharpe - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_walk_forward_window_default() {
        let window = WalkForwardWindow::default();
        assert_eq!(window.window_index, 0);
        assert_eq!(window.in_sample_return, 0.0);
        assert_eq!(window.out_sample_sharpe, 0.0);
    }

    #[test]
    fn test_walk_forward_window_efficiency_ratio() {
        let window = WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        );
        // OOS return / IS return = 0.10 / 0.20 = 0.5
        assert!((window.efficiency_ratio() - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_walk_forward_window_efficiency_ratio_zero_is() {
        let window = WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.0, 0.0, 0.10, 1.0,
        );
        assert_eq!(window.efficiency_ratio(), 0.0);
    }

    #[test]
    fn test_walk_forward_window_sharpe_decay() {
        let window = WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        );
        // IS Sharpe - OOS Sharpe = 1.5 - 1.0 = 0.5
        assert!((window.sharpe_decay() - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_walk_forward_window_serialization() {
        let window = WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        );
        let json = serde_json::to_string(&window).unwrap();
        let deserialized: WalkForwardWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(window, deserialized);
    }

    // =========================================================================
    // WalkForwardResult tests
    // =========================================================================

    #[test]
    fn test_walk_forward_result_from_windows_empty() {
        let result = WalkForwardResult::from_windows(vec![]);
        assert_eq!(result.num_windows, 0);
        assert_eq!(result.avg_out_sample_return, 0.0);
    }

    #[test]
    fn test_walk_forward_result_from_windows_single() {
        let windows = vec![WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        )];
        let result = WalkForwardResult::from_windows(windows);

        assert_eq!(result.num_windows, 1);
        assert!((result.avg_in_sample_return - 0.20).abs() < 1e-10);
        assert!((result.avg_out_sample_return - 0.10).abs() < 1e-10);
        assert!((result.avg_in_sample_sharpe - 1.5).abs() < 1e-10);
        assert!((result.avg_out_sample_sharpe - 1.0).abs() < 1e-10);
        assert!((result.stability_ratio - 0.5).abs() < 1e-10);
        assert!((result.pct_positive_oos - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_walk_forward_result_from_windows_multiple() {
        let windows = vec![
            WalkForwardWindow::new(
                0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
            ),
            WalkForwardWindow::new(
                1, 20200401, 20210401, 20210401, 20210701, 0.30, 2.0, 0.15, 1.2,
            ),
            WalkForwardWindow::new(
                2, 20200701, 20210701, 20210701, 20211001, 0.10, 0.8, -0.05, -0.3,
            ),
        ];
        let result = WalkForwardResult::from_windows(windows);

        assert_eq!(result.num_windows, 3);
        // Avg IS return = (0.20 + 0.30 + 0.10) / 3 = 0.2
        assert!((result.avg_in_sample_return - 0.2).abs() < 1e-10);
        // Avg OOS return = (0.10 + 0.15 - 0.05) / 3 = 0.0667
        assert!((result.avg_out_sample_return - 0.0667).abs() < 0.001);
        // 2 positive out of 3 = 66.7%
        assert!((result.pct_positive_oos - 0.6667).abs() < 0.001);
    }

    #[test]
    fn test_walk_forward_result_compounded_oos_return() {
        let windows = vec![
            WalkForwardWindow::new(
                0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
            ),
            WalkForwardWindow::new(
                1, 20200401, 20210401, 20210401, 20210701, 0.30, 2.0, 0.05, 0.8,
            ),
        ];
        let result = WalkForwardResult::from_windows(windows);

        // Compounded = (1 + 0.10) * (1 + 0.05) - 1 = 1.155 - 1 = 0.155
        assert!((result.compounded_oos_return() - 0.155).abs() < 1e-10);
    }

    #[test]
    fn test_walk_forward_result_is_robust() {
        let windows = vec![
            WalkForwardWindow::new(
                0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.12, 0.9,
            ),
            WalkForwardWindow::new(
                1, 20200401, 20210401, 20210401, 20210701, 0.30, 2.0, 0.15, 1.1,
            ),
        ];
        let result = WalkForwardResult::from_windows(windows);

        // Stability = avg_oos / avg_is = 0.135 / 0.25 = 0.54 (>= 0.5)
        // pct_positive = 100% (>= 50%)
        // avg_oos_sharpe = 1.0 (> 0)
        assert!(result.is_robust());
        assert!(!result.is_overfit());
    }

    #[test]
    fn test_walk_forward_result_is_overfit() {
        let windows = vec![
            WalkForwardWindow::new(
                0, 20200101, 20210101, 20210101, 20210401, 0.50, 2.5, 0.05, 0.3,
            ),
            WalkForwardWindow::new(
                1, 20200401, 20210401, 20210401, 20210701, 0.60, 3.0, 0.02, 0.1,
            ),
        ];
        let result = WalkForwardResult::from_windows(windows);

        // Stability = avg_oos / avg_is = 0.035 / 0.55 = 0.064 (< 0.3)
        assert!(result.is_overfit());
        assert!(!result.is_robust());
    }

    #[test]
    fn test_walk_forward_result_default() {
        let result = WalkForwardResult::default();
        assert_eq!(result.num_windows, 0);
        assert!(result.windows.is_empty());
        assert_eq!(result.avg_out_sample_return, 0.0);
    }

    #[test]
    fn test_walk_forward_result_serialization() {
        let windows = vec![WalkForwardWindow::new(
            0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
        )];
        let result = WalkForwardResult::from_windows(windows);
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: WalkForwardResult = serde_json::from_str(&json).unwrap();
        assert_eq!(result, deserialized);
    }

    // =========================================================================
    // run_walk_forward_test tests
    // =========================================================================

    #[test]
    fn test_run_walk_forward_test_basic() {
        let config = WalkForwardConfig::new(3, 1); // 3-month IS, 1-month OOS
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701,
        ];

        let result =
            run_walk_forward_test(&config, &months, |is_start, is_end, oos_start, oos_end| {
                // Simple mock executor
                let _dates = (is_start, is_end, oos_start, oos_end);
                (0.15, 1.2, 0.05, 0.8)
            });

        assert_eq!(result.num_windows, 3);
        assert!((result.avg_in_sample_return - 0.15).abs() < 1e-10);
        assert!((result.avg_out_sample_return - 0.05).abs() < 1e-10);
    }

    #[test]
    fn test_run_walk_forward_test_empty_months() {
        let config = WalkForwardConfig::new(12, 3);
        let months: Vec<i32> = vec![];

        let result = run_walk_forward_test(&config, &months, |_, _, _, _| (0.0, 0.0, 0.0, 0.0));

        assert_eq!(result.num_windows, 0);
    }

    #[test]
    fn test_run_walk_forward_test_insufficient_data() {
        let config = WalkForwardConfig::new(12, 3); // Needs 16 months
        let months: Vec<i32> = (0..10).map(|i| 20200101 + i * 100).collect();

        let result = run_walk_forward_test(&config, &months, |_, _, _, _| (0.0, 0.0, 0.0, 0.0));

        assert_eq!(result.num_windows, 0);
    }

    #[test]
    fn test_run_walk_forward_test_sequential_matches_parallel() {
        let config = WalkForwardConfig::new(2, 1); // 2-month IS, 1-month OOS
        let months: Vec<i32> = vec![20200101, 20200201, 20200301, 20200401, 20200501, 20200601];

        let mock_executor = |is_start: i32, _is_end: i32, _oos_start: i32, _oos_end: i32| {
            // Deterministic based on is_start
            let seed = is_start as f64;
            let is_return = seed / 1e8;
            let is_sharpe = seed / 2e8;
            let oos_return = seed / 3e8;
            let oos_sharpe = seed / 4e8;
            (is_return, is_sharpe, oos_return, oos_sharpe)
        };

        let parallel_result = run_walk_forward_test(&config, &months, mock_executor);
        let sequential_result = run_walk_forward_test_sequential(&config, &months, mock_executor);

        assert_eq!(parallel_result.num_windows, sequential_result.num_windows);
        assert!(
            (parallel_result.avg_out_sample_return - sequential_result.avg_out_sample_return).abs()
                < 1e-10
        );
        assert!(
            (parallel_result.compounded_oos_return() - sequential_result.compounded_oos_return())
                .abs()
                < 1e-10
        );
    }

    #[test]
    fn test_run_walk_forward_test_with_varying_performance() {
        let config = WalkForwardConfig::new(3, 1);
        let months: Vec<i32> = vec![
            20200101, 20200201, 20200301, 20200401, 20200501, 20200601, 20200701, 20200801,
        ];

        let result = run_walk_forward_test(&config, &months, |is_start, _, _, _| {
            // Simulate varying performance
            match is_start {
                20200101 => (0.30, 2.0, 0.15, 1.5),   // Good window
                20200201 => (0.25, 1.5, 0.10, 1.0),   // OK window
                20200301 => (0.20, 1.2, 0.02, 0.3),   // Poor OOS window
                20200401 => (0.40, 2.5, -0.05, -0.2), // Negative OOS window
                _ => (0.10, 0.5, 0.05, 0.3),
            }
        });

        assert_eq!(result.num_windows, 4);
        // 3 out of 4 windows have positive OOS return = 75%
        assert!((result.pct_positive_oos - 0.75).abs() < 1e-10);
    }

    #[test]
    fn test_run_walk_forward_test_step_size() {
        // Non-overlapping: step = out_sample_months
        let config1 = WalkForwardConfig::new(2, 1); // step = 1
        let months: Vec<i32> = vec![20200101, 20200201, 20200301, 20200401, 20200501, 20200601];
        let result1 = run_walk_forward_test(&config1, &months, |_, _, _, _| (0.1, 0.5, 0.05, 0.3));

        // Overlapping: step = 1 (smaller than default)
        let config2 = WalkForwardConfig::with_step(2, 1, 1);
        let result2 = run_walk_forward_test(&config2, &months, |_, _, _, _| (0.1, 0.5, 0.05, 0.3));

        // Both should have same number of windows since step = out_sample_months in both cases
        assert_eq!(result1.num_windows, result2.num_windows);
    }

    #[test]
    fn test_walk_forward_oos_return_std() {
        let windows = vec![
            WalkForwardWindow::new(
                0, 20200101, 20210101, 20210101, 20210401, 0.20, 1.5, 0.10, 1.0,
            ),
            WalkForwardWindow::new(
                1, 20200401, 20210401, 20210401, 20210701, 0.30, 2.0, 0.20, 1.2,
            ),
            WalkForwardWindow::new(
                2, 20200701, 20210701, 20210701, 20211001, 0.10, 0.8, 0.00, 0.0,
            ),
        ];
        let result = WalkForwardResult::from_windows(windows);

        // OOS returns: 0.10, 0.20, 0.00 -> avg = 0.10
        // Variance = ((0.10-0.10)^2 + (0.20-0.10)^2 + (0.00-0.10)^2) / 3 = (0 + 0.01 + 0.01) / 3
        // Std = sqrt(0.02 / 3) = sqrt(0.00667) = 0.0816
        assert!((result.oos_return_std - 0.0816).abs() < 0.001);
    }
}
