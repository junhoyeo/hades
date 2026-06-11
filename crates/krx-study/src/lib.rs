//! # krx-study — event-study runner for 너구리 trading rules
//!
//! Sweeps all anchor dates from 2023-07-01 (warmup guard) forward,
//! evaluates each P-code signal on a PIT-clamped view, computes
//! forward returns from the PARENT view (evaluation side, not signal input),
//! and produces per-study Markdown reports + a summary.
//!
//! Pre-registered criteria: trading-bot/docs/preregistration.md

pub mod controls;
pub mod forward;
pub mod labels;
pub mod stats;
pub mod sweep;
pub mod verdict;

pub mod s_p1;
pub mod s_p3_trail;
pub mod s_p4;
pub mod s_p5;
pub mod s_p6;
pub mod s_p9;
pub mod s_p10;
pub mod s_p11;
pub mod s_p12;
pub mod s_p13;
pub mod s_seasonality;

use std::path::{Path, PathBuf};

pub const SWEEP_START: i32 = 20230701; // first anchor date (lookbacks warm by then)

/// One study result row (per event / anchor).
#[derive(Clone, Debug)]
pub struct EventRow {
    /// Anchor date (signal date T).
    pub date: i32,
    /// Optional symbol (None for market-level studies).
    pub symbol: Option<String>,
    /// Forward returns close(T) → close(T+n) for n in {1,5,10,20}.
    /// EVALUATION SIDE: read from parent view, never passed into signals.
    pub ret1: Option<f64>,
    pub ret5: Option<f64>,
    pub ret10: Option<f64>,
    pub ret20: Option<f64>,
    /// Excess over control (signal mean − control mean), per horizon.
    pub exc1: Option<f64>,
    pub exc5: Option<f64>,
    pub exc10: Option<f64>,
    pub exc20: Option<f64>,
}

/// Per-study statistics table.
#[derive(Clone, Debug)]
pub struct StudyStats {
    pub n: usize,
    pub mean: f64,
    pub median: f64,
    pub std: f64,
    pub win_rate: f64,
    pub t_stat: f64,
}

impl StudyStats {
    pub fn compute(values: &[f64]) -> Option<Self> {
        let n = values.len();
        if n == 0 {
            return None;
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let mut sorted = values.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = if n % 2 == 0 {
            (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
        } else {
            sorted[n / 2]
        };
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
        let std = variance.sqrt();
        let win_rate = values.iter().filter(|&&v| v > 0.0).count() as f64 / n as f64;
        let t_stat = if std > 0.0 { mean / (std / (n as f64).sqrt()) } else { 0.0 };
        Some(StudyStats { n, mean, median, std, win_rate, t_stat })
    }
}

/// Paths bundle passed to each study.
pub struct StudyPaths {
    pub data_dir: PathBuf,
    pub corpus_dir: PathBuf,
    pub out_dir: PathBuf,
}

impl StudyPaths {
    pub fn new(data_dir: &Path, corpus_dir: &Path, out_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            corpus_dir: corpus_dir.to_path_buf(),
            out_dir: out_dir.to_path_buf(),
        }
    }
}

/// Headline result for summary.md
#[derive(Clone, Debug)]
pub struct StudyHeadline {
    pub name: &'static str,
    pub n: usize,
    pub primary_metric: String,
    pub verdict: verdict::Verdict,
    pub criterion: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn study_stats_basic() {
        let vals = vec![0.05, -0.02, 0.03, 0.01, -0.01];
        let s = StudyStats::compute(&vals).unwrap();
        assert_eq!(s.n, 5);
        assert!((s.mean - 0.012).abs() < 1e-10);
        assert!(s.win_rate > 0.5); // 3/5 positive
        assert!(s.t_stat.is_finite());
    }

    #[test]
    fn study_stats_empty() {
        assert!(StudyStats::compute(&[]).is_none());
    }
}
