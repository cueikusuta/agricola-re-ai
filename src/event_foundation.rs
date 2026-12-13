//! Unified B1 Foundation: Events/Triggers/Frequency (V01), Condition Predicates & Quantity
//! Expressions (V02), and Space Selectors & Accumulation Operations (V03).
//!
//! Designed as a direct extension of [`crate::cards::CardEffect`], [`crate::cards::CardRequirement`],
//! and [`crate::card_events`] so cards share one composable event/condition/space substrate rather
//! than adding ad-hoc per-card engine variants.

use crate::cards::{CardEffect, CardKind, CardSet};
use crate::model::{Animal, Crop, Good, House, Improvement, Player, PublicState, Space, Tile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// V01: Triggers, Phase Boundaries, Actor Scope & Frequency Limits
// ---------------------------------------------------------------------------

/// Unified event timing and phase-boundary triggers (V01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventTiming {
    /// Immediately when the card is played.
    OnPlay,
    /// Immediately before placing a worker on an action space.
    BeforeWorkerPlacement,
    /// Immediately after resolving a worker placement on an action space.
    AfterWorkerSpace,
    /// End of a player's single turn (worker placement + action resolution).
    OnTurnEnd,
    /// End of the work phase (all workers placed, before returning home / harvest).
    AfterWorkPhase,
    /// Immediately after the returning-home phase (including non-harvest rounds).
    AfterReturningHome,
    /// Round 14, immediately before the final harvest begins.
    BeforeFinalHarvest,
    /// Immediately after the harvest field phase yields crops (before feeding).
    AfterFieldPhase,
    /// Start of the harvest feeding phase.
    HarvestFeedingStart,
    /// Immediately after the harvest feeding phase completes.
    HarvestFeedingEnd,
    /// During the harvest breeding phase (once newborn animals are determined).
    HarvestBreedingPhase,
    /// End of a harvest (after field, feeding, and breeding).
    AfterHarvest,
    /// Immediately before paying for / executing a house renovation.
    BeforeRenovation,
    /// Immediately after executing a house renovation.
    AfterRenovation,
    /// Immediately before paying for / building an improvement.
    BeforeImprovement,
    /// Immediately after building an improvement.
    AfterImprovement,
    /// Immediately before paying an occupation's play cost.
    BeforePayOccupationCost,
    /// Immediately after playing an occupation card.
    AfterOccupation,
    /// Immediately after building fences.
    AfterFenceBuild,
    /// Immediately after building a stable.
    AfterStableConstruction,
    /// Immediately after plowing a field via a plow action.
    AfterFieldPlowed,
    /// Immediately after converting goods to food via a cooking improvement.
    AfterCookingConversion,
    /// Immediately after gaining a good or animal (general acquisition event).
    AfterGoodGain,
    /// End-of-game bonus scoring evaluation.
    EndScoring,
}

impl EventTiming {
    pub fn key_suffix(self) -> &'static str {
        match self {
            Self::OnPlay => "on_play",
            Self::BeforeWorkerPlacement => "before_worker_placement",
            Self::AfterWorkerSpace => "after_worker_space",
            Self::OnTurnEnd => "on_turn_end",
            Self::AfterWorkPhase => "after_work_phase",
            Self::AfterReturningHome => "after_returning_home",
            Self::BeforeFinalHarvest => "before_final_harvest",
            Self::AfterFieldPhase => "after_field_phase",
            Self::HarvestFeedingStart => "harvest_feeding_start",
            Self::HarvestFeedingEnd => "harvest_feeding_end",
            Self::HarvestBreedingPhase => "harvest_breeding_phase",
            Self::AfterHarvest => "after_harvest",
            Self::BeforeRenovation => "before_renovation",
            Self::AfterRenovation => "after_renovation",
            Self::BeforeImprovement => "before_improvement",
            Self::AfterImprovement => "after_improvement",
            Self::BeforePayOccupationCost => "before_pay_occupation_cost",
            Self::AfterOccupation => "after_occupation",
            Self::AfterFenceBuild => "after_fence_build",
            Self::AfterStableConstruction => "after_stable_construction",
            Self::AfterFieldPlowed => "after_field_plowed",
            Self::AfterCookingConversion => "after_cooking_conversion",
            Self::AfterGoodGain => "after_good_gain",
            Self::EndScoring => "end_scoring",
        }
    }
}

/// Which acting player(s) can fire a card's trigger (V01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerActorScope {
    /// Only when the card owner is the actor.
    OwnerOnly,
    /// When any player (owner or opponent) is the actor.
    AnyPlayer,
    /// Only when another player (actor != owner) is the actor.
    OtherPlayerOnly,
}

impl TriggerActorScope {
    pub fn matches(self, owner: usize, actor: usize) -> bool {
        match self {
            Self::OwnerOnly => owner == actor,
            Self::AnyPlayer => true,
            Self::OtherPlayerOnly => owner != actor,
        }
    }
}

/// Per-period trigger frequency limit (V01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerFrequency {
    Unlimited,
    OncePerPlay,
    OncePerTurn,
    OncePerWorkPhase,
    OncePerRound,
    OncePerHarvest,
    OncePerGame,
    MaxPerRound(u32),
    MaxPerGame(u32),
}

// ---------------------------------------------------------------------------
// V03: Space Selector & Accumulation Operations
// ---------------------------------------------------------------------------

/// Canonical action space selector shared across triggers, predicates, and space ops (V03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceSelector {
    Exact(Space),
    AnyOf(Vec<Space>),
    AnyAccumulation,
    AnyNonAccumulation,
    AnyWoodAccumulation,
    AnyClayAccumulation,
    AnyStoneAccumulation,
    AnyBuildingResourceAccumulation,
    AnyAnimalAccumulation,
    MostRecentlyRevealedRoundSpace,
    RoundSlot(u8),
    RoundSlotRange { min: u8, max: u8 },
    OtherOfPair(Space, Space),
}

impl SpaceSelector {
    pub fn is_animal_accumulation_space(space: Space) -> bool {
        matches!(
            space,
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket
        )
    }

    pub fn is_accumulation_space(space: Space) -> bool {
        space.accumulation().is_some() || Self::is_animal_accumulation_space(space)
    }

