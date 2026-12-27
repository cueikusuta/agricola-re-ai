//! Common predicate, count-source, and quantity-expression evaluator
//! (`V02_PREDICATE_EXPR`).
//!
//! Covers the canonical V02 vocabulary in `docs/bga-card-effect-vocabulary.md`
//! (123 impacted cards; 14 solo blockers: `B052`, `B140`, `C020`, `C100`,
//! `C111`, `C137`, `C157`, `C161`, `D145`, `E061`, `E065`, `E157`, `E163`,
//! `E165`):
//! - Round/stage/harvest counters (`current_round`, `completed_rounds`,
//!   `remaining_harvests`, `remaining_future_stages`).
//! - Resource bounds & expressions (`resource_at_most`, `resource_at_least_expr`,
//!   missing building materials).
//! - Family size, unplaced workers across `owner` / `all_other_players` /
//!   `all_players`, and worker placement ordinals (`Nth(n)` / `Last`).
//! - Minor-only improvement counts, occupation counts (including global
//!   occupations excluding the source card), baking/cooking/cost-matching
//!   improvement filters.
//! - Farm & livestock predicates (`no_livestock_on_farm`, `no_animals_in_home`,
//!   `field_state_count`, `empty_rooms_of_house_type`, `unfenced_stables`,
//!   `person_on_accumulation_space`, `occupations_without_animal_capacity`).
//! - Cross-player comparisons (`compare_with_other_players`, including
//!   `min_distinct_types` over building materials for `C157` 資源分析者).
//! - Event-scoped and game-history predicates (`renovation_target_is`,
//!   `stable_ordinal_built`, `animal_types_bred_at_least`,
//!   `farmyard_goods_placed_this_phase`, `grain_converted_at_least`,
//!   `game_history_constraint`).
//!
//! Operates read-only on [`PublicState`], [`CardSet`], and transient event
//! metrics without modifying serialized save schemas, preserving
//! `LOG_VERSION=5` `state_hash()`.

use crate::cards::{CardDefinition, CardKind, CardSet};
use crate::model::{Animal, Crop, Good, House, Improvement, Player, PublicState, Space, Tile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Agricola Revised Edition harvest rounds (end of stages 1..=6).
pub const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Building resource goods (`wood`, `clay`, `reed`, `stone`).
pub const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Comparison operator for V02 predicates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmpOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl CmpOp {
    pub const fn eval(self, lhs: u32, rhs: u32) -> bool {
        match self {
            Self::Eq => lhs == rhs,
            Self::Ne => lhs != rhs,
            Self::Gt => lhs > rhs,
            Self::Gte => lhs >= rhs,
            Self::Lt => lhs < rhs,
            Self::Lte => lhs <= rhs,
        }
    }
}

/// Filter for field states (`field_state_count`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldStateFilter {
    /// Empty plowed field (no crop and no C006 stones).
    Empty,
    /// Cultivated field (has any crop or C006 stones).
    Cultivated,
    /// Field planted with grain.
    Grain,
    /// Field planted with vegetable.
    Vegetable,
    /// Field holding exactly `n` crop goods (e.g. `1` for `D070` / `D071`).
    ExactGoods(u8),
}

/// Player scope for multi-player existence/universal predicates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerScope {
    Owner,
    AllOtherPlayers,
    AllPlayers,
}

/// Scope for cross-player comparison (`all_other` vs `any_other`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherPlayerScope {
    AllOther,
    AnyOther,
}

/// Ordinal specification for worker placement (`worker_placement_ordinal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerOrdinal {
    /// 1-indexed placement number (e.g. `2` = 2nd person placed).
    Nth(u8),
    /// The final placement in the chosen scope.
    Last,
}

/// Whether `WorkerOrdinal` is evaluated for the owner's own workers or across the whole round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdinalScope {
    Owner,
    Round,
}

