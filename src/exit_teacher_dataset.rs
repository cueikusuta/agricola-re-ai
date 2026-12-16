//! M14-G1a (#221): Observation-safe PUCT teacher visit-distribution dataset contract.
//!
//! Defines fail-closed root visit-count normalization, observation-safe feature
//! projection (preventing internal RNG seeds, opponent private hands, or true
//! unrevealed future round order from reaching student inputs), deterministic
//! episode-seed-stratified train/validation/test splitting with zero leakage,
//! provenance metadata, and JSONL serialization roundtrip.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Dataset split partition assigned at the episode-seed granularity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DatasetSplit {
    Train,
    Validation,
    Test,
}

/// Errors returned by fail-closed teacher dataset validation and I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeacherDatasetError {
    EmptyActionSpace,
    LengthMismatch {
        legal_len: usize,
        visits_len: usize,
    },
    NoLegalActions,
    IllegalActionHasVisits {
        action_index: usize,
        visits: u32,
    },
    ZeroTotalVisits,
    InvalidTemperature,
    InvalidSplitRatio {
        sum: u32,
    },
    NonFiniteFeature {
        index: usize,
    },
    IllegalActionHasProbability {
        action_index: usize,
    },
    UnnormalizedPolicy,
    SeedLeakage {
        episode_seed: u64,
        first_split: DatasetSplit,
        conflicting_split: DatasetSplit,
    },
    Serialization(String),
}

impl fmt::Display for TeacherDatasetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyActionSpace => write!(f, "action space cannot be empty"),
            Self::LengthMismatch {
                legal_len,
                visits_len,
            } => write!(
                f,
                "legal_mask len ({legal_len}) does not match root_visit_counts len ({visits_len})"
            ),
            Self::NoLegalActions => write!(f, "at least one legal action is required"),
            Self::IllegalActionHasVisits {
                action_index,
                visits,
            } => write!(
                f,
                "illegal action {action_index} has non-zero teacher visits ({visits})"
            ),
            Self::ZeroTotalVisits => write!(f, "total legal root visits must be > 0"),
            Self::InvalidTemperature => write!(f, "temperature must be finite and >= 0.0"),
            Self::InvalidSplitRatio { sum } => {
                write!(f, "split ratio permille values must sum to 1000, got {sum}")
            }
            Self::NonFiniteFeature { index } => {
                write!(f, "observation feature at index {index} is non-finite")
            }
            Self::IllegalActionHasProbability { action_index } => {
                write!(
                    f,
                    "illegal action {action_index} has non-zero policy probability"
                )
            }
            Self::UnnormalizedPolicy => write!(f, "normalized policy probabilities must sum to 1"),
            Self::SeedLeakage {
                episode_seed,
                first_split,
                conflicting_split,
            } => write!(
                f,
                "seed leakage detected for episode_seed={episode_seed}: {first_split:?} vs {conflicting_split:?}"
            ),
            Self::Serialization(msg) => write!(f, "serialization error: {msg}"),
        }
    }
}

impl std::error::Error for TeacherDatasetError {}

/// Reproducibility provenance attached to every exported teacher dataset record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetProvenance {
    pub code_sha: String,
    pub model_version: String,
    pub rule_version: String,
    pub search_config_id: String,
    pub player_count: u8,
    pub cardless: bool,
}

/// Strictly observation-safe state snapshot for student training.
///
/// By construction, this struct excludes internal RNG seeds, opponent private
/// hands, and true unrevealed future round-card orders.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservationSafeFeatures {
    pub round: u8,
    pub active_player: u8,
    pub public_board_hash: u64,
    pub own_visible_features: Vec<f64>,
}

impl ObservationSafeFeatures {
    pub fn validate(&self) -> Result<(), TeacherDatasetError> {
        for (idx, val) in self.own_visible_features.iter().enumerate() {
            if !val.is_finite() {
                return Err(TeacherDatasetError::NonFiniteFeature { index: idx });
            }
        }
        Ok(())
    }
}

/// Fail-closed root visit distribution label emitted by the PUCT teacher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeacherVisitLabel {
    pub action_space_size: usize,
    pub legal_mask: Vec<bool>,
    pub root_visit_counts: Vec<u32>,
    pub normalized_policy: Vec<f64>,
    pub selected_action: usize,
}

