//! Observation-safe PUCT teacher visit-distribution labels, fail-closed mask
//! validation, and deterministic train/validation/test split contract
//! (Issue #221 / M14-G1a).
//!
//! Guarantees:
//! - Student-facing `ObservationSafeSnapshot` excludes internal RNG seeds,
//!   other players' private hands, and unrevealed future round-card order.
//! - `RootVisitDistribution` enforces strict fail-closed validation: illegal
//!   actions must have 0 visits and 0.0 probability, all probabilities are finite
//!   and non-negative, and probabilities sum to 1.0.
//! - `assign_episode_split` deterministically routes entire episodes to
//!   `Train` / `Validation` / `Test` without cross-split leakage.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{PublicState, Space, Supply};

/// Dataset partition for ExIt teacher/student experiments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatasetSplit {
    Train,
    Validation,
    Test,
}

/// Reproducibility metadata attached to every teacher dataset record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeacherDatasetMetadata {
    pub code_sha: String,
    pub model_version: String,
    pub rule_log_version: u32,
    pub search_config_id: String,
    pub player_count: usize,
    pub cardless: bool,
}

/// Strictly observation-safe public state view exposed to student training.
///
/// By construction this struct contains NO RNG seed, NO opponent private hand,
/// and NO unrevealed future round-card order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationSafeSnapshot {
    pub round: u8,
    pub active_player: usize,
    pub start_player: usize,
    pub player_count: usize,
    pub viewer: usize,
    pub revealed_round_count: usize,
    pub used_spaces: Vec<Space>,
    pub accumulations: BTreeMap<Space, u32>,
    pub animal_accumulations: BTreeMap<Space, u32>,
    pub public_supplies: Vec<Supply>,
}

impl ObservationSafeSnapshot {
    /// Extracts an observation-safe snapshot from `public` for `viewer`.
    pub fn from_public_state(public: &PublicState, viewer: usize) -> Result<Self, String> {
        if viewer >= public.players.len() {
            return Err(format!(
                "viewer {viewer} out of bounds for {} players",
                public.players.len()
            ));
        }
        let used_spaces: Vec<Space> = public.used.iter().copied().collect();
        let public_supplies: Vec<Supply> =
            public.players.iter().map(|p| p.supply.clone()).collect();
        Ok(Self {
            round: public.round,
            active_player: public.active_player,
            start_player: public.start_player,
            player_count: public.players.len(),
            viewer,
            revealed_round_count: public.revealed.len(),
            used_spaces,
            accumulations: public.accumulations.clone(),
            animal_accumulations: public.animal_accumulations.clone(),
            public_supplies,
        })
    }
}

/// Normalized root visit-count label restricted to the legal action mask.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RootVisitDistribution {
    pub total_visits: u64,
    pub visit_counts: BTreeMap<Space, u64>,
    pub probabilities: BTreeMap<Space, f64>,
}

impl RootVisitDistribution {
    /// Constructs and fail-closed validates a visit distribution over `legal_mask`.
    pub fn from_legal_visits(
        legal_mask: &[Space],
        raw_visits: &BTreeMap<Space, u64>,
    ) -> Result<Self, String> {
        if legal_mask.is_empty() {
            return Err("legal_mask cannot be empty".to_string());
        }
        let legal_set: BTreeSet<Space> = legal_mask.iter().copied().collect();
        for (&space, &count) in raw_visits {
            if count > 0 && !legal_set.contains(&space) {
                return Err(format!(
                    "illegal action {space:?} received non-zero visit count {count}"
                ));
            }
        }

        let mut visit_counts = BTreeMap::new();
        let mut total_visits = 0u64;
        for &space in &legal_set {
            let count = raw_visits.get(&space).copied().unwrap_or(0);
            visit_counts.insert(space, count);
            total_visits = total_visits.saturating_add(count);
        }
        if total_visits == 0 {
            return Err("total root visits across legal_mask must be > 0".to_string());
        }

        let denom = total_visits as f64;
        let mut probabilities = BTreeMap::new();
        for (&space, &count) in &visit_counts {
            probabilities.insert(space, (count as f64) / denom);
        }

        let dist = Self {
            total_visits,
            visit_counts,
            probabilities,
        };
        dist.validate_fail_closed(&legal_set)?;
        Ok(dist)
    }

