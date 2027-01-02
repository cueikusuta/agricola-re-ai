//! Returning-Home Phase & Round-End Common Foundation (Issues #633 & #685).
//!
//! Provides the shared engine stages, read-only round/worker/card-play context,
//! deterministic simultaneous effect ordering, and interruptible execution
//! primitives (optional payment, choice/suspend-resume, grant to other players,
//! extra actions, and workerless space usage) required by the 14 target cards:
//! A029, A035, A053, A100, A141, B139, C097, C155, D010, D018, D052, D079,
//! D102, and D107.
//!
//! Individual card definitions are deliberately excluded from this module; this
//! module establishes the engine-level contracts and capability primitives.

use crate::cards::CardEffect;
use crate::model::{Animal, Crop, Game, Good, Player, PublicState, Space, Tile, HARVEST_ROUNDS};
use crate::pending::{Continuation, PendingDecision, PendingKind, Transition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The 5 ordered lifecycle stages spanning the returning-home phase and round end.
///
/// Engine execution order per round:
/// 1. Work phase ends (`workers_placed == work_quota`)
/// 2. `ReturningHomeStart` (workers still occupy spaces; `workers_returned == false`)
/// 3. `WorkerReturning` (per returning person, including newborns; ends by marking `workers_returned = true`)
/// 4. `DuringReturningHome` (during returning home, pre-harvest)
/// 5. `AfterReturningHome` (immediately after returning home, strictly BEFORE harvest)
/// 6. Harvest (field phase -> feeding -> breeding, on harvest rounds only)
/// 7. `RoundEnd` (post-harvest on harvest rounds; post-`AfterReturningHome` on non-harvest rounds)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturningHomeStage {
    /// 帰宅開始: start of returning-home phase before workers leave spaces.
    ReturningHomeStart,
    /// 人物帰還: per-worker return step (adults and newborns).
    WorkerReturning,
    /// 帰宅中: during the returning-home phase after workers have returned.
    DuringReturningHome,
    /// 帰宅直後: immediately after returning home, strictly before harvest.
    AfterReturningHome,
    /// 特定ラウンド終了: end of round, after harvest on harvest rounds.
    RoundEnd,
}

impl ReturningHomeStage {
    /// Canonical stage sequence for a single round.
    pub const ALL: [Self; 5] = [
        Self::ReturningHomeStart,
        Self::WorkerReturning,
        Self::DuringReturningHome,
        Self::AfterReturningHome,
        Self::RoundEnd,
    ];

    /// Pre-harvest returning-home stages (executed before harvest/feeding/breeding).
    pub const PRE_HARVEST: [Self; 4] = [
        Self::ReturningHomeStart,
        Self::WorkerReturning,
        Self::DuringReturningHome,
        Self::AfterReturningHome,
    ];

    /// Whether this stage runs strictly before harvest on harvest rounds.
    pub fn is_pre_harvest(self) -> bool {
        !matches!(self, Self::RoundEnd)
    }
}

/// Record of a single person (adult worker or newborn) returning home from a space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerPlacementRecord {
    /// Owning player index.
    pub owner: usize,
    /// Action space the person was placed on (or born on).
    pub space: Space,
    /// 1-based placement ordinal for adult workers; `0` for newborns born this round.
    pub placement_ordinal: u8,
    /// Whether this returning person is a newborn (新生児) born in the current round.
    #[serde(default)]
    pub is_newborn: bool,
    /// Whether `space` is an accumulation action space (goods OR animal market).
    #[serde(default)]
    pub is_accumulation_space: bool,
    /// Whether `space` is one of the 14 Round 1–14 action space cards.
    #[serde(default)]
    pub is_round_space_card: bool,
    /// placement.newborn@1 — per-placement newborn attribution: how many
    /// newborns (新生児) the adult worker's placement action created on this
    /// placement. `0` for `is_newborn` pseudo-records (their birth is counted
    /// on the adult placement that produced them). Skipped when zero so
    /// pre-attribution saves and at-least-one-worker games stay byte-identical;
    /// kept out of `PublicStateHashMaterialV5` and bound through the save
    /// integrity stamp + logged-action replay instead (see
    /// `Game::load_json`).
    #[serde(default, skip_serializing_if = "newborns_created_is_zero")]
    pub newborns_created: u8,
}

fn newborns_created_is_zero(value: &u8) -> bool {
    *value == 0
}

/// Per-round public ledger tracking worker origins, newborn returns, work-phase
/// resource gains, completed home stages, and per-stage activation counters.
///
/// Stored on `PublicState` with `#[serde(default, skip_serializing_if = "ReturningHomeRoundLedger::is_empty")]`
/// and excluded from `PublicStateHashMaterialV5` so `LOG_VERSION=5` `state_hash`
/// values stay byte-identical while saves and `Observation` carry full fidelity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningHomeRoundLedger {
    /// Chronological list of workers (and newborns) placed during the current work phase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placements: Vec<WorkerPlacementRecord>,
    /// Per-player positive resource gains accumulated during the current work phase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub work_phase_gains: Vec<BTreeMap<Good, u32>>,
    /// True once the real worker-return step has executed for the current round.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub workers_returned: bool,
    /// Stages that have already completed in the current round (prevents double application
    /// across preview/resume boundaries).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub completed_stages: Vec<ReturningHomeStage>,
    /// Per-round activation count keyed by `"card_id:stage"` (e.g. A100 once-per-round cap).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stage_uses: BTreeMap<String, u32>,
    /// Extra actions granted during returning home / round end (observable for UI/tests).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_extra_actions: Vec<(usize, ExtraHomeAction)>,
}

impl ReturningHomeRoundLedger {
    /// Returns true when no per-round returning-home state has been recorded.
    pub fn is_empty(&self) -> bool {
        self.placements.is_empty()
            && self.work_phase_gains.iter().all(BTreeMap::is_empty)
            && !self.workers_returned
            && self.completed_stages.is_empty()
            && self.stage_uses.is_empty()
            && self.granted_extra_actions.is_empty()
    }

    /// Reset all per-round tracking at the start of a new round.
    pub fn reset_for_new_round(&mut self) {
        self.placements.clear();
        self.work_phase_gains.clear();
        self.workers_returned = false;
        self.completed_stages.clear();
        self.stage_uses.clear();
        self.granted_extra_actions.clear();
    }

    /// Record an adult worker placement on `space`.
    pub fn record_worker_placement(
        &mut self,
        owner: usize,
        space: Space,
        placement_ordinal: u8,
        players: usize,
        card_mode: bool,
    ) {
        self.placements.push(WorkerPlacementRecord {
            owner,
            space,
            placement_ordinal,
            is_newborn: false,
            is_accumulation_space: is_any_accumulation_space(space, players, card_mode),
            is_round_space_card: is_round_action_space_card(space),
            newborns_created: 0,
        });
    }

    /// Record a newborn (新生児) born on `space` during the current round.
    pub fn record_newborn_placement(&mut self, owner: usize, space: Space) {
        self.placements.push(WorkerPlacementRecord {
            owner,
            space,
            placement_ordinal: 0,
            is_newborn: true,
            is_accumulation_space: false,
            is_round_space_card: is_round_action_space_card(space),
            newborns_created: 0,
        });
    }

    /// placement.newborn@1 — the single update funnel for per-placement
    /// newborn attribution. Attributes `count` newborns (新生児) created by
    /// the owner's placement action at `space` ("which placement's action
    /// added how many newborns") to that placement's
    /// [`WorkerPlacementRecord`], and records each newborn as a returning
    /// person alongside, so both representations move in lock-step.
    ///
    /// Every placement-finalization path funnels here: the work-phase commit
    /// (`Game::record_work_phase_commit`, covering every worker-placement
    /// commit site) and the late-birth resume path
    /// (`crate::model::pending_resume`) where a placement already committed
    /// produces a newborn afterwards. Attribution lands on the owner's most
    /// recent committed placement at `space` — the placement whose action is
    /// finalizing; actions serialize, so no later placement at the same space
    /// can exist yet. A `count` of zero is a no-op; births without a matching
    /// adult placement still record the returning newborns (existing
    /// behaviour) but have nothing to attribute to.
    pub fn attribute_newborns_to_placement(&mut self, owner: usize, space: Space, count: u8) {
        if count == 0 {
            return;
        }
        if let Some(record) = self
            .placements
            .iter_mut()
            .rev()
            .find(|rec| rec.owner == owner && rec.space == space && !rec.is_newborn)
        {
            record.newborns_created = record.newborns_created.saturating_add(count);
        }
        for _ in 0..count {
            self.record_newborn_placement(owner, space);
        }
    }

    /// Attribute births from the actual second action of an Archway adult.
    /// Its historical placement ordinal stays on Archway; the newborn
    /// returns from the destination where it was actually created.
    fn attribute_archway_newborns(&mut self, owner: usize, target: Space, count: u8) {
        if count == 0 {
            return;
        }
        if let Some(record) = self
            .placements
            .iter_mut()
            .rev()
            .find(|rec| rec.owner == owner && rec.space == Space::Archway && !rec.is_newborn)
        {
            record.newborns_created = record.newborns_created.saturating_add(count);
        }
        for _ in 0..count {
            self.record_newborn_placement(owner, target);
        }
    }

    /// Accumulate positive supply deltas gained by `player` during a work-phase action.
    ///
    /// Deltas are **net** per action (`after - before`, only when `after > before`),
    /// not gross gains: a good gained and consumed within the same action is not
    /// counted. `A053` Claypipe needs the gross amount and reads
    /// [`ReturningHomeContext::work_phase_building_resources_gained`] instead.
    pub fn record_supply_delta(&mut self, player: usize, before: &Player, after: &Player) {
        if self.work_phase_gains.len() <= player {
            self.work_phase_gains.resize_with(player + 1, BTreeMap::new);
        }
        let gains = &mut self.work_phase_gains[player];
        for good in ALL_GOODS {
            let b = before.supply.get(good);
            let a = after.supply.get(good);
            if a > b {
                *gains.entry(good).or_default() += a - b;
            }
        }
    }

    /// Whether `stage` has already completed in the current round.
    pub fn is_stage_completed(&self, stage: ReturningHomeStage) -> bool {
        self.completed_stages.contains(&stage)
    }

    /// Mark `stage` completed (idempotent).
    pub fn mark_stage_completed(&mut self, stage: ReturningHomeStage) {
        if !self.completed_stages.contains(&stage) {
            self.completed_stages.push(stage);
        }
    }

    /// Key for per-round stage activation tracking.
    pub fn stage_use_key(card_id: &str, stage: ReturningHomeStage) -> String {
        format!("{card_id}:{stage:?}")
    }

    /// Number of times `card_id` has activated at `stage` this round.
    pub fn stage_use_count(&self, card_id: &str, stage: ReturningHomeStage) -> u32 {
        let key = Self::stage_use_key(card_id, stage);
        self.stage_uses.get(&key).copied().unwrap_or(0)
    }

    /// Increment activation count for `card_id` at `stage` this round.
    pub fn increment_stage_use(&mut self, card_id: &str, stage: ReturningHomeStage) -> u32 {
        let key = Self::stage_use_key(card_id, stage);
        let entry = self.stage_uses.entry(key).or_default();
        *entry += 1;
        *entry
    }
}

/// All goods tracked in `Supply`.
pub const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Grain,
    Good::Vegetable,
    Good::Food,
];

/// Building resources (wood, clay, reed, stone) — counted for A053 Claypipe by
/// `Supply::set` while the work-phase count is open.
pub const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Returns true iff `space` is one of the 14 Round 1–14 action space cards
/// (excludes base board spaces, multiplayer extension spaces, and Lessons).
pub fn is_round_action_space_card(space: Space) -> bool {
    matches!(
        space,
        Space::MajorImprovement
            | Space::Fencing
            | Space::GrainUtilization
            | Space::SheepMarket
            | Space::FamilyGrowthWithRoom
            | Space::HouseRedevelopment
            | Space::WesternQuarry
            | Space::VegetableSeeds
            | Space::PigMarket
            | Space::CattleMarket
            | Space::EasternQuarry
            | Space::FamilyGrowthNoRoom
            | Space::Cultivation
            | Space::FarmRedevelopment
    )
}

/// Returns true iff `space` is ANY accumulation action space — covering both
/// goods accumulation spaces AND animal market accumulation spaces
/// (`SheepMarket`, `PigMarket`, `CattleMarket`).
///
/// In card mode (`card_mode == true`), `MeetingPlace` does NOT accumulate food
/// and therefore returns `false`.
pub fn is_any_accumulation_space(space: Space, players: usize, card_mode: bool) -> bool {
    if matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) {
        return true;
    }
    if card_mode && space == Space::MeetingPlace {
        return false;
    }
    space.accumulation_for(players).is_some()
}

/// Scope selector for counting wood remaining on the game board (B139 Forest Scientist).
///
/// B139's spec remains `needs_resolution` regarding whether future round-space wood
/// reservations or card-based wood spaces count; exposing an explicit scope enum lets
/// tests and future card wiring query both interpretations cleanly without guessing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardWoodScope {
    /// Only main/extension board wood accumulation spaces (`Forest`, `Copse`, `Grove`).
    ActionSpacesOnly,
    /// Board wood accumulation spaces plus any scheduled wood deliveries on future round spaces.
    ActionSpacesAndFutureRoundDeliveries,
}

/// Read-only query context available to returning-home and round-end effects.
#[derive(Clone, Copy, Debug)]
pub struct ReturningHomeContext<'a> {
    pub public: &'a PublicState,
    pub players: usize,
    pub card_mode: bool,
    pub stage: ReturningHomeStage,
    pub current_worker: Option<&'a WorkerPlacementRecord>,
}

impl<'a> ReturningHomeContext<'a> {
    /// Construct a read-only context from a `Game` at `stage`.
    pub fn from_game(
        game: &'a Game,
        stage: ReturningHomeStage,
        worker_index: Option<usize>,
    ) -> Self {
        let current_worker =
            worker_index.and_then(|idx| game.public.returning_home.placements.get(idx));
        Self {
            public: &game.public,
            players: game.config.players,
            card_mode: game.card_set.enabled(),
            stage,
            current_worker,
        }
    }

    /// Current round number (1..=14).
    pub fn round(&self) -> u8 {
        self.public.round
    }

    /// Whether the current round is a harvest round (4, 7, 9, 11, 13, 14).
    pub fn is_harvest_round(&self) -> bool {
        HARVEST_ROUNDS.contains(&self.public.round)
    }

    /// Whether the current round is in `rounds`.
    pub fn round_in(&self, rounds: &[u8]) -> bool {
        rounds.contains(&self.public.round)
    }

    /// Whether the real worker-return step has completed in this round.
    pub fn workers_have_returned(&self) -> bool {
        self.public.returning_home.workers_returned
    }

