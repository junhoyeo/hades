//! Parameter sweep (파라미터 스윕) for backtest optimization.
//!
//! Grid search over parameter combinations to find optimal backtest settings.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Configuration for parameter sweep grid search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SweepConfig {
    /// Lookback periods to test (in trading days)
    pub lookback_range: Vec<usize>,
    /// Number of top stocks to select
    pub top_k_range: Vec<usize>,
}

impl SweepConfig {
    pub fn new(lookback_range: Vec<usize>, top_k_range: Vec<usize>) -> Self {
        Self {
            lookback_range,
            top_k_range,
        }
    }

    pub fn default_ranges() -> Self {
        Self {
            lookback_range: vec![5, 10, 20, 30, 60],
            top_k_range: vec![5, 10, 15, 20],
        }
    }

    pub fn combinations(&self) -> Vec<(usize, usize)> {
        let mut combos = Vec::with_capacity(self.lookback_range.len() * self.top_k_range.len());
        for &lookback in &self.lookback_range {
            for &top_k in &self.top_k_range {
                combos.push((lookback, top_k));
            }
        }
        combos
    }

    pub fn num_combinations(&self) -> usize {
        self.lookback_range.len() * self.top_k_range.len()
    }
}

impl Default for SweepConfig {
    fn default() -> Self {
        Self::default_ranges()
    }
}

/// Result from a single parameter combination backtest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SweepResult {
    pub lookback: usize,
    pub top_k: usize,
    pub total_return: f64,
    pub sharpe_ratio: f64,
}

impl SweepResult {
    pub fn new(lookback: usize, top_k: usize, total_return: f64, sharpe_ratio: f64) -> Self {
        Self {
            lookback,
            top_k,
            total_return,
            sharpe_ratio,
        }
    }
}

impl Default for SweepResult {
    fn default() -> Self {
        Self {
            lookback: 0,
            top_k: 0,
            total_return: 0.0,
            sharpe_ratio: 0.0,
        }
    }
}

