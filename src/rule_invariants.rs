//! Shared official-rules verification matrix and invariant foundation (Issue #108 / M8-1).
//!
//! Grounds state invariants and mode-by-mode verification in Agricola: Revised Edition (2016)
//! (Lookout Games Rules PDF & Appendix PDF). Designed to complement [`crate::verification`]
//! and [`crate::validation`] without altering `Game`, `PublicState`, `Player`, or
//! `LOG_VERSION = 5` `state_hash` serialization.

use crate::cards::{verified_basic_card_set, CardSet};
use crate::model::{
    neighbors, pasture_border, Config, Game, Player, Space, Supply, Tile, FARM_CELLS,
    HARVEST_ROUNDS,
};
use crate::policy::{play_to_end, DetailPolicy, RandomPolicy, SimpleDetails, SpacePolicy};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Primary-source rule citation for an invariant or expected-outcome check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RuleCitation {
    pub code: &'static str,
    pub source: &'static str,
    pub summary: &'static str,
}

/// Official Agricola: Revised Edition (2016) rule citations tracked by this module.
pub const OFFICIAL_CITATIONS: [RuleCitation; 7] = [
    RuleCitation {
        code: "RE2016-FARMYARD-ROOMS",
        source: "Lookout Rules 2016 (Farmyard / Room Expansion)",
        summary: "Farmyard has 15 spaces; rooms start at 2 and expand orthogonally up to all 15 spaces.",
    },
    RuleCitation {
        code: "RE2016-PASTURE-NETWORK",
        source: "Lookout Rules 2016 (Fencing & Pastures)",
        summary: "Every pasture is orthogonally connected, bounded by up to 15 fences, and new pastures must be orthogonally adjacent to existing pastures.",
    },
    RuleCitation {
        code: "RE2016-CROP-CONVERSION",
        source: "Lookout Rules 2016 (Anytime Conversions / Major Improvements)",
        summary: "Raw grain and vegetables convert to 1 food anytime; Fireplace converts vegetable to 2 food; Cooking Hearth converts vegetable to 3 food.",
    },
    RuleCitation {
        code: "RE2016-HARVEST-FEEDING",
        source: "Lookout Rules 2016 (Harvest: Feeding Phase)",
        summary: "Each adult needs 2 food and each newborn needs 1 food; each missing food incurs 1 begging card (-3 points).",
    },
    RuleCitation {
        code: "RE2016-LIVESTOCK-CAPACITY",
        source: "Lookout Rules 2016 (Livestock & Breeding)",
        summary: "Each pasture holds one species up to 2 * spaces * 2^stables; unfenced stable holds 1; house holds 1 pet; 2+ of a species breed +1 if capacity exists.",
    },
    RuleCitation {
        code: "RE2016-PLAYER-SPACES",
        source: "Lookout Rules 2016 (Game Board & Additional Action Spaces)",
        summary: "Action-space visibility and Hollow accumulation scale by player count (2p/3p/4p) and additional-tile toggle.",
    },
    RuleCitation {
        code: "RE2016-ROUNDS-STAGES",
        source: "Lookout Rules 2016 (6 Stages / 14 Rounds)",
        summary: "14 rounds across 6 stages with harvests at rounds 4, 7, 9, 11, 13, 14 and deterministic state-hash progression.",
    },
];

/// Canonical mode entry in the M8-1 verification matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ModeKey {
    pub players: usize,
    pub additional_action_space_enabled: bool,
    pub with_verified_cards: bool,
}

impl ModeKey {
    /// Stable human- and machine-readable mode identifier.
    pub fn label(self) -> String {
        let extra = if self.additional_action_space_enabled {
            "extra_on"
        } else {
            "extra_off"
        };
        let cards = if self.with_verified_cards {
            "verified_cards"
        } else {
            "cardless"
        };
        format!("{}p_{}_{}", self.players, extra, cards)
    }

    /// Build a `Config` for this mode with the given RNG seed.
    pub fn config(self, seed: u64) -> Config {
        Config {
            seed,
            additional_action_space_enabled: self.additional_action_space_enabled,
            players: self.players,
        }
    }

    /// Instantiate a fresh [`Game`] for this mode and seed.
    pub fn build_game(self, seed: u64) -> Result<Game, String> {
        let config = self.config(seed);
        let card_set = if self.with_verified_cards {
            verified_basic_card_set(self.players)?
        } else {
            CardSet::default()
        };
        Game::with_cards(config, card_set)
    }
}

/// Official M8-1 mode verification matrix:
/// - 2p / 3p / 4p × additional-tile OFF / ON × cardless (6 modes)
/// - 2p × additional-tile OFF / ON × `verified_basic_card_set(2)` (2 modes)
pub fn official_mode_matrix() -> Vec<ModeKey> {
    let mut modes = Vec::with_capacity(8);
    for players in 2..=4 {
        for additional_action_space_enabled in [false, true] {
            modes.push(ModeKey {
                players,
                additional_action_space_enabled,
                with_verified_cards: false,
            });
        }
    }
    for additional_action_space_enabled in [false, true] {
        modes.push(ModeKey {
            players: 2,
            additional_action_space_enabled,
            with_verified_cards: true,
        });
    }
    modes
}

/// Official Revised Edition (2016) stage number (1..=6) for a round (1..=14).
pub fn stage_for_round(round: u8) -> Option<u8> {
    match round {
        1..=4 => Some(1),
        5..=7 => Some(2),
        8..=9 => Some(3),
        10..=11 => Some(4),
        12..=13 => Some(5),
        14 => Some(6),
        _ => None,
    }
}

/// Returns true iff `round` ends with an official harvest phase.
pub fn is_harvest_round(round: u8) -> bool {
    HARVEST_ROUNDS.contains(&round)
}

/// A single invariant violation detected against official Revised Edition (2016) rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvariantViolation {
    pub code: &'static str,
    pub rule_ref: &'static str,
    pub message: String,
}

impl InvariantViolation {
    fn new(code: &'static str, rule_ref: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            rule_ref,
            message: message.into(),
        }
    }
}

/// Summary of a full-game mode rollout verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvariantReport {
    pub mode: ModeKey,
    pub seed: u64,
    pub rounds_checked: u8,
    pub actions_checked: usize,
    pub final_state_hash: String,
    pub violations: Vec<InvariantViolation>,
}

