//! `V05_ACTION_TURN_FLOW` foundation: action replacement, multi-person
//! placement, neighbor/scope-based occupation ignoring, returning placed
//! workers home, skipping/deferring placements, personless/deferred granted
//! actions, harvest phase skipping, and temporary action prohibitions.
//!
//! Covers all 8 V05 constructs in `docs/bga-card-effect-vocabulary.md`
//! without altering `LOG_VERSION=5` `state_hash()`.

use crate::model::{Good, House, PublicState, Space};
use crate::worker_relocation::CardHostedWorker;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// 1. replace_action (A097, B026, C140, C168, E062, E063, E064)
// ---------------------------------------------------------------------------

/// Canonical action unit that can be replaced or substituted by `replace_action`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplaceableAction {
    BakeBread,
    GrainUtilizationPart,
    MinorImprovement,
    MajorOrMinorImprovement,
    DayLaborerFood,
    PlayOccupationFree,
    BuildFences,
    PlowField,
    GainAll3Animals,
    Custom(String),
}

/// Rule describing a `replace_action` substitution with optional extra cost
/// and per-turn usage cap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionReplacementRule {
    pub from_action: ReplaceableAction,
    pub to_action: ReplaceableAction,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_cost: Vec<(Good, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_turn_cap: Option<u32>,
    #[serde(default = "default_true")]
    pub optional: bool,
}

fn default_true() -> bool {
    true
}

/// Tracks `replace_action` uses within the current turn for `per_turn_cap`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnReplacementLedger {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uses: BTreeMap<(usize, String), u32>,
}

impl TurnReplacementLedger {
    pub fn is_empty(&self) -> bool {
        self.uses.is_empty()
    }

    pub fn used_count(&self, player: usize, card_id: &str) -> u32 {
        self.uses
            .get(&(player, card_id.to_string()))
            .copied()
            .unwrap_or(0)
    }

    pub fn can_use(&self, player: usize, card_id: &str, rule: &ActionReplacementRule) -> bool {
        match rule.per_turn_cap {
            Some(cap) => self.used_count(player, card_id) < cap,
            None => true,
        }
    }

    pub fn record_use(
        &mut self,
        player: usize,
        card_id: impl Into<String>,
        rule: &ActionReplacementRule,
    ) -> bool {
        let card_id = card_id.into();
        if !self.can_use(player, &card_id, rule) {
            return false;
        }
        *self.uses.entry((player, card_id)).or_insert(0) += 1;
        true
    }

    pub fn reset_turn(&mut self) {
        self.uses.clear();
    }
}

// ---------------------------------------------------------------------------
// 2. place_multiple_persons (B024, D024)
// ---------------------------------------------------------------------------

/// How multiple workers are placed in a single turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MultiPlacementMode {
    /// Place workers one after another in consecutive turns without yielding (`B024`).
    Consecutive,
    /// Place multiple workers simultaneously onto the same action space (`D024`).
    SimultaneousSameSpace,
}

/// Specification for `place_multiple_persons`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiPersonPlacementRule {
    pub count: u8,
    pub mode: MultiPlacementMode,
    /// Optional whitelist of allowed spaces; empty means any space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_space_filter: Vec<Space>,
}

/// Check whether `player` has enough unplaced workers and valid target spaces
/// to execute `rule`.
pub fn can_place_multiple_persons(
    state: &PublicState,
    player: usize,
    rule: &MultiPersonPlacementRule,
    targets: &[Space],
) -> bool {
    if rule.count == 0 || targets.len() != usize::from(rule.count) {
        return false;
    }
    let quota = state.work_quota.get(player).copied().unwrap_or(0);
    let placed = state.workers_placed.get(player).copied().unwrap_or(0);
    if quota.saturating_sub(placed) < rule.count {
        return false;
    }
    if !rule.required_space_filter.is_empty()
        && !targets
            .iter()
            .all(|s| rule.required_space_filter.contains(s))
    {
        return false;
    }
    match rule.mode {
        MultiPlacementMode::SimultaneousSameSpace => {
            targets.windows(2).all(|pair| pair[0] == pair[1])
        }
        MultiPlacementMode::Consecutive => {
            // Distinct spaces for consecutive placements unless overridden by an ignore-occupation rule.
            for (i, a) in targets.iter().enumerate() {
                if targets[i + 1..].contains(a) {
                    return false;
                }
            }
            true
        }
    }
}