/// Metric compared against other players (`compare_with_other_players`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossPlayerMetric {
    Good(Good),
    /// Compare across the 4 building resources (`Wood`, `Clay`, `Reed`, `Stone`),
    /// requiring at least `min_distinct_types` to satisfy `op` (`C157`).
    BuildingResourceTypes,
    Rooms,
    FamilySize,
    TotalLivestock,
}

/// Game/round history metric (`game_history_constraint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryMetric {
    SheepAcquiredNonBreeding,
    SheepCooked,
    UsedSpaceThisRound(Space),
}

/// Transient per-event, per-turn, and history metrics supplied when evaluating
/// V02 predicates at trigger boundaries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PredicateEventMetrics {
    pub fences_built_this_event: u32,
    pub rooms_renovated_this_event: u32,
    pub stables_built_this_turn: u32,
    pub baby_animals_gained: u32,
    pub grain_converted_in_bake: u32,
    pub animal_types_bred: u32,
    pub farmyard_goods_placed_this_phase: u32,
    pub renovation_target: Option<House>,
    pub stable_ordinal_built: Option<u32>,
    pub is_last_stable: bool,
    pub sheep_acquired_non_breeding: u32,
    pub sheep_cooked: u32,
    pub space_use_counts_this_game: BTreeMap<Space, u32>,
    pub used_space_this_round: BTreeSet<Space>,
}

/// Evaluation context for V02 predicates and count sources.
pub struct PredicateContext<'a> {
    pub public: &'a PublicState,
    pub card_set: &'a CardSet,
    pub owner: usize,
    pub source_card_id: Option<&'a str>,
    pub event: PredicateEventMetrics,
}

impl<'a> PredicateContext<'a> {
    pub fn new(public: &'a PublicState, card_set: &'a CardSet, owner: usize) -> Self {
        Self {
            public,
            card_set,
            owner,
            source_card_id: None,
            event: PredicateEventMetrics::default(),
        }
    }

    pub fn owner_player(&self) -> Option<&'a Player> {
        self.public.players.get(self.owner)
    }
}

/// Canonical V02 count sources and quantity expressions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountSource {
    Const(u32),
    CurrentRound,
    CompletedRounds,
    CompletedHarvests,
    /// Harvests at or after `public.round` (inclusive of current round if it is a harvest round).
    RemainingHarvests,
    /// Future harvest stages strictly after `public.round` (0 on round 14).
    RemainingFutureStages,
    Resource(Good),
    MissingBuildingMaterials,
    FamilySize,
    UnplacedWorkers,
    PlacedWorkersThisRound,
    MinorImprovementsInPlay,
    OccupationsInPlay,
    AllOccupationsInPlayExcludingThis,
    MajorImprovementsInPlay,
    BakingImprovementsInPlay,
    CookingImprovementsInPlay,
    Rooms,
    EmptyRoomsOfHouseType(House),
    UnfencedStables,
    FieldsByState(FieldStateFilter),
    PlayersWithHouseType(House),
    PersonOnAccumulationSpace,
    OccupationsWithoutAnimalCapacity,
    FencesBuiltThisEvent,
    RoomsRenovatedThisEvent,
    StablesBuiltThisTurn,
    BabyAnimalsGained,
    SpaceUseCountThisGame(Space),
}

