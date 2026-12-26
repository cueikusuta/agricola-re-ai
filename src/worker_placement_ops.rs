//! Shared engine foundation for multi-occupant action spaces, temporary workers,
//! and turn-order placement exceptions (Issue #592 — unblocks 23 cards).
//!
//! Covers the 3 core mechanisms required by Issue #592:
//! 1. Multi-occupant action-space occupancy ledger (`SpaceOccupancyLedger`) storing
//!    an ordered `Vec<PlacedWorkerToken>` per `Space` so occupancy-ignoring cards
//!    can legally co-occupy a space without overwriting the original occupant.
//! 2. Temporary worker lifecycle (`TemporaryWorker` / `TemporaryWorkerReturnPolicy`:
//!    `ReturnToSupply` vs `RemoveFromGame` for B022), explicitly excluded from
//!    family-member headcount and harvest feeding obligations.
//! 3. Turn-order exception scheduler (`TurnOrderException`: `PreemptiveFirst` C125,
//!    `PostAllPlacement` E125, `DeferredSkip` D053/D134/E062, `ConsecutiveInTurn`
//!    A094/B024/B094/C042/D024/D151) with deadlock-prevention guarantees.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Space;

/// Disposition of a temporary worker when returning home at the end of a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporaryWorkerReturnPolicy {
    /// Returns to the player's personal supply (e.g. A022/D022/E022/E093/E125).
    ReturnToSupply,
    /// Permanently removed from the game after use (e.g. B022).
    RemoveFromGame,
}

/// Kind of worker token placed on an action space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerTokenKind {
    RegularFamily,
    Temporary {
        source_card_id: String,
        return_policy: TemporaryWorkerReturnPolicy,
    },
}

/// Single worker token occupying an action space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedWorkerToken {
    pub player: usize,
    pub kind: WorkerTokenKind,
    pub ignored_occupancy: bool,
}

/// Multi-occupant action-space ledger preserving placement order per `Space`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceOccupancyLedger {
    occupants: BTreeMap<Space, Vec<PlacedWorkerToken>>,
}

