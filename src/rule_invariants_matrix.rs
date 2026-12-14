//! M8-1 (#108): Official Agricola Revised Edition 2016 rule invariants, scoring table,
//! and mode-by-mode verification matrix.
//!
//! Provides pure, deterministic verification primitives:
//! - Mode support matrix across `2/3/4 players x extra_tiles ON/OFF x cards OFF/ON`.
//! - State-level invariant auditor rejecting farm tile overlaps, duplicate single-slot
//!   action-space occupancy, illegal worker/fence/stable counts, and round-range violations.
//! - Official Revised Edition 2016 harvest schedule and category VP scoring tables.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Official Agricola Revised Edition 2016 harvest rounds.
pub const REVISED_2016_HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Support classification for a specific game mode combination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeSupportStatus {
    Supported,
    Unsupported { reason: String },
}

/// One cell of the M8-1 mode verification matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeMatrixEntry {
    pub player_count: usize,
    pub extra_tiles: bool,
    pub verified_cards: bool,
    pub status: ModeSupportStatus,
}

/// Builds the explicit 12-mode M8-1 matrix (`2/3/4 players x extra_tiles x cards`).
pub fn build_m8_mode_matrix(four_player_verified_cards_ready: bool) -> Vec<ModeMatrixEntry> {
    let mut entries = Vec::with_capacity(12);
    for player_count in 2..=4 {
        for extra_tiles in [false, true] {
            for verified_cards in [false, true] {
                let status =
                    if verified_cards && player_count == 4 && !four_player_verified_cards_ready {
                        ModeSupportStatus::Unsupported {
                            reason: "4-player verified card pool pending M10/M11 completion"
                                .to_string(),
                        }
                    } else {
                        ModeSupportStatus::Supported
                    };
                entries.push(ModeMatrixEntry {
                    player_count,
                    extra_tiles,
                    verified_cards,
                    status,
                });
            }
        }
    }
    entries
}

/// Returns whether `round` (1..=14) is an official Revised Edition 2016 harvest round.
pub fn is_revised_2016_harvest_round(round: u8) -> bool {
    REVISED_2016_HARVEST_ROUNDS.contains(&round)
}

/// Snapshot of a player's farm and worker state for invariant auditing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayerInvariantSnapshot {
    pub seat: usize,
    pub rooms: BTreeSet<u8>,
    pub fields: BTreeSet<u8>,
    pub pastures: BTreeSet<u8>,
    pub stables: BTreeSet<u8>,
    pub fences_built: u32,
    pub workers_total: u32,
    pub workers_placed: u32,
    pub signed_resource_balances: BTreeMap<String, i32>,
}

/// Snapshot of board-level state for invariant auditing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardInvariantSnapshot {
    pub round: u8,
    pub players: Vec<PlayerInvariantSnapshot>,
    /// Standard single-occupant action spaces and the seats currently occupying them.
    pub single_slot_space_occupants: BTreeMap<u16, Vec<usize>>,
}

/// Structured invariant violation reported by `audit_board_invariants`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleInvariantViolation {
    InvalidRound(u8),
    NegativeResource {
        seat: usize,
        resource: String,
        balance: i32,
    },
    OutOfBoundsTile {
        seat: usize,
        tile: u8,
    },
    OverlappingFarmTile {
        seat: usize,
        tile: u8,
    },
    StableOnRoomOrField {
        seat: usize,
        tile: u8,
    },
    ExcessiveStables {
        seat: usize,
        count: usize,
    },
    ExcessiveFences {
        seat: usize,
        count: u32,
    },
    InvalidWorkerCount {
        seat: usize,
        total: u32,
        placed: u32,
    },
    DuplicateSingleSlotOccupancy {
        space_id: u16,
        occupants: Vec<usize>,
    },
}

/// Audits all core Revised Edition 2016 state invariants, returning every violation found.
pub fn audit_board_invariants(snapshot: &BoardInvariantSnapshot) -> Vec<RuleInvariantViolation> {
    let mut violations = Vec::new();
    if !(1..=14).contains(&snapshot.round) {
        violations.push(RuleInvariantViolation::InvalidRound(snapshot.round));
    }

    for (&space_id, occupants) in &snapshot.single_slot_space_occupants {
        if occupants.len() > 1 {
            violations.push(RuleInvariantViolation::DuplicateSingleSlotOccupancy {
                space_id,
                occupants: occupants.clone(),
            });
        }
    }

    for p in &snapshot.players {
        for (res, &bal) in &p.signed_resource_balances {
            if bal < 0 {
                violations.push(RuleInvariantViolation::NegativeResource {
                    seat: p.seat,
                    resource: res.clone(),
                    balance: bal,
                });
            }
        }
        if !(2..=5).contains(&p.workers_total) || p.workers_placed > p.workers_total {
            violations.push(RuleInvariantViolation::InvalidWorkerCount {
                seat: p.seat,
                total: p.workers_total,
                placed: p.workers_placed,
            });
        }
        if p.stables.len() > 4 {
            violations.push(RuleInvariantViolation::ExcessiveStables {
                seat: p.seat,
                count: p.stables.len(),
            });
        }
        if p.fences_built > 15 {
            violations.push(RuleInvariantViolation::ExcessiveFences {
                seat: p.seat,
                count: p.fences_built,
            });
        }

        let mut primary_tiles = BTreeSet::new();
        for &t in p
            .rooms
            .iter()
            .chain(p.fields.iter())
            .chain(p.pastures.iter())
        {
            if t >= 15 {
                violations.push(RuleInvariantViolation::OutOfBoundsTile {
                    seat: p.seat,
                    tile: t,
                });
                continue;
            }
            if !primary_tiles.insert(t) {
                violations.push(RuleInvariantViolation::OverlappingFarmTile {
                    seat: p.seat,
                    tile: t,
                });
            }
        }
        for &s in &p.stables {
            if s >= 15 {
                violations.push(RuleInvariantViolation::OutOfBoundsTile {
                    seat: p.seat,
                    tile: s,
                });
            } else if p.rooms.contains(&s) || p.fields.contains(&s) {
                violations.push(RuleInvariantViolation::StableOnRoomOrField {
                    seat: p.seat,
                    tile: s,
                });
            }
        }
    }

    violations
}

