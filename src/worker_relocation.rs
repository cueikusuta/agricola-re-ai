//! Shared engine foundation for Issue #593:
//! Worker relocation, reuse, mid-round retrieval, dual-space usage, and
//! card-hosted extra worker placement.
//!
//! Covers the common engine primitives required by the 13-card family
//! (`A129`, `A130`, `B130`, `B150`, `B152`, `C022`, `C023`, `C150`, `D093`,
//! `D094`, `D103`, `D150`, `E010`) without embedding individual card rules:
//!
//! 1. **Placed-Worker History Tracking** ([`WorkerPlacementRecord`],
//!    [`RoundPlacementHistory`]): chronological per-player 1st/2nd/Nth
//!    placement tracking within the current round plus previous-turn player's
//!    last used space (`A130`, `C022`, `C150`, `D094`, `D150`).
//! 2. **Worker Relocation API** ([`WorkerRelocationMode`], [`RelocationOutcome`],
//!    [`relocate_worker`]): `MoveAndVacate` (with optional `ignore_occupancy`)
//!    for `A129`/`B130`/`B150`/`B152`/`C022`/`E010` and
//!    `DualSpaceKeepOccupied` for `C023`.
//! 3. **Mid-Work-Phase Return-Home API** ([`ReturnHomeSpacePolicy`],
//!    [`ReturnHomeOutcome`], [`retrieve_worker_mid_round`]): returns a placed
//!    worker to the player's home during the Work Phase while enforcing
//!    `VacateSpace` vs `KeepBlocked` and preserving same-round re-placement
//!    eligibility (`workers_placed` / `work_quota` consistency for
//!    `D093`/`D094`/`D150`).
//! 4. **Card-Hosted Extra Worker Placement & Returning-Home Retrieval**
//!    ([`CardHostedWorker`], [`place_worker_on_card`],
//!    [`return_card_hosted_workers`]): places an unplaced worker from home onto
//!    a card (`D103`) and returns all hosted workers cleanly during the
//!    Returning Home phase.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{PublicState, Space};

/// Current lifecycle status of a recorded worker placement within a round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlacementStatus {
    /// Worker is still standing on the originally placed `space`.
    #[default]
    Active,
    /// Worker vacated its original `space` and moved to `target`.
    Relocated { target: Space },
    /// Worker remains on its original `space` while simultaneously occupying
    /// `secondary` (e.g. C023 Job Contract).
    DualOccupied { secondary: Space },
    /// Worker was retrieved back to the player's home during the Work Phase.
    RetrievedHome,
}

/// Chronological record of a single worker placement in the current round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerPlacementRecord {
    /// Seat index of the player who placed the worker.
    pub player: usize,
    /// Action space where the worker was originally placed.
    pub space: Space,
    /// 1-based ordinal among `player`'s placements this round (`1` = 1st
    /// worker, `2` = 2nd worker, ...).
    pub player_ordinal: u8,
    /// 0-based global chronological sequence index within the round.
    pub turn_seq: u16,
    /// Current status of this placement.
    #[serde(default)]
    pub status: PlacementStatus,
}

impl WorkerPlacementRecord {
    /// Returns `true` if the worker represented by this record currently
    /// occupies `space`.
    pub fn currently_occupies(&self, space: Space) -> bool {
        match self.status {
            PlacementStatus::Active => self.space == space,
            PlacementStatus::Relocated { target } => target == space,
            PlacementStatus::DualOccupied { secondary } => {
                self.space == space || secondary == space
            }
            PlacementStatus::RetrievedHome => false,
        }
    }

    /// Returns all spaces currently occupied by this worker record.
    pub fn occupied_spaces(&self) -> Vec<Space> {
        match self.status {
            PlacementStatus::Active => vec![self.space],
            PlacementStatus::Relocated { target } => vec![target],
            PlacementStatus::DualOccupied { secondary } => vec![self.space, secondary],
            PlacementStatus::RetrievedHome => Vec::new(),
        }
    }
}

/// Worker hosted on a played card during the current round (e.g. D103 Canal
/// Boatman), to be returned cleanly during the Returning Home phase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardHostedWorker {
    /// Seat index of the owning player.
    pub player: usize,
    /// Canonical card ID hosting this worker (e.g. `"D103"`).
    pub card_id: String,
    /// Round number in which the worker was placed on the card.
    pub round: u8,
    /// 0-based sequence index of this hosted placement within the round.
    pub sequence: u16,
}