// ---------------------------------------------------------------------------
// 3. ignore_occupation extension (B129, C150, D151)
// ---------------------------------------------------------------------------

/// Whose occupation on a space may be ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OccupiedByScope {
    /// Any player's occupation (including any opponent; subject to `allow_own_occupied`).
    All,
    /// Only left or right seated neighbors (`B129, C150`).
    NeighborsOnly,
    /// Only the right-hand neighbor who acted immediately before (`D151`).
    RightNeighborLast,
}

/// Rule allowing a player to place a worker on an already-occupied space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccupationIgnoreRule {
    pub occupied_by_scope: OccupiedByScope,
    /// Optional whitelist of spaces; empty means any space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub space_selector: Vec<Space>,
    #[serde(default)]
    pub allow_own_occupied: bool,
}

/// Seated left neighbor (clockwise next seat: `(player + 1) % player_count`).
pub fn left_neighbor(player_count: usize, player: usize) -> Option<usize> {
    if player_count <= 1 || player >= player_count {
        return None;
    }
    Some((player + 1) % player_count)
}

/// Seated right neighbor (counter-clockwise previous seat: `(player + player_count - 1) % player_count`).
pub fn right_neighbor(player_count: usize, player: usize) -> Option<usize> {
    if player_count <= 1 || player >= player_count {
        return None;
    }
    Some((player + player_count - 1) % player_count)
}

/// Determine whether `player` can ignore current occupation on `space` under `rule`.
pub fn can_ignore_occupation(
    state: &PublicState,
    player: usize,
    space: Space,
    rule: &OccupationIgnoreRule,
    last_actor: Option<usize>,
) -> bool {
    if !rule.space_selector.is_empty() && !rule.space_selector.contains(&space) {
        return false;
    }
    let Some(&occupant) = state.space_occupant_owner.get(&space) else {
        return true;
    };
    if occupant == player && !rule.allow_own_occupied {
        return false;
    }
    let n = state.players.len();
    match rule.occupied_by_scope {
        OccupiedByScope::All => true,
        OccupiedByScope::NeighborsOnly => {
            left_neighbor(n, player) == Some(occupant)
                || right_neighbor(n, player) == Some(occupant)
        }
        OccupiedByScope::RightNeighborLast => {
            right_neighbor(n, player) == Some(occupant) && last_actor == Some(occupant)
        }
    }
}

// ---------------------------------------------------------------------------
// 4. return_placed_person_home (D093, D094, D150)
// ---------------------------------------------------------------------------

/// Which placed worker may be returned home during the work phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacedPersonSelector {
    AnyOwn,
    OnSpace(Space),
    JustPlaced,
}

/// Rule for returning a placed worker home early.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnPersonHomeRule {
    pub person_selector: PlacedPersonSelector,
    pub usable_again_this_round: bool,
}

/// Outcome of returning a placed worker home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReturnPersonResult {
    pub returned_from: Space,
    pub usable_again: bool,
    pub remaining_occupants: u8,
}

