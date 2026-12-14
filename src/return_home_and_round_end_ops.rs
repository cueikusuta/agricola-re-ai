//! Shared foundation for Return Home phase and round-end card effects (#633).
//!
//! Covers:
//! - Five explicit sub-stages (`ReturnHomeStart`, `WorkerReturning`, `DuringReturnHome`,
//!   `ImmediatelyAfterReturnHome`, `SpecificRoundEnd(u8)`)
//! - Context exposing worker owner/space/newborn flag, round-gained resources, and played round
//! - Foundation capabilities: optional payment, player choice, grant to another player,
//!   extra action, and using an action space without placing a worker
//! - Deterministic simultaneous-effect queue with JSON save/restore/replay round-trip
//! - Explicit 14-card capability matrix (`A029..D107`)

use crate::model::{Good, Space, Supply};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Explicit sub-stage of the Return Home & Round-End pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReturnHomeStage {
    ReturnHomeStart,
    WorkerReturning,
    DuringReturnHome,
    ImmediatelyAfterReturnHome,
    SpecificRoundEnd(u8),
}

/// Metadata for a worker returning home from a space (including newborn marker).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningWorkerInfo {
    pub owner: usize,
    pub space: Space,
    pub is_newborn: bool,
}

/// Shared read-only context supplied to Return Home & Round-End triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnHomeContext {
    pub round: u8,
    pub start_player: usize,
    pub player_count: usize,
    pub returning_workers: Vec<ReturningWorkerInfo>,
    /// Resources acquired by each player during the current round.
    pub goods_gained_this_round: Vec<Supply>,
    /// Round in which the evaluated card was played (if applicable).
    pub card_played_round: Option<u8>,
}

impl ReturnHomeContext {
    /// Returns all returning workers owned by `player_id`.
    pub fn workers_of(&self, player_id: usize) -> Vec<ReturningWorkerInfo> {
        self.returning_workers
            .iter()
            .copied()
            .filter(|w| w.owner == player_id)
            .collect()
    }

    /// Returns whether `player_id` has a newborn returning home this round.
    pub fn has_returning_newborn(&self, player_id: usize) -> bool {
        self.returning_workers
            .iter()
            .any(|w| w.owner == player_id && w.is_newborn)
    }

    /// Returns how much of `good` `player_id` gained during this round.
    pub fn round_gain_of(&self, player_id: usize, good: Good) -> u32 {
        self.goods_gained_this_round
            .get(player_id)
            .map_or(0, |s| s.get(good))
    }
}

/// Core effect capability executed during Return Home / Round-End.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReturnHomeCapability {
    OptionalPayment {
        pay: Vec<(Good, u32)>,
        gain: Vec<(Good, u32)>,
    },
    PlayerChoice {
        option_count: usize,
    },
    GrantToOtherPlayer {
        target_player: usize,
        good: Good,
        amount: u32,
    },
    UseSpaceWithoutWorker {
        space: Space,
    },
    ExtraAction {
        action_key: String,
    },
}

/// A queued Return Home / Round-End effect awaiting resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingReturnHomeEffect {
    pub stage: ReturnHomeStage,
    pub player_id: usize,
    pub card_id: String,
    pub capability: ReturnHomeCapability,
}

/// Resumable, serializable queue ordering simultaneous Return Home / Round-End effects
/// by `(stage, turn_order_from_start_player, card_id)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnHomeEffectQueue {
    pub round: u8,
    pub pending: VecDeque<PendingReturnHomeEffect>,
}

impl ReturnHomeEffectQueue {
    pub fn from_effects(
        round: u8,
        start_player: usize,
        player_count: usize,
        mut effects: Vec<PendingReturnHomeEffect>,
    ) -> Self {
        effects.sort_by(|a, b| {
            let a_seat = if player_count > 0 {
                (a.player_id + player_count - (start_player % player_count)) % player_count
            } else {
                a.player_id
            };
            let b_seat = if player_count > 0 {
                (b.player_id + player_count - (start_player % player_count)) % player_count
            } else {
                b.player_id
            };
            a.stage
                .cmp(&b.stage)
                .then_with(|| a_seat.cmp(&b_seat))
                .then_with(|| a.card_id.cmp(&b.card_id))
        });
        Self {
            round,
            pending: effects.into(),
        }
    }

    pub fn peek(&self) -> Option<&PendingReturnHomeEffect> {
        self.pending.front()
    }