/// Per-round placement history, blocked-after-retrieval spaces, and
/// card-hosted workers stored on [`PublicState`].
///
/// Cleared at each round boundary in `Game::start_round` and excluded from
/// `PublicStateHashMaterialV5` so `LOG_VERSION=5` `state_hash` values remain
/// invariant.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundPlacementHistory {
    /// Chronological list of all worker placements in the current round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<WorkerPlacementRecord>,
    /// Spaces intentionally kept blocked after a worker was retrieved home
    /// mid-round under [`ReturnHomeSpacePolicy::KeepBlocked`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub blocked_after_retrieval: BTreeSet<Space>,
    /// Workers currently hosted on played cards (e.g. D103) this round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_hosted_workers: Vec<CardHostedWorker>,
    /// Off-board placements still counted in workers_placed after returning
    /// home. Keep them through harvest and final scoring, until start_round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) returned_card_workers: Vec<CardHostedWorker>,
    /// Seat whose placement explicitly kept its work turn open (B094).
    /// Lives in public state so search positions retain the same action window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) retained_work_turn_for: Option<usize>,
}

impl RoundPlacementHistory {
    /// Returns `true` when no placements, blocked spaces, or card-hosted
    /// workers are recorded. Used by `skip_serializing_if` to keep empty
    /// history absent from serialized JSON.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
            && self.blocked_after_retrieval.is_empty()
            && self.card_hosted_workers.is_empty()
            && self.returned_card_workers.is_empty()
            && self.retained_work_turn_for.is_none()
    }

    /// Clears all per-round tracking data at a round boundary.
    pub fn clear(&mut self) {
        self.records.clear();
        self.blocked_after_retrieval.clear();
        self.card_hosted_workers.clear();
        self.returned_card_workers.clear();
        self.retained_work_turn_for = None;
    }

    /// Appends a new chronological worker placement for `player` on `space`.
    pub fn record_placement(&mut self, player: usize, space: Space) -> &WorkerPlacementRecord {
        self.retained_work_turn_for = None;
        let player_ordinal = self.player_placement_count(player).saturating_add(1);
        let turn_seq = u16::try_from(self.records.len()).unwrap_or(u16::MAX);
        self.records.push(WorkerPlacementRecord {
            player,
            space,
            player_ordinal,
            turn_seq,
            status: PlacementStatus::Active,
        });
        self.records.last().expect("just pushed placement record")
    }

    /// Iterates over all placement records for `player` in chronological order.
    pub fn player_records(&self, player: usize) -> impl Iterator<Item = &WorkerPlacementRecord> {
        self.records.iter().filter(move |r| r.player == player)
    }

    /// Returns the total number of placements `player` has made this round.
    pub fn player_placement_count(&self, player: usize) -> u8 {
        let count = self.records.iter().filter(|r| r.player == player).count();
        u8::try_from(count).unwrap_or(u8::MAX)
    }

    /// Returns `player`'s Nth placement this round (1-based: `1` = 1st worker,
    /// `2` = 2nd worker, ...).
    pub fn player_nth_placement(
        &self,
        player: usize,
        ordinal_1based: u8,
    ) -> Option<&WorkerPlacementRecord> {
        if ordinal_1based == 0 {
            return None;
        }
        self.records
            .iter()
            .find(|r| r.player == player && r.player_ordinal == ordinal_1based)
    }

    /// Convenience wrapper returning the originally placed [`Space`] of
    /// `player`'s Nth placement this round (1-based).
    pub fn player_nth_space(&self, player: usize, ordinal_1based: u8) -> Option<Space> {
        self.player_nth_placement(player, ordinal_1based)
            .map(|r| r.space)
    }

    /// Returns the most recent placement made by `player` this round.
    pub fn last_placement_by(&self, player: usize) -> Option<&WorkerPlacementRecord> {
        self.records.iter().rev().find(|r| r.player == player)
    }

    /// Returns the space of the most recent placement made by `player` this
    /// round.
    pub fn last_space_by(&self, player: usize) -> Option<Space> {
        self.last_placement_by(player).map(|r| r.space)
    }

    /// Returns the most recent placement made by any player this round.
    pub fn last_placement_overall(&self) -> Option<&WorkerPlacementRecord> {
        self.records.last()
    }

    /// Returns the most recent placement made by any player other than
    /// `current_player` in chronological order.
    pub fn last_other_player_placement(
        &self,
        current_player: usize,
    ) -> Option<&WorkerPlacementRecord> {
        self.records
            .iter()
            .rev()
            .find(|r| r.player != current_player)
    }

    /// Returns the last space used this round by the player seated immediately
    /// before `current_player` in turn order (`(current_player + player_count - 1) % player_count`),
    /// even if that player was skipped on the most recent turn because they had
    /// no remaining workers (supports C150 Parrot Breeder).
    pub fn previous_turn_player_last_space(
        &self,
        current_player: usize,
        player_count: usize,
    ) -> Option<Space> {
        if player_count <= 1 || current_player >= player_count {
            return None;
        }
        let prev_player = (current_player + player_count - 1) % player_count;
        self.last_space_by(prev_player)
    }

    /// Returns `true` if `player` has at least one active (non-retrieved)
    /// worker currently occupying `space`.
    pub fn has_active_worker_on(&self, player: usize, space: Space) -> bool {
        self.records
            .iter()
            .any(|r| r.player == player && r.currently_occupies(space))
    }

    /// Returns all spaces where `player` currently has an active worker, in
    /// chronological order.
    pub fn active_spaces_for_player(&self, player: usize) -> Vec<Space> {
        let mut out = Vec::new();
        for record in self.records.iter().filter(|r| r.player == player) {
            for space in record.occupied_spaces() {
                if !out.contains(&space) {
                    out.push(space);
                }
            }
        }
        out
    }

    /// Returns `true` if `space` was kept blocked after a mid-round retrieval.
    pub fn is_blocked_after_retrieval(&self, space: Space) -> bool {
        self.blocked_after_retrieval.contains(&space)
    }

    /// Returns all card-hosted workers belonging to `player` this round.
    pub fn hosted_workers_for_player(&self, player: usize) -> Vec<&CardHostedWorker> {
        self.card_hosted_workers
            .iter()
            .filter(|w| w.player == player)
            .collect()
    }

    /// Returns the number of card-hosted workers belonging to `player` this
    /// round.
    pub fn hosted_worker_count_for_player(&self, player: usize) -> u8 {
        let count = self
            .card_hosted_workers
            .iter()
            .filter(|w| w.player == player)
            .count();
        u8::try_from(count).unwrap_or(u8::MAX)
    }
}