impl CountSource {
    /// Evaluate this count source to a deterministic `u32` value in `ctx`.
    pub fn eval(&self, ctx: &PredicateContext<'_>) -> u32 {
        let Some(player) = ctx.owner_player() else {
            return 0;
        };
        match *self {
            Self::Const(n) => n,
            Self::CurrentRound => u32::from(ctx.public.round),
            Self::CompletedRounds => u32::from(ctx.public.round.saturating_sub(1)),
            Self::CompletedHarvests => HARVEST_ROUNDS
                .iter()
                .filter(|&&r| r < ctx.public.round)
                .count() as u32,
            Self::RemainingHarvests => HARVEST_ROUNDS
                .iter()
                .filter(|&&r| r >= ctx.public.round)
                .count() as u32,
            Self::RemainingFutureStages => HARVEST_ROUNDS
                .iter()
                .filter(|&&r| r > ctx.public.round)
                .count() as u32,
            Self::Resource(good) => player.supply.get(good),
            Self::MissingBuildingMaterials => BUILDING_RESOURCES
                .iter()
                .filter(|&&g| player.supply.get(g) == 0)
                .count() as u32,
            Self::FamilySize => u32::from(player.family),
            Self::UnplacedWorkers => unplaced_workers(ctx.public, ctx.owner),
            Self::PlacedWorkersThisRound => ctx
                .public
                .workers_placed
                .get(ctx.owner)
                .copied()
                .map_or(0, u32::from),
            Self::MinorImprovementsInPlay => {
                count_played_by_kind(player, ctx.card_set, CardKind::MinorImprovement, None)
            }
            Self::OccupationsInPlay => {
                count_played_by_kind(player, ctx.card_set, CardKind::Occupation, None)
            }
            Self::AllOccupationsInPlayExcludingThis => ctx
                .public
                .players
                .iter()
                .map(|p| {
                    count_played_by_kind(p, ctx.card_set, CardKind::Occupation, ctx.source_card_id)
                })
                .sum(),
            Self::MajorImprovementsInPlay => {
                crate::multi_role_card_ops::major_improvement_count(
                    &ctx.card_set.definitions,
                    player,
                )
            }
            Self::BakingImprovementsInPlay => player
                .improvements
                .iter()
                .filter(|&&imp| is_baking_major_improvement(imp))
                .count() as u32,
            Self::CookingImprovementsInPlay => player
                .improvements
                .iter()
                .filter(|&&imp| is_cooking_major_improvement(imp))
                .count() as u32,
            Self::Rooms => player.rooms() as u32,
            Self::EmptyRoomsOfHouseType(house) => {
                if player.house == house {
                    player.rooms().saturating_sub(usize::from(player.family)) as u32
                } else {
                    0
                }
            }
            Self::UnfencedStables => count_unfenced_stables(player),
            Self::FieldsByState(filter) => count_fields_by_state(player, filter),
            Self::PlayersWithHouseType(house) => ctx
                .public
                .players
                .iter()
                .filter(|p| p.house == house)
                .count() as u32,
            Self::PersonOnAccumulationSpace => ctx
                .public
                .used_by_player
                .get(ctx.owner)
                .map_or(0, |spaces| {
                    spaces.iter().filter(|&&s| is_accumulation_space(s)).count() as u32
                }),
            Self::OccupationsWithoutAnimalCapacity => {
                let holding_ids: BTreeSet<&str> = player
                    .card_animal_holdings
                    .iter()
                    .map(|h| h.card_id.as_str())
                    .collect();
                player
                    .played_cards
                    .iter()
                    .filter(|cid| {
                        ctx.card_set
                            .definition(cid)
                            .is_some_and(|d| d.kind == CardKind::Occupation)
                            && !holding_ids.contains(cid.as_str())
                    })
                    .count() as u32
            }
            Self::FencesBuiltThisEvent => ctx.event.fences_built_this_event,
            Self::RoomsRenovatedThisEvent => ctx.event.rooms_renovated_this_event,
            Self::StablesBuiltThisTurn => ctx.event.stables_built_this_turn,
            Self::BabyAnimalsGained => ctx.event.baby_animals_gained,
            Self::SpaceUseCountThisGame(space) => ctx
                .event
                .space_use_counts_this_game
                .get(&space)
                .copied()
                .unwrap_or(0),
        }
    }
}