    /// Fail-closed verification that probabilities are finite, non-negative,
    /// zero outside `legal_set`, and sum to 1.0 within `1e-9`.
    pub fn validate_fail_closed(&self, legal_set: &BTreeSet<Space>) -> Result<(), String> {
        if self.total_visits == 0 {
            return Err("total_visits must be > 0".to_string());
        }
        let mut prob_sum = 0.0_f64;
        for (&space, &prob) in &self.probabilities {
            if !prob.is_finite() || prob < 0.0 {
                return Err(format!("invalid probability {prob} for {space:?}"));
            }
            if !legal_set.contains(&space) && prob > 0.0 {
                return Err(format!(
                    "illegal action {space:?} has non-zero probability {prob}"
                ));
            }
            prob_sum += prob;
        }
        if (prob_sum - 1.0).abs() > 1e-9 {
            return Err(format!(
                "probability distribution does not sum to 1.0 (got {prob_sum})"
            ));
        }
        Ok(())
    }

    /// Probability assigned to `space` (0.0 for any unmasked/illegal space).
    pub fn probability_of(&self, space: Space) -> f64 {
        self.probabilities.get(&space).copied().unwrap_or(0.0)
    }
}

/// Complete JSONL-serializable teacher training sample.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeacherSampleRecord {
    pub episode_id: String,
    pub step_index: u32,
    pub split: DatasetSplit,
    pub metadata: TeacherDatasetMetadata,
    pub observation: ObservationSafeSnapshot,
    pub legal_mask: Vec<Space>,
    pub label: RootVisitDistribution,
    pub terminal_value: Option<f64>,
}

impl TeacherSampleRecord {
    /// Fail-closed validation of the full teacher record.
    pub fn validate(&self) -> Result<(), String> {
        if self.episode_id.trim().is_empty() {
            return Err("episode_id must be non-empty".to_string());
        }
        if self.metadata.code_sha.trim().is_empty() {
            return Err("metadata.code_sha must be non-empty".to_string());
        }
        if let Some(v) = self.terminal_value {
            if !v.is_finite() {
                return Err(format!("terminal_value must be finite, got {v}"));
            }
        }
        let legal_set: BTreeSet<Space> = self.legal_mask.iter().copied().collect();
        self.label.validate_fail_closed(&legal_set)
    }

    pub fn to_jsonl_line(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|e| format!("jsonl serialize failed: {e}"))
    }

    pub fn from_jsonl_line(line: &str) -> Result<Self, String> {
        let record: Self =
            serde_json::from_str(line).map_err(|e| format!("jsonl deserialize failed: {e}"))?;
        record.validate()?;
        Ok(record)
    }
}