/// Relocation mode for [`relocate_worker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerRelocationMode {
    /// Vacates `source` and moves the same worker onto `target` (supports
    /// `A129`, `B130`, `B150`, `B152`, `C022`, `E010`). When `ignore_occupancy`
    /// is `true` (e.g. `A129`), `target` may already be occupied.
    MoveAndVacate { ignore_occupancy: bool },
    /// Keeps `source` occupied while simultaneously occupying/using `target`
    /// with the same worker (supports `C023` Job Contract).
    DualSpaceKeepOccupied { ignore_occupancy: bool },
}

/// Result descriptor returned by [`relocate_worker`] so the caller/engine can
/// execute the target space's action effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelocationOutcome {
    pub player: usize,
    pub source: Space,
    pub target: Space,
    pub mode: WorkerRelocationMode,
    /// `true` if `source` became completely unoccupied as a result of this
    /// relocation.
    pub source_vacated: bool,
    /// Number of workers still standing on `source` after relocation.
    pub source_remaining_occupants: u8,
    /// Number of workers standing on `target` after relocation.
    pub target_occupants: u8,
    /// `true` indicating the target space's action effect is ready to execute.
    pub execute_target_space: bool,
}

/// Policy governing whether a space left by a mid-round retrieved worker
/// becomes open again or remains blocked for the rest of the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReturnHomeSpacePolicy {
    /// The vacated space becomes open (removed from `used` if no other worker
    /// occupies it).
    VacateSpace,
    /// The worker leaves the space, but the space stays in `used` and is
    /// recorded in `blocked_after_retrieval` so it cannot be re-entered this
    /// round.
    KeepBlocked,
}

/// Result descriptor returned by [`retrieve_worker_mid_round`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnHomeOutcome {
    pub player: usize,
    pub space: Space,
    pub policy: ReturnHomeSpacePolicy,
    /// `true` if `space` is now completely unoccupied and open for placement.
    pub space_vacated: bool,
    /// `public.workers_placed[player]` after retrieval.
    pub workers_placed_after: u8,
    /// Remaining workers at home (`work_quota - workers_placed`) after
    /// retrieval, guaranteed `>= 1` on success.
    pub workers_remaining_after: u8,
}

/// Returns the number of unplaced workers `player` still has at home in the
/// current round (`work_quota[player] - workers_placed[player]`).
pub fn workers_remaining(public: &PublicState, player: usize) -> u8 {
    let quota = public.work_quota.get(player).copied().unwrap_or(0);
    let placed = public.workers_placed.get(player).copied().unwrap_or(0);
    quota.saturating_sub(placed)
}

