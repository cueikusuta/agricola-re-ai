//! ExIt lightweight CPU policy+value student and machine-readable G1 gate evaluator (#222).
//!
//! Provides deterministic, zero-GPU, observation-safe primitives for M14-G1b:
//! - Fail-closed sample legality validation ensuring zero teacher mass on illegal actions.
//! - Lightweight linear policy+value student with strict legal-action masking and
//!   deterministic SGD training.
//! - Validation comparison against uniform-policy and constant-value baselines, producing
//!   a serializable `G1GateReport` (`Pass` / `Hold` / `Fail`).

use serde::{Deserialize, Serialize};

/// A single supervised ExIt training/validation sample derived from public observations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExitTrainingSample {
    pub features: Vec<f64>,
    pub legal_mask: Vec<bool>,
    pub teacher_policy: Vec<f64>,
    pub target_value: f64,
}

/// Validates that a sample has consistent dimensions, finite numbers, at least one legal
/// action, normalized teacher policy, and zero probability mass on illegal actions.
pub fn validate_exit_sample(
    sample: &ExitTrainingSample,
    expected_features: usize,
    expected_actions: usize,
) -> Result<(), String> {
    if sample.features.len() != expected_features {
        return Err(format!(
            "feature len {} != expected {}",
            sample.features.len(),
            expected_features
        ));
    }
    if sample.legal_mask.len() != expected_actions
        || sample.teacher_policy.len() != expected_actions
    {
        return Err("action mask/policy length mismatch".to_string());
    }
    if !sample.target_value.is_finite() || sample.features.iter().any(|x| !x.is_finite()) {
        return Err("non-finite feature or target_value".to_string());
    }
    if !sample.legal_mask.iter().any(|&m| m) {
        return Err("sample has zero legal actions".to_string());
    }
    let mut sum = 0.0_f64;
    for (idx, (&legal, &prob)) in sample
        .legal_mask
        .iter()
        .zip(sample.teacher_policy.iter())
        .enumerate()
    {
        if !prob.is_finite() || prob < 0.0 {
            return Err(format!("invalid teacher probability at action {}", idx));
        }
        if !legal && prob > 1e-12 {
            return Err(format!(
                "illegal action {} carries non-zero teacher probability {}",
                idx, prob
            ));
        }
        sum += prob;
    }
    if (sum - 1.0).abs() > 1e-4 {
        return Err(format!(
            "teacher policy sum {} is not normalized to 1.0",
            sum
        ));
    }
    Ok(())
}

/// Lightweight CPU-only linear policy & value student with JSON serialization support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearExitStudent {
    pub feature_version: String,
    pub seed: u64,
    pub num_features: usize,
    pub num_actions: usize,
    /// Row-major `[action * num_features + feat]`.
    pub policy_weights: Vec<f64>,
    pub policy_bias: Vec<f64>,
    pub value_weights: Vec<f64>,
    pub value_bias: f64,
}

impl LinearExitStudent {
    pub fn new(
        feature_version: &str,
        seed: u64,
        num_features: usize,
        num_actions: usize,
    ) -> Result<Self, String> {
        if num_features == 0 || num_actions == 0 {
            return Err("num_features and num_actions must be positive".to_string());
        }
        Ok(Self {
            feature_version: feature_version.to_string(),
            seed,
            num_features,
            num_actions,
            policy_weights: vec![0.0; num_actions * num_features],
            policy_bias: vec![0.0; num_actions],
            value_weights: vec![0.0; num_features],
            value_bias: 0.0,
        })
    }

    /// Predicts a strictly masked probability distribution over legal actions only.
    /// Illegal actions always receive exact `0.0`.
    pub fn predict_masked_policy(
        &self,
        features: &[f64],
        legal_mask: &[bool],
    ) -> Result<Vec<f64>, String> {
        if features.len() != self.num_features || legal_mask.len() != self.num_actions {
            return Err("input dimension mismatch".to_string());
        }
        let mut logits = vec![f64::NEG_INFINITY; self.num_actions];
        let mut max_logit = f64::NEG_INFINITY;
        for (a, &legal) in legal_mask.iter().enumerate() {
            if !legal {
                continue;
            }
            let row = &self.policy_weights[a * self.num_features..(a + 1) * self.num_features];
            let mut z = self.policy_bias[a];
            for (w, x) in row.iter().zip(features.iter()) {
                z += w * x;
            }
            logits[a] = z;
            if z > max_logit {
                max_logit = z;
            }
        }
        if !max_logit.is_finite() {
            return Err("no legal action available for policy prediction".to_string());
        }

        let mut probs = vec![0.0_f64; self.num_actions];
        let mut denom = 0.0_f64;
        for (a, &legal) in legal_mask.iter().enumerate() {
            if legal {
                let e = (logits[a] - max_logit).exp();
                probs[a] = e;
                denom += e;
            }
        }
        for p in &mut probs {
            *p /= denom;
        }
        Ok(probs)
    }

