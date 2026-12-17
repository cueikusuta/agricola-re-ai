//! ch07 (#712): Round-boundary optional choice and action-grant decision channel.
//!
//! Provides a structured pending-decision queue for effects that fire at round
//! boundaries (`BeforeRoundStart`, `RoundStart`, `PreparationEnd`,
//! `WorkPhaseStart`), supporting:
//! - Deterministic clockwise decision order starting from the current starting player,
//! - Coexistence of multiple owners' pending optional effects without silent auto-apply
//!   (e.g., E102 / C103 optional purchases or B089 optional stone-house stable builds),
//! - Explicit action-grant timing separation (e.g., `WorkPhaseStart` for B070),
//! - Fail-closed validation against out-of-turn responses or declining mandatory triggers.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Ordered checkpoints across a round boundary where card triggers may open a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoundBoundaryPoint {
    BeforeRoundStart,
    RoundStart,
    PreparationEnd,
    WorkPhaseStart,
}

/// Categorized payload for a round-boundary trigger or action grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoundaryEffectKind {
    OptionalTrade {
        cost_summary: String,
        reward_summary: String,
    },
    OptionalBuildStable {
        wood_cost: u8,
        requires_stone_house: bool,
    },
    OptionalActionGrant {
        action_tag: String,
    },
    MandatoryTrigger {
        effect_tag: String,
    },
}

/// Single queued boundary effect awaiting or recording a player decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryDecisionEntry {
    pub entry_id: u64,
    pub round: u8,
    pub boundary: RoundBoundaryPoint,
    pub owner_seat: usize,
    pub card_id: String,
    pub optional: bool,
    pub kind: BoundaryEffectKind,
    pub resolved: bool,
    pub accepted: Option<bool>,
}

/// Fail-closed errors returned when resolving round-boundary decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundaryChannelError {
    NoPendingDecision,
    UnexpectedEntryId { expected: u64, got: u64 },
    WrongOwnerSeat { expected: usize, got: usize },
    CannotDeclineMandatory { entry_id: u64, card_id: String },
    InvalidPlayerCount,
}

impl fmt::Display for BoundaryChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPendingDecision => write!(f, "no pending round-boundary decision"),
            Self::UnexpectedEntryId { expected, got } => {
                write!(f, "expected entry_id {expected}, got {got}")
            }
            Self::WrongOwnerSeat { expected, got } => {
                write!(f, "expected owner seat {expected}, got {got}")
            }
            Self::CannotDeclineMandatory { entry_id, card_id } => write!(
                f,
                "cannot decline mandatory boundary trigger {card_id} (entry_id={entry_id})"
            ),
            Self::InvalidPlayerCount => write!(f, "player_count must be > 0"),
        }
    }
}

impl std::error::Error for BoundaryChannelError {}

/// Deterministic multi-owner decision queue for a single round's boundary windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBoundaryQueue {
    round: u8,
    player_count: usize,
    starting_player_seat: usize,
    next_entry_id: u64,
    entries: Vec<BoundaryDecisionEntry>,
}

impl RoundBoundaryQueue {
    pub fn new(
        round: u8,
        player_count: usize,
        starting_player_seat: usize,
    ) -> Result<Self, BoundaryChannelError> {
        if player_count == 0 {
            return Err(BoundaryChannelError::InvalidPlayerCount);
        }
        Ok(Self {
            round,
            player_count,
            starting_player_seat: starting_player_seat % player_count,
            next_entry_id: 1,
            entries: Vec::new(),
        })
    }

    pub fn round(&self) -> u8 {
        self.round
    }

    fn seat_order_key(&self, seat: usize) -> usize {
        let normalized = seat % self.player_count;
        (normalized + self.player_count - self.starting_player_seat) % self.player_count
    }