/// Return one of `player`'s placed workers from `target_space` back home.
pub fn return_placed_person_home(
    state: &mut PublicState,
    player: usize,
    target_space: Space,
    just_placed_space: Option<Space>,
    rule: &ReturnPersonHomeRule,
) -> Result<ReturnPersonResult, String> {
    if player >= state.players.len() {
        return Err(format!("player index {player} out of bounds"));
    }
    match rule.person_selector {
        PlacedPersonSelector::AnyOwn => {}
        PlacedPersonSelector::OnSpace(expected) => {
            if target_space != expected {
                return Err(format!("expected space {expected:?}, got {target_space:?}"));
            }
        }
        PlacedPersonSelector::JustPlaced => {
            if just_placed_space != Some(target_space) {
                return Err(format!(
                    "target space {target_space:?} was not the just-placed worker"
                ));
            }
        }
    }

    let owns_space = state
        .used_by_player
        .get(player)
        .is_some_and(|spaces| spaces.contains(&target_space))
        || state.space_occupant_owner.get(&target_space) == Some(&player);
    if !owns_space {
        return Err(format!(
            "player {player} has no placed worker on {target_space:?}"
        ));
    }

    let current_occ = state
        .space_occupants
        .get(&target_space)
        .copied()
        .unwrap_or(1);
    let remaining = current_occ.saturating_sub(1);
    if remaining == 0 {
        state.space_occupants.remove(&target_space);
        state.space_occupant_owner.remove(&target_space);
        state.used.remove(&target_space);
    } else {
        state.space_occupants.insert(target_space, remaining);
    }
    if let Some(spaces) = state.used_by_player.get_mut(player) {
        spaces.remove(&target_space);
    }

    if rule.usable_again_this_round {
        if let Some(placed) = state.workers_placed.get_mut(player) {
            *placed = placed.saturating_sub(1);
        }
    }

    Ok(ReturnPersonResult {
        returned_from: target_space,
        usable_again: rule.usable_again_this_round,
        remaining_occupants: remaining,
    })
}

// ---------------------------------------------------------------------------
// 5. skip_next_person_placement (D053, D134)
// ---------------------------------------------------------------------------

/// Whether a skipped placement is deferred to later in the round or lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipDeferral {
    LaterInRound,
    Lost,
}

/// Rule for skipping a player's next worker placement turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipNextPlacementRule {
    pub defer_to: SkipDeferral,
    #[serde(default = "default_one")]
    pub count: u8,
}

fn default_one() -> u8 {
    1
}

/// Apply `rule` to `player`.
///
/// For `SkipDeferral::Lost`, reduces `work_quota[player]` (never below
/// `workers_placed[player]`) and returns the number of placements actually lost.
/// For `SkipDeferral::LaterInRound`, leaves `work_quota` unchanged and returns
/// the number of deferred turns.
pub fn apply_skip_next_placement(
    state: &mut PublicState,
    player: usize,
    rule: &SkipNextPlacementRule,
) -> u8 {
    let Some(quota) = state.work_quota.get_mut(player) else {
        return 0;
    };
    let placed = state.workers_placed.get(player).copied().unwrap_or(0);
    let remaining = quota.saturating_sub(placed);
    let affected = rule.count.min(remaining);
    if rule.defer_to == SkipDeferral::Lost {
        *quota = quota.saturating_sub(affected);
    }
    affected
}

// ---------------------------------------------------------------------------
// 6. grant_action extension (C094, D018, D087, D097, D130, E115)
// ---------------------------------------------------------------------------

/// Timing of a granted bonus action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantTiming {
    Immediate,
    DeferredToken,
}

/// Permitted card source for a granted improvement/occupation action.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CardActionSource {
    #[default]
    Any,
    HandOnly,
    MarketOnly,
}

/// Action kind granted by `grant_action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantedActionKind {
    PlayMinorImprovement,
    PlayMajorImprovement,
    PlayMajorOrMinor,
    PlayOccupation,
    BakeBread,
    PlowField,
    Sow,
    BuildFences,
    Renovate,
    FamilyGrowth,
    TakeActionSpace(Space),
}

/// Specification for an extended `grant_action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantedActionSpec {
    pub action: GrantedActionKind,
    #[serde(default)]
    pub without_person: bool,
    #[serde(default = "default_immediate")]
    pub timing: GrantTiming,
    #[serde(default)]
    pub free_cost: bool,
    #[serde(default)]
    pub source: CardActionSource,
}

fn default_immediate() -> GrantTiming {
    GrantTiming::Immediate
}

/// Pending deferred-token granted action stored until redeemed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeferredGrantEntry {
    pub player: usize,
    pub source_card_id: String,
    pub spec: GrantedActionSpec,
}