impl InvariantReport {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

fn is_orthogonally_connected(cells: &BTreeSet<usize>) -> bool {
    let start = match cells.iter().next() {
        Some(&s) => s,
        None => return true,
    };
    let mut visited = BTreeSet::new();
    let mut stack = vec![start];
    while let Some(cell) = stack.pop() {
        if visited.insert(cell) {
            for next in neighbors(cell) {
                if cells.contains(&next) && !visited.contains(&next) {
                    stack.push(next);
                }
            }
        }
    }
    visited.len() == cells.len()
}

fn check_player_invariants(
    player_index: usize,
    player: &Player,
    work_quota: u8,
    workers_placed: u8,
    granted_persons: u8,
    a092: &crate::card_special_ops::CardSpecialOpsState,
    out: &mut Vec<InvariantViolation>,
) {
    if player.farm.len() != FARM_CELLS {
        out.push(InvariantViolation::new(
            "FARM_SIZE",
            "RE2016-FARMYARD-ROOMS",
            format!(
                "player {} farm has {} cells, expected {}",
                player_index,
                player.farm.len(),
                FARM_CELLS
            ),
        ));
    }

    let rooms = player.rooms();
    if !(2..=FARM_CELLS).contains(&rooms) {
        out.push(InvariantViolation::new(
            "ROOM_COUNT_BOUNDS",
            "RE2016-FARMYARD-ROOMS",
            format!(
                "player {} has {} rooms, expected 2..={}",
                player_index, rooms, FARM_CELLS
            ),
        ));
    }

    let room_cells: BTreeSet<usize> = player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| matches!(cell.tile, Tile::Room).then_some(idx))
        .collect();
    if !is_orthogonally_connected(&room_cells) {
        out.push(InvariantViolation::new(
            "ROOMS_DISCONNECTED",
            "RE2016-FARMYARD-ROOMS",
            format!(
                "player {} rooms are not orthogonally connected",
                player_index
            ),
        ));
    }

    if !crate::farm_geometry::field_connectivity_is_legal(player) {
        out.push(InvariantViolation::new(
            "FIELDS_DISCONNECTED",
            "RE2016-FARMYARD-ROOMS",
            format!(
                "player {} fields are not orthogonally connected",
                player_index
            ),
        ));
    }

    if !(2..=5).contains(&player.family) || player.newborns > player.family {
        out.push(InvariantViolation::new(
            "FAMILY_BOUNDS",
            "RE2016-HARVEST-FEEDING",
            format!(
                "player {} has invalid family={} newborns={}",
                player_index, player.family, player.newborns
            ),
        ));
    }

    // E093 may add one round-only person on top of the family; A092 adopted
    // placements are counted separately from ordinary placements.
    let a092_granted = a092.a092_granted_workers;
    let a092_adopted = a092.a092_adopted_placements;
    let a092_next = a092.a092_next_worker_adopted;
    let ordinary_placed = workers_placed.saturating_sub(a092_adopted);
    if work_quota > player.family.saturating_add(granted_persons)
        || ordinary_placed > work_quota
        || a092_next > 1
        || a092_adopted > a092_granted
        || workers_placed < a092_adopted
        || (a092_next != 0 && (a092_adopted >= a092_granted || ordinary_placed < work_quota))
    {
        out.push(InvariantViolation::new(
            "WORKER_QUOTA_BOUNDS",
            "RE2016-HARVEST-FEEDING",
            format!(
                "player {} has invalid workers_placed={} work_quota={} family={} a092_granted={} a092_adopted={}",
                player_index, workers_placed, work_quota, player.family, a092_granted, a092_adopted
            ),
        ));
    }

    if player.fence_budget_used() > 15 {
        out.push(InvariantViolation::new(
            "FENCE_LIMIT",
            "RE2016-PASTURE-NETWORK",
            format!(
                "player {} used {} fences, exceeding limit 15",
                player_index,
                player.fence_budget_used()
            ),
        ));
    }

    if player.occupied_stables() > 4 {
        out.push(InvariantViolation::new(
            "STABLE_LIMIT",
            "RE2016-LIVESTOCK-CAPACITY",
            format!(
                "player {} built {} stables, exceeding limit 4",
                player_index,
                player.occupied_stables()
            ),
        ));
    }

    let mut all_pasture_cells = BTreeSet::new();
    let mut required_fences = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    for pasture in &player.pastures {
        if !seen_ids.insert(pasture.id) {
            out.push(InvariantViolation::new(
                "PASTURE_DUPLICATE_ID",
                "RE2016-PASTURE-NETWORK",
                format!(
                    "player {} has duplicate pasture id {}",
                    player_index, pasture.id
                ),
            ));
        }

        let region: BTreeSet<usize> = pasture.cells.iter().copied().collect();
        if region.is_empty() || region.iter().any(|&c| c >= FARM_CELLS) {
            out.push(InvariantViolation::new(
                "PASTURE_CELL_BOUNDS",
                "RE2016-PASTURE-NETWORK",
                format!(
                    "player {} pasture {} has out-of-bounds cells",
                    player_index, pasture.id
                ),
            ));
            continue;
        }

        if !is_orthogonally_connected(&region) {
            out.push(InvariantViolation::new(
                "PASTURE_DISCONNECTED",
                "RE2016-PASTURE-NETWORK",
                format!(
                    "player {} pasture {} is not orthogonally connected",
                    player_index, pasture.id
                ),
            ));
        }

        for &cell in &region {
            if !all_pasture_cells.insert(cell) {
                out.push(InvariantViolation::new(
                    "PASTURE_OVERLAP",
                    "RE2016-PASTURE-NETWORK",
                    format!(
                        "player {} cell {} belongs to multiple pastures",
                        player_index, cell
                    ),
                ));
            }
            if player.farm[cell].tile != (Tile::Pasture { id: pasture.id }) {
                out.push(InvariantViolation::new(
                    "PASTURE_TILE_MISMATCH",
                    "RE2016-PASTURE-NETWORK",
                    format!(
                        "player {} cell {} tile does not match pasture {}",
                        player_index, cell, pasture.id
                    ),
                ));
            }
        }

        required_fences.extend(pasture_border(&pasture.cells));

        if (pasture.quantity == 0) != pasture.animal.is_none() {
            out.push(InvariantViolation::new(
                "PASTURE_SPECIES_QUANTITY_MISMATCH",
                "RE2016-LIVESTOCK-CAPACITY",
                format!(
                    "player {} pasture {} has animal={:?} quantity={}",
                    player_index, pasture.id, pasture.animal, pasture.quantity
                ),
            ));
        }

        let cap = player.pasture_capacity(pasture);
        if pasture.quantity > cap {
            out.push(InvariantViolation::new(
                "PASTURE_OVER_CAPACITY",
                "RE2016-LIVESTOCK-CAPACITY",
                format!(
                    "player {} pasture {} holds {} animals, exceeding capacity {}",
                    player_index, pasture.id, pasture.quantity, cap
                ),
            ));
        }
    }

