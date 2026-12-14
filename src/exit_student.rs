//! Lightweight CPU-only linear policy & value student + G1 gate evaluator
//! (Issue #222 / M14-G1b).
//!
//! Design goals:
//! - Runs purely on standard CPU (no GPU or paid external compute).
//! - Consumes only observation-safe feature vectors and explicit legal action masks
//!   (never internal RNG seeds, opponent private hands, or hidden future decks).
//! - Enforces strict legal masking (probability 0.0 on every illegal action).
//! - Evaluates G1 gate criteria honestly (`Pass` / `Hold` / `Fail` with machine-
//!   readable reasons comparing policy cross-entropy against a uniform legal
//!   baseline and value MAE against a constant-mean baseline, plus p50/p95/p99/max
//!   inference latency).

use std::time::Instant;

use serde::{Deserialize, Serialize};

/// Single training or validation example for `LinearPolicyValueStudent`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudentTrainingSample {
    pub features: Vec<f64>,
    pub legal_mask: Vec<usize>,
    /// Teacher probability distribution across all `num_actions` (0.0 on illegal actions).
    pub target_policy: Vec<f64>,
    pub target_value: f64,
}

/// Lightweight deterministic linear policy + linear value student model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinearPolicyValueStudent {
    pub model_version: String,
    pub num_features: usize,
    pub num_actions: usize,
    /// Shape: `[num_actions][num_features]`
    pub policy_weights: Vec<Vec<f64>>,
    /// Shape: `[num_actions]`
    pub policy_bias: Vec<f64>,
    /// Shape: `[num_features]`
    pub value_weights: Vec<f64>,
    pub value_bias: f64,
}

impl LinearPolicyValueStudent {
    /// Initializes a zero-weighted deterministic student model.
    pub fn new(
        model_version: impl Into<String>,
        num_features: usize,
        num_actions: usize,
    ) -> Result<Self, String> {
        if num_features == 0 {
            return Err("num_features must be >= 1".to_string());
        }
        if num_actions == 0 {
            return Err("num_actions must be >= 1".to_string());
        }
        Ok(Self {
            model_version: model_version.into(),
            num_features,
            num_actions,
            policy_weights: vec![vec![0.0; num_features]; num_actions],
            policy_bias: vec![0.0; num_actions],
            value_weights: vec![0.0; num_features],
            value_bias: 0.0,
        })
    }

    /// Predicts a strictly masked probability distribution over `0..num_actions`.
    /// Every action not present in `legal_mask` receives exact probability `0.0`.
    pub fn predict_policy(
        &self,
        features: &[f64],
        legal_mask: &[usize],
    ) -> Result<Vec<f64>, String> {
        if features.len() != self.num_features {
            return Err(format!(
                "feature len {} != expected {}",
                features.len(),
                self.num_features
            ));
        }
        if legal_mask.is_empty() {
            return Err("legal_mask cannot be empty".to_string());
        }

        let mut logits = Vec::with_capacity(legal_mask.len());
        let mut max_logit = f64::NEG_INFINITY;
        for &a in legal_mask {
            if a >= self.num_actions {
                return Err(format!(
                    "legal_mask action {a} out of bounds for {}",
                    self.num_actions
                ));
            }
            let dot: f64 = self.policy_weights[a]
                .iter()
                .zip(features.iter())
                .map(|(&w, &x)| w * x)
                .sum();
            let logit = dot + self.policy_bias[a];
            if !logit.is_finite() {
                return Err(format!("non-finite logit for action {a}"));
            }
            if logit > max_logit {
                max_logit = logit;
            }
            logits.push((a, logit));
        }

        let mut probs = vec![0.0_f64; self.num_actions];
        let mut sum_exp = 0.0_f64;
        for &(a, logit) in &logits {
            let e = (logit - max_logit).exp();
            probs[a] = e;
            sum_exp += e;
        }
        if sum_exp <= 0.0 || !sum_exp.is_finite() {
            return Err("non-finite softmax normalizer".to_string());
        }
        for &(a, _) in &logits {
            probs[a] /= sum_exp;
        }
        Ok(probs)
    }

    /// Predicts the scalar value estimate for `features`.
    pub fn predict_value(&self, features: &[f64]) -> Result<f64, String> {
        if features.len() != self.num_features {
            return Err(format!(
                "feature len {} != expected {}",
                features.len(),
                self.num_features
            ));
        }
        let dot: f64 = self
            .value_weights
            .iter()
            .zip(features.iter())
            .map(|(&w, &x)| w * x)
            .sum();
        let pred = dot + self.value_bias;
        if !pred.is_finite() {
            return Err("non-finite value prediction".to_string());
        }
        Ok(pred)
    }