/// Deterministic queue of `DeferredToken` granted actions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeferredGrantQueue {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<DeferredGrantEntry>,
}

impl DeferredGrantQueue {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn push(
        &mut self,
        player: usize,
        source_card_id: impl Into<String>,
        spec: GrantedActionSpec,
    ) {
        self.entries.push(DeferredGrantEntry {
            player,
            source_card_id: source_card_id.into(),
            spec,
        });
    }

    pub fn pending_for_player(&self, player: usize) -> Vec<&DeferredGrantEntry> {
        self.entries.iter().filter(|e| e.player == player).collect()
    }

    pub fn pop_for_player(&mut self, player: usize) -> Option<DeferredGrantEntry> {
        let idx = self.entries.iter().position(|e| e.player == player)?;
        Some(self.entries.remove(idx))
    }
}

// ---------------------------------------------------------------------------
// 7. skip_phase (C108, E058)
// ---------------------------------------------------------------------------

/// Which harvest sub-phases are skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipPhaseScope {
    /// Skip the entire next harvest (`C108`).
    EntireNextHarvest,
    /// Skip field and breeding phases of the current harvest (`E058`).
    FieldAndBreedingThisHarvest,
}

/// Rule for `skip_phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseSkipRule {
    pub scope: SkipPhaseScope,
    #[serde(default)]
    pub waive_feeding: bool,
}

/// Resolved execution flags for the three harvest sub-phases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestPhaseFlags {
    pub run_field: bool,
    pub run_feeding: bool,
    pub run_breeding: bool,
}

/// Compute which harvest sub-phases should execute given active `PhaseSkipRule`s.
pub fn effective_harvest_phases(rules: &[PhaseSkipRule]) -> HarvestPhaseFlags {
    let mut flags = HarvestPhaseFlags {
        run_field: true,
        run_feeding: true,
        run_breeding: true,
    };
    for rule in rules {
        match rule.scope {
            SkipPhaseScope::EntireNextHarvest => {
                flags.run_field = false;
                flags.run_breeding = false;
                if rule.waive_feeding {
                    flags.run_feeding = false;
                }
            }
            SkipPhaseScope::FieldAndBreedingThisHarvest => {
                flags.run_field = false;
                flags.run_breeding = false;
                if rule.waive_feeding {
                    flags.run_feeding = false;
                }
            }
        }
    }
    flags
}

// ---------------------------------------------------------------------------
// 9. place_person_from_supply (E093, E125, E022, D022)
// ---------------------------------------------------------------------------

/// Represents a temporary worker placed from personal supply.
/// Such workers return to supply during the Returning Home phase without feeding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporarySupplyWorker {
    /// Seat index of the owning player.
    pub player: usize,
    /// The card that caused this temporary placement.
    pub source_card_id: String,
    /// Round in which the worker was placed.
    pub round: u8,
    /// Whether this worker counts towards the work quota for the current round
    /// (i.e., can act this round). If false, the worker is only available
    /// from the next round.
    pub counts_for_current_round: bool,
    /// 0-based sequence index of this temporary placement within the round.
    pub sequence: u16,
}

/// Tracks temporary supply workers placed during the current round.
/// Cleared at each round boundary.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporarySupplyWorkerTracker {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workers: Vec<TemporarySupplyWorker>,
}

impl TemporarySupplyWorkerTracker {
    pub fn is_empty(&self) -> bool {
        self.workers.is_empty()
    }

    pub fn push(&mut self, worker: TemporarySupplyWorker) {
        self.workers.push(worker);
    }

    pub fn workers_for_player(&self, player: usize) -> Vec<&TemporarySupplyWorker> {
        self.workers.iter().filter(|w| w.player == player).collect()
    }

    pub fn count_for_player(&self, player: usize) -> u8 {
        let count = self.workers.iter().filter(|w| w.player == player).count();
        u8::try_from(count).unwrap_or(u8::MAX)
    }