    /// All worker/newborn placement records owned by `player` this round.
    pub fn workers_returned_by(&self, player: usize) -> Vec<&'a WorkerPlacementRecord> {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| rec.owner == player)
            .collect()
    }

    /// D051 moves the actual adult before the return-home boundary. Keep
    /// placement origins for newborn attribution and historical use, but
    /// return-space predicates observe the actual moved person's destination.
    fn returned_space(&self, rec: &WorkerPlacementRecord) -> Space {
        if rec.is_newborn || rec.space != Space::Archway {
            return rec.space;
        }
        let actual = self
            .public
            .returning_home
            .placements
            .iter()
            .rev()
            .find(|other| {
                !other.is_newborn && other.owner == rec.owner && other.space == Space::Archway
            });
        if !actual.is_some_and(|other| std::ptr::eq(other, rec)) {
            return rec.space;
        }
        self.public
            .round_placement_history
            .records
            .iter()
            .rev()
            .find_map(|record| {
                if record.player == rec.owner && record.space == Space::Archway {
                    if let crate::worker_relocation::PlacementStatus::Relocated { target } =
                        record.status
                    {
                        return Some(target);
                    }
                }
                None
            })
            .unwrap_or(rec.space)
    }

    /// Number of people (adults or newborns) owned by `player` returning from `space`.
    pub fn workers_returned_from_space(&self, player: usize, space: Space) -> usize {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| rec.owner == player && self.returned_space(rec) == space)
            .count()
    }

    /// placement.newborn@1 — newborns (新生児) attributed to `player`'s
    /// placements at `space` this round: how many newborns each placement's
    /// action created there
    /// ([`WorkerPlacementRecord::newborns_created`], funnelled through
    /// [`ReturningHomeRoundLedger::attribute_newborns_to_placement`]). This is
    /// the "simultaneously returned newborns" count for A035 水泳教室's
    /// returning-home gain (spec case `A035-normal`: two newborns on the
    /// Fishing space grant 2 × 2 = 4 bonus points).
    pub fn placement_newborns_at(&self, player: usize, space: Space) -> usize {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| rec.owner == player && !rec.is_newborn && rec.space == space)
            .map(|rec| usize::from(rec.newborns_created))
            .sum()
    }

    /// Whether ANY player had a person return from `space` this round.
    pub fn any_worker_returned_from_space(&self, space: Space) -> bool {
        self.public
            .returning_home
            .placements
            .iter()
            .any(|rec| self.returned_space(rec) == space)
    }

    /// Lookout Revised Edition rules p. 11 calls both board spaces "Lessons".
    /// Count all players' returned people, not workerless occupation plays.
    pub(crate) fn night_school_lessons_are_clear(&self) -> bool {
        self.players == 4
            && self.workers_have_returned()
            && ![Space::Lessons, Space::ExtraLessons]
                .into_iter()
                .any(|space| self.any_worker_returned_from_space(space))
    }

    /// Number of people owned by `player` returning from ANY accumulation action space
    /// (both goods and animal market accumulation spaces; A100 Curator).
    pub fn workers_returned_from_accumulation_spaces(&self, player: usize) -> usize {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| {
                rec.owner == player
                    && !rec.is_newborn
                    && is_any_accumulation_space(
                        self.returned_space(rec),
                        self.players,
                        self.card_mode,
                    )
            })
            .count()
    }

    /// Number of newborns (新生児) owned by `player` returning home this round.
    pub fn newborns_returned_by(&self, player: usize) -> usize {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| rec.owner == player && rec.is_newborn)
            .count()
    }

    /// Whether `player` has at least one newborn returning home this round.
    pub fn has_newborn_returned(&self, player: usize) -> bool {
        self.newborns_returned_by(player) > 0
    }

    /// Whether `space` was occupied during this round's work phase.
    pub fn is_space_occupied(&self, space: Space) -> bool {
        self.public.used.contains(&space)
    }

    /// Number of distinct occupied Round 1–14 action space cards (any player,
    /// 1 per occupied card; excludes base/extension spaces and Lessons).
    /// Used by C155 Food Distributor at `ReturningHomeStart`.
    pub fn occupied_round_action_space_card_count(&self) -> usize {
        self.public
            .used
            .iter()
            .filter(|&&space| is_round_action_space_card(space))
            .count()
    }

    /// Total wood remaining on the board under `scope` (B139 Forest Scientist).
    pub fn board_wood_total(&self, scope: BoardWoodScope) -> u32 {
        let mut total: u32 = [Space::Forest, Space::Copse, Space::Grove]
            .iter()
            .map(|space| self.public.accumulations.get(space).copied().unwrap_or(0))
            .sum();
        if scope == BoardWoodScope::ActionSpacesAndFutureRoundDeliveries {
            for player in &self.public.players {
                for (&delivery_round, entries) in &player.round_space_deliveries {
                    if delivery_round > self.public.round {
                        for entry in entries {
                            if let crate::model::RoundSpacePayload::Good {
                                good: Good::Wood,
                                amount,
                            } = entry.payload
                            {
                                total += amount;
                            }
                        }
                    }
                }
            }
        }
        total
    }

    /// Whether there is zero wood on the board under `scope` (B139 Forest Scientist).
    pub fn is_board_wood_empty(&self, scope: BoardWoodScope) -> bool {
        self.board_wood_total(scope) == 0
    }

    /// Amount of `good` gained by `player` during the current round's work phase.
    pub fn work_phase_good_gained(&self, player: usize, good: Good) -> u32 {
        self.public
            .returning_home
            .work_phase_gains
            .get(player)
            .and_then(|m| m.get(&good).copied())
            .unwrap_or(0)
    }

    /// Total building resources (Wood + Clay + Reed + Stone) gained by `player`
    /// during the current round's work phase, spent or not (A053 Claypipe).
    pub fn work_phase_building_resources_gained(&self, player: usize) -> u32 {
        self.public
            .players
            .get(player)
            .map_or(0, |p| p.supply.work_phase_building_resources_gained())
    }

    /// Whether `player`'s supply of `lhs` is strictly greater than `rhs` (D052 Rolling Pin).
    pub fn supply_exceeds(&self, player: usize, lhs: Good, rhs: Good) -> bool {
        self.public
            .players
            .get(player)
            .is_some_and(|p| p.supply.get(lhs) > p.supply.get(rhs))
    }

    /// Whether `player` has strictly more rooms than family members (D010 Stork's Nest).
    pub fn rooms_exceed_family(&self, player: usize) -> bool {
        self.public
            .players
            .get(player)
            .is_some_and(|p| p.rooms() > p.family as usize)
    }

    /// Number of fields currently planted with vegetables for `player` (D079 Carrot Museum).
    pub fn vegetable_field_count(&self, player: usize) -> usize {
        self.public.players.get(player).map_or(0, |p| {
            p.farm
                .iter()
                .filter(|c| {
                    matches!(
                        c.tile,
                        Tile::Field {
                            crop: Some(Crop::Vegetable),
                            remaining,
                        } if remaining > 0
                    )
                })
                .count()
        })
    }

    /// Vegetables in `player`'s personal supply (D079 Carrot Museum).
    pub fn vegetable_in_supply(&self, player: usize) -> u32 {
        self.public
            .players
            .get(player)
            .map_or(0, |p| p.supply.get(Good::Vegetable))
    }

    /// Total built stables on `player`'s farmyard (D102 Sample Stable Maker).
    pub fn stable_count(&self, player: usize) -> usize {
        self.public
            .players
            .get(player)
            .map_or(0, Player::occupied_stables)
    }

    /// Whether `player` has at least one built stable with no animal directly on it.
    pub fn has_empty_stable(&self, player: usize) -> bool {
        self.public
            .players
            .get(player)
            .is_some_and(|p| p.farm.iter().any(|c| c.stable && c.stable_animal.is_none()))
    }

    /// Round in which `player` played `card_id`, if recorded.
    pub fn card_play_round(&self, player: usize, card_id: &str) -> Option<u8> {
        self.public
            .players
            .get(player)
            .and_then(|p| p.card_play_rounds.get(card_id).copied())
    }

    /// Whether `player` played `card_id` during the current round (C155 Food Distributor).
    pub fn card_played_this_round(&self, player: usize, card_id: &str) -> bool {
        self.card_play_round(player, card_id) == Some(self.public.round)
    }

    /// Number of times `card_id` has activated at `stage` in the current round.
    pub fn stage_use_count(&self, card_id: &str, stage: ReturningHomeStage) -> u32 {
        self.public.returning_home.stage_use_count(card_id, stage)
    }
}

/// Recipient selector for granting goods to other players (e.g. C097 Seed Researcher).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OtherPlayerFilter {
    /// Every player other than the effect owner, in clockwise seat order from `start_player`.
    AllOthers,
    /// Explicit set of recipient player indices (excluding owner if present).
    SpecificPlayers { players: Vec<usize> },
    /// Other players who had at least one worker on any of `spaces` this round.
    OwnersWhoUsedSpaces { spaces: Vec<Space> },
}

/// Extra action granted during returning home / round end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExtraHomeAction {
    /// Family growth (e.g. D010 Stork's Nest). Checks room capacity when `requires_room == true`.
    FamilyGrowth { requires_room: bool },
    /// Grants a minor improvement play action (e.g. D102 Sample Stable Maker).
    PlayMinorImprovement,
    /// Plows `cell` on the owner's farmyard.
    PlowField { cell: usize },
    /// Returns the built stable at `cell` to supply and grants `gain_goods` (D102).
    ReturnStable {
        cell: usize,
        gain_goods: BTreeMap<Good, u32>,
    },
    /// A084 穀物飼料 / C084 ライ麦飼料: pay `grain` (own field grain allowed only
    /// for A084) to breed exactly `animal`.
    SpecialBreed {
        animal: Animal,
        grain: u32,
        allow_field_grain: bool,
    },
    /// A058 アスパラガスナイフ / A070 掘り取り機: take 1 vegetable from the
    /// planted vegetable field at `cell` (the option's `gain_goods` /
    /// `gain_points` carry the printed reward). Appended at the enum tail so
    /// existing tagged payloads stay byte-identical.
    TakeFieldVegetable { cell: usize },
}

/// Concrete effect of using an action space without placing a worker (D018 Steam Plow).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkerlessSpaceEffect {
    /// Use `Farmland` without a worker to plow `cell`.
    PlowField { cell: usize },
    /// Collect goods from a space without placing a worker.
    GainGoods { goods: BTreeMap<Good, u32> },
}

/// One selectable option in a `ReturningHomeOp::Choice` decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningHomeChoiceOption {
    pub label: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cost: BTreeMap<Good, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gain_goods: BTreeMap<Good, u32>,
    #[serde(default)]
    pub gain_points: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_action: Option<ExtraHomeAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workerless_space: Option<(Space, WorkerlessSpaceEffect)>,
    /// D107: discard clay from the supply and every card-storage container,
    /// not only the personal-supply amount frozen in `cost`.
    #[serde(default)]
    pub discard_all_clay: bool,
}

/// Execution primitive executed by the returning-home / round-end foundation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ReturningHomeOp {
    /// Unconditional goods and/or bonus points grant.
    Gain {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        goods: BTreeMap<Good, u32>,
        #[serde(default)]
        points: i32,
    },
    /// Mandatory grant if an owner's condition holds at resolution time.
    GainIf {
        condition: ReturningHomeGainCondition,
        good: Good,
        amount: u32,
    },
    /// Optional payment pausing with a `PendingDecision` (Accept / Decline).
    OptionalPayment {
        cost: BTreeMap<Good, u32>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        gain_goods: BTreeMap<Good, u32>,
        #[serde(default)]
        gain_points: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grant_to_others: Option<(OtherPlayerFilter, Good, u32)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        extra_action: Option<ExtraHomeAction>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workerless_space: Option<(Space, WorkerlessSpaceEffect)>,
    },
    /// The owner supplies the normal action detail on acceptance.
    CopyRoundSpace { space: Space },
    /// A152: an occupation selected from the owner's hand, not a Lessons use.
    NightSchoolOccupation {
        food_cost: u32,
        choices: Vec<NightSchoolOccupationChoice>,
    },
    /// Multi-option choice pausing with a `PendingDecision` (`ChooseOption(idx)` or `Decline`).
    Choice {
        options: Vec<ReturningHomeChoiceOption>,
        #[serde(default)]
        allow_decline: bool,
    },
    /// Grant goods to other players in deterministic clockwise seat order.
    GrantToOthers {
        recipient_filter: OtherPlayerFilter,
        good: Good,
        amount: u32,
    },
    /// Execute an extra action immediately for the owner.
    ExtraAction { action: ExtraHomeAction },
    /// Use an action space without placing a worker (does not touch `used` or `workers_placed`).
    WorkerlessSpaceUse {
        space: Space,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        cost: BTreeMap<Good, u32>,
        effect: WorkerlessSpaceEffect,
    },
    /// A035 水泳教室 (Swimming Class): `points_per_newborn` bonus points per
    /// newborn (新生児) attributed to the owner's placements at `space` this
    /// round (placement.newborn@1). Resolved at execution so the count
    /// observes the committed placement ledger (spec case `A035-normal`:
    /// two newborns on the Fishing space grant 2 × 2 = 4 bonus points; a
    /// placement with zero attributed newborns grants nothing, matching the
    /// spec case `A035-not-triggered`). Appended at the enum tail so
    /// existing `op`-tagged serde payloads stay byte-identical.
    GainPointsPerNewbornFromSpace {
        space: Space,
        points_per_newborn: i32,
    },
    /// D018 蒸気鋤: pay `cost` to use Farmland without placing a person. The
    /// owner supplies the ordinary Farmland detail when accepting.
    PaidFarmlandUse { cost: BTreeMap<Good, u32> },
    /// D051 Archway (Issue #3724): the person standing on Archway may
    /// move onto one of the currently unoccupied action spaces just
    /// before the returning-home phase. The effect owner is the D051
    /// card owner; the occupant (ScheduledHomeEffect owner of the
    /// pause) is the player deciding/moving. Declining leaves the
    /// worker on Archway. Appended at the enum tail so existing
    /// `op`-tagged serde payloads stay byte-identical.
    RelocateArchwayWorker { candidate_spaces: Vec<Space> },
    /// E023 Apiary: optionally sow exactly one crop on one empty plowed
    /// field. options is the frozen candidate list computed at scheduling
    /// time; acceptance re-validates the chosen planting via the canonical
    /// sow. Appended at the enum tail so existing op-tagged serde payloads
    /// stay byte-identical.
    ApiarySowOneField { options: Vec<crate::engine::Plant> },
    /// E010 Straw Hat (Issue #3605): at the end of the work phases of
    /// rounds 3 and 6, the person standing on Farmland may move onto one
    /// of the currently unoccupied action spaces and use it once, or
    /// gain 1 food instead. The effect owner is the E010 card owner (who
    /// must be the person on Farmland); declining grants nothing.
    /// Appended at the enum tail so existing op-tagged serde payloads
    /// stay byte-identical.
    RelocateFarmlandWorkerOrFood { candidate_spaces: Vec<Space> },
}

/// Mandatory conditions whose timing is part of their printed rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReturningHomeGainCondition {
    OwnerSupplyExceeds {
        good: Good,
        than: Good,
    },
    BothSpacesOccupied {
        first: Space,
        second: Space,
    },
    WorkPhaseBuildingResourcesGained {
        at_least: u32,
    },
    /// A157 ボヘミアン (Bohemian): at least one of the two Lessons spaces
    /// (`Lessons`, `ExtraLessons`) is unoccupied when the returning-home
    /// phase starts.
    AnySpaceUnoccupied {
        first: Space,
        second: Space,
    },
}

impl ReturningHomeGainCondition {
    fn stage(self) -> ReturningHomeStage {
        match self {
            Self::OwnerSupplyExceeds { .. } | Self::WorkPhaseBuildingResourcesGained { .. } => {
                ReturningHomeStage::DuringReturningHome
            }
            Self::BothSpacesOccupied { .. } | Self::AnySpaceUnoccupied { .. } => {
                ReturningHomeStage::ReturningHomeStart
            }
        }
    }

    fn holds(self, ctx: &ReturningHomeContext<'_>, owner: usize) -> bool {
        match self {
            Self::OwnerSupplyExceeds { good, than } => ctx.supply_exceeds(owner, good, than),
            Self::BothSpacesOccupied { first, second } => [first, second].iter().all(|space| {
                ctx.public
                    .space_occupants
                    .get(space)
                    .is_some_and(|&count| count > 0)
            }),
            Self::AnySpaceUnoccupied { first, second } => [first, second].iter().any(|space| {
                !ctx.public
                    .space_occupants
                    .get(space)
                    .is_some_and(|&count| count > 0)
            }),
            Self::WorkPhaseBuildingResourcesGained { at_least } => {
                ctx.work_phase_building_resources_gained(owner) >= at_least
            }
        }
    }
}

/// Collect only played owners' effects. Evaluate each condition at execution,
/// not collection, so it observes any earlier resolution in the same stage.
pub(crate) fn scheduled_gains(game: &Game, stage: ReturningHomeStage) -> Vec<ScheduledHomeEffect> {
    if !game.card_set.enabled()
        || !matches!(
            stage,
            ReturningHomeStage::ReturningHomeStart | ReturningHomeStage::DuringReturningHome
        )
    {
        return Vec::new();
    }
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let op = match effect {
                    CardEffect::ReturningHomeGainIf {
                        condition,
                        good,
                        amount,
                    } => {
                        if condition.stage() != stage {
                            continue;
                        }
                        ReturningHomeOp::GainIf {
                            condition: *condition,
                            good: *good,
                            amount: *amount,
                        }
                    }
                    CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                        space,
                        points_per_newborn,
                    } => {
                        // A035 水泳教室: fixed `DuringReturningHome` timing
                        // ("各ラウンドの帰宅フェイズに…戻したら"). The printed
                        // "simultaneously returned newborns" count is read at
                        // execution from the placement.newborn@1 attribution.
                        if stage != ReturningHomeStage::DuringReturningHome {
                            continue;
                        }
                        ReturningHomeOp::GainPointsPerNewbornFromSpace {
                            space: *space,
                            points_per_newborn: *points_per_newborn,
                        }
                    }
                    _ => continue,
                };
                effects.push(ScheduledHomeEffect {
                    stage,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: None,
                    worker_index: None,
                    op,
                });
            }
            // C155 食料供給人 (Food Distributor): at the start of the
            // returning-home phase of the play round only, gain 1 food per
            // occupied Round 1-14 action space card (any player's people,
            // 1 per card). Uses the existing `ReturningHomeOp::Gain` primitive
            // and `max_per_round: Some(1)` to guard against duplicate triggers,
            // keeping the CardEffect enum closed (C140 id-hook precedent).
            if card_id == "C155" && stage == ReturningHomeStage::ReturningHomeStart {
                if let Some(op) = c155_food_distributor_op(game, owner) {
                    effects.push(ScheduledHomeEffect {
                        stage,
                        owner,
                        card_id: card_id.clone(),
                        effect_order: 0,
                        max_per_round: Some(1),
                        worker_index: None,
                        op,
                    });
                }
            }
        }
    }
    effects
}

/// C155's returning-home food grant: `None` unless the owner played C155 in
/// the current round and at least one Round 1-14 action space card is occupied.
fn c155_food_distributor_op(game: &Game, owner: usize) -> Option<ReturningHomeOp> {
    let ctx = ReturningHomeContext::from_game(game, ReturningHomeStage::ReturningHomeStart, None);
    if !ctx.card_played_this_round(owner, "C155") {
        return None;
    }
    let count = ctx.occupied_round_action_space_card_count() as u32;
    if count == 0 {
        return None;
    }
    Some(ReturningHomeOp::Gain {
        goods: BTreeMap::from([(Good::Food, count)]),
        points: 0,
    })
}