/// Runs parameter sweep in parallel over all combinations.
///
/// The `executor` function receives (lookback, top_k) and returns (total_return, sharpe_ratio).
/// Results are sorted by Sharpe ratio in descending order.
pub fn run_parameter_sweep<F>(config: &SweepConfig, executor: F) -> Vec<SweepResult>
where
    F: Fn(usize, usize) -> (f64, f64) + Sync,
{
    let combinations = config.combinations();

    let mut results: Vec<SweepResult> = combinations
        .par_iter()
        .map(|&(lookback, top_k)| {
            let (total_return, sharpe_ratio) = executor(lookback, top_k);
            SweepResult::new(lookback, top_k, total_return, sharpe_ratio)
        })
        .collect();

    results.sort_by(|a, b| {
        b.sharpe_ratio
            .partial_cmp(&a.sharpe_ratio)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    results
}

/// Runs parameter sweep sequentially (for testing/debugging).
pub fn run_parameter_sweep_sequential<F>(config: &SweepConfig, executor: F) -> Vec<SweepResult>
where
    F: Fn(usize, usize) -> (f64, f64),
{
    let combinations = config.combinations();

    let mut results: Vec<SweepResult> = combinations
        .iter()
        .map(|&(lookback, top_k)| {
            let (total_return, sharpe_ratio) = executor(lookback, top_k);
            SweepResult::new(lookback, top_k, total_return, sharpe_ratio)
        })
        .collect();

    results.sort_by(|a, b| {
        b.sharpe_ratio
            .partial_cmp(&a.sharpe_ratio)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    results
}

/// Returns the best result by Sharpe ratio from sweep results.
pub fn best_by_sharpe(results: &[SweepResult]) -> Option<&SweepResult> {
    results.first()
}

/// Returns the best result by total return from sweep results.
pub fn best_by_return(results: &[SweepResult]) -> Option<&SweepResult> {
    results.iter().max_by(|a, b| {
        a.total_return
            .partial_cmp(&b.total_return)
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// Filters results to only those with positive Sharpe ratio.
pub fn filter_positive_sharpe(results: &[SweepResult]) -> Vec<&SweepResult> {
    results.iter().filter(|r| r.sharpe_ratio > 0.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sweep_config_default_ranges() {
        let config = SweepConfig::default_ranges();
        assert_eq!(config.lookback_range, vec![5, 10, 20, 30, 60]);
        assert_eq!(config.top_k_range, vec![5, 10, 15, 20]);
    }

    #[test]
    fn test_sweep_config_combinations() {
        let config = SweepConfig::new(vec![5, 10], vec![3, 5]);
        let combos = config.combinations();
        assert_eq!(combos.len(), 4);
        assert!(combos.contains(&(5, 3)));
        assert!(combos.contains(&(5, 5)));
        assert!(combos.contains(&(10, 3)));
        assert!(combos.contains(&(10, 5)));
    }

    #[test]
    fn test_sweep_config_num_combinations() {
        let config = SweepConfig::new(vec![5, 10, 20], vec![5, 10]);
        assert_eq!(config.num_combinations(), 6);
    }

    #[test]
    fn test_sweep_config_empty() {
        let config = SweepConfig::new(vec![], vec![]);
        assert_eq!(config.combinations().len(), 0);
        assert_eq!(config.num_combinations(), 0);
    }

    #[test]
    fn test_sweep_result_new() {
        let result = SweepResult::new(20, 10, 0.15, 1.5);
        assert_eq!(result.lookback, 20);
        assert_eq!(result.top_k, 10);
        assert!((result.total_return - 0.15).abs() < 1e-10);
        assert!((result.sharpe_ratio - 1.5).abs() < 1e-10);
    }

    #[test]
    fn test_sweep_result_default() {
        let result = SweepResult::default();
        assert_eq!(result.lookback, 0);
        assert_eq!(result.top_k, 0);
        assert_eq!(result.total_return, 0.0);
        assert_eq!(result.sharpe_ratio, 0.0);
    }

    #[test]
    fn test_run_parameter_sweep_basic() {
        let config = SweepConfig::new(vec![5, 10], vec![3, 5]);

        let results = run_parameter_sweep(&config, |lookback, top_k| {
            let sharpe = (lookback as f64 * 0.1) + (top_k as f64 * 0.05);
            let ret = sharpe * 0.5;
            (ret, sharpe)
        });

        assert_eq!(results.len(), 4);
        assert!(results[0].sharpe_ratio >= results[1].sharpe_ratio);
        assert!(results[1].sharpe_ratio >= results[2].sharpe_ratio);
        assert!(results[2].sharpe_ratio >= results[3].sharpe_ratio);
    }

    #[test]
    fn test_run_parameter_sweep_sorted_by_sharpe_descending() {
        let config = SweepConfig::new(vec![5, 10, 20], vec![5, 10]);

        let results = run_parameter_sweep(&config, |lookback, _top_k| {
            let sharpe = lookback as f64;
            (0.1, sharpe)
        });

        for i in 1..results.len() {
            assert!(
                results[i - 1].sharpe_ratio >= results[i].sharpe_ratio,
                "Results should be sorted by Sharpe descending"
            );
        }
    }

    #[test]
    fn test_run_parameter_sweep_sequential_matches_parallel() {
        let config = SweepConfig::new(vec![5, 10, 20], vec![5, 10]);

        let mock_executor = |lookback: usize, top_k: usize| {
            let sharpe = (lookback * top_k) as f64 / 100.0;
            let ret = sharpe * 0.5;
            (ret, sharpe)
        };

        let parallel_results = run_parameter_sweep(&config, mock_executor);
        let sequential_results = run_parameter_sweep_sequential(&config, mock_executor);

        assert_eq!(parallel_results.len(), sequential_results.len());
        for (p, s) in parallel_results.iter().zip(sequential_results.iter()) {
            assert_eq!(p.lookback, s.lookback);
            assert_eq!(p.top_k, s.top_k);
            assert!((p.total_return - s.total_return).abs() < 1e-10);
            assert!((p.sharpe_ratio - s.sharpe_ratio).abs() < 1e-10);
        }
    }

    #[test]
    fn test_run_parameter_sweep_empty_config() {
        let config = SweepConfig::new(vec![], vec![]);
        let results = run_parameter_sweep(&config, |_, _| (0.0, 0.0));
        assert!(results.is_empty());
    }

    #[test]
    fn test_run_parameter_sweep_with_negative_sharpe() {
        let config = SweepConfig::new(vec![5, 10], vec![5]);

        let results = run_parameter_sweep(&config, |lookback, _| {
            if lookback == 5 {
                (0.1, 1.5)
            } else {
                (-0.1, -0.5)
            }
        });

        assert_eq!(results.len(), 2);
        assert!(results[0].sharpe_ratio > 0.0);
        assert!(results[1].sharpe_ratio < 0.0);
    }

    #[test]
    fn test_best_by_sharpe() {
        let config = SweepConfig::new(vec![5, 10, 20], vec![5]);

        let results = run_parameter_sweep(&config, |lookback, _| {
            let sharpe = lookback as f64 / 10.0;
            (sharpe * 0.5, sharpe)
        });

        let best = best_by_sharpe(&results).unwrap();
        assert_eq!(best.lookback, 20);
        assert!((best.sharpe_ratio - 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_best_by_sharpe_empty() {
        let results: Vec<SweepResult> = vec![];
        assert!(best_by_sharpe(&results).is_none());
    }

    #[test]
    fn test_best_by_return() {
        let results = vec![
            SweepResult::new(5, 5, 0.10, 1.0),
            SweepResult::new(10, 5, 0.25, 0.8),
            SweepResult::new(20, 5, 0.15, 1.2),
        ];

        let best = best_by_return(&results).unwrap();
        assert_eq!(best.lookback, 10);
        assert!((best.total_return - 0.25).abs() < 1e-10);
    }

    #[test]
    fn test_best_by_return_empty() {
        let results: Vec<SweepResult> = vec![];
        assert!(best_by_return(&results).is_none());
    }

    #[test]
    fn test_filter_positive_sharpe() {
        let results = vec![
            SweepResult::new(5, 5, 0.10, 1.5),
            SweepResult::new(10, 5, -0.05, -0.3),
            SweepResult::new(20, 5, 0.15, 0.8),
            SweepResult::new(30, 5, 0.0, 0.0),
        ];

        let positive = filter_positive_sharpe(&results);
        assert_eq!(positive.len(), 2);
        assert!(positive.iter().all(|r| r.sharpe_ratio > 0.0));
    }

    #[test]
    fn test_filter_positive_sharpe_all_negative() {
        let results = vec![
            SweepResult::new(5, 5, -0.10, -1.5),
            SweepResult::new(10, 5, -0.05, -0.3),
        ];

        let positive = filter_positive_sharpe(&results);
        assert!(positive.is_empty());
    }

    #[test]
    fn test_sweep_config_serialization() {
        let config = SweepConfig::default_ranges();
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: SweepConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }

    #[test]
    fn test_sweep_result_serialization() {
        let result = SweepResult::new(20, 10, 0.15, 1.5);
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: SweepResult = serde_json::from_str(&json).unwrap();
        assert_eq!(result, deserialized);
    }

    #[test]
    fn test_sweep_config_default_trait() {
        let default = SweepConfig::default();
        let explicit = SweepConfig::default_ranges();
        assert_eq!(default, explicit);
    }

    #[test]
    fn test_run_parameter_sweep_large_grid() {
        let config = SweepConfig::new(
            vec![5, 10, 15, 20, 25, 30, 40, 50, 60],
            vec![5, 10, 15, 20, 25, 30],
        );

        assert_eq!(config.num_combinations(), 54);

        let results = run_parameter_sweep(&config, |lookback, top_k| {
            let sharpe = (lookback as f64).sqrt() * (top_k as f64).sqrt() / 10.0;
            (sharpe * 0.1, sharpe)
        });

        assert_eq!(results.len(), 54);

        for i in 1..results.len() {
            assert!(results[i - 1].sharpe_ratio >= results[i].sharpe_ratio);
        }
    }

    #[test]
    fn test_sweep_result_clone() {
        let original = SweepResult::new(20, 10, 0.15, 1.5);
        let cloned = original.clone();
        assert_eq!(original, cloned);
    }

    #[test]
    fn test_sweep_config_clone() {
        let original = SweepConfig::default_ranges();
        let cloned = original.clone();
        assert_eq!(original, cloned);
    }

    #[test]
    fn test_nan_sharpe_handling() {
        let config = SweepConfig::new(vec![5, 10], vec![5]);

        let results = run_parameter_sweep(&config, |lookback, _| {
            if lookback == 5 {
                (0.0, f64::NAN)
            } else {
                (0.1, 1.0)
            }
        });

        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_parameter_sweep_all_combinations_present() {
        let config = SweepConfig::new(vec![5, 10], vec![3, 7]);

        let results = run_parameter_sweep(&config, |lookback, top_k| {
            (lookback as f64 / 100.0, top_k as f64 / 10.0)
        });

        let combos: Vec<(usize, usize)> = results.iter().map(|r| (r.lookback, r.top_k)).collect();

        assert!(combos.contains(&(5, 3)));
        assert!(combos.contains(&(5, 7)));
        assert!(combos.contains(&(10, 3)));
        assert!(combos.contains(&(10, 7)));
    }
}