/// Canonical V02 predicate AST.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum V02Predicate {
    /// Generic comparison between any two [`CountSource`] expressions.
    CompareCount {
        lhs: CountSource,
        op: CmpOp,
        rhs: CountSource,
    },
    /// `has_unplaced_person`: every player in `scope` has at least `min` unplaced workers.
    HasUnplacedPerson {
        scope: PlayerScope,
        min: u32,
    },
    /// `worker_placement_ordinal`: checks 1-indexed placement ordinal or `Last` in `scope`.
    WorkerPlacementOrdinal {
        ordinal: WorkerOrdinal,
        scope: OrdinalScope,
    },
    /// `no_livestock_on_farm`: player owns 0 sheep, 0 boar, and 0 cattle.
    NoLivestockOnFarm,
    /// `no_animals_in_home`: player has no pet in their house.
    NoAnimalsInHome,
    /// `renovation_target_is`: current renovation event targets `house`.
    RenovationTargetIs(House),
    /// `stable_ordinal_built`: built stable matches one of `values` or is the last stable.
    StableOrdinalBuilt {
        values: Vec<u32>,
        or_last_stable: bool,
    },
    /// `animal_types_bred_at_least`: at least `n` distinct species bred this breeding phase.
    AnimalTypesBredAtLeast(u32),
    /// `farmyard_goods_placed_this_phase`: at least `min` goods placed on farmyard this phase.
    FarmyardGoodsPlacedAtLeast(u32),
    /// `grain_converted_at_least`: at least `n` grain converted in the baking event.
    GrainConvertedAtLeast(u32),
    /// `compare_with_other_players`: compare owner against other players on `metric`.
    CompareWithOtherPlayers {
        metric: CrossPlayerMetric,
        op: CmpOp,
        scope: OtherPlayerScope,
        min_distinct_types: usize,
    },
    /// `game_history_constraint`: check game/round history metric against `value`.
    GameHistoryConstraint {
        metric: HistoryMetric,
        op: CmpOp,
        value: u32,
    },
    And(Vec<V02Predicate>),
    Or(Vec<V02Predicate>),
    Not(Box<V02Predicate>),
}

impl V02Predicate {
    /// Evaluate this predicate in `ctx`.
    pub fn eval(&self, ctx: &PredicateContext<'_>) -> bool {
        let Some(player) = ctx.owner_player() else {
            return false;
        };
        match self {
            Self::CompareCount { lhs, op, rhs } => op.eval(lhs.eval(ctx), rhs.eval(ctx)),
            Self::HasUnplacedPerson { scope, min } => {
                let player_count = ctx.public.players.len();
                match scope {
                    PlayerScope::Owner => unplaced_workers(ctx.public, ctx.owner) >= *min,
                    PlayerScope::AllOtherPlayers => (0..player_count)
                        .filter(|&pid| pid != ctx.owner)
                        .all(|pid| unplaced_workers(ctx.public, pid) >= *min),
                    PlayerScope::AllPlayers => {
                        (0..player_count).all(|pid| unplaced_workers(ctx.public, pid) >= *min)
                    }
                }
            }
            Self::WorkerPlacementOrdinal { ordinal, scope } => {
                eval_worker_ordinal(ctx, *ordinal, *scope)
            }
            Self::NoLivestockOnFarm => {
                player.animal_count(Animal::Sheep) == 0
                    && player.animal_count(Animal::Boar) == 0
                    && player.animal_count(Animal::Cattle) == 0
            }
            Self::NoAnimalsInHome => player.pet.is_none(),
            Self::RenovationTargetIs(house) => ctx.event.renovation_target == Some(*house),
            Self::StableOrdinalBuilt {
                values,
                or_last_stable,
            } => {
                (*or_last_stable && ctx.event.is_last_stable)
                    || ctx
                        .event
                        .stable_ordinal_built
                        .is_some_and(|ord| values.contains(&ord))
            }
            Self::AnimalTypesBredAtLeast(n) => ctx.event.animal_types_bred >= *n,
            Self::FarmyardGoodsPlacedAtLeast(min) => {
                ctx.event.farmyard_goods_placed_this_phase >= *min
            }
            Self::GrainConvertedAtLeast(n) => ctx.event.grain_converted_in_bake >= *n,
            Self::CompareWithOtherPlayers {
                metric,
                op,
                scope,
                min_distinct_types,
            } => eval_compare_with_other_players(ctx, *metric, *op, *scope, *min_distinct_types),
            Self::GameHistoryConstraint { metric, op, value } => {
                let actual = match *metric {
                    HistoryMetric::SheepAcquiredNonBreeding => {
                        ctx.event.sheep_acquired_non_breeding
                    }
                    HistoryMetric::SheepCooked => ctx.event.sheep_cooked,
                    HistoryMetric::UsedSpaceThisRound(space) => {
                        u32::from(ctx.event.used_space_this_round.contains(&space))
                    }
                };
                op.eval(actual, *value)
            }
            Self::And(preds) => preds.iter().all(|p| p.eval(ctx)),
            Self::Or(preds) => preds.iter().any(|p| p.eval(ctx)),
            Self::Not(pred) => !pred.eval(ctx),
        }
    }
}