/// Official Agricola Revised Edition 2016 scoring category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoringCategory {
    Fields,
    Pastures,
    Grain,
    Vegetables,
    Sheep,
    Boar,
    Cattle,
}

/// Returns the official Revised Edition 2016 VP (`-1..=4`) for a standard scoring category.
pub fn revised_2016_category_vp(category: ScoringCategory, count: u32) -> i32 {
    match category {
        ScoringCategory::Fields => match count {
            0..=1 => -1,
            2 => 1,
            3 => 2,
            4 => 3,
            _ => 4,
        },
        ScoringCategory::Pastures => match count {
            0 => -1,
            1 => 1,
            2 => 2,
            3 => 3,
            _ => 4,
        },
        ScoringCategory::Grain => match count {
            0 => -1,
            1..=3 => 1,
            4..=5 => 2,
            6..=7 => 3,
            _ => 4,
        },
        ScoringCategory::Vegetables => match count {
            0 => -1,
            1 => 1,
            2 => 2,
            3 => 3,
            _ => 4,
        },
        ScoringCategory::Sheep => match count {
            0 => -1,
            1..=3 => 1,
            4..=5 => 2,
            6..=7 => 3,
            _ => 4,
        },
        ScoringCategory::Boar => match count {
            0 => -1,
            1..=2 => 1,
            3..=4 => 2,
            5..=6 => 3,
            _ => 4,
        },
        ScoringCategory::Cattle => match count {
            0 => -1,
            1 => 1,
            2..=3 => 2,
            4..=5 => 3,
            _ => 4,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_matrix_explicitly_marks_supported_and_unsupported_modes() {
        let matrix = build_m8_mode_matrix(false);
        assert_eq!(matrix.len(), 12);
        let unsupported = matrix
            .iter()
            .filter(|m| matches!(m.status, ModeSupportStatus::Unsupported { .. }))
            .count();
        assert_eq!(unsupported, 2);
    }

    #[test]
    fn invariant_auditor_catches_overlaps_negative_resources_and_double_occupancy() {
        let mut p0 = PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 2,
            workers_placed: 2,
            fences_built: 4,
            ..Default::default()
        };
        p0.rooms.insert(0);
        p0.rooms.insert(5);
        p0.fields.insert(5); // Overlap with room 5!
        p0.stables.insert(0); // Stable on room 0!
        p0.signed_resource_balances.insert("Wood".to_string(), -1);

        let mut spaces = BTreeMap::new();
        spaces.insert(1, vec![0, 1]); // Double occupancy!

        let board = BoardInvariantSnapshot {
            round: 4,
            players: vec![p0],
            single_slot_space_occupants: spaces,
        };
        let violations = audit_board_invariants(&board);
        assert!(
            violations.contains(&RuleInvariantViolation::NegativeResource {
                seat: 0,
                resource: "Wood".to_string(),
                balance: -1,
            })
        );
        assert!(
            violations.contains(&RuleInvariantViolation::OverlappingFarmTile { seat: 0, tile: 5 })
        );
        assert!(
            violations.contains(&RuleInvariantViolation::StableOnRoomOrField { seat: 0, tile: 0 })
        );
        assert!(
            violations.contains(&RuleInvariantViolation::DuplicateSingleSlotOccupancy {
                space_id: 1,
                occupants: vec![0, 1],
            })
        );
    }

    #[test]
    fn official_revised_2016_harvest_schedule_and_scoring_boundaries() {
        assert!(is_revised_2016_harvest_round(4));
        assert!(is_revised_2016_harvest_round(14));
        assert!(!is_revised_2016_harvest_round(5));

        assert_eq!(revised_2016_category_vp(ScoringCategory::Fields, 1), -1);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Fields, 5), 4);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Grain, 3), 1);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Grain, 4), 2);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Boar, 6), 3);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Boar, 7), 4);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Cattle, 5), 3);
        assert_eq!(revised_2016_category_vp(ScoringCategory::Cattle, 6), 4);
    }
}