/// Collect the card-declared optional payments scheduled at the `RoundEnd`
/// stage (A029 ビールベンチ `CardEffect::ReturningHomeOptionalPayment`;
/// D010 コウノトリの巣, `CardEffect::ReturningHomeOptionalFamilyGrowth`;
/// D107 釣鐘鋳造師, `CardEffect::ReturningHomeDiscardAllClayChoice`).
/// Only played owners' effects are collected; the once-per-round cap
/// (`max_per_round: Some(1)`) encodes the printed frequency, and affordability
/// is judged at execution time so an owner without the grain never pauses the
/// queue (spec case `A029-not-triggered`).
pub(crate) fn scheduled_round_end_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    if !game.card_set.enabled() {
        return Vec::new();
    }
    let stage = ReturningHomeStage::RoundEnd;
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                // D010 コウノトリの巣: the printed 「家族の数より部屋の数が
                // 多いなら」 condition is judged at scheduling time (the
                // queue runs immediately afterwards, in the same round
                // tail), so an owner without an empty room never pauses
                // (spec case `D010-not-triggered`). `execute_sorted_queue`
                // re-checks the room capacity before pausing as well.
                let op = match effect {
                    CardEffect::ReturningHomeOptionalPayment {
                        cost,
                        gain_goods,
                        gain_points,
                        grant_to_others,
                    } => ReturningHomeOp::OptionalPayment {
                        cost: cost.clone(),
                        gain_goods: gain_goods.clone(),
                        gain_points: *gain_points,
                        grant_to_others: grant_to_others.clone(),
                        extra_action: None,
                        workerless_space: None,
                    },
                    CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost } => {
                        if player.rooms() <= player.family as usize {
                            continue;
                        }
                        ReturningHomeOp::OptionalPayment {
                            cost: BTreeMap::from([(Good::Food, *food_cost)]),
                            gain_goods: BTreeMap::new(),
                            gain_points: 0,
                            grant_to_others: None,
                            extra_action: Some(ExtraHomeAction::FamilyGrowth {
                                requires_room: true,
                            }),
                            workerless_space: None,
                        }
                    }
                    // D107 釣鐘鋳造師: 「レンガ全て」 includes clay in the
                    // personal supply and on the owner's cards (official
                    // Appendix holding principle). The amount is frozen at
                    // scheduling for display; resolution clears supply and
                    // all card-storage containers through the discard-all flag.
                    // An owner without clay anywhere never pauses (spec case
                    // `D107-no-brick`).
                    CardEffect::ReturningHomeDiscardAllClayChoice {
                        food_amount,
                        bonus_points,
                    } => {
                        let clay = game
                            .public
                            .count_owned_good_including_card_storage(owner, Good::Clay);
                        if clay == 0 {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options: vec![
                                ReturningHomeChoiceOption {
                                    label: "discard_all_clay_for_food".to_owned(),
                                    cost: BTreeMap::from([(Good::Clay, clay)]),
                                    gain_goods: BTreeMap::from([(Good::Food, *food_amount)]),
                                    gain_points: 0,
                                    extra_action: None,
                                    workerless_space: None,
                                    discard_all_clay: true,
                                },
                                ReturningHomeChoiceOption {
                                    label: "discard_all_clay_for_points".to_owned(),
                                    cost: BTreeMap::from([(Good::Clay, clay)]),
                                    gain_goods: BTreeMap::new(),
                                    gain_points: *bonus_points,
                                    extra_action: None,
                                    workerless_space: None,
                                    discard_all_clay: true,
                                },
                            ],
                            allow_decline: true,
                        }
                    }
                    // D102 厩の見本作り: one choice option per EMPTY built stable
                    // (built and holding no animal). The cell list is frozen
                    // at scheduling: the queue executes immediately
                    // afterwards, no RoundEnd sibling builds or empties
                    // stables, and the pending decision blocks further
                    // farm changes before the owner answers, so the frozen
                    // cells are exactly the cells the resolution returns.
                    // An owner without an empty stable never pauses (spec
                    // case `D102-home-phase-no-stable`). Whether a stable
                    // holding an animal could be returned at all stays
                    // unresolved in the spec JSON; the foundation's
                    // `ReturnStable` primitive refuses such a cell, so
                    // animal-held stables are never offered.
                    CardEffect::ReturningHomeReturnStableForMinorAction { wood, grain, food } => {
                        let mut gain_goods = BTreeMap::new();
                        if *wood > 0 {
                            gain_goods.insert(Good::Wood, *wood);
                        }
                        if *grain > 0 {
                            gain_goods.insert(Good::Grain, *grain);
                        }
                        if *food > 0 {
                            gain_goods.insert(Good::Food, *food);
                        }
                        let options: Vec<ReturningHomeChoiceOption> = player
                            .farm
                            .iter()
                            .enumerate()
                            .filter(|(_, cell)| cell.stable && cell.stable_animal.is_none())
                            .map(|(cell, _)| ReturningHomeChoiceOption {
                                label: format!("return_stable_{cell}"),
                                cost: BTreeMap::new(),
                                gain_goods: BTreeMap::new(),
                                gain_points: 0,
                                extra_action: Some(ExtraHomeAction::ReturnStable {
                                    cell,
                                    gain_goods: gain_goods.clone(),
                                }),
                                workerless_space: None,
                                discard_all_clay: false,
                            })
                            .collect();
                        if options.is_empty() {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options,
                            allow_decline: true,
                        }
                    }
                    CardEffect::SpecialBreed {
                        grain,
                        allow_field_grain,
                    } if matches!(card_id.as_str(), "A084" | "C084") => {
                        if HARVEST_ROUNDS.contains(&game.public.round) {
                            continue;
                        }
                        let field_grain = if *allow_field_grain {
                            player
                                .farm
                                .iter()
                                .map(|cell| match cell.tile {
                                    Tile::Field {
                                        crop: Some(Crop::Grain),
                                        remaining,
                                    } => u32::from(remaining),
                                    _ => 0,
                                })
                                .sum::<u32>()
                        } else {
                            0
                        };
                        if player.supply.grain + field_grain < *grain {
                            continue;
                        }
                        let options: Vec<ReturningHomeChoiceOption> =
                            crate::breeding::special_breed_eligible_species(player)
                                .into_iter()
                                .map(|animal| ReturningHomeChoiceOption {
                                    label: format!("special_breed_{animal:?}").to_lowercase(),
                                    cost: BTreeMap::new(),
                                    gain_goods: BTreeMap::new(),
                                    gain_points: 0,
                                    extra_action: Some(ExtraHomeAction::SpecialBreed {
                                        animal,
                                        grain: *grain,
                                        allow_field_grain: *allow_field_grain,
                                    }),
                                    workerless_space: None,
                                    discard_all_clay: false,
                                })
                                .collect();
                        if options.is_empty() {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options,
                            allow_decline: true,
                        }
                    }
                    // A058 アスパラガスナイフ: rounds 8, 10 and 12 only; the
                    // owner picks one planted vegetable field (or declines)
                    // and exchanges its vegetable for 3 food + 1 bonus point.
                    CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
                        if !crate::field_crop_ops::A058_ROUNDS.contains(&game.public.round) {
                            continue;
                        }
                        let options: Vec<ReturningHomeChoiceOption> = player
                            .farm
                            .iter()
                            .enumerate()
                            .filter_map(|(cell, slot)| match slot.tile {
                                Tile::Field {
                                    crop: Some(Crop::Vegetable),
                                    remaining,
                                } if remaining >= 1 => Some(ReturningHomeChoiceOption {
                                    label: format!(
                                        "畑{}の野菜1を食料3とボーナス1点に交換",
                                        cell + 1
                                    ),
                                    cost: BTreeMap::new(),
                                    gain_goods: BTreeMap::from([(Good::Food, 3)]),
                                    gain_points: 1,
                                    extra_action: Some(ExtraHomeAction::TakeFieldVegetable {
                                        cell,
                                    }),
                                    workerless_space: None,
                                    discard_all_clay: false,
                                }),
                                _ => None,
                            })
                            .collect();
                        if options.is_empty() {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options,
                            allow_decline: true,
                        }
                    }
                    // A070 掘り取り機: at the end of each non-harvest round
                    // the owner picks one planted vegetable field (or
                    // declines) and moves its vegetable to the supply.
                    CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
                        if HARVEST_ROUNDS.contains(&game.public.round) {
                            continue;
                        }
                        let options: Vec<ReturningHomeChoiceOption> = player
                            .farm
                            .iter()
                            .enumerate()
                            .filter_map(|(cell, slot)| match slot.tile {
                                Tile::Field {
                                    crop: Some(Crop::Vegetable),
                                    remaining,
                                } if remaining >= 1 => Some(ReturningHomeChoiceOption {
                                    label: format!("畑{}から野菜1を収入に移す", cell + 1),
                                    cost: BTreeMap::new(),
                                    gain_goods: BTreeMap::from([(Good::Vegetable, 1)]),
                                    gain_points: 0,
                                    extra_action: Some(ExtraHomeAction::TakeFieldVegetable {
                                        cell,
                                    }),
                                    workerless_space: None,
                                    discard_all_clay: false,
                                }),
                                _ => None,
                            })
                            .collect();
                        if options.is_empty() {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options,
                            allow_decline: true,
                        }
                    }
                    // B053 彫刻学科: at the end of a non-harvest round the
                    // owner may exchange 1 wood for 2 food or 1 stone for
                    // 4 food (or decline). The printed options are offered
                    // through the resumable round-end queue so the Web owner
                    // chooses instead of the engine applying the best one.
                    CardEffect::NonHarvestRoundEndChooseExchange { options } => {
                        if HARVEST_ROUNDS.contains(&game.public.round) {
                            continue;
                        }
                        let label = |good: Good| match good {
                            Good::Wood => "木材",
                            Good::Clay => "レンガ",
                            Good::Reed => "葦",
                            Good::Stone => "石材",
                            Good::Food => "食料",
                            Good::Grain => "小麦",
                            Good::Vegetable => "野菜",
                        };
                        let choices: Vec<ReturningHomeChoiceOption> = options
                            .iter()
                            .filter(|(give, give_amount, _, _)| {
                                player.supply.get(*give) >= *give_amount
                            })
                            .map(|(give, give_amount, receive, receive_amount)| {
                                ReturningHomeChoiceOption {
                                    label: format!(
                                        "{}{}を{}{}に交換",
                                        label(*give),
                                        give_amount,
                                        label(*receive),
                                        receive_amount
                                    ),
                                    cost: BTreeMap::from([(*give, *give_amount)]),
                                    gain_goods: BTreeMap::from([(*receive, *receive_amount)]),
                                    gain_points: 0,
                                    extra_action: None,
                                    workerless_space: None,
                                    discard_all_clay: false,
                                }
                            })
                            .collect();
                        if choices.is_empty() {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options: choices,
                            allow_decline: true,
                        }
                    }
                    // D064 焼き菓子教室 (Baking Course): at the end of each
                    // non-harvest round the owner may take one Bake Bread
                    // action at the printed 1 grain -> 2 food rate. The
                    // offer runs through the resumable round-end queue so the
                    // owner decides instead of the engine baking automatically.
                    CardEffect::NonHarvestRoundEndBakeBread => {
                        if HARVEST_ROUNDS.contains(&game.public.round) || player.supply.grain < 1 {
                            continue;
                        }
                        ReturningHomeOp::Choice {
                            options: vec![ReturningHomeChoiceOption {
                                label: "パンを焼く（小麦1 → 食料2）".to_owned(),
                                cost: BTreeMap::from([(Good::Grain, 1)]),
                                gain_goods: BTreeMap::from([(Good::Food, 2)]),
                                gain_points: 0,
                                extra_action: None,
                                workerless_space: None,
                                discard_all_clay: false,
                            }],
                            allow_decline: true,
                        }
                    }
                    _ => continue,
                };
                effects.push(ScheduledHomeEffect {
                    stage,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op,
                });
            }
        }
    }
    effects
}

/// Whether `pending` is a returning-home optional-payment offer
/// (`ReturningHomeOp::OptionalPayment`, e.g. A029 ビールベンチ. The one-shot
/// headless path declines it — the printed 「may」 is never spent without a
/// decision.
pub(crate) fn is_returning_home_optional_payment_offer(pending: &PendingDecision) -> bool {
    if !matches!(&pending.kind, PendingKind::Custom { .. })
        || pending.context["type"] != RETURNING_HOME_DECISION_TYPE
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return false;
    }
    serde_json::from_value::<ScheduledHomeEffect>(
        pending
            .context
            .get("effect")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map(|effect| matches!(effect.op, ReturningHomeOp::OptionalPayment { .. }))
    .unwrap_or(false)
}

/// Whether `pending` is a declinable returning-home choice offer
/// (`ReturningHomeOp::Choice` with `allow_decline`, D107 釣鐘鋳造師). The
/// one-shot headless path declines it — the printed 「may」 discard-all is
/// never spent without a decision (the A029 precedent).
pub(crate) fn is_returning_home_choice_offer(pending: &PendingDecision) -> bool {
    if !matches!(&pending.kind, PendingKind::Custom { .. })
        || pending.context["type"] != RETURNING_HOME_DECISION_TYPE
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return false;
    }
    serde_json::from_value::<ScheduledHomeEffect>(
        pending
            .context
            .get("effect")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map(|effect| {
        matches!(
            effect.op,
            ReturningHomeOp::Choice {
                allow_decline: true,
                ..
            }
        )
    })
    .unwrap_or(false)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightSchoolOccupationChoice {
    pub card_id: String,
    pub option: Option<usize>,
    pub good: Option<Good>,
}

pub(crate) fn night_school_cost(game: &Game, owner: usize) -> Option<u32> {
    game.public.players[owner]
        .played_cards
        .iter()
        .find_map(|id| {
            if id != "A152" {
                return None;
            }
            game.card_set
                .definition(id)?
                .effects
                .iter()
                .find_map(|effect| match effect {
                    CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { food_cost } => {
                        Some(*food_cost)
                    }
                    _ => None,
                })
        })
}

fn night_school_occupation_choices(
    game: &Game,
    owner: usize,
    food_cost: u32,
) -> Vec<NightSchoolOccupationChoice> {
    let mut choices = Vec::new();
    for card_id in &game.cards.hands[owner] {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::Occupation {
            continue;
        }
        let offered = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { max_round, goods }
                if game.public.round <= *max_round =>
            {
                Some(goods.as_slice())
            }
            _ => None,
        });
        if let Some(goods) = offered {
            choices.extend(goods.iter().copied().enumerate().map(|(index, good)| {
                NightSchoolOccupationChoice {
                    card_id: card_id.clone(),
                    option: Some(index),
                    good: Some(good),
                }
            }));
        } else {
            choices.push(NightSchoolOccupationChoice {
                card_id: card_id.clone(),
                option: None,
                good: None,
            });
        }
    }
    choices.retain(|choice| {
        let mut trial = game.search_clone();
        trial
            .play_night_school_occupation_with_fee(owner, &choice.card_id, choice.option, food_cost)
            .is_ok()
            && trial
                .pending
                .as_ref()
                .is_none_or(PendingDecision::is_b109_occupation_offer)
    });
    choices
}

pub(crate) fn night_school_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    const STAGE: ReturningHomeStage = ReturningHomeStage::AfterReturningHome;
    if !ReturningHomeContext::from_game(game, STAGE, None).night_school_lessons_are_clear() {
        return Vec::new();
    }
    (0..game.public.players.len())
        .filter_map(|owner| {
            let food_cost = night_school_cost(game, owner)?;
            let choices = night_school_occupation_choices(game, owner, food_cost);
            if choices.is_empty() {
                return None;
            }
            Some(ScheduledHomeEffect {
                stage: STAGE,
                owner,
                card_id: "A152".into(),
                effect_order: 0,
                max_per_round: Some(1),
                worker_index: None,
                op: ReturningHomeOp::NightSchoolOccupation { food_cost, choices },
            })
        })
        .collect()
}

/// The `(first, second)` space pair carried by a
/// [`CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied`] effect.
fn free_occupation_space_pair(effect: &CardEffect) -> Option<(Space, Space)> {
    match effect {
        CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { first, second } => {
            Some((*first, *second))
        }
        _ => None,
    }
}

/// Collect the C097 種子研究者 free occupation offers. The printed trigger
/// pairs the two seed spaces: in a round where BOTH Grain Seeds and Vegetable
/// Seeds held a person during the work phase (any player's person — the owner
/// need not have used either space), the owner MAY play one occupation from
/// hand without paying the occupation cost, once that round. The offer rides
/// the shared `ReturningHomeOp::NightSchoolOccupation` op at fee 0 in the
/// AfterReturningHome window (the D097 無心する学生 / D018 蒸気鋤 window): the
/// headless path declines, and accepting runs the canonical
/// `play_occupation_with_fee(..., 0, ...)` helper, so the play still counts as
/// an occupation played. `max_per_round: Some(1)` keeps it to the printed
/// once-per-round frequency, an owner without a playable hand occupation is
/// never offered, and the pair condition is the same
/// `ReturningHomeGainCondition::BothSpacesOccupied` check the card's mandatory
/// 2-food half uses, so both halves agree on when the round qualifies.
pub(crate) fn seed_pair_free_occupation_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    if !game.card_set.enabled() {
        return effects;
    }
    let stage = ReturningHomeStage::AfterReturningHome;
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let (first, second) = match free_occupation_space_pair(effect) {
                    Some(pair) => pair,
                    None => continue,
                };
                let condition = ReturningHomeGainCondition::BothSpacesOccupied { first, second };
                // The pair condition is read from the round's occupancy
                // ledger, which stays intact through the whole returning-home
                // phase (it is cleared only at `start_round`), so the
                // AfterReturningHome offer sees the same answer the
                // ReturningHomeStart food gain did.
                let ctx = ReturningHomeContext::from_game(game, stage, None);
                if !condition.holds(&ctx, owner) {
                    continue;
                }
                let choices = night_school_occupation_choices(game, owner, 0);
                if choices.is_empty() {
                    continue;
                }
                effects.push(ScheduledHomeEffect {
                    stage,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::NightSchoolOccupation {
                        food_cost: 0,
                        choices,
                    },
                });
            }
        }
    }
    effects
}