    pub fn matches(&self, space: Space, public: &PublicState, used_space: Option<Space>) -> bool {
        match self {
            Self::Exact(s) => *s == space,
            Self::AnyOf(list) => list.contains(&space),
            Self::AnyAccumulation => Self::is_accumulation_space(space),
            Self::AnyNonAccumulation => !Self::is_accumulation_space(space),
            Self::AnyWoodAccumulation => space.accumulation().map(|(g, _)| g) == Some(Good::Wood),
            Self::AnyClayAccumulation => space.accumulation().map(|(g, _)| g) == Some(Good::Clay),
            Self::AnyStoneAccumulation => space.accumulation().map(|(g, _)| g) == Some(Good::Stone),
            Self::AnyBuildingResourceAccumulation => matches!(
                space.accumulation().map(|(g, _)| g),
                Some(Good::Wood | Good::Clay | Good::Reed | Good::Stone)
            ),
            Self::AnyAnimalAccumulation => Self::is_animal_accumulation_space(space),
            Self::MostRecentlyRevealedRoundSpace => public
                .revealed
                .last()
                .map(|rc| Space::from(*rc) == space)
                .unwrap_or(false),
            Self::RoundSlot(slot) => {
                if *slot == 0 {
                    return false;
                }
                public
                    .revealed
                    .get((*slot - 1) as usize)
                    .map(|rc| Space::from(*rc) == space)
                    .unwrap_or(false)
            }
            Self::RoundSlotRange { min, max } => {
                if *min == 0 || *min > *max {
                    return false;
                }
                for slot in *min..=*max {
                    if let Some(rc) = public.revealed.get((slot - 1) as usize) {
                        if Space::from(*rc) == space {
                            return true;
                        }
                    }
                }
                false
            }
            Self::OtherOfPair(a, b) => match used_space {
                Some(u) if u == *a => space == *b,
                Some(u) if u == *b => space == *a,
                _ => false,
            },
        }
    }

    /// Resolve all currently active/available board spaces matching this selector.
    pub fn resolve_spaces(&self, public: &PublicState, used_space: Option<Space>) -> Vec<Space> {
        let mut all_spaces = Space::regular_for(public.players.len());
        if public.additional_action_space_enabled {
            all_spaces.extend(Space::extra_for(public.players.len()));
        }
        all_spaces.push(Space::Lessons);
        if public.players.len() >= 3 {
            all_spaces.push(Space::ExtraLessons);
        }
        for rc in &public.revealed {
            all_spaces.push(Space::from(*rc));
        }
        // Include any space currently present in accumulation ledgers so custom/test
        // setups are always discovered.
        for &s in public.accumulations.keys() {
            if !all_spaces.contains(&s) {
                all_spaces.push(s);
            }
        }
        for &s in public.animal_accumulations.keys() {
            if !all_spaces.contains(&s) {
                all_spaces.push(s);
            }
        }
        all_spaces
            .into_iter()
            .filter(|&s| self.matches(s, public, used_space))
            .collect()
    }
}

/// Returns total units of `good` (or all goods if `None`) standing on `space`.
pub fn space_good_amount(public: &PublicState, space: Space, good: Option<Good>) -> u32 {
    let mut total = 0u32;
    if let Some((acc_good, _)) = space.accumulation() {
        if good.is_none() || good == Some(acc_good) {
            total += public.accumulations.get(&space).copied().unwrap_or(0);
        }
    }
    if let Some(extras) = public.space_extra_goods.get(&space) {
        match good {
            Some(g) => total += extras.get(&g).copied().unwrap_or(0),
            None => total += extras.values().copied().sum::<u32>(),
        }
    }
    if good.is_none() && SpaceSelector::is_animal_accumulation_space(space) {
        total += public
            .animal_accumulations
            .get(&space)
            .copied()
            .unwrap_or(0);
    }
    total
}

/// Add `amount` of `good` onto `space`. If `space` naturally accumulates `good`,
/// adds to `public.accumulations`; otherwise records in `public.space_extra_goods`.
pub fn add_good_to_space(public: &mut PublicState, space: Space, good: Good, amount: u32) {
    if amount == 0 {
        return;
    }
    if space.accumulation().map(|(g, _)| g) == Some(good) {
        *public.accumulations.entry(space).or_insert(0) += amount;
    } else {
        *public
            .space_extra_goods
            .entry(space)
            .or_default()
            .entry(good)
            .or_insert(0) += amount;
    }
}

/// Move up to `amount` of `good` from `from_space` to `to_space`.
/// Returns the actual number of units moved.
pub fn move_good_between_spaces(
    public: &mut PublicState,
    from_space: Space,
    to_space: Space,
    good: Good,
    amount: u32,
) -> u32 {
    if amount == 0 || from_space == to_space {
        return 0;
    }
    let mut moved = 0u32;
    if from_space.accumulation().map(|(g, _)| g) == Some(good) {
        if let Some(slot) = public.accumulations.get_mut(&from_space) {
            let take = (*slot).min(amount);
            *slot -= take;
            moved += take;
        }
    }
    if moved < amount {
        let remaining = amount - moved;
        if let Some(extras) = public.space_extra_goods.get_mut(&from_space) {
            if let Some(slot) = extras.get_mut(&good) {
                let take = (*slot).min(remaining);
                *slot -= take;
                moved += take;
                if *slot == 0 {
                    extras.remove(&good);
                }
            }
            if extras.is_empty() {
                public.space_extra_goods.remove(&from_space);
            }
        }
    }
    if moved > 0 {
        add_good_to_space(public, to_space, good, moved);
    }
    moved
}

/// Take all remaining units of `goods` from spaces matching `selector` and give them to `owner`.
pub fn take_all_from_spaces(
    public: &mut PublicState,
    owner: usize,
    selector: &SpaceSelector,
    goods: &[Good],
    used_space: Option<Space>,
) -> BTreeMap<Good, u32> {
    let targets = selector.resolve_spaces(public, used_space);
    let mut gained: BTreeMap<Good, u32> = BTreeMap::new();
    for space in targets {
        if let Some((acc_good, _)) = space.accumulation() {
            if goods.is_empty() || goods.contains(&acc_good) {
                let amt = public.accumulations.get(&space).copied().unwrap_or(0);
                if amt > 0 {
                    public.accumulations.insert(space, 0);
                    *gained.entry(acc_good).or_insert(0) += amt;
                }
            }
        }
        if let Some(extras) = public.space_extra_goods.get_mut(&space) {
            let keys: Vec<Good> = extras
                .keys()
                .copied()
                .filter(|g| goods.is_empty() || goods.contains(g))
                .collect();
            for g in keys {
                if let Some(amt) = extras.remove(&g) {
                    if amt > 0 {
                        *gained.entry(g).or_insert(0) += amt;
                    }
                }
            }
            if extras.is_empty() {
                public.space_extra_goods.remove(&space);
            }
        }
    }
    if let Some(player) = public.players.get_mut(owner) {
        for (&g, &amt) in &gained {
            player.supply.gain(g, amt);
        }
    }
    gained
}