impl SpaceOccupancyLedger {
    pub fn new() -> Self {
        Self {
            occupants: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.occupants.is_empty()
    }

    pub fn clear(&mut self) {
        self.occupants.clear();
    }

    pub(crate) fn move_latest_worker(&mut self, from: Space, to: Space, player: usize) {
        let tokens = self.occupants.get_mut(&from).expect("just placed");
        let token = tokens.pop().expect("just placed");
        debug_assert_eq!(token.player, player);
        if tokens.is_empty() {
            self.occupants.remove(&from);
        }
        self.record_validated_worker(to, player, token.kind);
    }

    /// Removes the latest token of `player` recorded under `space`, if any.
    /// D051 アーチ道 uses this to drop the stale Archway ledger token after
    /// the mover's ordinary commit recorded the target placement.
    pub(crate) fn remove_latest_worker(&mut self, space: Space, player: usize) -> bool {
        let Some(tokens) = self.occupants.get_mut(&space) else {
            return false;
        };
        let Some(position) = tokens
            .iter()
            .rposition(|token| token.player == player)
        else {
            return false;
        };
        tokens.remove(position);
        if tokens.is_empty() {
            self.occupants.remove(&space);
        }
        true
    }

    pub fn occupants_of(&self, space: Space) -> &[PlacedWorkerToken] {
        self.occupants.get(&space).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn is_occupied(&self, space: Space) -> bool {
        !self.occupants_of(space).is_empty()
    }

    pub fn occupant_count(&self, space: Space) -> usize {
        self.occupants_of(space).len()
    }

    pub(crate) fn count_player_workers_on(
        &self,
        player: usize,
        matches_space: impl Fn(Space) -> bool,
    ) -> usize {
        self.occupants
            .iter()
            .filter(|(space, _)| matches_space(**space))
            .flat_map(|(_, tokens)| tokens)
            .filter(|token| token.player == player)
            .count()
    }

    /// Check occupancy only. The caller resolves card permissions for each placement.
    pub fn can_place_worker(&self, space: Space, allow_co_occupancy: bool) -> bool {
        allow_co_occupancy || !self.is_occupied(space)
    }

    /// Places a worker on `space`. Rejects placement on an already-occupied space
    /// unless `allow_co_occupancy` is `true` (e.g. occupancy-ignoring card effect).
    pub fn place_worker(
        &mut self,
        space: Space,
        player: usize,
        kind: WorkerTokenKind,
        allow_co_occupancy: bool,
    ) -> Result<(), String> {
        if !self.can_place_worker(space, allow_co_occupancy) {
            return Err(format!(
                "action space {space:?} is already occupied and co-occupancy is not allowed"
            ));
        }
        self.record_validated_worker(space, player, kind);
        Ok(())
    }

    /// Append a placement already authorized by the engine's action legality checks.
    pub(crate) fn record_validated_worker(
        &mut self,
        space: Space,
        player: usize,
        kind: WorkerTokenKind,
    ) {
        let occupants = self.occupants.entry(space).or_default();
        occupants.push(PlacedWorkerToken {
            player,
            kind,
            ignored_occupancy: !occupants.is_empty(),
        });
    }

    /// Returns all workers home at the end of a round, partitioning temporary workers
    /// into those returning to supply vs. permanently removed from the game.
    pub fn return_all_workers_home(&mut self) -> ReturningHomeSummary {
        let mut summary = ReturningHomeSummary::default();
        let drained = std::mem::take(&mut self.occupants);
        for (_space, tokens) in drained {
            for token in tokens {
                match token.kind {
                    WorkerTokenKind::RegularFamily => {
                        *summary.regular_returned.entry(token.player).or_insert(0) += 1;
                    }
                    WorkerTokenKind::Temporary {
                        source_card_id,
                        return_policy,
                    } => match return_policy {
                        TemporaryWorkerReturnPolicy::ReturnToSupply => {
                            summary
                                .temp_returned_to_supply
                                .push((token.player, source_card_id));
                        }
                        TemporaryWorkerReturnPolicy::RemoveFromGame => {
                            summary
                                .temp_removed_from_game
                                .push((token.player, source_card_id));
                        }
                    },
                }
            }
        }
        summary
    }
}

/// Summary of workers collected during Returning Home.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningHomeSummary {
    pub regular_returned: BTreeMap<usize, u8>,
    pub temp_returned_to_supply: Vec<(usize, String)>,
    pub temp_removed_from_game: Vec<(usize, String)>,
}

/// Per-player worker pool distinguishing permanent family members (counted for
/// feeding & family-size scoring) from temporary round-only workers (excluded).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerWorkerPool {
    pub permanent_family: u8,
    pub remaining_permanent_this_round: u8,
    pub temporary_workers: Vec<(String, TemporaryWorkerReturnPolicy)>,
}

impl PlayerWorkerPool {
    pub fn new(permanent_family: u8) -> Self {
        Self {
            permanent_family,
            remaining_permanent_this_round: permanent_family,
            temporary_workers: Vec::new(),
        }
    }

    /// Grants a temporary worker for the current round (does NOT increase `permanent_family`).
    pub fn grant_temporary_worker(
        &mut self,
        source_card_id: impl Into<String>,
        return_policy: TemporaryWorkerReturnPolicy,
    ) {
        self.temporary_workers
            .push((source_card_id.into(), return_policy));
    }

    /// Family size for feeding and scoring — strictly excludes temporary workers.
    pub fn family_count_for_feeding_and_scoring(&self) -> u8 {
        self.permanent_family
    }

    /// Total workers still available to place in the current round.
    pub fn remaining_placeable_workers(&self) -> usize {
        usize::from(self.remaining_permanent_this_round) + self.temporary_workers.len()
    }