    if player.pastures.len() > 1 && !is_orthogonally_connected(&all_pasture_cells) {
        out.push(InvariantViolation::new(
            "PASTURE_NETWORK_DISCONNECTED",
            "RE2016-PASTURE-NETWORK",
            format!(
                "player {} has {} pastures that do not form one orthogonally connected network",
                player_index,
                player.pastures.len()
            ),
        ));
    }

    if player.fences != required_fences {
        out.push(InvariantViolation::new(
            "FENCE_BORDER_MISMATCH",
            "RE2016-PASTURE-NETWORK",
            format!(
                "player {} fences do not match exact pasture borders",
                player_index
            ),
        ));
    }

    let stable_cap = player.unfenced_stable_capacity();
    for (idx, cell) in player.farm.iter().enumerate() {
        let is_fenced = matches!(cell.tile, Tile::Pasture { .. });
        if is_fenced && (cell.stable_animal.is_some() || cell.stable_extra > 0) {
            out.push(InvariantViolation::new(
                "FENCED_STABLE_DIRECT_ANIMAL",
                "RE2016-LIVESTOCK-CAPACITY",
                format!(
                    "player {} fenced cell {} carries direct stable_animal instead of pasture count",
                    player_index, idx
                ),
            ));
        }
        if !cell.stable && (cell.stable_animal.is_some() || cell.stable_extra > 0) {
            out.push(InvariantViolation::new(
                "ANIMAL_WITHOUT_STABLE",
                "RE2016-LIVESTOCK-CAPACITY",
                format!(
                    "player {} cell {} holds stable animal without a stable",
                    player_index, idx
                ),
            ));
        }
        if cell.stable && !is_fenced {
            let held = u32::from(cell.stable_animal.is_some()) + cell.stable_extra;
            if held > stable_cap {
                out.push(InvariantViolation::new(
                    "UNFENCED_STABLE_OVER_CAPACITY",
                    "RE2016-LIVESTOCK-CAPACITY",
                    format!(
                        "player {} unfenced stable at cell {} holds {}, exceeding capacity {}",
                        player_index, idx, held, stable_cap
                    ),
                ));
            }
        }
    }
}

/// Check all official Revised Edition (2016) invariants on a [`Game`] snapshot.
pub fn check_state_invariants(game: &Game) -> Vec<InvariantViolation> {
    let mut violations = Vec::new();

    if let Err(err) = game.validate() {
        violations.push(InvariantViolation::new(
            "ENGINE_VALIDATE_FAILED",
            "RE2016-ROUNDS-STAGES",
            err,
        ));
    }

    let p = &game.public;
    if stage_for_round(p.round).is_none() {
        violations.push(InvariantViolation::new(
            "ROUND_OUT_OF_RANGE",
            "RE2016-ROUNDS-STAGES",
            format!("round {} is outside 1..=14", p.round),
        ));
    }

    if p.revealed.len() != usize::from(p.round)
        || p.revealed.len() + game.hidden_round_deck.len() != 14
    {
        violations.push(InvariantViolation::new(
            "ROUND_DECK_INVARIANT",
            "RE2016-ROUNDS-STAGES",
            format!(
                "round={} revealed={} hidden={}",
                p.round,
                p.revealed.len(),
                game.hidden_round_deck.len()
            ),
        ));
    }

    let players = game.config.players;
    let extra_enabled = game.config.additional_action_space_enabled;
    let available = p.available_spaces(players, extra_enabled, game.card_set.enabled());
    for space in Space::regular_for(players) {
        if !available.contains(&space) {
            violations.push(InvariantViolation::new(
                "MISSING_REGULAR_SPACE",
                "RE2016-PLAYER-SPACES",
                format!("regular space {:?} missing for {}p", space, players),
            ));
        }
    }
    for space in Space::extra_for(players) {
        let present = available.contains(&space);
        if present != extra_enabled {
            violations.push(InvariantViolation::new(
                "ADDITIONAL_SPACE_VISIBILITY",
                "RE2016-PLAYER-SPACES",
                format!(
                    "additional space {:?} visibility={} expected={} for {}p",
                    space, present, extra_enabled, players
                ),
            ));
        }
    }

    for (idx, player) in p.players.iter().enumerate() {
        let quota = p.work_quota.get(idx).copied().unwrap_or(0);
        let placed = p.workers_placed.get(idx).copied().unwrap_or(0);
        let ops = &player.special_ops;
        check_player_invariants(
            idx,
            player,
            quota,
            placed,
            p.granted_persons(idx),
            ops,
            &mut violations,
        );
    }

    violations
}

/// Support classification for one cell of the M8-1 mode verification matrix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeSupportStatus {
    Supported,
    Unsupported { reason: String },
}

/// One cell of the explicit 12-cell M8-1 mode matrix
/// (`2..=4 players` x additional tiles OFF/ON x verified cards OFF/ON).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeMatrixEntry {
    pub mode: ModeKey,
    pub status: ModeSupportStatus,
}

/// Builds the explicit 12-cell M8-1 mode matrix from the single sources of truth:
/// [`official_mode_matrix`] (supported mode list) and [`verified_basic_card_set`]
/// (actual built-in card pool). A verified-card cell is `Supported` only when the
/// pool covers its player count; 3p/4p verified-card cells are `Unsupported` with
/// the pool's reason until those pools exist, and flip to `Supported`
/// automatically once `verified_basic_card_set` gains them.
pub fn mode_support_matrix() -> Vec<ModeMatrixEntry> {
    let official = official_mode_matrix();
    let mut entries = Vec::with_capacity(12);
    for players in 2..=4 {
        for additional_action_space_enabled in [false, true] {
            for with_verified_cards in [false, true] {
                let mode = ModeKey {
                    players,
                    additional_action_space_enabled,
                    with_verified_cards,
                };
                let status = if with_verified_cards {
                    match verified_basic_card_set(players) {
                        Ok(_) if official.contains(&mode) => ModeSupportStatus::Supported,
                        Ok(_) => ModeSupportStatus::Unsupported {
                            reason: format!(
                                "mode {} is absent from official_mode_matrix",
                                mode.label()
                            ),
                        },
                        Err(reason) => ModeSupportStatus::Unsupported { reason },
                    }
                } else if official.contains(&mode) {
                    ModeSupportStatus::Supported
                } else {
                    ModeSupportStatus::Unsupported {
                        reason: format!(
                            "mode {} is absent from official_mode_matrix",
                            mode.label()
                        ),
                    }
                };
                entries.push(ModeMatrixEntry { mode, status });
            }
        }
    }
    entries
}