impl TeacherVisitLabel {
    /// Builds and validates a normalized policy target from raw legal mask and
    /// PUCT root visit counts.
    ///
    /// Fails closed if any illegal action carries visits, if total visits are 0,
    /// or if dimensions mismatch.
    pub fn build_from_visits(
        legal_mask: Vec<bool>,
        root_visit_counts: Vec<u32>,
        temperature: f64,
    ) -> Result<Self, TeacherDatasetError> {
        if legal_mask.is_empty() {
            return Err(TeacherDatasetError::EmptyActionSpace);
        }
        if legal_mask.len() != root_visit_counts.len() {
            return Err(TeacherDatasetError::LengthMismatch {
                legal_len: legal_mask.len(),
                visits_len: root_visit_counts.len(),
            });
        }
        if !temperature.is_finite() || temperature < 0.0 {
            return Err(TeacherDatasetError::InvalidTemperature);
        }

        let mut has_legal = false;
        let mut total_visits: u64 = 0;
        let mut best_action = 0usize;
        let mut best_visits = 0u32;

        for (idx, (&legal, &visits)) in legal_mask.iter().zip(&root_visit_counts).enumerate() {
            if !legal {
                if visits > 0 {
                    return Err(TeacherDatasetError::IllegalActionHasVisits {
                        action_index: idx,
                        visits,
                    });
                }
                continue;
            }
            if !has_legal || visits > best_visits {
                best_action = idx;
                best_visits = visits;
            }
            has_legal = true;
            total_visits += u64::from(visits);
        }

        if !has_legal {
            return Err(TeacherDatasetError::NoLegalActions);
        }
        if total_visits == 0 {
            return Err(TeacherDatasetError::ZeroTotalVisits);
        }

        let mut normalized_policy = vec![0.0_f64; legal_mask.len()];
        if temperature == 0.0 {
            normalized_policy[best_action] = 1.0;
        } else {
            let inv_temp = 1.0 / temperature;
            let mut weights = vec![0.0_f64; legal_mask.len()];
            let mut weight_sum = 0.0_f64;
            for (idx, (&legal, &visits)) in legal_mask.iter().zip(&root_visit_counts).enumerate() {
                if legal && visits > 0 {
                    let w = f64::from(visits).powf(inv_temp);
                    weights[idx] = w;
                    weight_sum += w;
                }
            }
            if weight_sum <= 0.0 || !weight_sum.is_finite() {
                normalized_policy[best_action] = 1.0;
            } else {
                for (idx, &w) in weights.iter().enumerate() {
                    if legal_mask[idx] {
                        normalized_policy[idx] = w / weight_sum;
                    }
                }
            }
        }

        let label = Self {
            action_space_size: legal_mask.len(),
            legal_mask,
            root_visit_counts,
            normalized_policy,
            selected_action: best_action,
        };
        label.validate()?;
        Ok(label)
    }

    /// Re-verifies all fail-closed invariants (used after deserialization).
    pub fn validate(&self) -> Result<(), TeacherDatasetError> {
        if self.action_space_size == 0 || self.legal_mask.is_empty() {
            return Err(TeacherDatasetError::EmptyActionSpace);
        }
        if self.legal_mask.len() != self.action_space_size
            || self.root_visit_counts.len() != self.action_space_size
            || self.normalized_policy.len() != self.action_space_size
        {
            return Err(TeacherDatasetError::LengthMismatch {
                legal_len: self.legal_mask.len(),
                visits_len: self.root_visit_counts.len(),
            });
        }
        let mut prob_sum = 0.0_f64;
        for idx in 0..self.action_space_size {
            let legal = self.legal_mask[idx];
            let visits = self.root_visit_counts[idx];
            let prob = self.normalized_policy[idx];
            if !legal {
                if visits > 0 {
                    return Err(TeacherDatasetError::IllegalActionHasVisits {
                        action_index: idx,
                        visits,
                    });
                }
                if prob != 0.0 {
                    return Err(TeacherDatasetError::IllegalActionHasProbability {
                        action_index: idx,
                    });
                }
            }
            if !prob.is_finite() || prob < 0.0 {
                return Err(TeacherDatasetError::UnnormalizedPolicy);
            }
            prob_sum += prob;
        }
        if (prob_sum - 1.0).abs() > 1e-6 {
            return Err(TeacherDatasetError::UnnormalizedPolicy);
        }
        if self.selected_action >= self.action_space_size || !self.legal_mask[self.selected_action]
        {
            return Err(TeacherDatasetError::IllegalActionHasProbability {
                action_index: self.selected_action,
            });
        }
        Ok(())
    }
}

