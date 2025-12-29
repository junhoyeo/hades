//! Ranking utilities for cross-sectional momentum strategies.
//!
//! This module provides functions for selecting top/bottom stocks based on scores,
//! which is fundamental for momentum and factor-based backtesting strategies.
//!
//! # Example
//!
//! ```
//! use krx_backtest_core::ranking::top_k_indices;
//!
//! // Select top 2 stocks by momentum score
//! let scores = vec![0.1, 0.9, 0.5, 0.3];
//! let top2 = top_k_indices(&scores, 2);
//! assert_eq!(top2, vec![1, 2]); // indices of 0.9 and 0.5
//! ```
//!
//! # NaN Handling
//!
//! NaN values are treated as lowest priority and placed last. This is critical
//! for financial data where missing values are common.
//!
//! ```
//! use krx_backtest_core::ranking::top_k_indices;
//!
//! let scores = vec![0.5, f64::NAN, 0.9];
//! let top2 = top_k_indices(&scores, 2);
//! assert_eq!(top2, vec![2, 0]); // NaN at index 1 excluded
//! ```

/// Returns the indices of the k highest scores in descending order.
///
/// NaN values are treated as lowest priority and will only be included
/// if k exceeds the number of non-NaN values.
///
/// # Arguments
///
/// * `scores` - A slice of f64 scores to rank
/// * `k` - The number of top indices to return
///
/// # Returns
///
/// A `Vec<usize>` containing the indices of the top k scores, sorted by
/// score in descending order. If k > len(scores), returns all indices.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::ranking::top_k_indices;
///
/// // Basic usage: top 2 from 4 scores
/// let scores = vec![0.1, 0.9, 0.5, 0.3];
/// assert_eq!(top_k_indices(&scores, 2), vec![1, 2]);
///
/// // NaN handling: NaN excluded from selection
/// let scores_with_nan = vec![0.5, f64::NAN, 0.9];
/// assert_eq!(top_k_indices(&scores_with_nan, 2), vec![2, 0]);
///
/// // k > len: returns all non-NaN indices
/// let small = vec![0.3, 0.7];
/// assert_eq!(top_k_indices(&small, 10), vec![1, 0]);
///
/// // Empty array: returns empty vec
/// let empty: Vec<f64> = vec![];
/// assert_eq!(top_k_indices(&empty, 5), Vec::<usize>::new());
///
/// // All NaN: returns empty vec
/// let all_nan = vec![f64::NAN, f64::NAN];
/// assert_eq!(top_k_indices(&all_nan, 2), Vec::<usize>::new());
/// ```
#[inline]
pub fn top_k_indices(scores: &[f64], k: usize) -> Vec<usize> {
    if scores.is_empty() || k == 0 {
        return Vec::new();
    }

    let mut non_nan_indices: Vec<(usize, f64)> = scores
        .iter()
        .enumerate()
        .filter(|(_, score)| !score.is_nan())
        .map(|(idx, score)| (idx, *score))
        .collect();

    non_nan_indices.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let result_count = k.min(non_nan_indices.len());
    non_nan_indices
        .into_iter()
        .take(result_count)
        .map(|(idx, _)| idx)
        .collect()
}

