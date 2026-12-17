//! Shared foundation for worker movement, reuse, mid-round retrieval, dual-space use,
//! and on-card worker slots (#593).
//!
//! Covers:
//! 1. Per-round worker placement history (1st/2nd space per player, previous turn's space: A130/C022/C150/D094/D150)
//! 2. Worker movement vacating origin (A129/B130/B150/B152/C022/E010) and dual-space simultaneous use keeping origin occupied (C023)
//! 3. Mid-work-phase retrieval to home for same-round re-placement (D093/D094/D150)
//! 4. On-card worker placement and return-home cleanup (D103)

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// A single worker placement record in the current round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementRecord {
    pub player_id: usize,
    pub space: Space,
}

/// Tracks ordered worker placements within a round for history-dependent cards.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundWorkerHistory {
    pub placements: Vec<PlacementRecord>,
}

impl RoundWorkerHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, player_id: usize, space: Space) {
        self.placements.push(PlacementRecord { player_id, space });
    }

    /// Returns the `ordinal_1_based` (1 = 1st, 2 = 2nd, ...) space used by `player_id` this round.
    pub fn player_nth_space(&self, player_id: usize, ordinal_1_based: usize) -> Option<Space> {
        if ordinal_1_based == 0 {
            return None;
        }
        self.placements
            .iter()
            .filter(|r| r.player_id == player_id)
            .nth(ordinal_1_based - 1)
            .map(|r| r.space)
    }

    /// Returns the immediately preceding placement in the round (if any).
    pub fn last_placement(&self) -> Option<PlacementRecord> {
        self.placements.last().copied()
    }

    pub fn reset_for_next_round(&mut self) {
        self.placements.clear();
    }
}

/// Error returned when a worker movement or retrieval operation is illegal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerMoveError {
    OriginWorkerNotFound { player_id: usize, space: Space },
    TargetSpaceOccupied { space: Space },
}

/// Worker placed on a card rather than a standard board action space (e.g. D103).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnCardWorker {
    pub card_id: String,
    pub player_id: usize,
}

/// Ledger tracking active board worker placements, workers in hand, and on-card workers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerMovementLedger {
    /// Board occupancies: `(space, player_id)` (supports multi-occupancy when permitted).
    pub board_occupants: Vec<(Space, usize)>,
    /// Number of unplaced workers currently in hand per player.
    pub workers_in_hand: Vec<u8>,
    /// Workers currently placed on cards (e.g. D103).
    pub on_card_workers: Vec<OnCardWorker>,
}

impl WorkerMovementLedger {
    pub fn new(initial_workers_per_player: Vec<u8>) -> Self {
        Self {
            board_occupants: Vec::new(),
            workers_in_hand: initial_workers_per_player,
            on_card_workers: Vec::new(),
        }
    }

    pub fn is_space_occupied(&self, space: Space) -> bool {
        self.board_occupants.iter().any(|&(s, _)| s == space)
    }

    /// Places one worker from `player_id`'s hand onto `space`.
    pub fn place_worker(&mut self, player_id: usize, space: Space) -> bool {
        let Some(hand) = self.workers_in_hand.get_mut(player_id) else {
            return false;
        };
        if *hand == 0 {
            return false;
        }
        *hand -= 1;
        self.board_occupants.push((space, player_id));
        true
    }

    /// Moves one worker of `player_id` from `from` to `to`, vacating `from` (A129/B130/B150/B152/C022/E010).
    /// If `allow_occupied_target` is false and `to` is occupied, fails without mutating state.
    pub fn move_worker(
        &mut self,
        player_id: usize,
        from: Space,
        to: Space,
        allow_occupied_target: bool,
    ) -> Result<(), WorkerMoveError> {
        if !allow_occupied_target && self.is_space_occupied(to) {
            return Err(WorkerMoveError::TargetSpaceOccupied { space: to });
        }
        let Some(pos) = self
            .board_occupants
            .iter()
            .position(|&(s, p)| s == from && p == player_id)
        else {
            return Err(WorkerMoveError::OriginWorkerNotFound {
                player_id,
                space: from,
            });
        };
        self.board_occupants.remove(pos);
        self.board_occupants.push((to, player_id));
        Ok(())
    }

    /// C023: uses `second` simultaneously while keeping `origin` occupied by `player_id`.
    pub fn use_second_space_keeping_origin(
        &mut self,
        player_id: usize,
        origin: Space,
        second: Space,
        allow_occupied_second: bool,
    ) -> Result<(), WorkerMoveError> {
        if !self
            .board_occupants
            .iter()
            .any(|&(s, p)| s == origin && p == player_id)
        {
            return Err(WorkerMoveError::OriginWorkerNotFound {
                player_id,
                space: origin,
            });
        }
        if !allow_occupied_second && self.is_space_occupied(second) {
            return Err(WorkerMoveError::TargetSpaceOccupied { space: second });
        }
        self.board_occupants.push((second, player_id));
        Ok(())
    }