/// Complete replay-verifiable teacher sample stored in JSONL dataset files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeacherSampleRecord {
    pub episode_seed: u64,
    pub step_index: u32,
    pub split: DatasetSplit,
    pub provenance: DatasetProvenance,
    pub observation: ObservationSafeFeatures,
    pub label: TeacherVisitLabel,
}

/// Sanitized training sample handed to student trainers.
///
/// Explicitly strips `episode_seed` and provenance identifiers so student code
/// cannot inspect internal seeds or hidden state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudentTrainingInput {
    pub observation: ObservationSafeFeatures,
    pub legal_mask: Vec<bool>,
    pub target_policy: Vec<f64>,
}

impl TeacherSampleRecord {
    pub fn validate(&self) -> Result<(), TeacherDatasetError> {
        self.observation.validate()?;
        self.label.validate()?;
        Ok(())
    }

    /// Projects this record into a seed-free, observation-safe student input.
    pub fn to_student_input(&self) -> StudentTrainingInput {
        StudentTrainingInput {
            observation: self.observation.clone(),
            legal_mask: self.label.legal_mask.clone(),
            target_policy: self.label.normalized_policy.clone(),
        }
    }
}

/// Permille split configuration (`train + val + test == 1000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitRatio {
    pub train_permille: u16,
    pub val_permille: u16,
    pub test_permille: u16,
}

impl Default for SplitRatio {
    fn default() -> Self {
        Self {
            train_permille: 800,
            val_permille: 100,
            test_permille: 100,
        }
    }
}