// ---------------------------------------------------------------------------
// V02: Condition Predicates, Count Sources & Quantity Expressions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Lte,
    Gt,
    Gte,
}

impl CompareOp {
    pub fn eval(self, left: i32, right: i32) -> bool {
        match self {
            Self::Eq => left == right,
            Self::Ne => left != right,
            Self::Lt => left < right,
            Self::Lte => left <= right,
            Self::Gt => left > right,
            Self::Gte => left >= right,
        }
    }
}

/// Countable game, board, player, or event quantities (V02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountSource {
    CurrentRound,
    CompletedRounds,
    RemainingRounds,
    RemainingStages,
    RemainingHarvests,
    Resource(Good),
    Animal(Animal),
    TotalLivestock,
    Rooms,
    RoomsOfHouse(House),
    EmptyRoomsOfHouse(House),
    FamilyMembers,
    UnplacedPersons,
    Occupations,
    MinorImprovements,
    MajorImprovements,
    AllImprovements,
    BakingImprovements,
    CookingImprovements,
    AllOccupationsInPlayExcludingSelf,
    Pastures,
    PastureSpaces,
    Fields,
    EmptyFields,
    CultivatedFields,
    CropFields(Crop),
    Fences,
    Stables,
    UnfencedStables,
    OwnPersonsOnSpaces(SpaceSelector),
    AccumulationAmount {
        selector: SpaceSelector,
        good: Option<Good>,
    },
    SpacesWithGoodsCount {
        selector: SpaceSelector,
        good: Option<Good>,
        min_amount: u32,
    },
    EventTakenAmount,
    EventFencesBuilt,
    EventRoomsRenovated,
    EventStablesBuilt,
    EventBabyAnimalsGained,
    EventAnimalTypesBred,
    EventCookingGoodsConverted,
    EventGrainBaked,
    FarmyardGoodsPlacedThisPhase,
    CardPlayedRound,
    PlayersWithHouseType(House),
}

/// Composable arithmetic quantity expressions (V02): constants, counts, sums,
/// differences, products, ratios (floor/ceil div), min/max, and space diffs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityExpr {
    Const(i32),
    Count(CountSource),
    Add(Box<QuantityExpr>, Box<QuantityExpr>),
    Sub(Box<QuantityExpr>, Box<QuantityExpr>),
    Mul(Box<QuantityExpr>, Box<QuantityExpr>),
    FloorDiv(Box<QuantityExpr>, i32),
    CeilDiv(Box<QuantityExpr>, i32),
    Min(Box<QuantityExpr>, Box<QuantityExpr>),
    Max(Box<QuantityExpr>, Box<QuantityExpr>),
    AccumulationDiff { space_a: Space, space_b: Space },
}

/// Composable condition predicates (V02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionExpr {
    Always,
    And(Vec<ConditionExpr>),
    Or(Vec<ConditionExpr>),
    Not(Box<ConditionExpr>),
    Compare {
        left: QuantityExpr,
        op: CompareOp,
        right: QuantityExpr,
    },
    HouseIs(House),
    RenovationTargetIs(House),
    WorkerSpaceMatches(SpaceSelector),
    SpaceOccupied {
        selector: SpaceSelector,
        by_owner: Option<bool>,
    },
    OtherOfPairOccupied(Space, Space),
    WorkerOrdinalIs {
        ordinal: Option<u8>,
        is_last: bool,
    },
    StableOrdinalBuilt {
        values: Vec<u8>,
        is_last: bool,
    },
    NewPastureCreated {
        min_spaces: u8,
    },
    EventGoodIs(Good),
    EventAnimalIs(Animal),
    EventNotFromHarvestBreeding,
    OccupationPlayedFromHand {
        after_this_card: bool,
    },
    ImprovementMatches {
        is_major: Option<bool>,
        is_cooking: Option<bool>,
        is_baking: Option<bool>,
    },
    NoLivestockOnFarm,
    NoAnimalsInHome,
    CompareWithOtherPlayers {
        source: CountSource,
        op: CompareOp,
        all_others: bool,
    },
}

/// Event payload carried into the unified dispatcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventPayload {
    pub timing: EventTiming,
    pub actor: usize,
    pub used_space: Option<Space>,
    pub worker_ordinal: u8,
    pub taken_amount: u32,
    pub fences_built: u32,
    pub new_pasture_spaces: u8,
    pub rooms_renovated: u32,
    pub renovated_to: Option<House>,
    pub stables_built: u32,
    pub stable_ordinal: Option<u8>,
    pub baby_animals_gained: u32,
    pub animal_types_bred: u32,
    pub cooking_goods_converted: u32,
    pub grain_baked: u32,
    pub gained_good: Option<Good>,
    pub gained_animal: Option<Animal>,
    pub from_harvest_breeding: bool,
    pub played_card_id: Option<String>,
    pub played_card_kind: Option<CardKind>,
    pub played_improvement: Option<Improvement>,
}

impl EventPayload {
    pub fn new(timing: EventTiming, actor: usize) -> Self {
        Self {
            timing,
            actor,
            used_space: None,
            worker_ordinal: 0,
            taken_amount: 0,
            fences_built: 0,
            new_pasture_spaces: 0,
            rooms_renovated: 0,
            renovated_to: None,
            stables_built: 0,
            stable_ordinal: None,
            baby_animals_gained: 0,
            animal_types_bred: 0,
            cooking_goods_converted: 0,
            grain_baked: 0,
            gained_good: None,
            gained_animal: None,
            from_harvest_breeding: false,
            played_card_id: None,
            played_card_kind: None,
            played_improvement: None,
        }
    }
}