/// Checks whether `player` currently has a placed worker standing on `space`.
fn player_occupies_space(public: &PublicState, player: usize, space: Space) -> bool {
    let count = public.space_occupants.get(&space).copied().unwrap_or(0);
    if count == 0 {
        return false;
    }
    public
        .round_placement_history
        .has_active_worker_on(player, space)
        || public
            .used_by_player
            .get(player)
            .is_some_and(|spaces| spaces.contains(&space))
        || public.space_occupant_owner.get(&space).copied() == Some(player)
}

/// Refreshes `space_occupant_owner` after `player` vacates `space` while at
/// least one other worker still occupies `space`.
fn refresh_space_owner_after_leave(public: &mut PublicState, leaving_player: usize, space: Space) {
    if public.space_occupant_owner.get(&space).copied() != Some(leaving_player) {
        return;
    }
    if let Some(other) = public
        .round_placement_history
        .records
        .iter()
        .find(|r| r.player != leaving_player && r.currently_occupies(space))
        .map(|r| r.player)
    {
        public.space_occupant_owner.insert(space, other);
    } else if let Some((other, _)) = public
        .used_by_player
        .iter()
        .enumerate()
        .find(|(idx, spaces)| *idx != leaving_player && spaces.contains(&space))
    {
        public.space_occupant_owner.insert(space, other);
    } else {
        public.space_occupant_owner.remove(&space);
    }
}

/// Relocates an already-placed worker belonging to `player` from `source` to
/// `target` under `mode`.
///
/// Does **not** change `public.workers_placed[player]` because the same worker
/// is moved or used across two spaces.
pub fn relocate_worker(
    public: &mut PublicState,
    player: usize,
    source: Space,
    target: Space,
    mode: WorkerRelocationMode,
) -> std::result::Result<RelocationOutcome, String> {
    if player >= public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    if source == target {
        return Err("source and target spaces must differ for worker relocation".into());
    }
    if !player_occupies_space(public, player, source) {
        return Err(format!(
            "player {player} has no active worker on source space {source:?}"
        ));
    }

    let ignore_occupancy = match mode {
        WorkerRelocationMode::MoveAndVacate { ignore_occupancy }
        | WorkerRelocationMode::DualSpaceKeepOccupied { ignore_occupancy } => ignore_occupancy,
    };
    let target_occupied = public.space_occupants.get(&target).copied().unwrap_or(0) > 0
        || public.used.contains(&target)
        || public
            .round_placement_history
            .is_blocked_after_retrieval(target);
    if !ignore_occupancy && target_occupied {
        return Err(format!(
            "target space {target:?} is already occupied and ignore_occupancy is false"
        ));
    }

    if public.used_by_player.len() <= player {
        public.used_by_player.resize_with(player + 1, BTreeSet::new);
    }

    let (source_vacated, source_remaining_occupants) = match mode {
        WorkerRelocationMode::MoveAndVacate { .. } => {
            if let Some(record) = public
                .round_placement_history
                .records
                .iter_mut()
                .rev()
                .find(|r| r.player == player && r.currently_occupies(source))
            {
                record.status = PlacementStatus::Relocated { target };
            }

            let prev = public.space_occupants.get(&source).copied().unwrap_or(0);
            let remaining = prev.saturating_sub(1);
            if remaining == 0 {
                public.space_occupants.remove(&source);
                public.space_occupant_owner.remove(&source);
                if !public
                    .round_placement_history
                    .is_blocked_after_retrieval(source)
                {
                    public.used.remove(&source);
                }
            } else {
                public.space_occupants.insert(source, remaining);
                refresh_space_owner_after_leave(public, player, source);
            }

            if !public
                .round_placement_history
                .has_active_worker_on(player, source)
            {
                public.used_by_player[player].remove(&source);
            }

            let vacated = remaining == 0
                && !public.used.contains(&source)
                && !public
                    .round_placement_history
                    .is_blocked_after_retrieval(source);
            (vacated, remaining)
        }
        WorkerRelocationMode::DualSpaceKeepOccupied { .. } => {
            if let Some(record) = public
                .round_placement_history
                .records
                .iter_mut()
                .rev()
                .find(|r| r.player == player && r.currently_occupies(source))
            {
                record.status = PlacementStatus::DualOccupied { secondary: target };
            }
            let remaining = public.space_occupants.get(&source).copied().unwrap_or(0);
            (false, remaining)
        }
    };

    public.used.insert(target);
    public.used_by_player[player].insert(target);
    public.space_occupant_owner.entry(target).or_insert(player);
    let target_occupants = {
        let entry = public.space_occupants.entry(target).or_default();
        *entry = entry.saturating_add(1);
        *entry
    };

    Ok(RelocationOutcome {
        player,
        source,
        target,
        mode,
        source_vacated,
        source_remaining_occupants,
        target_occupants,
        execute_target_space: true,
    })
}

