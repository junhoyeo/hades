//! Statistical helper functions for event studies.

/// Rank-based AUC (Wilcoxon/Mann-Whitney estimate).
/// `pos` = scores for positive class, `neg` = scores for negative class.
/// Returns AUC in [0,1]. 0.5 = random; >0.5 = higher scores predict positive.
pub fn rank_auc(pos: &[f64], neg: &[f64]) -> f64 {
    if pos.is_empty() || neg.is_empty() {
        return 0.5;
    }
    let mut count = 0u64;
    for &p in pos {
        for &n in neg {
            if p > n {
                count += 2;
            } else if (p - n).abs() < f64::EPSILON {
                count += 1;
            }
        }
    }
    count as f64 / (2.0 * pos.len() as f64 * neg.len() as f64)
}

/// Median of a slice (clones and sorts).
pub fn median(vals: &[f64]) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut sorted = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = sorted.len();
    if n % 2 == 0 {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    } else {
        sorted[n / 2]
    }
}

/// Simple bootstrap 95% CI for the mean (n_boot resamples).
/// Returns (lower, upper). Uses a deterministic LCG (no external deps).
pub fn bootstrap_ci_mean(vals: &[f64], n_boot: usize) -> (f64, f64) {
    if vals.is_empty() {
        return (0.0, 0.0);
    }
    let n = vals.len();
    let mut means: Vec<f64> = Vec::with_capacity(n_boot);
    let mut rng: u64 = 0xdeadbeef_cafebabe;
    for _ in 0..n_boot {
        let s: f64 = (0..n)
            .map(|_| {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                vals[(rng as usize) % n]
            })
            .sum();
        means.push(s / n as f64);
    }
    means.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let lo = means[(n_boot as f64 * 0.025) as usize];
    let hi_idx = ((n_boot as f64 * 0.975) as usize).min(n_boot - 1);
    let hi = means[hi_idx];
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auc_perfect_separation() {
        let pos = vec![1.0, 2.0, 3.0];
        let neg = vec![0.0, -1.0, -2.0];
        let auc = rank_auc(&pos, &neg);
        assert!((auc - 1.0).abs() < 1e-10, "perfect AUC should be 1.0, got {auc}");
    }

    #[test]
    fn auc_random() {
        let pos = vec![0.5f64; 100];
        let neg = vec![0.5f64; 100];
        let auc = rank_auc(&pos, &neg);
        assert!((auc - 0.5).abs() < 0.01, "identical scores → AUC≈0.5, got {auc}");
    }

    #[test]
    fn auc_empty() {
        assert_eq!(rank_auc(&[], &[1.0]), 0.5);
        assert_eq!(rank_auc(&[1.0], &[]), 0.5);
    }

    #[test]
    fn median_odd() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    }

    #[test]
    fn median_even() {
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
    }
}