    /// Remove and return all temporary workers for `player` that were placed
    /// in `round` (for returning home phase cleanup).
    pub fn drain_for_player_and_round(
        &mut self,
        player: usize,
        round: u8,
    ) -> Vec<TemporarySupplyWorker> {
        let mut drained = Vec::new();
        self.workers.retain(|w| {
            if w.player == player && w.round == round {
                drained.push(w.clone());
                false
            } else {
                true
            }
        });
        drained
    }

    pub fn clear(&mut self) {
        self.workers.clear();
    }
}

/// Rule for placing a person from personal supply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacePersonFromSupplyRule {
    /// Whether the placed person counts towards the current round's work quota
    /// (i.e., can act immediately this round).
    pub counts_for_current_round: bool,
    /// Optional whitelist of allowed spaces; empty means any legal space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_space_filter: Vec<Space>,
}

/// Outcome of placing a person from supply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacePersonFromSupplyResult {
    pub placed_on_space: Option<Space>,
    pub counts_for_current_round: bool,
    pub remaining_quota: u8,
}

/// Place a person from `player`'s personal supply onto `target_space`.
///
/// Returns an error if:
/// - Player index is out of bounds
/// - Player has no unplaced workers in personal supply (all available workers already placed)
/// - Target space is not in the allowed filter (if filter is non-empty)
/// - Target space is already occupied and not allowed by ignore-occupation rules
pub fn place_person_from_supply(
    state: &mut PublicState,
    player: usize,
    target_space: Option<Space>,
    rule: &PlacePersonFromSupplyRule,
) -> Result<PlacePersonFromSupplyResult, String> {
    if player >= state.players.len() {
        return Err(format!("player index {player} out of bounds"));
    }

    let quota = state.work_quota.get(player).copied().unwrap_or(0);
    let placed = state.workers_placed.get(player).copied().unwrap_or(0);
    let remaining = quota.saturating_sub(placed);

    // Check if player has unplaced workers in personal supply
    // No workers in supply means all available workers are already placed
    if remaining == 0 {
        return Err(format!(
            "player {player} has no unplaced workers in personal supply (all {quota} workers placed)"
        ));
    }

    // If a specific target space is provided, validate it
    if let Some(space) = target_space {
        if !rule.required_space_filter.is_empty() && !rule.required_space_filter.contains(&space) {
            return Err(format!("target space {space:?} not in allowed filter"));
        }
        // Check if space is already occupied
        let is_occupied = state.space_occupants.get(&space).copied().unwrap_or(0) > 0;
        if is_occupied {
            return Err(format!("target space {space:?} is already occupied"));
        }

        // Place the worker on the space
        state.used.insert(space);
        if state.used_by_player.len() <= player {
            state
                .used_by_player
                .resize_with(player + 1, Default::default);
        }
        state.used_by_player[player].insert(space);
        state.space_occupants.insert(space, 1);
        state.space_occupant_owner.insert(space, player);
    }

    // Update workers_placed if this worker counts for current round
    if rule.counts_for_current_round {
        if let Some(p) = state.workers_placed.get_mut(player) {
            *p += 1;
        }
    }

    // Track the temporary worker for returning home phase
    if state.workers_placed.len() <= player {
        state.workers_placed.resize(player + 1, 0);
    }

    let sequence =
        u16::try_from(state.round_placement_history.card_hosted_workers.len()).unwrap_or(u16::MAX);

    // For now, we use the card_hosted_workers field to track temporary supply workers
    // since they have similar lifecycle (placed during round, returned at returning home)
    // In the future, we may want a dedicated field.
    let temp_worker = CardHostedWorker {
        player,
        card_id: "TEMPORARY_SUPPLY".to_string(),
        round: state.round,
        sequence,
    };
    state
        .round_placement_history
        .card_hosted_workers
        .push(temp_worker);

    let remaining_quota = state.work_quota[player].saturating_sub(state.workers_placed[player]);

    Ok(PlacePersonFromSupplyResult {
        placed_on_space: target_space,
        counts_for_current_round: rule.counts_for_current_round,
        remaining_quota,
    })
}

