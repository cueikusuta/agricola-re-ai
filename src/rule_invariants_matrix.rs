//! M8-1 (#108): Official Agricola Revised Edition 2016 rule invariants, scoring table,
//! and mode-by-mode verification matrix.
//!
//! Provides pure, deterministic verification primitives:
//! - Mode support matrix across `2/3/4 players x extra_tiles ON/OFF x cards OFF/ON`.
//! - State-level invariant auditor rejecting farm tile overlaps, duplicate single-slot
//!   action-space occupancy, illegal worker/fence/stable counts, and round-range violations.
//! - Official Revised Edition 2016 harvest schedule and category VP scoring tables.
//!
//! Primary sources (Lookout Games, Agricola: Revised Edition, 2016 edition): the rulebook's
//! 14 rounds / 6 stages with harvests at rounds 4, 7, 9, 11, 13, 14, family size 2..=5, and
//! personal component limits of 15 fences and 4 stables; and the appendix scoring category
//! table (-1..=4 VP per category count):
//! https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
//! https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
//! The same citations are recorded in docs/rule-decisions.md. The category VP table here
//! mirrors `crate::score` (see docs/rule-decisions.md, "2026-11-04 公式付録に基づく確認済み修正").

use crate::cards::verified_basic_card_set;
use crate::model::{Game, Player, Space, Supply, Tile};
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
///
/// Card support is grounded in the actual card pool, not in a hard-coded flag:
/// `verified_basic_card_set` is the source of truth for the built-in A/B verified
/// pool and it only succeeds for two players, so verified-card cells exist only
/// for 2p (both extra-tiles settings). 3p/4p verified-card cells are `Unsupported`
/// with the pool's reason until the 3p/4p pools are added to
/// `verified_basic_card_set` (M10/M11); because this matrix re-checks the pool for
/// every cell, those cells flip to `Supported` automatically once the pool grows.
///
/// `four_player_verified_cards_ready` announces intent to ship a 4p pool. It cannot
/// make a cell `Supported` while `verified_basic_card_set(4)` still fails, so both
/// flag values yield the same matrix today; the flag is kept for API stability so
/// future pool readiness can be toggled in one place.
pub fn build_m8_mode_matrix(four_player_verified_cards_ready: bool) -> Vec<ModeMatrixEntry> {
    let _ = four_player_verified_cards_ready; // reserved: the pool, not the flag, decides
    let mut entries = Vec::with_capacity(12);
    for player_count in 2..=4 {
        for extra_tiles in [false, true] {
            for verified_cards in [false, true] {
                let status = if verified_cards {
                    match verified_basic_card_set(player_count) {
                        Ok(_) => ModeSupportStatus::Supported,
                        Err(reason) => ModeSupportStatus::Unsupported { reason },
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

/// Creates a [`BoardInvariantSnapshot`] from a live [`Game`] so the pure invariant
/// auditor can be applied to real engine states instead of only hand-written
/// snapshots (M8-1 finding: connect the auditor to actual games).
pub fn board_snapshot_from_game(game: &Game) -> BoardInvariantSnapshot {
    let public = &game.public;
    let mut occupants: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for (seat, used) in public.used_by_player.iter().enumerate() {
        for space in used {
            occupants.entry(space_key(space)).or_default().push(seat);
        }
    }
    for seats in occupants.values_mut() {
        seats.sort_unstable();
        seats.dedup();
    }
    BoardInvariantSnapshot {
        round: public.round,
        players: public
            .players
            .iter()
            .enumerate()
            .map(|(seat, player)| player_snapshot_from_game(seat, player, &public.workers_placed))
            .collect(),
        single_slot_space_occupants: occupants,
    }
}

fn player_snapshot_from_game(
    seat: usize,
    player: &Player,
    workers_placed: &[u8],
) -> PlayerInvariantSnapshot {
    let mut rooms = BTreeSet::new();
    let mut fields = BTreeSet::new();
    let mut pastures = BTreeSet::new();
    let mut stables = BTreeSet::new();
    for (cell, cell_data) in player.farm.iter().enumerate() {
        match cell_data.tile {
            Tile::Room => {
                rooms.insert(cell as u8);
            }
            Tile::Field { .. } => {
                fields.insert(cell as u8);
            }
            Tile::Pasture { .. } => {
                pastures.insert(cell as u8);
            }
            Tile::Empty => {}
        }
        if cell_data.stable {
            stables.insert(cell as u8);
        }
    }
    PlayerInvariantSnapshot {
        seat,
        rooms,
        fields,
        pastures,
        stables,
        fences_built: player.fences.len() as u32,
        workers_total: player.family as u32,
        workers_placed: workers_placed.get(seat).copied().unwrap_or_default() as u32,
        signed_resource_balances: resource_balances(&player.supply),
    }
}

fn resource_balances(supply: &Supply) -> BTreeMap<String, i32> {
    BTreeMap::from([
        ("wood".to_string(), supply.wood as i32),
        ("clay".to_string(), supply.clay as i32),
        ("reed".to_string(), supply.reed as i32),
        ("stone".to_string(), supply.stone as i32),
        ("food".to_string(), supply.food as i32),
        ("grain".to_string(), supply.grain as i32),
        ("vegetable".to_string(), supply.vegetable as i32),
    ])
}

/// Stable numeric key for an action space, used in `single_slot_space_occupants`.
/// Values are arbitrary but fixed; they only identify spaces within one snapshot.
fn space_key(space: &Space) -> u16 {
    match space {
        Space::Forest => 0,
        Space::ClayPit => 1,
        Space::ReedBank => 2,
        Space::Fishing => 3,
        Space::DayLaborer => 4,
        Space::GrainSeeds => 5,
        Space::Farmland => 6,
        Space::FarmExpansion => 7,
        Space::MeetingPlace => 8,
        Space::Lessons => 9,
        Space::ExtraLessons => 10,
        Space::MajorImprovement => 11,
        Space::Fencing => 12,
        Space::GrainUtilization => 13,
        Space::SheepMarket => 14,
        Space::FamilyGrowthWithRoom => 15,
        Space::HouseRedevelopment => 16,
        Space::WesternQuarry => 17,
        Space::VegetableSeeds => 18,
        Space::PigMarket => 19,
        Space::CattleMarket => 20,
        Space::EasternQuarry => 21,
        Space::FamilyGrowthNoRoom => 22,
        Space::Cultivation => 23,
        Space::FarmRedevelopment => 24,
        Space::Copse => 25,
        Space::ResourceMarket => 26,
        Space::AnimalMarket => 27,
        Space::ModestFamilyGrowth => 28,
        Space::Grove => 29,
        Space::Hollow => 30,
        Space::TravelingPlayers => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{DetailPolicy, SimpleDetails};
    use crate::rule_invariants::{check_state_invariants, official_mode_matrix, ModeKey};
    use crate::score::score;

    #[test]
    fn mode_matrix_explicitly_marks_supported_and_unsupported_modes() {
        for four_player_ready in [false, true] {
            let matrix = build_m8_mode_matrix(four_player_ready);
            assert_eq!(matrix.len(), 12, "flag {four_player_ready}");
            let unsupported = matrix
                .iter()
                .filter(|m| matches!(m.status, ModeSupportStatus::Unsupported { .. }))
                .count();
            assert_eq!(
                unsupported, 4,
                "flag {four_player_ready}: expected 3p and 4p verified-card cells unsupported"
            );
        }
        // The 4p-readiness flag cannot flip a cell while the 4p pool is absent:
        // both flag values must yield an identical matrix.
        assert_eq!(build_m8_mode_matrix(false), build_m8_mode_matrix(true));
    }

    #[test]
    fn mode_matrix_every_cell_matches_actual_pool_and_official_matrix() {
        for four_player_ready in [false, true] {
            let matrix = build_m8_mode_matrix(four_player_ready);
            let mut supported = 0usize;
            let mut unsupported = 0usize;
            for entry in &matrix {
                let mode = ModeKey {
                    players: entry.player_count,
                    additional_action_space_enabled: entry.extra_tiles,
                    with_verified_cards: entry.verified_cards,
                };
                match &entry.status {
                    ModeSupportStatus::Supported => {
                        let game = mode
                            .build_game(11)
                            .expect("supported mode must build via ModeKey::build_game");
                        assert!(
                            check_state_invariants(&game).is_empty(),
                            "supported mode must be engine-clean: {}",
                            mode.label()
                        );
                        assert!(
                            official_mode_matrix().contains(&mode),
                            "supported mode must be listed in official_mode_matrix: {}",
                            mode.label()
                        );
                        supported += 1;
                    }
                    ModeSupportStatus::Unsupported { reason } => {
                        assert!(
                            !reason.is_empty(),
                            "unsupported cell must carry a reason: {entry:?}"
                        );
                        assert!(
                            mode.build_game(11).is_err(),
                            "unsupported mode must not build: {}",
                            mode.label()
                        );
                        assert!(
                            !official_mode_matrix().contains(&mode),
                            "unsupported mode must be absent from official_mode_matrix: {}",
                            mode.label()
                        );
                        unsupported += 1;
                    }
                }
            }
            assert_eq!(supported, 8, "flag {four_player_ready}");
            assert_eq!(unsupported, 4, "flag {four_player_ready}");
        }
    }

    #[test]
    fn mode_matrix_reports_two_player_pool_gap_for_3p_and_4p_verified_cards() {
        let matrix = build_m8_mode_matrix(false);
        let mut gap_cells = 0usize;
        for entry in &matrix {
            if !entry.verified_cards || entry.player_count == 2 {
                continue;
            }
            let ModeSupportStatus::Unsupported { reason } = &entry.status else {
                panic!(
                    "{}p verified cards must be unsupported, got {:?}",
                    entry.player_count, entry.status
                );
            };
            assert!(
                reason.contains("two players only"),
                "reason must name the two-player pool gap: {reason}"
            );
            gap_cells += 1;
        }
        assert_eq!(
            gap_cells, 4,
            "3p x 2 extra settings + 4p x 2 extra settings"
        );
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
        p0.signed_resource_balances.insert("wood".to_string(), -1);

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
                resource: "wood".to_string(),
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
    fn auditor_boundary_catches_round_worker_stable_fence_limits() {
        let empty_board = || BoardInvariantSnapshot {
            round: 1,
            players: vec![],
            single_slot_space_occupants: BTreeMap::new(),
        };
        for round in [0u8, 15] {
            let mut board = empty_board();
            board.round = round;
            assert!(
                audit_board_invariants(&board)
                    .iter()
                    .any(|v| matches!(v, RuleInvariantViolation::InvalidRound(r) if *r == round)),
                "round {round} must be out of 1..=14"
            );
        }
        let workers = PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 1,
            workers_placed: 0,
            ..Default::default()
        };
        let mut board = empty_board();
        board.players.push(workers);
        assert!(
            audit_board_invariants(&board)
                .iter()
                .any(|v| matches!(v, RuleInvariantViolation::InvalidWorkerCount { .. })),
            "workers_total=1 must be out of 2..=5"
        );
        let workers = PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 2,
            workers_placed: 3,
            ..Default::default()
        };
        let mut board = empty_board();
        board.players.push(workers);
        assert!(
            audit_board_invariants(&board)
                .iter()
                .any(|v| matches!(v, RuleInvariantViolation::InvalidWorkerCount { .. })),
            "workers_placed > workers_total must be rejected"
        );
        let stables = PlayerInvariantSnapshot {
            stables: (0..5).collect(),
            ..Default::default()
        };
        let mut board = empty_board();
        board.players.push(stables);
        assert!(
            audit_board_invariants(&board)
                .iter()
                .any(|v| matches!(v, RuleInvariantViolation::ExcessiveStables { .. })),
            "5 stables must exceed the limit of 4"
        );
        let fences = PlayerInvariantSnapshot {
            fences_built: 16,
            ..Default::default()
        };
        let mut board = empty_board();
        board.players.push(fences);
        assert!(
            audit_board_invariants(&board)
                .iter()
                .any(|v| matches!(v, RuleInvariantViolation::ExcessiveFences { .. })),
            "16 fences must exceed the limit of 15"
        );
        let mut negative = PlayerInvariantSnapshot::default();
        negative
            .signed_resource_balances
            .insert("food".to_string(), -3);
        let mut board = empty_board();
        board.players.push(negative);
        assert!(
            audit_board_invariants(&board)
                .iter()
                .any(|v| matches!(v, RuleInvariantViolation::NegativeResource { resource, .. } if resource == "food")),
            "negative food balance must be reported"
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

    // --- Real-game connection: the auditor must apply to live engine states ---

    /// Applies legal actions (first applicable in space order) until `target`
    /// round is reached, the game finishes, or no action can be applied.
    /// Returns true iff `target` round was reached.
    fn advance_to_round(game: &mut Game, target: u8) -> bool {
        let mut guard = 0usize;
        while game.public.round < target && !game.public.finished && guard < 300 {
            guard += 1;
            let active = game.public.active_player;
            let Ok(obs) = game.observation(active) else {
                break;
            };
            let legal = game.legal_spaces();
            let mut applied = false;
            for space in legal {
                if let Some(action) = SimpleDetails.produce(&obs, space) {
                    if game.apply(action).is_ok() {
                        applied = true;
                        break;
                    }
                }
            }
            if !applied {
                break;
            }
        }
        game.public.round >= target
    }

    #[test]
    fn snapshot_audit_passes_on_live_states_for_every_supported_mode() {
        for four_player_ready in [false, true] {
            for entry in build_m8_mode_matrix(four_player_ready) {
                let ModeSupportStatus::Supported = &entry.status else {
                    continue;
                };
                let mode = ModeKey {
                    players: entry.player_count,
                    additional_action_space_enabled: entry.extra_tiles,
                    with_verified_cards: entry.verified_cards,
                };
                let mut game = mode.build_game(2026).expect("supported mode must build");
                assert!(
                    advance_to_round(&mut game, 5),
                    "supported mode {} must reach the round-4 harvest",
                    mode.label()
                );
                let snapshot = board_snapshot_from_game(&game);
                let violations = audit_board_invariants(&snapshot);
                assert!(
                    violations.is_empty(),
                    "snapshot audit must be clean for {}, got {:?}",
                    mode.label(),
                    violations
                );
                assert!(
                    check_state_invariants(&game).is_empty(),
                    "engine invariants must be clean for {}",
                    mode.label()
                );
                // Supported cells are exactly the modes the engine can build; unsupported
                // cells (3p/4p verified cards) are never run as verified.
                assert!(
                    mode.build_game(7).is_ok(),
                    "supported mode {} must keep building",
                    mode.label()
                );
            }
        }
    }

    #[test]
    fn verified_2p_card_mode_survives_harvest_and_scoring() {
        let mut game = ModeKey {
            players: 2,
            additional_action_space_enabled: true,
            with_verified_cards: true,
        }
        .build_game(77)
        .expect("verified 2p card mode builds");
        assert!(
            advance_to_round(&mut game, 5),
            "verified 2p mode must reach the round-4 harvest"
        );
        let snapshot = board_snapshot_from_game(&game);
        assert!(
            audit_board_invariants(&snapshot).is_empty(),
            "verified 2p snapshot audit must be clean after harvest"
        );
        assert!(
            check_state_invariants(&game).is_empty(),
            "verified 2p engine invariants must be clean after harvest"
        );
    }

    #[test]
    fn harvest_begging_and_score_connect_live_state_to_snapshot_and_score_table() {
        // Case 1: 2 adults with 0 food at the round-4 harvest => 4 begging cards (-12 points),
        // mirroring Lookout Rules 2016 (Harvest: Feeding Phase).
        let mut game = ModeKey {
            players: 2,
            additional_action_space_enabled: false,
            with_verified_cards: false,
        }
        .build_game(41)
        .expect("2p cardless builds");
        game.public.players[0].supply.food = 0;
        game.public.players[1].supply.food = 4;
        while game.public.round < 5 {
            let candidates = if game.public.active_player == 0 {
                [Space::Forest, Space::ClayPit]
            } else {
                [Space::ReedBank, Space::DayLaborer]
            };
            let space = candidates
                .into_iter()
                .find(|s| !game.public.used.contains(s))
                .unwrap();
            game.apply(crate::engine::Action {
                space,
                detail: crate::engine::Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 5);
        assert_eq!(
            game.public.players[0].begging, 4,
            "2 adults with 0 food need 4 begging cards"
        );
        assert_eq!(game.public.players[0].supply.food, 0);

        let snapshot = board_snapshot_from_game(&game);
        assert!(
            audit_board_invariants(&snapshot).is_empty(),
            "post-harvest live state must pass the snapshot auditor"
        );
        assert_eq!(
            snapshot.players[0].signed_resource_balances.get("food"),
            Some(&0),
            "snapshot balances must reflect post-harvest supplies"
        );
        let with_begging = score(&game.public.players[0]).total;
        let mut forgiven = game.public.players[0].clone();
        forgiven.begging = 0;
        assert_eq!(
            with_begging,
            score(&forgiven).total - 12,
            "4 begging cards must subtract 12 points"
        );
    }
}