fn mix_seed(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Deterministically assigns an episode seed to Train, Validation, or Test.
pub fn assign_episode_split(
    episode_seed: u64,
    ratio: SplitRatio,
) -> Result<DatasetSplit, TeacherDatasetError> {
    let sum = u32::from(ratio.train_permille)
        + u32::from(ratio.val_permille)
        + u32::from(ratio.test_permille);
    if sum != 1000 {
        return Err(TeacherDatasetError::InvalidSplitRatio { sum });
    }
    let bucket = (mix_seed(episode_seed) % 1000) as u16;
    if bucket < ratio.train_permille {
        Ok(DatasetSplit::Train)
    } else if bucket < ratio.train_permille + ratio.val_permille {
        Ok(DatasetSplit::Validation)
    } else {
        Ok(DatasetSplit::Test)
    }
}

/// Verifies every record's fail-closed invariants and confirms zero episode-seed
/// leakage across Train / Validation / Test splits.
pub fn verify_zero_seed_leakage(
    records: &[TeacherSampleRecord],
) -> Result<(), TeacherDatasetError> {
    let mut seed_splits: HashMap<u64, DatasetSplit> = HashMap::new();
    for rec in records {
        rec.validate()?;
        if let Some(&existing) = seed_splits.get(&rec.episode_seed) {
            if existing != rec.split {
                return Err(TeacherDatasetError::SeedLeakage {
                    episode_seed: rec.episode_seed,
                    first_split: existing,
                    conflicting_split: rec.split,
                });
            }
        } else {
            seed_splits.insert(rec.episode_seed, rec.split);
        }
    }
    Ok(())
}

/// Serializes validated teacher records into deterministic newline-delimited JSON.
pub fn export_jsonl(records: &[TeacherSampleRecord]) -> Result<String, TeacherDatasetError> {
    verify_zero_seed_leakage(records)?;
    let mut out = String::new();
    for rec in records {
        let line = serde_json::to_string(rec)
            .map_err(|e| TeacherDatasetError::Serialization(e.to_string()))?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

/// Parses JSONL teacher records and fails closed on any schema, policy, or seed-leakage violation.
pub fn import_jsonl(jsonl: &str) -> Result<Vec<TeacherSampleRecord>, TeacherDatasetError> {
    let mut records = Vec::new();
    for line in jsonl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rec: TeacherSampleRecord = serde_json::from_str(trimmed)
            .map_err(|e| TeacherDatasetError::Serialization(e.to_string()))?;
        records.push(rec);
    }
    verify_zero_seed_leakage(&records)?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_provenance() -> DatasetProvenance {
        DatasetProvenance {
            code_sha: "3e1e28ac".to_string(),
            model_version: "puct-teacher-v1".to_string(),
            rule_version: "re2016-v5".to_string(),
            search_config_id: "puct-sim64-cardless".to_string(),
            player_count: 4,
            cardless: true,
        }
    }

    #[test]
    fn normalizes_legal_visits_and_rejects_illegal_visits() {
        let label = TeacherVisitLabel::build_from_visits(
            vec![true, false, true, false],
            vec![12, 0, 36, 0],
            1.0,
        )
        .expect("valid label");

        assert_eq!(label.selected_action, 2);
        assert_eq!(label.normalized_policy[1], 0.0);
        assert_eq!(label.normalized_policy[3], 0.0);
        assert!((label.normalized_policy[0] - 0.25).abs() < 1e-9);
        assert!((label.normalized_policy[2] - 0.75).abs() < 1e-9);

        let err =
            TeacherVisitLabel::build_from_visits(vec![true, false, true], vec![10, 1, 20], 1.0)
                .unwrap_err();
        assert_eq!(
            err,
            TeacherDatasetError::IllegalActionHasVisits {
                action_index: 1,
                visits: 1
            }
        );
    }

    #[test]
    fn jsonl_roundtrip_and_zero_seed_leakage_validation() {
        let ratio = SplitRatio::default();
        let seed_a = 1001;
        let seed_b = 1002;
        let split_a = assign_episode_split(seed_a, ratio).expect("split a");
        let split_b = assign_episode_split(seed_b, ratio).expect("split b");

        let label =
            TeacherVisitLabel::build_from_visits(vec![true, true, false], vec![4, 16, 0], 1.0)
                .expect("label");

        let records = vec![
            TeacherSampleRecord {
                episode_seed: seed_a,
                step_index: 0,
                split: split_a,
                provenance: sample_provenance(),
                observation: ObservationSafeFeatures {
                    round: 1,
                    active_player: 0,
                    public_board_hash: 0xDEAD_BEEF,
                    own_visible_features: vec![2.0, 0.0, 1.0],
                },
                label: label.clone(),
            },
            TeacherSampleRecord {
                episode_seed: seed_a,
                step_index: 1,
                split: split_a,
                provenance: sample_provenance(),
                observation: ObservationSafeFeatures {
                    round: 1,
                    active_player: 1,
                    public_board_hash: 0xDEAD_C0DE,
                    own_visible_features: vec![3.0, 1.0, 1.0],
                },
                label: label.clone(),
            },
            TeacherSampleRecord {
                episode_seed: seed_b,
                step_index: 0,
                split: split_b,
                provenance: sample_provenance(),
                observation: ObservationSafeFeatures {
                    round: 2,
                    active_player: 0,
                    public_board_hash: 0x1234_5678,
                    own_visible_features: vec![1.0, 2.0, 0.0],
                },
                label,
            },
        ];

        let jsonl = export_jsonl(&records).expect("export");
        let parsed = import_jsonl(&jsonl).expect("import");
        assert_eq!(parsed, records);

        let student = parsed[0].to_student_input();
        assert_eq!(student.legal_mask, vec![true, true, false]);
        assert_eq!(student.target_policy[2], 0.0);
    }

    #[test]
    fn detects_seed_leakage_across_splits() {
        let label = TeacherVisitLabel::build_from_visits(vec![true, false], vec![5, 0], 0.0)
            .expect("label");
        let rec1 = TeacherSampleRecord {
            episode_seed: 777,
            step_index: 0,
            split: DatasetSplit::Train,
            provenance: sample_provenance(),
            observation: ObservationSafeFeatures {
                round: 1,
                active_player: 0,
                public_board_hash: 1,
                own_visible_features: vec![1.0],
            },
            label: label.clone(),
        };
        let mut rec2 = rec1.clone();
        rec2.step_index = 1;
        rec2.split = DatasetSplit::Test;

        let err = verify_zero_seed_leakage(&[rec1, rec2]).unwrap_err();
        assert_eq!(
            err,
            TeacherDatasetError::SeedLeakage {
                episode_seed: 777,
                first_split: DatasetSplit::Train,
                conflicting_split: DatasetSplit::Test,
            }
        );
    }
}