/// Returns the indices of the k lowest scores in ascending order.
///
/// NaN values are completely excluded from selection - they are not treated
/// as the lowest values but simply removed from consideration.
///
/// # Arguments
///
/// * `scores` - A slice of f64 scores to rank
/// * `k` - The number of bottom indices to return
///
/// # Returns
///
/// A `Vec<usize>` containing the indices of the bottom k scores, sorted by
/// score in ascending order (lowest first). If k > number of non-NaN values,
/// returns all non-NaN indices.
///
/// # Examples
///
/// ```
/// use krx_backtest_core::ranking::bottom_k_indices;
///
/// // Basic usage: bottom 2 from 4 scores
/// let scores = vec![0.9, 0.1, 0.5, 0.3];
/// assert_eq!(bottom_k_indices(&scores, 2), vec![1, 3]);
///
/// // NaN handling: NaN excluded from selection
/// let scores_with_nan = vec![0.5, f64::NAN, 0.1, 0.9];
/// assert_eq!(bottom_k_indices(&scores_with_nan, 2), vec![2, 0]);
///
/// // k > len: returns all non-NaN indices
/// let small = vec![0.7, 0.3];
/// assert_eq!(bottom_k_indices(&small, 10), vec![1, 0]);
///
/// // Empty array: returns empty vec
/// let empty: Vec<f64> = vec![];
/// assert_eq!(bottom_k_indices(&empty, 5), Vec::<usize>::new());
///
/// // All NaN: returns empty vec
/// let all_nan = vec![f64::NAN, f64::NAN];
/// assert_eq!(bottom_k_indices(&all_nan, 2), Vec::<usize>::new());
/// ```
///
/// # Use Case: Value Strategy
///
/// In a value investing strategy, you might want to select stocks with
/// the lowest P/E ratios:
///
/// ```
/// use krx_backtest_core::ranking::bottom_k_indices;
///
/// // P/E ratios: Samsung(0.9), SK Hynix(0.1), LG(0.5), Hyundai(0.3)
/// let pe_ratios = vec![12.5, 8.2, f64::NAN, 15.3, 10.1];
/// let value_stocks = bottom_k_indices(&pe_ratios, 2);
/// assert_eq!(value_stocks, vec![1, 4]); // Lowest P/E stocks
/// ```
#[inline]
pub fn bottom_k_indices(scores: &[f64], k: usize) -> Vec<usize> {
    if scores.is_empty() || k == 0 {
        return Vec::new();
    }

    let mut non_nan_indices: Vec<(usize, f64)> = scores
        .iter()
        .enumerate()
        .filter(|(_, score)| !score.is_nan())
        .map(|(idx, score)| (idx, *score))
        .collect();

    non_nan_indices.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let result_count = k.min(non_nan_indices.len());
    non_nan_indices
        .into_iter()
        .take(result_count)
        .map(|(idx, _)| idx)
        .collect()
}

/// Epsilon tolerance for floating-point comparisons when grouping tied values.
///
/// Values within this tolerance are considered equal for ranking purposes.
const RANK_EPSILON: f64 = 1e-9;