/// Actions executed when an [`EventRuleSpec`] triggers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventAction {
    GainResource {
        good: Good,
        amount: QuantityExpr,
    },
    GainPoints {
        amount: QuantityExpr,
    },
    /// Gain `amount` of the owner's scarcest building resource (deterministic
    /// policy for choice gains when no interactive pending window is open) plus
    /// optional `also_food`.
    GainChoiceBuildingResource {
        amount: u32,
        also_food: u32,
    },
    /// Plow up to `amount` empty farmyard cells orthogonally adjacent to existing
    /// fields (or any empty cell if no fields exist yet).
    PlowField {
        amount: u8,
    },
    /// Sow up to `max_fields` empty fields using grain/vegetable from supply.
    SowEmptyFields {
        max_fields: QuantityExpr,
    },
    /// Add `amount` of `good` onto spaces matching `target` (V03).
    AddGoodToSpace {
        target: SpaceSelector,
        good: Good,
        amount: QuantityExpr,
        from_owner: bool,
    },
    /// Move `amount` of `good` from first matching `from` space to first matching `to` space (V03).
    MoveGoodBetweenSpaces {
        from: SpaceSelector,
        to: SpaceSelector,
        good: Good,
        amount: QuantityExpr,
    },
    /// Take all remaining `goods` from spaces matching `selector` (V03, e.g. D098).
    TakeAllFromAccumulations {
        selector: SpaceSelector,
        goods: Vec<Good>,
    },
    /// Optional exchange (if affordable, executes). When `place_paid_on_space`
    /// is true and `payload.used_space` is `Some`, the paid good is placed on that space (D101).
    OptionalExchange {
        give_good: Option<Good>,
        give_animal: Option<Animal>,
        give_amount: u32,
        receive_good: Option<Good>,
        receive_amount: u32,
        receive_points: i32,
        place_paid_on_space: bool,
    },
    /// Optional build 1 clay room paying only `food_cost` (C149).
    OptionalBuildClayRoomForFood {
        food_cost: u32,
    },
    Sequence(Vec<EventAction>),
}

/// Complete declarative rule combining V01 (timing/scope/frequency),
/// V02 (condition/expressions), and V03 (space selectors/ops).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRuleSpec {
    pub timing: EventTiming,
    pub actor_scope: TriggerActorScope,
    pub frequency: TriggerFrequency,
    pub condition: ConditionExpr,
    pub action: EventAction,
    #[serde(default)]
    pub optional: bool,
}

// ---------------------------------------------------------------------------
// Evaluators (V02)
// ---------------------------------------------------------------------------

fn count_player_occupations(card_set: &CardSet, player: &Player) -> u32 {
    player
        .played_cards
        .iter()
        .filter(|id| {
            card_set
                .definition(id)
                .map(|d| d.kind == CardKind::Occupation)
                .unwrap_or(false)
        })
        .count() as u32
}

fn count_player_minors(card_set: &CardSet, player: &Player) -> u32 {
    player
        .played_cards
        .iter()
        .filter(|id| {
            card_set
                .definition(id)
                .map(|d| d.kind == CardKind::MinorImprovement)
                .unwrap_or(false)
        })
        .count() as u32
}

fn remaining_harvests_from_round(round: u8) -> i32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&hr| hr >= round)
        .count() as i32
}

fn completed_harvests_before_round(round: u8) -> i32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&hr| hr < round)
        .count() as i32
}

pub fn eval_count(
    source: &CountSource,
    card_set: &CardSet,
    public: &PublicState,
    owner: usize,
    card_id: &str,
    payload: &EventPayload,
) -> i32 {
    let Some(player) = public.players.get(owner) else {
        return 0;
    };
    match source {
        CountSource::CurrentRound => public.round as i32,
        CountSource::CompletedRounds => public.round.saturating_sub(1) as i32,
        CountSource::RemainingRounds => 14i32.saturating_sub(public.round as i32),
        CountSource::RemainingStages => (6 - completed_harvests_before_round(public.round)).max(0),
        CountSource::RemainingHarvests => remaining_harvests_from_round(public.round),
        CountSource::Resource(g) => player.supply.get(*g) as i32,
        CountSource::Animal(a) => player.animal_count(*a) as i32,
        CountSource::TotalLivestock => {
            (player.animal_count(Animal::Sheep)
                + player.animal_count(Animal::Boar)
                + player.animal_count(Animal::Cattle)) as i32
        }
        CountSource::Rooms => player.rooms() as i32,
        CountSource::RoomsOfHouse(h) => {
            if player.house == *h {
                player.rooms() as i32
            } else {
                0
            }
        }
        CountSource::EmptyRoomsOfHouse(h) => {
            if player.house == *h {
                (player.rooms() as i32 - player.family as i32).max(0)
            } else {
                0
            }
        }
        CountSource::FamilyMembers => player.family as i32,
        CountSource::UnplacedPersons => {
            let quota = public
                .work_quota
                .get(owner)
                .copied()
                .unwrap_or(player.family);
            let placed = public.workers_placed.get(owner).copied().unwrap_or(0);
            quota.saturating_sub(placed) as i32
        }
        CountSource::Occupations => count_player_occupations(card_set, player) as i32,
        CountSource::MinorImprovements => count_player_minors(card_set, player) as i32,
        CountSource::MajorImprovements => player.improvements.len() as i32,
        CountSource::AllImprovements => {
            player.improvements.len() as i32 + count_player_minors(card_set, player) as i32
        }
        CountSource::BakingImprovements => player
            .improvements
            .iter()
            .filter(|imp| {
                matches!(
                    imp,
                    Improvement::Fireplace2
                        | Improvement::Fireplace3
                        | Improvement::Hearth4
                        | Improvement::Hearth5
                        | Improvement::ClayOven
                        | Improvement::StoneOven
                )
            })
            .count() as i32,
        CountSource::CookingImprovements => player
            .improvements
            .iter()
            .filter(|imp| imp.is_cooking())
            .count() as i32,
        CountSource::AllOccupationsInPlayExcludingSelf => {
            let mut total = 0i32;
            for (pid, p) in public.players.iter().enumerate() {
                for id in &p.played_cards {
                    if pid == owner && id == card_id {
                        continue;
                    }
                    if card_set
                        .definition(id)
                        .map(|d| d.kind == CardKind::Occupation)
                        .unwrap_or(false)
                    {
                        total += 1;
                    }
                }
            }
            total
        }
        CountSource::Pastures => player.pastures.len() as i32,
        CountSource::PastureSpaces => player
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Pasture { .. }))
            .count() as i32,
        CountSource::Fields => player.fields() as i32,
        CountSource::EmptyFields => player
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { crop: None, .. }) && c.field_stones == 0)
            .count() as i32,
        CountSource::CultivatedFields => player
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { crop: Some(_), .. }))
            .count() as i32,
        CountSource::CropFields(crop) => player
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { crop: Some(cr), .. } if cr == *crop))
            .count() as i32,
        CountSource::Fences => player.fences.len() as i32,
        CountSource::Stables => player.farm.iter().filter(|c| c.stable).count() as i32,
        CountSource::UnfencedStables => player
            .farm
            .iter()
            .filter(|c| c.stable && !matches!(c.tile, Tile::Pasture { .. }))
            .count() as i32,
        CountSource::OwnPersonsOnSpaces(selector) => {
            let mut count = 0i32;
            for (&space, occupants) in &public.space_occupant_players {
                if selector.matches(space, public, payload.used_space) {
                    count += occupants.iter().filter(|&&pid| pid == owner).count() as i32;
                }
            }
            // Fallback to `space_occupant_owner` if `space_occupant_players` was not populated
            // (e.g. legacy test fixtures).
            if public.space_occupant_players.is_empty() {
                for (&space, &occ_owner) in &public.space_occupant_owner {
                    if occ_owner == owner && selector.matches(space, public, payload.used_space) {
                        count += 1;
                    }
                }
            }
            count
        }
        CountSource::AccumulationAmount { selector, good } => {
            let spaces = selector.resolve_spaces(public, payload.used_space);
            spaces
                .into_iter()
                .map(|s| space_good_amount(public, s, *good) as i32)
                .sum()
        }
        CountSource::SpacesWithGoodsCount {
            selector,
            good,
            min_amount,
        } => {
            let spaces = selector.resolve_spaces(public, payload.used_space);
            spaces
                .into_iter()
                .filter(|&s| space_good_amount(public, s, *good) >= *min_amount)
                .count() as i32
        }
        CountSource::EventTakenAmount => payload.taken_amount as i32,
        CountSource::EventFencesBuilt => payload.fences_built as i32,
        CountSource::EventRoomsRenovated => payload.rooms_renovated as i32,
        CountSource::EventStablesBuilt => payload.stables_built as i32,
        CountSource::EventBabyAnimalsGained => payload.baby_animals_gained as i32,
        CountSource::EventAnimalTypesBred => payload.animal_types_bred as i32,
        CountSource::EventCookingGoodsConverted => payload.cooking_goods_converted as i32,
        CountSource::EventGrainBaked => payload.grain_baked as i32,
        CountSource::FarmyardGoodsPlacedThisPhase => public
            .farmyard_goods_placed_this_phase
            .get(owner)
            .copied()
            .unwrap_or(0) as i32,
        CountSource::CardPlayedRound => public
            .card_played_round
            .get(&owner)
            .and_then(|m| m.get(card_id))
            .copied()
            .unwrap_or(u8::MAX) as i32,
        CountSource::PlayersWithHouseType(h) => {
            public.players.iter().filter(|p| p.house == *h).count() as i32
        }
    }
}