/// Filter for `improvement_matches` (`C115`, `C137`, `D080`, `E054`, `E156`, `E165`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementFilter {
    pub kind: Option<ImprovementFilterKind>,
    pub cost_includes_good: Option<Good>,
    pub cost_min_amount: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementFilterKind {
    Minor,
    Major,
    Cooking,
    Baking,
}

/// Returns `true` iff `imp` is a major improvement that provides baking bread.
pub const fn is_baking_major_improvement(imp: Improvement) -> bool {
    matches!(
        imp,
        Improvement::Fireplace2
            | Improvement::Fireplace3
            | Improvement::Hearth4
            | Improvement::Hearth5
            | Improvement::ClayOven
            | Improvement::StoneOven
    )
}

/// Returns `true` iff `imp` is a major improvement that provides anytime cooking.
pub const fn is_cooking_major_improvement(imp: Improvement) -> bool {
    matches!(
        imp,
        Improvement::Fireplace2
            | Improvement::Fireplace3
            | Improvement::Hearth4
            | Improvement::Hearth5
    )
}

/// Evaluate `improvement_matches` against a Major [`Improvement`].
pub fn major_improvement_matches(imp: Improvement, filter: &ImprovementFilter) -> bool {
    if let Some(kind) = filter.kind {
        let ok = match kind {
            ImprovementFilterKind::Minor => false,
            ImprovementFilterKind::Major => true,
            ImprovementFilterKind::Cooking => is_cooking_major_improvement(imp),
            ImprovementFilterKind::Baking => is_baking_major_improvement(imp),
        };
        if !ok {
            return false;
        }
    }
    if let Some(good) = filter.cost_includes_good {
        let min_amt = filter.cost_min_amount.unwrap_or(1);
        let paid = major_improvement_cost(imp, good);
        if paid < min_amt {
            return false;
        }
    }
    true
}

/// Round-independent query. Use the round-aware variant for ByRound costs.
pub fn minor_card_matches(def: &CardDefinition, filter: &ImprovementFilter) -> bool {
    minor_card_matches_in_round(def, filter, 0)
}

/// Evaluate the printed alternatives available in the specified round.
pub fn minor_card_matches_in_round(
    def: &CardDefinition,
    filter: &ImprovementFilter,
    round: u8,
) -> bool {
    if def.kind != CardKind::MinorImprovement {
        return false;
    }
    if let Some(kind) = filter.kind {
        if kind != ImprovementFilterKind::Minor {
            return false;
        }
    }
    if let Some(good) = filter.cost_includes_good {
        let min_amt = filter.cost_min_amount.unwrap_or(1);
        let printed = crate::cards::printed_minor_improvement_cost(def, round);
        if !printed.iter().any(|&(g, n)| g == good && n >= min_amt) && min_amt > 0 {
            return false;
        }
    }
    true
}