    /// D093/D094/D150: retrieves one worker of `player_id` from `space` back to hand mid-round
    /// so it can be placed again in the same round. When `vacate_space` is true, `space` is freed.
    pub fn retrieve_worker_home_mid_round(
        &mut self,
        player_id: usize,
        space: Space,
        vacate_space: bool,
    ) -> Result<(), WorkerMoveError> {
        let Some(pos) = self
            .board_occupants
            .iter()
            .position(|&(s, p)| s == space && p == player_id)
        else {
            return Err(WorkerMoveError::OriginWorkerNotFound { player_id, space });
        };
        if vacate_space {
            self.board_occupants.remove(pos);
        }
        if let Some(hand) = self.workers_in_hand.get_mut(player_id) {
            *hand = hand.saturating_add(1);
        }
        Ok(())
    }

    /// D103: places a worker from `player_id`'s hand onto `card_id`.
    pub fn place_worker_on_card(&mut self, player_id: usize, card_id: impl Into<String>) -> bool {
        let Some(hand) = self.workers_in_hand.get_mut(player_id) else {
            return false;
        };
        if *hand == 0 {
            return false;
        }
        *hand -= 1;
        self.on_card_workers.push(OnCardWorker {
            card_id: card_id.into(),
            player_id,
        });
        true
    }

    /// Return Home phase: returns all board workers and on-card workers (D103) to their owners' hands.
    pub fn return_all_workers_home(&mut self) {
        for (_, pid) in self.board_occupants.drain(..) {
            if let Some(hand) = self.workers_in_hand.get_mut(pid) {
                *hand = hand.saturating_add(1);
            }
        }
        for slot in self.on_card_workers.drain(..) {
            if let Some(hand) = self.workers_in_hand.get_mut(slot.player_id) {
                *hand = hand.saturating_add(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_history_tracks_nth_and_previous_placement() {
        let mut history = RoundWorkerHistory::new();
        history.record(0, Space::Forest);
        history.record(1, Space::ClayPit);
        history.record(0, Space::ReedBank);

        assert_eq!(history.player_nth_space(0, 1), Some(Space::Forest));
        assert_eq!(history.player_nth_space(0, 2), Some(Space::ReedBank));
        assert_eq!(history.player_nth_space(0, 3), None);
        assert_eq!(
            history.last_placement(),
            Some(PlacementRecord {
                player_id: 0,
                space: Space::ReedBank
            })
        );

        history.reset_for_next_round();
        assert_eq!(history.last_placement(), None);
    }

    #[test]
    fn a129_move_vacates_origin_and_allows_occupied_target() {
        let mut ledger = WorkerMovementLedger::new(vec![2, 2]);
        assert!(ledger.place_worker(0, Space::FarmExpansion));
        assert!(ledger.place_worker(1, Space::GrainSeeds));

        // Disallowing occupied target fails cleanly.
        assert_eq!(
            ledger.move_worker(0, Space::FarmExpansion, Space::GrainSeeds, false),
            Err(WorkerMoveError::TargetSpaceOccupied {
                space: Space::GrainSeeds
            })
        );
        assert!(ledger.is_space_occupied(Space::FarmExpansion));

        // A129 allows moving to occupied GrainSeeds and vacates FarmExpansion.
        assert_eq!(
            ledger.move_worker(0, Space::FarmExpansion, Space::GrainSeeds, true),
            Ok(())
        );
        assert!(!ledger.is_space_occupied(Space::FarmExpansion));
        assert!(ledger.is_space_occupied(Space::GrainSeeds));
    }

    #[test]
    fn c023_dual_space_keeps_origin_occupied() {
        let mut ledger = WorkerMovementLedger::new(vec![2]);
        assert!(ledger.place_worker(0, Space::Forest));
        assert_eq!(
            ledger.use_second_space_keeping_origin(0, Space::Forest, Space::ClayPit, false),
            Ok(())
        );
        assert!(ledger.is_space_occupied(Space::Forest));
        assert!(ledger.is_space_occupied(Space::ClayPit));
    }

    #[test]
    fn mid_round_retrieval_and_d103_on_card_return_home() {
        let mut ledger = WorkerMovementLedger::new(vec![2, 2]);
        assert!(ledger.place_worker(0, Space::Fishing));
        assert_eq!(ledger.workers_in_hand[0], 1);

        // Retrieve worker mid-round, vacating Fishing and restoring hand count to 2.
        assert_eq!(
            ledger.retrieve_worker_home_mid_round(0, Space::Fishing, true),
            Ok(())
        );
        assert!(!ledger.is_space_occupied(Space::Fishing));
        assert_eq!(ledger.workers_in_hand[0], 2);

        // D103: place worker on card, then verify return_all_workers_home restores all workers.
        assert!(ledger.place_worker_on_card(1, "D103"));
        assert_eq!(ledger.workers_in_hand[1], 1);
        assert_eq!(ledger.on_card_workers.len(), 1);

        ledger.return_all_workers_home();
        assert_eq!(ledger.workers_in_hand, vec![2, 2]);
        assert!(ledger.on_card_workers.is_empty());
        assert!(ledger.board_occupants.is_empty());
    }
}