pub fn eval_quantity(
    expr: &QuantityExpr,
    card_set: &CardSet,
    public: &PublicState,
    owner: usize,
    card_id: &str,
    payload: &EventPayload,
) -> i32 {
    match expr {
        QuantityExpr::Const(v) => *v,
        QuantityExpr::Count(src) => eval_count(src, card_set, public, owner, card_id, payload),
        QuantityExpr::Add(a, b) => {
            eval_quantity(a, card_set, public, owner, card_id, payload)
                + eval_quantity(b, card_set, public, owner, card_id, payload)
        }
        QuantityExpr::Sub(a, b) => {
            eval_quantity(a, card_set, public, owner, card_id, payload)
                - eval_quantity(b, card_set, public, owner, card_id, payload)
        }
        QuantityExpr::Mul(a, b) => {
            eval_quantity(a, card_set, public, owner, card_id, payload)
                * eval_quantity(b, card_set, public, owner, card_id, payload)
        }
        QuantityExpr::FloorDiv(a, d) => {
            if *d == 0 {
                0
            } else {
                eval_quantity(a, card_set, public, owner, card_id, payload).div_euclid(*d)
            }
        }
        QuantityExpr::CeilDiv(a, d) => {
            if *d <= 0 {
                0
            } else {
                let v = eval_quantity(a, card_set, public, owner, card_id, payload);
                if v <= 0 {
                    0
                } else {
                    (v + *d - 1) / *d
                }
            }
        }
        QuantityExpr::Min(a, b) => eval_quantity(a, card_set, public, owner, card_id, payload)
            .min(eval_quantity(b, card_set, public, owner, card_id, payload)),
        QuantityExpr::Max(a, b) => eval_quantity(a, card_set, public, owner, card_id, payload)
            .max(eval_quantity(b, card_set, public, owner, card_id, payload)),
        QuantityExpr::AccumulationDiff { space_a, space_b } => {
            let a = space_good_amount(public, *space_a, None) as i32;
            let b = space_good_amount(public, *space_b, None) as i32;
            a - b
        }
    }
}

fn is_space_occupied(
    public: &PublicState,
    space: Space,
    by_owner: Option<bool>,
    owner: usize,
) -> bool {
    let players = public.space_occupant_players.get(&space);
    let occupied_any = public.used.contains(&space)
        || public.space_occupants.get(&space).copied().unwrap_or(0) > 0
        || players.map(|v| !v.is_empty()).unwrap_or(false);
    match by_owner {
        None => occupied_any,
        Some(true) => {
            if let Some(list) = players {
                list.contains(&owner)
            } else {
                public.space_occupant_owner.get(&space).copied() == Some(owner)
            }
        }
        Some(false) => {
            if let Some(list) = players {
                list.iter().any(|&pid| pid != owner)
            } else {
                public
                    .space_occupant_owner
                    .get(&space)
                    .map(|&pid| pid != owner)
                    .unwrap_or(false)
            }
        }
    }
}