fn major_improvement_cost(imp: Improvement, good: Good) -> u32 {
    match (imp, good) {
        (Improvement::Fireplace2, Good::Clay) => 2,
        (Improvement::Fireplace3, Good::Clay) => 3,
        (Improvement::Hearth4, Good::Clay) => 4,
        (Improvement::Hearth5, Good::Clay) => 5,
        (Improvement::ClayOven, Good::Clay) => 3,
        (Improvement::ClayOven, Good::Stone) => 1,
        (Improvement::StoneOven, Good::Clay) => 1,
        (Improvement::StoneOven, Good::Stone) => 3,
        (Improvement::Well, Good::Wood) => 1,
        (Improvement::Well, Good::Stone) => 3,
        (Improvement::Joinery, Good::Wood) => 2,
        (Improvement::Joinery, Good::Stone) => 2,
        (Improvement::Pottery, Good::Clay) => 2,
        (Improvement::Pottery, Good::Stone) => 2,
        (Improvement::Basketry, Good::Reed) => 2,
        (Improvement::Basketry, Good::Stone) => 2,
        _ => 0,
    }
}

fn unplaced_workers(public: &PublicState, pid: usize) -> u32 {
    let quota = public.work_quota.get(pid).copied().unwrap_or(0);
    let placed = public.workers_placed.get(pid).copied().unwrap_or(0);
    u32::from(quota.saturating_sub(placed))
}

fn eval_worker_ordinal(
    ctx: &PredicateContext<'_>,
    ordinal: WorkerOrdinal,
    scope: OrdinalScope,
) -> bool {
    match scope {
        OrdinalScope::Owner => {
            let quota = ctx.public.work_quota.get(ctx.owner).copied().unwrap_or(0);
            let placed = ctx
                .public
                .workers_placed
                .get(ctx.owner)
                .copied()
                .unwrap_or(0);
            match ordinal {
                WorkerOrdinal::Nth(n) => placed == n,
                WorkerOrdinal::Last => quota > 0 && placed == quota,
            }
        }
        OrdinalScope::Round => {
            let total_quota: u32 = ctx.public.work_quota.iter().map(|&q| u32::from(q)).sum();
            let total_placed: u32 = ctx
                .public
                .workers_placed
                .iter()
                .map(|&p| u32::from(p))
                .sum();
            match ordinal {
                WorkerOrdinal::Nth(n) => total_placed == u32::from(n),
                WorkerOrdinal::Last => total_quota > 0 && total_placed == total_quota,
            }
        }
    }
}

fn count_played_by_kind(
    player: &Player,
    card_set: &CardSet,
    kind: CardKind,
    exclude_id: Option<&str>,
) -> u32 {
    player
        .played_cards
        .iter()
        .filter(|cid| {
            exclude_id.is_none_or(|ex| cid.as_str() != ex)
                && card_set.definition(cid).is_some_and(|d| d.kind == kind)
        })
        .count() as u32
}

fn count_unfenced_stables(player: &Player) -> u32 {
    let fenced_cells: BTreeSet<usize> = player
        .pastures
        .iter()
        .flat_map(|p| p.cells.iter().copied())
        .collect();
    player
        .farm
        .iter()
        .enumerate()
        .filter(|(idx, cell)| cell.stable && !fenced_cells.contains(idx))
        .count() as u32
}

fn count_fields_by_state(player: &Player, filter: FieldStateFilter) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| match (filter, cell.tile) {
            (
                FieldStateFilter::Empty,
                Tile::Field {
                    crop: None,
                    remaining: 0,
                },
            ) => cell.field_stones == 0,
            (FieldStateFilter::Cultivated, Tile::Field { crop: Some(_), .. }) => true,
            (FieldStateFilter::Cultivated, Tile::Field { .. }) => cell.field_stones > 0,
            (
                FieldStateFilter::Grain,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining,
                },
            ) => remaining > 0,
            (
                FieldStateFilter::Vegetable,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining,
                },
            ) => remaining > 0,
            (
                FieldStateFilter::ExactGoods(n),
                Tile::Field {
                    crop: Some(_),
                    remaining,
                },
            ) => remaining == n,
            _ => false,
        })
        .count() as u32
}

