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
use crate::model::{Crop, Game, Good, Player, PublicState, Space, Tile, HARVEST_ROUNDS};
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
        });
    }

    /// Accumulate positive supply deltas gained by `player` during a work-phase action.
    ///
    /// Deltas are **net** per action (`after - before`, only when `after > before`),
    /// not gross gains: a good gained and consumed within the same action is not
    /// counted. Consumers (e.g. `A053` Claypipe's resource threshold) must read
    /// `work_phase_gains` with this net semantics in mind.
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

/// Building resources (wood, clay, reed, stone) — used by e.g. A053 Claypipe.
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

    /// Number of people (adults or newborns) owned by `player` returning from `space`.
    pub fn workers_returned_from_space(&self, player: usize, space: Space) -> usize {
        self.public
            .returning_home
            .placements
            .iter()
            .filter(|rec| rec.owner == player && rec.space == space)
            .count()
    }

    /// Whether ANY player had a person return from `space` this round.
    pub fn any_worker_returned_from_space(&self, space: Space) -> bool {
        self.public
            .returning_home
            .placements
            .iter()
            .any(|rec| rec.space == space)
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
                    && is_any_accumulation_space(rec.space, self.players, self.card_mode)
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
    /// during the current round's work phase (A053 Claypipe).
    pub fn work_phase_building_resources_gained(&self, player: usize) -> u32 {
        BUILDING_RESOURCES
            .iter()
            .map(|&good| self.work_phase_good_gained(player, good))
            .sum()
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
    /// A151 pilot: copy the native Sheep Market pile without using the space.
    MinstrelSheep {
        amount: u32,
    },
    /// The native sow/bake effect, not placement or space use.
    MinstrelGrainUtilization,
    MinstrelFencing,
    MinstrelFenceResult {
        card_id: String,
        effect_index: usize,
        previous: Box<Player>,
    },
    MinstrelFenceOrder {
        cards: [String; 2],
        positions: [usize; 2],
    },
    MinstrelFenceStable {
        sites: Vec<usize>,
        wood_cost: u32,
    },
    MinstrelFenceExchange {
        card_id: String,
        payload: serde_json::Value,
    },
    MinstrelImprovement,
    MinstrelFurrows {
        options: Vec<crate::engine::Plant>,
    },
    MinstrelSeedAlmanac {
        sites: Vec<usize>,
        cost: (Good, u32),
    },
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
    ExtraAction {
        action: ExtraHomeAction,
    },
    /// Use an action space without placing a worker (does not touch `used` or `workers_placed`).
    WorkerlessSpaceUse {
        space: Space,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        cost: BTreeMap<Good, u32>,
        effect: WorkerlessSpaceEffect,
    },
}

/// Mandatory conditions whose timing is part of their printed rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReturningHomeGainCondition {
    OwnerSupplyExceeds { good: Good, than: Good },
    BothSpacesOccupied { first: Space, second: Space },
}

impl ReturningHomeGainCondition {
    fn stage(self) -> ReturningHomeStage {
        match self {
            Self::OwnerSupplyExceeds { .. } => ReturningHomeStage::DuringReturningHome,
            Self::BothSpacesOccupied { .. } => ReturningHomeStage::ReturningHomeStart,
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
                let CardEffect::ReturningHomeGainIf {
                    condition,
                    good,
                    amount,
                } = effect
                else {
                    continue;
                };
                if condition.stage() == stage {
                    effects.push(ScheduledHomeEffect {
                        stage,
                        owner,
                        card_id: card_id.clone(),
                        effect_order: order as u16,
                        max_per_round: None,
                        worker_index: None,
                        op: ReturningHomeOp::GainIf {
                            condition: *condition,
                            good: *good,
                            amount: *amount,
                        },
                    });
                }
            }
        }
    }
    effects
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
            .play_occupation_with_fee(owner, &choice.card_id, choice.option, food_cost, None, None)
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

/// Order for the two action results on Grain Utilization ("and/or").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MinstrelGrainOrder {
    #[default]
    SowThenBake,
    BakeThenSow,
}

/// Optional card choices submitted with the same native sow/bake plan.
/// None / false explicitly decline the respective optional benefit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinstrelGrainAddons {
    #[serde(default)]
    pub order: MinstrelGrainOrder,
    #[serde(default)]
    pub d017_cell: Option<usize>,
    #[serde(default)]
    pub d066_exchange: bool,
}

/// Structured resolution payload passed inside `PendingResolution::Custom { payload }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ReturningHomeResolution {
    Accept,
    Decline,
    ChooseOption {
        index: usize,
    },
    PlaceMinstrelSheep {
        plan: crate::engine::AnimalPlan,
    },
    BuyMinstrelImprovement {
        detail: crate::engine::Detail,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        d066_exchange: Option<bool>,
    },
    BuildMinstrelFences {
        detail: crate::engine::Detail,
    },
    MinstrelFenceOrder {
        first: String,
    },
    MinstrelFurrows {
        planting: Option<crate::engine::Plant>,
    },
    MinstrelSeedAlmanac {
        site: Option<usize>,
    },
    MinstrelFenceStable {
        site: Option<usize>,
    },
    MinstrelFenceExchange {
        accept: bool,
    },
    ResolveMinstrelGrain {
        plantings: Vec<crate::engine::Plant>,
        baking: Vec<crate::engine::BakeAllocation>,
        #[serde(default)]
        addons: MinstrelGrainAddons,
    },
}

/// Context tag stored inside `PendingDecision::context["type"]`.
pub const RETURNING_HOME_DECISION_TYPE: &str = "returning_home_decision";

fn minstrel_round_space(game: &Game, owner: usize) -> Option<Space> {
    use crate::model::RoundCard;
    let player = game.public.players.get(owner)?;
    let limit = player.played_cards.iter().find_map(|id| {
        if id != "A151" {
            return None;
        }
        game.card_set
            .definition(id)?
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::ReturningHomeCopyEffect { max_round } => Some(*max_round),
                _ => None,
            })
    })?;
    let mut vacant = game
        .public
        .revealed
        .iter()
        .take(usize::from(limit.min(4)))
        .filter_map(|card| {
            let space = match card {
                RoundCard::MajorImprovement => Space::MajorImprovement,
                RoundCard::Fencing => Space::Fencing,
                RoundCard::GrainUtilization => Space::GrainUtilization,
                RoundCard::SheepMarket => Space::SheepMarket,
                _ => return None,
            };
            (game
                .public
                .space_occupants
                .get(&space)
                .copied()
                .unwrap_or(0)
                == 0)
                .then_some(space)
        });
    let only_space = vacant.next()?;
    vacant.next().is_none().then_some(only_space)
}

fn minstrel_sheep_amount(game: &Game, owner: usize) -> Option<u32> {
    if minstrel_round_space(game, owner)? != Space::SheepMarket {
        return None;
    }
    game.public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .filter(|&n| n > 0)
}

pub(crate) fn minstrel_effects(game: &Game) -> Vec<ScheduledHomeEffect> {
    (0..game.public.players.len())
        .filter_map(|owner| {
            let op = match minstrel_round_space(game, owner)? {
                Space::SheepMarket => ReturningHomeOp::MinstrelSheep {
                    amount: minstrel_sheep_amount(game, owner)?,
                },
                Space::MajorImprovement => ReturningHomeOp::MinstrelImprovement,
                Space::Fencing if game.can_copy_minstrel_fencing(owner) => {
                    ReturningHomeOp::MinstrelFencing
                }
                Space::GrainUtilization if game.can_copy_minstrel_grain(owner) => {
                    ReturningHomeOp::MinstrelGrainUtilization
                }
                _ => return None,
            };
            Some((owner, op))
        })
        .map(|(owner, op)| ScheduledHomeEffect {
            card_id: "A151".into(),
            owner,
            stage: ReturningHomeStage::ReturningHomeStart,
            effect_order: 0,
            worker_index: None,
            max_per_round: Some(1),
            op,
        })
        .collect()
}

pub(crate) fn is_minstrel_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A151")
        && pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

pub(crate) fn minstrel_offer_amount(pending: &PendingDecision) -> Option<u32> {
    if !is_minstrel_offer(pending) {
        return None;
    }
    let effect: ScheduledHomeEffect =
        serde_json::from_value(pending.context.get("effect")?.clone()).ok()?;
    match effect.op {
        ReturningHomeOp::MinstrelSheep { amount } if amount > 0 => Some(amount),
        _ => None,
    }
}

pub(crate) fn is_minstrel_seed_almanac_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending) && pending.context["effect"]["op"]["op"] == "minstrel_seed_almanac"
}

pub(crate) fn minstrel_seed_almanac_followup(
    game: &Game,
    owner: usize,
    before: &Player,
    detail: &crate::engine::Detail,
) -> Option<ScheduledHomeEffect> {
    use crate::engine::Detail;
    let inner = match detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        detail => detail,
    };
    let id = match inner {
        Detail::PlayMinor { card_id }
        | Detail::PlayMinorChoice { card_id, .. }
        | Detail::PlayMinorCostOption { card_id, .. }
        | Detail::PlayMinorWithPlow { card_id, .. }
        | Detail::PlayMinorWithRoundSpaces { card_id, .. } => card_id,
        _ => return None,
    };
    let player = &game.public.players[owner];
    // The selector uses Space only to decode the kind of play. The returned
    // pending is not used as a worker event; only its cost and sites survive.
    let played = Detail::PlayMinor {
        card_id: id.clone(),
    };
    let mut after = None;
    loop {
        let (pos, offered) = crate::field_sow_special_ops::after_minor_plow_offer(
            &game.card_set,
            before,
            player,
            Space::MajorImprovement,
            &played,
            after,
        )?;
        after = Some(pos);
        if let PendingKind::PlowFields {
            source_card,
            valid_sites,
            cost: Some(cost),
            ..
        } = offered.kind
        {
            if source_card == "E018" {
                let sites = valid_sites
                    .into_iter()
                    .filter(|&site| crate::engine::plow_at(&mut player.clone(), site, true).is_ok())
                    .collect::<Vec<_>>();
                if sites.is_empty() {
                    return None;
                }
                return Some(ScheduledHomeEffect {
                    owner,
                    card_id: "A151".into(),
                    stage: ReturningHomeStage::ReturningHomeStart,
                    effect_order: 0,
                    worker_index: None,
                    max_per_round: None,
                    op: ReturningHomeOp::MinstrelSeedAlmanac { sites, cost },
                });
            }
        }
    }
}

pub(crate) fn is_minstrel_furrows_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending) && pending.context["effect"]["op"]["op"] == "minstrel_furrows"
}

pub(crate) fn minstrel_furrows_followup(
    game: &mut Game,
    owner: usize,
    before: &Player,
) -> Result<Option<ScheduledHomeEffect>, String> {
    let player = &game.public.players[owner];
    if before.played_cards.iter().any(|id| id == "D003")
        || !player.played_cards.iter().any(|id| id == "D003")
        || !game
            .card_set
            .definition("D003")
            .is_some_and(crate::on_play_real_actions::is_furrows)
    {
        return Ok(None);
    }
    let options = crate::on_play_real_actions::furrows_sow_options(player);
    if options.is_empty() {
        crate::on_play_real_actions::finish_furrows(game, owner, None)?;
        return Ok(None);
    }
    Ok(Some(ScheduledHomeEffect {
        owner,
        card_id: "A151".into(),
        stage: ReturningHomeStage::ReturningHomeStart,
        effect_order: 0,
        worker_index: None,
        max_per_round: None,
        op: ReturningHomeOp::MinstrelFurrows { options },
    }))
}

pub(crate) fn is_minstrel_improvement_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending) && pending.context["effect"]["op"]["op"] == "minstrel_improvement"
}

pub(crate) fn minstrel_fence_results(
    game: &Game,
    owner: usize,
    previous: &Player,
) -> Result<Vec<ScheduledHomeEffect>, String> {
    let current = &game.public.players[owner];
    if current.fences.len() <= previous.fences.len() {
        return Ok(Vec::new());
    }
    let mut effects = Vec::new();
    let mut simultaneous_choices = Vec::new();
    for card_id in &previous.played_cards {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        for (effect_index, effect) in card
            .effects
            .iter()
            .enumerate()
            .filter(|(_, effect)| crate::card_events::is_minstrel_fence_result(effect))
        {
            if matches!(
                effect,
                CardEffect::AfterFenceBuildStable { .. }
                    | CardEffect::AfterFenceBuildExchange { .. }
            ) && crate::card_events::dispatch_minstrel_fence_result(
                &mut game.search_clone(),
                owner,
                previous,
                card_id,
                effect_index,
            )?
            .is_some()
            {
                simultaneous_choices.push((effects.len(), card_id.clone()));
            }
            effects.push(ScheduledHomeEffect {
                owner,
                card_id: "A151".into(),
                stage: ReturningHomeStage::ReturningHomeStart,
                // This suffix is already in played-card/effect order.
                effect_order: 0,
                worker_index: None,
                max_per_round: None,
                op: ReturningHomeOp::MinstrelFenceResult {
                    card_id: card_id.clone(),
                    effect_index,
                    previous: Box::new(previous.clone()),
                },
            });
        }
    }
    if let [(first, first_card), (second, second_card)] = simultaneous_choices.as_slice() {
        if first_card != second_card {
            effects.insert(
                0,
                ScheduledHomeEffect {
                    owner,
                    card_id: "A151".into(),
                    stage: ReturningHomeStage::ReturningHomeStart,
                    effect_order: 0,
                    worker_index: None,
                    max_per_round: None,
                    op: ReturningHomeOp::MinstrelFenceOrder {
                        cards: [first_card.clone(), second_card.clone()],
                        // Positions in the continuation, after this order choice.
                        positions: [*first, *second],
                    },
                },
            );
        }
    }
    Ok(effects)
}