    /// Consumes a permanent worker if available, otherwise a temporary worker.
    pub fn take_next_worker(&mut self, prefer_temporary: bool) -> Result<WorkerTokenKind, String> {
        if prefer_temporary {
            if let Some((source_card_id, return_policy)) = self.temporary_workers.pop() {
                return Ok(WorkerTokenKind::Temporary {
                    source_card_id,
                    return_policy,
                });
            }
        }
        if self.remaining_permanent_this_round > 0 {
            self.remaining_permanent_this_round -= 1;
            return Ok(WorkerTokenKind::RegularFamily);
        }
        if let Some((source_card_id, return_policy)) = self.temporary_workers.pop() {
            return Ok(WorkerTokenKind::Temporary {
                source_card_id,
                return_policy,
            });
        }
        Err("no remaining workers to place this round".to_string())
    }
}

/// Turn-order placement exception categories required by Issue #592.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOrderException {
    /// Place a worker before the normal start-player turn order begins (e.g. C125).
    PreemptiveFirst,
    /// Place an additional worker after all normal placements finish (e.g. E125).
    PostAllPlacement,
    /// Skip/defer one normal turn to place later in the round (e.g. D053/D134/E062).
    DeferredSkip,
    /// Place 2 consecutive workers within a single turn (e.g. A094/B024/B094/C042/D024/D151).
    ConsecutiveInTurn,
}

/// Deadlock-free work-phase turn scheduler supporting preemptive, consecutive,
/// deferred-skip, and post-all-placement exceptions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkPhaseTurnScheduler {
    pub player_count: usize,
    pub start_player: usize,
    pub preemptive_queue: Vec<usize>,
    pub post_all_queue: Vec<usize>,
    pub deferred_skips: BTreeMap<usize, u8>,
    pub consecutive_bonus_remaining: BTreeMap<usize, u8>,
    pub cursor_seat: usize,
}

impl WorkPhaseTurnScheduler {
    pub fn new(player_count: usize, start_player: usize) -> Result<Self, String> {
        if player_count == 0 {
            return Err("player_count must be >= 1".to_string());
        }
        if start_player >= player_count {
            return Err(format!(
                "start_player ({start_player}) >= player_count ({player_count})"
            ));
        }
        Ok(Self {
            player_count,
            start_player,
            preemptive_queue: Vec::new(),
            post_all_queue: Vec::new(),
            deferred_skips: BTreeMap::new(),
            consecutive_bonus_remaining: BTreeMap::new(),
            cursor_seat: start_player,
        })
    }

    pub fn register_exception(&mut self, seat: usize, kind: TurnOrderException) {
        if seat >= self.player_count {
            return;
        }
        match kind {
            TurnOrderException::PreemptiveFirst => self.preemptive_queue.push(seat),
            TurnOrderException::PostAllPlacement => self.post_all_queue.push(seat),
            TurnOrderException::DeferredSkip => {
                *self.deferred_skips.entry(seat).or_insert(0) += 1;
            }
            TurnOrderException::ConsecutiveInTurn => {
                *self.consecutive_bonus_remaining.entry(seat).or_insert(0) += 1;
            }
        }
    }