/// Returns `true` if `player` has a worker on `space` eligible for mid-round
/// retrieval. Pass `allow_meeting_place = false` for cards such as `D093` and
/// `D150` that forbid retrieving from `Space::MeetingPlace`, or `true` for
/// cards such as `D094` that specifically target `Space::MeetingPlace`.
pub fn can_retrieve_worker_from(
    public: &PublicState,
    player: usize,
    space: Space,
    allow_meeting_place: bool,
) -> bool {
    if !allow_meeting_place && space == Space::MeetingPlace {
        return false;
    }
    if player >= public.players.len() {
        return false;
    }
    if public.workers_placed.get(player).copied().unwrap_or(0) == 0 {
        return false;
    }
    player_occupies_space(public, player, space)
}

/// Retrieves a placed worker belonging to `player` from `space` back to their
/// home during the Work Phase, applying `policy` to the vacated space and
/// decrementing `public.workers_placed[player]` so the worker is guaranteed
/// eligible for re-placement in the same round.
pub fn retrieve_worker_mid_round(
    public: &mut PublicState,
    player: usize,
    space: Space,
    policy: ReturnHomeSpacePolicy,
) -> std::result::Result<ReturnHomeOutcome, String> {
    if player >= public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    let placed_before = public.workers_placed.get(player).copied().unwrap_or(0);
    if placed_before == 0 {
        return Err(format!(
            "player {player} has no placed workers to retrieve mid-round"
        ));
    }
    if !player_occupies_space(public, player, space) {
        return Err(format!(
            "player {player} has no active worker on space {space:?} to retrieve"
        ));
    }

    if let Some(record) = public
        .round_placement_history
        .records
        .iter_mut()
        .rev()
        .find(|r| r.player == player && r.currently_occupies(space))
    {
        record.status = PlacementStatus::RetrievedHome;
    }

    let prev_occ = public.space_occupants.get(&space).copied().unwrap_or(0);
    let remaining_occ = prev_occ.saturating_sub(1);
    let space_vacated = match policy {
        ReturnHomeSpacePolicy::VacateSpace => {
            if remaining_occ == 0 {
                public.space_occupants.remove(&space);
                public.space_occupant_owner.remove(&space);
                if !public
                    .round_placement_history
                    .is_blocked_after_retrieval(space)
                {
                    public.used.remove(&space);
                }
                !public.used.contains(&space)
            } else {
                public.space_occupants.insert(space, remaining_occ);
                refresh_space_owner_after_leave(public, player, space);
                false
            }
        }
        ReturnHomeSpacePolicy::KeepBlocked => {
            if remaining_occ == 0 {
                public.space_occupants.remove(&space);
                public.space_occupant_owner.remove(&space);
            } else {
                public.space_occupants.insert(space, remaining_occ);
                refresh_space_owner_after_leave(public, player, space);
            }
            public.used.insert(space);
            public
                .round_placement_history
                .blocked_after_retrieval
                .insert(space);
            false
        }
    };

    if player < public.used_by_player.len()
        && !public
            .round_placement_history
            .has_active_worker_on(player, space)
    {
        public.used_by_player[player].remove(&space);
    }

    public.workers_placed[player] = placed_before - 1;
    let workers_placed_after = public.workers_placed[player];
    let workers_remaining_after = workers_remaining(public, player);

    Ok(ReturnHomeOutcome {
        player,
        space,
        policy,
        space_vacated,
        workers_placed_after,
        workers_remaining_after,
    })
}

/// Places one unplaced worker from `player`'s home onto a played card (e.g.
/// `D103` Canal Boatman), consuming 1 worker from the current round's
/// `work_quota` (`workers_placed[player] += 1`).
pub fn place_worker_on_card(
    public: &mut PublicState,
    player: usize,
    card_id: impl Into<String>,
) -> std::result::Result<CardHostedWorker, String> {
    if player >= public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    let card_id = card_id.into();
    if card_id.trim().is_empty() {
        return Err("card_id must not be empty".into());
    }
    if workers_remaining(public, player) == 0 {
        return Err(format!(
            "player {player} has no unplaced worker remaining at home to place on card {card_id}"
        ));
    }

    public.workers_placed[player] += 1;
    let sequence =
        u16::try_from(public.round_placement_history.card_hosted_workers.len()).unwrap_or(u16::MAX);
    let hosted = CardHostedWorker {
        player,
        card_id,
        round: public.round,
        sequence,
    };
    public
        .round_placement_history
        .card_hosted_workers
        .push(hosted.clone());
    Ok(hosted)
}

