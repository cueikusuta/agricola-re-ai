//! 4-player draft, card-synergy, and seat-rotation AI evaluation harness (#106).
//!
//! Provides deterministic, observation-safe primitives for:
//! - Full 4-seat cyclic rotation schedules on identical seeds, decks, and draft formats
//!   (`Deal7_7`, `Draft7_7`, `Draft10_7`).
//! - Stratified aggregation of solo first-place rate, shared-first tie rate, mean VP,
//!   mean VP margin over table average, execution time, and Wilson 95% CI.
//! - Public-observation-only draft baselines (`StandaloneValue`, `HandSynergy`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Card distribution / draft format tracked independently in evaluation reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DraftFormat {
    Deal7_7,
    Draft7_7,
    Draft10_7,
}

/// A single scheduled 4-player match within a cyclic seat-rotation block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatRotationMatch {
    pub seed: u64,
    pub format: DraftFormat,
    pub rotation_index: usize,
    pub seat_agents: [String; 4],
}

/// Completed outcome of a single 4-player rotated match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchOutcomeRecord {
    pub seed: u64,
    pub format: DraftFormat,
    pub seat_agents: [String; 4],
    pub scores: [i32; 4],
    pub elapsed_ms: [u64; 4],
}

/// Stratified summary metrics for one agent under one `DraftFormat`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentEvalSummary {
    pub agent: String,
    pub format: DraftFormat,
    pub games: u32,
    pub solo_firsts: u32,
    pub shared_firsts: u32,
    pub first_rate: f64,
    pub shared_first_rate: f64,
    pub first_rate_ci95: (f64, f64),
    pub mean_vp: f64,
    pub mean_vp_margin: f64,
    pub mean_elapsed_ms: f64,
}

/// Builds the 4 cyclic seat rotations for a given `(seed, format, agents)` tuple so
/// every agent plays each seat `0..4` on the exact same deal and seed.
pub fn build_seat_rotations(
    seed: u64,
    format: DraftFormat,
    agents: &[String; 4],
) -> Vec<SeatRotationMatch> {
    (0..4)
        .map(|rot| {
            let seat_agents = [
                agents[rot % 4].clone(),
                agents[(rot + 1) % 4].clone(),
                agents[(rot + 2) % 4].clone(),
                agents[(rot + 3) % 4].clone(),
            ];
            SeatRotationMatch {
                seed,
                format,
                rotation_index: rot,
                seat_agents,
            }
        })
        .collect()
}

/// Computes the Wilson 95% confidence interval `(low, high)` for `successes / trials`.
pub fn wilson_ci95(successes: u32, trials: u32) -> (f64, f64) {
    if trials == 0 {
        return (0.0, 0.0);
    }
    let z = 1.959963984540054_f64;
    let n = f64::from(trials);
    let p = f64::from(successes) / n;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let half = (z / denom) * ((p * (1.0 - p) + z2 / (4.0 * n)) / n).sqrt();
    (
        (center - half).clamp(0.0, 1.0),
        (center + half).clamp(0.0, 1.0),
    )
}

#[derive(Default)]
struct RawAccumulator {
    games: u32,
    solo_firsts: u32,
    shared_firsts: u32,
    vp_sum: f64,
    margin_sum: f64,
    elapsed_ms_sum: f64,
}

/// Aggregates rotated 4-player match outcomes stratified by `(DraftFormat, agent_name)`.
pub fn aggregate_rotation_results(
    records: &[MatchOutcomeRecord],
) -> BTreeMap<(DraftFormat, String), AgentEvalSummary> {
    let mut accs: BTreeMap<(DraftFormat, String), RawAccumulator> = BTreeMap::new();

    for rec in records {
        let max_score = rec.scores.iter().copied().max().unwrap_or(0);
        let winners = rec.scores.iter().filter(|&&s| s == max_score).count();
        let table_mean = f64::from(rec.scores.iter().sum::<i32>()) / 4.0;

        for seat in 0..4 {
            let key = (rec.format, rec.seat_agents[seat].clone());
            let entry = accs.entry(key).or_default();
            entry.games += 1;
            if rec.scores[seat] == max_score {
                if winners == 1 {
                    entry.solo_firsts += 1;
                } else {
                    entry.shared_firsts += 1;
                }
            }
            let vp = f64::from(rec.scores[seat]);
            entry.vp_sum += vp;
            entry.margin_sum += vp - table_mean;
            entry.elapsed_ms_sum += rec.elapsed_ms[seat] as f64;
        }
    }

    accs.into_iter()
        .map(|((format, agent), acc)| {
            let g = f64::from(acc.games.max(1));
            let any_first = acc.solo_firsts + acc.shared_firsts;
            let summary = AgentEvalSummary {
                agent: agent.clone(),
                format,
                games: acc.games,
                solo_firsts: acc.solo_firsts,
                shared_firsts: acc.shared_firsts,
                first_rate: f64::from(acc.solo_firsts) / g,
                shared_first_rate: f64::from(acc.shared_firsts) / g,
                first_rate_ci95: wilson_ci95(any_first, acc.games),
                mean_vp: acc.vp_sum / g,
                mean_vp_margin: acc.margin_sum / g,
                mean_elapsed_ms: acc.elapsed_ms_sum / g,
            };
            ((format, agent), summary)
        })
        .collect()
}