/// Returns all temporary supply workers for `player` placed in `round`
/// during the Returning Home phase.
pub fn return_temporary_supply_workers(
    state: &mut PublicState,
    player: usize,
    round: u8,
) -> Vec<TemporarySupplyWorker> {
    // Filter card_hosted_workers for temporary supply workers
    let mut temp_workers = Vec::new();
    state
        .round_placement_history
        .card_hosted_workers
        .retain(|w| {
            if w.player == player && w.round == round && w.card_id == "TEMPORARY_SUPPLY" {
                temp_workers.push(TemporarySupplyWorker {
                    player: w.player,
                    source_card_id: "UNKNOWN".to_string(), // We don't track source card here
                    round: w.round,
                    counts_for_current_round: true, // Default assumption
                    sequence: w.sequence,
                });
                false
            } else {
                true
            }
        });
    temp_workers
}

// ---------------------------------------------------------------------------
// 8. forbid_action (D050, E101, E124, E155)
// ---------------------------------------------------------------------------
//
// Responsibility boundary (Issue #2637 / legacy #714 problem 4):
// `ForbidActionRule` / `ForbiddenActionKind` here are the unit-level
// `V05_ACTION_TURN_FLOW` foundation vocabulary for temporary action
// prohibitions, used by the V05/V10 turn-flow foundation and its tests.
// Card-level prohibitions on the card effect vocabulary go through
// `PassiveRule` (see `src/cards/types.rs`) — e.g. `B033` / `D050` / `E155`
// are represented as `PassiveRule::ForbidOccupationPlay`, `NoRenovation`,
// `BlockedRounds12to14`, `BlockedFamilyGrowthUntilRound11` — and are
// enforced via `src/cards/play_constraint.rs` / `src/card_events/legacy.rs`
// / `src/card_events/passive_handlers.rs`. The two layers are kept separate:
// `ForbidActionRule` is not wired into the card effect system, and no card
// uses it directly today (it exists for the foundation contract). A change
// that routes a card-level prohibition through `ForbidActionRule` would
// duplicate the `PassiveRule` boundary; keep them disjoint.

/// Action category temporarily forbidden for a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForbiddenActionKind {
    PlayOccupation,
    FamilyGrowth,
    DiscardGoods,
    Renovate,
    BuildFences,
    PlowField,
}

/// Condition that lifts a `forbid_action` restriction early.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForbidEscapeCondition {
    #[default]
    None,
    AtLeastRooms(usize),
    AtLeastPlayedCards(usize),
    HouseAtLeast(House),
}

/// Rule for `forbid_action`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForbidActionRule {
    pub action: ForbiddenActionKind,
    /// Optional goods filter (used for `DiscardGoods`); empty means any good.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<Good>,
    /// Inclusive last round in which the restriction applies (`None` = entire game).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_round: Option<u8>,
    #[serde(default)]
    pub escape_condition: ForbidEscapeCondition,
}

fn house_rank(house: House) -> u8 {
    match house {
        House::Wood => 0,
        House::Clay => 1,
        House::Stone => 2,
    }
}

/// Evaluate whether `action` (and optional `good`) is currently forbidden for `player`.
pub fn is_action_forbidden(
    state: &PublicState,
    player_idx: usize,
    action: ForbiddenActionKind,
    good: Option<Good>,
    rule: &ForbidActionRule,
) -> bool {
    if rule.action != action {
        return false;
    }
    if !rule.goods.is_empty() {
        match good {
            Some(g) if rule.goods.contains(&g) => {}
            _ => return false,
        }
    }
    if let Some(until) = rule.until_round {
        if state.round > until {
            return false;
        }
    }
    let Some(player) = state.players.get(player_idx) else {
        return false;
    };
    let escaped = match rule.escape_condition {
        ForbidEscapeCondition::None => false,
        ForbidEscapeCondition::AtLeastRooms(min_rooms) => player.rooms() >= min_rooms,
        ForbidEscapeCondition::AtLeastPlayedCards(min_cards) => {
            player.played_cards.len() >= min_cards
        }
        ForbidEscapeCondition::HouseAtLeast(min_house) => {
            house_rank(player.house) >= house_rank(min_house)
        }
    };
    !escaped
}