/// Returns all card-hosted workers cleanly during the Returning Home phase,
/// draining `public.round_placement_history.card_hosted_workers` and returning
/// the list of returned workers in placement order.
pub fn return_card_hosted_workers(public: &mut PublicState) -> Vec<CardHostedWorker> {
    let history = &mut public.round_placement_history;
    let returned = std::mem::take(&mut history.card_hosted_workers);
    history.returned_card_workers.extend(
        returned
            .iter()
            .filter(|w| w.card_id != "TEMPORARY_SUPPLY")
            .cloned(),
    );
    returned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;
    use crate::model::{Config, Game};

    fn test_game(players: usize) -> Game {
        let config = Config {
            players,
            seed: 42,
            ..Config::default()
        };
        let mut game = Game::new(config);
        if game.public.round == 0 {
            game.start_round().expect("start round 1");
        }
        game
    }

    #[test]
    fn placement_history_tracks_per_player_ordinals_and_previous_turn_player() {
        let mut game = test_game(3);
        // Seat 0 places 1st worker on Forest
        game.commit_worker_placement(0, Space::Forest);
        // Seat 1 places 1st worker on ClayPit
        game.commit_worker_placement(1, Space::ClayPit);
        // Seat 2 places 1st worker on ReedBank
        game.commit_worker_placement(2, Space::ReedBank);
        // Seat 0 places 2nd worker on Fishing
        game.commit_worker_placement(0, Space::Fishing);
        // Seat 1 places 2nd worker on DayLaborer
        game.commit_worker_placement(1, Space::DayLaborer);

        let h = &game.public.round_placement_history;
        assert_eq!(h.player_placement_count(0), 2);
        assert_eq!(h.player_nth_space(0, 1), Some(Space::Forest));
        assert_eq!(h.player_nth_space(0, 2), Some(Space::Fishing));
        assert_eq!(h.player_nth_space(0, 3), None);
        assert_eq!(h.player_nth_space(0, 0), None);

        assert_eq!(h.player_nth_space(1, 1), Some(Space::ClayPit));
        assert_eq!(h.player_nth_space(1, 2), Some(Space::DayLaborer));
        assert_eq!(h.player_nth_space(2, 1), Some(Space::ReedBank));

        // C150: previous seat in turn order (right neighbor)
        assert_eq!(
            h.previous_turn_player_last_space(0, 3),
            Some(Space::ReedBank)
        );
        assert_eq!(
            h.previous_turn_player_last_space(1, 3),
            Some(Space::Fishing)
        );
        assert_eq!(
            h.previous_turn_player_last_space(2, 3),
            Some(Space::DayLaborer)
        );
        // Even if seat 2 is skipped (no more workers) and seat 0 takes another turn,
        // seat 0's previous-turn player (seat 2) still reports ReedBank.
        game.public.work_quota[0] = 3;
        game.commit_worker_placement(0, Space::GrainSeeds);
        assert_eq!(
            game.public
                .round_placement_history
                .previous_turn_player_last_space(0, 3),
            Some(Space::ReedBank)
        );
        // Chronological last other player for seat 0 is seat 1 (DayLaborer).
        assert_eq!(
            game.public
                .round_placement_history
                .last_other_player_placement(0)
                .map(|r| (r.player, r.space)),
            Some((1, Space::DayLaborer))
        );
    }

    #[test]
    fn move_and_vacate_respects_ignore_occupancy_and_vacates_source() {
        let mut game = test_game(2);
        game.commit_worker_placement(0, Space::FarmExpansion);
        game.commit_worker_placement(1, Space::GrainSeeds);
        let placed_before = game.public.workers_placed[0];

        // B130/B150/E010 style: ignore_occupancy = false rejects occupied target.
        let err = relocate_worker(
            &mut game.public,
            0,
            Space::FarmExpansion,
            Space::GrainSeeds,
            WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: false,
            },
        )
        .expect_err("occupied target should fail when ignore_occupancy is false");
        assert!(err.contains("already occupied"));

        // A129 Swagman style: ignore_occupancy = true succeeds onto occupied target.
        let out = relocate_worker(
            &mut game.public,
            0,
            Space::FarmExpansion,
            Space::GrainSeeds,
            WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: true,
            },
        )
        .expect("MoveAndVacate with ignore_occupancy=true must succeed");

        assert!(out.source_vacated);
        assert_eq!(out.source_remaining_occupants, 0);
        assert_eq!(out.target_occupants, 2);
        assert!(out.execute_target_space);
        assert!(!game.public.used.contains(&Space::FarmExpansion));
        assert_eq!(game.public.space_occupants.get(&Space::FarmExpansion), None);
        assert_eq!(
            game.public.space_occupants.get(&Space::GrainSeeds),
            Some(&2)
        );
        assert_eq!(
            game.public.space_occupant_owner.get(&Space::GrainSeeds),
            Some(&1)
        );
        // Same worker moved: workers_placed must not increase.
        assert_eq!(game.public.workers_placed[0], placed_before);
        assert!(!game.public.used_by_player[0].contains(&Space::FarmExpansion));
        assert!(game.public.used_by_player[0].contains(&Space::GrainSeeds));
        assert!(game
            .public
            .round_placement_history
            .has_active_worker_on(0, Space::GrainSeeds));
        assert!(!game
            .public
            .round_placement_history
            .has_active_worker_on(0, Space::FarmExpansion));
    }

    #[test]
    fn dual_space_keep_occupied_occupies_both_spaces_with_single_worker() {
        let mut game = test_game(2);
        game.commit_worker_placement(0, Space::Forest);
        let placed_before = game.public.workers_placed[0];

        let out = relocate_worker(
            &mut game.public,
            0,
            Space::Forest,
            Space::ClayPit,
            WorkerRelocationMode::DualSpaceKeepOccupied {
                ignore_occupancy: false,
            },
        )
        .expect("DualSpaceKeepOccupied onto empty space must succeed");

        assert!(!out.source_vacated);
        assert_eq!(out.source_remaining_occupants, 1);
        assert_eq!(out.target_occupants, 1);
        assert!(out.execute_target_space);
        assert!(game.public.used.contains(&Space::Forest));
        assert!(game.public.used.contains(&Space::ClayPit));
        assert_eq!(game.public.space_occupants.get(&Space::Forest), Some(&1));
        assert_eq!(game.public.space_occupants.get(&Space::ClayPit), Some(&1));
        assert_eq!(game.public.workers_placed[0], placed_before);
        assert!(game
            .public
            .round_placement_history
            .has_active_worker_on(0, Space::Forest));
        assert!(game
            .public
            .round_placement_history
            .has_active_worker_on(0, Space::ClayPit));
    }

    #[test]
    fn retrieve_worker_mid_round_vacate_and_keep_blocked_allow_same_round_replacement() {
        let mut game = test_game(2);
        // Player 0 places both workers (quota = 2).
        game.commit_worker_placement(0, Space::MeetingPlace);
        game.commit_worker_placement(0, Space::Forest);
        assert_eq!(workers_remaining(&game.public, 0), 0);

        // D093/D150 helper forbids MeetingPlace; D094 helper allows it.
        assert!(!can_retrieve_worker_from(
            &game.public,
            0,
            Space::MeetingPlace,
            false
        ));
        assert!(can_retrieve_worker_from(
            &game.public,
            0,
            Space::MeetingPlace,
            true
        ));

        // Retrieve 1st worker from MeetingPlace with VacateSpace (D094 style).
        let out_vacate = retrieve_worker_mid_round(
            &mut game.public,
            0,
            Space::MeetingPlace,
            ReturnHomeSpacePolicy::VacateSpace,
        )
        .expect("mid-round retrieval with VacateSpace must succeed");
        assert!(out_vacate.space_vacated);
        assert_eq!(out_vacate.workers_placed_after, 1);
        assert_eq!(out_vacate.workers_remaining_after, 1);
        assert!(!game.public.used.contains(&Space::MeetingPlace));
        assert_eq!(game.public.space_occupants.get(&Space::MeetingPlace), None);

        // Player 0 can now re-place that retrieved worker in the same round!
        game.commit_worker_placement(0, Space::ClayPit);
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(workers_remaining(&game.public, 0), 0);
        assert_eq!(
            game.public
                .round_placement_history
                .player_placement_count(0),
            3
        );

        // Now retrieve from Forest with KeepBlocked: space remains blocked in `used`.
        let out_blocked = retrieve_worker_mid_round(
            &mut game.public,
            0,
            Space::Forest,
            ReturnHomeSpacePolicy::KeepBlocked,
        )
        .expect("mid-round retrieval with KeepBlocked must succeed");
        assert!(!out_blocked.space_vacated);
        assert_eq!(out_blocked.workers_placed_after, 1);
        assert_eq!(out_blocked.workers_remaining_after, 1);
        assert!(game.public.used.contains(&Space::Forest));
        assert!(game
            .public
            .round_placement_history
            .is_blocked_after_retrieval(Space::Forest));
        assert_eq!(game.public.space_occupants.get(&Space::Forest), None);

        // Relocating onto a KeepBlocked space with ignore_occupancy=false is rejected.
        let err = relocate_worker(
            &mut game.public,
            0,
            Space::ClayPit,
            Space::Forest,
            WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: false,
            },
        )
        .expect_err("KeepBlocked space must reject MoveAndVacate(ignore_occupancy=false)");
        assert!(err.contains("already occupied"));
    }

    #[test]
    fn card_hosted_worker_placement_and_returning_home_cleanup() {
        let mut game = test_game(2);
        // Player 0 places 1st worker on Fishing, leaving 1 worker at home.
        game.commit_worker_placement(0, Space::Fishing);
        assert_eq!(workers_remaining(&game.public, 0), 1);

        // D103 Canal Boatman: place remaining home worker onto the card.
        let hosted = place_worker_on_card(&mut game.public, 0, "D103")
            .expect("placing available home worker on D103 must succeed");
        assert_eq!(hosted.player, 0);
        assert_eq!(hosted.card_id, "D103");
        assert_eq!(hosted.round, 1);
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(workers_remaining(&game.public, 0), 0);
        assert_eq!(
            game.public
                .round_placement_history
                .hosted_worker_count_for_player(0),
            1
        );

        // Attempting to host a second worker when none remain at home fails.
        let err = place_worker_on_card(&mut game.public, 0, "D103")
            .expect_err("cannot host worker when 0 remain at home");
        assert!(err.contains("no unplaced worker"));

        // Returning Home drains all card-hosted workers cleanly.
        let returned = return_card_hosted_workers(&mut game.public);
        assert_eq!(returned, vec![hosted]);
        assert!(game
            .public
            .round_placement_history
            .card_hosted_workers
            .is_empty());
        assert_eq!(
            game.public
                .round_placement_history
                .hosted_worker_count_for_player(0),
            0
        );
    }

    #[test]
    fn round_boundary_clears_history_and_serde_round_trip_preserves_state() {
        let mut game = test_game(2);
        game.commit_worker_placement(0, Space::Forest);
        let _ = place_worker_on_card(&mut game.public, 0, "D103").expect("host worker");
        let _ = retrieve_worker_mid_round(
            &mut game.public,
            0,
            Space::Forest,
            ReturnHomeSpacePolicy::KeepBlocked,
        )
        .expect("retrieve worker");

        // Serde round-trip of PublicState preserves full RoundPlacementHistory.
        let json = serde_json::to_string(&game.public).expect("serialize public");
        let decoded: PublicState = serde_json::from_str(&json).expect("deserialize public");
        assert_eq!(
            decoded.round_placement_history,
            game.public.round_placement_history
        );

        // Starting the next round clears all per-round placement history.
        game.start_round().expect("start round 2");
        assert!(game.public.round_placement_history.is_empty());
        let empty_json = serde_json::to_string(&game.public).expect("serialize empty history");
        assert!(
            !empty_json.contains("round_placement_history"),
            "empty round_placement_history must be omitted from JSON"
        );
    }

    #[test]
    fn log_version_5_state_hash_is_invariant_to_round_placement_history() {
        let config = Config {
            players: 2,
            seed: 7,
            ..Config::default()
        };
        let card_set = verified_basic_card_set(2).expect("verified basic card set");
        let mut game = Game::with_cards(config, card_set).expect("game with cards");
        if game.public.round == 0 {
            game.start_round().expect("start round 1");
        }

        let hash_before = game.state_hash();

        // Populate every field inside round_placement_history without mutating
        // v5-hashed fields: state_hash MUST stay byte-for-byte identical.
        game.public
            .round_placement_history
            .record_placement(0, Space::Forest);
        game.public
            .round_placement_history
            .blocked_after_retrieval
            .insert(Space::ClayPit);
        game.public
            .round_placement_history
            .card_hosted_workers
            .push(CardHostedWorker {
                player: 0,
                card_id: "D103".into(),
                round: 1,
                sequence: 0,
            });

        assert_eq!(
            game.state_hash(),
            hash_before,
            "LOG_VERSION=5 state_hash must exclude round_placement_history"
        );
    }
}