    /// Predicts the scalar value estimate for `features`.
    pub fn predict_value(&self, features: &[f64]) -> Result<f64, String> {
        if features.len() != self.num_features {
            return Err("feature dimension mismatch".to_string());
        }
        let mut v = self.value_bias;
        for (w, x) in self.value_weights.iter().zip(features.iter()) {
            v += w * x;
        }
        Ok(v)
    }

    /// Runs deterministic CPU SGD over `samples` for `epochs` iterations.
    pub fn train_epochs(
        &mut self,
        samples: &[ExitTrainingSample],
        learning_rate: f64,
        epochs: usize,
    ) -> Result<(), String> {
        if samples.is_empty() {
            return Err("cannot train on empty sample set".to_string());
        }
        if !learning_rate.is_finite() || learning_rate <= 0.0 {
            return Err("learning_rate must be positive and finite".to_string());
        }
        for s in samples {
            validate_exit_sample(s, self.num_features, self.num_actions)?;
        }

        for _ in 0..epochs {
            for s in samples {
                let probs = self.predict_masked_policy(&s.features, &s.legal_mask)?;
                let pred_v = self.predict_value(&s.features)?;
                let v_err = pred_v - s.target_value;

                // Policy gradient step on legal actions
                for (a, (&legal, &teacher_p)) in s
                    .legal_mask
                    .iter()
                    .zip(s.teacher_policy.iter())
                    .enumerate()
                    .take(self.num_actions)
                {
                    if !legal {
                        continue;
                    }
                    let grad = probs[a] - teacher_p;
                    self.policy_bias[a] -= learning_rate * grad;
                    let row = &mut self.policy_weights
                        [a * self.num_features..(a + 1) * self.num_features];
                    for (w, &x) in row.iter_mut().zip(s.features.iter()) {
                        *w -= learning_rate * grad * x;
                    }
                }

                // Value MSE gradient step
                self.value_bias -= learning_rate * v_err;
                for (w, &x) in self.value_weights.iter_mut().zip(s.features.iter()) {
                    *w -= learning_rate * v_err * x;
                }
            }
        }
        Ok(())
    }
}

/// Machine-readable G1 gate decision (#222).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum G1GateDecision {
    Pass,
    Hold,
    Fail,
}

/// Validation report comparing the trained student against uniform-policy and constant-value baselines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct G1GateReport {
    pub sample_count: usize,
    pub illegal_label_count: usize,
    pub policy_cross_entropy: f64,
    pub uniform_baseline_cross_entropy: f64,
    pub teacher_kl_divergence: f64,
    pub top1_legal_match_rate: f64,
    pub value_mae: f64,
    pub constant_baseline_mae: f64,
    pub decision: G1GateDecision,
    pub reason: String,
}

