//! Ensemble selection combining multiple selection methods with weights
//!
//! Allows combining momentum, volume breakout, and foreign flow methods
//! with configurable weights for multi-factor stock selection.

use super::SelectionMethod;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Configuration for ensemble selection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnsembleConfig {
    /// List of methods with their weights
    pub methods: Vec<WeightedMethod>,
}

impl EnsembleConfig {
    /// Create new ensemble config
    pub fn new(methods: Vec<WeightedMethod>) -> Self {
        Self { methods }
    }

    /// Normalize weights to sum to 1.0
    pub fn normalize(&mut self) {
        let total: f64 = self.methods.iter().map(|m| m.weight).sum();
        if total > 0.0 {
            for method in &mut self.methods {
                method.weight /= total;
            }
        }
    }

    /// Check if weights sum to approximately 1.0
    pub fn is_normalized(&self) -> bool {
        let total: f64 = self.methods.iter().map(|m| m.weight).sum();
        (total - 1.0).abs() < 0.001
    }
}

impl Default for EnsembleConfig {
    fn default() -> Self {
        Self {
            methods: vec![
                WeightedMethod {
                    method: SelectionMethod::Momentum,
                    weight: 0.5,
                },
                WeightedMethod {
                    method: SelectionMethod::VolumeBreakout,
                    weight: 0.5,
                },
            ],
        }
    }
}

/// A selection method with its weight in the ensemble
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightedMethod {
    /// The selection method to use
    pub method: SelectionMethod,

    /// Weight for this method (0.0 to 1.0)
    pub weight: f64,
}

impl WeightedMethod {
    pub fn new(method: SelectionMethod, weight: f64) -> Self {
        Self { method, weight }
    }
}

/// Scores from individual methods for a single stock
#[derive(Debug, Clone, Default)]
pub struct MethodScores {
    /// Symbol
    pub symbol: String,
    /// Scores from each method (method_name -> normalized score 0-100)
    pub scores: HashMap<String, f64>,
    /// Combined weighted score
    pub combined_score: f64,
}

/// Calculate ensemble scores for a list of candidates
///
/// # Arguments
/// * `candidates` - List of stock symbols to score
/// * `method_scores` - Pre-calculated scores from each method (method_name -> symbol -> score)
/// * `config` - Ensemble configuration with weights
///
/// # Returns
/// Sorted list of (symbol, combined_score) with highest scores first
pub fn ensemble_select(
    candidates: &[String],
    method_scores: &HashMap<String, HashMap<String, f64>>,
    config: &EnsembleConfig,
) -> Vec<(String, f64)> {
    let mut results: Vec<(String, f64)> = candidates
        .iter()
        .map(|symbol| {
            let combined_score = calculate_combined_score(symbol, method_scores, config);
            (symbol.clone(), combined_score)
        })
        .collect();

    // Sort by combined score descending
    results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    results
}

/// Calculate combined weighted score for a single stock
fn calculate_combined_score(
    symbol: &str,
    method_scores: &HashMap<String, HashMap<String, f64>>,
    config: &EnsembleConfig,
) -> f64 {
    let mut total_score = 0.0;
    let mut total_weight = 0.0;

    for weighted_method in &config.methods {
        let method_name = method_name(&weighted_method.method);

        if let Some(scores) = method_scores.get(&method_name) {
            if let Some(&score) = scores.get(symbol) {
                total_score += score * weighted_method.weight;
                total_weight += weighted_method.weight;
            }
        }
    }

    // Return weighted average, or 0 if no scores available
    if total_weight > 0.0 {
        total_score / total_weight * total_weight // Keep proportional to actual weights used
    } else {
        0.0
    }
}

fn method_name(method: &SelectionMethod) -> String {
    match method {
        SelectionMethod::Momentum => "momentum".to_string(),
        SelectionMethod::VolumeBreakout => "volume_breakout".to_string(),
        SelectionMethod::ForeignFlow(_) => "foreign_flow".to_string(),
        SelectionMethod::MeanReversion { .. } => "mean_reversion".to_string(),
        SelectionMethod::RelativeStrength { .. } => "relative_strength".to_string(),
        SelectionMethod::LowVolatility { .. } => "low_volatility".to_string(),
        SelectionMethod::Random => "random".to_string(),
    }
}

/// Select top N stocks from ensemble results
pub fn select_top_n(results: Vec<(String, f64)>, n: usize) -> Vec<String> {
    results
        .into_iter()
        .take(n)
        .map(|(symbol, _)| symbol)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ensemble_config_normalize() {
        let mut config = EnsembleConfig {
            methods: vec![
                WeightedMethod::new(SelectionMethod::Momentum, 2.0),
                WeightedMethod::new(SelectionMethod::VolumeBreakout, 3.0),
            ],
        };

        config.normalize();

        assert!((config.methods[0].weight - 0.4).abs() < 0.001);
        assert!((config.methods[1].weight - 0.6).abs() < 0.001);
        assert!(config.is_normalized());
    }

    #[test]
    fn test_ensemble_select() {
        let candidates = vec!["A".to_string(), "B".to_string(), "C".to_string()];

        let mut method_scores = HashMap::new();

        // Momentum scores
        let mut momentum = HashMap::new();
        momentum.insert("A".to_string(), 80.0);
        momentum.insert("B".to_string(), 60.0);
        momentum.insert("C".to_string(), 40.0);
        method_scores.insert("momentum".to_string(), momentum);

        // Volume scores
        let mut volume = HashMap::new();
        volume.insert("A".to_string(), 40.0);
        volume.insert("B".to_string(), 80.0);
        volume.insert("C".to_string(), 60.0);
        method_scores.insert("volume_breakout".to_string(), volume);

        let config = EnsembleConfig {
            methods: vec![
                WeightedMethod::new(SelectionMethod::Momentum, 0.5),
                WeightedMethod::new(SelectionMethod::VolumeBreakout, 0.5),
            ],
        };

        let results = ensemble_select(&candidates, &method_scores, &config);

        // B should be first: (60 + 80) / 2 = 70
        // A should be second: (80 + 40) / 2 = 60
        // C should be third: (40 + 60) / 2 = 50
        assert_eq!(results[0].0, "B");
        assert_eq!(results[1].0, "A");
        assert_eq!(results[2].0, "C");
    }

    #[test]
    fn test_select_top_n() {
        let results = vec![
            ("A".to_string(), 90.0),
            ("B".to_string(), 80.0),
            ("C".to_string(), 70.0),
        ];

        let top2 = select_top_n(results, 2);
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0], "A");
        assert_eq!(top2[1], "B");
    }
}