/// Deterministic FNV-1a 64-bit hash used for cross-platform stable episode splitting.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Deterministically assigns `episode_id` to `Train`, `Validation`, or `Test`
/// given percentage thresholds (`train_pct + val_pct <= 100`).
pub fn assign_episode_split(
    episode_id: &str,
    train_pct: u8,
    val_pct: u8,
) -> Result<DatasetSplit, String> {
    if episode_id.trim().is_empty() {
        return Err("episode_id must be non-empty".to_string());
    }
    if u16::from(train_pct) + u16::from(val_pct) > 100 {
        return Err(format!(
            "train_pct ({train_pct}) + val_pct ({val_pct}) must be <= 100"
        ));
    }
    let bucket = (fnv1a_64(episode_id.as_bytes()) % 100) as u8;
    if bucket < train_pct {
        Ok(DatasetSplit::Train)
    } else if bucket < train_pct + val_pct {
        Ok(DatasetSplit::Validation)
    } else {
        Ok(DatasetSplit::Test)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn root_visit_distribution_rejects_illegal_visits_and_normalizes_legal_mask() {
        let legal = vec![Space::Forest, Space::ClayPit, Space::ReedBank];
        let mut bad_visits = BTreeMap::new();
        bad_visits.insert(Space::Forest, 10);
        bad_visits.insert(Space::Fishing, 2); // illegal!

        let err = RootVisitDistribution::from_legal_visits(&legal, &bad_visits)
            .expect_err("illegal action visits must fail closed");
        assert!(err.contains("illegal action"));

        let mut good_visits = BTreeMap::new();
        good_visits.insert(Space::Forest, 15);
        good_visits.insert(Space::ClayPit, 5);
        let dist = RootVisitDistribution::from_legal_visits(&legal, &good_visits)
            .expect("valid legal visits");
        assert_eq!(dist.total_visits, 20);
        assert!((dist.probability_of(Space::Forest) - 0.75).abs() < 1e-9);
        assert!((dist.probability_of(Space::ClayPit) - 0.25).abs() < 1e-9);
        assert_eq!(dist.probability_of(Space::ReedBank), 0.0);
        assert_eq!(dist.probability_of(Space::Fishing), 0.0);
    }

    #[test]
    fn observation_snapshot_leaks_no_seed_or_future_round_order() {
        // Two games with different RNG seeds (and therefore different hidden round decks)
        let g1 = Game::new(Config {
            players: 4,
            seed: 1001,
            ..Config::default()
        });
        let g2 = Game::new(Config {
            players: 4,
            seed: 9999,
            ..Config::default()
        });

        let s1 = ObservationSafeSnapshot::from_public_state(&g1.public, 0).expect("s1");
        let s2 = ObservationSafeSnapshot::from_public_state(&g2.public, 0).expect("s2");

        // Round 1 revealed count and public supplies are identical regardless of hidden future deck
        assert_eq!(s1.round, s2.round);
        assert_eq!(s1.revealed_round_count, s2.revealed_round_count);
        assert_eq!(s1.public_supplies, s2.public_supplies);

        let json = serde_json::to_string(&s1).expect("serialize snapshot");
        assert!(!json.contains("\"seed\""));
        assert!(!json.contains("\"hand\""));
        assert!(!json.contains("\"deck\""));
        assert!(!json.contains("\"future\""));
    }

    #[test]
    fn episode_split_is_deterministic_and_record_jsonl_round_trips() {
        let ep = "ep-4p-cardless-seed-42";
        let split1 = assign_episode_split(ep, 70, 15).expect("split1");
        let split2 = assign_episode_split(ep, 70, 15).expect("split2");
        assert_eq!(split1, split2);

        let game = Game::new(Config {
            players: 2,
            seed: 42,
            ..Config::default()
        });
        let obs = ObservationSafeSnapshot::from_public_state(&game.public, 0).expect("obs");
        let legal_mask = vec![Space::Forest, Space::DayLaborer];
        let mut visits = BTreeMap::new();
        visits.insert(Space::Forest, 12);
        visits.insert(Space::DayLaborer, 4);
        let label = RootVisitDistribution::from_legal_visits(&legal_mask, &visits).expect("label");

        let record = TeacherSampleRecord {
            episode_id: ep.to_string(),
            step_index: 0,
            split: split1,
            metadata: TeacherDatasetMetadata {
                code_sha: "f831c659".to_string(),
                model_version: "puct-v1".to_string(),
                rule_log_version: 5,
                search_config_id: "puct-default-cardless".to_string(),
                player_count: 2,
                cardless: true,
            },
            observation: obs,
            legal_mask,
            label,
            terminal_value: Some(0.5),
        };

        let line = record.to_jsonl_line().expect("to jsonl");
        let parsed = TeacherSampleRecord::from_jsonl_line(&line).expect("from jsonl");
        assert_eq!(parsed, record);
    }
}