    /// Enqueues a boundary trigger and keeps the queue sorted by
    /// `(boundary, clockwise_seat_from_start_player, card_id, entry_id)`.
    pub fn enqueue(
        &mut self,
        boundary: RoundBoundaryPoint,
        owner_seat: usize,
        card_id: impl Into<String>,
        optional: bool,
        kind: BoundaryEffectKind,
    ) -> u64 {
        let entry_id = self.next_entry_id;
        self.next_entry_id += 1;
        let entry = BoundaryDecisionEntry {
            entry_id,
            round: self.round,
            boundary,
            owner_seat: owner_seat % self.player_count,
            card_id: card_id.into(),
            optional,
            kind,
            resolved: false,
            accepted: None,
        };
        self.entries.push(entry);
        let start = self.starting_player_seat;
        let count = self.player_count;
        self.entries.sort_by(|a, b| {
            let a_seat_key = (a.owner_seat + count - start) % count;
            let b_seat_key = (b.owner_seat + count - start) % count;
            a.boundary
                .cmp(&b.boundary)
                .then_with(|| a_seat_key.cmp(&b_seat_key))
                .then_with(|| a.card_id.cmp(&b.card_id))
                .then_with(|| a.entry_id.cmp(&b.entry_id))
        });
        entry_id
    }

    /// Returns the next unresolved boundary decision in deterministic turn order.
    pub fn next_pending(&self) -> Option<&BoundaryDecisionEntry> {
        self.entries.iter().find(|e| !e.resolved)
    }

    /// Returns the next unresolved decision at or before `boundary`.
    pub fn next_pending_for_boundary(
        &self,
        boundary: RoundBoundaryPoint,
    ) -> Option<&BoundaryDecisionEntry> {
        self.entries
            .iter()
            .find(|e| !e.resolved && e.boundary <= boundary)
    }

    /// Returns all unresolved decisions currently owned by `owner_seat`.
    pub fn pending_for_seat(&self, owner_seat: usize) -> Vec<&BoundaryDecisionEntry> {
        let target = owner_seat % self.player_count;
        self.entries
            .iter()
            .filter(|e| !e.resolved && e.owner_seat == target)
            .collect()
    }

    /// Resolves the next pending decision in queue order, enforcing owner seat
    /// and mandatory-trigger constraints.
    pub fn resolve_next(
        &mut self,
        owner_seat: usize,
        entry_id: u64,
        accept: bool,
    ) -> Result<BoundaryDecisionEntry, BoundaryChannelError> {
        let Some(pos) = self.entries.iter().position(|e| !e.resolved) else {
            return Err(BoundaryChannelError::NoPendingDecision);
        };
        let entry = &self.entries[pos];
        if entry.entry_id != entry_id {
            return Err(BoundaryChannelError::UnexpectedEntryId {
                expected: entry.entry_id,
                got: entry_id,
            });
        }
        let normalized_seat = owner_seat % self.player_count;
        if entry.owner_seat != normalized_seat {
            return Err(BoundaryChannelError::WrongOwnerSeat {
                expected: entry.owner_seat,
                got: normalized_seat,
            });
        }
        if !entry.optional && !accept {
            return Err(BoundaryChannelError::CannotDeclineMandatory {
                entry_id: entry.entry_id,
                card_id: entry.card_id.clone(),
            });
        }
        let entry_mut = &mut self.entries[pos];
        entry_mut.resolved = true;
        entry_mut.accepted = Some(accept);
        Ok(entry_mut.clone())
    }

    /// Returns `true` when every entry at or before `boundary` has been resolved.
    pub fn is_boundary_clear(&self, boundary: RoundBoundaryPoint) -> bool {
        self.next_pending_for_boundary(boundary).is_none()
    }

    /// Returns `true` when all queued entries across all boundaries are resolved.
    pub fn all_resolved(&self) -> bool {
        self.next_pending().is_none()
    }

    /// Returns all accepted entries for `boundary` in deterministic resolution order.
    pub fn accepted_entries(&self, boundary: RoundBoundaryPoint) -> Vec<&BoundaryDecisionEntry> {
        self.entries
            .iter()
            .filter(|e| e.boundary == boundary && e.resolved && e.accepted == Some(true))
            .collect()
    }