/// Public-observation-only draft evaluation profile for card selection baselines.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CardSynergyModel {
    pub standalone_values: BTreeMap<String, i32>,
    pub pair_synergies: BTreeMap<(String, String), i32>,
}

impl CardSynergyModel {
    pub fn set_standalone(&mut self, card_id: &str, value: i32) {
        self.standalone_values.insert(card_id.to_string(), value);
    }

    pub fn set_pair_synergy(&mut self, a: &str, b: &str, bonus: i32) {
        let key = canonical_pair(a, b);
        self.pair_synergies.insert(key, bonus);
    }

    /// Evaluates a candidate card using only standalone value.
    pub fn score_standalone(&self, candidate: &str) -> i32 {
        self.standalone_values.get(candidate).copied().unwrap_or(0)
    }

    /// Evaluates a candidate card given the player's already-drafted own hand.
    pub fn score_with_hand_synergy(&self, candidate: &str, drafted_hand: &[String]) -> i32 {
        let base = self.score_standalone(candidate);
        let synergy: i32 = drafted_hand
            .iter()
            .map(|held| {
                self.pair_synergies
                    .get(&canonical_pair(candidate, held))
                    .copied()
                    .unwrap_or(0)
            })
            .sum();
        base + synergy
    }

    /// Picks the highest-scoring card from `pack` (deterministic tie-break by card ID).
    pub fn pick_best_card(
        &self,
        pack: &[String],
        drafted_hand: &[String],
        use_synergy: bool,
    ) -> Option<String> {
        pack.iter()
            .max_by(|a, b| {
                let sa = if use_synergy {
                    self.score_with_hand_synergy(a, drafted_hand)
                } else {
                    self.score_standalone(a)
                };
                let sb = if use_synergy {
                    self.score_with_hand_synergy(b, drafted_hand)
                } else {
                    self.score_standalone(b)
                };
                sa.cmp(&sb).then_with(|| b.cmp(a))
            })
            .cloned()
    }
}

fn canonical_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_rotation_covers_every_agent_in_every_seat() {
        let agents = [
            "puct".to_string(),
            "mcts".to_string(),
            "greedy".to_string(),
            "heuristic".to_string(),
        ];
        let schedule = build_seat_rotations(42, DraftFormat::Draft10_7, &agents);
        assert_eq!(schedule.len(), 4);
        for seat in 0..4 {
            let mut seen: Vec<&str> = schedule
                .iter()
                .map(|m| m.seat_agents[seat].as_str())
                .collect();
            seen.sort_unstable();
            assert_eq!(seen, vec!["greedy", "heuristic", "mcts", "puct"]);
        }
    }

    #[test]
    fn aggregation_separates_solo_win_tie_and_draft_formats() {
        let agents = [
            "puct".to_string(),
            "mcts".to_string(),
            "greedy".to_string(),
            "heuristic".to_string(),
        ];
        let r1 = MatchOutcomeRecord {
            seed: 1,
            format: DraftFormat::Draft7_7,
            seat_agents: agents.clone(),
            scores: [44, 38, 34, 32],
            elapsed_ms: [100, 120, 40, 60],
        };
        let r2 = MatchOutcomeRecord {
            seed: 2,
            format: DraftFormat::Draft7_7,
            seat_agents: agents.clone(),
            scores: [40, 40, 30, 30],
            elapsed_ms: [110, 130, 40, 60],
        };
        let r3 = MatchOutcomeRecord {
            seed: 1,
            format: DraftFormat::Deal7_7,
            seat_agents: agents,
            scores: [30, 42, 35, 33],
            elapsed_ms: [90, 100, 40, 60],
        };

        let summary = aggregate_rotation_results(&[r1, r2, r3]);
        let puct_draft = &summary[&(DraftFormat::Draft7_7, "puct".to_string())];
        assert_eq!(puct_draft.games, 2);
        assert_eq!(puct_draft.solo_firsts, 1);
        assert_eq!(puct_draft.shared_firsts, 1);
        assert!((puct_draft.first_rate - 0.5).abs() < 1e-9);
        assert!((puct_draft.shared_first_rate - 0.5).abs() < 1e-9);
        assert!(puct_draft.first_rate_ci95.0 > 0.0 && puct_draft.first_rate_ci95.1 <= 1.0);

        let puct_deal = &summary[&(DraftFormat::Deal7_7, "puct".to_string())];
        assert_eq!(puct_deal.games, 1);
        assert_eq!(puct_deal.solo_firsts, 0);
    }

    #[test]
    fn synergy_draft_policy_beats_standalone_when_combo_exists() {
        let mut model = CardSynergyModel::default();
        model.set_standalone("A001", 6);
        model.set_standalone("A002", 4);
        model.set_pair_synergy("A002", "B010", 5);

        let pack = vec!["A001".to_string(), "A002".to_string()];
        let hand = vec!["B010".to_string()];

        assert_eq!(
            model.pick_best_card(&pack, &hand, false).as_deref(),
            Some("A001")
        );
        assert_eq!(
            model.pick_best_card(&pack, &hand, true).as_deref(),
            Some("A002")
        );
    }
}
