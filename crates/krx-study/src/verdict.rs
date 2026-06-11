//! Verdict logic: apply pre-registered criteria verbatim.
//! Criteria source: trading-bot/docs/preregistration.md

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Direction right, effect >= minimum, n >= minimum.
    Validated,
    /// Direction right but effect < minimum OR n < minimum.
    Conditional,
    /// Direction wrong or ~zero effect.
    Rejected,
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Validated => write!(f, "VALIDATED"),
            Verdict::Conditional => write!(f, "CONDITIONAL"),
            Verdict::Rejected => write!(f, "REJECTED"),
        }
    }
}

/// Evaluate a direction+effect+n verdict.
///
/// - `effect`: observed effect (e.g. excess return, spread).
/// - `min_effect`: pre-registered minimum (signed — positive means positive direction required).
/// - `n`: sample size.
/// - `min_n`: pre-registered minimum sample.
/// - `extra_condition`: optional extra requirement (e.g. win_rate > 0.5); true = passes.
pub fn evaluate(
    effect: f64,
    min_effect: f64,
    n: usize,
    min_n: usize,
    extra_condition: bool,
) -> Verdict {
    let direction_ok = if min_effect >= 0.0 { effect >= 0.0 } else { effect <= 0.0 };
    if !direction_ok {
        return Verdict::Rejected;
    }
    let effect_ok = if min_effect >= 0.0 {
        effect >= min_effect
    } else {
        effect <= min_effect
    };
    if effect_ok && n >= min_n && extra_condition {
        Verdict::Validated
    } else {
        Verdict::Conditional
    }
}

/// P10/P11 special: CONDITIONAL is the realistic ceiling when n is small.
/// Still VALIDATED if all criteria met, but note the ceiling.
pub fn evaluate_thin(effect: f64, min_effect: f64, n: usize, min_n: usize) -> Verdict {
    if n < min_n {
        // Thin sample — ceiling is CONDITIONAL even if direction+effect right
        let direction_ok = if min_effect >= 0.0 { effect >= 0.0 } else { effect <= 0.0 };
        if direction_ok {
            Verdict::Conditional
        } else {
            Verdict::Rejected
        }
    } else {
        evaluate(effect, min_effect, n, min_n, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_when_all_pass() {
        assert_eq!(evaluate(0.05, 0.03, 50, 30, true), Verdict::Validated);
    }

    #[test]
    fn conditional_when_effect_too_small() {
        assert_eq!(evaluate(0.01, 0.03, 50, 30, true), Verdict::Conditional);
    }

    #[test]
    fn conditional_when_n_too_small() {
        assert_eq!(evaluate(0.05, 0.03, 10, 30, true), Verdict::Conditional);
    }

    #[test]
    fn rejected_when_direction_wrong() {
        assert_eq!(evaluate(-0.01, 0.03, 50, 30, true), Verdict::Rejected);
    }

    #[test]
    fn negative_direction_validated() {
        assert_eq!(evaluate(-0.02, -0.01, 20, 15, true), Verdict::Validated);
    }

    #[test]
    fn negative_direction_rejected_when_positive() {
        assert_eq!(evaluate(0.01, -0.01, 20, 15, true), Verdict::Rejected);
    }

    #[test]
    fn thin_sample_caps_at_conditional() {
        assert_eq!(evaluate_thin(-0.02, -0.01, 3, 5), Verdict::Conditional);
    }
}