/// Legal (field, crop) plantings for the E023 Apiary offer: every empty
/// plowed field cell paired with each affordable crop, in Crop enum order
/// (grain first) so the headless default is deterministic. Grain is refused
/// on B068 vegetable-only fields, matching engine::sow (the A115 handler
/// enumeration).
pub(crate) fn apiary_sow_options(player: &Player) -> Vec<crate::engine::Plant> {
    let mut options = Vec::new();
    for cell in 0..player.farm.len() {
        if !matches!(
            player.farm[cell].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) {
            continue;
        }
        if player.supply.grain > 0 && !player.vegetable_only_fields.contains(&cell) {
            options.push(crate::engine::Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            });
        }
        if player.supply.vegetable > 0 {
            options.push(crate::engine::Plant {
                cell,
                crop: Crop::Vegetable,
                extra: false,
            });
        }
    }
    options
}

/// Collect the E023 Apiary sow offers, made immediately after returning
/// home at the end of each work phase. An offer is scheduled only when a
/// legal planting exists right now; max_per_round Some(1) keeps it to the
/// printed once-per-round frequency.
pub(crate) fn apiary_sow_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                if !matches!(effect, CardEffect::ReturningHomeApiarySowOneField) {
                    continue;
                }
                let options = apiary_sow_options(player);
                if options.is_empty() {
                    continue;
                }
                effects.push(ScheduledHomeEffect {
                    stage: ReturningHomeStage::AfterReturningHome,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::ApiarySowOneField { options },
                });
            }
        }
    }
    effects
}

/// Whether owner personally placed a person on every space in spaces this round.
fn owner_occupied_all_spaces(game: &Game, owner: usize, spaces: &[Space]) -> bool {
    // The returning-home receipt tracks the original work action. A129 can
    // vacate that action space and occupy its destination within the same
    // turn. Only the person's active location satisfies this printed rule.
    spaces.iter().all(|space| {
        game.public
            .round_placement_history
            .has_active_worker_on(owner, *space)
    })
}

/// E020 Iron Hoe: fee-0 Farmland use after returning home when the owner personally used both seed spaces.
pub(crate) fn free_farmland_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied {
                    first,
                    second,
                } = effect
                else {
                    continue;
                };
                if !owner_occupied_all_spaces(game, owner, &[*first, *second]) {
                    continue;
                }
                effects.push(ScheduledHomeEffect {
                    stage: ReturningHomeStage::AfterReturningHome,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::PaidFarmlandUse {
                        cost: BTreeMap::new(),
                    },
                });
            }
        }
    }
    effects
}

/// Collect the paid Farmland uses offered immediately after returning home
/// (D018). Affordability and a free site are checked at execution.
pub(crate) fn paid_farmland_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let CardEffect::ReturningHomePaidFarmlandUse { cost } = effect else {
                    continue;
                };
                let cost = cost.clone();
                effects.push(ScheduledHomeEffect {
                    stage: ReturningHomeStage::AfterReturningHome,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::PaidFarmlandUse { cost },
                });
            }
        }
    }
    effects
}

/// Collect the harvest-start free occupation plays (D097 無心する学生). At
/// the start of EACH harvest — the same AfterReturningHome window the paid
/// Farmland use and the A152 Night-School Student offer run in — each owner
/// of D097 may play one occupation from hand without paying the occupation
/// cost. Unlike A152/D018 the printed trigger is 「収穫のはじめに」, so the
/// offer is restricted to `HARVEST_ROUNDS`. The offer rides the shared
/// `ReturningHomeOp::NightSchoolOccupation` op at fee 0 (B028/D028
/// precedent: the headless path declines; accepting runs the canonical
/// `play_occupation_with_fee(..., 0, ...)` helper, so the play still counts
/// as an occupation played). `max_per_round: Some(1)` keeps it to the
/// printed once-per-harvest frequency, and an owner with no playable hand
/// occupation is never offered.
pub(crate) fn harvest_start_free_occupation_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    if !crate::field_crop_ops::HARVEST_ROUNDS.contains(&game.public.round) {
        return effects;
    }
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            if !card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::HarvestStartFreeOccupation))
            {
                continue;
            }
            let choices = night_school_occupation_choices(game, owner, 0);
            if choices.is_empty() {
                continue;
            }
            effects.push(ScheduledHomeEffect {
                stage: ReturningHomeStage::AfterReturningHome,
                owner,
                card_id: card_id.clone(),
                effect_order: 0,
                max_per_round: Some(1),
                worker_index: None,
                op: ReturningHomeOp::NightSchoolOccupation {
                    food_cost: 0,
                    choices,
                },
            });
        }
    }
    effects
}

/// C092 秋の母 (Autumn Mother): the paid family growth offered at the start
/// of EACH harvest. One `AfterReturningHome` entry per played copy, only in
/// `HARVEST_ROUNDS` (the D097 harvest-start gate): the printed 「収穫の前」
/// fires before the field phase, while the shared `ReturningHomeOp::
/// OptionalPayment` op (the D010 shape) carries the 3-food payment and the
/// room-checked family growth. `max_per_round: Some(1)` keeps it to the
/// printed once-per-harvest frequency; affordability and the empty-room
/// check are re-judged at execution time, so an owner without the food or
/// without an empty room never pauses the queue.
pub(crate) fn harvest_start_optional_family_growth_effects(
    game: &Game,
) -> Vec<ScheduledHomeEffect> {
    let mut effects = Vec::new();
    if !crate::field_crop_ops::HARVEST_ROUNDS.contains(&game.public.round) {
        return effects;
    }
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            let Some(food_cost) = card.effects.iter().find_map(|effect| match effect {
                CardEffect::HarvestStartOptionalFamilyGrowth { food_cost } => Some(*food_cost),
                _ => None,
            }) else {
                continue;
            };
            effects.push(ScheduledHomeEffect {
                stage: ReturningHomeStage::AfterReturningHome,
                owner,
                card_id: card_id.clone(),
                effect_order: 0,
                max_per_round: Some(1),
                worker_index: None,
                op: ReturningHomeOp::OptionalPayment {
                    cost: BTreeMap::from([(Good::Food, food_cost)]),
                    gain_goods: BTreeMap::new(),
                    gain_points: 0,
                    grant_to_others: None,
                    extra_action: Some(ExtraHomeAction::FamilyGrowth {
                        requires_room: true,
                    }),
                    workerless_space: None,
                },
            });
        }
    }
    effects
}

/// Every legal cell order for one Farmland use: single cells, plus the
/// ordered pairs of an owner whose Farmland action plows two fields.
pub(crate) fn farmland_plow_options(game: &Game, owner: usize) -> Vec<Vec<usize>> {
    let player = &game.public.players[owner];
    let mut options: Vec<Vec<usize>> = (0..player.farm.len())
        .filter(|&cell| crate::engine::plow_at(&mut player.clone(), cell, true).is_ok())
        .map(|cell| vec![cell])
        .collect();
    if crate::engine::may_plow_two(player, &game.card_set.definitions) {
        options.extend(crate::engine::skimmer_plow_pairs(player).map(|pair| pair.to_vec()));
    }
    options
}

/// One scheduled returning-home or round-end effect entry in the deterministic queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledHomeEffect {
    pub stage: ReturningHomeStage,
    pub owner: usize,
    pub card_id: String,
    #[serde(default)]
    pub effect_order: u16,
    /// Optional per-round activation cap (e.g. `Some(1)` for A100 Curator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_per_round: Option<u32>,
    /// Worker placement index when `stage == ReturningHomeStage::WorkerReturning`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_index: Option<usize>,
    pub op: ReturningHomeOp,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct StrawHatParent {
    pub home: Box<ReturningHomeContinuation>,
    pub last_worker: usize,
    pub manual_harvest: bool,
}

/// Typed continuation stored on `PendingDecision::continuation` when a
/// returning-home or round-end effect pauses for player input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningHomeContinuation {
    pub stage: ReturningHomeStage,
    /// Remaining effects strictly AFTER the paused effect, in deterministic order.
    pub pending_effects: Vec<ScheduledHomeEffect>,
    /// Round in which the pause occurred (validated on resume).
    pub resume_round: u8,
    /// Optional worker index if paused during `WorkerReturning`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_index: Option<usize>,
    /// Number of effects already applied before this pause (diagnostics/testing).
    #[serde(default)]
    pub already_applied_count: usize,
}

/// Structured resolution payload passed inside `PendingResolution::Custom { payload }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ReturningHomeResolution {
    Accept,
    Decline,
    ChooseOption { index: usize },
}

/// Context tag stored inside `PendingDecision::context["type"]`.
pub const RETURNING_HOME_DECISION_TYPE: &str = "returning_home_decision";

pub(crate) fn copy_offers(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut offers = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for id in &player.played_cards {
            let Some(card) = game.card_set.definition(id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let CardEffect::ReturningHomeCopyEffect { max_round } = effect else {
                    continue;
                };
                let mut empty = game
                    .public
                    .revealed
                    .iter()
                    .take(usize::from(*max_round))
                    .copied()
                    .map(Space::from)
                    .filter(|space| !game.public.used.contains(space));
                if let (Some(space), None) = (empty.next(), empty.next()) {
                    offers.push(ScheduledHomeEffect {
                        stage: ReturningHomeStage::ReturningHomeStart,
                        owner,
                        card_id: id.clone(),
                        effect_order: order as u16,
                        max_per_round: Some(1),
                        worker_index: None,
                        op: ReturningHomeOp::CopyRoundSpace { space },
                    });
                }
            }
        }
    }
    offers
}

pub(crate) fn is_copy_offer(pending: &PendingDecision) -> bool {
    matches!(pending.continuation, Continuation::ReturningHome(_))
        && pending.context["effect"]["op"]["op"] == "copy_round_space"
}

/// D051 Archway (Issue #3724): for each played D051 whose action space
/// currently has an occupant, offer that occupant the choice of the
/// currently unoccupied action spaces (or decline) at
/// ReturningHomeStart. The effect owner is the occupant (not the card
/// owner): the card says "the person on this card" may use an
/// unoccupied space, whoever they are. Virtual/card spaces (including
/// Archway itself) are never candidates. No occupant or no candidate
/// means no offer. Unlike the four-player copy offers this is offered
/// at every player count.
pub(crate) fn archway_relocation_offers(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut offers = Vec::new();
    for (card_owner, player) in game.public.players.iter().enumerate() {
        for id in &player.played_cards {
            let Some(card) = game.card_set.definition(id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let CardEffect::ReturningHomeRelocateArchwayWorker = effect else {
                    continue;
                };
                let Some(space) = game.public.card_action_spaces.get(id) else {
                    continue;
                };
                let Some(occupant) = space.occupied_by else {
                    continue;
                };
                if occupant >= game.public.players.len() {
                    continue;
                }
                let candidates = archway_free_spaces(game, occupant);
                if candidates.is_empty() {
                    continue;
                }
                let _ = card_owner;
                offers.push(ScheduledHomeEffect {
                    stage: ReturningHomeStage::ReturningHomeStart,
                    owner: occupant,
                    card_id: id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::RelocateArchwayWorker {
                        candidate_spaces: candidates,
                    },
                });
            }
        }
    }
    offers
}

/// Quote availability under the actual Archway worker's seat, not the
/// player whose ordinary placement happened to end the Work phase.
fn archway_free_spaces(game: &Game, occupant: usize) -> Vec<Space> {
    let mut quote = game.search_clone();
    quote.public.active_player = occupant;
    quote
        .available_spaces_for_resume()
        .into_iter()
        .filter(|space| {
            !space.is_virtual_action_space()
                && *space != Space::Archway
                && !game.public.used.contains(space)
                && !game.public.space_occupants.contains_key(space)
                && !game
                    .public
                    .round_placement_history
                    .is_blocked_after_retrieval(*space)
        })
        .collect()
}

pub(crate) fn is_archway_offer(pending: &PendingDecision) -> bool {
    matches!(
        pending.continuation,
        Continuation::ReturningHome(ref cont)
            if cont.stage == ReturningHomeStage::ReturningHomeStart
    ) && pending.context["effect"]["op"]["op"] == "relocate_archway_worker"
}

/// Frozen, engine-produced relocation inputs for a genuine B091 child.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct ArchwayB091Resume {
    owner: usize,
    action: crate::engine::Action,
    previous_player: Player,
    accumulations: BTreeMap<Space, u32>,
    animal_accumulations: BTreeMap<Space, u32>,
    after: crate::pending::ChainPosition,
}

/// A selected native Lessons target can have a before-fee child while the
/// same person remains on Archway. Only the engine stamps this parent quote.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct ArchwayB063Resume {
    parent: PendingDecision,
    payload: serde_json::Value,
}

pub(crate) fn is_archway_b063_child(pending: &PendingDecision) -> bool {
    matches!(&pending.continuation, Continuation::ReturningHome(_))
        && pending.context.get("archway_b063_resume").is_some()
        && matches!(&pending.kind,PendingKind::BeforeWorkerExchange {source_card,pay_good:Good::Grain,pay_amount:1,gain_good:Good::Food,gain_amount:4,..} if source_card=="B063")
}

pub(crate) fn finish_archway_b063_child(
    game: &mut Game,
    pending: &PendingDecision,
) -> Result<(), String> {
    if !is_archway_b063_child(pending) || game.pending.is_some() {
        return Err("not a resolved Archway B063 child".into());
    }
    let mut resume: ArchwayB063Resume =
        serde_json::from_value(pending.context["archway_b063_resume"].clone())
            .map_err(|e| format!("invalid Archway B063 continuation: {e}"))?;
    if !is_archway_offer(&resume.parent)
        || resume.parent.player != pending.player
        || resume.payload["space"] != serde_json::json!(Space::Lessons)
        || !game
            .public
            .used_by_player
            .get(pending.player)
            .is_some_and(|spaces| spaces.contains(&Space::Archway))
        || !game.public.players[pending.player]
            .played_cards
            .iter()
            .any(|id| id == "B063")
    {
        return Err("invalid Archway B063 before-fee receipt".into());
    }
    resume.parent.context["archway_b063_already_answered"] = serde_json::Value::Bool(true);
    apply_returning_home_resolution(game, &resume.parent, &resume.payload)?;
    if game.pending.is_some() {
        return Err("Archway B063 requires a further unsupported choice".into());
    }
    Ok(())
}

/// B128 is an optional native renovation triggered by using the Major
/// Improvement space. Only this exact child owns the Archway worker suffix.
fn archway_b128_kind(kind: &PendingKind) -> bool {
    matches!(kind,
        PendingKind::Renovate {
            source_card,
            cost: crate::cards::RenovateCost::MaterialDiscount { amount: 2 },
            target_house: None,
        }
        | PendingKind::RenovationPayment {
            source_card,
            cost: crate::cards::RenovateCost::MaterialDiscount { amount: 2 },
            target_house: None, ..
        } if source_card == "B128")
}

pub(crate) fn is_archway_b128_child(pending: &PendingDecision) -> bool {
    matches!(&pending.continuation, Continuation::ReturningHome(_))
        && pending.context.get("archway_b128_resume").is_some()
        && archway_b128_kind(&pending.kind)
}

fn archway_b128_resume(
    game: &Game,
    pending: &PendingDecision,
) -> Result<ArchwayB091Resume, String> {
    if !is_archway_b128_child(pending) {
        return Err("not an Archway B128 child".into());
    }
    // Same frozen native AfterWorker receipt shape as B091, with a
    // separately validated source/card cursor and target.
    let resume: ArchwayB091Resume =
        serde_json::from_value(pending.context["archway_b128_resume"].clone())
            .map_err(|err| format!("invalid Archway B128 continuation: {err}"))?;
    let owner = resume.owner;
    if owner != pending.player
        || resume.action.space != Space::MajorImprovement
        || !game.public.used_by_player.get(owner).is_some_and(|spaces| {
            spaces.contains(&Space::MajorImprovement) && !spaces.contains(&Space::Archway)
        })
        || !game
            .public
            .players
            .get(owner)
            .and_then(|player| player.played_cards.get(resume.after.card_index))
            .is_some_and(|id| id == "B128")
        || !game
            .card_set
            .definition("B128")
            .and_then(|card| card.effects.get(resume.after.effect_index))
            .is_some_and(|effect| {
                matches!(
                    effect,
                    CardEffect::AfterWorkerSpaceGrantRenovation {
                        space: Space::MajorImprovement,
                        discount: 2
                    }
                )
            })
    {
        return Err("invalid Archway B128 worker receipt".into());
    }
    Ok(resume)
}

pub(crate) fn validate_archway_b128_quote(
    game: &Game,
    pending: &PendingDecision,
) -> Result<(), String> {
    let resume = archway_b128_resume(game, pending)?;
    let actual = crate::engine::renovation_offer(
        &game.public.players[resume.owner],
        &game.card_set,
        "B128",
        crate::cards::RenovateCost::MaterialDiscount { amount: 2 },
        None,
    );
    if actual.as_ref() != Some(&pending.kind) {
        return Err("stale Archway B128 renovation quote".into());
    }
    Ok(())
}