    /// Runs deterministic full-batch gradient descent for `epochs` iterations
    /// minimizing masked policy cross-entropy + value MSE + L2 regularization.
    pub fn train_epochs(
        &mut self,
        samples: &[StudentTrainingSample],
        epochs: usize,
        learning_rate: f64,
        l2_reg: f64,
    ) -> Result<(), String> {
        if samples.is_empty() {
            return Err("cannot train on empty sample set".to_string());
        }
        if !learning_rate.is_finite() || learning_rate <= 0.0 {
            return Err("learning_rate must be finite and > 0".to_string());
        }
        if !l2_reg.is_finite() || l2_reg < 0.0 {
            return Err("l2_reg must be finite and >= 0".to_string());
        }

        let inv_n = 1.0 / (samples.len() as f64);
        for _ in 0..epochs {
            let mut grad_pw = vec![vec![0.0_f64; self.num_features]; self.num_actions];
            let mut grad_pb = vec![0.0_f64; self.num_actions];
            let mut grad_vw = vec![0.0_f64; self.num_features];
            let mut grad_vb = 0.0_f64;

            for sample in samples {
                if sample.target_policy.len() != self.num_actions {
                    return Err("target_policy length mismatch".to_string());
                }
                let probs = self.predict_policy(&sample.features, &sample.legal_mask)?;
                for &a in &sample.legal_mask {
                    let diff = (probs[a] - sample.target_policy[a]) * inv_n;
                    grad_pb[a] += diff;
                    for (j, &x) in sample.features.iter().enumerate() {
                        grad_pw[a][j] += diff * x;
                    }
                }

                let v_pred = self.predict_value(&sample.features)?;
                let v_diff = 2.0 * (v_pred - sample.target_value) * inv_n;
                grad_vb += v_diff;
                for (j, &x) in sample.features.iter().enumerate() {
                    grad_vw[j] += v_diff * x;
                }
            }

            for a in 0..self.num_actions {
                self.policy_bias[a] -= learning_rate * grad_pb[a];
                for j in 0..self.num_features {
                    let g = grad_pw[a][j] + l2_reg * self.policy_weights[a][j];
                    self.policy_weights[a][j] -= learning_rate * g;
                }
            }
            self.value_bias -= learning_rate * grad_vb;
            for j in 0..self.num_features {
                let g = grad_vw[j] + l2_reg * self.value_weights[j];
                self.value_weights[j] -= learning_rate * g;
            }
        }
        Ok(())
    }

    pub fn weights_are_finite(&self) -> bool {
        self.value_bias.is_finite()
            && self.value_weights.iter().all(|w| w.is_finite())
            && self.policy_bias.iter().all(|b| b.is_finite())
            && self
                .policy_weights
                .iter()
                .all(|row| row.iter().all(|w| w.is_finite()))
    }
}

/// Inference latency percentiles in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatencyPercentilesUs {
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
}

/// Computes `p50`, `p95`, `p99`, and `max` microseconds from `durations_us`.
pub fn compute_percentiles_us(durations_us: &[u64]) -> LatencyPercentilesUs {
    if durations_us.is_empty() {
        return LatencyPercentilesUs {
            p50_us: 0,
            p95_us: 0,
            p99_us: 0,
            max_us: 0,
        };
    }
    let mut sorted = durations_us.to_vec();
    sorted.sort_unstable();
    let pick = |pct: usize| -> u64 {
        let idx = ((sorted.len().saturating_sub(1)) * pct) / 100;
        sorted[idx]
    };
    LatencyPercentilesUs {
        p50_us: pick(50),
        p95_us: pick(95),
        p99_us: pick(99),
        max_us: *sorted.last().unwrap_or(&0),
    }
}

/// Machine-readable G1 gate decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum G1GateVerdict {
    Pass,
    Hold,
    Fail,
}

/// Machine-readable G1 validation report comparing the student against baselines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct G1GateReport {
    pub model_version: String,
    pub validation_samples: usize,
    pub student_policy_ce: f64,
    pub uniform_baseline_ce: f64,
    pub student_value_mae: f64,
    pub constant_baseline_mae: f64,
    pub top1_agreement: f64,
    pub max_illegal_prob_mass: f64,
    pub latency_us: LatencyPercentilesUs,
    pub verdict: G1GateVerdict,
    pub reasons: Vec<String>,
}