    /// Selects the next seat that should place a worker given `remaining_workers[seat]`,
    /// guaranteed to terminate without deadlock even when every seat has deferred skips.
    ///
    /// Placement phases, in order:
    ///  1. Preemptive placements (`PreemptiveFirst`, e.g. C125).
    ///  2. Consecutive in-turn continuation (`ConsecutiveInTurn`).
    ///  3. Normal clockwise pass honoring deferred skips (`DeferredSkip`), with a
    ///     deadlock-prevention fallback.
    ///  4. Post-all-placement placements (`PostAllPlacement`, e.g. E125): once every
    ///     seat has placed all its normal workers (`total_remaining == 0`), each
    ///     seat registered in `post_all_queue` gets one extra placement turn.
    ///
    /// `remaining_workers[seat]` counts that seat's *normal* workers for the round.
    /// Post-all placements returned in phase 4 are extra placements beyond this
    /// count — the seat's `remaining_workers` is already `0` at that point — so the
    /// caller must not decrement `remaining_workers[seat]` for a post-all placement
    /// (it would underflow).
    pub fn next_actor(&mut self, remaining_workers: &[usize]) -> Option<usize> {
        // 1. Preemptive placements first (e.g. C125)
        while let Some(seat) = self.preemptive_queue.first().copied() {
            self.preemptive_queue.remove(0);
            if remaining_workers.get(seat).copied().unwrap_or(0) > 0 {
                return Some(seat);
            }
        }

        // 2. Consecutive in-turn placement continuation (e.g. B024/D024)
        let prev_seat = (self.cursor_seat + self.player_count - 1) % self.player_count;
        if let Some(rem) = self.consecutive_bonus_remaining.get_mut(&prev_seat) {
            if *rem > 0 && remaining_workers.get(prev_seat).copied().unwrap_or(0) > 0 {
                *rem -= 1;
                return Some(prev_seat);
            }
        }

        // 3. Normal clockwise pass honoring deferred skips (at most one full pass with skips)
        let total_remaining: usize = remaining_workers.iter().sum();
        if total_remaining == 0 {
            // 4. Post-all-placement queue (e.g. E125): after the normal round ends,
            //    each registered seat gets one extra placement turn.
            if let Some(seat) = self.post_all_queue.first().copied() {
                self.post_all_queue.remove(0);
                return Some(seat);
            }
            return None;
        }

        for offset in 0..self.player_count {
            let seat = (self.cursor_seat + offset) % self.player_count;
            if remaining_workers.get(seat).copied().unwrap_or(0) == 0 {
                continue;
            }
            if let Some(skips) = self.deferred_skips.get_mut(&seat) {
                if *skips > 0 {
                    *skips -= 1;
                    continue;
                }
            }
            self.cursor_seat = (seat + 1) % self.player_count;
            return Some(seat);
        }

        // 5. Deadlock fallback: if every remaining seat consumed a skip in the pass above,
        //    force-select the next seat with remaining workers.
        for offset in 0..self.player_count {
            let seat = (self.cursor_seat + offset) % self.player_count;
            if remaining_workers.get(seat).copied().unwrap_or(0) > 0 {
                self.cursor_seat = (seat + 1) % self.player_count;
                return Some(seat);
            }
        }

        None
    }
}

/// Play check and cost resolution for E021 (Sheep Rug / 羊皮の絨毯).
///
/// Requires at least 4 sheep as a prerequisite, costs 1 sheep, and grants 1
/// printed victory point.
pub const E021_SHEEP_PREREQ: u32 = 4;
pub const E021_SHEEP_COST: u32 = 1;
pub const E021_PRINTED_POINTS: i32 = 1;

/// Returns `Ok(remaining_sheep)` if the player satisfies E021's prerequisite
/// (at least 4 sheep) and pays 1 sheep; otherwise `Err`.
pub fn can_play_e021_sheep_rug(current_sheep: u32) -> Result<u32, &'static str> {
    if current_sheep < E021_SHEEP_PREREQ {
        return Err("E021 requires at least 4 sheep");
    }
    Ok(current_sheep - E021_SHEEP_COST)
}

/// Evaluate E021 (Sheep Rug / 羊皮の絨毯) occupation-ignore rule:
/// The owner may use `Space::FamilyGrowthWithRoom` (Wish for Children) even if
/// occupied by another player, but not if occupied by their own person.
pub fn e021_can_ignore_occupation(
    ledger: &SpaceOccupancyLedger,
    owner: usize,
    space: Space,
) -> bool {
    if space != Space::FamilyGrowthWithRoom {
        return false;
    }
    let occupants = ledger.occupants_of(space);
    if occupants.is_empty() {
        return true;
    }
    occupants.iter().all(|tok| tok.player != owner)
}

/// Returns true if `space` provides both Stone and at least one other building
/// resource (Wood, Clay, or Reed) — currently `Space::ResourceMarket`.
pub fn is_stone_and_building_resource_space(space: Space) -> bool {
    matches!(space, Space::ResourceMarket)
}

/// Evaluate E150 (Rock Beater / 石打ち) occupation-ignore rule:
/// The owner may use an action space that provides both Stone and another
/// building resource (e.g. `Space::ResourceMarket`) even if occupied by another
/// player, but not if occupied by their own person.
pub fn e150_can_ignore_occupation(
    ledger: &SpaceOccupancyLedger,
    owner: usize,
    space: Space,
) -> bool {
    if !is_stone_and_building_resource_space(space) {
        return false;
    }
    let occupants = ledger.occupants_of(space);
    if occupants.is_empty() {
        return true;
    }
    occupants.iter().all(|tok| tok.player != owner)
}