fn eval_compare_with_other_players(
    ctx: &PredicateContext<'_>,
    metric: CrossPlayerMetric,
    op: CmpOp,
    scope: OtherPlayerScope,
    min_distinct_types: usize,
) -> bool {
    let Some(owner) = ctx.owner_player() else {
        return false;
    };
    let others: Vec<&Player> = ctx
        .public
        .players
        .iter()
        .enumerate()
        .filter(|&(pid, _)| pid != ctx.owner)
        .map(|(_, p)| p)
        .collect();
    if others.is_empty() {
        return false;
    }
    match metric {
        CrossPlayerMetric::BuildingResourceTypes => {
            let matching_types = BUILDING_RESOURCES
                .iter()
                .filter(|&&g| {
                    let my_val = owner.supply.get(g);
                    match scope {
                        OtherPlayerScope::AllOther => {
                            others.iter().all(|o| op.eval(my_val, o.supply.get(g)))
                        }
                        OtherPlayerScope::AnyOther => {
                            others.iter().any(|o| op.eval(my_val, o.supply.get(g)))
                        }
                    }
                })
                .count();
            matching_types >= min_distinct_types.max(1)
        }
        other_metric => {
            let extract = |p: &Player| match other_metric {
                CrossPlayerMetric::Good(g) => p.supply.get(g),
                CrossPlayerMetric::Rooms => p.rooms() as u32,
                CrossPlayerMetric::FamilySize => u32::from(p.family),
                CrossPlayerMetric::TotalLivestock => {
                    p.animal_count(Animal::Sheep)
                        + p.animal_count(Animal::Boar)
                        + p.animal_count(Animal::Cattle)
                }
                CrossPlayerMetric::BuildingResourceTypes => unreachable!(),
            };
            let my_val = extract(owner);
            match scope {
                OtherPlayerScope::AllOther => others.iter().all(|o| op.eval(my_val, extract(o))),
                OtherPlayerScope::AnyOther => others.iter().any(|o| op.eval(my_val, extract(o))),
            }
        }
    }
}

const fn is_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::Forest
            | Space::Copse
            | Space::Grove
            | Space::ClayPit
            | Space::Hollow
            | Space::ReedBank
            | Space::Fishing
            | Space::TravelingPlayers
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::SheepMarket
            | Space::PigMarket
            | Space::CattleMarket
    )
}

#[cfg(test)]
mod printed_cost_tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, verified_band_d_cards};
    use crate::model::{Config, Game};

    #[test]
    fn d080_counts_a064_clay_alternative_with_its_fixed_wood() {
        let mill = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A064")
            .unwrap();
        let mut filter = ImprovementFilter {
            cost_includes_good: Some(Good::Clay),
            cost_min_amount: Some(2),
            ..Default::default()
        };
        assert!(minor_card_matches(&mill, &filter));
        filter.cost_min_amount = Some(5);
        assert!(!minor_card_matches(&mill, &filter));

        let cost = crate::cards::printed_minor_improvement_cost(&mill, 1);
        assert!(cost.contains(&(Good::Wood, 1)));
        assert!(cost.contains(&(Good::Clay, 4)));
        assert!(cost.contains(&(Good::Stone, 2)));
        let mut game = Game::new(Config::default());
        let player = &mut game.public.players[0];
        player.played_cards.push("D080".into());
        let before = player.supply.get(Good::Stone);
        let cards = verified_band_d_cards();
        crate::engine::grant_after_improvement_printed_cost_gain(player, &cards, &cost).unwrap();
        assert_eq!(player.supply.get(Good::Stone), before + 1);
    }
}