    pub fn pop_next(&mut self) -> Option<PendingReturnHomeEffect> {
        self.pending.pop_front()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Static capability-mapping row for the 14 cards tracked by Issue #633.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnHomeCardMapping {
    pub card_id: &'static str,
    pub stage: ReturnHomeStage,
    pub capability_summary: &'static str,
    /// True for cards whose spec JSON is currently `needs_resolution` (B139/C155/D018/D102/D107).
    pub spec_needs_resolution: bool,
}

/// Authoritative mapping of all 14 Issue #633 cards to Return Home / Round-End capabilities.
pub const RETURN_HOME_14_CARD_MATRIX: [ReturnHomeCardMapping; 14] = [
    ReturnHomeCardMapping {
        card_id: "A029",
        stage: ReturnHomeStage::DuringReturnHome,
        capability_summary: "optional_payment_or_choice",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "A035",
        stage: ReturnHomeStage::ImmediatelyAfterReturnHome,
        capability_summary: "extra_action",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "A053",
        stage: ReturnHomeStage::ReturnHomeStart,
        capability_summary: "worker_space_inspection",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "A100",
        stage: ReturnHomeStage::DuringReturnHome,
        capability_summary: "use_space_without_worker",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "A141",
        stage: ReturnHomeStage::WorkerReturning,
        capability_summary: "worker_owner_and_newborn_check",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "B139",
        stage: ReturnHomeStage::DuringReturnHome,
        capability_summary: "choice_and_round_gain",
        spec_needs_resolution: true,
    },
    ReturnHomeCardMapping {
        card_id: "C097",
        stage: ReturnHomeStage::ImmediatelyAfterReturnHome,
        capability_summary: "grant_to_other_player",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "C155",
        stage: ReturnHomeStage::DuringReturnHome,
        capability_summary: "optional_payment",
        spec_needs_resolution: true,
    },
    ReturnHomeCardMapping {
        card_id: "D010",
        stage: ReturnHomeStage::SpecificRoundEnd(13),
        capability_summary: "specific_round_end_trigger",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "D018",
        stage: ReturnHomeStage::DuringReturnHome,
        capability_summary: "extra_action",
        spec_needs_resolution: true,
    },
    ReturnHomeCardMapping {
        card_id: "D052",
        stage: ReturnHomeStage::ImmediatelyAfterReturnHome,
        capability_summary: "round_gain_reference",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "D079",
        stage: ReturnHomeStage::ReturnHomeStart,
        capability_summary: "optional_payment",
        spec_needs_resolution: false,
    },
    ReturnHomeCardMapping {
        card_id: "D102",
        stage: ReturnHomeStage::WorkerReturning,
        capability_summary: "worker_space_and_choice",
        spec_needs_resolution: true,
    },
    ReturnHomeCardMapping {
        card_id: "D107",
        stage: ReturnHomeStage::SpecificRoundEnd(14),
        capability_summary: "played_round_reference",
        spec_needs_resolution: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_inspects_workers_newborns_and_round_gains() {
        let mut p0_gain = Supply::default();
        p0_gain.gain(Good::Wood, 3);
        let ctx = ReturnHomeContext {
            round: 6,
            start_player: 1,
            player_count: 3,
            returning_workers: vec![
                ReturningWorkerInfo {
                    owner: 0,
                    space: Space::Forest,
                    is_newborn: false,
                },
                ReturningWorkerInfo {
                    owner: 0,
                    space: Space::FamilyGrowthWithRoom,
                    is_newborn: true,
                },
                ReturningWorkerInfo {
                    owner: 1,
                    space: Space::ClayPit,
                    is_newborn: false,
                },
            ],
            goods_gained_this_round: vec![p0_gain, Supply::default(), Supply::default()],
            card_played_round: Some(2),
        };

        assert_eq!(ctx.workers_of(0).len(), 2);
        assert!(ctx.has_returning_newborn(0));
        assert!(!ctx.has_returning_newborn(1));
        assert_eq!(ctx.round_gain_of(0, Good::Wood), 3);
        assert_eq!(ctx.round_gain_of(1, Good::Wood), 0);
    }

    #[test]
    fn queue_orders_simultaneous_effects_and_roundtrips_json() {
        let effects = vec![
            PendingReturnHomeEffect {
                stage: ReturnHomeStage::ImmediatelyAfterReturnHome,
                player_id: 0,
                card_id: "A035".to_string(),
                capability: ReturnHomeCapability::ExtraAction {
                    action_key: "plow".to_string(),
                },
            },
            PendingReturnHomeEffect {
                stage: ReturnHomeStage::DuringReturnHome,
                player_id: 0,
                card_id: "A100".to_string(),
                capability: ReturnHomeCapability::UseSpaceWithoutWorker {
                    space: Space::Fishing,
                },
            },
            PendingReturnHomeEffect {
                stage: ReturnHomeStage::DuringReturnHome,
                player_id: 2,
                card_id: "A029".to_string(),
                capability: ReturnHomeCapability::OptionalPayment {
                    pay: vec![(Good::Food, 1)],
                    gain: vec![(Good::Wood, 2)],
                },
            },
        ];

        // Start player = 2 in 3-player game -> seat order is 2, 0, 1.
        let queue = ReturnHomeEffectQueue::from_effects(6, 2, 3, effects);
        let json = serde_json::to_string(&queue).unwrap();
        let mut restored: ReturnHomeEffectQueue = serde_json::from_str(&json).unwrap();
        assert_eq!(queue, restored);

        assert_eq!(restored.pop_next().unwrap().card_id, "A029");
        assert_eq!(restored.pop_next().unwrap().card_id, "A100");
        assert_eq!(restored.pop_next().unwrap().card_id, "A035");
        assert!(restored.is_empty());
        assert_eq!(queue.peek().unwrap().card_id, "A029");
    }

    #[test]
    fn capability_matrix_covers_all_14_issue_633_cards() {
        assert_eq!(RETURN_HOME_14_CARD_MATRIX.len(), 14);
        let unresolved: Vec<&str> = RETURN_HOME_14_CARD_MATRIX
            .iter()
            .filter(|m| m.spec_needs_resolution)
            .map(|m| m.card_id)
            .collect();
        assert_eq!(unresolved, vec!["B139", "C155", "D018", "D102", "D107"]);
    }
}