/// Stone discount per stone room granted by E150 (Rock Beater / 石打ち).
pub const E150_STONE_ROOM_DISCOUNT: u32 = 2;

/// Compute the `(stone, reed)` cost of building one stone room with E150 active
/// (3 Stone + 2 Reed instead of 5 Stone + 2 Reed).
pub fn e150_stone_room_cost(base_stone: u32, base_reed: u32) -> (u32, u32) {
    (
        base_stone.saturating_sub(E150_STONE_ROOM_DISCOUNT),
        base_reed,
    )
}

/// Grant a temporary round-only worker to `seat` in `PublicState` (Issue #3083:
/// Wave 1b shared mechanism for A022/B022/D022).
///
/// Temporary workers are intentionally excluded from `work_quota`,
/// `player.family`, harvest feeding, and family-size scoring.
pub fn grant_temporary_worker_to_seat(
    public: &mut crate::model::PublicState,
    seat: usize,
    source_card_id: impl Into<String>,
    return_policy: TemporaryWorkerReturnPolicy,
) {
    public
        .temporary_workers
        .entry(seat)
        .or_default()
        .push((source_card_id.into(), return_policy));
}

/// Number of unplaced temporary workers currently granted to `seat` this round.
pub fn seat_temporary_workers_remaining(public: &crate::model::PublicState, seat: usize) -> usize {
    public
        .temporary_workers
        .get(&seat)
        .map(Vec::len)
        .unwrap_or(0)
}

/// Total placeable workers remaining for `seat` this round: remaining regular
/// family members plus any unplaced temporary workers.
pub fn seat_total_placeable_workers(public: &crate::model::PublicState, seat: usize) -> usize {
    let regular_rem = public
        .work_quota
        .get(seat)
        .copied()
        .unwrap_or(0)
        .saturating_sub(public.workers_placed.get(seat).copied().unwrap_or(0));
    usize::from(regular_rem) + seat_temporary_workers_remaining(public, seat)
}

/// Consume the next worker kind for `seat` in standard placement order:
/// regular family members first, then temporary workers in FIFO order.
/// Returns `None` if neither regular nor temporary workers remain.
pub fn take_next_seat_worker_kind(
    public: &mut crate::model::PublicState,
    seat: usize,
) -> Option<WorkerTokenKind> {
    let quota = public.work_quota.get(seat).copied().unwrap_or(0);
    let placed = public.workers_placed.get(seat).copied().unwrap_or(0);
    if placed < quota {
        return Some(WorkerTokenKind::RegularFamily);
    }
    let list = public.temporary_workers.get_mut(&seat)?;
    if list.is_empty() {
        return None;
    }
    let (source_card_id, return_policy) = list.remove(0);
    if list.is_empty() {
        public.temporary_workers.remove(&seat);
    }
    Some(WorkerTokenKind::Temporary {
        source_card_id,
        return_policy,
    })
}

/// Family headcount for harvest feeding and end-game scoring — strictly
/// excludes temporary workers.
pub fn seat_family_count_for_feeding(public: &crate::model::PublicState, seat: usize) -> u8 {
    public.players.get(seat).map(|p| p.family).unwrap_or(0)
}