/// Evaluates `student` on `validation_samples` and emits a fail-closed `G1GateReport`.
pub fn evaluate_g1_gate(
    student: &LinearPolicyValueStudent,
    validation_samples: &[StudentTrainingSample],
) -> Result<G1GateReport, String> {
    if validation_samples.is_empty() {
        return Err("validation_samples cannot be empty".to_string());
    }
    if !student.weights_are_finite() {
        return Ok(G1GateReport {
            model_version: student.model_version.clone(),
            validation_samples: validation_samples.len(),
            student_policy_ce: f64::NAN,
            uniform_baseline_ce: f64::NAN,
            student_value_mae: f64::NAN,
            constant_baseline_mae: f64::NAN,
            top1_agreement: 0.0,
            max_illegal_prob_mass: 1.0,
            latency_us: compute_percentiles_us(&[]),
            verdict: G1GateVerdict::Fail,
            reasons: vec!["student model contains non-finite weights".to_string()],
        });
    }

    let n = validation_samples.len() as f64;
    let mean_target_value = validation_samples
        .iter()
        .map(|s| s.target_value)
        .sum::<f64>()
        / n;

    let mut student_ce_sum = 0.0_f64;
    let mut uniform_ce_sum = 0.0_f64;
    let mut student_mae_sum = 0.0_f64;
    let mut constant_mae_sum = 0.0_f64;
    let mut top1_matches = 0usize;
    let mut max_illegal_prob_mass = 0.0_f64;
    let mut durations_us = Vec::with_capacity(validation_samples.len());
    let eps = 1e-12_f64;

    for sample in validation_samples {
        let t0 = Instant::now();
        let probs = student.predict_policy(&sample.features, &sample.legal_mask)?;
        let v_pred = student.predict_value(&sample.features)?;
        durations_us.push(t0.elapsed().as_micros() as u64);

        let mut illegal_mass = 0.0_f64;
        for (idx, &p) in probs.iter().enumerate() {
            if !sample.legal_mask.contains(&idx) {
                illegal_mass += p.abs();
            }
        }
        if illegal_mass > max_illegal_prob_mass {
            max_illegal_prob_mass = illegal_mass;
        }

        let uniform_p = 1.0 / (sample.legal_mask.len() as f64);
        for &a in &sample.legal_mask {
            let target_p = sample.target_policy[a];
            if target_p > 0.0 {
                student_ce_sum -= target_p * probs[a].max(eps).ln();
                uniform_ce_sum -= target_p * uniform_p.max(eps).ln();
            }
        }

        let best_pred = sample
            .legal_mask
            .iter()
            .copied()
            .max_by(|&a, &b| probs[a].total_cmp(&probs[b]).then_with(|| b.cmp(&a)))
            .unwrap_or(0);
        let best_target = sample
            .legal_mask
            .iter()
            .copied()
            .max_by(|&a, &b| {
                sample.target_policy[a]
                    .total_cmp(&sample.target_policy[b])
                    .then_with(|| b.cmp(&a))
            })
            .unwrap_or(0);
        if best_pred == best_target {
            top1_matches += 1;
        }

        student_mae_sum += (v_pred - sample.target_value).abs();
        constant_mae_sum += (mean_target_value - sample.target_value).abs();
    }

    let student_policy_ce = student_ce_sum / n;
    let uniform_baseline_ce = uniform_ce_sum / n;
    let student_value_mae = student_mae_sum / n;
    let constant_baseline_mae = constant_mae_sum / n;
    let top1_agreement = (top1_matches as f64) / n;
    let latency_us = compute_percentiles_us(&durations_us);

    let mut reasons = Vec::new();
    let verdict = if max_illegal_prob_mass > 0.0 {
        reasons.push(format!(
            "illegal action probability mass > 0 ({max_illegal_prob_mass})"
        ));
        G1GateVerdict::Fail
    } else {
        let policy_improved = student_policy_ce + 1e-6 < uniform_baseline_ce;
        let value_improved = student_value_mae + 1e-6 < constant_baseline_mae;
        if !policy_improved {
            reasons.push(format!(
                "student policy CE ({student_policy_ce:.6}) did not beat uniform baseline ({uniform_baseline_ce:.6})"
            ));
        }
        if !value_improved {
            reasons.push(format!(
                "student value MAE ({student_value_mae:.6}) did not beat constant baseline ({constant_baseline_mae:.6})"
            ));
        }
        if policy_improved && value_improved {
            reasons.push(
                "policy CE and value MAE both improved over baselines with zero illegal mass"
                    .to_string(),
            );
            G1GateVerdict::Pass
        } else {
            G1GateVerdict::Hold
        }
    };

    Ok(G1GateReport {
        model_version: student.model_version.clone(),
        validation_samples: validation_samples.len(),
        student_policy_ce,
        uniform_baseline_ce,
        student_value_mae,
        constant_baseline_mae,
        top1_agreement,
        max_illegal_prob_mass,
        latency_us,
        verdict,
        reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_dataset() -> Vec<StudentTrainingSample> {
        vec![
            StudentTrainingSample {
                features: vec![1.0, 0.0, 0.2],
                legal_mask: vec![0, 1, 2],
                target_policy: vec![0.85, 0.10, 0.05, 0.0],
                target_value: 1.0,
            },
            StudentTrainingSample {
                features: vec![0.9, 0.1, 0.1],
                legal_mask: vec![0, 1, 2],
                target_policy: vec![0.80, 0.15, 0.05, 0.0],
                target_value: 0.8,
            },
            StudentTrainingSample {
                features: vec![0.0, 1.0, 0.2],
                legal_mask: vec![0, 1, 2],
                target_policy: vec![0.10, 0.80, 0.10, 0.0],
                target_value: -1.0,
            },
            StudentTrainingSample {
                features: vec![0.1, 0.9, 0.1],
                legal_mask: vec![0, 1, 2],
                target_policy: vec![0.10, 0.85, 0.05, 0.0],
                target_value: -0.8,
            },
        ]
    }

    #[test]
    fn trained_student_passes_g1_gate_with_zero_illegal_mass() {
        let data = synthetic_dataset();
        let mut student = LinearPolicyValueStudent::new("exit-linear-v1", 3, 4).expect("init");
        student
            .train_epochs(&data, 120, 0.2, 1e-4)
            .expect("train epochs");

        let report = evaluate_g1_gate(&student, &data).expect("g1 eval");
        assert_eq!(report.verdict, G1GateVerdict::Pass);
        assert_eq!(report.max_illegal_prob_mass, 0.0);
        assert!(report.student_policy_ce < report.uniform_baseline_ce);
        assert!(report.student_value_mae < report.constant_baseline_mae);
        assert!(report.top1_agreement >= 0.99);

        // Serialization round-trip preserves exact predictions
        let json = serde_json::to_string(&student).expect("serialize student");
        let loaded: LinearPolicyValueStudent =
            serde_json::from_str(&json).expect("deserialize student");
        assert_eq!(loaded.model_version, student.model_version);
        assert_eq!(loaded.num_features, student.num_features);
        assert_eq!(loaded.num_actions, student.num_actions);
        let p_orig = student
            .predict_policy(&data[0].features, &data[0].legal_mask)
            .expect("orig policy");
        let p_loaded = loaded
            .predict_policy(&data[0].features, &data[0].legal_mask)
            .expect("loaded policy");
        for (a, b) in p_orig.iter().zip(p_loaded.iter()) {
            assert!((a - b).abs() < 1e-12);
        }
        let v_orig = student.predict_value(&data[0].features).expect("orig val");
        let v_loaded = loaded.predict_value(&data[0].features).expect("loaded val");
        assert!((v_orig - v_loaded).abs() < 1e-12);
    }

    #[test]
    fn untrained_student_reports_hold_honestly() {
        let data = synthetic_dataset();
        let student = LinearPolicyValueStudent::new("exit-untrained", 3, 4).expect("init");
        let report = evaluate_g1_gate(&student, &data).expect("g1 eval");
        assert_eq!(report.verdict, G1GateVerdict::Hold);
        assert!(!report.reasons.is_empty());
    }

    #[test]
    fn latency_percentiles_are_ordered() {
        let p = compute_percentiles_us(&[50, 10, 20, 40, 30, 100, 60, 70, 80, 90]);
        assert!(p.p50_us <= p.p95_us);
        assert!(p.p95_us <= p.p99_us);
        assert!(p.p99_us <= p.max_us);
        assert_eq!(p.max_us, 100);
    }
}