/// Compute fractional ranks in descending order, matching pandas `rank(method='average', ascending=False)`.
///
/// Assigns ranks starting from 1 for the highest value. When ties occur,
/// all tied values receive the average of the ranks they would occupy.
///
/// # Arguments
///
/// * `values` - A slice of f64 values to rank
///
/// # Returns
///
/// A `Vec<f64>` of the same length as input, containing fractional ranks.
/// - NaN values in input receive NaN as their rank
/// - Highest value gets rank 1.0
/// - Tied values get the average of their would-be ranks
///
/// # Algorithm
///
/// 1. Sort values descending by value (highest first)
/// 2. Assign ranks 1, 2, 3, ... in sorted order
/// 3. For ties (values equal within epsilon), average their ranks
/// 4. Map ranks back to original indices
///
/// # Examples
///
/// ```
/// use krx_backtest_core::ranking::fractional_rank_descending;
///
/// // Basic example with ties (pandas behavior)
/// let values = vec![10.0, 30.0, 20.0, 30.0];
/// let ranks = fractional_rank_descending(&values);
/// // 30.0 (highest) at indices 1,3 → tied for ranks 1,2 → avg = 1.5
/// // 20.0 at index 2 → rank 3
/// // 10.0 (lowest) at index 0 → rank 4
/// assert!((ranks[0] - 4.0).abs() < 1e-9);  // 10.0 → rank 4
/// assert!((ranks[1] - 1.5).abs() < 1e-9); // 30.0 → rank 1.5
/// assert!((ranks[2] - 3.0).abs() < 1e-9);  // 20.0 → rank 3
/// assert!((ranks[3] - 1.5).abs() < 1e-9); // 30.0 → rank 1.5
///
/// // NaN handling: NaN values receive NaN rank
/// let with_nan = vec![10.0, f64::NAN, 30.0];
/// let ranks = fractional_rank_descending(&with_nan);
/// assert!((ranks[0] - 2.0).abs() < 1e-9); // 10.0 → rank 2
/// assert!(ranks[1].is_nan());              // NaN → NaN
/// assert!((ranks[2] - 1.0).abs() < 1e-9); // 30.0 → rank 1
///
/// // Empty array returns empty vec
/// let empty: Vec<f64> = vec![];
/// assert!(fractional_rank_descending(&empty).is_empty());
/// ```
///
/// # Pandas Compatibility
///
/// This function matches the behavior of:
/// ```python
/// import pandas as pd
/// pd.Series([10.0, 30.0, 20.0, 30.0]).rank(method='average', ascending=False)
/// # Result: [4.0, 1.5, 3.0, 1.5]
/// ```
///
/// # Korean Market Usage (한국 시장)
///
/// Used for quantile-based factor investing strategies where stocks are
/// ranked by factor scores (momentum, value, quality, etc.) and the top
/// quantile is selected for the long portfolio.
#[inline]
pub fn fractional_rank_descending(values: &[f64]) -> Vec<f64> {
    // Handle empty input
    if values.is_empty() {
        return Vec::new();
    }

    let n = values.len();
    let mut result = vec![f64::NAN; n];

    // Collect non-NaN values with their original indices
    let mut indexed_values: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter(|&(_, &v)| !v.is_nan())
        .map(|(i, &v)| (i, v))
        .collect();

    // Handle case where all values are NaN
    if indexed_values.is_empty() {
        return result; // All NaN
    }

    // Sort by value descending (highest first)
    indexed_values.sort_by(|a, b| {
        b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
    });

    // Assign ranks with tie handling (method='average')
    let non_nan_count = indexed_values.len();
    let mut i = 0;

    while i < non_nan_count {
        // Find the end of the current tie group
        let group_start = i;
        let group_value = indexed_values[i].1;

        while i < non_nan_count {
            let diff = (indexed_values[i].1 - group_value).abs();
            if diff > RANK_EPSILON {
                break;
            }
            i += 1;
        }
        let group_end = i;

        // Calculate average rank for this tie group
        // Ranks are 1-indexed: positions group_start+1 to group_end (inclusive)
        // Average = (start_rank + end_rank) / 2 = ((start+1) + end) / 2
        let start_rank = (group_start + 1) as f64;
        let end_rank = group_end as f64;
        let avg_rank = (start_rank + end_rank) / 2.0;

        // Assign the average rank to all members of this tie group
        for item in &indexed_values[group_start..group_end] {
            let original_index = item.0;
            result[original_index] = avg_rank;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_top_k_indices_basic() {
        let scores = vec![0.1, 0.9, 0.5, 0.3];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![1, 2]);
    }

    #[test]
    fn test_top_k_indices_with_nan() {
        let scores = vec![0.5, f64::NAN, 0.9];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![2, 0]);
    }

    #[test]
    fn test_top_k_indices_empty_array() {
        let scores: Vec<f64> = vec![];
        let result = top_k_indices(&scores, 5);
        assert!(result.is_empty());
    }

    #[test]
    fn test_top_k_indices_k_zero() {
        let scores = vec![0.1, 0.9, 0.5];
        let result = top_k_indices(&scores, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_top_k_indices_k_greater_than_len() {
        let scores = vec![0.3, 0.7];
        let result = top_k_indices(&scores, 10);
        assert_eq!(result, vec![1, 0]);
    }

    #[test]
    fn test_top_k_indices_all_nan() {
        let scores = vec![f64::NAN, f64::NAN, f64::NAN];
        let result = top_k_indices(&scores, 2);
        assert!(result.is_empty());
    }

    #[test]
    fn test_top_k_indices_single_element() {
        let scores = vec![0.5];
        let result = top_k_indices(&scores, 1);
        assert_eq!(result, vec![0]);
    }

    #[test]
    fn test_top_k_indices_single_nan() {
        let scores = vec![f64::NAN];
        let result = top_k_indices(&scores, 1);
        assert!(result.is_empty());
    }

    #[test]
    fn test_top_k_indices_with_ties() {
        let scores = vec![0.5, 0.5, 0.9, 0.5];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result[0], 2);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn test_top_k_indices_all_same() {
        let scores = vec![0.5, 0.5, 0.5, 0.5];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result.len(), 2);
        assert_eq!(result, vec![0, 1]);
    }

    #[test]
    fn test_top_k_indices_nan_at_start() {
        let scores = vec![f64::NAN, 0.3, 0.9, 0.5];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![2, 3]);
    }

    #[test]
    fn test_top_k_indices_nan_at_end() {
        let scores = vec![0.3, 0.9, 0.5, f64::NAN];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![1, 2]);
    }

    #[test]
    fn test_top_k_indices_multiple_nan() {
        let scores = vec![f64::NAN, 0.3, f64::NAN, 0.9, f64::NAN, 0.5];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![3, 5]);
    }

    #[test]
    fn test_top_k_indices_nan_mixed_with_values() {
        let scores = vec![0.1, f64::NAN, 0.9, f64::NAN, 0.5, f64::NAN, 0.3];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result, vec![2, 4, 6]);
    }

    #[test]
    fn test_top_k_indices_with_infinity() {
        let scores = vec![0.5, f64::INFINITY, 0.9, f64::NEG_INFINITY];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result, vec![1, 2, 0]);
    }

    #[test]
    fn test_top_k_indices_with_negative_values() {
        let scores = vec![-0.5, -0.1, -0.9, 0.0];
        let result = top_k_indices(&scores, 2);
        assert_eq!(result, vec![3, 1]);
    }

    #[test]
    fn test_top_k_indices_mixed_positive_negative() {
        let scores = vec![-1.0, 2.0, -0.5, 1.0, 0.0];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result, vec![1, 3, 4]);
    }

    #[test]
    fn test_top_k_indices_momentum_scores() {
        let momentum_scores = vec![
            0.15,
            -0.05,
            0.23,
            f64::NAN,
            0.08,
            0.31,
            -0.12,
            0.19,
            f64::NAN,
            0.25,
        ];
        let top5 = top_k_indices(&momentum_scores, 5);
        assert_eq!(top5, vec![5, 9, 2, 7, 0]);
    }

    #[test]
    fn test_top_k_indices_large_k_with_nan() {
        let scores = vec![0.5, f64::NAN, 0.9, f64::NAN];
        let result = top_k_indices(&scores, 10);
        assert_eq!(result, vec![2, 0]);
    }

    #[test]
    fn test_top_k_indices_exact_k_equals_non_nan() {
        let scores = vec![0.1, f64::NAN, 0.9, f64::NAN, 0.5];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result, vec![2, 4, 0]);
    }

    #[test]
    fn test_top_k_indices_deterministic() {
        let scores = vec![0.1, 0.9, 0.5, 0.3, 0.7];
        let expected = vec![1, 4, 2];
        
        for _ in 0..10 {
            let result = top_k_indices(&scores, 3);
            assert_eq!(result, expected);
        }
    }

    #[test]
    fn test_top_k_indices_stable_on_ties() {
        let scores = vec![0.5, 0.5, 0.5];
        let result = top_k_indices(&scores, 3);
        assert_eq!(result, vec![0, 1, 2]);
    }

    #[test]
    fn test_bottom_k_indices_basic() {
        let scores = vec![0.9, 0.1, 0.5, 0.3];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![1, 3]);
    }

    #[test]
    fn test_bottom_k_indices_with_nan() {
        let scores = vec![0.5, f64::NAN, 0.1, 0.9];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![2, 0]);
    }

    #[test]
    fn test_bottom_k_indices_empty_array() {
        let scores: Vec<f64> = vec![];
        let result = bottom_k_indices(&scores, 5);
        assert!(result.is_empty());
    }

    #[test]
    fn test_bottom_k_indices_k_zero() {
        let scores = vec![0.1, 0.9, 0.5];
        let result = bottom_k_indices(&scores, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_bottom_k_indices_k_greater_than_len() {
        let scores = vec![0.7, 0.3];
        let result = bottom_k_indices(&scores, 10);
        assert_eq!(result, vec![1, 0]);
    }

    #[test]
    fn test_bottom_k_indices_all_nan() {
        let scores = vec![f64::NAN, f64::NAN, f64::NAN];
        let result = bottom_k_indices(&scores, 2);
        assert!(result.is_empty());
    }

    #[test]
    fn test_bottom_k_indices_single_element() {
        let scores = vec![0.5];
        let result = bottom_k_indices(&scores, 1);
        assert_eq!(result, vec![0]);
    }

    #[test]
    fn test_bottom_k_indices_single_nan() {
        let scores = vec![f64::NAN];
        let result = bottom_k_indices(&scores, 1);
        assert!(result.is_empty());
    }

    #[test]
    fn test_bottom_k_indices_with_ties() {
        let scores = vec![0.5, 0.5, 0.1, 0.5];
        let result = bottom_k_indices(&scores, 3);
        assert_eq!(result[0], 2);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn test_bottom_k_indices_all_same() {
        let scores = vec![0.5, 0.5, 0.5, 0.5];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result.len(), 2);
        assert_eq!(result, vec![0, 1]);
    }

    #[test]
    fn test_bottom_k_indices_nan_at_start() {
        let scores = vec![f64::NAN, 0.9, 0.3, 0.5];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![2, 3]);
    }

    #[test]
    fn test_bottom_k_indices_nan_at_end() {
        let scores = vec![0.9, 0.3, 0.5, f64::NAN];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![1, 2]);
    }

    #[test]
    fn test_bottom_k_indices_multiple_nan() {
        let scores = vec![f64::NAN, 0.9, f64::NAN, 0.1, f64::NAN, 0.5];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![3, 5]);
    }

    #[test]
    fn test_bottom_k_indices_with_infinity() {
        let scores = vec![0.5, f64::INFINITY, 0.1, f64::NEG_INFINITY];
        let result = bottom_k_indices(&scores, 3);
        assert_eq!(result, vec![3, 2, 0]);
    }

    #[test]
    fn test_bottom_k_indices_with_negative_values() {
        let scores = vec![-0.5, -0.1, -0.9, 0.0];
        let result = bottom_k_indices(&scores, 2);
        assert_eq!(result, vec![2, 0]);
    }

    #[test]
    fn test_bottom_k_indices_mixed_positive_negative() {
        let scores = vec![-1.0, 2.0, -0.5, 1.0, 0.0];
        let result = bottom_k_indices(&scores, 3);
        assert_eq!(result, vec![0, 2, 4]);
    }

    #[test]
    fn test_bottom_k_indices_value_strategy() {
        let pe_ratios = vec![
            12.5,
            8.2,
            f64::NAN,
            15.3,
            10.1,
            f64::NAN,
            7.8,
            11.2,
        ];
        let bottom3 = bottom_k_indices(&pe_ratios, 3);
        assert_eq!(bottom3, vec![6, 1, 4]);
    }

    #[test]
    fn test_bottom_k_indices_large_k_with_nan() {
        let scores = vec![0.5, f64::NAN, 0.1, f64::NAN];
        let result = bottom_k_indices(&scores, 10);
        assert_eq!(result, vec![2, 0]);
    }

    #[test]
    fn test_bottom_k_indices_exact_k_equals_non_nan() {
        let scores = vec![0.9, f64::NAN, 0.1, f64::NAN, 0.5];
        let result = bottom_k_indices(&scores, 3);
        assert_eq!(result, vec![2, 4, 0]);
    }

    #[test]
    fn test_bottom_k_indices_deterministic() {
        let scores = vec![0.9, 0.1, 0.5, 0.7, 0.3];
        let expected = vec![1, 4, 2];
        
        for _ in 0..10 {
            let result = bottom_k_indices(&scores, 3);
            assert_eq!(result, expected);
        }
    }

    #[test]
    fn test_bottom_k_indices_stable_on_ties() {
        let scores = vec![0.5, 0.5, 0.5];
        let result = bottom_k_indices(&scores, 3);
        assert_eq!(result, vec![0, 1, 2]);
    }

    #[test]
    fn test_top_and_bottom_complementary() {
        let scores = vec![0.1, 0.9, 0.3, 0.7, 0.5];
        let top2 = top_k_indices(&scores, 2);
        let bottom2 = bottom_k_indices(&scores, 2);
        
        assert_eq!(top2, vec![1, 3]);
        assert_eq!(bottom2, vec![0, 2]);
        
        let top_set: std::collections::HashSet<_> = top2.into_iter().collect();
        let bottom_set: std::collections::HashSet<_> = bottom2.into_iter().collect();
        assert!(top_set.is_disjoint(&bottom_set));
    }

    #[test]
    fn test_fractional_rank_descending_required_case() {
        let values = vec![10.0, 30.0, 20.0, 30.0];
        let ranks = fractional_rank_descending(&values);
        
        assert_eq!(ranks.len(), 4);
        assert!((ranks[0] - 4.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 1.5).abs() < RANK_EPSILON);
        assert!((ranks[2] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[3] - 1.5).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_empty() {
        let values: Vec<f64> = vec![];
        let ranks = fractional_rank_descending(&values);
        assert!(ranks.is_empty());
    }

    #[test]
    fn test_fractional_rank_descending_single_value() {
        let values = vec![42.0];
        let ranks = fractional_rank_descending(&values);
        assert_eq!(ranks.len(), 1);
        assert!((ranks[0] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_no_ties() {
        let values = vec![10.0, 20.0, 30.0, 40.0];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 4.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[2] - 2.0).abs() < RANK_EPSILON);
        assert!((ranks[3] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_all_same() {
        let values = vec![50.0, 50.0, 50.0, 50.0];
        let ranks = fractional_rank_descending(&values);
        
        for rank in &ranks {
            assert!((rank - 2.5).abs() < RANK_EPSILON);
        }
    }

    #[test]
    fn test_fractional_rank_descending_all_nan() {
        let values = vec![f64::NAN, f64::NAN, f64::NAN];
        let ranks = fractional_rank_descending(&values);
        
        assert_eq!(ranks.len(), 3);
        for rank in &ranks {
            assert!(rank.is_nan());
        }
    }

    #[test]
    fn test_fractional_rank_descending_with_nan() {
        let values = vec![10.0, f64::NAN, 30.0];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 2.0).abs() < RANK_EPSILON);
        assert!(ranks[1].is_nan());
        assert!((ranks[2] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_triple_tie() {
        let values = vec![10.0, 20.0, 20.0, 20.0, 30.0];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 5.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[2] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[3] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[4] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_two_tie_groups() {
        let values = vec![10.0, 10.0, 30.0, 30.0];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 3.5).abs() < RANK_EPSILON);
        assert!((ranks[1] - 3.5).abs() < RANK_EPSILON);
        assert!((ranks[2] - 1.5).abs() < RANK_EPSILON);
        assert!((ranks[3] - 1.5).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_negative_values() {
        let values = vec![-10.0, -5.0, 0.0, 5.0];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 4.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[2] - 2.0).abs() < RANK_EPSILON);
        assert!((ranks[3] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_infinity() {
        let values = vec![f64::NEG_INFINITY, 0.0, f64::INFINITY];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 3.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 2.0).abs() < RANK_EPSILON);
        assert!((ranks[2] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_epsilon_tolerance() {
        let values = vec![1.0, 1.0 + 1e-10, 1.0 - 1e-10];
        let ranks = fractional_rank_descending(&values);
        
        for rank in &ranks {
            assert!((rank - 2.0).abs() < RANK_EPSILON);
        }
    }

    #[test]
    fn test_fractional_rank_descending_larger_than_epsilon() {
        let values = vec![1.0, 1.0 + 1e-8];
        let ranks = fractional_rank_descending(&values);
        
        assert!((ranks[0] - 2.0).abs() < RANK_EPSILON);
        assert!((ranks[1] - 1.0).abs() < RANK_EPSILON);
    }

    #[test]
    fn test_fractional_rank_descending_preserves_length() {
        for len in 0..20 {
            let values: Vec<f64> = (0..len).map(|i| i as f64).collect();
            let ranks = fractional_rank_descending(&values);
            assert_eq!(ranks.len(), len);
        }
    }
}