/// Evaluates `student` on `val_samples` and returns a fail-closed `G1GateReport`.
pub fn evaluate_g1_gate(
    student: &LinearExitStudent,
    val_samples: &[ExitTrainingSample],
    constant_value_baseline: f64,
) -> G1GateReport {
    if val_samples.is_empty() {
        return G1GateReport {
            sample_count: 0,
            illegal_label_count: 0,
            policy_cross_entropy: 0.0,
            uniform_baseline_cross_entropy: 0.0,
            teacher_kl_divergence: 0.0,
            top1_legal_match_rate: 0.0,
            value_mae: 0.0,
            constant_baseline_mae: 0.0,
            decision: G1GateDecision::Fail,
            reason: "empty validation set".to_string(),
        };
    }

    let mut illegal_label_count = 0usize;
    for s in val_samples {
        if validate_exit_sample(s, student.num_features, student.num_actions).is_err() {
            illegal_label_count += 1;
        }
    }
    if illegal_label_count > 0 {
        return G1GateReport {
            sample_count: val_samples.len(),
            illegal_label_count,
            policy_cross_entropy: f64::INFINITY,
            uniform_baseline_cross_entropy: f64::INFINITY,
            teacher_kl_divergence: f64::INFINITY,
            top1_legal_match_rate: 0.0,
            value_mae: f64::INFINITY,
            constant_baseline_mae: f64::INFINITY,
            decision: G1GateDecision::Fail,
            reason: format!(
                "detected {} illegal or malformed validation sample(s)",
                illegal_label_count
            ),
        };
    }

    let eps = 1e-12_f64;
    let mut ce_sum = 0.0;
    let mut uniform_ce_sum = 0.0;
    let mut kl_sum = 0.0;
    let mut top1_matches = 0usize;
    let mut val_mae_sum = 0.0;
    let mut const_mae_sum = 0.0;

    for s in val_samples {
        let probs = student
            .predict_masked_policy(&s.features, &s.legal_mask)
            .unwrap_or_else(|_| vec![0.0; student.num_actions]);
        let pred_v = student.predict_value(&s.features).unwrap_or(0.0);

        let legal_count = s.legal_mask.iter().filter(|&&m| m).count().max(1) as f64;
        let uniform_p = 1.0 / legal_count;

        for (a, (&t, &legal)) in s
            .teacher_policy
            .iter()
            .zip(s.legal_mask.iter())
            .enumerate()
            .take(student.num_actions)
        {
            if t > eps && legal {
                let p = probs[a].max(eps);
                ce_sum -= t * p.ln();
                uniform_ce_sum -= t * uniform_p.ln();
                kl_sum += t * (t / p).ln();
            }
        }

        let teacher_top = argmax_legal(&s.teacher_policy, &s.legal_mask);
        let student_top = argmax_legal(&probs, &s.legal_mask);
        if teacher_top.is_some() && teacher_top == student_top {
            top1_matches += 1;
        }

        val_mae_sum += (pred_v - s.target_value).abs();
        const_mae_sum += (constant_value_baseline - s.target_value).abs();
    }

    let n = val_samples.len() as f64;
    let policy_ce = ce_sum / n;
    let uniform_ce = uniform_ce_sum / n;
    let teacher_kl = kl_sum / n;
    let top1_rate = (top1_matches as f64) / n;
    let value_mae = val_mae_sum / n;
    let constant_mae = const_mae_sum / n;

    let (decision, reason) = if policy_ce < uniform_ce && value_mae < constant_mae {
        (
            G1GateDecision::Pass,
            "student beats both uniform policy CE and constant value MAE with zero illegal labels"
                .to_string(),
        )
    } else {
        (
            G1GateDecision::Hold,
            "student did not beat both uniform policy CE and constant value MAE baselines"
                .to_string(),
        )
    };

    G1GateReport {
        sample_count: val_samples.len(),
        illegal_label_count: 0,
        policy_cross_entropy: policy_ce,
        uniform_baseline_cross_entropy: uniform_ce,
        teacher_kl_divergence: teacher_kl,
        top1_legal_match_rate: top1_rate,
        value_mae,
        constant_baseline_mae: constant_mae,
        decision,
        reason,
    }
}

fn argmax_legal(values: &[f64], legal_mask: &[bool]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (idx, (&v, &legal)) in values.iter().zip(legal_mask.iter()).enumerate() {
        if !legal {
            continue;
        }
        if best.is_none_or(|(_, bv)| v > bv) {
            best = Some((idx, v));
        }
    }
    best.map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_dataset() -> Vec<ExitTrainingSample> {
        vec![
            ExitTrainingSample {
                features: vec![1.0, 0.0],
                legal_mask: vec![true, true, false],
                teacher_policy: vec![0.9, 0.1, 0.0],
                target_value: 0.8,
            },
            ExitTrainingSample {
                features: vec![0.0, 1.0],
                legal_mask: vec![true, true, false],
                teacher_policy: vec![0.1, 0.9, 0.0],
                target_value: -0.6,
            },
        ]
    }

    #[test]
    fn trained_linear_student_passes_g1_gate_and_masks_illegal_actions() {
        let data = synthetic_dataset();
        let mut student = LinearExitStudent::new("v1", 42, 2, 3).expect("init");

        // Untrained zero-weight student ties uniform policy -> Hold
        let before = evaluate_g1_gate(&student, &data, 0.1);
        assert_eq!(before.decision, G1GateDecision::Hold);

        student.train_epochs(&data, 0.25, 40).expect("train");
        let probs = student
            .predict_masked_policy(&[1.0, 0.0], &[true, true, false])
            .expect("predict");
        assert_eq!(
            probs[2], 0.0,
            "illegal action must have exact 0.0 probability"
        );
        assert!(probs[0] > probs[1]);

        let after = evaluate_g1_gate(&student, &data, 0.1);
        assert_eq!(after.decision, G1GateDecision::Pass);
        assert_eq!(after.illegal_label_count, 0);
        assert!((after.top1_legal_match_rate - 1.0).abs() < 1e-9);
        assert!(after.policy_cross_entropy < after.uniform_baseline_cross_entropy);
        assert!(after.value_mae < after.constant_baseline_mae);
    }

    #[test]
    fn illegal_teacher_label_fails_closed() {
        let student = LinearExitStudent::new("v1", 1, 2, 3).expect("init");
        let bad = vec![ExitTrainingSample {
            features: vec![1.0, 0.0],
            legal_mask: vec![true, false, false],
            teacher_policy: vec![0.5, 0.5, 0.0],
            target_value: 0.0,
        }];
        let report = evaluate_g1_gate(&student, &bad, 0.0);
        assert_eq!(report.decision, G1GateDecision::Fail);
        assert_eq!(report.illegal_label_count, 1);
    }
}