/// Reorder only the two offered slots. Mandatory reactions and the rest of
/// Returning Home keep their relative order. Their live conditions are
/// evaluated after this answer, not taken from the discarded probe.
pub(crate) fn reorder_minstrel_fence_suffix(
    pending: &PendingDecision,
    payload: &serde_json::Value,
    effects: &mut [ScheduledHomeEffect],
) -> Result<(), String> {
    let effect: ScheduledHomeEffect =
        serde_json::from_value(pending.context["effect"].clone()).map_err(|err| err.to_string())?;
    let ReturningHomeOp::MinstrelFenceOrder { cards, positions } = effect.op else {
        return Err("not a Minstrel fence order choice".into());
    };
    let answer: ReturningHomeResolution =
        serde_json::from_value(payload.clone()).map_err(|err| err.to_string())?;
    let first = match answer {
        ReturningHomeResolution::MinstrelFenceOrder { first } => first,
        ReturningHomeResolution::Decline => cards[0].clone(), // headless deterministic order
        _ => return Err("invalid first fence result".into()),
    };
    if !cards.contains(&first) || positions[0] >= positions[1] {
        return Err("invalid first fence result".into());
    }
    for (id, pos) in cards.iter().zip(positions) {
        if !effects.get(pos).is_some_and(|effect| {
            effect.owner == pending.player
                && matches!(&effect.op, ReturningHomeOp::MinstrelFenceResult { card_id, .. } if card_id == id)
        }) {
            return Err("stale Minstrel fence result order".into());
        }
    }
    if first == cards[1] {
        effects.swap(positions[0], positions[1]);
    }
    Ok(())
}

pub(crate) fn minstrel_fence_child(pending: &PendingDecision) -> Option<&'static str> {
    if !is_minstrel_offer(pending) {
        return None;
    }
    match pending.context["effect"]["op"]["op"].as_str()? {
        "minstrel_fence_order" => Some("minstrel_fence_order"),
        "minstrel_fence_stable" => Some("minstrel_fence_stable"),
        "minstrel_fence_exchange" => Some("minstrel_fence_exchange"),
        _ => None,
    }
}

pub(crate) fn is_minstrel_fence_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending) && pending.context["effect"]["op"]["op"] == "minstrel_fencing"
}

pub(crate) fn is_minstrel_grain_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending)
        && pending.context["effect"]["op"]["op"] == "minstrel_grain_utilization"
}

pub(crate) fn is_live_returning_home_offer(pending: &PendingDecision) -> bool {
    is_minstrel_offer(pending) || is_night_school_offer(pending)
}

pub(crate) fn is_night_school_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == "A152")
        && pending.context["type"] == RETURNING_HOME_DECISION_TYPE
        && matches!(pending.continuation, Continuation::ReturningHome(_))
}