pub fn eval_condition(
    cond: &ConditionExpr,
    card_set: &CardSet,
    public: &PublicState,
    owner: usize,
    card_id: &str,
    payload: &EventPayload,
) -> bool {
    let Some(player) = public.players.get(owner) else {
        return false;
    };
    match cond {
        ConditionExpr::Always => true,
        ConditionExpr::And(list) => list
            .iter()
            .all(|c| eval_condition(c, card_set, public, owner, card_id, payload)),
        ConditionExpr::Or(list) => list
            .iter()
            .any(|c| eval_condition(c, card_set, public, owner, card_id, payload)),
        ConditionExpr::Not(inner) => {
            !eval_condition(inner, card_set, public, owner, card_id, payload)
        }
        ConditionExpr::Compare { left, op, right } => {
            let l = eval_quantity(left, card_set, public, owner, card_id, payload);
            let r = eval_quantity(right, card_set, public, owner, card_id, payload);
            op.eval(l, r)
        }
        ConditionExpr::HouseIs(h) => player.house == *h,
        ConditionExpr::RenovationTargetIs(h) => payload.renovated_to == Some(*h),
        ConditionExpr::WorkerSpaceMatches(sel) => payload
            .used_space
            .map(|s| sel.matches(s, public, payload.used_space))
            .unwrap_or(false),
        ConditionExpr::SpaceOccupied { selector, by_owner } => {
            let spaces = selector.resolve_spaces(public, payload.used_space);
            spaces
                .into_iter()
                .any(|s| is_space_occupied(public, s, *by_owner, owner))
        }
        ConditionExpr::OtherOfPairOccupied(a, b) => match payload.used_space {
            Some(u) if u == *a => is_space_occupied(public, *b, None, owner),
            Some(u) if u == *b => is_space_occupied(public, *a, None, owner),
            _ => false,
        },
        ConditionExpr::WorkerOrdinalIs { ordinal, is_last } => {
            if *is_last {
                let quota = public
                    .work_quota
                    .get(payload.actor)
                    .copied()
                    .unwrap_or(player.family);
                payload.worker_ordinal > 0 && payload.worker_ordinal == quota
            } else if let Some(n) = ordinal {
                payload.worker_ordinal == *n
            } else {
                false
            }
        }
        ConditionExpr::StableOrdinalBuilt { values, is_last } => {
            let Some(ord) = payload.stable_ordinal else {
                return false;
            };
            if *is_last {
                ord == 4
            } else {
                values.contains(&ord)
            }
        }
        ConditionExpr::NewPastureCreated { min_spaces } => {
            payload.new_pasture_spaces >= *min_spaces
        }
        ConditionExpr::EventGoodIs(g) => payload.gained_good == Some(*g),
        ConditionExpr::EventAnimalIs(a) => payload.gained_animal == Some(*a),
        ConditionExpr::EventNotFromHarvestBreeding => !payload.from_harvest_breeding,
        ConditionExpr::OccupationPlayedFromHand { after_this_card } => {
            if payload.played_card_kind != Some(CardKind::Occupation) {
                return false;
            }
            if *after_this_card {
                payload.played_card_id.as_deref() != Some(card_id)
            } else {
                true
            }
        }
        ConditionExpr::ImprovementMatches {
            is_major,
            is_cooking,
            is_baking,
        } => {
            if let Some(maj) = is_major {
                let actual = payload.played_improvement.is_some();
                if actual != *maj {
                    return false;
                }
            }
            if let Some(cook) = is_cooking {
                let actual = payload
                    .played_improvement
                    .map(|i| i.is_cooking())
                    .unwrap_or(false);
                if actual != *cook {
                    return false;
                }
            }
            if let Some(bake) = is_baking {
                let actual = payload
                    .played_improvement
                    .map(|i| {
                        matches!(
                            i,
                            Improvement::Fireplace2
                                | Improvement::Fireplace3
                                | Improvement::Hearth4
                                | Improvement::Hearth5
                                | Improvement::ClayOven
                                | Improvement::StoneOven
                        )
                    })
                    .unwrap_or(false);
                if actual != *bake {
                    return false;
                }
            }
            true
        }
        ConditionExpr::NoLivestockOnFarm => {
            player.animal_count(Animal::Sheep) == 0
                && player.animal_count(Animal::Boar) == 0
                && player.animal_count(Animal::Cattle) == 0
        }
        ConditionExpr::NoAnimalsInHome => player.pet.is_none(),
        ConditionExpr::CompareWithOtherPlayers {
            source,
            op,
            all_others,
        } => {
            let own = eval_count(source, card_set, public, owner, card_id, payload);
            let mut others = (0..public.players.len()).filter(|&pid| pid != owner);
            if *all_others {
                others.all(|pid| {
                    let other = eval_count(source, card_set, public, pid, card_id, payload);
                    op.eval(own, other)
                })
            } else {
                others.any(|pid| {
                    let other = eval_count(source, card_set, public, pid, card_id, payload);
                    op.eval(own, other)
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Frequency Gate & Unified Dispatcher (V01 + V02 + V03)
// ---------------------------------------------------------------------------

fn freq_key(owner: usize, card_id: &str, rule_idx: usize, timing: EventTiming) -> String {
    format!("{owner}:{card_id}:{rule_idx}:{}", timing.key_suffix())
}

pub fn can_fire_frequency(
    public: &PublicState,
    owner: usize,
    card_id: &str,
    rule_idx: usize,
    timing: EventTiming,
    frequency: TriggerFrequency,
) -> bool {
    let key = freq_key(owner, card_id, rule_idx, timing);
    match frequency {
        TriggerFrequency::Unlimited | TriggerFrequency::OncePerPlay => true,
        TriggerFrequency::OncePerTurn => public.card_uses_turn.get(&key).copied().unwrap_or(0) < 1,
        TriggerFrequency::OncePerWorkPhase => {
            public.card_uses_work_phase.get(&key).copied().unwrap_or(0) < 1
        }
        TriggerFrequency::OncePerRound => public.card_uses.get(&key).copied().unwrap_or(0) < 1,
        TriggerFrequency::OncePerHarvest => {
            public.card_uses_harvest.get(&key).copied().unwrap_or(0) < 1
        }
        TriggerFrequency::OncePerGame => public.card_uses_game.get(&key).copied().unwrap_or(0) < 1,
        TriggerFrequency::MaxPerRound(max) => {
            public.card_uses.get(&key).copied().unwrap_or(0) < max
        }
        TriggerFrequency::MaxPerGame(max) => {
            public.card_uses_game.get(&key).copied().unwrap_or(0) < max
        }
    }
}

pub fn record_frequency_use(
    public: &mut PublicState,
    owner: usize,
    card_id: &str,
    rule_idx: usize,
    timing: EventTiming,
    frequency: TriggerFrequency,
) {
    let key = freq_key(owner, card_id, rule_idx, timing);
    match frequency {
        TriggerFrequency::Unlimited | TriggerFrequency::OncePerPlay => {}
        TriggerFrequency::OncePerTurn => {
            *public.card_uses_turn.entry(key).or_insert(0) += 1;
        }
        TriggerFrequency::OncePerWorkPhase => {
            *public.card_uses_work_phase.entry(key).or_insert(0) += 1;
        }
        TriggerFrequency::OncePerRound | TriggerFrequency::MaxPerRound(_) => {
            *public.card_uses.entry(key).or_insert(0) += 1;
        }
        TriggerFrequency::OncePerHarvest => {
            *public.card_uses_harvest.entry(key).or_insert(0) += 1;
        }
        TriggerFrequency::OncePerGame | TriggerFrequency::MaxPerGame(_) => {
            *public.card_uses_game.entry(key).or_insert(0) += 1;
        }
    }
}

fn auto_plow_one_field(player: &mut Player) -> bool {
    let has_field = player
        .farm
        .iter()
        .any(|c| matches!(c.tile, Tile::Field { .. }));
    for idx in 0..player.farm.len() {
        if !matches!(player.farm[idx].tile, Tile::Empty) || player.farm[idx].stable {
            continue;
        }
        if has_field {
            let r = idx / 5;
            let c = idx % 5;

            let mut touches_field = false;
            if r > 0 && matches!(player.farm[(r - 1) * 5 + c].tile, Tile::Field { .. }) {
                touches_field = true;
            }
            if r + 1 < 3 && matches!(player.farm[(r + 1) * 5 + c].tile, Tile::Field { .. }) {
                touches_field = true;
            }
            if c > 0 && matches!(player.farm[r * 5 + (c - 1)].tile, Tile::Field { .. }) {
                touches_field = true;
            }
            if c + 1 < 5 && matches!(player.farm[r * 5 + (c + 1)].tile, Tile::Field { .. }) {
                touches_field = true;
            }
            if !touches_field {
                continue;
            }
        }
        player.farm[idx].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        return true;
    }
    false
}

fn auto_sow_one_empty_field(player: &mut Player) -> bool {
    let crop = if player.supply.vegetable > 0 {
        Crop::Vegetable
    } else if player.supply.grain > 0 {
        Crop::Grain
    } else {
        return false;
    };
    for cell in &mut player.farm {
        if matches!(cell.tile, Tile::Field { crop: None, .. }) && cell.field_stones == 0 {
            let (good, count) = match crop {
                Crop::Grain => (Good::Grain, 3),
                Crop::Vegetable => (Good::Vegetable, 2),
            };
            if player.supply.pay(good, 1).is_ok() {
                cell.tile = Tile::Field {
                    crop: Some(crop),
                    remaining: count,
                };
                return true;
            }
        }
    }
    false
}

fn remove_one_animal(player: &mut Player, animal: Animal) -> bool {
    if player.pet == Some(animal) {
        player.pet = None;
        return true;
    }
    for cell in &mut player.farm {
        if cell.stable_animal == Some(animal) {
            cell.stable_animal = None;
            return true;
        }
    }
    for pasture in &mut player.pastures {
        if pasture.animal == Some(animal) && pasture.quantity > 0 {
            pasture.quantity -= 1;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            return true;
        }
    }
    false
}

fn auto_build_clay_room(player: &mut Player) -> bool {
    if player.house != House::Clay {
        return false;
    }
    for idx in 0..player.farm.len() {
        if !matches!(player.farm[idx].tile, Tile::Empty) || player.farm[idx].stable {
            continue;
        }
        let r = idx / 5;
        let c = idx % 5;
        let touches_room = (r > 0 && matches!(player.farm[(r - 1) * 5 + c].tile, Tile::Room))
            || (r + 1 < 3 && matches!(player.farm[(r + 1) * 5 + c].tile, Tile::Room))
            || (c > 0 && matches!(player.farm[r * 5 + (c - 1)].tile, Tile::Room))
            || (c + 1 < 5 && matches!(player.farm[r * 5 + (c + 1)].tile, Tile::Room));
        if touches_room {
            player.farm[idx].tile = Tile::Room;
            return true;
        }
    }
    false
}

fn execute_action(
    action: &EventAction,
    card_set: &CardSet,
    public: &mut PublicState,
    owner: usize,
    card_id: &str,
    payload: &EventPayload,
) -> bool {
    match action {
        EventAction::GainResource { good, amount } => {
            let amt =
                eval_quantity(amount, card_set, public, owner, card_id, payload).max(0) as u32;
            if amt == 0 {
                return false;
            }
            if let Some(p) = public.players.get_mut(owner) {
                p.supply.gain(*good, amt);
                true
            } else {
                false
            }
        }
        EventAction::GainPoints { amount } => {
            let amt = eval_quantity(amount, card_set, public, owner, card_id, payload);
            if amt == 0 {
                return false;
            }
            if let Some(p) = public.players.get_mut(owner) {
                p.bonus_points += amt;
                true
            } else {
                false
            }
        }
        EventAction::GainChoiceBuildingResource { amount, also_food } => {
            let Some(p) = public.players.get_mut(owner) else {
                return false;
            };
            if *amount > 0 {
                // Deterministic tie-broken scarcest building resource: wood < clay < reed < stone.
                let choices = [
                    (Good::Wood, p.supply.wood),
                    (Good::Clay, p.supply.clay),
                    (Good::Reed, p.supply.reed),
                    (Good::Stone, p.supply.stone),
                ];
                let chosen = choices
                    .into_iter()
                    .min_by_key(|(_, qty)| *qty)
                    .map(|(g, _)| g)
                    .unwrap_or(Good::Wood);
                p.supply.gain(chosen, *amount);
            }
            if *also_food > 0 {
                p.supply.gain(Good::Food, *also_food);
            }
            *amount > 0 || *also_food > 0
        }
        EventAction::PlowField { amount } => {
            let Some(p) = public.players.get_mut(owner) else {
                return false;
            };
            let mut plowed = 0u8;
            for _ in 0..*amount {
                if auto_plow_one_field(p) {
                    plowed += 1;
                } else {
                    break;
                }
            }
            plowed > 0
        }
        EventAction::SowEmptyFields { max_fields } => {
            let limit =
                eval_quantity(max_fields, card_set, public, owner, card_id, payload).max(0) as u32;
            if limit == 0 {
                return false;
            }
            let Some(p) = public.players.get_mut(owner) else {
                return false;
            };
            let mut sown = 0u32;
            for _ in 0..limit {
                if auto_sow_one_empty_field(p) {
                    sown += 1;
                } else {
                    break;
                }
            }
            if sown > 0 {
                if owner >= public.farmyard_goods_placed_this_phase.len() {
                    public.farmyard_goods_placed_this_phase.resize(owner + 1, 0);
                }
                public.farmyard_goods_placed_this_phase[owner] += sown;
            }
            sown > 0
        }
        EventAction::AddGoodToSpace {
            target,
            good,
            amount,
            from_owner,
        } => {
            let amt =
                eval_quantity(amount, card_set, public, owner, card_id, payload).max(0) as u32;
            if amt == 0 {
                return false;
            }
            let spaces = target.resolve_spaces(public, payload.used_space);
            let Some(&dest) = spaces.first() else {
                return false;
            };
            if *from_owner {
                let Some(p) = public.players.get_mut(owner) else {
                    return false;
                };
                if !p.supply.pay(*good, amt).is_ok() {
                    return false;
                }
            }
            add_good_to_space(public, dest, *good, amt);
            true
        }
        EventAction::MoveGoodBetweenSpaces {
            from,
            to,
            good,
            amount,
        } => {
            let amt =
                eval_quantity(amount, card_set, public, owner, card_id, payload).max(0) as u32;
            if amt == 0 {
                return false;
            }
            let from_spaces = from.resolve_spaces(public, payload.used_space);
            let to_spaces = to.resolve_spaces(public, payload.used_space);
            let (Some(&src), Some(&dst)) = (from_spaces.first(), to_spaces.first()) else {
                return false;
            };
            move_good_between_spaces(public, src, dst, *good, amt) > 0
        }
        EventAction::TakeAllFromAccumulations { selector, goods } => {
            let gained = take_all_from_spaces(public, owner, selector, goods, payload.used_space);
            !gained.is_empty()
        }
        EventAction::OptionalExchange {
            give_good,
            give_animal,
            give_amount,
            receive_good,
            receive_amount,
            receive_points,
            place_paid_on_space,
        } => {
            let Some(p) = public.players.get_mut(owner) else {
                return false;
            };
            if let Some(g) = give_good {
                if p.supply.get(*g) < *give_amount {
                    return false;
                }
            }
            if let Some(a) = give_animal {
                if p.animal_count(*a) < *give_amount {
                    return false;
                }
            }
            if let Some(g) = give_good {
                if !p.supply.pay(*g, *give_amount).is_ok() {
                    return false;
                }
            }
            if let Some(a) = give_animal {
                for _ in 0..*give_amount {
                    if !remove_one_animal(p, *a) {
                        return false;
                    }
                }
            }
            if let Some(rg) = receive_good {
                p.supply.gain(*rg, *receive_amount);
            }
            if *receive_points != 0 {
                p.bonus_points += *receive_points;
            }
            if *place_paid_on_space {
                if let (Some(g), Some(space)) = (give_good, payload.used_space) {
                    add_good_to_space(public, space, *g, *give_amount);
                }
            }
            true
        }
        EventAction::OptionalBuildClayRoomForFood { food_cost } => {
            let Some(p) = public.players.get_mut(owner) else {
                return false;
            };
            if p.house != House::Clay || p.supply.food < *food_cost {
                return false;
            }
            if auto_build_clay_room(p) {
                p.supply.food -= *food_cost;
                true
            } else {
                false
            }
        }
        EventAction::Sequence(actions) => {
            let mut any = false;
            for act in actions {
                if execute_action(act, card_set, public, owner, card_id, payload) {
                    any = true;
                }
            }
            any
        }
    }
}

/// Dispatch all [`CardEffect::EventRule`] effects matching `payload.timing` across all
/// players (or only `only_card` when `timing == EventTiming::OnPlay`).
/// Returns the number of rules that fired.
pub fn dispatch_event_rules(
    card_set: &CardSet,
    public: &mut PublicState,
    payload: &EventPayload,
) -> u32 {
    if !card_set.enabled() {
        return 0;
    }
    let mut fired = 0u32;

    // Collect candidate (owner, card_id, rule_idx, rule) first so we don't hold an
    // immutable borrow of `public` across execution.
    let mut candidates: Vec<(usize, String, usize, EventRuleSpec)> = Vec::new();
    for (owner, player) in public.players.iter().enumerate() {
        let played = player.played_cards.clone();
        for card_id in played {
            if payload.timing == EventTiming::OnPlay
                && payload.played_card_id.as_deref() != Some(card_id.as_str())
            {
                continue;
            }
            let Some(def) = card_set.definition(&card_id) else {
                continue;
            };
            for (rule_idx, eff) in def.effects.iter().enumerate() {
                if let CardEffect::EventRule(rule) = eff {
                    if rule.timing == payload.timing
                        && rule.actor_scope.matches(owner, payload.actor)
                    {
                        candidates.push((owner, card_id.clone(), rule_idx, (**rule).clone()));
                    }
                }
            }
        }
    }

    for (owner, card_id, rule_idx, rule) in candidates {
        if !can_fire_frequency(
            public,
            owner,
            &card_id,
            rule_idx,
            rule.timing,
            rule.frequency,
        ) {
            continue;
        }
        if !eval_condition(&rule.condition, card_set, public, owner, &card_id, payload) {
            continue;
        }
        if execute_action(&rule.action, card_set, public, owner, &card_id, payload) {
            record_frequency_use(
                public,
                owner,
                &card_id,
                rule_idx,
                rule.timing,
                rule.frequency,
            );
            fired += 1;
        }
    }
    fired
}

/// Evaluate end-game scoring bonus from any [`CardEffect::EventRule`] with
/// `EventTiming::EndScoring` owned by `owner`.
pub fn end_game_event_rule_bonus(card_set: &CardSet, public: &PublicState, owner: usize) -> i32 {
    if !card_set.enabled() {
        return 0;
    }
    let Some(player) = public.players.get(owner) else {
        return 0;
    };
    let payload = EventPayload::new(EventTiming::EndScoring, owner);
    let mut total = 0i32;
    for card_id in &player.played_cards {
        let Some(def) = card_set.definition(card_id) else {
            continue;
        };
        for eff in &def.effects {
            if let CardEffect::EventRule(rule) = eff {
                if rule.timing == EventTiming::EndScoring
                    && eval_condition(&rule.condition, card_set, public, owner, card_id, &payload)
                {
                    if let EventAction::GainPoints { amount } = &rule.action {
                        total += eval_quantity(amount, card_set, public, owner, card_id, &payload);
                    }
                }
            }
        }
    }
    total
}