/// Snapshot of a player's farm and worker state for structured invariant auditing.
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

/// Snapshot of board-level state for structured invariant auditing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardInvariantSnapshot {
    pub round: u8,
    pub players: Vec<PlayerInvariantSnapshot>,
    /// Single-slot action spaces and the seats recorded on them. Spaces the
    /// engine's `space_occupants` ledger marks as legally shared (A025/A026/B151)
    /// are excluded by [`board_snapshot_from_game`].
    pub single_slot_space_occupants: BTreeMap<Space, Vec<usize>>,
}

/// Structured invariant violation reported by [`audit_board_invariants`].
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
        space: Space,
        occupants: Vec<usize>,
    },
}

/// Audits core Revised Edition 2016 state invariants, returning every violation found.
pub fn audit_board_invariants(snapshot: &BoardInvariantSnapshot) -> Vec<RuleInvariantViolation> {
    let mut violations = Vec::new();
    if !(1..=14).contains(&snapshot.round) {
        violations.push(RuleInvariantViolation::InvalidRound(snapshot.round));
    }

    for (&space, occupants) in &snapshot.single_slot_space_occupants {
        if occupants.len() > 1 {
            violations.push(RuleInvariantViolation::DuplicateSingleSlotOccupancy {
                space,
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

/// Creates a [`BoardInvariantSnapshot`] from a live [`Game`].
///
/// Occupancy is grounded in the engine's `PublicState::space_occupants` ledger:
/// A025 Bassinet, A026 Sleeping Corner and B151 Little Peasant legally let a
/// second seat enter an occupied space, and the engine records that with a
/// count of 2. Spaces with a ledger count above 1 are therefore legal shared
/// occupancy and are not audited as single-slot; two seats in a space the
/// ledger still reports as single-occupant are surfaced as
/// [`RuleInvariantViolation::DuplicateSingleSlotOccupancy`].
pub fn board_snapshot_from_game(game: &Game) -> BoardInvariantSnapshot {
    let public = &game.public;
    let mut occupants: BTreeMap<Space, Vec<usize>> = BTreeMap::new();
    for (seat, used) in public.used_by_player.iter().enumerate() {
        for space in used {
            if public.space_occupants.get(space).copied().unwrap_or(0) > 1 {
                continue;
            }
            occupants.entry(*space).or_default().push(seat);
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
    fn balance(value: u32) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }
    BTreeMap::from([
        ("wood".to_string(), balance(supply.wood)),
        ("clay".to_string(), balance(supply.clay)),
        ("reed".to_string(), balance(supply.reed)),
        ("stone".to_string(), balance(supply.stone)),
        ("food".to_string(), balance(supply.food)),
        ("grain".to_string(), balance(supply.grain)),
        ("vegetable".to_string(), balance(supply.vegetable)),
    ])
}

/// Run a full 14-round verification rollout for `(mode, seed)`, checking:
/// 1. Initial, per-action, and final official invariants via [`check_state_invariants`].
/// 2. Round progression (`1..=14`) and completion.
/// 3. State-hash determinism against an independent [`play_to_end`] run.
/// 4. Event-log replay integrity via [`Game::replay_with_cards`].
pub fn verify_mode_rollout(mode: ModeKey, seed: u64) -> Result<InvariantReport, String> {
    let mut game = mode.build_game(seed)?;
    let mut violations = check_state_invariants(&game);
    let mut actions_checked = 0usize;
    let mut max_round_seen = game.public.round;

    let policy = RandomPolicy;
    let details = SimpleDetails;

    while !game.public.finished {
        let prev_round = game.public.round;
        let active = game.public.active_player;
        let obs = game.observation(active)?;
        let legal = game.legal_spaces();
        if legal.is_empty() {
            return Err(format!(
                "no legal move in round {} for player {}",
                game.public.round, active
            ));
        }
        let decision_index = game.log.events.len() as u64;
        let mut choice_rng = ChaCha8Rng::seed_from_u64(
            game.log.action_seed ^ decision_index.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        let space = policy
            .select(&obs, &legal, &mut choice_rng)
            .ok_or_else(|| format!("policy returned no space in round {}", game.public.round))?;
        let action = details
            .produce(&obs, space)
            .ok_or_else(|| format!("detail policy returned no action for {:?}", space))?;
        game.apply(action)?;
        actions_checked += 1;

        if game.public.round < prev_round {
            violations.push(InvariantViolation::new(
                "ROUND_REGRESSION",
                "RE2016-ROUNDS-STAGES",
                format!(
                    "round regressed from {} to {} at action {}",
                    prev_round, game.public.round, actions_checked
                ),
            ));
        }
        max_round_seen = max_round_seen.max(game.public.round);

        let step_violations = check_state_invariants(&game);
        if !step_violations.is_empty() {
            violations.extend(step_violations);
            break;
        }
    }

    let final_state_hash = game.state_hash();

    if !game.public.finished || game.public.round != 14 {
        violations.push(InvariantViolation::new(
            "INCOMPLETE_GAME",
            "RE2016-ROUNDS-STAGES",
            format!(
                "finished={} round={} after {} actions",
                game.public.finished, game.public.round, actions_checked
            ),
        ));
    }

    // Independent second rollout must produce the exact same final state hash.
    let mut twin = mode.build_game(seed)?;
    play_to_end(&mut twin, &RandomPolicy, &SimpleDetails)?;
    if twin.state_hash() != final_state_hash {
        violations.push(InvariantViolation::new(
            "STATE_HASH_NONDETERMINISM",
            "RE2016-ROUNDS-STAGES",
            format!(
                "twin rollout hash {} != primary {}",
                twin.state_hash(),
                final_state_hash
            ),
        ));
    }

    // Event-log replay must reproduce the exact final state hash.
    let replay_cards = if mode.with_verified_cards {
        verified_basic_card_set(mode.players)?
    } else {
        CardSet::default()
    };
    let replayed = Game::replay_with_cards(mode.config(seed), replay_cards, &game.log.events)?;
    if replayed.state_hash() != final_state_hash {
        violations.push(InvariantViolation::new(
            "REPLAY_HASH_MISMATCH",
            "RE2016-ROUNDS-STAGES",
            format!(
                "replay hash {} != live {}",
                replayed.state_hash(),
                final_state_hash
            ),
        ));
    }

    Ok(InvariantReport {
        mode,
        seed,
        rounds_checked: max_round_seen,
        actions_checked,
        final_state_hash,
        violations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Action, Detail, FreeAction};
    use crate::model::{Animal, Good, Improvement, Pasture, RoundCard, LOG_VERSION};
    use crate::score::score;

    fn reveal_round_card(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        let pos = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == card)
            .expect("round card must exist in hidden deck");
        let displaced = game.public.revealed[0];
        game.public.revealed[0] = card;
        game.hidden_round_deck[pos] = displaced;
    }

    fn advance_setup_to_round_4(game: &mut Game) {
        while game.public.revealed.len() < 4 {
            let next_card = game.hidden_round_deck.remove(0);
            game.public.revealed.push(next_card);
        }
        game.public.round = 4;
        game.validate().expect("round-4 test setup must be valid");
    }

    fn play_four_non_food_actions_to_trigger_harvest(game: &mut Game) {
        let moves = [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
        ];
        for action in moves {
            game.apply(action).expect("round-4 worker placement");
        }
    }

    #[test]
    fn player_count_bounds_reject_1p_and_5p_and_accept_2p_to_4p() {
        for invalid in [1usize, 5usize] {
            let res = Game::with_cards(
                Config {
                    seed: 11,
                    additional_action_space_enabled: false,
                    players: invalid,
                },
                CardSet::default(),
            );
            assert!(
                res.is_err(),
                "player count {} must be rejected by multiplayer engine",
                invalid
            );
        }

        for players in 2..=4 {
            let game = Game::with_cards(
                Config {
                    seed: 11,
                    additional_action_space_enabled: false,
                    players,
                },
                CardSet::default(),
            )
            .expect("2p..=4p must succeed");
            assert!(check_state_invariants(&game).is_empty());
        }
    }

    #[test]
    fn action_space_visibility_matrix_across_2p_3p_4p_and_additional_tile() {
        for players in 2..=4 {
            for additional in [false, true] {
                let mode = ModeKey {
                    players,
                    additional_action_space_enabled: additional,
                    with_verified_cards: false,
                };
                let game = mode.build_game(101).expect("build cardless mode");
                let available = game.public.available_spaces(players, additional, false);

                assert_eq!(available.contains(&Space::Grove), players >= 3);
                assert_eq!(available.contains(&Space::Hollow), players >= 3);
                assert_eq!(available.contains(&Space::TravelingPlayers), players == 4);
                assert_eq!(
                    available.contains(&Space::Copse),
                    players == 4 || (players == 2 && additional)
                );
                assert_eq!(
                    available.contains(&Space::ResourceMarket),
                    players >= 3 || additional
                );
                assert_eq!(available.contains(&Space::AnimalMarket), additional);
                assert_eq!(available.contains(&Space::ModestFamilyGrowth), additional);
                assert!(!available.contains(&Space::Lessons));
                assert!(check_state_invariants(&game).is_empty());
            }
        }

        // Hollow accumulates 1 clay in 3p and 2 clay in 4p (Lookout Rules 2016).
        assert_eq!(Space::Hollow.accumulation_for(3), Some((Good::Clay, 1)));
        assert_eq!(Space::Hollow.accumulation_for(4), Some((Good::Clay, 2)));

        // Verified 2p card mode enables Lessons.
        let card_game = ModeKey {
            players: 2,
            additional_action_space_enabled: true,
            with_verified_cards: true,
        }
        .build_game(101)
        .expect("build verified 2p card mode");
        let card_available = card_game.public.available_spaces(2, true, true);
        assert!(card_available.contains(&Space::Lessons));
        assert!(check_state_invariants(&card_game).is_empty());
    }

    #[test]
    fn farmyard_15_space_room_cap_and_adjacency_invariant() {
        let mut game = Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        });
        let p = game.public.active_player;
        // Start with 2 wooden rooms at cells 0 and 5; provide resources for all 13 remaining cells.
        assert_eq!(game.public.players[p].rooms(), 2);
        game.public.players[p].supply.wood = 70;
        game.public.players[p].supply.reed = 30;

        // Non-adjacent room at cell 14 must be rejected before adjacent cells are built.
        let non_adj = game.validate_action(&Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![14],
                stables: vec![],
            },
        });
        assert!(non_adj.is_err());

        // Expand orthogonally across all 13 remaining cells to reach the 15-space farmyard cap.
        let expansion_order = vec![1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14];
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: expansion_order,
                stables: vec![],
            },
        })
        .expect("expanding wooden house to all 15 farmyard spaces must succeed");

        assert_eq!(game.public.players[p].rooms(), FARM_CELLS);
        assert_eq!(game.public.players[p].supply.wood, 5);
        assert_eq!(game.public.players[p].supply.reed, 4);
        assert!(check_state_invariants(&game).is_empty());

        // Attempting to build a 16th room (out of bounds or occupied cell) must fail.
        game.public.used.remove(&Space::FarmExpansion);
        game.public.active_player = p;
        for illegal_cell in [0usize, FARM_CELLS] {
            let err = game.validate_action(&Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![illegal_cell],
                    stables: vec![],
                },
            });
            assert!(
                err.is_err(),
                "16th room attempt at cell {} must fail",
                illegal_cell
            );
        }
    }

    #[test]
    fn orthogonal_multi_pasture_adjacency_invariant() {
        let mut game = Game::new(Config {
            seed: 55,
            additional_action_space_enabled: false,
            players: 2,
        });
        reveal_round_card(&mut game, RoundCard::Fencing);
        let p = game.public.active_player;
        game.public.players[p].supply.wood = 15;

        // First pasture at cell 14.
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14]],
            },
        })
        .expect("initial pasture at cell 14");
        assert!(check_state_invariants(&game).is_empty());

        // Re-open Fencing for the same player to test multi-pasture adjacency.
        game.public.used.remove(&Space::Fencing);
        game.public.active_player = p;

        // Disconnected second pasture at cell 2 (not orthogonally adjacent to 14) must be rejected.
        let disconnected = game.validate_action(&Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14], vec![2]],
            },
        });
        assert!(disconnected.is_err());

        // Orthogonally adjacent second pasture at cell 13 succeeds.
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14], vec![13]],
            },
        })
        .expect("orthogonally adjacent second pasture must succeed");
        assert_eq!(game.public.players[p].pastures.len(), 2);
        assert!(check_state_invariants(&game).is_empty());

        // Corrupting the second pasture to cell 2 must be flagged by check_state_invariants.
        let mut corrupted = game.clone();
        corrupted.public.players[p].farm[13].tile = Tile::Empty;
        corrupted.public.players[p].farm[2].tile = Tile::Pasture { id: 1 };
        corrupted.public.players[p].pastures[1].cells = vec![2];
        corrupted.public.players[p].fences = pasture_border(&[14])
            .into_iter()
            .chain(pasture_border(&[2]))
            .collect();
        let violations = check_state_invariants(&corrupted);
        assert!(
            violations
                .iter()
                .any(|v| v.code == "PASTURE_NETWORK_DISCONNECTED"),
            "expected PASTURE_NETWORK_DISCONNECTED, got {:?}",
            violations
        );
    }

    #[test]
    fn vegetable_and_grain_anytime_conversion_rates() {
        let mut game = Game::new(Config {
            seed: 77,
            additional_action_space_enabled: false,
            players: 2,
        });
        let p = game.public.active_player;
        game.public.players[p].supply.food = 0;
        game.public.players[p].supply.grain = 2;
        game.public.players[p].supply.vegetable = 3;

        // Raw grain -> 1 food each anytime.
        game.apply_free(
            p,
            FreeAction::ConvertCrop {
                good: Good::Grain,
                quantity: 2,
            },
        )
        .expect("raw grain conversion");
        assert_eq!(game.public.players[p].supply.grain, 0);
        assert_eq!(game.public.players[p].supply.food, 2);

        // Raw vegetable -> 1 food anytime without cooking improvement.
        game.apply_free(
            p,
            FreeAction::ConvertCrop {
                good: Good::Vegetable,
                quantity: 1,
            },
        )
        .expect("raw vegetable conversion");
        assert_eq!(game.public.players[p].supply.vegetable, 2);
        assert_eq!(game.public.players[p].supply.food, 3);

        // With Fireplace2 -> 2 food per vegetable.
        game.public
            .improvement_market
            .retain(|&m| m != Improvement::Fireplace2);
        game.public.players[p]
            .improvements
            .push(Improvement::Fireplace2);
        game.apply_free(
            p,
            FreeAction::ConvertCrop {
                good: Good::Vegetable,
                quantity: 1,
            },
        )
        .expect("fireplace vegetable conversion");
        assert_eq!(game.public.players[p].supply.food, 5);

        // With Hearth4 -> 3 food per vegetable.
        game.public
            .improvement_market
            .retain(|&m| m != Improvement::Hearth4);
        game.public.players[p]
            .improvements
            .push(Improvement::Hearth4);
        game.apply_free(
            p,
            FreeAction::ConvertCrop {
                good: Good::Vegetable,
                quantity: 1,
            },
        )
        .expect("hearth vegetable conversion");
        assert_eq!(game.public.players[p].supply.vegetable, 0);
        assert_eq!(game.public.players[p].supply.food, 8);

        // Invalid conversions (wood or quantity 0) must be rejected.
        assert!(game
            .validate_free(
                p,
                &FreeAction::ConvertCrop {
                    good: Good::Wood,
                    quantity: 1,
                },
            )
            .is_err());
        assert!(game
            .validate_free(
                p,
                &FreeAction::ConvertCrop {
                    good: Good::Vegetable,
                    quantity: 0,
                },
            )
            .is_err());
        assert!(check_state_invariants(&game).is_empty());
    }

    #[test]
    fn harvest_feeding_begging_cards_and_newborn_food_invariants() {
        // Case 1: 2 adults with 0 food => 4 begging cards (-12 points).
        let mut game = Game::new(Config {
            seed: 88,
            additional_action_space_enabled: false,
            players: 2,
        });
        advance_setup_to_round_4(&mut game);
        game.public.players[0].supply.food = 0;
        game.public.players[1].supply.food = 4;

        play_four_non_food_actions_to_trigger_harvest(&mut game);

        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].begging, 4);
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[1].begging, 0);
        assert_eq!(game.public.players[1].supply.food, 0);

        let mut without_begging = game.public.players[0].clone();
        without_begging.begging = 0;
        assert_eq!(
            score(&game.public.players[0]).total,
            score(&without_begging).total - 12,
            "4 begging cards must subtract 12 points"
        );
        assert!(check_state_invariants(&game).is_empty());

        // Case 2: 2 adults + 1 newborn (5 food needed), 2 food available => 3 begging cards.
        let mut newborn_game = Game::new(Config {
            seed: 89,
            additional_action_space_enabled: false,
            players: 2,
        });
        advance_setup_to_round_4(&mut newborn_game);
        newborn_game.public.players[0].family = 3;
        newborn_game.public.players[0].newborns = 1;
        newborn_game.public.players[0].supply.food = 2;
        newborn_game.public.players[1].supply.food = 4;

        play_four_non_food_actions_to_trigger_harvest(&mut newborn_game);
        assert_eq!(newborn_game.public.players[0].begging, 3);
        assert_eq!(newborn_game.public.players[0].newborns, 0);
        assert!(check_state_invariants(&newborn_game).is_empty());
    }

    #[test]
    fn livestock_capacity_and_breeding_invariants() {
        let mut game = Game::new(Config {
            seed: 99,
            additional_action_space_enabled: false,
            players: 2,
        });
        advance_setup_to_round_4(&mut game);

        // Verify base capacity formulas: 2 * cells * 2^stables.
        let p0 = &mut game.public.players[0];
        p0.supply.food = 4;
        p0.farm[13].tile = Tile::Pasture { id: 0 };
        p0.farm[14].tile = Tile::Pasture { id: 0 };
        p0.fences = pasture_border(&[13, 14]);
        p0.pastures.push(Pasture {
            id: 0,
            cells: vec![13, 14],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        assert_eq!(p0.pasture_capacity(&p0.pastures[0]), 4);
        assert_eq!(p0.unfenced_stable_capacity(), 1);
        assert_eq!(p0.sheep_breeding_threshold(), 2);

        // Player 1 has a full 1-cell pasture (capacity 2) and an occupied pet slot.
        let p1 = &mut game.public.players[1];
        p1.supply.food = 4;
        p1.farm[14].tile = Tile::Pasture { id: 0 };
        p1.fences = pasture_border(&[14]);
        p1.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        p1.pet = Some(Animal::Boar);
        assert_eq!(p1.pasture_capacity(&p1.pastures[0]), 2);

        assert!(check_state_invariants(&game).is_empty());

        // Trigger round-4 harvest breeding.
        play_four_non_food_actions_to_trigger_harvest(&mut game);

        // P0 had 2 sheep in a 4-capacity pasture -> breeds to 3 sheep.
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        // P1 had 2 sheep in a full 2-capacity pasture with pet slot occupied -> stays at 2.
        assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 2);
        assert!(check_state_invariants(&game).is_empty());

        // Over-capacity pasture must be flagged by check_state_invariants.
        let mut over = game.clone();
        over.public.players[1].pastures[0].quantity = 3;
        let violations = check_state_invariants(&over);
        assert!(
            violations.iter().any(|v| v.code == "PASTURE_OVER_CAPACITY"),
            "expected PASTURE_OVER_CAPACITY, got {:?}",
            violations
        );
    }

    #[test]
    fn round_stage_mapping_and_full_mode_matrix_rollouts_are_clean_and_deterministic() {
        assert_eq!(LOG_VERSION, 5);
        assert_eq!(HARVEST_ROUNDS, [4, 7, 9, 11, 13, 14]);
        assert_eq!(stage_for_round(0), None);
        assert_eq!(stage_for_round(15), None);
        for round in 1..=14 {
            let expected_stage = match round {
                1..=4 => 1,
                5..=7 => 2,
                8..=9 => 3,
                10..=11 => 4,
                12..=13 => 5,
                14 => 6,
                _ => unreachable!(),
            };
            assert_eq!(stage_for_round(round), Some(expected_stage));
            assert_eq!(is_harvest_round(round), HARVEST_ROUNDS.contains(&round));
        }

        let matrix = official_mode_matrix();
        assert_eq!(matrix.len(), 8);

        for (idx, mode) in matrix.into_iter().enumerate() {
            let seed = 2026 + idx as u64;
            let report = verify_mode_rollout(mode, seed)
                .unwrap_or_else(|e| panic!("mode {} failed: {}", mode.label(), e));
            assert!(
                report.is_clean(),
                "mode {} (seed {}) reported invariant violations: {:?}",
                mode.label(),
                seed,
                report.violations
            );
            assert_eq!(report.rounds_checked, 14);
            assert!(report.actions_checked > 0);
        }

        // Distinct seeds produce distinct initial state hashes.
        let g1 = official_mode_matrix()[0].build_game(1).expect("seed 1");
        let g2 = official_mode_matrix()[0].build_game(2).expect("seed 2");
        assert_ne!(g1.state_hash(), g2.state_hash());
    }

    #[test]
    fn mode_support_matrix_matches_official_matrix_and_build_game() {
        let matrix = mode_support_matrix();
        assert_eq!(matrix.len(), 12);
        let unique: BTreeSet<ModeKey> = matrix.iter().map(|entry| entry.mode).collect();
        assert_eq!(
            unique.len(),
            12,
            "all 12 cells must be present exactly once"
        );
        let mut supported = 0usize;
        let mut unsupported = 0usize;
        for entry in &matrix {
            let mode = entry.mode;
            match &entry.status {
                ModeSupportStatus::Supported => {
                    assert!(
                        official_mode_matrix().contains(&mode),
                        "supported mode must be listed in official_mode_matrix: {}",
                        mode.label()
                    );
                    let game = mode
                        .build_game(11)
                        .expect("supported mode must build via ModeKey::build_game");
                    assert!(
                        check_state_invariants(&game).is_empty(),
                        "supported mode must be engine-clean: {}",
                        mode.label()
                    );
                    supported += 1;
                }
                ModeSupportStatus::Unsupported { reason } => {
                    assert!(!reason.is_empty(), "unsupported cell must carry a reason");
                    assert!(
                        !official_mode_matrix().contains(&mode),
                        "unsupported mode must not be in official_mode_matrix: {}",
                        mode.label()
                    );
                    assert!(
                        mode.build_game(11).is_err(),
                        "unsupported mode must fail to build: {}",
                        mode.label()
                    );
                    unsupported += 1;
                }
            }
        }
        assert_eq!((supported, unsupported), (8, 4));
    }

    #[test]
    fn mode_support_matrix_reports_two_player_pool_gap_for_3p_and_4p_verified_cards() {
        let mut gap_cells = 0usize;
        for entry in mode_support_matrix() {
            if !entry.mode.with_verified_cards || entry.mode.players == 2 {
                continue;
            }
            let ModeSupportStatus::Unsupported { reason } = &entry.status else {
                panic!(
                    "{}p verified cards must be unsupported, got {:?}",
                    entry.mode.players, entry.status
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
            "3p x 2 additional-tile settings + 4p x 2 additional-tile settings"
        );
    }

    #[test]
    fn structured_auditor_reports_every_violation_kind() {
        let mut p0 = PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 2,
            workers_placed: 2,
            fences_built: 4,
            ..Default::default()
        };
        p0.rooms.insert(0);
        p0.rooms.insert(5);
        p0.fields.insert(5); // overlap with room 5
        p0.stables.insert(0); // stable on room 0
        p0.signed_resource_balances.insert("wood".to_string(), -1);

        let mut spaces = BTreeMap::new();
        spaces.insert(Space::Forest, vec![0, 1]);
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
                space: Space::Forest,
                occupants: vec![0, 1],
            })
        );

        // Stable on a field and out-of-bounds primary/stable tiles.
        let mut edge = PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 2,
            ..Default::default()
        };
        edge.fields.insert(3);
        edge.stables.insert(3);
        edge.rooms.insert(15);
        edge.stables.insert(16);
        let board = BoardInvariantSnapshot {
            round: 1,
            players: vec![edge],
            single_slot_space_occupants: BTreeMap::new(),
        };
        let violations = audit_board_invariants(&board);
        assert!(
            violations.contains(&RuleInvariantViolation::StableOnRoomOrField { seat: 0, tile: 3 })
        );
        assert!(violations.contains(&RuleInvariantViolation::OutOfBoundsTile { seat: 0, tile: 15 }));
        assert!(violations.contains(&RuleInvariantViolation::OutOfBoundsTile { seat: 0, tile: 16 }));
    }

    #[test]
    fn structured_auditor_boundaries_for_round_workers_stables_fences_and_resources() {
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
        let mut board = empty_board();
        board.players.push(PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 1,
            workers_placed: 0,
            ..Default::default()
        });
        assert!(audit_board_invariants(&board)
            .iter()
            .any(|v| matches!(v, RuleInvariantViolation::InvalidWorkerCount { .. })));

        let mut board = empty_board();
        board.players.push(PlayerInvariantSnapshot {
            seat: 0,
            workers_total: 2,
            workers_placed: 3,
            ..Default::default()
        });
        assert!(audit_board_invariants(&board)
            .iter()
            .any(|v| matches!(v, RuleInvariantViolation::InvalidWorkerCount { .. })));

        let mut board = empty_board();
        board.players.push(PlayerInvariantSnapshot {
            stables: (0..5).collect(),
            ..Default::default()
        });
        assert!(audit_board_invariants(&board)
            .iter()
            .any(|v| matches!(v, RuleInvariantViolation::ExcessiveStables { .. })));

        let mut board = empty_board();
        board.players.push(PlayerInvariantSnapshot {
            fences_built: 16,
            ..Default::default()
        });
        assert!(audit_board_invariants(&board)
            .iter()
            .any(|v| matches!(v, RuleInvariantViolation::ExcessiveFences { .. })));

        let mut negative = PlayerInvariantSnapshot::default();
        negative
            .signed_resource_balances
            .insert("food".to_string(), -3);
        let mut board = empty_board();
        board.players.push(negative);
        assert!(audit_board_invariants(&board).iter().any(|v| {
            matches!(
                v,
                RuleInvariantViolation::NegativeResource { resource, .. } if resource == "food"
            )
        }));
    }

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
    fn board_snapshot_from_game_passes_supported_modes_through_harvest() {
        for entry in mode_support_matrix() {
            let ModeSupportStatus::Supported = entry.status else {
                continue;
            };
            let mode = entry.mode;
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
                "snapshot audit must be clean for {}: {:?}",
                mode.label(),
                violations
            );
            assert!(
                check_state_invariants(&game).is_empty(),
                "engine invariants must be clean for {}",
                mode.label()
            );
        }
    }

    #[test]
    fn board_snapshot_excludes_legal_shared_multi_occupancy() {
        // A025/A026/B151 allow a second seat into an occupied space and the
        // engine records that in `space_occupants` (count 2).
        let mut game = Game::new(Config {
            seed: 9,
            additional_action_space_enabled: false,
            players: 2,
        });
        game.public.used_by_player = vec![
            BTreeSet::from([Space::Forest]),
            BTreeSet::from([Space::Forest]),
        ];
        game.public.used.insert(Space::Forest);
        game.public.space_occupants.insert(Space::Forest, 2);
        game.public.workers_placed = vec![1, 1];
        let snapshot = board_snapshot_from_game(&game);
        assert!(!snapshot
            .single_slot_space_occupants
            .contains_key(&Space::Forest));
        assert!(audit_board_invariants(&snapshot).is_empty());

        // Drift: two seats recorded while the ledger still says one occupant.
        game.public.space_occupants.insert(Space::Forest, 1);
        let drifted = board_snapshot_from_game(&game);
        assert!(audit_board_invariants(&drifted).contains(
            &RuleInvariantViolation::DuplicateSingleSlotOccupancy {
                space: Space::Forest,
                occupants: vec![0, 1],
            }
        ));
    }

    #[test]
    fn score_table_matches_revised_2016_appendix_for_all_eight_capped_categories() {
        // Lookout Appendix EN (2016) p.11 Scoring: each of the eight capped
        // categories (fields, pastures, grain, vegetables, sheep, boar, cattle,
        // and fenced stables) tops out at 4 VP. `crate::score::score` is the
        // single scoring source of truth; this pins fixed inputs to it.
        let base = || Player::new(0, 0);

        let field_cases = [
            (0usize, -1),
            (1, -1),
            (2, 1),
            (3, 2),
            (4, 3),
            (5, 4),
            (7, 4),
        ];
        for (count, expected) in field_cases {
            let mut p = base();
            for cell in p.farm.iter_mut().take(count) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
            assert_eq!(score(&p).categories["fields"], expected, "fields={count}");
        }

        let pasture_cases = [(0usize, -1), (1, 1), (2, 2), (3, 3), (4, 4), (6, 4)];
        for (count, expected) in pasture_cases {
            let mut p = base();
            p.pastures = (0..count)
                .map(|id| Pasture {
                    id: id as u8,
                    cells: vec![],
                    animal: None,
                    quantity: 0,
                })
                .collect();
            assert_eq!(
                score(&p).categories["pastures"],
                expected,
                "pastures={count}"
            );
        }

        let grain_cases = [
            (0u32, -1),
            (1, 1),
            (3, 1),
            (4, 2),
            (5, 2),
            (6, 3),
            (7, 3),
            (8, 4),
        ];
        for (count, expected) in grain_cases {
            let mut p = base();
            p.supply.grain = count;
            assert_eq!(score(&p).categories["grain"], expected, "grain={count}");
        }

        let vegetable_cases = [(0u32, -1), (1, 1), (2, 2), (3, 3), (4, 4), (6, 4)];
        for (count, expected) in vegetable_cases {
            let mut p = base();
            p.supply.vegetable = count;
            assert_eq!(
                score(&p).categories["vegetables"],
                expected,
                "vegetables={count}"
            );
        }

        let sheep_cases = [
            (0u32, -1),
            (1, 1),
            (3, 1),
            (4, 2),
            (5, 2),
            (6, 3),
            (7, 3),
            (8, 4),
        ];
        for (count, expected) in sheep_cases {
            let mut p = base();
            p.pastures = vec![Pasture {
                id: 0,
                cells: vec![],
                animal: Some(Animal::Sheep),
                quantity: count,
            }];
            assert_eq!(score(&p).categories["sheep"], expected, "sheep={count}");
        }

        let boar_cases = [
            (0u32, -1),
            (1, 1),
            (2, 1),
            (3, 2),
            (4, 2),
            (5, 3),
            (6, 3),
            (7, 4),
        ];
        for (count, expected) in boar_cases {
            let mut p = base();
            p.pastures = vec![Pasture {
                id: 0,
                cells: vec![],
                animal: Some(Animal::Boar),
                quantity: count,
            }];
            assert_eq!(score(&p).categories["boar"], expected, "boar={count}");
        }

        let cattle_cases = [(0u32, -1), (1, 1), (2, 2), (3, 2), (4, 3), (5, 3), (6, 4)];
        for (count, expected) in cattle_cases {
            let mut p = base();
            p.pastures = vec![Pasture {
                id: 0,
                cells: vec![],
                animal: Some(Animal::Cattle),
                quantity: count,
            }];
            assert_eq!(score(&p).categories["cattle"], expected, "cattle={count}");
        }

        for count in 0..=4usize {
            let mut p = base();
            p.pastures = vec![Pasture {
                id: 0,
                cells: vec![1, 2, 3, 4],
                animal: None,
                quantity: 0,
            }];
            for cell in p.farm.iter_mut().take(count + 1).skip(1) {
                cell.tile = Tile::Pasture { id: 0 };
                cell.stable = true;
            }
            assert_eq!(
                score(&p).categories["fenced_stables"],
                count as i32,
                "fenced_stables={count}"
            );
        }
    }
}