/// Clear all temporary round-only workers at round end, partitioning them into
/// those returning to supply (e.g. A022/D022) and those permanently removed
/// from the game (e.g. B022).
pub fn return_round_temporary_workers(
    public: &mut crate::model::PublicState,
) -> ReturningHomeSummary {
    let mut summary = ReturningHomeSummary::default();
    let drained = std::mem::take(&mut public.temporary_workers);
    for (seat, grants) in drained {
        for (source_card_id, return_policy) in grants {
            match return_policy {
                TemporaryWorkerReturnPolicy::ReturnToSupply => {
                    summary.temp_returned_to_supply.push((seat, source_card_id));
                }
                TemporaryWorkerReturnPolicy::RemoveFromGame => {
                    summary.temp_removed_from_game.push((seat, source_card_id));
                }
            }
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharing_permission_is_per_placement_and_return_home_clears_occupancy() {
        let mut ledger = SpaceOccupancyLedger::new();
        let space = Space::Forest;
        assert!(ledger.can_place_worker(space, false));
        for player in [0, 1, 0] {
            assert!(ledger.can_place_worker(space, true));
            ledger
                .place_worker(space, player, WorkerTokenKind::RegularFamily, true)
                .unwrap();
            assert!(!ledger.can_place_worker(space, false));
            assert!(ledger
                .place_worker(space, player, WorkerTokenKind::RegularFamily, false)
                .is_err());
        }
        let placements: Vec<_> = ledger
            .occupants_of(space)
            .iter()
            .map(|token| (token.player, token.ignored_occupancy))
            .collect();
        assert_eq!(placements, [(0, false), (1, true), (0, true)]);
        let summary = ledger.return_all_workers_home();
        assert_eq!(summary.regular_returned, BTreeMap::from([(0, 2), (1, 1)]));
        assert!(ledger.can_place_worker(space, false));
    }

    #[test]
    fn multi_occupant_ledger_blocks_normal_collision_and_allows_co_occupancy() {
        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::Forest, 0, WorkerTokenKind::RegularFamily, false)
            .expect("first placement succeeds");

        let err = ledger
            .place_worker(Space::Forest, 1, WorkerTokenKind::RegularFamily, false)
            .expect_err("normal collision must fail");
        assert!(err.contains("already occupied"));

        ledger
            .place_worker(
                Space::Forest,
                1,
                WorkerTokenKind::Temporary {
                    source_card_id: "B022".to_string(),
                    return_policy: TemporaryWorkerReturnPolicy::RemoveFromGame,
                },
                true,
            )
            .expect("co-occupancy allowed");

        assert_eq!(ledger.occupant_count(Space::Forest), 2);
        assert!(ledger.occupants_of(Space::Forest)[1].ignored_occupancy);

        let summary = ledger.return_all_workers_home();
        assert_eq!(summary.regular_returned.get(&0), Some(&1));
        assert_eq!(
            summary.temp_removed_from_game,
            vec![(1, "B022".to_string())]
        );
        assert!(!ledger.is_occupied(Space::Forest));
    }

    #[test]
    fn temporary_workers_are_excluded_from_feeding_and_scoring_family_count() {
        let mut pool = PlayerWorkerPool::new(2);
        pool.grant_temporary_worker("A022", TemporaryWorkerReturnPolicy::ReturnToSupply);
        assert_eq!(pool.family_count_for_feeding_and_scoring(), 2);
        assert_eq!(pool.remaining_placeable_workers(), 3);

        let t = pool.take_next_worker(true).expect("take temp worker");
        assert!(matches!(t, WorkerTokenKind::Temporary { .. }));
        assert_eq!(pool.remaining_placeable_workers(), 2);
    }

    #[test]
    fn turn_scheduler_handles_preemptive_consecutive_and_all_deferred_without_deadlock() {
        let mut sched = WorkPhaseTurnScheduler::new(3, 0).expect("valid 3p scheduler");
        sched.register_exception(2, TurnOrderException::PreemptiveFirst);
        sched.register_exception(0, TurnOrderException::ConsecutiveInTurn);
        sched.register_exception(0, TurnOrderException::DeferredSkip);
        sched.register_exception(1, TurnOrderException::DeferredSkip);
        sched.register_exception(2, TurnOrderException::DeferredSkip);

        let mut remaining = vec![2usize, 2, 2];
        let mut order = Vec::new();
        let mut steps = 0usize;
        while let Some(seat) = sched.next_actor(&remaining) {
            assert!(steps < 20, "scheduler must never deadlock");
            steps += 1;
            remaining[seat] -= 1;
            order.push(seat);
        }

        // First actor must be preemptive seat 2, total placements = 6
        assert_eq!(order[0], 2);
        assert_eq!(order.len(), 6);
        assert_eq!(remaining, vec![0, 0, 0]);

        let json = serde_json::to_string(&sched).expect("serialize scheduler");
        let parsed: WorkPhaseTurnScheduler = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, sched);
    }

    #[test]
    fn turn_scheduler_post_all_placement_runs_after_normal_round_ends() {
        // E125-style: seat 2 registers a post-all-placement exception and receives
        // one extra turn only after every seat has placed all its normal workers.
        let mut sched = WorkPhaseTurnScheduler::new(3, 0).expect("valid 3p scheduler");
        sched.register_exception(2, TurnOrderException::PostAllPlacement);

        let mut remaining = vec![2usize, 2, 2];
        let mut order = Vec::new();
        while let Some(seat) = sched.next_actor(&remaining) {
            // Post-all placements are extra turns beyond remaining_workers;
            // do not decrement when the seat has no normal workers left.
            if remaining[seat] > 0 {
                remaining[seat] -= 1;
            }
            order.push(seat);
        }

        // Normal round runs in start-player order 0,1,2,0,1,2, then the post-all
        // extra placement for seat 2 comes last — never interleaved mid-round.
        assert_eq!(order, vec![0, 1, 2, 0, 1, 2, 2]);
        assert_eq!(remaining, vec![0, 0, 0]);

        // A second post-all registration for the same seat yields a second extra turn.
        let mut sched2 = WorkPhaseTurnScheduler::new(2, 0).expect("valid 2p scheduler");
        sched2.register_exception(1, TurnOrderException::PostAllPlacement);
        sched2.register_exception(1, TurnOrderException::PostAllPlacement);

        let mut remaining2 = vec![1usize, 1];
        let mut order2 = Vec::new();
        while let Some(seat) = sched2.next_actor(&remaining2) {
            if remaining2[seat] > 0 {
                remaining2[seat] -= 1;
            }
            order2.push(seat);
        }
        assert_eq!(order2, vec![0, 1, 1, 1]);
        assert_eq!(remaining2, vec![0, 0]);
    }

    #[test]
    fn public_state_temporary_workers_lifecycle_order_return_and_feeding() {
        let game = crate::model::Game::new(crate::model::Config {
            players: 2,
            seed: 22,
            ..crate::model::Config::default()
        });
        let mut public = game.public;

        // Grant A022 (ReturnToSupply) to seat 0 and B022 (RemoveFromGame) to seat 1.
        grant_temporary_worker_to_seat(
            &mut public,
            0,
            "A022",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
        grant_temporary_worker_to_seat(
            &mut public,
            1,
            "B022",
            TemporaryWorkerReturnPolicy::RemoveFromGame,
        );

        // Feeding and family-size scoring strictly exclude temporary workers.
        assert_eq!(seat_family_count_for_feeding(&public, 0), 2);
        assert_eq!(seat_family_count_for_feeding(&public, 1), 2);
        assert_eq!(public.work_quota, vec![2, 2]);
        assert_eq!(seat_total_placeable_workers(&public, 0), 3);
        assert_eq!(seat_temporary_workers_remaining(&public, 0), 1);

        // Placement order: regular workers first, then temporary worker.
        assert_eq!(
            take_next_seat_worker_kind(&mut public, 0),
            Some(WorkerTokenKind::RegularFamily)
        );
        public.workers_placed[0] = 2;
        assert_eq!(
            take_next_seat_worker_kind(&mut public, 0),
            Some(WorkerTokenKind::Temporary {
                source_card_id: "A022".to_string(),
                return_policy: TemporaryWorkerReturnPolicy::ReturnToSupply,
            })
        );
        assert_eq!(seat_temporary_workers_remaining(&public, 0), 0);
        assert_eq!(take_next_seat_worker_kind(&mut public, 0), None);

        // Re-grant A022 to test round-end return partitioning alongside B022.
        grant_temporary_worker_to_seat(
            &mut public,
            0,
            "A022",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
        let summary = return_round_temporary_workers(&mut public);
        assert_eq!(
            summary.temp_returned_to_supply,
            vec![(0, "A022".to_string())]
        );
        assert_eq!(
            summary.temp_removed_from_game,
            vec![(1, "B022".to_string())]
        );
        assert!(public.temporary_workers.is_empty());
    }
}