pub(crate) fn finish_archway_b128_child(
    game: &mut Game,
    pending: &PendingDecision,
) -> Result<(), String> {
    if game.pending.is_some() {
        return Err("Archway B128 requires a nested decision".into());
    }
    let resume = archway_b128_resume(game, pending)?;
    let owner = resume.owner;
    let (transition, _) = game.apply_post_worker_effects_from(
        owner,
        &resume.action,
        &resume.previous_player,
        crate::engine::PostWorkMode::Commit(false),
        &resume.accumulations,
        &resume.animal_accumulations,
        Some(resume.after),
    )?;
    if !matches!(transition, Transition::Completed) || game.pending.is_some() {
        return Err("Archway B128 requires an additional unsupported choice".into());
    }
    let newborn_delta = game.public.players[owner]
        .newborns
        .saturating_sub(resume.previous_player.newborns);
    game.public.returning_home.attribute_archway_newborns(
        owner,
        Space::MajorImprovement,
        newborn_delta,
    );
    game.public
        .returning_home
        .increment_stage_use("D051", ReturningHomeStage::ReturningHomeStart);
    Ok(())
}

pub(crate) fn is_archway_b091_child(pending: &PendingDecision) -> bool {
    matches!(&pending.continuation, Continuation::ReturningHome(_))
        && pending.context.get("archway_b091_resume").is_some()
        && matches!(&pending.kind, PendingKind::PlowFields {
            source_card, trigger_space: Space::DayLaborer, amount:1, cost:None, ..
        } if source_card=="B091")
}

pub(crate) fn is_archway_c080_child(pending: &PendingDecision) -> bool {
    matches!(&pending.continuation, Continuation::ReturningHome(_))
        && pending.context["archway_c080_child"] == true
        && matches!(&pending.kind, PendingKind::SpendResource { source_card, optional:true, .. } if source_card=="C080")
}

pub(crate) fn finish_archway_b091_child(
    game: &mut Game,
    pending: &PendingDecision,
) -> Result<Option<PendingDecision>, String> {
    if !is_archway_b091_child(pending) || game.pending.is_some() {
        return Err("not a resolved Archway B091 child".into());
    }
    let resume: ArchwayB091Resume =
        serde_json::from_value(pending.context["archway_b091_resume"].clone())
            .map_err(|e| format!("invalid Archway worker continuation: {e}"))?;
    let owner = resume.owner;
    if owner!=pending.player || resume.action.space!=Space::DayLaborer
        || !game.public.used_by_player.get(owner).is_some_and(|spaces|spaces.contains(&Space::DayLaborer)&&!spaces.contains(&Space::Archway))
        || !game.public.players.get(owner).and_then(|p|p.played_cards.get(resume.after.card_index)).is_some_and(|id|id=="B091")
        || !game.card_set.definition("B091").and_then(|card|card.effects.get(resume.after.effect_index))
            .is_some_and(|e|matches!(e,CardEffect::PlowField {trigger:crate::cards::PlowFieldTrigger::AfterWorkerSpaces {spaces}, amount:1, optional:true, ..} if spaces.contains(&Space::DayLaborer)))
    {
        return Err("invalid Archway B091 worker receipt".into());
    }
    let (transition, step) = game.apply_post_worker_effects_from(
        owner,
        &resume.action,
        &resume.previous_player,
        crate::engine::PostWorkMode::Commit(false),
        &resume.accumulations,
        &resume.animal_accumulations,
        Some(resume.after),
    )?;
    if game.pending.is_some() {
        return Err("Archway B091 requires an additional unsupported choice".into());
    }
    let purchase = match transition {
        Transition::Completed => None,
        Transition::Paused(mut offer)
            if step == Some(crate::pending::ChainStep::FinishPlacement)
                && offer.player == owner
                && matches!(&offer.kind,PendingKind::SpendResource {source_card,optional:true,..} if source_card=="C080") =>
        {
            // The native FinishPlacement scan already produced the genuine
            // C080 quote; re-quoting it after the scan would reject the pause
            // or pay twice. Preserve the native tail's actual action.
            offer.context["archway_c080_action"] =
                serde_json::to_value(&resume.action).map_err(|err| err.to_string())?;
            offer.context["archway_c080_previous"] =
                serde_json::to_value(&resume.previous_player).map_err(|err| err.to_string())?;
            offer.context["archway_c080_child"] = serde_json::Value::Bool(true);
            offer.continuation = pending.continuation.clone();
            Some(*offer)
        }
        _ => return Err("Archway B091 requires an additional unsupported choice".into()),
    };
    let newborn_delta = game.public.players[owner]
        .newborns
        .saturating_sub(resume.previous_player.newborns);
    game.public
        .returning_home
        .attribute_archway_newborns(owner, Space::DayLaborer, newborn_delta);
    game.public
        .returning_home
        .increment_stage_use("D051", ReturningHomeStage::ReturningHomeStart);
    Ok(purchase)
}

pub(crate) fn finish_archway_c080_child(
    game: &mut Game,
    pending: &PendingDecision,
) -> Result<(), String> {
    if !is_archway_c080_child(pending) || game.pending.is_some() {
        return Err("not a resolved Archway C080 child".into());
    }
    let action: crate::engine::Action =
        serde_json::from_value(pending.context["archway_c080_action"].clone())
            .map_err(|e| format!("invalid Archway C080 action: {e}"))?;
    let previous_player: Player =
        serde_json::from_value(pending.context["archway_c080_previous"].clone())
            .map_err(|e| format!("invalid Archway C080 previous snapshot: {e}"))?;
    if !matches!(
        (&action.space, &action.detail),
        (Space::DayLaborer, _)
            | (Space::Farmland, crate::engine::Detail::Plow { .. })
            | (
                Space::Cultivation,
                crate::engine::Detail::Cultivate { plow: Some(_), .. }
            )
    ) || !game
        .public
        .used_by_player
        .get(pending.player)
        .is_some_and(|spaces| spaces.contains(&action.space) && !spaces.contains(&Space::Archway))
        || !game.public.players[pending.player]
            .played_cards
            .iter()
            .any(|id| id == "C080")
    {
        return Err("invalid Archway C080 field receipt".into());
    }
    game.apply_post_worker_space_reactions(pending.player, &action, &previous_player);
    Ok(())
}

/// E010 Straw Hat (Issue #3605): at the end of the work phases of rounds
/// 3 and 6, if the E010 owner's own person stands on the Farmland
/// action space, offer that owner the choice of the currently
/// unoccupied action spaces (taking that action), 1 food instead, or
/// decline. The printed trigger is rounds 3 and 6 only; other rounds
/// an absent owner person on Farmland, and the unplayed case never
/// offer. Candidates exclude virtual card spaces and Farmland itself;
/// an empty candidate list still offers the food alternative.
pub(crate) fn straw_hat_relocation_offers(game: &Game) -> Vec<ScheduledHomeEffect> {
    let mut offers = Vec::new();
    if !matches!(game.public.round, 3 | 6) {
        return offers;
    }
    for (owner, player) in game.public.players.iter().enumerate() {
        for id in &player.played_cards {
            let Some(card) = game.card_set.definition(id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                let CardEffect::ReturningHomeStrawHatRelocateOrFood = effect else {
                    continue;
                };
                if !game
                    .public
                    .round_placement_history
                    .has_active_worker_on(owner, Space::Farmland)
                    && game
                        .public
                        .space_occupant_owner
                        .get(&Space::Farmland)
                        .copied()
                        != Some(owner)
                {
                    continue;
                }
                let candidates = straw_hat_free_spaces(game, owner);
                offers.push(ScheduledHomeEffect {
                    stage: ReturningHomeStage::ReturningHomeStart,
                    owner,
                    card_id: id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::RelocateFarmlandWorkerOrFood {
                        candidate_spaces: candidates,
                    },
                });
            }
        }
    }
    offers
}

/// The last ordinary worker may belong to another seat. Quote only
/// the real E010 owner's unoccupied, currently available native spaces.
pub(crate) fn straw_hat_free_spaces(game: &Game, owner: usize) -> Vec<Space> {
    let mut quote = game.search_clone();
    quote.public.active_player = owner;
    quote
        .available_spaces_for_resume()
        .into_iter()
        .filter(|space| {
            !space.is_virtual_action_space()
                && *space != Space::Farmland
                && !game.public.used.contains(space)
                && game.public.space_occupants.get(space).copied().unwrap_or(0) == 0
                && !game
                    .public
                    .round_placement_history
                    .is_blocked_after_retrieval(*space)
        })
        .collect()
}

pub(crate) fn is_straw_hat_offer(pending: &PendingDecision) -> bool {
    matches!(pending.continuation, Continuation::ReturningHome(_))
        && pending.context["effect"]["op"]["op"] == "relocate_farmland_worker_or_food"
}

/// Whether `pending` is the D102 厩の見本作り return-stable choice: a
/// declinable `ReturningHomeOp::Choice` whose options are all
/// `ExtraHomeAction::ReturnStable`. Used by the resume path to open the
/// granted minor-improvement decision after an accepted return.
pub(crate) fn is_d102_return_stable_offer(pending: &PendingDecision) -> bool {
    if !matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "D102")
        || pending.context["type"] != RETURNING_HOME_DECISION_TYPE
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return false;
    }
    serde_json::from_value::<ScheduledHomeEffect>(
        pending
            .context
            .get("effect")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map(|effect| {
        matches!(effect.op, ReturningHomeOp::Choice { options, allow_decline: true }
        if !options.is_empty()
            && options.iter().all(|option| {
                matches!(
                    option.extra_action,
                    Some(ExtraHomeAction::ReturnStable { .. })
                )
            }))
    })
    .unwrap_or(false)
}

/// Minor-only candidates for the D102 granted Minor Improvement action:
/// hand minors the owner can pay for right now (cost and prerequisites
/// satisfied), in hand order. Mirrors the minor half of
/// `major_or_minor_improvement_options` (including the
/// `OnPlayChoiceGain` exclusion the granted action has no channel for),
/// without offering any market major — the printed grant is
/// 「小さい進歩」only.
pub(crate) fn d102_minor_improvement_options(
    game: &Game,
    owner: usize,
) -> Vec<crate::pending::MajorOrMinorOption> {
    let mut options = Vec::new();
    let hand = &game.cards.hands[owner];
    let player = &game.public.players[owner];
    let round = game.public.round;
    for card_id in hand {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::MinorImprovement {
            continue;
        }
        if card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayChoiceGain { .. }))
        {
            continue;
        }
        if !crate::cards::can_play(&game.card_set, card, player, round, 0) {
            continue;
        }
        let Some(cost) = crate::cards::card_costs(card, player, 0, None) else {
            continue;
        };
        options.push(crate::pending::MajorOrMinorOption::Minor {
            card_id: card_id.clone(),
            cost,
        });
    }
    options
}

/// Whether this pending is any returning-home decision (the shared
/// `returning_home_decision` custom payload) pausing on the
/// `ReturningHome` continuation. The Web layer uses this helper for the
/// generic offer view/answer (Issue #3947); dedicated views for specific
/// ops (apiary/steam-plow/curator/ale-benches/night-school/D102) are
/// matched earlier and keep their own shapes.
pub(crate) fn is_returning_home_decision(pending: &PendingDecision) -> bool {
    pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
        && matches!(&pending.kind, PendingKind::Custom { .. })
}

/// The paused effect carried by a returning-home decision, if it decodes.
pub(crate) fn returning_home_effect(pending: &PendingDecision) -> Option<ScheduledHomeEffect> {
    serde_json::from_value::<ScheduledHomeEffect>(pending.context.get("effect")?.clone()).ok()
}

pub(crate) fn is_night_school_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A152")
        && pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

pub(crate) fn keep_live_web_home_offer(pending: &PendingDecision) -> bool {
    is_pre_harvest_offer(pending)
        || pending.is_work_phase_rooms()
        || is_copy_offer(pending)
        || is_archway_offer(pending)
        || is_archway_b091_child(pending)
        || is_archway_b128_child(pending)
        || is_archway_b063_child(pending)
        || is_archway_c080_child(pending)
        || is_straw_hat_offer(pending)
        || is_ale_benches_offer(pending)
        || is_d102_return_stable_offer(pending)
        || is_d102_minor_child(pending)
        || (pending.player == 0 && is_returning_home_choice_offer(pending))
        || (pending.player == 0 && is_returning_home_optional_payment_offer(pending))
}

/// Whether `pending` is the minor-only child decision D102 opens after an
/// accepted stable return (source `D102`, parent RoundEnd continuation).
pub(crate) fn is_d102_minor_child(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "D102")
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

/// The paid Farmland use of D018 蒸気鋤.
pub(crate) fn is_paid_farmland_offer(pending: &PendingDecision) -> bool {
    matches!(pending.continuation, Continuation::ReturningHome(_))
        && pending.context["effect"]["op"]["op"] == "paid_farmland_use"
}

/// The E023 Apiary optional one-field sow.
pub(crate) fn is_apiary_sow_offer(pending: &PendingDecision) -> bool {
    matches!(pending.continuation, Continuation::ReturningHome(_))
        && pending.context["effect"]["op"]["op"] == "apiary_sow_one_field"
}

/// The frozen E023 candidate plantings carried by pending.
pub(crate) fn apiary_sow_offer_options(pending: &PendingDecision) -> Vec<crate::engine::Plant> {
    serde_json::from_value::<ScheduledHomeEffect>(
        pending
            .context
            .get("effect")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .ok()
    .and_then(|effect| match effect.op {
        ReturningHomeOp::ApiarySowOneField { options } => Some(options),
        _ => None,
    })
    .unwrap_or_default()
}

/// The harvest-start free occupation play of D097 無心する学生 (the shared
/// Night-School occupation op at fee 0, offered under the owner's own card).
pub(crate) fn is_d097_free_occupation_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "D097")
        && pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

/// C092 秋の母: the paid family-growth payment offered at the start of a
/// harvest (see [`harvest_start_optional_family_growth_effects`]).
pub(crate) fn is_c092_family_growth_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "C092")
        && pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

/// Any fee-0 free occupation offer of the shared
/// `ReturningHomeOp::NightSchoolOccupation` op, recognised by the op itself
/// rather than by the source card: D097 無心する学生's per-harvest play
/// (source `D097`) and C097 種子研究者's seed-pair play (source `C097`).
/// The paid A152 夜学生 offer carries its printed 1-food fee, so it never
/// matches this fee-0 predicate.
pub(crate) fn is_fee_zero_free_occupation_offer(pending: &PendingDecision) -> bool {
    if !matches!(&pending.kind, PendingKind::Custom { .. })
        || pending.context["type"] != RETURNING_HOME_DECISION_TYPE
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return false;
    }
    serde_json::from_value::<ScheduledHomeEffect>(
        pending
            .context
            .get("effect")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map(|effect| {
        matches!(
            effect.op,
            ReturningHomeOp::NightSchoolOccupation { food_cost: 0, .. }
        )
    })
    .unwrap_or(false)
}

/// Offers of the `AfterReturningHome` stage. Each one must be answered before
/// a harvest is planned.
pub(crate) fn is_pre_harvest_offer(pending: &PendingDecision) -> bool {
    is_night_school_offer(pending)
        || is_copy_offer(pending)
        || is_curator_offer(pending)
        || is_paid_farmland_offer(pending)
        || is_apiary_sow_offer(pending)
        || is_d097_free_occupation_offer(pending)
        || is_c092_family_growth_offer(pending)
        || is_fee_zero_free_occupation_offer(pending)
}

/// Whether a genuine final-work projection could open a pre-harvest
/// decision. In the pre-work state, the last worker may not yet occupy
/// the second seed space or may still be carrying the card in hand.
/// Do not evaluate completed-round trigger requirements until the actual
/// final action has been replayed. This is only a conservative probe
/// gate, never a grant or choices list.
pub(crate) fn may_open_pre_harvest_offer(game: &Game) -> bool {
    let possible_from_hand_or_played = game.public.players.iter().enumerate().any(|(owner, player)| {
        player
            .played_cards
            .iter()
            .chain(game.cards.hands.get(owner).into_iter().flatten())
            .any(|card_id| {
                card_id == "A152"
                    || game.card_set.definition(card_id).is_some_and(|card| {
                        card.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                CardEffect::ReturningHomeApiarySowOneField
                                    | CardEffect::ReturningHomeCopyEffect { .. }
                                    | CardEffect::ReturningHomePaidFarmlandUse { .. }
                                    | CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. }
                                    | CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. }
                                    | CardEffect::HarvestStartFreeOccupation
                                    | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
                            )
                        })
                    })
            })
    });
    // The last placement can itself play D130. Probe before that action,
    // but check ownership and Meeting Place history only after it commits.
    game.card_set.definition("D130").is_some()
        || (matches!(game.public.round, 7 | 9) && game.card_set.definition("E087").is_some())
        || (matches!(game.public.round, 7 | 9)
            && game.card_set.definition("E026").is_some()
            && game
                .public
                .players
                .iter()
                .any(|player| player.played_cards.iter().any(|id| id == "E026")))
        || game.card_set.definition("A100").is_some()
        || !apiary_sow_effects(game).is_empty()
        || !paid_farmland_effects(game).is_empty()
        || !free_farmland_effects(game).is_empty()
        || !harvest_start_free_occupation_effects(game).is_empty()
        || !harvest_start_optional_family_growth_effects(game).is_empty()
        || !seed_pair_free_occupation_effects(game).is_empty()
        || game
            .public
            .players
            .iter()
            .any(|player| player.played_cards.iter().any(|card| card == "A152"))
        || possible_from_hand_or_played
}