pub(crate) fn night_school_choices(
    pending: &PendingDecision,
) -> Option<Vec<NightSchoolOccupationChoice>> {
    if !is_night_school_offer(pending) {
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
                let supply = &mut game.public.players[effect.owner].supply;
                supply.gain(*good, *amount);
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
                apply_extra_action(&mut game.public, effect.owner, action)?;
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
            ReturningHomeOp::OptionalPayment { cost, .. } => {
                // Skip if player cannot afford the optional payment.
                if !can_afford(&game.public.players[effect.owner], cost) {
                    continue;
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
            ReturningHomeOp::MinstrelFenceResult {
                card_id,
                effect_index,
                previous,
            } => {
                let Some(offer) = crate::card_events::dispatch_minstrel_fence_result(
                    game,
                    effect.owner,
                    previous,
                    card_id,
                    *effect_index,
                )?
                else {
                    continue;
                };
                let op = match offer.kind {
                    PendingKind::BuildStable {
                        valid_sites,
                        wood_cost,
                        ..
                    } => ReturningHomeOp::MinstrelFenceStable {
                        sites: valid_sites,
                        wood_cost,
                    },
                    PendingKind::Custom {
                        source_card,
                        payload,
                    } if payload["action"] == "after_fence_build_exchange" => {
                        ReturningHomeOp::MinstrelFenceExchange {
                            card_id: source_card,
                            payload,
                        }
                    }
                    _ => return Err("unsupported Minstrel fence result choice".into()),
                };
                let child = ScheduledHomeEffect {
                    op,
                    ..effect.clone()
                };
                let decision = build_returning_home_pending(
                    game,
                    &child,
                    stage,
                    effects[idx + 1..].to_vec(),
                    already_applied_count,
                )?;
                game.pending = Some(decision.clone());
                return Ok(Transition::Paused(Box::new(decision)));
            }
            ReturningHomeOp::MinstrelSheep { .. }
            | ReturningHomeOp::MinstrelFenceOrder { .. }
            | ReturningHomeOp::MinstrelFenceStable { .. }
            | ReturningHomeOp::MinstrelFenceExchange { .. }
            | ReturningHomeOp::MinstrelFencing
            | ReturningHomeOp::MinstrelImprovement
            | ReturningHomeOp::MinstrelFurrows { .. }
            | ReturningHomeOp::MinstrelSeedAlmanac { .. }
            | ReturningHomeOp::MinstrelGrainUtilization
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
                let any_affordable = options
                    .iter()
                    .any(|opt| can_afford(&game.public.players[effect.owner], &opt.cost));
                if !any_affordable && !allow_decline {
                    continue;
                }
                if !any_affordable {
                    // Only decline is possible; no decision needed.
                    continue;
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
        (
            ReturningHomeOp::MinstrelFenceOrder { .. },
            ReturningHomeResolution::MinstrelFenceOrder { .. } | ReturningHomeResolution::Decline,
        ) => Ok(()),
        (
            ReturningHomeOp::MinstrelFenceStable { .. }
            | ReturningHomeOp::MinstrelFenceExchange { .. },
            ReturningHomeResolution::Decline,
        )
        | (ReturningHomeOp::MinstrelImprovement, ReturningHomeResolution::Decline)
        | (ReturningHomeOp::MinstrelFencing, ReturningHomeResolution::Decline)
        | (ReturningHomeOp::MinstrelSheep { .. }, ReturningHomeResolution::Decline)
        | (ReturningHomeOp::MinstrelGrainUtilization, ReturningHomeResolution::Decline)
        | (ReturningHomeOp::NightSchoolOccupation { .. }, ReturningHomeResolution::Decline) => {
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelFenceStable { sites, wood_cost },
            ReturningHomeResolution::MinstrelFenceStable { site },
        ) => {
            if let Some(site) = site {
                if !sites.contains(&site)
                    || !crate::engine::stable_site_available(
                        &game.public.players[effect.owner],
                        site,
                    )
                {
                    return Err("stable site is not available".into());
                }
                crate::engine::build_free_stable(
                    &mut game.public.players[effect.owner],
                    site,
                    *wood_cost,
                )?;
            }
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelFenceExchange { card_id, payload },
            ReturningHomeResolution::MinstrelFenceExchange { accept },
        ) => {
            let mut child = pending.clone();
            child.kind = PendingKind::Custom {
                source_card: card_id.clone(),
                payload: payload.clone(),
            };
            crate::card_events::apply_after_worker_optional_decision(
                &child,
                &mut game.public.players[effect.owner],
                &mut game.delayed_well,
                &mut game.public.well_food_schedule,
                None,
                game.public.round,
                accept,
            )
        }
        (ReturningHomeOp::MinstrelSeedAlmanac { .. }, ReturningHomeResolution::Decline) => Ok(()),
        (
            ReturningHomeOp::MinstrelSeedAlmanac { sites, cost },
            ReturningHomeResolution::MinstrelSeedAlmanac { site },
        ) => {
            if let Some(site) = site {
                if !sites.contains(&site) {
                    return Err("plot is not an offered Seed Almanac site".into());
                }
                let player = &mut game.public.players[effect.owner];
                player.supply.pay(cost.0, cost.1)?;
                crate::engine::plow_at(player, site, true)?;
            }
            Ok(())
        }
        (ReturningHomeOp::MinstrelFurrows { .. }, ReturningHomeResolution::Decline) => {
            crate::on_play_real_actions::finish_furrows(game, effect.owner, None)
        }
        (
            ReturningHomeOp::MinstrelFurrows { options },
            ReturningHomeResolution::MinstrelFurrows { planting },
        ) => {
            if planting.as_ref().is_some_and(|plant| {
                !options.contains(plant)
                    || !crate::on_play_real_actions::furrows_sow_options(
                        &game.public.players[effect.owner],
                    )
                    .contains(plant)
            }) {
                return Err("D003 planting is not an offered legal choice".into());
            }
            crate::on_play_real_actions::finish_furrows(game, effect.owner, planting.as_ref())?;
            crate::card_animal_hold::enforce_capacity(
                &mut game.public.players[effect.owner],
                &game.card_set.definitions,
            );
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelImprovement,
            ReturningHomeResolution::BuyMinstrelImprovement {
                detail,
                d066_exchange,
            },
        ) => {
            if minstrel_round_space(game, effect.owner) != Some(Space::MajorImprovement) {
                return Err("Minstrel Major Improvement is no longer available".into());
            }
            game.execute_minstrel_improvement_with_exchange(effect.owner, &detail, d066_exchange)?;
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelFencing,
            ReturningHomeResolution::BuildMinstrelFences { detail },
        ) => {
            if minstrel_round_space(game, effect.owner) != Some(Space::Fencing) {
                return Err("Minstrel Fencing is no longer available".into());
            }
            game.execute_minstrel_fencing(effect.owner, &detail)?;
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelGrainUtilization,
            ReturningHomeResolution::ResolveMinstrelGrain {
                plantings,
                baking,
                addons,
            },
        ) => {
            if minstrel_round_space(game, effect.owner) != Some(Space::GrainUtilization) {
                return Err("Minstrel Grain Utilization is no longer available".into());
            }
            game.execute_minstrel_grain(effect.owner, &plantings, &baking, addons)?;
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (
            ReturningHomeOp::MinstrelSheep { amount },
            ReturningHomeResolution::PlaceMinstrelSheep { plan },
        ) => {
            if minstrel_sheep_amount(game, effect.owner) != Some(*amount)
                || plan.animal != crate::model::Animal::Sheep
            {
                return Err("Minstrel Sheep Market is no longer available".into());
            }
            let stables =
                u32::try_from(plan.to_stables.len()).map_err(|_| "too many stable assignments")?;
            let assigned = plan
                .to_pastures
                .iter()
                .map(|(_, count)| *count)
                .chain(plan.to_cards.iter().map(|entry| entry.quantity))
                .chain([stables, u32::from(plan.pet), plan.cook, plan.discard])
                .try_fold(0u32, u32::checked_add);
            if assigned != Some(*amount) {
                return Err("assign every sheep from the Minstrel pile exactly once".into());
            }
            // Capacity/food checks use the same placement executor as a
            // normal animal grant, but no normal space-use hooks.
            let mut player = game.public.players[effect.owner].clone();
            crate::engine::place_animals(&mut player, &plan, *amount, &game.card_set.definitions)?;
            crate::card_events::award_animal_acquisition_bonuses(&game.card_set, &mut player)?;
            game.public.players[effect.owner] = player;
            game.public.animal_accumulations.remove(&Space::SheepMarket);
            // Only the printed sheep effect is copied. Whether separately
            // placed goods should also be taken is not established: leave
            // them on the board instead of running the space-use collector.
            game.public
                .returning_home
                .increment_stage_use(&effect.card_id, effect.stage);
            Ok(())
        }
        (
            ReturningHomeOp::NightSchoolOccupation { food_cost, choices },
            ReturningHomeResolution::ChooseOption { index },
        ) => {
            let card = choices
                .get(index)
                .ok_or("invalid Night-School Student occupation")?;
            game.play_occupation_with_fee(
                effect.owner,
                &card.card_id,
                card.option,
                *food_cost,
                None,
                None,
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
                apply_extra_action(&mut game.public, effect.owner, action)?;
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
            {
                let p = &mut game.public.players[effect.owner];
                pay_cost(p, &opt.cost)?;
                grant_goods(p, &opt.gain_goods);
                p.bonus_points += opt.gain_points;
            }
            if let Some(action) = &opt.extra_action {
                apply_extra_action(&mut game.public, effect.owner, action)?;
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
mod tests {
    use super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, RoundCard, RoundSpaceDelivery, RoundSpacePayload};
    use crate::pending::PendingResolution;

    fn a151_reach_round_two(second_card: RoundCard) -> Game {
        a151_reach_round_two_with(second_card, Vec::new())
    }

    fn a151_reach_round_two_with(
        second_card: RoundCard,
        fixture_definitions: Vec<crate::cards::CardDefinition>,
    ) -> Game {
        a151_reach_round_two_with_hand(second_card, fixture_definitions, None, None)
    }

    fn a151_reach_round_two_with_hand(
        second_card: RoundCard,
        fixture_definitions: Vec<crate::cards::CardDefinition>,
        owner_minor: Option<&str>,
        owner_occupation: Option<&str>,
    ) -> Game {
        use crate::cards::{card_set_for_game, verified_round_start_cards, CardKind};
        let mut set = card_set_for_game(4, true);
        if set.definition("A151").is_none() {
            // Exact main definition, without changing the ordinary deal pool.
            set.definitions.extend(
                verified_round_start_cards()
                    .into_iter()
                    .filter(|card| card.id == "A151"),
            );
        }
        let fixture_ids: Vec<_> = fixture_definitions
            .iter()
            .map(|card| card.id.clone())
            .collect();
        for card in fixture_definitions {
            if set.definition(&card.id).is_none() {
                set.definitions.push(card);
            }
        }
        let mut hands = vec![vec!["A151".into(), "A152".into()], vec![], vec![], vec![]];
        if let Some(id) = owner_occupation {
            assert_eq!(set.definition(id).unwrap().kind, CardKind::Occupation);
            hands[0].push(id.to_string());
        }
        if let Some(id) = owner_minor {
            assert_eq!(set.definition(id).unwrap().kind, CardKind::MinorImprovement);
            hands[0].push(id.to_string());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|def| {
                def.kind == kind
                    && def.id != "A151"
                    && def.id != "A152"
                    && Some(def.id.as_str()) != owner_minor
                    && Some(def.id.as_str()) != owner_occupation
                    && !fixture_ids.contains(&def.id)
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::Occupation) => 5 - usize::from(owner_occupation.is_some()),
                    (0, CardKind::MinorImprovement) => 7 - usize::from(owner_minor.is_some()),
                    _ => 7,
                };
                hand.extend(cards.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let play = |card: &str| Detail::PlayOccupation {
            card_id: card.into(),
        };
        (0..128)
            .map(|seed| {
                Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: true,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap()
            })
            .filter(|g| g.public.revealed.as_slice() == [RoundCard::MajorImprovement])
            .find_map(|mut game| {
                // Reach R2 through eight real worker placements. Do not infer
                // the next card from the engine's hidden-deck storage order.
                assert_eq!(game.public.accumulations.get(&Space::Hollow), Some(&2));
                let leave_forest_for_round_two = second_card == RoundCard::Fencing;
                let seat_two_wood = if leave_forest_for_round_two {
                    Space::Copse
                } else {
                    Space::Forest
                };
                for (space, detail) in [
                    (Space::Lessons, play("A151")),
                    (Space::Hollow, Detail::None),
                    (seat_two_wood, Detail::None),
                    (Space::ReedBank, Detail::None),
                    (Space::ExtraLessons, play("A152")),
                    (Space::Fishing, Detail::None),
                    (Space::GrainSeeds, Detail::None),
                    (Space::DayLaborer, Detail::None),
                ] {
                    if leave_forest_for_round_two && space == Space::Copse {
                        assert_eq!(game.public.active_player, 2);
                        assert!(game.legal_spaces().contains(&Space::Copse));
                    }
                    if leave_forest_for_round_two && space == Space::DayLaborer {
                        assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&3));
                        assert!(!game.public.used.contains(&Space::Forest));
                        assert_eq!(game.public.players[0].supply.wood, 0);
                    }
                    game.apply(Action { space, detail }).unwrap();
                }
                assert_eq!(game.public.round, 2);
                if leave_forest_for_round_two {
                    assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&6));
                    assert_eq!(game.public.players[0].supply.wood, 0);
                }
                (game.public.revealed.as_slice() == [RoundCard::MajorImprovement, second_card])
                    .then_some(game)
            })
            .expect("a normal R1 game opens the requested stage-one card in R2")
    }

    fn minstrel_harvest_work(game: &mut Game, extend: bool) -> Action {
        use crate::engine::{AnimalPlan, Plant};
        use crate::model::{Animal, Crop};
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        let mut sheep_plan = AnimalPlan::discard_all(Animal::Sheep, sheep);
        if game.public.players[3].pet.is_none() {
            sheep_plan.pet = true;
            sheep_plan.discard -= 1;
        }
        let sower = &game.public.players[2];
        let sow_cell = sower
            .farm
            .iter()
            .position(|cell| {
                matches!(
                    cell.tile,
                    Tile::Field {
                        crop: None,
                        remaining: 0
                    }
                )
            })
            .expect("the scheduled sower has an empty field");
        let sow = (
            Space::GrainUtilization,
            Detail::SowDetailed {
                plantings: vec![Plant {
                    cell: sow_cell,
                    crop: Crop::Grain,
                    extra: false,
                }],
                baking: vec![],
            },
        );
        let seeds = (Space::GrainSeeds, Detail::None);
        let (first_sower_move, second_sower_move) =
            if extend { (seeds, sow) } else { (sow, seeds) };
        for (space, detail) in [
            (Space::DayLaborer, Detail::None),
            (
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![if extend { vec![3] } else { vec![2] }],
                },
            ),
            first_sower_move,
            (Space::SheepMarket, Detail::Animals(sheep_plan)),
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
            second_sower_move,
        ] {
            let round = game.public.round;
            let actor = game.public.active_player;
            if space == Space::GrainUtilization {
                assert_eq!(actor, 2);
                assert!(
                    game.public.players[actor].supply.grain > 0,
                    "round {round}: actual seed stock before Grain Utilization"
                );
            }
            assert!(
                game.available_spaces().contains(&space),
                "round {round}, seat {actor}: planned {space:?} must be revealed and unused"
            );
            game.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {round}, seat {actor}, {space:?}: {err}"));
        }
        assert!(!game.public.used.contains(&Space::MajorImprovement));
        Action {
            space: Space::ReedBank,
            detail: Detail::None,
        }
    }

    fn finish_minstrel_test_manual_harvest(game: &mut Game, bonus: bool) {
        use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
        use crate::pending::PendingKind;
        assert!(matches!(game.pending().map(|p| &p.kind),
            Some(PendingKind::HarvestDecisionWindow(window)) if window.offer.card_id == "C098"));
        assert_eq!(
            game.pending().unwrap().context["night_school_field_choices"],
            true
        );
        let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(replay.pending(), game.pending());
        game.resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans {
            choice: if bonus {
                HarvestDecisionChoice::Accept
            } else {
                HarvestDecisionChoice::Decline
            },
        })
        .unwrap();
        let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
        assert!(matches!(
            game.pending().map(|p| &p.kind),
            Some(PendingKind::HarvestFeedingPlans)
        ));
        game.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans { plans: feeding })
            .unwrap();
        let plans = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        assert!(matches!(
            game.pending().map(|p| &p.kind),
            Some(PendingKind::HarvestBreedingPlans)
        ));
        game.resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans { plans })
            .unwrap();
    }

    #[test]
    fn a151_r4_and_r14_keep_c098_manual_harvest_a152_and_replay() {
        use crate::engine::PurchaseMode;
        use crate::model::Improvement;
        use serde_json::json;
        let mut game =
            a151_reach_round_two_with_hand(RoundCard::Fencing, vec![], None, Some("C098"));
        for (space, detail) in [
            (Space::Hollow, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (Space::Fishing, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Copse, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        let ordinary_round = |game: &mut Game| {
            for space in [
                Space::Grove,
                Space::Forest,
                Space::GrainSeeds,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::Hollow,
                Space::Copse,
            ] {
                let action = if game.public.round == 13 && space == Space::GrainSeeds {
                    assert_eq!(game.public.active_player, 2);
                    Action {
                        space: Space::Farmland,
                        detail: Detail::Plow { cell: 2 },
                    }
                } else {
                    Action {
                        space,
                        detail: Detail::None,
                    }
                };
                game.apply(action).unwrap();
            }
        };
        ordinary_round(&mut game);
        assert_eq!(game.public.round, 4);
        let last = minstrel_harvest_work(&mut game, false);
        struct CountingPolicy {
            feeding: std::cell::Cell<usize>,
            breeding: std::cell::Cell<usize>,
        }
        impl crate::harvest::HarvestDetailPolicy for CountingPolicy {
            fn plan_feeding(&self, _: &crate::model::Observation) -> crate::harvest::FeedingPlan {
                self.feeding.set(self.feeding.get() + 1);
                crate::harvest::FeedingPlan::default()
            }
            fn plan_breeding(
                &self,
                obs: &crate::model::Observation,
            ) -> crate::breeding::BreedingPlan {
                self.breeding.set(self.breeding.get() + 1);
                crate::breeding::BreedingPlan::simple(&obs.public.players[obs.player_id])
            }
        }
        let policy = CountingPolicy {
            feeding: 0.into(),
            breeding: 0.into(),
        };
        let mut synchronous = game.clone();
        synchronous
            .apply_with_harvest_policy(last.clone(), &policy)
            .unwrap();
        assert_eq!((policy.feeding.get(), policy.breeding.get()), (4, 4));
        assert_eq!(synchronous.public.round, 5);
        let replay = Game::load_json(&synchronous.save_json().unwrap()).unwrap();
        assert_eq!(replay.public, synchronous.public);
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_minstrel_improvement_offer(game.pending().unwrap()));
        let saved = game.save_json().unwrap();
        for accept in [true, false] {
            let mut branch = Game::load_json(&saved).unwrap();
            let answer = if accept {
                json!({"action":"buy_minstrel_improvement","detail": Detail::BuyWithMode {
                    improvement: Improvement::Fireplace2, instant_baking: vec![], mode: PurchaseMode::Pay,
                }, "manual_harvest":true})
            } else {
                json!({"action":"decline","manual_harvest":true})
            };
            branch
                .resolve_pending_and_resume(PendingResolution::Custom { payload: answer })
                .unwrap();
            assert_eq!(
                branch.public.players[0]
                    .improvements
                    .contains(&Improvement::Fireplace2),
                accept
            );
            let pending = branch.pending().unwrap();
            assert!(is_night_school_offer(pending));
            assert_eq!(pending.context["night_school_manual"], true);
            let index = night_school_choices(pending)
                .unwrap()
                .iter()
                .position(|c| c.card_id == "C098")
                .unwrap();
            branch
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"action":"choose_option","index":index}),
                })
                .unwrap();
            finish_minstrel_test_manual_harvest(&mut branch, accept);
            assert_eq!(branch.public.round, 5);
            let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, branch.public);
            if accept {
                game = branch;
            }
        }
        for round in 5..14 {
            assert_eq!(game.public.round, round);
            ordinary_round(&mut game);
        }
        let last = minstrel_harvest_work(&mut game, true);
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_minstrel_improvement_offer(game.pending().unwrap()));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"action":"decline","manual_harvest":true}),
        })
        .unwrap();
        assert!(is_night_school_offer(game.pending().unwrap()));
        game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
            .unwrap();
        finish_minstrel_test_manual_harvest(&mut game, false);
        assert!(game.public.finished);
        assert_eq!(game.public.round, 14);
        let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.pending(), game.pending());
    }

    #[test]
    fn a151_validation_prototype_does_not_enter_the_normal_deal() {
        for seats in 2..=4 {
            assert!(crate::cards::card_set_for_game(seats, true)
                .definition("A151")
                .is_none());
        }
    }

    #[test]
    fn a151_four_copy_types_share_exclusive_owner_pending_and_headless_decline() {
        use crate::model::Crop;
        for (revealed, vacant, occupied, kind) in [
            (
                RoundCard::Fencing,
                Space::MajorImprovement,
                Space::Fencing,
                "minstrel_improvement",
            ),
            (
                RoundCard::Fencing,
                Space::Fencing,
                Space::MajorImprovement,
                "minstrel_fencing",
            ),
            (
                RoundCard::GrainUtilization,
                Space::GrainUtilization,
                Space::MajorImprovement,
                "minstrel_grain_utilization",
            ),
            (
                RoundCard::SheepMarket,
                Space::SheepMarket,
                Space::MajorImprovement,
                "minstrel_sheep",
            ),
        ] {
            let mut game = a151_reach_round_two(revealed);
            game.public.players[0].supply.wood = 4;
            game.public.players[0].supply.grain = 1;
            game.public.players[0].farm[1].tile = Tile::Field {
                crop: None::<Crop>,
                remaining: 0,
            };
            // The matrix isolates the common offer; individual normal-game
            // scenarios above/below verify actual occupancies and replay.
            assert!(minstrel_effects(&game).is_empty());
            game.public.space_occupants.insert(occupied, 1);
            assert_eq!(minstrel_round_space(&game, 0), Some(vacant));
            assert_eq!(minstrel_round_space(&game, 1), None);
            game.public.space_occupants.insert(vacant, 1);
            assert!(minstrel_effects(&game).is_empty());
            game.public.space_occupants.remove(&vacant);
            let effects = minstrel_effects(&game);
            assert_eq!(effects.len(), 1);
            assert!(matches!(
                execute_returning_home_queue(
                    &mut game,
                    ReturningHomeStage::ReturningHomeStart,
                    effects
                )
                .unwrap(),
                Transition::Paused(_)
            ));
            let pending = game.pending().unwrap();
            assert!(is_minstrel_offer(pending));
            assert_eq!(pending.player, 0);
            assert_eq!(pending.context["effect"]["op"]["op"], kind);
            assert!(matches!(pending.headless_default_resolution(),
                Some(crate::pending::PendingResolution::Custom { payload }) if payload["action"] == "decline"
            ));
        }
    }

    #[test]
    fn a151_one_sheep_acceptance_and_decline_resume_a152_and_replay() {
        use crate::model::Improvement;
        let mut game = a151_reach_round_two(RoundCard::SheepMarket);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            Some(&1)
        );
        assert_eq!(game.public.space_occupants.get(&Space::SheepMarket), None);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A151"));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A152"));
        for (space, detail) in [
            (Space::DayLaborer, Detail::None),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
        ] {
            if space == Space::MajorImprovement {
                assert_eq!(game.public.active_player, 1);
                assert_eq!(game.public.players[1].supply.clay, 2);
                assert!(game.legal_spaces().contains(&Space::MajorImprovement));
                assert!(game
                    .detail_hints(space)
                    .improvements
                    .contains(&Improvement::Fireplace2));
                let quote = crate::engine::major_improvement_cost_on_space(
                    &game.card_set.definitions,
                    &game.public.players[1],
                    Improvement::Fireplace2,
                    false,
                    Some(Space::MajorImprovement),
                )
                .unwrap();
                assert_eq!(quote, BTreeMap::from([(Good::Clay, 2)]));
            }
            game.apply(Action { space, detail }).unwrap();
            if space == Space::MajorImprovement {
                assert_eq!(game.public.players[1].supply.clay, 0);
                assert!(game.public.players[1]
                    .improvements
                    .contains(&Improvement::Fireplace2));
            }
        }
        let last = Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        };
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        let pending = game.pending().unwrap();
        assert!(is_minstrel_offer(pending));
        assert!(!game.public.returning_home.workers_returned);
        let placements = game.public.returning_home.placements.clone();
        let used = game.public.used.clone();
        let occupied = game.public.space_occupants.clone();
        let saved = game.save_json().unwrap();
        for take in [false, true] {
            let mut branch = Game::load_json(&saved).unwrap();
            assert_eq!(branch.pending().unwrap().id, pending.id);
            let action = if take {
                let mut plan =
                    crate::engine::AnimalPlan::discard_all(crate::model::Animal::Sheep, 0);
                plan.pet = true;
                ReturningHomeResolution::PlaceMinstrelSheep { plan }
            } else {
                ReturningHomeResolution::Decline
            };
            assert!(matches!(
                branch
                    .resolve_pending_and_resume(custom_resolution(action))
                    .unwrap(),
                Transition::Paused(_)
            ));
            assert!(is_night_school_offer(branch.pending().unwrap()));
            assert_eq!(
                branch.public.players[0].pet,
                take.then_some(crate::model::Animal::Sheep)
            );
            assert_eq!(
                branch
                    .public
                    .animal_accumulations
                    .contains_key(&Space::SheepMarket),
                !take
            );
            assert_eq!(branch.public.used, used);
            assert_eq!(branch.public.space_occupants, occupied);
            assert_eq!(branch.public.returning_home.placements, placements);
            assert!(branch.public.returning_home.workers_returned);
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert_eq!(branch.public.round, 3);
            let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn a151_sheep_acquisition_awards_b154_but_leaves_separate_space_stock() {
        use crate::cards::{card_set_for_game, verified_round_start_cards};
        use crate::model::{Animal, Improvement, Pasture};

        let mut set = card_set_for_game(4, true);
        if set.definition("A151").is_none() {
            set.definitions.extend(
                verified_round_start_cards()
                    .into_iter()
                    .filter(|card| card.id == "A151"),
            );
        }
        assert!(set.definition("B154").is_some());
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: true,
            },
            set,
        )
        .unwrap();
        // Isolated effect boundary, not the normal early-round replay case:
        // put a legal-size sheep herd one head short of the printed B154 threshold.
        game.public.revealed = vec![RoundCard::SheepMarket];
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 3);
        game.public
            .space_extra_goods
            .insert(Space::SheepMarket, BTreeMap::from([(Good::Wood, 2)]));
        let owner = &mut game.public.players[0];
        owner.played_cards.extend(["A151".into(), "B154".into()]);
        for cell in [1, 2, 3] {
            owner.farm[cell].tile = Tile::Pasture { id: 1 };
        }
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![1, 2, 3],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        assert_eq!(owner.animal_count(Animal::Sheep), 6);
        owner.improvements.push(Improvement::Fireplace2);
        let before = owner.supply.clone();
        let scheduled = minstrel_effects(&game);
        assert_eq!(scheduled.len(), 1);
        let pending = build_returning_home_pending(
            &mut game,
            &scheduled[0],
            ReturningHomeStage::ReturningHomeStart,
            vec![],
            0,
        )
        .unwrap();
        assert!(is_minstrel_offer(&pending));
        assert_eq!(minstrel_offer_amount(&pending), Some(3));

        let mut mix = crate::engine::AnimalPlan::discard_all(Animal::Sheep, 1);
        mix.pet = true;
        mix.cook = 1;
        for wrong_amount in [0, 2, u32::MAX] {
            let mut trial = game.clone();
            let mut invalid = mix.clone();
            invalid.discard = wrong_amount;
            let payload =
                serde_json::to_value(ReturningHomeResolution::PlaceMinstrelSheep { plan: invalid })
                    .unwrap();
            assert!(apply_returning_home_resolution(&mut trial, &pending, &payload).is_err());
            assert_eq!(trial.public, game.public);
        }
        let mut no_fireplace = game.clone();
        no_fireplace.public.players[0]
            .improvements
            .retain(|&item| item != Improvement::Fireplace2);
        let unchanged = no_fireplace.public.clone();
        assert!(apply_returning_home_resolution(
            &mut no_fireplace,
            &pending,
            &serde_json::to_value(ReturningHomeResolution::PlaceMinstrelSheep {
                plan: mix.clone()
            },)
            .unwrap(),
        )
        .is_err());
        assert_eq!(no_fireplace.public, unchanged);

        for take in [false, true] {
            let mut branch = game.clone();
            let answer = if take {
                ReturningHomeResolution::PlaceMinstrelSheep { plan: mix.clone() }
            } else {
                ReturningHomeResolution::Decline
            };
            apply_returning_home_resolution(
                &mut branch,
                &pending,
                &serde_json::to_value(answer).unwrap(),
            )
            .unwrap();
            let player = &branch.public.players[0];
            assert_eq!(player.animal_count(Animal::Sheep), if take { 7 } else { 6 });
            assert_eq!(
                player.animal_acquisition_bonus_points,
                if take { 3 } else { 0 }
            );
            // Fireplace adds 2 food; the independent B154 gain adds another 2.
            assert_eq!(player.supply.food, before.food + if take { 4 } else { 0 });
            assert_eq!(player.animal_acquisition_bonus_fired.contains("B154"), take);
            assert_eq!(player.supply.wood, before.wood);
            assert_eq!(
                branch.public.space_extra_goods[&Space::SheepMarket][&Good::Wood],
                2
            );
            assert_eq!(
                branch.public.animal_accumulations.get(&Space::SheepMarket),
                if take { None } else { Some(&3) },
            );
            assert!(!branch.public.used.contains(&Space::SheepMarket));
            assert!(!branch
                .public
                .space_occupants
                .contains_key(&Space::SheepMarket));
        }
    }

    #[test]
    fn a151_major_space_copy_can_buy_major_or_minor_or_decline_and_replays() {
        use crate::engine::PurchaseMode;
        use crate::model::Improvement;
        let mut game =
            a151_reach_round_two_with_hand(RoundCard::Fencing, vec![], Some("A007"), None);
        // Actual public R2: seat 2 will occupy Fencing; no one uses the
        // other revealed card, Major Improvement.
        for (space, detail) in [
            (Space::Hollow, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Copse, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![2]],
                },
            ),
        ] {
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        }
        assert!(!game.public.used.contains(&Space::MajorImprovement));
        assert_eq!(game.public.players[0].supply.clay, 2);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Fireplace2));
        assert!(game.legal_spaces().contains(&Space::TravelingPlayers));
        assert!(matches!(
            game.apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_minstrel_improvement_offer(game.pending().unwrap()));
        let before = game.save_json().unwrap();
        let major = |improvement| ReturningHomeResolution::BuyMinstrelImprovement {
            d066_exchange: None,
            detail: Detail::BuyWithMode {
                improvement,
                instant_baking: vec![],
                mode: PurchaseMode::Pay,
            },
        };
        for (tag, response) in [
            ("major", major(Improvement::Fireplace2)),
            (
                "minor",
                ReturningHomeResolution::BuyMinstrelImprovement {
                    d066_exchange: None,
                    detail: Detail::PlayMinor {
                        card_id: "A007".into(),
                    },
                },
            ),
            ("decline", ReturningHomeResolution::Decline),
        ] {
            let mut branch = Game::load_json(&before).unwrap();
            assert!(branch
                .resolve_pending_and_resume(custom_resolution(major(Improvement::Well)))
                .is_err());
            assert_eq!(branch.save_json().unwrap(), before);
            assert!(matches!(
                branch
                    .resolve_pending_and_resume(custom_resolution(response))
                    .unwrap(),
                Transition::Paused(_)
            ));
            assert!(is_night_school_offer(branch.pending().unwrap()));
            let me = &branch.public.players[0];
            assert_eq!(me.supply.clay, if tag == "major" { 0 } else { 2 });
            assert_eq!(me.supply.wood, if tag == "minor" { 0 } else { 1 });
            assert_eq!(
                me.improvements.contains(&Improvement::Fireplace2),
                tag == "major"
            );
            assert_eq!(
                branch
                    .public
                    .improvement_market
                    .contains(&Improvement::Fireplace2),
                tag != "major"
            );
            assert_eq!(
                branch.cards.hands[1].iter().any(|id| id == "A007"),
                tag == "minor"
            );
            assert_eq!(branch.public.used, game.public.used);
            assert_eq!(branch.public.space_occupants, game.public.space_occupants);
            assert_eq!(
                branch.public.returning_home.placements,
                game.public.returning_home.placements
            );
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert_eq!(branch.public.round, 3);
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }

        // Isolate a legal pre-existing extra-goods pile without attributing
        // it to a specific card or fabricating it in the replay log above.
        for answer in [
            major(Improvement::Fireplace2),
            ReturningHomeResolution::BuyMinstrelImprovement {
                d066_exchange: None,
                detail: Detail::PlayMinor {
                    card_id: "A007".into(),
                },
            },
            ReturningHomeResolution::Decline,
        ] {
            let mut branch = Game::load_json(&before).unwrap();
            let pile = BTreeMap::from([(Good::Stone, 2), (Good::Reed, 1)]);
            branch
                .public
                .space_extra_goods
                .insert(Space::MajorImprovement, pile.clone());
            let supply = branch.public.players[0].supply.clone();
            branch
                .resolve_pending_and_resume(custom_resolution(answer))
                .unwrap();
            assert!(is_night_school_offer(branch.pending().unwrap()));
            assert_eq!(
                branch
                    .public
                    .space_extra_goods
                    .get(&Space::MajorImprovement),
                Some(&pile)
            );
            assert_eq!(branch.public.players[0].supply.stone, supply.stone);
            assert_eq!(branch.public.players[0].supply.reed, supply.reed);
        }
    }

    #[test]
    fn existing_seed_almanac_after_a151_d003_is_offered_only_when_legal() {
        use crate::engine::Plant;
        use crate::model::Crop;
        let definitions = crate::cards::verified_band_e_cards()
            .into_iter()
            .filter(|card| card.id == "E018")
            .collect();
        let mut game =
            a151_reach_round_two_with_hand(RoundCard::Fencing, definitions, Some("D003"), None);
        // Narrow synthetic ownership fixture: the paid plow itself goes
        // through the same ReturningHome decision used by production.
        game.public.players[0].played_cards.push("E018".into());
        game.public.players[0].supply.food = 1;
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].supply.grain = 1;
        let before = game.public.players[0].clone();
        let detail = Detail::PlayMinor {
            card_id: "D003".into(),
        };
        game.execute_minstrel_improvement(0, &detail).unwrap();
        let furrows = minstrel_furrows_followup(&mut game, 0, &before)
            .unwrap()
            .unwrap();
        execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::ReturningHomeStart,
            vec![furrows],
        )
        .unwrap();
        assert!(is_minstrel_furrows_offer(game.pending().unwrap()));
        assert!(!game.cards.hands[1].iter().any(|id| id == "D003"));
        game.resolve_pending_and_resume(custom_resolution(
            ReturningHomeResolution::MinstrelFurrows {
                planting: Some(Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }),
            },
        ))
        .unwrap();
        assert!(game.cards.hands[1].iter().any(|id| id == "D003"));
        let pending = game.pending().unwrap();
        assert!(is_minstrel_seed_almanac_offer(pending));
        let sites: Vec<usize> =
            serde_json::from_value(pending.context["effect"]["op"]["sites"].clone()).unwrap();
        let site = sites[0];

        let mut no_food = game.clone();
        no_food.public.players[0].supply.food = 0;
        assert!(minstrel_seed_almanac_followup(&no_food, 0, &before, &detail).is_none());
        let own_play = Detail::PlayMinor {
            card_id: "E018".into(),
        };
        assert!(minstrel_seed_almanac_followup(&game, 0, &before, &own_play).is_none());
        let major = Detail::BuyWithMode {
            improvement: crate::model::Improvement::Fireplace2,
            mode: crate::engine::PurchaseMode::Pay,
            instant_baking: vec![],
        };
        assert!(minstrel_seed_almanac_followup(&game, 0, &before, &major).is_none());

        for accept in [false, true] {
            let mut branch = game.clone();
            let saved = branch.save_json().unwrap();
            assert!(branch
                .resolve_pending_and_resume(custom_resolution(
                    ReturningHomeResolution::MinstrelSeedAlmanac {
                        site: Some(usize::MAX),
                    }
                ))
                .is_err());
            assert_eq!(branch.save_json().unwrap(), saved);
            branch
                .resolve_pending_and_resume(custom_resolution(
                    ReturningHomeResolution::MinstrelSeedAlmanac {
                        site: accept.then_some(site),
                    },
                ))
                .unwrap();
            assert_eq!(branch.public.players[0].supply.food, u32::from(!accept));
            assert_eq!(
                matches!(branch.public.players[0].farm[site].tile, Tile::Field { .. }),
                accept
            );
            assert!(!branch.public.used.contains(&Space::MajorImprovement));
            assert_eq!(
                branch.cards.hands[1]
                    .iter()
                    .filter(|id| id.as_str() == "D003")
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a151_d003_child_sows_one_field_or_declines_then_passes_left_and_replays() {
        use crate::engine::Plant;
        use crate::model::Crop;
        use serde_json::json;
        let definitions = crate::cards::verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == "D003")
            .collect();
        let mut game =
            a151_reach_round_two_with_hand(RoundCard::Fencing, definitions, Some("D003"), None);
        for (space, detail) in [
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        for (space, detail) in [
            (Space::DayLaborer, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (Space::Fishing, Detail::None),
            (Space::Grove, Detail::None),
            (Space::Copse, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::ReedBank, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 4);
        let last = minstrel_harvest_work(&mut game, false);
        game.apply_with_decisions(last).unwrap();
        assert!(is_minstrel_improvement_offer(game.pending().unwrap()));
        let last_work_occupants = game.public.space_occupants.clone();
        assert_eq!(game.public.players[0].supply.grain, 1);
        game.resolve_pending_and_resume(PendingResolution::Custom { payload: json!({
            "action":"buy_minstrel_improvement","detail":Detail::PlayMinor { card_id:"D003".into() },
            "manual_harvest":true,
        }) }).unwrap();
        assert!(is_minstrel_furrows_offer(game.pending().unwrap()));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D003"));
        assert!(!game.cards.hands[1].iter().any(|id| id == "D003"));
        let saved = game.save_json().unwrap();
        for accept in [false, true] {
            let mut branch = Game::load_json(&saved).unwrap();
            let bad = ReturningHomeResolution::MinstrelFurrows {
                planting: Some(Plant {
                    cell: usize::MAX,
                    crop: Crop::Grain,
                    extra: false,
                }),
            };
            assert!(branch
                .resolve_pending_and_resume(custom_resolution(bad))
                .is_err());
            assert_eq!(branch.save_json().unwrap(), saved);
            branch
                .resolve_pending_and_resume(custom_resolution(
                    ReturningHomeResolution::MinstrelFurrows {
                        planting: accept.then_some(Plant {
                            cell: 1,
                            crop: Crop::Grain,
                            extra: false,
                        }),
                    },
                ))
                .unwrap();
            assert_eq!(branch.public.players[0].supply.grain, u32::from(!accept));
            assert_eq!(
                matches!(
                    branch.public.players[0].farm[1].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        ..
                    }
                ),
                accept
            );
            assert!(!branch.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D003"));
            assert_eq!(
                branch.cards.hands[1]
                    .iter()
                    .filter(|id| id.as_str() == "D003")
                    .count(),
                1
            );
            assert_eq!(branch.public.space_occupants, last_work_occupants);
            assert!(is_night_school_offer(branch.pending().unwrap()));
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert!(is_night_school_harvest(branch.pending().unwrap()));
            let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
            let mut projected = branch.search_clone();
            projected.pending = None;
            let fed = projected
                .project_harvest_after_final_work(Some(&feeding))
                .unwrap();
            let breeding: Vec<_> = fed
                .players
                .iter()
                .map(crate::breeding::BreedingPlan::simple)
                .collect();
            branch
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"feeding":feeding,"breeding":breeding}),
                })
                .unwrap();
            assert_eq!(branch.public.round, 5);
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }
    }

    #[test]
    fn a151_oven_d066_spends_leftover_clay_and_bakes_new_grain_then_replays() {
        use crate::engine::{BakeAllocation, PurchaseMode};
        use crate::model::Improvement;
        use serde_json::json;
        let definitions = crate::cards::verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == "D066")
            .collect();
        let mut game =
            a151_reach_round_two_with_hand(RoundCard::Fencing, definitions, Some("D066"), None);
        for (space, detail) in [
            (Space::Hollow, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (Space::Fishing, Detail::None),
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D066".into(),
                },
            ),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 3);
        for space in [
            Space::Hollow,
            Space::Forest,
            Space::GrainSeeds,
            Space::Fishing,
            Space::ResourceMarket,
            Space::Copse,
            Space::ReedBank,
            Space::Grove,
        ] {
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert!(game.minstrel_owns_d066(0));
        let last = minstrel_harvest_work(&mut game, false);
        game.apply_with_decisions(last).unwrap();
        assert!(is_minstrel_improvement_offer(game.pending().unwrap()));
        let saved = game.save_json().unwrap();
        let oven = |grain| Detail::BuyWithMode {
            improvement: Improvement::ClayOven,
            mode: PurchaseMode::Pay,
            instant_baking: if grain == 0 {
                vec![]
            } else {
                vec![BakeAllocation {
                    improvement: Improvement::ClayOven,
                    grain,
                }]
            },
        };
        let owner_before = &game.public.players[0].supply;
        assert_eq!(
            (owner_before.clay, owner_before.stone, owner_before.grain),
            (4, 1, 0)
        );
        for take in [true, false] {
            let mut branch = Game::load_json(&saved).unwrap();
            for (grain, exchange) in [
                (1, None),
                (1, Some(false)),
                (2, Some(true)),
                (0, Some(true)),
            ] {
                let bad = ReturningHomeResolution::BuyMinstrelImprovement {
                    detail: oven(grain),
                    d066_exchange: exchange,
                };
                assert!(branch
                    .resolve_pending_and_resume(custom_resolution(bad))
                    .is_err());
                assert_eq!(branch.save_json().unwrap(), saved);
            }
            let mut no_extra_clay = branch.clone();
            no_extra_clay.public.players[0].supply.clay = 3;
            let before = no_extra_clay.public.clone();
            assert!(no_extra_clay
                .execute_minstrel_improvement_with_exchange(0, &oven(1), Some(true))
                .is_err());
            assert_eq!(no_extra_clay.public, before);

            branch
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({
                        "action":"buy_minstrel_improvement","detail":oven(u32::from(take)),
                        "d066_exchange":take,"manual_harvest":true,
                    }),
                })
                .unwrap();
            let owner = &branch.public.players[0];
            assert!(owner.improvements.contains(&Improvement::ClayOven));
            assert!(!branch
                .public
                .improvement_market
                .contains(&Improvement::ClayOven));
            assert_eq!(
                owner.supply.food,
                owner_before.food + if take { 5 } else { 0 }
            );
            assert_eq!(owner.supply.clay, u32::from(!take));
            assert_eq!(owner.supply.grain, 0);
            assert!(!branch.public.used.contains(&Space::MajorImprovement));
            assert!(is_night_school_offer(branch.pending().unwrap()));
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert!(is_night_school_harvest(branch.pending().unwrap()));
            let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
            let mut projected = branch.search_clone();
            projected.pending = None;
            let fed = projected
                .project_harvest_after_final_work(Some(&feeding))
                .unwrap();
            let breeding: Vec<_> = fed
                .players
                .iter()
                .map(crate::breeding::BreedingPlan::simple)
                .collect();
            branch
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"feeding":feeding,"breeding":breeding}),
                })
                .unwrap();
            assert_eq!(branch.public.round, 5);
            let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn minstrel_major_purchase_explicit_exchange_and_oven_bake_are_atomic() {
        use crate::engine::{BakeAllocation, PurchaseMode};
        use crate::model::{Good, Improvement};
        let mut game = a151_reach_round_two(RoundCard::Fencing);
        let owner = &mut game.public.players[0];
        owner.supply.clay = 3;
        owner.supply.stone = 1;
        owner.supply.grain = 1;
        let food = owner.supply.food;
        game.execute_minstrel_improvement(
            0,
            &Detail::BuyWithMode {
                improvement: Improvement::Fireplace2,
                instant_baking: vec![],
                mode: PurchaseMode::Pay,
            },
        )
        .unwrap();
        game.execute_minstrel_improvement(
            0,
            &Detail::BuyWithMode {
                improvement: Improvement::Hearth4,
                instant_baking: vec![],
                mode: PurchaseMode::Exchange(Improvement::Fireplace2),
            },
        )
        .unwrap();
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Fireplace2));
        assert_eq!(game.public.players[0].supply.clay, 1);
        game.public.players[0].supply.clay = 3;
        let buy_oven = |grain| Detail::BuyWithMode {
            improvement: Improvement::ClayOven,
            mode: PurchaseMode::Pay,
            instant_baking: vec![BakeAllocation {
                improvement: Improvement::ClayOven,
                grain,
            }],
        };
        let before = game.public.clone();
        assert!(game.execute_minstrel_improvement(0, &buy_oven(2)).is_err());
        assert_eq!(game.public, before);
        game.execute_minstrel_improvement(0, &buy_oven(1)).unwrap();
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(game.public.players[0].supply.food, food + 5);
    }

    #[test]
    fn minstrel_d117_quotes_exact_payment_and_uses_one_food_for_either_amount() {
        use crate::engine::PurchaseMode;
        use crate::field_sow_occ_ops::FlexibleCostSubstitutionRule;
        use crate::model::{CostSubstitutionEntry, CostSubstitutionPlan, Improvement};
        let mut game = a151_reach_round_two(RoundCard::Fencing);
        let owner = &mut game.public.players[0];
        owner
            .flexible_cost_substitutions
            .push(FlexibleCostSubstitutionRule::d117_wood_expert());
        owner.supply.wood = 2;
        owner.supply.stone = 2;
        owner.supply.food = 1;
        let detail = Detail::BuyWithMode {
            improvement: Improvement::Joinery,
            instant_baking: vec![],
            mode: PurchaseMode::Pay,
        };
        let before = game.public.clone();
        assert_eq!(
            game.minstrel_wood_expert_amounts(0, &detail, None),
            [0, 1, 2]
        );
        assert!(game.execute_minstrel_improvement(0, &detail).is_err());
        assert_eq!(game.public, before);
        for amount in 0..=2 {
            let mut branch = game.clone();
            let plan = if amount == 0 {
                CostSubstitutionPlan::default()
            } else {
                CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                    material_from: Good::Wood,
                    material_to: Good::Food,
                    amount,
                }])
            };
            branch
                .execute_minstrel_improvement(
                    0,
                    &Detail::WithCostSubstitution {
                        detail: Box::new(detail.clone()),
                        plan,
                    },
                )
                .unwrap();
            let supply = &branch.public.players[0].supply;
            assert_eq!(supply.wood, amount);
            assert_eq!(supply.food, u32::from(amount == 0));
            assert_eq!(supply.stone, 0);
        }
        game.public.players[0].supply.wood = 0;
        assert_eq!(game.minstrel_wood_expert_amounts(0, &detail, None), [2]);
        game.public.players[0].supply.food = 0;
        assert!(game
            .minstrel_wood_expert_amounts(0, &detail, None)
            .is_empty());
    }

    #[test]
    fn ordinary_major_space_purchase_still_collects_extra_goods() {
        use crate::engine::PurchaseMode;
        use crate::model::Improvement;
        let mut game = a151_reach_round_two(RoundCard::Fencing);
        assert_eq!(game.public.active_player, 0);
        // Synthetic preconditions only; the actual normal worker entry is used.
        game.public.players[0].supply.clay = 2;
        let stone = game.public.players[0].supply.stone;
        game.public
            .space_extra_goods
            .insert(Space::MajorImprovement, BTreeMap::from([(Good::Stone, 2)]));
        assert!(game.legal_spaces().contains(&Space::MajorImprovement));
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::BuyWithMode {
                improvement: Improvement::Fireplace2,
                instant_baking: vec![],
                mode: PurchaseMode::Pay,
            },
        })
        .unwrap();
        assert!(game.public.used.contains(&Space::MajorImprovement));
        assert!(!game
            .public
            .space_extra_goods
            .contains_key(&Space::MajorImprovement));
        assert_eq!(game.public.players[0].supply.stone, stone + 2);
    }

    fn a151_r4_with_both_fence_children_live() -> Game {
        use crate::engine::{AnimalPlan, Plant};
        use crate::model::{Animal, Crop, Improvement};
        let definitions = crate::cards::verified_band_a_cards()
            .into_iter()
            .chain(crate::cards::verified_band_d_cards())
            .filter(|card| matches!(card.id.as_str(), "A034" | "D089"))
            .collect::<Vec<_>>();
        assert_eq!(definitions.len(), 2);
        let mut game = a151_reach_round_two_with_hand(
            RoundCard::Fencing,
            definitions,
            Some("A034"),
            Some("D089"),
        );
        for (space, detail) in [
            (Space::Forest, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (Space::Fishing, Detail::None),
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A034".into(),
                },
            ),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 3);
        for (space, detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D089".into(),
                },
            ),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Grove, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::Copse, Detail::None),
            (Space::Fishing, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 4);
        for id in ["A151", "A152", "A034", "D089"] {
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|card| card == id));
        }
        let count = game.public.animal_accumulations[&Space::SheepMarket];
        let mut sheep = AnimalPlan::discard_all(Animal::Sheep, count);
        sheep.pet = true;
        sheep.discard -= 1;
        for (space, detail) in [
            (Space::Forest, Detail::None),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            ),
            (
                Space::GrainUtilization,
                Detail::SowDetailed {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    baking: vec![],
                },
            ),
            (Space::SheepMarket, Detail::Animals(sheep)),
            (Space::DayLaborer, Detail::None),
            (Space::Copse, Detail::None),
            (Space::GrainSeeds, Detail::None),
        ] {
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        }
        game.apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        assert!(is_minstrel_fence_offer(game.pending().unwrap()));
        game
    }

    #[test]
    fn a151_fence_children_from_normal_card_plays_replay_through_a152_and_manual_harvest() {
        use serde_json::json;
        let mut game = a151_r4_with_both_fence_children_live();
        let wood = game.public.players[0].supply.wood;
        game.resolve_pending_and_resume(PendingResolution::Custom { payload: json!({
            "action":"build_minstrel_fences","detail": Detail::Fence { pastures: vec![vec![2]] },
            "manual_harvest":true,
        }) }).unwrap();
        assert_eq!(
            minstrel_fence_child(game.pending().unwrap()),
            Some("minstrel_fence_order")
        );
        let reorder = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(reorder.pending(), game.pending());
        let mut original = game.clone();
        original
            .resolve_pending_and_resume(custom_resolution(
                ReturningHomeResolution::MinstrelFenceOrder {
                    first: "A034".into(),
                },
            ))
            .unwrap();
        assert_eq!(
            minstrel_fence_child(original.pending().unwrap()),
            Some("minstrel_fence_exchange")
        );
        game.resolve_pending_and_resume(custom_resolution(
            ReturningHomeResolution::MinstrelFenceOrder {
                first: "D089".into(),
            },
        ))
        .unwrap();
        for (kind, response) in [
            (
                "minstrel_fence_stable",
                ReturningHomeResolution::MinstrelFenceStable { site: Some(2) },
            ),
            (
                "minstrel_fence_exchange",
                ReturningHomeResolution::MinstrelFenceExchange { accept: true },
            ),
        ] {
            let pending = game.pending().unwrap();
            assert_eq!(minstrel_fence_child(pending), Some(kind));
            assert_eq!(pending.context["night_school_manual"], true);
            let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
            assert_eq!(replay.pending(), Some(pending));
            assert_eq!(replay.public.returning_home, game.public.returning_home);
            game.resolve_pending_and_resume(custom_resolution(response))
                .unwrap();
        }
        assert_eq!(game.public.players[0].supply.wood, wood - 5);
        assert!(!game.public.used.contains(&Space::Fencing));
        assert!(!game.public.space_occupants.contains_key(&Space::Fencing));
        assert!(is_night_school_offer(game.pending().unwrap()));
        game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
            .unwrap();
        assert!(is_night_school_harvest(game.pending().unwrap()));
        let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
        let mut projected = game.search_clone();
        projected.pending = None;
        let fed = projected
            .project_harvest_after_final_work(Some(&feeding))
            .unwrap();
        let breeding: Vec<_> = fed
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"feeding":feeding,"breeding":breeding}),
        })
        .unwrap();
        assert_eq!(game.public.round, 5);
        let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(replay.public, game.public);
    }

    #[test]
    fn minstrel_fence_children_follow_card_order_or_decline_on_same_pending() {
        let fixture = a151_r4_with_both_fence_children_live();
        for order in [["A034", "D089"], ["D089", "A034"]] {
            for accept in [true, false] {
                let mut game = fixture.clone();
                let wood = game.public.players[0].supply.wood;
                let food = game.public.players[0].supply.food;
                let pts = game.public.players[0].bonus_points;
                game.resolve_pending_and_resume(custom_resolution(
                    ReturningHomeResolution::BuildMinstrelFences {
                        detail: Detail::Fence {
                            pastures: vec![vec![2]],
                        },
                    },
                ))
                .unwrap();
                assert_eq!(
                    minstrel_fence_child(game.pending().unwrap()),
                    Some("minstrel_fence_order")
                );
                let before_order = game.save_json().unwrap();
                assert!(game
                    .resolve_pending_and_resume(custom_resolution(
                        ReturningHomeResolution::MinstrelFenceOrder {
                            first: "A151".into(),
                        }
                    ))
                    .is_err());
                assert_eq!(game.save_json().unwrap(), before_order);
                game.resolve_pending_and_resume(custom_resolution(
                    ReturningHomeResolution::MinstrelFenceOrder {
                        first: order[0].into(),
                    },
                ))
                .unwrap();
                for card in order {
                    let pending = game.pending().unwrap();
                    assert_eq!(pending.player, 0);
                    assert!(!game.public.used.contains(&Space::Fencing));
                    assert_eq!(game.public.players[0].fences.len(), 4);
                    let (kind, resolution) = if card == "D089" {
                        (
                            "minstrel_fence_stable",
                            ReturningHomeResolution::MinstrelFenceStable {
                                site: accept.then_some(2),
                            },
                        )
                    } else {
                        (
                            "minstrel_fence_exchange",
                            ReturningHomeResolution::MinstrelFenceExchange { accept },
                        )
                    };
                    assert_eq!(minstrel_fence_child(pending), Some(kind));
                    let before = game.save_json().unwrap();
                    let wrong = if card == "D089" {
                        ReturningHomeResolution::MinstrelFenceStable {
                            site: Some(usize::MAX),
                        }
                    } else {
                        ReturningHomeResolution::MinstrelFenceStable { site: Some(2) }
                    };
                    assert!(game
                        .resolve_pending_and_resume(custom_resolution(wrong))
                        .is_err());
                    assert_eq!(game.save_json().unwrap(), before);
                    game.resolve_pending_and_resume(custom_resolution(resolution))
                        .unwrap();
                }
                let player = &game.public.players[0];
                assert_eq!(player.farm[2].stable, accept);
                assert_eq!(player.supply.wood, wood - if accept { 5 } else { 4 });
                assert_eq!(player.fences_paid, u32::from(accept));
                assert_eq!(player.supply.food, food + if accept { 2 } else { 0 });
                assert_eq!(player.bonus_points, pts + i32::from(accept));
            }
        }
    }

    #[test]
    fn a151_fencing_accept_decline_and_invalid_replay_through_a152_in_round_two() {
        use crate::model::{CostSubstitutionPlan, Improvement};
        let mut game = a151_reach_round_two(RoundCard::Fencing);
        assert_eq!(
            game.public.revealed,
            vec![RoundCard::MajorImprovement, RoundCard::Fencing]
        );
        for (space, detail) in [
            (Space::Forest, Detail::None),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            ),
            (Space::ReedBank, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
        ] {
            assert!(game.legal_spaces().contains(&space));
            if space == Space::Forest {
                assert_eq!(game.public.active_player, 0);
                assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&6));
                assert_eq!(game.public.players[0].supply.wood, 0);
            }
            game.apply(Action { space, detail }).unwrap();
            if space == Space::Forest {
                assert_eq!(
                    game.public
                        .accumulations
                        .get(&Space::Forest)
                        .copied()
                        .unwrap_or(0),
                    0
                );
                assert_eq!(game.public.players[0].supply.wood, 6);
            }
        }
        assert_eq!(game.public.players[0].supply.wood, 6);
        let last = Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        };
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_minstrel_fence_offer(game.pending().unwrap()));
        assert!(!game.public.used.contains(&Space::Fencing));
        assert!(!game.public.space_occupants.contains_key(&Space::Fencing));
        let saved = game.save_json().unwrap();
        for take in [true, false] {
            let mut branch = Game::load_json(&saved).unwrap();
            let invalid = ReturningHomeResolution::BuildMinstrelFences {
                detail: Detail::Fence {
                    pastures: vec![vec![2], vec![2]],
                },
            };
            assert!(branch
                .resolve_pending_and_resume(custom_resolution(invalid))
                .is_err());
            assert_eq!(branch.save_json().unwrap(), saved);
            let answer = if take {
                ReturningHomeResolution::BuildMinstrelFences {
                    detail: Detail::WithCostSubstitution {
                        detail: Box::new(Detail::Fence {
                            pastures: vec![vec![2]],
                        }),
                        plan: CostSubstitutionPlan::default(),
                    },
                }
            } else {
                ReturningHomeResolution::Decline
            };
            assert!(matches!(
                branch
                    .resolve_pending_and_resume(custom_resolution(answer))
                    .unwrap(),
                Transition::Paused(_)
            ));
            assert!(is_night_school_offer(branch.pending().unwrap()));
            assert_eq!(
                branch.public.players[0].fences.len(),
                if take { 4 } else { 0 }
            );
            assert_eq!(
                branch.public.players[0].supply.wood,
                if take { 2 } else { 6 }
            );
            assert_eq!(branch.public.used, game.public.used);
            assert_eq!(branch.public.space_occupants, game.public.space_occupants);
            assert_eq!(
                branch.public.returning_home.placements,
                game.public.returning_home.placements
            );
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert_eq!(branch.public.round, 3);
            let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn minstrel_fencing_uses_typed_mixed_payment_and_fence_result_once() {
        use crate::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
        use crate::cards::verified_animal_holding_cards;
        use crate::model::Animal;
        use crate::model::{
            CostSubstitutionEntry, CostSubstitutionPlan, CostSubstitutionRule,
            CostSubstitutionScope,
        };

        // This contract injects typed payment rules: it is not a play-through
        // of the D088/A016 cards. The real R2 test above uses wood only.
        let fixture_definitions = verified_animal_holding_cards()
            .into_iter()
            .filter(|def| def.id == "C086")
            .collect();
        let mut game = a151_reach_round_two_with(RoundCard::Fencing, fixture_definitions);
        assert!(game.card_set.definition("A068").is_some());
        let player = &mut game.public.players[0];
        player.played_cards.push("A068".into());
        player.supply.wood = 2;
        player.supply.clay = 1;
        player.supply.grain = 1;
        player.played_cards.push("C086".into());
        player.card_animal_holdings.push(CardAnimalHolding::new(
            "C086",
            SlotKind::Mixed,
            SlotCapacity::PerGrainInSupply,
        ));
        crate::card_animal_hold::place(player, "C086", Animal::Sheep, &game.card_set.definitions)
            .unwrap();
        assert_eq!(player.card_animal_holdings[0].animals, [Animal::Sheep]);
        let vegetable_before = player.supply.vegetable;
        for (to, cap) in [(Good::Clay, None), (Good::Grain, Some(1))] {
            player.cost_substitutions.push(CostSubstitutionRule {
                scope: CostSubstitutionScope::FenceBuilding,
                material_from: Good::Wood,
                material_to: to,
                max_per_action: cap,
            });
        }
        let make = |grain| Detail::WithCostSubstitution {
            detail: Box::new(Detail::Fence {
                pastures: vec![vec![2]],
            }),
            plan: CostSubstitutionPlan::new(vec![
                CostSubstitutionEntry {
                    material_from: Good::Wood,
                    material_to: Good::Clay,
                    amount: 1,
                },
                CostSubstitutionEntry {
                    material_from: Good::Wood,
                    material_to: Good::Grain,
                    amount: grain,
                },
            ]),
        };
        let before = game.public.clone();
        assert!(game.execute_minstrel_fencing(0, &make(2)).is_err());
        assert_eq!(game.public, before);
        game.execute_minstrel_fencing(0, &make(1)).unwrap();
        let effects = minstrel_fence_results(&game, 0, &before.players[0]).unwrap();
        assert!(matches!(
            execute_returning_home_queue(
                &mut game,
                ReturningHomeStage::ReturningHomeStart,
                effects
            )
            .unwrap(),
            Transition::Completed
        ));
        let player = &game.public.players[0];
        assert_eq!(
            (player.supply.wood, player.supply.clay, player.supply.grain),
            (0, 0, 0)
        );
        assert!(player.card_animal_holdings[0].animals.is_empty());
        assert_eq!(player.animal_count(Animal::Sheep), 0);
        assert_eq!(player.supply.vegetable, vegetable_before + 1);
        assert_eq!(game.public.used, before.used);
        assert_eq!(game.public.space_occupants, before.space_occupants);
    }

    #[test]
    fn a151_grain_sow_or_decline_resumes_a152_in_a_real_round_and_replays() {
        use crate::engine::Plant;
        use crate::model::{Crop, Improvement};
        let mut game = a151_reach_round_two(RoundCard::GrainUtilization);
        for (space, detail) in [
            (Space::Farmland, Detail::Plow { cell: 1 }),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
        ] {
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.players[0].supply.grain, 1);
        let last = Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        };
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_minstrel_grain_offer(game.pending().unwrap()));
        assert!(!game.public.returning_home.workers_returned);
        let placements = game.public.returning_home.placements.clone();
        let used = game.public.used.clone();
        let occupied = game.public.space_occupants.clone();
        let saved = game.save_json().unwrap();
        for take in [true, false] {
            let mut branch = Game::load_json(&saved).unwrap();
            let resolution = if take {
                ReturningHomeResolution::ResolveMinstrelGrain {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    baking: vec![],
                    addons: MinstrelGrainAddons::default(),
                }
            } else {
                ReturningHomeResolution::Decline
            };
            assert!(matches!(
                branch
                    .resolve_pending_and_resume(custom_resolution(resolution))
                    .unwrap(),
                Transition::Paused(_)
            ));
            assert!(is_night_school_offer(branch.pending().unwrap()));
            assert_eq!(
                branch.public.players[0].supply.grain,
                if take { 0 } else { 1 }
            );
            assert_eq!(
                matches!(
                    branch.public.players[0].farm[1].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        ..
                    }
                ),
                take,
            );
            assert_eq!(branch.public.used, used);
            assert_eq!(branch.public.space_occupants, occupied);
            assert_eq!(branch.public.returning_home.placements, placements);
            branch
                .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
                .unwrap();
            assert_eq!(branch.public.round, 3);
            let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn a151_grain_component_preserves_seed_pellets_and_bake_rewards_not_space_use() {
        use crate::cards::{card_set_for_game, verified_band_a_cards};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Animal, Crop, Improvement};

        let mut set = card_set_for_game(4, true);
        for id in ["A065", "A126"] {
            if set.definition(id).is_none() {
                set.definitions.extend(
                    verified_band_a_cards()
                        .into_iter()
                        .filter(|card| card.id == id),
                );
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: true,
            },
            set,
        )
        .unwrap();
        let owner = &mut game.public.players[0];
        owner
            .played_cards
            .extend(["A065".into(), "A126".into(), "E057".into()]);
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        owner.improvements.push(Improvement::Fireplace2);
        owner.pet = Some(Animal::Sheep);
        owner.supply.grain = 1;
        let before = owner.supply.clone();
        let plant = Plant {
            cell: 1,
            crop: Crop::Grain,
            extra: false,
        };
        let bake = BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1,
        };
        for (sow, baking) in [(true, false), (false, true), (true, true)] {
            let mut branch = game.clone();
            let plants = if sow { vec![plant.clone()] } else { vec![] };
            let allocations = if baking { vec![bake.clone()] } else { vec![] };
            branch
                .execute_minstrel_grain(0, &plants, &allocations, MinstrelGrainAddons::default())
                .unwrap();
            let player = &branch.public.players[0];
            assert_eq!(player.supply.grain, if baking { 0 } else { 1 });
            assert_eq!(player.supply.food, before.food + if baking { 3 } else { 0 });
            assert_eq!(player.supply.wood, before.wood);
            assert_eq!(player.supply.clay, before.clay);
            assert_eq!(player.supply.reed, before.reed);
            assert_eq!(player.supply.stone, before.stone);
            assert_eq!(player.last_sow_payload.is_some(), sow);
            if let Some(payload) = &player.last_sow_payload {
                assert_eq!(payload.action_space, None);
            }
            assert_eq!(branch.public.workers_placed, game.public.workers_placed);
            assert_eq!(branch.public.used, game.public.used);
            assert_eq!(branch.public.space_occupants, game.public.space_occupants);
        }
    }

    #[test]
    fn minstrel_grain_addons_offer_d017_new_field_and_d066_as_only_bake_fuel() {
        use crate::cards::{card_set_for_game, verified_band_d_cards};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Crop, Improvement};

        let mut set = card_set_for_game(4, true);
        for id in ["D017", "D066"] {
            if set.definition(id).is_none() {
                set.definitions.extend(
                    verified_band_d_cards()
                        .into_iter()
                        .filter(|card| card.id == id),
                );
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: true,
            },
            set,
        )
        .unwrap();
        let owner = &mut game.public.players[0];
        owner.played_cards.extend(["D017".into(), "D066".into()]);
        owner.supply.food = 3;
        owner.supply.grain = 1;
        owner.supply.clay = 1;
        owner.improvements.push(Improvement::Fireplace2);

        // No pre-existing field: D017 creates the field that is then sown.
        assert!(game.minstrel_d017_sites(0).contains(&1));
        assert!(game.can_copy_minstrel_grain(0));
        let mut plow = game.clone();
        let seed = Plant {
            cell: 1,
            crop: Crop::Grain,
            extra: false,
        };
        plow.execute_minstrel_grain(
            0,
            &[seed],
            &[],
            MinstrelGrainAddons {
                d017_cell: Some(1),
                ..MinstrelGrainAddons::default()
            },
        )
        .unwrap();
        let grower = &plow.public.players[0];
        assert_eq!(grower.supply.food, 0);
        assert_eq!(grower.supply.clay, 1);
        assert_eq!(grower.supply.grain, 0);
        assert!(matches!(
            grower.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
        assert_eq!(plow.public.used, game.public.used);
        assert_eq!(plow.public.space_occupants, game.public.space_occupants);
        assert_eq!(plow.public.workers_placed, game.public.workers_placed);

        // Decline D017 while sowing an existing field; no paid plow takes place.
        let mut without_plow = game.clone();
        without_plow.public.players[0].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        without_plow
            .execute_minstrel_grain(
                0,
                &[Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
                &[],
                MinstrelGrainAddons::default(),
            )
            .unwrap();
        assert_eq!(without_plow.public.players[0].supply.food, 3);
        assert_eq!(without_plow.public.players[0].fields(), 1);

        // No initial grain: only accepting D066 makes the bake affordable.
        let mut bake = game.clone();
        bake.public.players[0].supply.grain = 0;
        assert!(bake.minstrel_d066_available(0));
        assert!(bake.can_copy_minstrel_grain(0));
        let allocation = [BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1,
        }];
        let mut no_exchange = bake.clone();
        assert!(no_exchange
            .execute_minstrel_grain(0, &[], &allocation, MinstrelGrainAddons::default())
            .is_err());
        assert_eq!(no_exchange.public, bake.public);
        bake.execute_minstrel_grain(
            0,
            &[],
            &allocation,
            MinstrelGrainAddons {
                d066_exchange: true,
                ..MinstrelGrainAddons::default()
            },
        )
        .unwrap();
        assert_eq!(bake.public.players[0].supply.clay, 0);
        assert_eq!(bake.public.players[0].supply.grain, 0);
        assert_eq!(bake.public.players[0].supply.food, 5);
        assert_eq!(bake.public.used, game.public.used);
        assert_eq!(bake.public.space_occupants, game.public.space_occupants);
        assert_eq!(bake.public.workers_placed, game.public.workers_placed);

        // The same bake without D066 when ordinary grain can pay is legitimate.
        let mut bake_without_exchange = game.clone();
        bake_without_exchange
            .execute_minstrel_grain(0, &[], &allocation, MinstrelGrainAddons::default())
            .unwrap();
        assert_eq!(bake_without_exchange.public.players[0].supply.clay, 1);
        assert_eq!(bake_without_exchange.public.players[0].supply.food, 5);
    }

    #[test]
    fn minstrel_bake_first_can_pay_for_d017_which_sow_first_cannot() {
        use crate::cards::{card_set_for_game, verified_band_d_cards};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Crop, Improvement};

        let mut set = card_set_for_game(4, true);
        for id in ["D017", "D066"] {
            if set.definition(id).is_none() {
                set.definitions.extend(
                    verified_band_d_cards()
                        .into_iter()
                        .filter(|card| card.id == id),
                );
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: true,
            },
            set,
        )
        .unwrap();
        let p = &mut game.public.players[0];
        p.played_cards.extend(["D017".into(), "D066".into()]);
        p.improvements.push(Improvement::Fireplace2);
        p.supply.food = 1;
        p.supply.clay = 1;
        p.supply.grain = 0;
        p.supply.vegetable = 1;

        let plants = [Plant {
            cell: 1,
            crop: Crop::Vegetable,
            extra: false,
        }];
        let baking = [BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1,
        }];
        let sow_first = MinstrelGrainAddons {
            order: MinstrelGrainOrder::SowThenBake,
            d017_cell: Some(1),
            d066_exchange: true,
        };
        let bake_first = MinstrelGrainAddons {
            order: MinstrelGrainOrder::BakeThenSow,
            ..sow_first
        };
        let before = game.public.clone();
        assert!(!game.minstrel_d017_sites(0).contains(&1));
        assert!(game.minstrel_d017_preview_sites(0).contains(&1));
        let (sites, _) = game
            .preview_minstrel_first_step(0, &plants, &baking, bake_first)
            .unwrap();
        assert!(sites.contains(&1));
        assert_eq!(game.public, before);
        assert!(game
            .execute_minstrel_grain(0, &plants, &baking, sow_first)
            .is_err());
        assert_eq!(game.public, before);
        game.execute_minstrel_grain(0, &plants, &baking, bake_first)
            .unwrap();
        let p = &game.public.players[0];
        assert_eq!(
            (
                p.supply.food,
                p.supply.clay,
                p.supply.grain,
                p.supply.vegetable
            ),
            (0, 0, 0, 0)
        );
        assert!(matches!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                ..
            }
        ));
        assert_eq!(game.public.used, before.used);
        assert_eq!(game.public.space_occupants, before.space_occupants);
        assert_eq!(game.public.workers_placed, before.workers_placed);
    }

    #[test]
    fn minstrel_real_pending_settles_a105_and_b159_once_and_rolls_back_late_failure() {
        use crate::cards::{verified_band_a_cards, verified_band_b_cards, verified_band_d_cards};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Crop, Improvement};

        let extra_defs = verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_band_d_cards())
            .filter(|card| matches!(card.id.as_str(), "A105" | "B159" | "D017" | "D066"))
            .collect::<Vec<_>>();
        assert_eq!(
            extra_defs.len(),
            4,
            "use the exact definitions of the four fixture cards"
        );
        let mut game = a151_reach_round_two_with(RoundCard::GrainUtilization, extra_defs);
        for id in ["A105", "B159", "D017", "D066"] {
            assert!(game.card_set.definition(id).is_some());
            assert!(game
                .cards
                .hands
                .iter()
                .all(|hand| !hand.iter().any(|card_id| card_id == id)));
            let owner = usize::from(id == "B159");
            game.public.players[owner].played_cards.push(id.into());
        }
        game.public.players[0].supply.food = 3;
        game.public.players[0].supply.clay = 0;
        game.public.players[0].supply.grain = 1;
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public
            .improvement_market
            .retain(|&item| item != Improvement::Fireplace2);

        // A genuine production ReturningHome pending/answer, with a synthetic
        // board to isolate the two exact field rewards from ordinary setup.
        game.public
            .space_occupants
            .insert(Space::MajorImprovement, 1);
        let effects = minstrel_effects(&game);
        assert!(matches!(
            execute_returning_home_queue(
                &mut game,
                ReturningHomeStage::ReturningHomeStart,
                effects
            )
            .unwrap(),
            Transition::Paused(_)
        ));
        let decision = game.pending().unwrap().clone();
        assert!(is_minstrel_grain_offer(&decision));
        let before = game.public.clone();
        let events = game.log.events.clone();
        let addons = MinstrelGrainAddons {
            order: MinstrelGrainOrder::SowThenBake,
            d017_cell: Some(2),
            d066_exchange: true,
        };
        let plant = |cell| Plant {
            cell,
            crop: Crop::Grain,
            extra: false,
        };
        let bake = |improvement| BakeAllocation {
            improvement,
            grain: 1,
        };
        for (cell, oven) in [(14, Improvement::Fireplace2), (2, Improvement::StoneOven)] {
            let resolution = ReturningHomeResolution::ResolveMinstrelGrain {
                plantings: vec![plant(cell)],
                baking: vec![bake(oven)],
                addons,
            };
            assert!(game
                .resolve_pending_and_resume(custom_resolution(resolution))
                .is_err());
            assert_eq!(game.pending(), Some(&decision));
            assert_eq!(game.public, before);
            assert_eq!(game.log.events.len(), events.len());
        }

        assert!(!game.minstrel_d066_available(0));
        let (_, exchange) = game
            .preview_minstrel_first_step(0, &[plant(2)], &[bake(Improvement::Fireplace2)], addons)
            .unwrap();
        assert!(exchange, "A105 clay makes D066 available after sow");
        assert_eq!(game.public, before);
        assert_eq!(game.pending(), Some(&decision));

        let resolution = ReturningHomeResolution::ResolveMinstrelGrain {
            plantings: vec![plant(2)],
            baking: vec![bake(Improvement::Fireplace2)],
            addons,
        };
        game.resolve_pending_and_resume(custom_resolution(resolution))
            .unwrap();
        let owner = &game.public.players[0];
        // A105 exactly +1 clay/+1 food, D066 consumes exactly that clay,
        // D017 -3 food and the fireplace +2, B159 exactly +1 other-seat food.
        assert_eq!(
            (owner.supply.clay, owner.supply.food, owner.supply.grain),
            (0, 3, 0)
        );
        assert_eq!(
            game.public.players[1].supply.food,
            before.players[1].supply.food + 1
        );
        assert!(matches!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
        assert_eq!(game.public.used, before.used);
        assert_eq!(game.public.space_occupants, before.space_occupants);
        assert_eq!(game.public.workers_placed, before.workers_placed);
    }

    #[test]
    fn minstrel_sow_releases_c086_capacity_after_sow_only_or_bake_then_sow() {
        use crate::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
        use crate::cards::{card_set_for_game, verified_animal_holding_cards};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Animal, Crop, Improvement};

        let mut set = card_set_for_game(4, true);
        if set.definition("C086").is_none() {
            set.definitions.extend(
                verified_animal_holding_cards()
                    .into_iter()
                    .filter(|card| card.id == "C086"),
            );
        }
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: true,
            },
            set,
        )
        .unwrap();
        let owner = &mut game.public.players[0];
        owner.played_cards.push("C086".into());
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        owner.improvements.push(Improvement::Fireplace2);
        owner.supply.grain = 1;
        owner.card_animal_holdings.push(CardAnimalHolding::new(
            "C086",
            SlotKind::Mixed,
            SlotCapacity::PerGrainInSupply,
        ));
        crate::card_animal_hold::place(owner, "C086", Animal::Sheep, &game.card_set.definitions)
            .unwrap();
        let plants = [Plant {
            cell: 1,
            crop: Crop::Grain,
            extra: false,
        }];
        let mut sow_only = game.clone();
        sow_only
            .execute_minstrel_grain(0, &plants, &[], MinstrelGrainAddons::default())
            .unwrap();
        assert_eq!(sow_only.public.players[0].supply.grain, 0);
        assert!(sow_only.public.players[0].card_animal_holdings[0]
            .animals
            .is_empty());

        game.public.players[0].supply.grain = 2;
        let baking = [BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1,
        }];
        let order = MinstrelGrainAddons {
            order: MinstrelGrainOrder::BakeThenSow,
            ..MinstrelGrainAddons::default()
        };
        let mut after_first = game.clone();
        after_first
            .execute_minstrel_grain(0, &[], &baking, MinstrelGrainAddons::default())
            .unwrap();
        assert_eq!(after_first.public.players[0].supply.grain, 1);
        assert_eq!(
            after_first.public.players[0].card_animal_holdings[0].animals,
            [Animal::Sheep]
        );
        game.execute_minstrel_grain(0, &plants, &baking, order)
            .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert!(game.public.players[0].card_animal_holdings[0]
            .animals
            .is_empty());
    }

    fn test_game(players: usize) -> Game {
        Game::new(Config {
            players,
            seed: 42,
            additional_action_space_enabled: false,
        })
    }

    fn custom_resolution(res: ReturningHomeResolution) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(res).unwrap(),
        }
    }

    #[test]
    fn stage_order_and_real_worker_return_boundary() {
        let mut game = test_game(2);
        // Play all 4 worker placements in round 1 (non-harvest round).
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.returning_home.placements.len(), 1);
        assert!(!game.public.returning_home.workers_returned);
        assert_eq!(
            game.public.returning_home.work_phase_gains[0]
                .get(&Good::Wood)
                .copied(),
            Some(3)
        );

        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        // Last worker placement finishes round 1 and starts round 2.
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 2);
        // Round 2 started fresh: per-round ledger was reset.
        assert!(game.public.returning_home.is_empty());
    }

    #[test]
    fn pre_harvest_stages_execute_once_and_set_workers_returned() {
        let mut game = test_game(2);
        game.public
            .returning_home
            .record_worker_placement(0, Space::Forest, 1, 2, false);
        assert!(!game.public.returning_home.workers_returned);
        assert!(!game
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::ReturningHomeStart));

        game.run_pre_harvest_returning_home_stages().unwrap();

        assert!(game.public.returning_home.workers_returned);
        for stage in ReturningHomeStage::PRE_HARVEST {
            assert!(game.public.returning_home.is_stage_completed(stage));
        }
        assert!(!game
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd));

        // Idempotent second call does not duplicate completed_stages entries.
        let count_before = game.public.returning_home.completed_stages.len();
        game.run_pre_harvest_returning_home_stages().unwrap();
        assert_eq!(
            game.public.returning_home.completed_stages.len(),
            count_before
        );

        // Post-harvest round-end stage completes RoundEnd.
        game.run_post_harvest_round_end_stage().unwrap();
        assert!(game
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd));
    }

    #[test]
    fn a029_round_end_optional_payment_accept_decline_and_unaffordable() {
        let mut game = test_game(2);
        game.public.players[0].supply.set(Good::Grain, 1);
        game.public.players[0].supply.set(Good::Food, 0);

        let effect = ScheduledHomeEffect {
            stage: ReturningHomeStage::RoundEnd,
            owner: 0,
            card_id: "A029".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: None,
            op: ReturningHomeOp::OptionalPayment {
                cost: BTreeMap::from([(Good::Grain, 1)]),
                gain_goods: BTreeMap::from([(Good::Food, 1)]),
                gain_points: 1,
                grant_to_others: None,
                extra_action: None,
                workerless_space: None,
            },
        };

        // Accept path
        let mut accept_game = game.clone();
        let t = execute_returning_home_queue(
            &mut accept_game,
            ReturningHomeStage::RoundEnd,
            vec![effect.clone()],
        )
        .unwrap();
        assert!(matches!(t, Transition::Paused(_)));
        let t2 = accept_game
            .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
            .unwrap();
        assert_eq!(t2, Transition::Completed);
        assert_eq!(accept_game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(accept_game.public.players[0].supply.get(Good::Food), 1);
        assert_eq!(accept_game.public.players[0].bonus_points, 1);

        // Decline path
        let mut decline_game = game.clone();
        let t = execute_returning_home_queue(
            &mut decline_game,
            ReturningHomeStage::RoundEnd,
            vec![effect.clone()],
        )
        .unwrap();
        assert!(matches!(t, Transition::Paused(_)));
        decline_game
            .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
            .unwrap();
        assert_eq!(decline_game.public.players[0].supply.get(Good::Grain), 1);
        assert_eq!(decline_game.public.players[0].bonus_points, 0);

        // Unaffordable (no-trigger) path
        let mut poor_game = test_game(2);
        poor_game.public.players[0].supply.set(Good::Grain, 0);
        let t = execute_returning_home_queue(
            &mut poor_game,
            ReturningHomeStage::RoundEnd,
            vec![effect],
        )
        .unwrap();
        assert_eq!(t, Transition::Completed);
        assert!(poor_game.pending.is_none());
    }

    #[test]
    fn a035_worker_returning_from_fishing_and_no_trigger() {
        let mut game = test_game(2);
        game.public
            .returning_home
            .record_worker_placement(0, Space::Fishing, 1, 2, true);
        game.public
            .returning_home
            .record_worker_placement(1, Space::Forest, 1, 2, true);

        let ctx =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, Some(0));
        assert_eq!(ctx.workers_returned_from_space(0, Space::Fishing), 1);
        assert_eq!(ctx.workers_returned_from_space(1, Space::Fishing), 0);
        assert_eq!(ctx.current_worker.unwrap().space, Space::Fishing);
    }

    #[test]
    fn a053_work_phase_building_resources_tracking_and_no_trigger() {
        let mut game = test_game(2);
        let before = game.public.players[0].clone();
        let mut after = before.clone();
        after.supply.set(Good::Wood, 3);
        after.supply.set(Good::Clay, 2);
        after.supply.set(Good::Reed, 1);
        after.supply.set(Good::Stone, 1);
        let initial_food = before.supply.get(Good::Food);
        after.supply.set(Good::Food, initial_food + 5); // non-building resource must not count
        game.public
            .returning_home
            .record_supply_delta(0, &before, &after);

        let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::RoundEnd, None);
        assert_eq!(ctx.work_phase_building_resources_gained(0), 7);
        assert_eq!(ctx.work_phase_good_gained(0, Good::Food), 5);
        assert_eq!(ctx.work_phase_building_resources_gained(1), 0);
    }

    #[test]
    fn a100_all_accumulation_spaces_and_once_per_round_cap() {
        let mut game = test_game(2);
        // Player 0 returns from a goods accumulation space AND an animal accumulation space,
        // plus MeetingPlace in card mode (which is NOT an accumulation space).
        game.public
            .returning_home
            .record_worker_placement(0, Space::Forest, 1, 2, true);
        game.public
            .returning_home
            .record_worker_placement(0, Space::SheepMarket, 2, 2, true);
        game.public
            .returning_home
            .record_worker_placement(0, Space::MeetingPlace, 3, 2, true);

        // Card-mode context: Forest + SheepMarket = 2, MeetingPlace excluded.
        let ctx = ReturningHomeContext {
            public: &game.public,
            players: 2,
            card_mode: true,
            stage: ReturningHomeStage::WorkerReturning,
            current_worker: None,
        };
        assert_eq!(ctx.workers_returned_from_accumulation_spaces(0), 2);
        assert!(is_any_accumulation_space(Space::SheepMarket, 2, true));
        assert!(is_any_accumulation_space(Space::PigMarket, 2, true));
        assert!(is_any_accumulation_space(Space::CattleMarket, 2, true));
        assert!(!is_any_accumulation_space(Space::MeetingPlace, 2, true));
        assert!(is_any_accumulation_space(Space::MeetingPlace, 2, false));

        // Once-per-round cap: two scheduled A100 triggers in the same round fire only once!
        game.public.players[0].supply.set(Good::Food, 5);
        let mk = |worker_index| ScheduledHomeEffect {
            stage: ReturningHomeStage::WorkerReturning,
            owner: 0,
            card_id: "A100".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: Some(worker_index),
            op: ReturningHomeOp::OptionalPayment {
                cost: BTreeMap::from([(Good::Food, 1)]),
                gain_goods: BTreeMap::new(),
                gain_points: 1,
                grant_to_others: None,
                extra_action: None,
                workerless_space: None,
            },
        };
        let t = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::WorkerReturning,
            vec![mk(0), mk(1)],
        )
        .unwrap();
        assert!(matches!(t, Transition::Paused(_)));
        let t2 = game
            .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
            .unwrap();
        // Second A100 entry was skipped by max_per_round == Some(1), so queue completed immediately!
        assert_eq!(t2, Transition::Completed);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 4);
        assert_eq!(game.public.players[0].bonus_points, 1);
    }

    #[test]
    fn a141_board_occupancy_and_b139_board_wood_scopes() {
        let mut game = test_game(4);
        game.public.round = 5;
        game.public.used.insert(Space::GrainSeeds);
        game.public.used.insert(Space::VegetableSeeds);
        // Clear all board wood spaces.
        game.public.accumulations.insert(Space::Forest, 0);
        game.public.accumulations.insert(Space::Copse, 0);
        game.public.accumulations.insert(Space::Grove, 0);
        // Schedule future round wood delivery on round 7.
        game.public.players[0]
            .round_space_deliveries
            .entry(7)
            .or_default()
            .push(RoundSpaceDelivery {
                card_id: "TEST".into(),
                payload: RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 2,
                },
                action: None,
            });

        let ctx =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
        assert!(ctx.is_space_occupied(Space::GrainSeeds));
        assert!(ctx.is_space_occupied(Space::VegetableSeeds));
        assert!(!ctx.is_space_occupied(Space::Fishing));
        assert!(ctx.round_in(&[5, 8, 11, 14]));
        assert!(ctx.is_board_wood_empty(BoardWoodScope::ActionSpacesOnly));
        assert!(!ctx.is_board_wood_empty(BoardWoodScope::ActionSpacesAndFutureRoundDeliveries));
        assert_eq!(
            ctx.board_wood_total(BoardWoodScope::ActionSpacesAndFutureRoundDeliveries),
            2
        );
    }

    #[test]
    fn c097_grant_to_others_clockwise_order_and_any_player_space_check() {
        let mut game = test_game(3);
        game.public.start_player = 1;
        game.public
            .returning_home
            .record_worker_placement(2, Space::GrainSeeds, 1, 3, true);
        game.public.players[1].supply.set(Good::Food, 0);
        game.public.players[2].supply.set(Good::Food, 0);

        let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, None);
        assert!(ctx.any_worker_returned_from_space(Space::GrainSeeds));
        assert!(!ctx.any_worker_returned_from_space(Space::VegetableSeeds));

        let effect = ScheduledHomeEffect {
            stage: ReturningHomeStage::WorkerReturning,
            owner: 0,
            card_id: "C097".into(),
            effect_order: 0,
            max_per_round: None,
            worker_index: Some(0),
            op: ReturningHomeOp::GrantToOthers {
                recipient_filter: OtherPlayerFilter::OwnersWhoUsedSpaces {
                    spaces: vec![Space::GrainSeeds, Space::VegetableSeeds],
                },
                good: Good::Food,
                amount: 2,
            },
        };
        let t = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::WorkerReturning,
            vec![effect],
        )
        .unwrap();
        assert_eq!(t, Transition::Completed);
        // Only player 2 used GrainSeeds; player 1 did not.
        assert_eq!(game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[2].supply.get(Good::Food), 2);
    }

    #[test]
    fn c155_play_round_and_occupied_round_action_space_cards() {
        let mut game = test_game(2);
        game.public.round = 3;
        game.public.players[0]
            .card_play_rounds
            .insert("C155".into(), 3);
        game.public.used.insert(Space::Forest); // base board -> excluded
        game.public.used.insert(Space::Lessons); // lessons -> excluded
        game.public.used.insert(Space::MajorImprovement); // round 1-14 card -> included
        game.public.used.insert(Space::SheepMarket); // round 1-14 card -> included

        let ctx =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
        assert!(ctx.card_played_this_round(0, "C155"));
        assert!(!ctx.card_played_this_round(1, "C155"));
        assert_eq!(ctx.occupied_round_action_space_card_count(), 2);

        // Next round: no longer played this round.
        game.public.round = 4;
        let ctx_next =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
        assert!(!ctx_next.card_played_this_round(0, "C155"));
        assert_eq!(ctx_next.card_play_round(0, "C155"), Some(3));
    }

    #[test]
    fn d010_d018_d052_d079_d102_d107_capabilities() {
        let mut game = test_game(2);
        game.public.round = 8;
        // D010: rooms > family (3 rooms, 2 family) + optional payment -> FamilyGrowth
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].supply.set(Good::Food, 3);
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Clay, 3);
        game.public.players[0].supply.set(Good::Vegetable, 2);
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        game.public.players[0].farm[3].stable = true;

        let ctx =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::AfterReturningHome, None);
        assert!(ctx.rooms_exceed_family(0));
        assert!(!ctx.rooms_exceed_family(1));
        assert!(ctx.supply_exceeds(0, Good::Clay, Good::Wood)); // D052
        assert_eq!(ctx.vegetable_field_count(0), 1); // D079
        assert_eq!(ctx.vegetable_in_supply(0), 2); // D079
        assert!(ctx.has_empty_stable(0)); // D102
        assert_eq!(ctx.stable_count(0), 1);

        // D018: WorkerlessSpaceUse on Farmland without touching `used` or `workers_placed`.
        let used_before = game.public.used.clone();
        let placed_before = game.public.workers_placed.clone();
        let d018 = ScheduledHomeEffect {
            stage: ReturningHomeStage::AfterReturningHome,
            owner: 0,
            card_id: "D018".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: None,
            op: ReturningHomeOp::WorkerlessSpaceUse {
                space: Space::Farmland,
                cost: BTreeMap::from([(Good::Wood, 2), (Good::Food, 1)]),
                effect: WorkerlessSpaceEffect::PlowField { cell: 4 },
            },
        };
        let d010 = ScheduledHomeEffect {
            stage: ReturningHomeStage::AfterReturningHome,
            owner: 0,
            card_id: "D010".into(),
            effect_order: 1,
            max_per_round: Some(1),
            worker_index: None,
            op: ReturningHomeOp::ExtraAction {
                action: ExtraHomeAction::FamilyGrowth {
                    requires_room: true,
                },
            },
        };
        execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::AfterReturningHome,
            vec![d018, d010],
        )
        .unwrap();
        assert_eq!(
            game.public.players[0].farm[4].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(game.public.used, used_before);
        assert_eq!(game.public.workers_placed, placed_before);
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].newborns, 1);

        // D102 + D107: Choice with ReturnStable and clay-spend options.
        let d102 = ScheduledHomeEffect {
            stage: ReturningHomeStage::ReturningHomeStart,
            owner: 0,
            card_id: "D102".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: None,
            op: ReturningHomeOp::Choice {
                options: vec![ReturningHomeChoiceOption {
                    label: "return_stable".into(),
                    cost: BTreeMap::new(),
                    gain_goods: BTreeMap::new(),
                    gain_points: 0,
                    extra_action: Some(ExtraHomeAction::ReturnStable {
                        cell: 3,
                        gain_goods: BTreeMap::from([(Good::Wood, 1)]),
                    }),
                    workerless_space: None,
                }],
                allow_decline: true,
            },
        };
        let t = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::ReturningHomeStart,
            vec![d102],
        )
        .unwrap();
        assert!(matches!(t, Transition::Paused(_)));
        game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::ChooseOption {
            index: 0,
        }))
        .unwrap();
        assert!(!game.public.players[0].farm[3].stable);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);

        // D107: Choice spending clay for food/points.
        let d107 = ScheduledHomeEffect {
            stage: ReturningHomeStage::DuringReturningHome,
            owner: 0,
            card_id: "D107".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: None,
            op: ReturningHomeOp::Choice {
                options: vec![ReturningHomeChoiceOption {
                    label: "spend_clay_for_vp".into(),
                    cost: BTreeMap::from([(Good::Clay, 2)]),
                    gain_goods: BTreeMap::from([(Good::Food, 1)]),
                    gain_points: 2,
                    extra_action: None,
                    workerless_space: None,
                }],
                allow_decline: true,
            },
        };
        let t = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::DuringReturningHome,
            vec![d107],
        )
        .unwrap();
        assert!(matches!(t, Transition::Paused(_)));
        game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::ChooseOption {
            index: 0,
        }))
        .unwrap();
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(game.public.players[0].bonus_points, 2);
    }

    #[test]
    fn newborn_worker_tracking() {
        let mut game = test_game(2);
        game.public.returning_home.record_worker_placement(
            0,
            Space::FamilyGrowthWithRoom,
            1,
            2,
            true,
        );
        game.public
            .returning_home
            .record_newborn_placement(0, Space::FamilyGrowthWithRoom);

        let ctx =
            ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, Some(1));
        assert_eq!(ctx.newborns_returned_by(0), 1);
        assert!(ctx.has_newborn_returned(0));
        assert!(!ctx.has_newborn_returned(1));
        assert!(ctx.current_worker.unwrap().is_newborn);
        assert_eq!(
            ctx.workers_returned_from_space(0, Space::FamilyGrowthWithRoom),
            2
        );
    }

    #[test]
    fn simultaneous_ordering_clockwise_and_serde_pause_resume_roundtrip() {
        let mut game = test_game(3);
        game.public.start_player = 2; // Clockwise order: 2 -> 0 -> 1
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[2].supply.set(Good::Food, 5);
        game.public.players[2].played_cards = vec!["CARD_B".into(), "CARD_A".into()];

        let e_p0 = ScheduledHomeEffect {
            stage: ReturningHomeStage::RoundEnd,
            owner: 0,
            card_id: "CARD_P0".into(),
            effect_order: 0,
            max_per_round: None,
            worker_index: None,
            op: ReturningHomeOp::OptionalPayment {
                cost: BTreeMap::from([(Good::Food, 1)]),
                gain_goods: BTreeMap::new(),
                gain_points: 3,
                grant_to_others: None,
                extra_action: None,
                workerless_space: None,
            },
        };
        let e_p2_first = ScheduledHomeEffect {
            stage: ReturningHomeStage::RoundEnd,
            owner: 2,
            card_id: "CARD_B".into(), // played first in played_cards!
            effect_order: 0,
            max_per_round: None,
            worker_index: None,
            op: ReturningHomeOp::OptionalPayment {
                cost: BTreeMap::from([(Good::Food, 1)]),
                gain_goods: BTreeMap::new(),
                gain_points: 1,
                grant_to_others: None,
                extra_action: None,
                workerless_space: None,
            },
        };
        let e_p2_second = ScheduledHomeEffect {
            stage: ReturningHomeStage::RoundEnd,
            owner: 2,
            card_id: "CARD_A".into(),
            effect_order: 0,
            max_per_round: None,
            worker_index: None,
            op: ReturningHomeOp::Gain {
                goods: BTreeMap::from([(Good::Wood, 2)]),
                points: 0,
            },
        };

        // Pass in scrambled order; sorter must run CARD_B (p2) -> CARD_A (p2) -> CARD_P0 (p0).
        let t = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::RoundEnd,
            vec![e_p0, e_p2_second, e_p2_first],
        )
        .unwrap();
        let Transition::Paused(dec1) = t else {
            panic!("expected pause on p2 CARD_B");
        };
        assert_eq!(dec1.player, 2);

        // Full serde_json save/load round-trip while paused!
        let json = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&json).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        // Resolve p2 CARD_B -> automatically runs p2 CARD_A (Gain 2 Wood) -> pauses on p0 CARD_P0!
        let t2 = reloaded
            .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
            .unwrap();
        let Transition::Paused(dec2) = t2 else {
            panic!("expected second pause on p0 CARD_P0");
        };
        assert_eq!(dec2.player, 0);
        assert_eq!(reloaded.public.players[2].bonus_points, 1);
        assert_eq!(reloaded.public.players[2].supply.get(Good::Wood), 2);

        // Resolve p0 CARD_P0 -> completes without re-applying p2 CARD_A or CARD_B!
        let t3 = reloaded
            .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
            .unwrap();
        assert_eq!(t3, Transition::Completed);
        assert_eq!(reloaded.public.players[2].bonus_points, 1);
        assert_eq!(reloaded.public.players[2].supply.get(Good::Wood), 2);
        assert_eq!(reloaded.public.players[0].bonus_points, 3);
        assert!(reloaded
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd));
    }

    #[test]
    fn state_hash_v5_stability_and_observation_visibility() {
        let mut base = test_game(2);
        let hash_before = base.state_hash();

        // Mutating returning_home ledger and card_play_rounds must NOT alter LOG_VERSION=5 state_hash.
        base.public
            .returning_home
            .record_worker_placement(0, Space::Forest, 1, 2, false);
        base.public.players[0]
            .card_play_rounds
            .insert("C155".into(), 1);
        assert_eq!(base.state_hash(), hash_before);

        // Observation exposes the returning-home ledger and play rounds.
        let obs = base.observation(0).unwrap();
        assert_eq!(obs.public.returning_home.placements.len(), 1);
        assert_eq!(
            obs.public.players[0].card_play_rounds.get("C155").copied(),
            Some(1)
        );
        // Round card helper sanity check across all 14 RoundCard variants.
        for card in RoundCard::ALL {
            assert!(is_round_action_space_card(Space::from(card)));
        }
        assert!(!is_round_action_space_card(Space::Forest));
    }
}