    /// Exposes the deterministic clockwise seat priority key for testing/inspection.
    pub fn seat_priority(&self, seat: usize) -> usize {
        self.seat_order_key(seat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_multi_owner_pending_decisions_clockwise_by_boundary() {
        let mut q = RoundBoundaryQueue::new(6, 4, 2).expect("valid queue");

        let b070_id = q.enqueue(
            RoundBoundaryPoint::WorkPhaseStart,
            0,
            "B070",
            true,
            BoundaryEffectKind::OptionalActionGrant {
                action_tag: "work_phase_start_bonus".to_string(),
            },
        );
        let e102_id = q.enqueue(
            RoundBoundaryPoint::RoundStart,
            1,
            "E102",
            true,
            BoundaryEffectKind::OptionalTrade {
                cost_summary: "2 food".to_string(),
                reward_summary: "1 grain".to_string(),
            },
        );
        let b089_id = q.enqueue(
            RoundBoundaryPoint::RoundStart,
            3,
            "B089",
            true,
            BoundaryEffectKind::OptionalBuildStable {
                wood_cost: 1,
                requires_stone_house: true,
            },
        );

        // Starting player is seat 2 -> clockwise order is 2, 3, 0, 1.
        // At RoundStart, seat 3 (B089) must resolve before seat 1 (E102),
        // and both resolve before WorkPhaseStart (B070 on seat 0).
        assert_eq!(q.seat_priority(2), 0);
        assert_eq!(q.seat_priority(3), 1);
        assert_eq!(q.seat_priority(0), 2);
        assert_eq!(q.seat_priority(1), 3);

        let first = q.next_pending().expect("first pending");
        assert_eq!(first.entry_id, b089_id);
        assert_eq!(first.owner_seat, 3);

        // Seat 3 declines B089 (no forced stable build).
        let res1 = q.resolve_next(3, b089_id, false).expect("decline B089");
        assert_eq!(res1.accepted, Some(false));
        assert!(!q.is_boundary_clear(RoundBoundaryPoint::RoundStart));

        // Seat 1 accepts E102.
        let res2 = q.resolve_next(1, e102_id, true).expect("accept E102");
        assert_eq!(res2.accepted, Some(true));
        assert!(q.is_boundary_clear(RoundBoundaryPoint::RoundStart));
        assert!(!q.is_boundary_clear(RoundBoundaryPoint::WorkPhaseStart));

        // Seat 0 accepts B070 at WorkPhaseStart.
        let res3 = q.resolve_next(0, b070_id, true).expect("accept B070");
        assert_eq!(res3.boundary, RoundBoundaryPoint::WorkPhaseStart);
        assert!(q.all_resolved());

        assert_eq!(q.accepted_entries(RoundBoundaryPoint::RoundStart).len(), 1);
        assert_eq!(
            q.accepted_entries(RoundBoundaryPoint::WorkPhaseStart).len(),
            1
        );
    }

    #[test]
    fn fails_closed_on_wrong_owner_and_declining_mandatory_trigger() {
        let mut q = RoundBoundaryQueue::new(3, 4, 0).expect("valid queue");
        let id = q.enqueue(
            RoundBoundaryPoint::PreparationEnd,
            2,
            "MANDATORY_TEST",
            false,
            BoundaryEffectKind::MandatoryTrigger {
                effect_tag: "auto_replenish_hook".to_string(),
            },
        );

        let wrong_seat = q.resolve_next(1, id, true).unwrap_err();
        assert_eq!(
            wrong_seat,
            BoundaryChannelError::WrongOwnerSeat {
                expected: 2,
                got: 1
            }
        );

        let declined = q.resolve_next(2, id, false).unwrap_err();
        assert_eq!(
            declined,
            BoundaryChannelError::CannotDeclineMandatory {
                entry_id: id,
                card_id: "MANDATORY_TEST".to_string(),
            }
        );

        let ok = q.resolve_next(2, id, true).expect("accept mandatory");
        assert!(ok.resolved);
        assert_eq!(ok.accepted, Some(true));
    }
}