pub(crate) fn is_curator_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A100")
        && is_returning_home_optional_payment_offer(pending)
}

// Check the final placement records after any start-of-return relocations.
// This exchange must precede feeding, including in the last round.
pub(crate) fn curator_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    let stage = ReturningHomeStage::AfterReturningHome;
    let ctx = ReturningHomeContext::from_game(game, stage, None);
    let mut effects = Vec::new();
    for (owner, player) in game.public.players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = game.card_set.definition(card_id) else {
                continue;
            };
            for (order, effect) in card.effects.iter().enumerate() {
                if !matches!(effect, CardEffect::ReturningHomeCurator)
                    || ctx.workers_returned_from_accumulation_spaces(owner) < 3
                {
                    continue;
                }
                effects.push(ScheduledHomeEffect {
                    stage,
                    owner,
                    card_id: card_id.clone(),
                    effect_order: order as u16,
                    max_per_round: Some(1),
                    worker_index: None,
                    op: ReturningHomeOp::OptionalPayment {
                        cost: BTreeMap::from([(Good::Food, 1)]),
                        gain_goods: BTreeMap::new(),
                        gain_points: 1,
                        grant_to_others: None,
                        extra_action: None,
                        workerless_space: None,
                    },
                });
            }
        }
    }
    effects
}

pub(crate) fn is_ale_benches_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A029")
        && is_returning_home_optional_payment_offer(pending)
}

pub(crate) fn night_school_choices(
    pending: &PendingDecision,
) -> Option<Vec<NightSchoolOccupationChoice>> {
    if !is_night_school_offer(pending) && !is_fee_zero_free_occupation_offer(pending) {
        return None;
    }
    let effect: ScheduledHomeEffect =
        serde_json::from_value(pending.context.get("effect")?.clone()).ok()?;
    match effect.op {
        ReturningHomeOp::NightSchoolOccupation { choices, .. } => Some(choices),
        _ => None,
    }
}

pub(crate) fn is_night_school_paper_maker(pending: &PendingDecision) -> bool {
    pending.is_b109_occupation_offer()
        && pending.context["night_school_parent"] == true
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

pub(crate) fn night_school_site_manager(
    pending: &PendingDecision,
) -> Option<Vec<crate::pending::SiteManagerOption>> {
    if !matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "D095")
        || pending.context["type"] != "night_school_site_manager"
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return None;
    }
    serde_json::from_value(pending.context["options"].clone()).ok()
}

pub(crate) fn is_night_school_b088_fences(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::GrantedAction {
            source_card,
            action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
            optional: true,
            ..
        } if source_card == "B088"
    ) && matches!(pending.continuation, Continuation::ReturningHome(_))
}

pub(crate) fn night_school_fireplace(
    pending: &PendingDecision,
) -> Option<Vec<crate::pending::ImprovementOption>> {
    if !matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A139")
        || pending.context["type"] != "night_school_fireplace"
        || !matches!(pending.continuation, Continuation::ReturningHome(_))
    {
        return None;
    }
    serde_json::from_value(pending.context["options"].clone()).ok()
}

pub(crate) fn night_school_field_bonus(pending: &PendingDecision) -> Option<&str> {
    use crate::harvest_window_and_adjacency::{HarvestFollowUpAction, HarvestSubStage};
    let PendingKind::HarvestDecisionWindow(window) = &pending.kind else {
        return None;
    };
    let offer = &window.offer;
    (offer.stage == HarvestSubStage::FieldPhaseAfterFields
        && offer.optional
        && offer.follow_up == Some(HarvestFollowUpAction::BonusPointExchange)
        && matches!(offer.card_id.as_str(), "C029" | "C098"))
    .then_some(offer.card_id.as_str())
}

pub(crate) const NIGHT_SCHOOL_HARVEST_TYPE: &str = "night_school_harvest";

pub(crate) fn is_night_school_harvest(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A152")
        && pending.context["type"] == NIGHT_SCHOOL_HARVEST_TYPE
        && matches!(pending.continuation, Continuation::None)
}

pub(crate) fn night_school_decline() -> crate::pending::PendingResolution {
    crate::pending::PendingResolution::Custom {
        payload: serde_json::json!({ "action": "decline" }),
    }
}

/// Sort simultaneous returning-home effects into canonical deterministic order:
/// 1. `stage`
/// 2. `worker_index` (ascending, `None` before `Some`)
/// 3. Clockwise seat offset from `start_player`
/// 4. Play order (`played_cards` index for that owner, or `usize::MAX` if absent)
/// 5. Lexicographic `card_id`
/// 6. `effect_order`
pub fn sort_simultaneous_effects(
    effects: &mut [ScheduledHomeEffect],
    start_player: usize,
    players: &[Player],
) {
    let n = players.len().max(1);
    effects.sort_by(|a, b| {
        let seat_a = (a.owner + n - (start_player % n)) % n;
        let seat_b = (b.owner + n - (start_player % n)) % n;
        let card_pos_a = players
            .get(a.owner)
            .and_then(|p| p.played_cards.iter().position(|id| id == &a.card_id))
            .unwrap_or(usize::MAX);
        let card_pos_b = players
            .get(b.owner)
            .and_then(|p| p.played_cards.iter().position(|id| id == &b.card_id))
            .unwrap_or(usize::MAX);
        (
            a.stage,
            a.worker_index,
            seat_a,
            card_pos_a,
            &a.card_id,
            a.effect_order,
        )
            .cmp(&(
                b.stage,
                b.worker_index,
                seat_b,
                card_pos_b,
                &b.card_id,
                b.effect_order,
            ))
    });
}

fn can_afford(player: &Player, cost: &BTreeMap<Good, u32>) -> bool {
    cost.iter()
        .all(|(&good, &amount)| player.supply.get(good) >= amount)
}

fn pay_cost(player: &mut Player, cost: &BTreeMap<Good, u32>) -> Result<(), String> {
    if !can_afford(player, cost) {
        return Err("insufficient resources for returning-home payment".into());
    }
    for (&good, &amount) in cost {
        let cur = player.supply.get(good);
        player.supply.set(good, cur - amount);
    }
    Ok(())
}

fn grant_goods(player: &mut Player, goods: &BTreeMap<Good, u32>) {
    for (&good, &amount) in goods {
        if amount > 0 {
            let cur = player.supply.get(good);
            player.supply.set(good, cur + amount);
        }
    }
}

fn resolve_other_players(
    public: &PublicState,
    owner: usize,
    filter: &OtherPlayerFilter,
) -> Vec<usize> {
    let n = public.players.len();
    let start = public.start_player % n.max(1);
    let mut clockwise = Vec::with_capacity(n);
    for offset in 0..n {
        let seat = (start + offset) % n;
        if seat != owner {
            clockwise.push(seat);
        }
    }
    match filter {
        OtherPlayerFilter::AllOthers => clockwise,
        OtherPlayerFilter::SpecificPlayers { players } => clockwise
            .into_iter()
            .filter(|seat| players.contains(seat))
            .collect(),
        OtherPlayerFilter::OwnersWhoUsedSpaces { spaces } => clockwise
            .into_iter()
            .filter(|&seat| {
                public
                    .returning_home
                    .placements
                    .iter()
                    .any(|rec| rec.owner == seat && spaces.contains(&rec.space))
            })
            .collect(),
    }
}

fn apply_grant_to_others(
    public: &mut PublicState,
    owner: usize,
    filter: &OtherPlayerFilter,
    good: Good,
    amount: u32,
) {
    if amount == 0 {
        return;
    }
    let recipients = resolve_other_players(public, owner, filter);
    for seat in recipients {
        let cur = public.players[seat].supply.get(good);
        public.players[seat].supply.set(good, cur + amount);
    }
}

fn apply_extra_action(
    public: &mut PublicState,
    owner: usize,
    action: &ExtraHomeAction,
) -> Result<(), String> {
    let player = public
        .players
        .get_mut(owner)
        .ok_or_else(|| format!("invalid owner {owner}"))?;
    match action {
        ExtraHomeAction::FamilyGrowth { requires_room } => {
            if *requires_room && player.rooms() <= player.family as usize {
                return Err("family growth requires an empty room".into());
            }
            if player.family >= 5 {
                return Err("family is already at maximum size 5".into());
            }
            player.family += 1;
            player.newborns += 1;
        }
        ExtraHomeAction::PlayMinorImprovement => {
            // Recorded in `granted_extra_actions` below so downstream card/UI layers can consume it.
        }
        ExtraHomeAction::PlowField { cell } => {
            let slot = player
                .farm
                .get_mut(*cell)
                .ok_or_else(|| format!("invalid farm cell {cell}"))?;
            if slot.tile != Tile::Empty || slot.stable {
                return Err(format!("cell {cell} is not an empty farm space"));
            }
            slot.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        ExtraHomeAction::ReturnStable { cell, gain_goods } => {
            let slot = player
                .farm
                .get_mut(*cell)
                .ok_or_else(|| format!("invalid farm cell {cell}"))?;
            if !slot.stable {
                return Err(format!("cell {cell} has no stable to return"));
            }
            if slot.stable_animal.is_some() {
                return Err(format!("cell {cell} stable holds an animal"));
            }
            slot.stable = false;
            grant_goods(player, gain_goods);
        }
        ExtraHomeAction::SpecialBreed {
            animal,
            grain,
            allow_field_grain,
        } => {
            if crate::breeding::special_breed_species(player, *grain, *allow_field_grain, *animal)
                .is_none()
            {
                return Err("special breed requires an eligible animal and payable grain".into());
            }
        }
        ExtraHomeAction::TakeFieldVegetable { cell } => {
            if !matches!(
                player.farm.get(*cell).map(|slot| slot.tile),
                Some(Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining,
                }) if remaining >= 1
            ) {
                return Err(format!("cell {cell} is not a planted vegetable field"));
            }
            crate::field_crop_ops::pop_crop(&mut player.farm, *cell, 1)
                .map_err(|e| format!("cannot take a vegetable from field {cell}: {e}"))?;
        }
    }
    public
        .returning_home
        .granted_extra_actions
        .push((owner, action.clone()));
    Ok(())
}

fn apply_workerless_space_use(
    public: &mut PublicState,
    owner: usize,
    _space: Space,
    cost: &BTreeMap<Good, u32>,
    effect: &WorkerlessSpaceEffect,
) -> Result<(), String> {
    let player = public
        .players
        .get_mut(owner)
        .ok_or_else(|| format!("invalid owner {owner}"))?;
    pay_cost(player, cost)?;
    match effect {
        WorkerlessSpaceEffect::PlowField { cell } => {
            let slot = player
                .farm
                .get_mut(*cell)
                .ok_or_else(|| format!("invalid farm cell {cell}"))?;
            if slot.tile != Tile::Empty || slot.stable {
                return Err(format!("cell {cell} is not an empty farm space"));
            }
            slot.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        WorkerlessSpaceEffect::GainGoods { goods } => {
            grant_goods(player, goods);
        }
    }
    // Crucially: workerless space usage does NOT add to `used`, `space_occupants`,
    // or `workers_placed`.
    Ok(())
}

/// Execute a batch of returning-home / round-end effects for `stage` in canonical
/// deterministic order.
///
/// - Enforces per-round activation caps (`max_per_round`).
/// - Returns `Transition::Paused` with a `PendingDecision` and
///   `Continuation::ReturningHome` whenever an effect requires player input
///   (`OptionalPayment` or `Choice`).
/// - Marks `stage` completed in `game.public.returning_home.completed_stages`
///   once the queue finishes without pausing.
pub fn execute_returning_home_queue(
    game: &mut Game,
    stage: ReturningHomeStage,
    mut effects: Vec<ScheduledHomeEffect>,
) -> Result<Transition, String> {
    if game.public.returning_home.is_stage_completed(stage) {
        return Ok(Transition::Completed);
    }
    sort_simultaneous_effects(&mut effects, game.public.start_player, &game.public.players);
    execute_sorted_queue(game, stage, effects, 0)
}

fn execute_sorted_queue(
    game: &mut Game,
    stage: ReturningHomeStage,
    effects: Vec<ScheduledHomeEffect>,
    mut already_applied_count: usize,
) -> Result<Transition, String> {
    for (idx, effect) in effects.iter().enumerate() {
        if let Some(limit) = effect.max_per_round {
            if game
                .public
                .returning_home
                .stage_use_count(&effect.card_id, effect.stage)
                >= limit
            {
                continue;
            }
        }
        if effect.owner >= game.public.players.len() {
            return Err(format!("invalid effect owner {}", effect.owner));
        }
        match &effect.op {
            ReturningHomeOp::Gain { goods, points } => {
                let p = &mut game.public.players[effect.owner];
                grant_goods(p, goods);
                p.bonus_points += *points;
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::GainIf {
                condition,
                good,
                amount,
            } => {
                let ctx = ReturningHomeContext::from_game(game, stage, effect.worker_index);
                if condition.stage() != stage || !condition.holds(&ctx, effect.owner) {
                    continue;
                }
                let recipient = &mut game.public.players[effect.owner];
                let before_family = recipient.family;
                recipient.supply.gain(*good, *amount);
                if *good == Good::Grain {
                    crate::card_events::settle_grain_receipt(
                        recipient,
                        &mut game.public.card_accumulations,
                        &mut game.public.card_uses_game,
                        game.public.round,
                        *amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                    crate::card_events::settle_family_growth(game, effect.owner, before_family)?;
                }
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::GainPointsPerNewbornFromSpace {
                space,
                points_per_newborn,
            } => {
                // A035 水泳教室: 2 bonus points per newborn (新生児) whose
                // placement at the accumulation space 漁 returned home this
                // round. The count is read at execution from the
                // placement.newborn@1 attribution, so "simultaneously
                // returned" is exactly the newborns the Fishing placements'
                // actions created; zero attributed newborns grant nothing
                // (spec case `A035-not-triggered`).
                let ctx = ReturningHomeContext::from_game(game, stage, effect.worker_index);
                let count = ctx.placement_newborns_at(effect.owner, *space);
                if count == 0 {
                    continue;
                }
                let points =
                    points_per_newborn.saturating_mul(i32::try_from(count).unwrap_or(i32::MAX));
                game.public.players[effect.owner].bonus_points += points;
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::GrantToOthers {
                recipient_filter,
                good,
                amount,
            } => {
                apply_grant_to_others(
                    &mut game.public,
                    effect.owner,
                    recipient_filter,
                    *good,
                    *amount,
                );
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::ExtraAction { action } => {
                // An extra family-growth action is an actual Family Growth
                // action for listeners such as E113 教母 even though it does
                // not come from a growth action space. Settle before moving
                // on to the next queued effect, mirroring the GainIf grain
                // receipt above.
                let before_family = game.public.players[effect.owner].family;
                apply_extra_action(&mut game.public, effect.owner, action)?;
                crate::card_events::settle_family_growth(game, effect.owner, before_family)?;
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::WorkerlessSpaceUse {
                space,
                cost,
                effect: ws_effect,
            } => {
                apply_workerless_space_use(
                    &mut game.public,
                    effect.owner,
                    *space,
                    cost,
                    ws_effect,
                )?;
                game.public
                    .returning_home
                    .increment_stage_use(&effect.card_id, effect.stage);
                already_applied_count += 1;
            }
            ReturningHomeOp::OptionalPayment {
                cost, extra_action, ..
            } => {
                // Skip if player cannot afford the optional payment.
                if !can_afford(&game.public.players[effect.owner], cost) {
                    continue;
                }
                // Never offer a paid growth that the exact application
                // cannot execute: family cap or an empty-room requirement,
                // including earlier growth in the same returning-home queue.
                if let Some(ExtraHomeAction::FamilyGrowth { requires_room }) = extra_action {
                    let player = &game.public.players[effect.owner];
                    if player.family >= 5
                        || (*requires_room && player.rooms() <= player.family as usize)
                    {
                        continue;
                    }
                }
                let remaining = effects[idx + 1..].to_vec();
                let decision = build_returning_home_pending(
                    game,
                    effect,
                    stage,
                    remaining,
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::ApiarySowOneField { .. } => {
                // Recompute at execution: an earlier effect in this queue may
                // have spent the last crop or sown the last empty field.
                let options = apiary_sow_options(&game.public.players[effect.owner]);
                if options.is_empty() {
                    continue;
                }
                let mut effect = effect.clone();
                effect.op = ReturningHomeOp::ApiarySowOneField { options };
                let decision = build_returning_home_pending(
                    game,
                    &effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::PaidFarmlandUse { cost } => {
                let player = &game.public.players[effect.owner];
                if !can_afford(player, cost) || !crate::engine::available_field(player) {
                    continue;
                }
                let decision = build_returning_home_pending(
                    game,
                    effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::NightSchoolOccupation { food_cost, .. }
                if already_applied_count > 0 =>
            {
                // An offer answered earlier in this queue can have spent the
                // goods a listed occupation needed.
                let choices = night_school_occupation_choices(game, effect.owner, *food_cost);
                if choices.is_empty() {
                    continue;
                }
                let mut effect = effect.clone();
                effect.op = ReturningHomeOp::NightSchoolOccupation {
                    food_cost: *food_cost,
                    choices,
                };
                let decision = build_returning_home_pending(
                    game,
                    &effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::RelocateFarmlandWorkerOrFood { .. } => {
                let decision = build_returning_home_pending(
                    game,
                    effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                // E010: expose the relocation candidates on the pending
                // payload so the deciding player (and tests) can read them.
                let mut decision = decision;
                if let PendingKind::Custom { payload, .. } = &mut decision.kind {
                    if let ReturningHomeOp::RelocateFarmlandWorkerOrFood { candidate_spaces } =
                        &effect.op
                    {
                        payload["candidate_spaces"] = serde_json::to_value(candidate_spaces)
                            .unwrap_or(serde_json::Value::Null);
                    }
                }
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::RelocateArchwayWorker { .. } => {
                let decision = build_returning_home_pending(
                    game,
                    effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                // D051: expose the relocation candidates on the pending
                // payload so the deciding player (and tests) can read them.
                let mut decision = decision;
                if let PendingKind::Custom { payload, .. } = &mut decision.kind {
                    if let ReturningHomeOp::RelocateArchwayWorker { candidate_spaces } = &effect.op
                    {
                        payload["candidate_spaces"] = serde_json::to_value(candidate_spaces)
                            .unwrap_or(serde_json::Value::Null);
                    }
                }
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::CopyRoundSpace { .. }
            | ReturningHomeOp::NightSchoolOccupation { .. } => {
                let decision = build_returning_home_pending(
                    game,
                    effect,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::Choice {
                options,
                allow_decline,
            } => {
                let owner = effect.owner;
                // Recompute field-vegetable options at execution: an earlier
                // choice in this same queue (A058/A070 together) may have
                // taken the last vegetable from a field that was planted
                // when the option list was frozen.
                let options: Vec<ReturningHomeChoiceOption> = options
                    .iter()
                    .filter(|opt| match &opt.extra_action {
                        Some(ExtraHomeAction::TakeFieldVegetable { cell }) => matches!(
                            game.public
                                .players
                                .get(owner)
                                .and_then(|player| player.farm.get(*cell))
                                .map(|slot| slot.tile),
                            Some(Tile::Field {
                                crop: Some(Crop::Vegetable),
                                remaining,
                            }) if remaining >= 1
                        ),
                        _ => true,
                    })
                    .cloned()
                    .collect();
                if options.is_empty() {
                    continue;
                }
                let owned_clay = game
                    .public
                    .count_owned_good_including_card_storage(owner, Good::Clay);
                let any_affordable = options.iter().any(|opt| {
                    if opt.discard_all_clay {
                        owned_clay > 0
                    } else {
                        can_afford(&game.public.players[owner], &opt.cost)
                    }
                });
                if !any_affordable && !allow_decline {
                    continue;
                }
                if !any_affordable {
                    // Only decline is possible; no decision needed.
                    continue;
                }
                let remaining = effects[idx + 1..].to_vec();
                let mut effect = effect.clone();
                effect.op = ReturningHomeOp::Choice {
                    options,
                    allow_decline: *allow_decline,
                };
                let decision = build_returning_home_pending(
                    game,
                    &effect,
                    stage,
                    remaining,
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
        }
    }
    game.public.returning_home.mark_stage_completed(stage);
    Ok(Transition::Completed)
}

fn build_returning_home_pending(
    game: &mut Game,
    effect: &ScheduledHomeEffect,
    stage: ReturningHomeStage,
    pending_effects: Vec<ScheduledHomeEffect>,
    already_applied_count: usize,
) -> Result<PendingDecision, String> {
    let id = game.next_decision_id;
    game.next_decision_id += 1;
    let state_hash_before = game.state_hash();
    let context = serde_json::json!({
        "type": RETURNING_HOME_DECISION_TYPE,
        "effect": effect,
    });
    let payload = serde_json::json!({
        "type": RETURNING_HOME_DECISION_TYPE,
        "stage": stage,
        "card_id": effect.card_id,
    });
    Ok(PendingDecision {
        id,
        player: effect.owner,
        kind: PendingKind::Custom {
            source_card: effect.card_id.clone(),
            payload,
        },
        state_hash_before,
        context,
        continuation: Continuation::ReturningHome(Box::new(ReturningHomeContinuation {
            stage,
            pending_effects,
            resume_round: game.public.round,
            worker_index: effect.worker_index,
            already_applied_count,
        })),
    })
}

/// Apply a player's resolution to a paused returning-home `PendingDecision`.
/// Called by `Game::apply_pending_resolution`.
pub fn apply_returning_home_resolution(
    game: &mut Game,
    pending: &PendingDecision,
    payload: &serde_json::Value,
) -> Result<(), String> {
    let effect: ScheduledHomeEffect = serde_json::from_value(
        pending
            .context
            .get("effect")
            .cloned()
            .ok_or("missing effect in returning-home pending context")?,
    )
    .map_err(|e| format!("invalid effect in returning-home pending context: {e}"))?;

    let resolution: ReturningHomeResolution = serde_json::from_value(payload.clone())
        .map_err(|e| format!("invalid returning-home resolution payload: {e}"))?;

    if effect.owner != pending.player {
        return Err("returning-home pending player mismatch".into());
    }

    match (&effect.op, resolution) {
        (ReturningHomeOp::CopyRoundSpace { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (ReturningHomeOp::CopyRoundSpace { space }, ReturningHomeResolution::Accept) => {
            let detail = serde_json::from_value(payload["detail"].clone())
                .map_err(|e| format!("invalid copied action detail: {e}"))?;
            let action = crate::engine::Action {
                space: *space,
                detail,
            };
            // No placement, occupancy or before/after worker hooks.
            game.execute_work(effect.owner, &action)?;
            if game.pending.is_some() {
                return Err("copied action requires a nested decision".into());
            }
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (ReturningHomeOp::RelocateArchwayWorker { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (
            ReturningHomeOp::RelocateArchwayWorker { candidate_spaces },
            ReturningHomeResolution::Accept,
        ) => {
            // D051 Archway (Issue #3724): the occupant moves from Archway
            // onto the chosen unoccupied space and uses it once. The
            // target must still be in the offered candidate list; the
            // relocation itself refuses an occupied target, keeping the
            // whole resolution atomic on the caller's transaction clone.
            let target: Space = serde_json::from_value(payload["space"].clone())
                .map_err(|e| format!("invalid Archway relocation target: {e}"))?;
            if !candidate_spaces.contains(&target) {
                return Err("Archway relocation target was not offered".into());
            }
            let occupant = effect.owner;
            if !archway_free_spaces(game, occupant).contains(&target) {
                return Err(
                    "Archway relocation target is no longer available to its occupant".into(),
                );
            }
            // Explicit ordinary Farmland choice. Other target detail kinds
            // remain on their existing route until their continuation is wired.
            let detail = if target == Space::Farmland {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Plow { .. }) => detail,
                    _ => return Err("Archway Farmland requires an explicit plow cell".into()),
                }
            } else if matches!(target, Space::Lessons | Space::ExtraLessons) {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::PlayOccupation { .. }) => detail,
                    _ => return Err("Archway Lessons requires an explicit occupation".into()),
                }
            } else if target == Space::ResourceMarket && game.config.players == 3 {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::MarketChoice(Good::Reed | Good::Stone)) => {
                        detail
                    }
                    _ => return Err("Archway resource market requires reed or stone".into()),
                }
            } else if matches!(
                target,
                Space::SheepMarket | Space::PigMarket | Space::CattleMarket | Space::AnimalMarket
            ) {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Animals(_)) => detail,
                    _ => {
                        return Err("Archway animal market requires an explicit animal plan".into())
                    }
                }
            } else if target == Space::DayLaborer {
                match payload.get("detail") {
                    None | Some(serde_json::Value::Null) => crate::engine::Detail::None,
                    Some(value) => {
                        match serde_json::from_value::<crate::engine::Detail>(value.clone()) {
                            Ok(detail @ crate::engine::Detail::None)
                            | Ok(
                                detail @ crate::engine::Detail::DayLaborerGain(
                                    Good::Grain | Good::Vegetable,
                                ),
                            ) => detail,
                            _ => {
                                return Err(
                                    "Archway Day Laborer requires an available native gain".into()
                                )
                            }
                        }
                    }
                }
            } else if target == Space::GrainUtilization {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Sow { bake: 0, .. }) if matches!(&detail, crate::engine::Detail::Sow { plantings, .. } if !plantings.is_empty()) => {
                        detail
                    }
                    Ok(detail @ crate::engine::Detail::SowDetailed { .. }) if matches!(&detail, crate::engine::Detail::SowDetailed { plantings, baking } if !plantings.is_empty() || !baking.is_empty()) => {
                        detail
                    }
                    _ => {
                        return Err(
                            "Archway grain utilization requires explicit sow or bake allocations"
                                .into(),
                        )
                    }
                }
            } else if target == Space::Cultivation {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Cultivate { .. }) => detail,
                    _ => {
                        return Err(
                            "Archway cultivation requires explicit ordinary cultivation".into()
                        )
                    }
                }
            } else if target == Space::Fencing {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Fence { .. })
                    | Ok(detail @ crate::engine::Detail::FenceDetailed { .. }) => detail,
                    _ => return Err("Archway fencing requires explicit pasture regions".into()),
                }
            } else if target == Space::FarmExpansion {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Build { .. }) => detail,
                    _ => {
                        return Err(
                            "Archway construction requires explicit rooms and stables".into()
                        )
                    }
                }
            } else if target == Space::FarmRedevelopment {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(detail @ crate::engine::Detail::Renovate { bonus_improvement: None, instant_bake: 0, .. }) => detail,
                    Ok(detail @ crate::engine::Detail::RenovateDetailed { bonus_improvement: None, purchase_mode: crate::engine::PurchaseMode::Auto, .. })
                        if matches!(&detail, crate::engine::Detail::RenovateDetailed { instant_baking, .. } if instant_baking.is_empty()) => detail,
                    _ => return Err("Archway farm redevelopment requires ordinary renovation and optional fencing".into()),
                }
            } else if target == Space::HouseRedevelopment {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(
                        detail @ crate::engine::Detail::Renovate {
                            instant_bake: 0,
                            ..
                        },
                    ) if matches!(&detail, crate::engine::Detail::Renovate { pastures, .. } if pastures.is_empty()) => {
                        detail
                    }
                    Ok(detail @ crate::engine::Detail::RenovateAndPlayMinor { .. })
                        if matches!(&detail, crate::engine::Detail::RenovateAndPlayMinor { pastures, .. } if pastures.is_empty()) => detail,
                    Ok(detail @ crate::engine::Detail::RenovateDetailed { .. })
                        if matches!(&detail, crate::engine::Detail::RenovateDetailed {
                            bonus_improvement: Some(crate::model::Improvement::Hearth4 | crate::model::Improvement::Hearth5),
                            instant_baking,
                            purchase_mode: crate::engine::PurchaseMode::Pay | crate::engine::PurchaseMode::Exchange(_),
                            pastures, occupancy: None,
                        } if instant_baking.is_empty() && pastures.is_empty()) => detail,
                    _ => return Err("Archway house redevelopment requires ordinary renovation and optional improvement".into()),
                }
            } else if target == Space::FamilyGrowthWithRoom {
                match payload.get("detail") {
                    None | Some(serde_json::Value::Null) => crate::engine::Detail::None,
                    Some(value) => {
                        match serde_json::from_value::<crate::engine::Detail>(value.clone()) {
                            Ok(detail @ crate::engine::Detail::None)
                            | Ok(detail @ crate::engine::Detail::GrowWithMinor { .. }) => detail,
                            _ => {
                                return Err(
                                    "Archway family growth requires an explicit minor or no minor"
                                        .into(),
                                )
                            }
                        }
                    }
                }
            } else if target == Space::MajorImprovement {
                match serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone()) {
                    Ok(
                        detail @ crate::engine::Detail::Buy {
                            instant_bake: 0, ..
                        },
                    )
                    | Ok(detail @ crate::engine::Detail::PlayMinor { .. }) => detail,
                    Ok(detail @ crate::engine::Detail::BuyWithMode { .. })
                        if matches!(&detail, crate::engine::Detail::BuyWithMode {
                            improvement: crate::model::Improvement::Hearth4 | crate::model::Improvement::Hearth5,
                            instant_baking,
                            mode: crate::engine::PurchaseMode::Pay | crate::engine::PurchaseMode::Exchange(_),
                        } if instant_baking.is_empty()) =>
                    {
                        detail
                    }
                    _ => {
                        return Err(
                            "Archway improvement requires an explicit purchase or minor".into()
                        )
                    }
                }
            } else if target == Space::MeetingPlace {
                match payload.get("detail") {
                    None | Some(serde_json::Value::Null) => crate::engine::Detail::None,
                    Some(value) => {
                        match serde_json::from_value::<crate::engine::Detail>(value.clone()) {
                            Ok(detail @ crate::engine::Detail::None)
                            | Ok(detail @ crate::engine::Detail::PlayMinor { .. }) => detail,
                            _ => {
                                return Err(
                                    "Archway Meeting Place requires a minor or no improvement"
                                        .into(),
                                )
                            }
                        }
                    }
                }
            } else {
                if payload.get("detail").is_some_and(|value| {
                    !value.is_null()
                        && serde_json::from_value::<crate::engine::Detail>(value.clone()).ok()
                            != Some(crate::engine::Detail::None)
                }) {
                    return Err("Archway target detail is not supported by this route".into());
                }
                crate::engine::Detail::None
            };
            let second = crate::engine::Action {
                space: target,
                detail,
            };
            // Validate the target before mutating anything so a refused
            // move leaves the live game (and pending) untouched.
            {
                let probe = game.public.clone();
                let mut probe_game_public = probe;
                crate::worker_relocation::relocate_worker(
                    &mut probe_game_public,
                    occupant,
                    Space::Archway,
                    target,
                    crate::worker_relocation::WorkerRelocationMode::MoveAndVacate {
                        ignore_occupancy: false,
                    },
                )?;
            }
            if target == Space::Lessons && pending.context["archway_b063_already_answered"] != true
            {
                if let Some((mut child, _, _, _)) = crate::card_events::dispatch_before_work_step(
                    &game.card_set,
                    occupant,
                    &second,
                    &game.public.players,
                    &game.cards.hands,
                    &game.public.improvement_market,
                    game.public.round,
                    &mut game.event_budget,
                    &mut game.public.card_uses,
                    &mut game.public.card_uses_game,
                    &game.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
                    0,
                    game.public.workers_placed[occupant] + 1,
                )? {
                    child.context["archway_b063_resume"] =
                        serde_json::to_value(ArchwayB063Resume {
                            parent: pending.clone(),
                            payload: payload.clone(),
                        })
                        .map_err(|e| e.to_string())?;
                    child.continuation = pending.continuation.clone();
                    if !is_archway_b063_child(&child) {
                        return Err(
                            "Archway Lessons requires an unsupported before-work choice".into()
                        );
                    }
                    game.pending = Some(child);
                    return Ok(());
                }
            }
            if matches!(
                target,
                Space::GrainUtilization
                    | Space::Cultivation
                    | Space::HouseRedevelopment
                    | Space::FarmRedevelopment
            ) && crate::card_events::dispatch_before_work_step(
                &game.card_set,
                occupant,
                &second,
                &game.public.players,
                &game.cards.hands,
                &game.public.improvement_market,
                game.public.round,
                &mut game.event_budget,
                &mut game.public.card_uses,
                &mut game.public.card_uses_game,
                &game.card_use_limits,
                crate::pending::BeforeWorkStage::Actor,
                0,
                0,
                game.public.workers_placed[occupant] + 1,
            )?
            .is_some()
            {
                return Err("Archway sowing requires a nested before-work choice".into());
            }
            crate::worker_relocation::relocate_worker(
                &mut game.public,
                occupant,
                Space::Archway,
                target,
                crate::worker_relocation::WorkerRelocationMode::MoveAndVacate {
                    ignore_occupancy: false,
                },
            )?;
            game.public
                .space_occupancy_ledger
                .move_latest_worker(Space::Archway, target, occupant);
            game.public
                .card_action_spaces
                .clear_occupied_by(&effect.card_id);
            let before = game.public.players[occupant].clone();
            let goods = game.public.accumulations.clone();
            let animals = game.public.animal_accumulations.clone();
            game.execute_relocated_worker_with_field_gains(&before, &second)?;
            if game.pending.is_some() {
                return Err("Archway target requires a nested decision".into());
            }
            let (transition, step) = game.apply_post_work_card_effects(
                occupant,
                &second,
                &before,
                crate::engine::PostWorkMode::Commit(
                    matches!(
                        target,
                        Space::FarmExpansion
                            | Space::Fencing
                            | Space::GrainUtilization
                            | Space::Cultivation
                            | Space::HouseRedevelopment
                            | Space::FarmRedevelopment
                            | Space::SheepMarket
                            | Space::PigMarket
                            | Space::CattleMarket
                            | Space::AnimalMarket
                    ) || (target == Space::ResourceMarket && game.config.players == 3)
                        || (target == Space::MajorImprovement
                            && before.played_cards.iter().any(|id| id == "B128")),
                ),
                &goods,
                &animals,
            )?;
            if let Transition::Paused(mut child) = transition {
                if target == Space::MajorImprovement
                    && step == Some(crate::pending::ChainStep::AfterWorker)
                    && child.player == occupant
                    && child.context["phase"] == "After"
                    && child.context.get("ordered_effects").is_none()
                    && archway_b128_kind(&child.kind)
                {
                    let after = crate::pending::ChainPosition {
                        card_index: child.context["card_index"]
                            .as_u64()
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or("missing Archway B128 card cursor")?,
                        effect_index: child.context["effect_index"]
                            .as_u64()
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or("missing Archway B128 effect cursor")?,
                    };
                    child.context["archway_b128_resume"] =
                        serde_json::to_value(ArchwayB091Resume {
                            owner: occupant,
                            action: second,
                            previous_player: before,
                            accumulations: goods,
                            animal_accumulations: animals,
                            after,
                        })
                        .map_err(|err| err.to_string())?;
                    child.continuation = pending.continuation.clone();
                    validate_archway_b128_quote(game, &child)?;
                    game.pending = Some(*child);
                    return Ok(());
                }
                if matches!(
                    (&target, &second.detail),
                    (Space::Farmland, crate::engine::Detail::Plow { .. })
                        | (
                            Space::Cultivation,
                            crate::engine::Detail::Cultivate { plow: Some(_), .. }
                        )
                ) && step == Some(crate::pending::ChainStep::FinishPlacement)
                    && child.player == occupant
                    && matches!(&child.kind,PendingKind::SpendResource{source_card,optional:true,..} if source_card=="C080")
                {
                    child.context["archway_c080_action"] =
                        serde_json::to_value(&second).map_err(|err| err.to_string())?;
                    child.context["archway_c080_previous"] =
                        serde_json::to_value(&before).map_err(|err| err.to_string())?;
                    child.context["archway_c080_child"] = serde_json::Value::Bool(true);
                    child.continuation = pending.continuation.clone();
                    let newborn_delta = game.public.players[occupant]
                        .newborns
                        .saturating_sub(before.newborns);
                    game.public.returning_home.attribute_archway_newborns(
                        occupant,
                        target,
                        newborn_delta,
                    );
                    game.public
                        .returning_home
                        .increment_stage_use(&effect.card_id, effect.stage);
                    game.pending = Some(*child);
                    return Ok(());
                }
                if target != Space::DayLaborer
                    || step != Some(crate::pending::ChainStep::AfterWorker)
                    || child.player != occupant
                    || child.context["phase"] != "After"
                    || child.context.get("ordered_effects").is_some()
                    || !matches!(&child.kind,PendingKind::PlowFields {source_card,trigger_space:Space::DayLaborer,amount:1,cost:None,..} if source_card=="B091")
                {
                    return Err("unresolved Archway relocation follow-up choice".into());
                }
                let after = crate::pending::ChainPosition {
                    card_index: child.context["card_index"]
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .ok_or("missing Archway card cursor")?,
                    effect_index: child.context["effect_index"]
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .ok_or("missing Archway effect cursor")?,
                };
                child.context["archway_b091_resume"] = serde_json::to_value(ArchwayB091Resume {
                    owner: occupant,
                    action: second,
                    previous_player: before,
                    accumulations: goods,
                    animal_accumulations: animals,
                    after,
                })
                .map_err(|e| e.to_string())?;
                child.continuation = pending.continuation.clone();
                game.pending = Some(*child);
                // The parent continuation takes ownership of this child.
                // Stage use is charged only when its native suffix completes.
                return Ok(());
            }
            let newborn_delta = game.public.players[occupant]
                .newborns
                .saturating_sub(before.newborns);
            game.public
                .returning_home
                .attribute_archway_newborns(occupant, target, newborn_delta);
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (
            ReturningHomeOp::RelocateFarmlandWorkerOrFood { .. },
            ReturningHomeResolution::Decline,
        ) => Ok(()),
        (
            ReturningHomeOp::RelocateFarmlandWorkerOrFood { candidate_spaces },
            ReturningHomeResolution::Accept,
        ) => {
            // E010 Straw Hat (Issue #3605): the person on Farmland moves
            // onto the chosen unoccupied space and uses it once. The
            // target must still be in the offered candidate list; the
            // relocation itself refuses an occupied target, keeping the
            // whole resolution atomic on the caller's transaction clone.
            let target: Space = serde_json::from_value(payload["space"].clone())
                .map_err(|e| format!("invalid Straw Hat relocation target: {e}"))?;
            if !candidate_spaces.contains(&target) {
                return Err("Straw Hat relocation target was not offered".into());
            }
            let owner = effect.owner;
            if !straw_hat_free_spaces(game, owner).contains(&target) {
                return Err(
                    "Straw Hat relocation target is no longer available to the owner".into(),
                );
            }
            let detail = match payload.get("detail") {
                None => crate::engine::Detail::None,
                Some(value) => serde_json::from_value(value.clone())
                    .map_err(|err| format!("invalid Straw Hat action detail: {err}"))?,
            };
            let second = crate::engine::Action {
                space: target,
                detail,
            };
            // Validate the target before mutating anything so a refused
            // move leaves the live game (and pending) untouched.
            {
                let probe = game.public.clone();
                let mut probe_game_public = probe;
                crate::worker_relocation::relocate_worker(
                    &mut probe_game_public,
                    owner,
                    Space::Farmland,
                    target,
                    crate::worker_relocation::WorkerRelocationMode::MoveAndVacate {
                        ignore_occupancy: false,
                    },
                )?;
            }
            crate::worker_relocation::relocate_worker(
                &mut game.public,
                owner,
                Space::Farmland,
                target,
                crate::worker_relocation::WorkerRelocationMode::MoveAndVacate {
                    ignore_occupancy: false,
                },
            )?;
            game.public
                .space_occupancy_ledger
                .move_latest_worker(Space::Farmland, target, owner);
            let before = game.public.players[owner].clone();
            let goods = game.public.accumulations.clone();
            let animals = game.public.animal_accumulations.clone();
            let last_worker = game.public.active_player;
            game.public.active_player = owner;
            game.execute_worker_with_field_gains(&before, &second)?;
            let ordinal = game
                .public
                .round_placement_history
                .records
                .iter()
                .rev()
                .find(|r| r.player == owner && r.currently_occupies(target))
                .map_or(game.public.workers_placed[owner], |r| r.player_ordinal);
            let (transition, step) = game.apply_post_work_card_effects(
                owner,
                &second,
                &before,
                crate::engine::PostWorkMode::Relocated(ordinal, true),
                &goods,
                &animals,
            )?;
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            let child = match transition {
                Transition::Completed => game.pending.take(),
                Transition::Paused(child) => Some(*child),
            };
            if let Some(mut child) = child {
                let Continuation::ReturningHome(home) = &pending.continuation else {
                    return Err("missing Straw Hat home queue".into());
                };
                let index = |key: &str| child.context[key].as_u64().unwrap_or(0) as usize;
                let after = crate::pending::ChainPosition {
                    card_index: index("card_index"),
                    effect_index: index("effect_index"),
                };
                let phase = if child.context["phase"] == "After" {
                    crate::card_events::TriggerPhase::After
                } else {
                    crate::card_events::TriggerPhase::Interrupt
                };
                child.context["straw_hat_parent"] = serde_json::to_value(StrawHatParent {
                    home: home.clone(),
                    last_worker,
                    manual_harvest: payload["manual_harvest"] == true,
                })
                .map_err(|err| err.to_string())?;
                child.continuation = Continuation::PostWork {
                    player: owner,
                    resume: crate::pending::PostWorkResume {
                        step: step.unwrap_or(crate::pending::ChainStep::AfterWorker),
                        phase,
                        after,
                        space_applied: true,
                        optional_tail_next: 0,
                        optional_tail_eligible: None,
                    },
                    completion: Box::new(crate::pending::WorkCompletion {
                        action: second,
                        previous_player: before,
                        placement: Some(crate::pending::PlacementSnapshot {
                            ordinal,
                            accumulations: goods,
                            animal_accumulations: animals,
                        }),
                        harvest_plans: None,
                        breeding_plans: None,
                        site_manager_baked: false,
                        a097_bake_cancelled: false,
                        logged_before: String::new(),
                    }),
                };
                child.id = game.next_decision_id;
                game.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
                child.state_hash_before = game.state_hash();
                game.pending = Some(child);
            } else {
                game.public.active_player = last_worker;
            }
            Ok(())
        }
        (
            ReturningHomeOp::RelocateFarmlandWorkerOrFood { .. },
            ReturningHomeResolution::ChooseOption { index: 0 },
        ) => {
            // E010 Straw Hat (Issue #3605): the printed food alternative
            // (option 0 is the food choice offered alongside the
            // relocation targets). The person stays on Farmland and the
            // owner gains 1 food; no second action is taken.
            let player = &mut game.public.players[effect.owner];
            let food = player.supply.get(crate::model::Good::Food);
            player.supply.set(crate::model::Good::Food, food + 1);
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (ReturningHomeOp::PaidFarmlandUse { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (ReturningHomeOp::ApiarySowOneField { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (ReturningHomeOp::ApiarySowOneField { options }, ReturningHomeResolution::Accept) => {
            let planting: crate::engine::Plant = serde_json::from_value(payload["detail"].clone())
                .map_err(|e| format!("invalid Apiary planting: {e}"))?;
            // The chosen planting must be one of the frozen candidates; the
            // canonical sow then re-validates it against the live farm, so a
            // stale or tampered answer is refused instead of planting
            // elsewhere (the A115 precedent).
            if !options.contains(&planting) {
                return Err("Apiary planting was not offered".into());
            }
            {
                let player = &mut game.public.players[effect.owner];
                crate::engine::sow(player, std::slice::from_ref(&planting))?;
            }
            let player = &game.public.players[effect.owner];
            let sow_payload = crate::sow_hooks::SowPayload::from_plantings(
                player,
                None,
                false,
                std::slice::from_ref(&planting),
                &[],
            );
            game.dispatch_after_sow_with_payload(effect.owner, sow_payload)?;
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (ReturningHomeOp::PaidFarmlandUse { cost }, ReturningHomeResolution::Accept) => {
            let detail: crate::engine::Detail =
                serde_json::from_value(payload["detail"].clone())
                    .map_err(|e| format!("invalid Farmland detail: {e}"))?;
            pay_cost(&mut game.public.players[effect.owner], cost)?;
            // No placement, occupancy or before/after worker hooks.
            game.execute_work(
                effect.owner,
                &crate::engine::Action {
                    space: Space::Farmland,
                    detail,
                },
            )?;
            if game.pending.is_some() {
                return Err("paid Farmland use requires a nested decision".into());
            }
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (ReturningHomeOp::NightSchoolOccupation { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (
            ReturningHomeOp::NightSchoolOccupation { food_cost, choices },
            ReturningHomeResolution::ChooseOption { index },
        ) => {
            let card = choices
                .get(index)
                .ok_or("invalid Night-School Student occupation")?;
            game.play_night_school_occupation_with_fee(
                effect.owner,
                &card.card_id,
                card.option,
                *food_cost,
            )?;
            if game
                .pending
                .as_ref()
                .is_some_and(|child| !child.is_b109_occupation_offer())
            {
                return Err(
                    "nested Night-School Student occupation choice is not supported".into(),
                );
            }
            Ok(())
        }
        (ReturningHomeOp::OptionalPayment { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (
            ReturningHomeOp::OptionalPayment {
                cost,
                gain_goods,
                gain_points,
                grant_to_others,
                extra_action,
                workerless_space,
            },
            ReturningHomeResolution::Accept,
        ) => {
            {
                let p = &mut game.public.players[effect.owner];
                pay_cost(p, cost)?;
                grant_goods(p, gain_goods);
                p.bonus_points += *gain_points;
            }
            if let Some((filter, good, amount)) = grant_to_others {
                apply_grant_to_others(&mut game.public, effect.owner, filter, *good, *amount);
            }
            if let Some(action) = extra_action {
                let before_family = game.public.players[effect.owner].family;
                apply_extra_action(&mut game.public, effect.owner, action)?;
                crate::card_events::settle_family_growth(game, effect.owner, before_family)?;
            }
            if let Some((space, ws_effect)) = workerless_space {
                apply_workerless_space_use(
                    &mut game.public,
                    effect.owner,
                    *space,
                    &BTreeMap::new(),
                    ws_effect,
                )?;
            }
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (ReturningHomeOp::Choice { allow_decline, .. }, ReturningHomeResolution::Decline) => {
            if !allow_decline {
                return Err("this returning-home choice cannot be declined".into());
            }
            Ok(())
        }
        (
            ReturningHomeOp::Choice { options, .. },
            ReturningHomeResolution::ChooseOption { index },
        ) => {
            let opt = options
                .get(index)
                .ok_or_else(|| format!("choice index {index} out of bounds"))?;
            if opt.discard_all_clay {
                game.public
                    .discard_all_owned_good_including_card_storage(effect.owner, Good::Clay);
            } else {
                let p = &mut game.public.players[effect.owner];
                pay_cost(p, &opt.cost)?;
            }
            {
                let p = &mut game.public.players[effect.owner];
                grant_goods(p, &opt.gain_goods);
                p.bonus_points += opt.gain_points;
            }
            if let Some(action) = &opt.extra_action {
                let before_family = game.public.players[effect.owner].family;
                apply_extra_action(&mut game.public, effect.owner, action)?;
                crate::card_events::settle_family_growth(game, effect.owner, before_family)?;
                if let ExtraHomeAction::ReturnStable { gain_goods, .. } = action {
                    let grain = gain_goods.get(&Good::Grain).copied().unwrap_or(0);
                    crate::card_events::settle_game_grain_receipt(
                        game,
                        effect.owner,
                        grain,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                if matches!(action, ExtraHomeAction::SpecialBreed { .. }) {
                    crate::card_events::award_animal_acquisition_bonuses(
                        &game.card_set,
                        &mut game.public.players[effect.owner],
                    )?;
                }
            }
            if let Some((space, ws_effect)) = &opt.workerless_space {
                apply_workerless_space_use(
                    &mut game.public,
                    effect.owner,
                    *space,
                    &BTreeMap::new(),
                    ws_effect,
                )?;
            }
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        _ => Err("resolution action does not match paused returning-home operation".into()),
    }
}

/// Resume a paused returning-home continuation starting strictly at the next
/// unexecuted effect (never re-applying prior stages or effects).
pub fn resume_returning_home_continuation(
    game: &mut Game,
    cont: ReturningHomeContinuation,
) -> Result<Transition, String> {
    if game.public.round != cont.resume_round {
        return Err(format!(
            "returning-home resume round mismatch: expected {}, got {}",
            cont.resume_round, game.public.round
        ));
    }
    if game.public.returning_home.is_stage_completed(cont.stage) {
        return Err(format!(
            "returning-home stage {:?} is already completed",
            cont.stage
        ));
    }
    execute_sorted_queue(
        game,
        cont.stage,
        cont.pending_effects,
        cont.already_applied_count + 1,
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod e020_active_occupancy_regressions {
    use super::*;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, ConstructionPayment, Detail};
    use crate::model::Config;
    use crate::pending::PendingResolution;

    #[test]
    fn e020_checks_actual_swagman_destination_not_original_work_space() {
        for source in [Space::GrainSeeds, Space::FarmExpansion] {
            let set = card_set_for_game(3, true);
            let named = ["A129", "E020"];
            let mut hands = vec![named.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
            for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
                let mut pool = set
                    .definitions
                    .iter()
                    .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()))
                    .map(|card| card.id.clone());
                hands[0].extend(pool.by_ref().take(6));
                hands[1].extend(pool.by_ref().take(7));
                hands[2].extend(pool.take(7));
            }
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed: 1,
                    additional_action_space_enabled: false,
                },
                set,
                hands,
                0,
            )
            .unwrap();
            for round in 1..=8 {
                let first = match round {
                    1 => (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "A129".into(),
                        },
                    ),
                    2 => (
                        Space::MeetingPlace,
                        Detail::PlayMinor {
                            card_id: "E020".into(),
                        },
                    ),
                    _ => (Space::DayLaborer, Detail::None),
                };
                let last = if round < 3 {
                    Space::DayLaborer
                } else {
                    Space::GrainSeeds
                };
                for (space, detail) in [
                    first,
                    (Space::Fishing, Detail::None),
                    (Space::ClayPit, Detail::None),
                    (Space::Forest, Detail::None),
                    (Space::ReedBank, Detail::None),
                    (last, Detail::None),
                ] {
                    game.apply(Action { space, detail }).unwrap();
                }
            }
            assert_eq!(game.public.round, 9);
            assert_eq!(game.public.active_player, 0);
            game.apply(Action {
                space: source,
                detail: Detail::WithConstructionPayment {
                    detail: Box::new(Detail::Build {
                        rooms: vec![],
                        stables: vec![4],
                    }),
                    payment: ConstructionPayment::SwagmanBuild,
                },
            })
            .unwrap();
            for space in [Space::Fishing, Space::ClayPit, Space::VegetableSeeds] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            let at_grain = source == Space::FarmExpansion;
            assert_eq!(
                game.public
                    .round_placement_history
                    .has_active_worker_on(0, Space::GrainSeeds),
                at_grain
            );
            assert!(game
                .public
                .round_placement_history
                .has_active_worker_on(0, Space::VegetableSeeds));
            assert_eq!(
                free_farmland_effects(&game)
                    .iter()
                    .filter(|e| e.card_id == "E020" && e.owner == 0)
                    .count(),
                usize::from(at_grain)
            );
            game.apply(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .unwrap();
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                })
                .unwrap();
            if at_grain {
                assert!(matches!(&transition,Transition::Paused(pending)
                    if is_paid_farmland_offer(pending) && pending.player==0));
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"action":"decline"}),
                })
                .unwrap();
            } else {
                assert!(matches!(transition, Transition::Completed));
            }
            assert_eq!(game.public.round, 10);
            assert_eq!(
                Game::load_json(&game.save_json().unwrap()).unwrap().public,
                game.public
            );
        }
    }
}
