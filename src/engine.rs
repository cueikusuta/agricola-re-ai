//! Transactional rule application. Detail policies live outside this module.
mod construction;
pub(crate) use construction::{affordable_room_bundle, build_room_bundle};

use construction::*;
pub(crate) use construction::{
    available_room_cells, build_free_stable, build_room_with_payment,
    build_room_with_reed_discount, build_stable_with_clay, build_stable_with_wood,
    can_build_room_with_reed_discount, can_pay_room_with_wood, can_renovate_with_cost,
    check_wood_sites, default_room_build_sites, free_stable_site_candidates, plowable_cells,
    renovate_with_cost, renovation_offer, renovation_quote, renovation_reed_cost,
    renovation_target, room_build_candidates, room_quote, settle_renovation_decision,
    sowable_cells, stable_site_available, take_clay_from_cells, ConstructionQuote,
};
mod fencing;
use fencing::*;
pub(crate) use fencing::{
    build_free_single_cell_pasture, build_pastures_with_plan, build_specified_pasture, fence_edges,
    free_single_cell_pasture_candidates,
};
pub use fencing::{
    general_split_candidate, single_cell_pasture, split_candidate, split_occupied_candidate,
};
mod baking;
pub(crate) use baking::bake_bread_max;
use baking::*;
mod animals;
pub(crate) use animals::cook_value as animal_cooking_food;
pub use animals::place_animals;
pub(crate) use animals::rearrange_animals;
use animals::*;

use crate::breeding::BreedingPlan;
use crate::card_events::{
    dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
};
use crate::card_zones::{play_from_hand, CardMoveCtx};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use crate::pending::Transition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plant {
    pub cell: usize,
    pub crop: Crop,
    /// Whether to place the extra crop from B115 板金工の親方 on this field.
    /// Defaults to false for backward compatibility with older saves/replays.
    #[serde(default)]
    pub extra: bool,
}

#[cfg(test)]
mod future_round_reservation_tests;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalPlan {
    pub animal: Animal,
    pub to_pastures: Vec<(u8, u32)>,
    pub to_stables: Vec<usize>,
    pub pet: bool,
    pub cook: u32,
    pub discard: u32,
    /// Animals kept on card holding spaces (the common card-holding
    /// infrastructure, see `crate::card_animal_hold`): one entry per target
    /// card. Empty for saves and replays written before the feature existed.
    #[serde(default)]
    pub to_cards: Vec<CardAnimalMove>,
}
impl AnimalPlan {
    pub fn discard_all(animal: Animal, n: u32) -> Self {
        Self {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: n,
            to_cards: vec![],
        }
    }
}
/// One placement onto a played card's animal-holding space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalMove {
    pub card_id: String,
    pub quantity: u32,
}
/// The complete final animal list of one card holding space, submitted by a
/// rearrangement free action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalState {
    pub card_id: String,
    pub animals: Vec<Animal>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastureOccupancy {
    pub animal: Option<Animal>,
    pub quantity: u32,
}
/// How a player acquires a major improvement. Paying its printed cost is
/// legal even if an exchangeable Fireplace is already owned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurchaseMode {
    /// Compatibility behavior for older M1 actions: exchange the first
    /// owned Fireplace for a Cooking Hearth, otherwise pay the cost.
    Auto,
    Pay,
    Exchange(Improvement),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BakeAllocation {
    pub improvement: Improvement,
    pub grain: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    None,
    MarketChoice(Good),
    PlayOccupation {
        card_id: String,
    },
    PlayOccupationChoice {
        card_id: String,
        option: usize,
    },
    /// Play an occupation and choose its future round spaces at play time.
    PlayOccupationWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    PlayMinor {
        card_id: String,
    },
    /// Play a minor improvement and choose its future round spaces.
    PlayMinorWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    /// Play a minor improvement that chooses the first good in an alternating
    /// future-round sequence (B041 Hauberg).
    PlayMinorRoundSpaceOrder {
        card_id: String,
        first_payload: crate::model::RoundSpacePayload,
    },
    /// Play a minor improvement whose on-play effect offers a choice
    /// (`OnPlayChoiceGain`, e.g. C007 刈り鋏): `option` is the index into the
    /// card's option list. Kept as a separate detail so plain `PlayMinor`
    /// keeps applying the first option for legacy callers and validation can
    // fail closed on out-of-range choices.
    PlayMinorChoice {
        card_id: String,
        option: usize,
    },
    GrowWithMinor {
        card_id: String,
    },
    Plow {
        cell: usize,
    },
    Build {
        rooms: Vec<usize>,
        stables: Vec<usize>,
    },
    Fence {
        pastures: Vec<Vec<usize>>,
    },
    /// All affected pastures are replaced by these regions; occupancy is explicit.
    FenceDetailed {
        pastures: Vec<Vec<usize>>,
        occupancy: Vec<PastureOccupancy>,
    },
    Sow {
        plantings: Vec<Plant>,
        bake: u32,
    },
    /// Each owned baking improvement may be used once per baking action.
    SowDetailed {
        plantings: Vec<Plant>,
        baking: Vec<BakeAllocation>,
    },
    Cultivate {
        plow: Option<usize>,
        plantings: Vec<Plant>,
    },
    Buy {
        improvement: Improvement,
        instant_bake: u32,
    },
    BuyDetailed {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
    },
    /// Full decision: explicit cost payment or a specific Fireplace exchange.
    BuyWithMode {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
        mode: PurchaseMode,
    },
    Renovate {
        bonus_improvement: Option<Improvement>,
        instant_bake: u32,
        pastures: Vec<Vec<usize>>,
    },
    /// Explicit detail policy for the mandatory renovation followed by a
    /// distinct optional follow-up action on the correct card.
    RenovateDetailed {
        bonus_improvement: Option<Improvement>,
        instant_baking: Vec<BakeAllocation>,
        purchase_mode: PurchaseMode,
        pastures: Vec<Vec<usize>>,
        occupancy: Option<Vec<PastureOccupancy>>,
    },
    Animals(AnimalPlan),
    /// Execute an inner action detail with an explicit player-chosen cost substitution plan.
    WithCostSubstitution {
        detail: Box<Detail>,
        plan: crate::model::CostSubstitutionPlan,
    },
    /// Select the extra resource for Day Laborer (A114); no detail
    /// keeps the printed default. The card rule still decides the amount.
    DayLaborerGain(Good),
    /// Only the decision is supplied; the engine computes the material and reed amounts.
    WithConstructionPayment {
        detail: Box<Detail>,
        payment: ConstructionPayment,
    },
    /// Explicit, ordered minor-improvement field selection. Empty declines only the effect.
    PlayMinorWithPlow {
        card_id: String,
        cells: Vec<usize>,
    },
    /// E017 replaces the single field with these two ordered placements.
    PlowTwo {
        cells: [usize; 2],
    },
    /// E017 replaces Cultivation's single field before sowing as usual.
    CultivateTwo {
        cells: [usize; 2],
        plantings: Vec<Plant>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstructionPayment {
    /// Nonempty subset of the actual room sites. All other rooms pay normally.
    Rooms {
        wood_sites: Vec<usize>,
    },
    Renovation,
}
impl Detail {
    /// Preserve the explicit placement order for both work and reservations.
    pub(crate) fn chosen_field_order(&self) -> Option<&[usize]> {
        let detail = match self {
            Self::WithCostSubstitution { detail, .. } => detail.as_ref(),
            detail => detail,
        };
        match detail {
            Self::PlayMinorWithPlow { cells, .. } => Some(cells),
            Self::PlowTwo { cells } | Self::CultivateTwo { cells, .. } => Some(cells),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub space: Space,
    pub detail: Detail,
}

impl Action {
    /// Empty payment wrappers do not change animal placement. Remove exactly
    /// one on new accumulation-market submissions so the A017 trigger and
    /// the recorded work detail see the same plan as the core action.
    fn canonical_market_detail(self) -> Self {
        match self {
            Self {
                space: space @ (Space::SheepMarket | Space::PigMarket | Space::CattleMarket),
                detail: Detail::WithCostSubstitution { detail, plan },
            } if plan.is_empty() && matches!(*detail, Detail::Animals(_)) => Self {
                space,
                detail: *detail,
            },
            other => other,
        }
    }

    pub(crate) fn day_laborer_gain(&self) -> Option<Good> {
        let detail = match &self.detail {
            Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
            detail => detail,
        };
        match (self.space, detail) {
            (Space::DayLaborer, Detail::DayLaborerGain(good)) => Some(*good),
            _ => None,
        }
    }
}

/// Staged detail query for the active player: elementary parameters that are
/// individually legal right now. It is a *hint*, not a legality definition;
/// the engine still validates the complete action. Card lists come only from
/// the active player's own hand and the public improvement market.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailHints {
    pub plow_cells: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skimmer_plow_pairs: Vec<[usize; 2]>,
    pub room_cells: Vec<usize>,
    pub stable_cells: Vec<usize>,
    pub sow_fields: Vec<usize>,
    pub occupations: Vec<String>,
    pub minors: Vec<String>,
    pub improvements: Vec<Improvement>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimalLocation {
    Pet,
    Stable(usize),
    Pasture(u8),
    /// An animal kept on a played card's holding space.
    Card(String),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeAction {
    ConvertCrop {
        good: Good,
        quantity: u32,
    },
    CookAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    DiscardGood {
        good: Good,
        quantity: u32,
    },
    DiscardAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    /// E086 檻作り (Pen Builder): place wood from the player's supply on the
    /// card, which turns it into capacity for twice as many animals.
    PlaceWoodOnCard {
        card_id: String,
        quantity: u32,
    },
    RearrangeAnimals {
        pasture: Vec<(u8, Option<Animal>, u32)>,
        stables: Vec<(usize, Animal)>,
        pet: Option<Animal>,
        /// Extra animals held in each unfenced stable beyond the first
        /// (`Cell::stable_extra`, raised by E012 家畜の寝床). Empty for saves
        /// written before multi-animal stables.
        #[serde(default)]
        stable_extras: Vec<(usize, u32)>,
        /// Final animal list of every card holding space. Must name each
        /// holding exactly once, like `pasture`.
        #[serde(default)]
        cards: Vec<CardAnimalState>,
    },
    /// V10 card-defined anytime free action (`docs/vocab-design/anytime-free-actions.md`).
    CardAnytime {
        card_id: String,
        #[serde(default)]
        effect_index: u8,
        #[serde(default)]
        payload: AnytimePayload,
    },
}

/// Hard per-turn cap on free actions to prevent infinite replay/search loops
/// (`docs/vocab-design/anytime-free-actions.md` §6.4).
pub const MAX_FREE_ACTIONS_PER_TURN: u16 = 64;

/// Active timing window gating V10 anytime free actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionWindow {
    OwnTurnBeforeWork,
    OwnTurnAfterWork,
    HarvestFeeding { player: usize },
    HarvestBeforeBreeding { player: usize },
    RoundStartAfterSetup,
    Closed,
}

impl ActionWindow {
    pub fn matches_spec(self, kind: crate::cards::AnytimeWindowKind) -> bool {
        matches!(
            (self, kind),
            (
                Self::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork
            ) | (
                Self::OwnTurnAfterWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork
            ) | (
                Self::HarvestFeeding { .. },
                crate::cards::AnytimeWindowKind::HarvestFeeding
            ) | (
                Self::HarvestBeforeBreeding { .. },
                crate::cards::AnytimeWindowKind::HarvestBeforeBreeding
            ) | (
                Self::RoundStartAfterSetup,
                crate::cards::AnytimeWindowKind::RoundStartAfterSetup
            )
        )
    }
}

/// Payload carried by [`FreeAction::CardAnytime`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimePayload {
    #[default]
    Simple,
    Quantity(u32),
    RateMix(Vec<(u8, u32)>),
    FarmCells(Vec<usize>),
    ActionDetail(Box<Detail>),
    FarmAnimalExchange(crate::action_timing_ops::FarmAnimalExchangeChoice),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordedAction {
    Work {
        player: usize,
        action: Action,
        #[serde(default)]
        harvest_plans: Option<Vec<FeedingPlan>>,
        #[serde(default)]
        breeding_plans: Option<Vec<BreedingPlan>>,
    },
    Free {
        player: usize,
        action: FreeAction,
    },
    /// A pending decision was resolved (Issue #268 replay integrity).
    PendingResolution {
        player: usize,
        decision_id: u64,
        resolution: crate::pending::PendingResolution,
        /// Whether this resolution came from `resolve_pending_and_resume` (true)
        /// or `resolve_pending` (false). This distinguishes the two APIs for
        /// replay integrity (P1-1 fix).
        #[serde(default)]
        from_resume: bool,
    },
}

pub(crate) fn is_bake_bread_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Sow { bake, .. }
        | Detail::Buy {
            instant_bake: bake, ..
        }
        | Detail::Renovate {
            instant_bake: bake, ..
        } => *bake > 0,
        Detail::SowDetailed { baking, .. }
        | Detail::BuyDetailed {
            instant_baking: baking,
            ..
        }
        | Detail::BuyWithMode {
            instant_baking: baking,
            ..
        }
        | Detail::RenovateDetailed {
            instant_baking: baking,
            ..
        } => !baking.is_empty(),
        Detail::WithCostSubstitution { detail, .. }
        | Detail::WithConstructionPayment { detail, .. } => is_bake_bread_detail(detail),
        _ => false,
    }
}

fn group_occupied(used: &BTreeSet<Space>, players: usize) -> bool {
    used.iter().any(|s| s.additional_for(players))
}

fn can_sow(p: &Player) -> bool {
    p.farm.iter().enumerate().any(|(i, cell)| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) && (p.supply.vegetable > 0
            || (p.supply.grain > 0 && !p.vegetable_only_fields.contains(&i)))
    })
}
fn can_exchange_fireplace_for(p: &Player, i: Improvement) -> bool {
    i.is_cooking()
        && matches!(i, Improvement::Hearth4 | Improvement::Hearth5)
        && p.improvements
            .iter()
            .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3))
}

pub(crate) fn can_bake_bread(p: &Player) -> bool {
    can_bake(p)
}

pub(crate) fn can_buy_major_item(p: &Player, item: Improvement, market: &[Improvement]) -> bool {
    market.contains(&item)
        && (affordable(p, item)
            || item.is_cooking()
                && matches!(item, Improvement::Hearth4 | Improvement::Hearth5)
                && p.improvements
                    .iter()
                    .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3)))
}

/// C158 reads the board as it stands before this placement, including wood
/// tokens placed on a different kind of accumulation space by an effect.
pub(crate) fn campaigner_income(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
) -> u32 {
    if !p.played_cards.iter().any(|id| id == "C158") {
        return 0;
    }
    let Some((minimum, food)) = defs.iter().find(|card| card.id == "C158").and_then(|card| {
        card.effects.iter().find_map(|effect| match effect {
            crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { minimum, food } => {
                Some((*minimum, *food))
            }
            _ => None,
        })
    }) else {
        return 0;
    };
    let seats = public.players.len();
    let native = public
        .accumulations
        .iter()
        .filter(|(space, _)| {
            space
                .accumulation_for(seats)
                .is_some_and(|(good, _)| good == Good::Wood)
        })
        .map(|(_, amount)| u64::from(*amount));
    let extra = public
        .space_extra_goods
        .iter()
        .filter(|(space, _)| space.is_accumulation_space(seats, true))
        .map(|(_, tokens)| u64::from(tokens.get(&Good::Wood).copied().unwrap_or_default()));
    if native.chain(extra).sum::<u64>() >= u64::from(minimum) {
        food
    } else {
        0
    }
}

pub(crate) fn stock_protector_income(
    definitions: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
) -> u32 {
    if !p.played_cards.iter().any(|id| id == "B158") {
        return 0;
    }
    let Some(effect) = definitions.iter().find(|c| c.id == "B158").and_then(|card| {
        card.effects.iter().find(|e| {
            matches!(
                e,
                crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
            )
        })
    }) else {
        return 0;
    };
    let crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces {
        required_spaces,
        gains,
    } = effect
    else {
        return 0;
    };
    let seats = public.players.len();
    let used_spaces: BTreeSet<Space> = public
        .action_spaces_used
        .iter()
        .filter(|(_, pids)| pids.contains(&p.id))
        .map(|(s, _)| *s)
        .collect();
    let has_forest = used_spaces.contains(&Space::Forest(seats));
    let has_grove = used_spaces.contains(&Space::Grove(seats));
    let required_forest = required_spaces.contains(&Space::Forest(seats));
    let required_grove = required_spaces.contains(&Space::Grove(seats));
    if required_forest && !has_forest {
        return 0;
    }
    if required_grove && !has_grove {
        return 0;
    }
    gains.iter().find_map(|(g, n)| (g == &Good::Wood).then_some(*n)).unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub public: PublicState,
    pub hidden: HiddenState,
    pub card_set: crate::cards::CardSet,
    pub round: u8,
    pub starting_player: usize,
    pub current_player: usize,
    pub actions_taken: BTreeMap<usize, u32>,
    pub delayed_well: BTreeMap<u8, Vec<usize>>,
    pub deck: Vec<Improvement>,
    pub round_start_dealt: bool,
    pub accumulated_forest_wood: u32,
    pub rng: fastrand::Rng,
    pub action_log: Vec<RecordedAction>,
    pub passed_players: BTreeSet<usize>,
    pub ongoing_action: Option<Action>,
    pub stage: GameStage,
    pub pending: Option<PendingDecision>,
    pub round_space_choices: BTreeMap<String, Vec<u8>>,
    pub round_space_order_choices: BTreeMap<String, crate::model::RoundSpacePayload>,
    pub round_space_food_choices: BTreeMap<String, u8>,
    pub space_extra_goods: BTreeMap<Space, BTreeMap<Good, u32>>,
    pub last_breeding_resolution: BTreeMap<usize, Vec<crate::breeding::BreedingResolution>>,
    pub last_harvest_detail: BTreeMap<usize, SimpleHarvestDetails>,
    pub last_feeding_plans: BTreeMap<usize, Vec<FeedingPlan>>,
    pub last_bred_animals: BTreeMap<usize, BTreeMap<Animal, u32>>,
    pub breeding_resumption: BTreeMap<usize, crate::breeding::BreedingResumption>,
    pub last_bake_payments: BTreeMap<usize, Vec<BakeAllocation>>,
    pub claimable_food: BTreeMap<usize, u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStage {
    RoundStart,
    WorkPhase,
    WorkPhaseEnd,
    Harvest,
    RoundEnd,
    GameEnd,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicState {
    pub players: Vec<Player>,
    pub improvements: Vec<Improvement>,
    pub improvement_market: Vec<Improvement>,
    pub round: u8,
    pub accumulations: BTreeMap<Space, u32>,
    pub action_spaces_used: BTreeMap<Space, BTreeSet<usize>>,
    pub well_food_schedule: BTreeMap<u8, Vec<usize>>,
    pub major_improvement_deck: Vec<Improvement>,
    pub minor_improvement_deck: Vec<String>,
    pub occupation_deck: Vec<String>,
    pub round_spaces_revealed: BTreeMap<u8, Vec<RoundSpacePayload>>,
    pub next_round_space_index: BTreeMap<u8, usize>,
    pub extension_deck: Vec<Improvement>,
    pub next_extension_index: usize,
    pub begging_deck: Vec<u32>,
    pub next_begging_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenState {
    pub hands: Vec<Vec<String>>,
    pub dealt_occupations: Vec<String>,
    pub dealt_minors: Vec<String>,
    pub round_spaces_future: BTreeMap<u8, Vec<RoundSpacePayload>>,
}

impl Game {
    pub fn new(
        player_count: usize,
        card_set: crate::cards::CardSet,
        rng_seed: Option<u64>,
    ) -> Result<Self> {
        if !(2..=4).contains(&player_count) {
            return Err("player count must be 2-4".into());
        }
        let mut rng = fastrand::Rng::new();
        if let Some(seed) = rng_seed {
            rng = fastrand::Rng::with_seed(seed);
        }
        let mut deck = vec![
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::BasketMaker,
            Improvement::CookingHearth,
            Improvement::Well,
            Improvement::Hearth4,
            Improvement::Hearth5,
        ];
        deck.shuffle(&mut rng);
        let mut major_improvement_deck = vec![
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::BasketMaker,
            Improvement::CookingHearth,
            Improvement::Well,
            Improvement::Hearth4,
            Improvement::Hearth5,
        ];
        major_improvement_deck.shuffle(&mut rng);
        let mut extension_deck = vec![
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::BasketMaker,
            Improvement::CookingHearth,
            Improvement::Well,
            Improvement::Hearth4,
            Improvement::Hearth5,
        ];
        extension_deck.shuffle(&mut rng);
        let mut begging_deck: Vec<u32> = (1..=4).cycle().take(20).collect();
        begging_deck.shuffle(&mut rng);
        let mut game = Self {
            public: PublicState {
                players: (0..player_count)
                    .map(|i| Player::new(i))
                    .collect(),
                improvements: vec![],
                improvement_market: major_improvement_deck.clone(),
                round: 1,
                accumulations: BTreeMap::new(),
                action_spaces_used: BTreeMap::new(),
                well_food_schedule: BTreeMap::new(),
                major_improvement_deck,
                minor_improvement_deck: vec![],
                occupation_deck: vec![],
                round_spaces_revealed: BTreeMap::new(),
                next_round_space_index: BTreeMap::new(),
                extension_deck,
                next_extension_index: 0,
                begging_deck,
                next_begging_index: 0,
            },
            hidden: HiddenState {
                hands: vec![vec![]; player_count],
                dealt_occupations: vec![],
                dealt_minors: vec![],
                round_spaces_future: BTreeMap::new(),
            },
            card_set,
            round: 1,
            starting_player: 0,
            current_player: 0,
            actions_taken: BTreeMap::new(),
            delayed_well: BTreeMap::new(),
            deck,
            round_start_dealt: false,
            accumulated_forest_wood: 0,
            rng,
            action_log: vec![],
            passed_players: BTreeSet::new(),
            ongoing_action: None,
            stage: GameStage::RoundStart,
            pending: None,
            round_space_choices: BTreeMap::new(),
            round_space_order_choices: BTreeMap::new(),
            round_space_food_choices: BTreeMap::new(),
            space_extra_goods: BTreeMap::new(),
            last_breeding_resolution: BTreeMap::new(),
            last_harvest_detail: BTreeMap::new(),
            last_feeding_plans: BTreeMap::new(),
            last_bred_animals: BTreeMap::new(),
            breeding_resumption: BTreeMap::new(),
            last_bake_payments: BTreeMap::new(),
            claimable_food: BTreeMap::new(),
        };
        game.setup_initial_cards()?;
        Ok(game)
    }

    fn setup_initial_cards(&mut self) -> Result<()> {
        use crate::cards::CardEffect;
        for pid in 0..self.public.players.len() {
            let hand_size = match self.public.players.len() {
                2 => 7,
                3 => 7,
                4 => 7,
                _ => 7,
            };
            for _ in 0..hand_size {
                if let Some(card_id) = self.draw_occupation() {
                    self.hidden.hands[pid].push(card_id);
                }
            }
        }
        self.reveal_round_spaces(1)?;
        Ok(())
    }

    fn draw_occupation(&mut self) -> Option<String> {
        self.public.occupation_deck.pop()
    }

    fn draw_minor(&mut self) -> Option<String> {
        self.public.minor_improvement_deck.pop()
    }

    pub fn current_player(&self) -> usize {
        self.current_player
    }

    pub fn player(&self, id: usize) -> Option<&Player> {
        self.public.players.get(id)
    }

    pub fn player_mut(&mut self, id: usize) -> Option<&mut Player> {
        self.public.players.get_mut(id)
    }

    pub fn take_work_action(
        &mut self,
        player_id: usize,
        action: Action,
    ) -> Result<()> {
        if player_id != self.current_player {
            return Err("not current player's turn".into());
        }
        if self.stage != GameStage::WorkPhase {
            return Err("not in work phase".into());
        }
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        if self.actions_taken.get(&player_id).copied().unwrap_or(0) >= 1 {
            return Err("player already took work action this round".into());
        }
        self.ongoing_action = Some(action.clone());
        let space = action.space;
        if space.is_work_action_space(self.public.players.len()) {
            self.public
                .action_spaces_used
                .entry(space)
                .or_default()
                .insert(player_id);
        }
        self.execute_action_detail(player_id, &action.detail)?;
        self.actions_taken.insert(player_id, 1);
        self.action_log.push(RecordedAction::Work {
            player: player_id,
            action,
            harvest_plans: None,
            breeding_plans: None,
        });
        self.ongoing_action = None;
        self.check_pass_all()?;
        Ok(())
    }

    fn check_pass_all(&mut self) -> Result<()> {
        let all_passed = self
            .public
            .players
            .iter()
            .all(|p| self.actions_taken.get(&p.id).copied().unwrap_or(0) > 0);
        if all_passed {
            self.advance_to_work_phase_end()?;
        }
        Ok(())
    }

    fn advance_to_work_phase_end(&mut self) -> Result<()> {
        self.stage = GameStage::WorkPhaseEnd;
        self.resolve_work_phase_end_triggers()?;
        self.stage = GameStage::Harvest;
        self.resolve_harvest()?;
        self.stage = GameStage::RoundEnd;
        self.resolve_round_end()?;
        self.round += 1;
        if self.round > 14 {
            self.stage = GameStage::GameEnd;
        } else {
            self.stage = GameStage::RoundStart;
            self.start_new_round()?;
        }
        Ok(())
    }

    fn resolve_work_phase_end_triggers(&mut self) -> Result<()> {
        use crate::card_events::resolve_work_phase_end_effects;
        let card_set = self.card_set.clone();
        for pid in 0..self.public.players.len() {
            let player = &mut self.public.players[pid];
            let definitions = &card_set.definitions;
            resolve_work_phase_end_effects(
                player,
                &self.public,
                definitions,
                &mut self.rng,
            )?;
        }
        Ok(())
    }

    fn resolve_harvest(&mut self) -> Result<()> {
        use crate::harvest::resolve_harvest_for_player;
        let card_set = self.card_set.clone();
        for pid in 0..self.public.players.len() {
            let player = &mut self.public.players[pid];
            let definitions = &card_set.definitions;
            let detail = resolve_harvest_for_player(
                player,
                &self.public,
                definitions,
                &mut self.rng,
                self.round,
            )?;
            self.last_harvest_detail.insert(pid, detail);
        }
        Ok(())
    }

    fn resolve_round_end(&mut self) -> Result<()> {
        use crate::breeding::resolve_breeding_for_player;
        let card_set = self.card_set.clone();
        for pid in 0..self.public.players.len() {
            let player = &mut self.public.players[pid];
            let definitions = &card_set.definitions;
            let bred = resolve_breeding_for_player(player, definitions, self.round)?;
            self.last_bred_animals.insert(pid, bred);
        }
        Ok(())
    }

    fn start_new_round(&mut self) -> Result<()> {
        self.actions_taken.clear();
        self.current_player = (self.starting_player + self.round as usize - 1)
            % self.public.players.len();
        self.starting_player = self.current_player;
        self.reveal_round_spaces(self.round)?;
        for pid in 0..self.public.players.len() {
            self.public.players[pid].newborns = 0;
        }
        Ok(())
    }

    fn reveal_round_spaces(&mut self, round: u8) -> Result<()> {
        use crate::cards::RoundSpacePayload;
        let spaces = self
            .public
            .round_spaces_revealed
            .entry(round)
            .or_default();
        while spaces.len() < self.public.players.len() {
            if let Some(payload) = self.draw_round_space(round) {
                spaces.push(payload);
            } else {
                break;
            }
        }
        Ok(())
    }

    fn draw_round_space(&mut self, round: u8) -> Option<RoundSpacePayload> {
        let future = self
            .hidden
            .round_spaces_future
            .entry(round)
            .or_default();
        future.pop()
    }

    pub fn take_free_action(&mut self, player_id: usize, action: FreeAction) -> Result<()> {
        if self.stage != GameStage::WorkPhase && self.stage != GameStage::Harvest {
            return Err("free actions only allowed in work phase or harvest".into());
        }
        self.execute_free_action(player_id, action)?;
        self.action_log.push(RecordedAction::Free {
            player: player_id,
            action,
        });
        Ok(())
    }

    fn execute_action_detail(&mut self, player_id: usize, detail: &Detail) -> Result<()> {
        use crate::cards::CardEffect;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        match detail {
            Detail::None => {}
            Detail::MarketChoice(good) => {
                player.supply.gain(*good, 1);
            }
            Detail::PlayOccupation { card_id } => {
                self.play_occupation(player_id, card_id, None)?;
            }
            Detail::PlayOccupationChoice { card_id, option } => {
                self.play_occupation(player_id, card_id, Some(*option))?;
            }
            Detail::PlayOccupationWithRoundSpaces { card_id, rounds } => {
                self.play_occupation_with_round_spaces(player_id, card_id, rounds)?;
            }
            Detail::PlayMinor { card_id } => {
                self.play_minor(player_id, card_id, None)?;
            }
            Detail::PlayMinorWithRoundSpaces { card_id, rounds } => {
                self.play_minor_with_round_spaces(player_id, card_id, rounds)?;
            }
            Detail::PlayMinorRoundSpaceOrder { card_id, first_payload } => {
                self.play_minor_round_space_order(player_id, card_id, first_payload)?;
            }
            Detail::PlayMinorChoice { card_id, option } => {
                self.play_minor_choice(player_id, card_id, *option)?;
            }
            Detail::GrowWithMinor { card_id } => {
                self.play_minor_grow(player_id, card_id)?;
            }
            Detail::Plow { cell } => {
                plow_at(player, *cell, true)?;
            }
            Detail::Build { rooms, stables } => {
                for room in rooms {
                    build_room_with_payment(player, *room)?;
                }
                for stable in stables {
                    build_stable_with_wood(player, *stable)?;
                }
            }
            Detail::Fence { pastures } => {
                build_pastures_with_plan(player, pastures)?;
            }
            Detail::FenceDetailed { pastures, occupancy } => {
                build_specified_pasture(player, pastures, occupancy)?;
            }
            Detail::Sow { plantings, bake } => {
                sow(player, plantings)?;
                if *bake > 0 {
                    bake_bread(player, *bake)?;
                }
            }
            Detail::SowDetailed { plantings, baking } => {
                sow(player, plantings)?;
                for alloc in baking {
                    bake_allocated(player, &[alloc.clone()])?;
                }
            }
            Detail::Cultivate { plow, plantings } => {
                if let Some(cell) = plow {
                    plow_at(player, *cell, true)?;
                }
                sow(player, plantings)?;
            }
            Detail::Buy {
                improvement,
                instant_bake,
            } => {
                buy_improvement(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    self.round,
                    *improvement,
                    PurchaseArgs {
                        instant_bake: *instant_bake,
                        allocation: None,
                        mode: PurchaseMode::Auto,
                        substitution_plan: None,
                        card_defs: &self.card_set.definitions,
                        via_minor: false,
                    },
                )?;
            }
            Detail::BuyDetailed {
                improvement,
                instant_baking,
            } => {
                buy_improvement(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    self.round,
                    *improvement,
                    PurchaseArgs {
                        instant_bake: 0,
                        allocation: Some(instant_baking),
                        mode: PurchaseMode::Auto,
                        substitution_plan: None,
                        card_defs: &self.card_set.definitions,
                        via_minor: false,
                    },
                )?;
            }
            Detail::BuyWithMode {
                improvement,
                instant_baking,
                mode,
            } => {
                buy_improvement(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    self.round,
                    *improvement,
                    PurchaseArgs {
                        instant_bake: 0,
                        allocation: Some(instant_baking),
                        mode: *mode,
                        substitution_plan: None,
                        card_defs: &self.card_set.definitions,
                        via_minor: false,
                    },
                )?;
            }
            Detail::Renovate {
                bonus_improvement,
                instant_bake,
                pastures,
            } => {
                let renovation = renovate_with_cost(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    self.round,
                    bonus_improvement.clone(),
                    *instant_bake,
                    pastures.clone(),
                )?;
                if *instant_bake > 0 {
                    bake_bread(player, *instant_bake)?;
                }
            }
            Detail::RenovateDetailed {
                bonus_improvement,
                instant_baking,
                purchase_mode,
                pastures,
                occupancy,
            } => {
                let renovation = renovate_with_cost(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    self.round,
                    bonus_improvement.clone(),
                    0,
                    pastures.clone(),
                )?;
                if !instant_baking.is_empty() {
                    for alloc in instant_baking {
                        bake_allocated(player, &[alloc.clone()])?;
                    }
                }
            }
            Detail::Animals(plan) => {
                place_animals(player, plan, 0, &self.card_set.definitions)?;
            }
            Detail::WithCostSubstitution { detail, plan } => {
                let detail = *detail.clone();
                let mut player_copy = player.clone();
                crate::model::apply_cost_substitution(&mut player_copy, plan)?;
                self.execute_action_detail(player_id, &detail)?;
                *player = player_copy;
            }
            Detail::DayLaborerGain(good) => {
                player.supply.gain(*good, 1);
            }
            Detail::WithConstructionPayment { detail, payment } => {
                match payment {
                    ConstructionPayment::Rooms { wood_sites } => {
                        let detail = *detail.clone();
                        self.execute_action_detail(player_id, &detail)?;
                    }
                    ConstructionPayment::Renovation => {
                        let detail = *detail.clone();
                        self.execute_action_detail(player_id, &detail)?;
                    }
                }
            }
            Detail::PlayMinorWithPlow { card_id, cells } => {
                self.play_minor_with_plow(player_id, card_id, cells)?;
            }
            Detail::PlowTwo { cells } => {
                plow_at(player, cells[0], true)?;
                plow_at(player, cells[1], true)?;
            }
            Detail::CultivateTwo { cells, plantings } => {
                plow_at(player, cells[0], true)?;
                plow_at(player, cells[1], true)?;
                sow(player, plantings)?;
            }
        }
        Ok(())
    }

    fn execute_free_action(&mut self, player_id: usize, action: FreeAction) -> Result<()> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        match action {
            FreeAction::ConvertCrop { good, quantity } => {
                player.supply.pay(good, quantity)?;
                let converted = match good {
                    Good::Grain => Good::Food,
                    Good::Vegetable => Good::Food,
                    _ => good,
                };
                player.supply.gain(converted, quantity);
            }
            FreeAction::CookAnimal {
                animal,
                source,
                quantity,
            } => {
                crate::engine::cook_animal(player, animal, source, quantity)?;
            }
            FreeAction::DiscardGood { good, quantity } => {
                player.supply.pay(good, quantity)?;
            }
            FreeAction::DiscardAnimal {
                animal,
                source,
                quantity,
            } => {
                crate::engine::discard_animal(player, animal, source, quantity)?;
            }
            FreeAction::PlaceWoodOnCard { card_id, quantity } => {
                player.supply.pay(Good::Wood, quantity)?;
                crate::card_events::place_wood_on_card(player, &card_id, quantity)?;
            }
            FreeAction::RearrangeAnimals {
                pasture,
                stables,
                pet,
                stable_extras,
                cards,
            } => {
                rearrange_animals(
                    player,
                    pasture,
                    stables,
                    pet,
                    stable_extras,
                    cards,
                )?;
            }
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                payload,
            } => {
                crate::card_events::execute_card_anytime(
                    player,
                    &card_id,
                    effect_index,
                    payload,
                    &self.card_set.definitions,
                    &mut self.public,
                    &mut self.rng,
                )?;
            }
        }
        Ok(())
    }

    fn play_occupation(
        &mut self,
        player_id: usize,
        card_id: &str,
        option: Option<usize>,
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            option,
        )?;
        Ok(())
    }

    fn play_occupation_with_round_spaces(
        &mut self,
        player_id: usize,
        card_id: &str,
        rounds: &[u8],
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(0),
        )?;
        Ok(())
    }

    fn play_minor(
        &mut self,
        player_id: usize,
        card_id: &str,
        option: Option<usize>,
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            option,
        )?;
        Ok(())
    }

    fn play_minor_with_round_spaces(
        &mut self,
        player_id: usize,
        card_id: &str,
        rounds: &[u8],
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(0),
        )?;
        Ok(())
    }

    fn play_minor_round_space_order(
        &mut self,
        player_id: usize,
        card_id: &str,
        first_payload: &crate::model::RoundSpacePayload,
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(0),
        )?;
        Ok(())
    }

    fn play_minor_choice(
        &mut self,
        player_id: usize,
        card_id: &str,
        option: usize,
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(option),
        )?;
        Ok(())
    }

    fn play_minor_grow(&mut self, player_id: usize, card_id: &str) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(0),
        )?;
        Ok(())
    }

    fn play_minor_with_plow(
        &mut self,
        player_id: usize,
        card_id: &str,
        cells: &[usize],
    ) -> Result<()> {
        use crate::card_zones::play_from_hand;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or("invalid player")?;
        let hand = &mut self.hidden.hands[player_id];
        let pos = hand.iter().position(|c| c == card_id).ok_or("card not in hand")?;
        let card_id = hand.remove(pos);
        play_from_hand(
            player,
            &card_id,
            &self.card_set,
            &mut self.public,
            &mut self.rng,
            Some(0),
        )?;
        for cell in cells {
            plow_at(player, *cell, true)?;
        }
        Ok(())
    }

    pub fn resolve_pending_and_resume(
        &mut self,
        decision_id: u64,
        resolution: crate::pending::PendingResolution,
    ) -> Result<()> {
        use crate::pending::resolve_pending;
        let pending = self.pending.take().ok_or("no pending decision")?;
        if pending.id != decision_id {
            return Err("decision id mismatch".into());
        }
        let resolution_result = resolve_pending(
            &mut self.public,
            &mut self.hidden,
            &self.card_set,
            &mut self.rng,
            pending,
            resolution,
        )?;
        self.action_log.push(RecordedAction::PendingResolution {
            player: resolution_result.player,
            decision_id,
            resolution: resolution_result.resolution,
            from_resume: true,
        });
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: usize,
    pub family: u32,
    pub newborns: u32,
    pub supply: Supply,
    pub farm: [Cell; 15],
    pub improvements: Vec<Improvement>,
    pub played_cards: Vec<String>,
    pub vegetable_only_fields: BTreeSet<usize>,
    pub extra_sow_crop_per_field: u32,
    pub sow_yield_delta: i32,
}

impl Player {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            family: 2,
            newborns: 0,
            supply: Supply::default(),
            farm: std::array::from_fn(|_| Cell::default()),
            improvements: vec![],
            played_cards: vec![],
            vegetable_only_fields: BTreeSet::new(),
            extra_sow_crop_per_field: 0,
            sow_yield_delta: 0,
        }
    }

    pub fn farm_fields(&self) -> u32 {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count() as u32
    }

    pub fn animal_count(&self, animal: Animal) -> u32 {
        let mut count = 0;
        for cell in &self.farm {
            if let Tile::Pasture { animal: a, count } = cell.tile {
                if a == animal {
                    count += count;
                }
            }
            if cell.stable {
                if let Some(a) = cell.stable_animal {
                    if a == animal {
                        count += 1 + cell.stable_extra as u32;
                    }
                }
            }
        }
        if self.improvements.contains(&Improvement::CookingHearth) {
            // Cooking Hearth doesn't hold animals
        }
        count
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supply {
    pub food: u32,
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
    pub stone: u32,
    pub grain: u32,
    pub vegetable: u32,
}

impl Supply {
    pub fn pay(&mut self, good: Good, amount: u32) -> Result<()> {
        let current = match good {
            Good::Food => self.food,
            Good::Wood => self.wood,
            Good::Clay => self.clay,
            Good::Reed => self.reed,
            Good::Stone => self.stone,
            Good::Grain => self.grain,
            Good::Vegetable => self.vegetable,
        };
        if current < amount {
            return Err(format!("insufficient {good:?}: have {current}, need {amount}"));
        }
        match good {
            Good::Food => self.food -= amount,
            Good::Wood => self.wood -= amount,
            Good::Clay => self.clay -= amount,
            Good::Reed => self.reed -= amount,
            Good::Stone => self.stone -= amount,
            Good::Grain => self.grain -= amount,
            Good::Vegetable => self.vegetable -= amount,
        }
        Ok(())
    }

    pub fn gain(&mut self, good: Good, amount: u32) {
        match good {
            Good::Food => self.food += amount,
            Good::Wood => self.wood += amount,
            Good::Clay => self.clay += amount,
            Good::Reed => self.reed += amount,
            Good::Stone => self.stone += amount,
            Good::Grain => self.grain += amount,
            Good::Vegetable => self.vegetable += amount,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub tile: Tile,
    pub stable: bool,
    pub stable_animal: Option<Animal>,
    pub stable_extra: u32,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            tile: Tile::Empty,
            stable: false,
            stable_animal: None,
            stable_extra: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Empty,
    Field {
        crop: Option<Crop>,
        remaining: u32,
    },
    Pasture {
        animal: Animal,
        count: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Crop {
    Grain,
    Vegetable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Animal {
    Sheep,
    Boar,
    Cattle,
    Horse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Good {
    Food,
    Wood,
    Clay,
    Reed,
    Stone,
    Grain,
    Vegetable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Improvement {
    Fireplace2,
    Fireplace3,
    ClayOven,
    StoneOven,
    Joinery,
    Pottery,
    BasketMaker,
    CookingHearth,
    Well,
    Hearth4,
    Hearth5,
}

impl Improvement {
    pub fn is_cooking(&self) -> bool {
        matches!(
            self,
            Improvement::Fireplace2
                | Improvement::Fireplace3
                | Improvement::ClayOven
                | Improvement::StoneOven
                | Improvement::CookingHearth
                | Improvement::Hearth4
                | Improvement::Hearth5
        )
    }

    pub fn id(&self) -> &'static str {
        match self {
            Improvement::Fireplace2 => "Fireplace2",
            Improvement::Fireplace3 => "Fireplace3",
            Improvement::ClayOven => "ClayOven",
            Improvement::StoneOven => "StoneOven",
            Improvement::Joinery => "Joinery",
            Improvement::Pottery => "Pottery",
            Improvement::BasketMaker => "BasketMaker",
            Improvement::CookingHearth => "CookingHearth",
            Improvement::Well => "Well",
            Improvement::Hearth4 => "Hearth4",
            Improvement::Hearth5 => "Hearth5",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Space {
    Forest(u8),
    ClayPit(u8),
    ReedBank(u8),
    Fishing(u8),
    DayLaborer,
    Take1Grain,
    Take2Food,
    Take1Reed1Stone1Food,
    BuildingAndOrStables,
    PlayOccupation(u8),
    PlayMinor(u8),
    MajorOrMinor(u8),
    Renovation(u8),
    FamilyGrowthThenMinor(u8),
    PlowField(u8),
    SowAndOrBake(u8),
    Fence(u8),
    PrimevalForest(u8),
    SheepMarket,
    PigMarket,
    CattleMarket,
    TravelingPlayers(u8),
    GrainSeeds(u8),
    VegetableSeeds(u8),
    Grove(u8),
}

impl Space {
    pub fn is_work_action_space(&self, players: usize) -> bool {
        matches!(
            self,
            Space::Forest(_)
                | Space::ClayPit(_)
                | Space::ReedBank(_)
                | Space::Fishing(_)
                | Space::DayLaborer
                | Space::Take1Grain
                | Space::Take2Food
                | Space::Take1Reed1Stone1Food
                | Space::BuildingAndOrStables
                | Space::PlayOccupation(_)
                | Space::PlayMinor(_)
                | Space::MajorOrMinor(_)
                | Space::Renovation(_)
                | Space::FamilyGrowthThenMinor(_)
                | Space::PlowField(_)
                | Space::SowAndOrBake(_)
                | Space::Fence(_)
                | Space::PrimevalForest(_)
                | Space::SheepMarket
                | Space::PigMarket
                | Space::CattleMarket
                | Space::TravelingPlayers(_)
                | Space::GrainSeeds(_)
                | Space::VegetableSeeds(_)
                | Space::Grove(_)
        )
    }

    pub fn accumulation_for(&self, players: usize) -> Option<(Good, u32)> {
        match self {
            Space::Forest(_) => Some((Good::Wood, players as u32)),
            Space::ClayPit(_) => Some((Good::Clay, players as u32)),
            Space::ReedBank(_) => Some((Good::Reed, players as u32)),
            Space::Fishing(_) => Some((Good::Food, players as u32)),
            Space::Take1Grain => Some((Good::Grain, 1)),
            Space::Take2Food => Some((Good::Food, 2)),
            Space::Take1Reed1Stone1Food => Some((Good::Food, 1)),
            _ => None,
        }
    }

    pub fn is_accumulation_space(&self, players: usize, _include_special: bool) -> bool {
        self.accumulation_for(players).is_some()
    }
}

pub mod construction;
pub mod fencing;
pub mod baking;
pub mod animals;

use construction::*;
use fencing::*;
use baking::*;
use animals::*;

fn neighbors(i: usize) -> Vec<usize> {
    let row = i / 5;
    let col = i % 5;
    let mut result = Vec::new();
    if row > 0 {
        result.push(i - 5);
    }
    if row < 2 {
        result.push(i + 5);
    }
    if col > 0 {
        result.push(i - 1);
    }
    if col < 4 {
        result.push(i + 1);
    }
    result
}

const FARM_CELLS: usize = 15;

pub fn affordable(p: &Player, item: Improvement) -> bool {
    let cost = major_cost(p, item);
    p.supply.food >= cost.get(&Good::Food).copied().unwrap_or(0)
        && p.supply.wood >= cost.get(&Good::Wood).copied().unwrap_or(0)
        && p.supply.clay >= cost.get(&Good::Clay).copied().unwrap_or(0)
        && p.supply.reed >= cost.get(&Good::Reed).copied().unwrap_or(0)
        && p.supply.stone >= cost.get(&Good::Stone).copied().unwrap_or(0)
}

fn major_cost(p: &Player, item: Improvement) -> BTreeMap<Good, u32> {
    let mut cost = BTreeMap::new();
    match item {
        Improvement::Fireplace2 => {
            cost.insert(Good::Clay, 2);
        }
        Improvement::Fireplace3 => {
            cost.insert(Good::Clay, 3);
        }
        Improvement::ClayOven => {
            cost.insert(Good::Clay, 3);
            cost.insert(Good::Stone, 1);
        }
        Improvement::StoneOven => {
            cost.insert(Good::Stone, 3);
        }
        Improvement::Joinery => {
            cost.insert(Good::Wood, 2);
            cost.insert(Good::Stone, 2);
        }
        Improvement::Pottery => {
            cost.insert(Good::Clay, 2);
            cost.insert(Good::Stone, 2);
        }
        Improvement::BasketMaker => {
            cost.insert(Good::Reed, 2);
            cost.insert(Good::Stone, 2);
        }
        Improvement::CookingHearth => {
            cost.insert(Good::Clay, 4);
            cost.insert(Good::Stone, 1);
        }
        Improvement::Well => {
            cost.insert(Good::Wood, 1);
            cost.insert(Good::Stone, 3);
        }
        Improvement::Hearth4 => {
            cost.insert(Good::Clay, 5);
            cost.insert(Good::Stone, 2);
        }
        Improvement::Hearth5 => {
            cost.insert(Good::Clay, 3);
            cost.insert(Good::Stone, 3);
        }
    }
    cost
}

pub(crate) fn can_bake(p: &Player) -> bool {
    p.improvements.iter().any(|i| i.is_cooking())
        && (p.supply.grain > 0 || p.supply.vegetable > 0)
}

pub fn bake_bread(p: &mut Player, amount: u32) -> Result<()> {
    for _ in 0..amount {
        if p.supply.grain > 0 {
            p.supply.grain -= 1;
            p.supply.food += 2;
        } else if p.supply.vegetable > 0 {
            p.supply.vegetable -= 1;
            p.supply.food += 2;
        } else {
            return Err("no grain or vegetable to bake".into());
        }
    }
    Ok(())
}

pub fn bake_allocated(p: &mut Player, allocations: &[BakeAllocation]) -> Result<()> {
    for alloc in allocations {
        match alloc.improvement {
            Improvement::ClayOven | Improvement::StoneOven => {
                if p.supply.grain < alloc.grain {
                    return Err("insufficient grain for allocated bake".into());
                }
                p.supply.grain -= alloc.grain;
                p.supply.food += alloc.grain * 2;
            }
            _ => return Err("only ovens can be used for allocated baking".into()),
        }
    }
    Ok(())
}

pub(crate) fn payable_major_cost_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    item: Improvement,
    via_minor: bool,
) -> Result<Option<BTreeMap<Good, u32>>> {
    let credit = crate::cards::payer_before_improvement_cost(defs, p)?;
    let cost = crate::cards::major_cost_with_cards(defs, &credit, item, via_minor)?;
    Ok(Some(cost))
}

pub(crate) fn payable_major_cost_with_plan_on_space(
    defs: &[crate::cards::CardDefinition],
    credit: &crate::cards::PayerCredit,
    item: Improvement,
    via_minor: bool,
    substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    let mut cost = crate::cards::major_cost_with_cards(defs, credit, item, via_minor)?;
    if let Some(plan) = substitution_plan {
        if !plan.is_empty() {
            crate::model::apply_cost_substitution_to_cost(&mut cost, plan, active_space)?;
        }
    }
    Ok(cost)
}

fn take_clay_from_cells(p: &mut Player, cells: &[usize]) {
    for cell in cells {
        if let Tile::Field { crop: None, remaining: 0 } = p.farm[*cell].tile {
            if p.supply.clay > 0 {
                p.supply.clay -= 1;
            }
        }
    }
}

fn grant_animals_after_major_improvement(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            let crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { animal, amount } =
                *effect
            else {
                continue;
            };
            let before = player.animal_count(animal);
            let plan = animal_plan_with_cooked_overflow(player, animal, amount);
            place_animals(player, &plan, amount, definitions)?;
            if player.animal_count(animal) > before {
                crate::card_events::award_animal_acquisition_bonuses_with_definitions(
                    definitions,
                    player,
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod advanced_fencing_and_baking_tests;

impl Game {
    /// Resolve species-specific round-end extra breeding rules (A165 pattern).
    pub fn resolve_round_end_extra_breeds(
        &mut self,
        player_id: usize,
        is_harvest_round: bool,
    ) -> Result<Vec<crate::card_special_ops::ExtraBreedOutcome>> {
        let round = self.public.round;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::resolve_round_end_extra_breeds(
            player,
            round,
            is_harvest_round,
            &BTreeMap::new(),
        )
    }

    /// Resolve tiered decline-improvement grants (B103 pattern).
    pub fn apply_decline_improvement_grants(
        &mut self,
        player_id: usize,
        choice: &crate::card_special_ops::DeclineImprovementChoice,
    ) -> Result<crate::card_special_ops::DeclineImprovementOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_decline_improvement_grants(player, choice)
    }

    /// Pay an occupation food fee using accumulated space food + supply (B155 pattern).
    pub fn pay_occupation_cost_with_accumulated_space(
        &mut self,
        player_id: usize,
        fee: u32,
        preferred_from_space: Option<u32>,
    ) -> Result<crate::card_special_ops::OccupationSpacePaymentPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_occupation_cost_with_space(
            player,
            &mut self.public.accumulations,
            fee,
            preferred_from_space,
        )
    }

    /// Pay an improvement cost using fixed-ratio substitutions (D117 pattern).
    pub fn pay_improvement_cost_with_fixed_ratio(
        &mut self,
        player_id: usize,
        target: crate::card_special_ops::ImprovementCostTarget,
        base_costs: &BTreeMap<Good, u32>,
        requested_substitutions: Option<&[(String, u32)]>,
    ) -> Result<crate::card_special_ops::FixedRatioSubstitutionPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_fixed_ratio_improvement_cost(
            player,
            target,
            base_costs,
            requested_substitutions,
        )
    }

    /// Apply post-space distinct building-resource exchanges (E082 pattern).
    pub fn apply_post_space_building_exchanges(
        &mut self,
        player_id: usize,
        space: Space,
        choices: &[crate::card_special_ops::BuildingResourceExchangeChoice],
    ) -> Result<Vec<crate::card_special_ops::BuildingResourceExchangeChoice>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_post_space_building_resource_exchanges(
            player, space, choices,
        )
    }
}

#[cfg(test)]
mod stable_building_rule_tests;

#[cfg(test)]
mod m6_passive_engine_tests;

/// Boundary tests for the B013/B126 room-cost ruling (2026-11-20 static
/// review #386/#387, implementation-side card): both cards are a FIXED
/// REPLACEMENT of the room material count — B013 makes wooden rooms cost
/// exactly 2 wood + 2 reeds, B126 makes a room cost exactly 3 of the current
/// house material + 2 reeds — never a discount of the base value. The tests
/// pin the payment at two different base room costs (2 wood / 3 wood), the
/// clay-room exclusion for B013, the payer (owner's own supply), the card
/// destination (played area, passive persists) and the firing point (from
/// play onward, not before).
#[cfg(test)]
mod b013_b126_room_cost_replacement_tests;

#[cfg(test)]
mod m6_extra_passive_engine_tests;

#[cfg(test)]
mod grow_with_minor_regression_tests;
#[cfg(test)]
mod m6_bake_detection_tests;

#[cfg(test)]
mod audit_p2_1_exhaustive_tests;

#[cfg(test)]
mod plow_up_to_tests;

#[cfg(test)]
mod p1_tests {
    include!("p1_tests.rs");
}

#[cfg(test)]
mod renovation_followup_tests {
    include!("renovation_followup_tests.rs");
}

/// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
/// card 3/4): B095 (Master Bricklayer). The official text discounts the stone
/// cost of MAJOR improvements by the number of rooms built FROM the initial
/// house, so the initial 2-room wooden house never counts. Boundaries 0/1/3
/// built rooms must move the Well's stone cost 3 -> 2 -> 0 (saturated); the
/// discount must not apply without the card, must not leak into renovations,
/// and a real purchase must pay the discounted stone from the owner's own
/// supply while the improvement lands in the owner's improvements.
#[cfg(test)]
mod b095_major_stone_discount_boundary_tests;

#[cfg(test)]
mod a017_market_detail_tests;
#[cfg(test)]
mod explicit_cost_substitution_tests;

pub(crate) fn action_accommodated_all_accumulated_animals(action: &Action) -> bool {
    matches!(
        action.space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) && matches!(
        &action.detail,
        Detail::Animals(plan)
            if plan.cook == 0
                && plan.discard == 0
                && (plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                    + plan.to_stables.len() as u32
                    + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>()
                    + u32::from(plan.pet))
                    > 0
    )
}

fn selected_round_space_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    current: u8,
    rounds: &[u8],
) -> Result<crate::cards::CardSet> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        // E139 ウサギ飼い (Bunny Breeder): the food amount is the chosen
        // round's offset from the current round, so materialize the
        // placement here (payload amount = `target - current`) instead of
        // converting a `Choose*` target set. In round 14 no future round
        // exists, so an empty selection converts to an empty placement.
        if let CardEffect::OnPlayPlaceFoodOnChosenFutureRound = effect {
            let amount = match rounds {
                [] if current >= 14 => 0,
                [round] if *round > current && *round <= 14 => u32::from(*round - current),
                _ => return Err("invalid E139 future-round selection".into()),
            };
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(rounds.to_vec()),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount,
                }],
                action: None,
                from_supply: false,
            };
            selections += 1;
            continue;
        }
        if let CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } = effect {
            if matches!(
                targets,
                RoundSpaceTargets::ChooseOffsets { .. }
                    | RoundSpaceTargets::ChooseConsecutive { .. }
                    | RoundSpaceTargets::ChooseFutureOdd { .. }
            ) {
                targets.validate_selection(current, rounds)?;
                *targets = RoundSpaceTargets::Absolute(rounds.to_vec());
                selections += 1;
            }
        }
    }
    if selections != 1 {
        return Err("card must have exactly one round-space selection".into());
    }
    Ok(temporary)
}

fn selected_round_space_order_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    first_payload: crate::model::RoundSpacePayload,
) -> Result<crate::cards::CardSet> {
    use crate::cards::CardEffect;

    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds,
            first,
            second,
        } = effect
        {
            if first_payload != *first && first_payload != *second {
                return Err("selected round-space payload is not an option".into());
            }
            let (start, alternate) = if first_payload == *first {
                (*first, *second)
            } else {
                (*second, *first)
            };
            let payloads = (0..*rounds)
                .map(|index| if index % 2 == 0 { start } else { alternate })
                .collect();
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets((1..=*rounds).collect()),
                payloads,
                action: None,
                from_supply: false,
            };
            selections += 1;
        }
    }
    if selections != 1 {
        return Err("card must have exactly one alternating round-space choice".into());
    }
    Ok(temporary)
}

fn require_none(d: &Detail) -> Result<()> {
    if !matches!(d, Detail::None) {
        Err("unexpected detail".into())
    } else {
        Ok(())
    }
}
pub(crate) fn may_plow_two(p: &Player, defs: &[crate::cards::CardDefinition]) -> bool {
    p.played_cards.iter().any(|id| id == "E017")
        && defs.iter().any(|d| {
            d.id == "E017"
                && d.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::SkimmerPlow
                        }
                    )
                })
        })
}

pub(crate) fn skimmer_plow_pairs(p: &Player) -> impl Iterator<Item = [usize; 2]> + '_ {
    (0..FARM_CELLS)
        .filter_map(|first| {
            let mut after = p.clone();
            plow(&mut after, first).ok().map(|()| (first, after))
        })
        .flat_map(|(first, after)| {
            (0..FARM_CELLS).filter_map(move |second| {
                plow(&mut after.clone(), second)
                    .ok()
                    .map(|()| [first, second])
            })
        })
}

fn plow(p: &mut Player, i: usize) -> Result<()> {
    plow_at(p, i, true)
}

/// Place one field tile on cell `i`. `adjacent` keeps the Farmland
/// action's adjacency rule (a new field must touch an existing one once the
/// player has any); `false` allows a detached field, which C017 新しい畑
/// (Newly-Plowed Field) prints ("it need not be adjacent to another field").
pub(crate) fn plow_at(p: &mut Player, i: usize, adjacent: bool) -> Result<()> {
    if i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return Err("field needs empty tile".into());
    }
    if adjacent
        && p.farm_fields() > 0
        && !neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
    {
        return Err("field must touch existing field".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    p.farm[i].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// Deterministic on-play field placement for `CardEffect::OnPlayPlowField`
/// (A002 移動耕作 / B068 マメ畑 / C017 新しい畑). Cells are scanned in index
/// order and the first legal one is used: empty, no stable, and — unless
/// `adjacent` is false — adjacent to an existing field whenever the
/// player already has one (the same placement vocabulary the Farmland action
/// uses). `vegetable_only` records the placed field in
/// `Player::vegetable_only_fields` (B068 マメ畑: the card becomes a field
/// where only vegetables can be planted). The play executor cannot represent
/// a play-time pause (the same constraint `auto_animal_plan` works around),
/// so the cell choice is derived from the board instead of asked for; if no
/// legal cell remains before all `fields` are placed, the whole operation
/// fails with `Err("no empty cell available for plowing")`: fields already
/// placed stand (partial placement — the caller owns transaction/rollback,
/// and the play path aborts the play on error).
/// Returns the number of fields actually placed (equals `fields` on `Ok`).
pub fn auto_plow_fields(
    p: &mut Player,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<u32> {
    let mut placed = 0;
    for _ in 0..fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (!adjacent
                    || p.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
        }) else {
            return Err("no empty cell available for plowing".into());
        };
        plow_at(p, cell, adjacent)?;
        if vegetable_only {
            p.vegetable_only_fields.insert(cell);
        }
        placed += 1;
    }
    Ok(placed)
}

/// Up-to variant of [`auto_plow_fields`] for 「畑2つまで耕せる」-style
/// effects (A020) and the action-less round-start field deliveries
/// (A019/B020, `RoundSpacePayload::FieldTile`): places fields in farm
/// order while legal cells remain and stops early instead of failing
/// when the farm cannot take all `fields`. The printed cards are
/// permissive (置ける / 耕せる), so a full farm simply places fewer
/// fields. Planning runs on a copy first: a candidate cell that
/// [`plow_at`] rejects (e.g. a future building site lock) is skipped
/// rather than aborting the placement, and the planned cells are then
/// applied to the real player in the same deterministic farm order.
/// Never marks vegetable-only fields (A020 has no such printed
/// restriction). Returns the number of fields actually placed.
pub fn auto_plow_up_to_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<u32> {
    Ok(place_auto_fields(p, fields, adjacent)?.len() as u32)
}

pub(crate) fn place_auto_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<Vec<usize>> {
    let mut preview = p.clone();
    let mut planned_cells = Vec::new();
    let mut excluded = [false; FARM_CELLS];
    while (planned_cells.len() as u32) < fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            !excluded[i]
                && matches!(preview.farm[i].tile, Tile::Empty)
                && !preview.farm[i].stable
                && (!adjacent
                    || preview.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(preview.farm[j].tile, Tile::Field { .. })))
        }) else {
            break;
        };
        if plow_at(&mut preview, cell, adjacent).is_ok() {
            planned_cells.push(cell);
        } else {
            excluded[cell] = true;
        }
    }
    for cell in &planned_cells {
        plow_at(p, *cell, adjacent)?;
    }
    Ok(planned_cells)
}

fn grow(p: &mut Player, room_only: bool, round: u8) -> Result<()> {
    if p.family >= 5
        || crate::persistent_effects::is_action_prohibited(
            p,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        )
        || (room_only
            && crate::persistent_effects::effective_housing_capacity(p, round) <= p.family as usize)
    {
        return Err("family growth not permitted".into());
    }
    p.family += 1;
    p.newborns += 1;
    Ok(())
}
pub fn sow(p: &mut Player, assignments: &[Plant]) -> Result<()> {
    let mut visited = BTreeSet::new();
    for a in assignments {
        if a.cell >= FARM_CELLS
            || !visited.insert(a.cell)
            || !matches!(
                p.farm[a.cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        {
            return Err("invalid empty field".into());
        }
        // B068 マメ畑 (Beanfield): the field the card becomes accepts only
        // vegetables, so grain is rejected here — the same choke point the
        // GrainUtilization / Cultivation sow actions go through.
        if a.crop == Crop::Grain && p.vegetable_only_fields.contains(&a.cell) {
            return Err("only vegetables may be planted on this field".into());
        }
        let good = match a.crop {
            Crop::Grain => Good::Grain,
            Crop::Vegetable => Good::Vegetable,
        };
        // B115 板金工の親方: the player MAY place 1 additional crop of the sown type
        // on each field. The choice is per field (a.extra).
        let extra = if a.extra && p.extra_sow_crop_per_field > 0 {
            1
        } else {
            0
        };
        p.supply.pay(good, 1 + extra)?;
        p.farm[a.cell].tile = Tile::Field {
            crop: Some(a.crop),
            remaining: crate::field_sow_occ_ops::sow_yield_per_field(
                a.crop,
                extra,
                p.sow_yield_delta,
            ),
        };
    }
    Ok(())
}

struct PurchaseArgs<'a> {
    instant_bake: u32,
    allocation: Option<&'a [BakeAllocation]>,
    mode: PurchaseMode,
    substitution_plan: Option<&'a crate::model::CostSubstitutionPlan>,
    card_defs: &'a [crate::cards::CardDefinition],
    via_minor: bool,
}

impl Game {
    fn payable_fireplace_options(
        &self,
        player: usize,
    ) -> Result<Vec<crate::pending::ImprovementOption>> {
        let mut options = Vec::new();
        let p = &self.public.players[player];
        for (index, &item) in self.public.improvement_market.iter().enumerate() {
            if !matches!(item, Improvement::Fireplace2 | Improvement::Fireplace3) {
                continue;
            }
            if let Some(mut cost) =
                payable_major_cost_with_cards(&self.card_set.definitions, p, item, false)?
            {
                cost.retain(|_, quantity| *quantity > 0);
                let costs_stone = cost.contains_key(&Good::Stone);
                options.push(crate::pending::ImprovementOption {
                    index,
                    improvement_id: item.id().into(),
                    cost,
                    costs_stone,
                });
            }
        }
        Ok(options)
    }

    pub(crate) fn buy_offered_major_improvement(
        &mut self,
        player_id: usize,
        offered: &[crate::pending::ImprovementOption],
        choice: usize,
        must_spend_stone: bool,
    ) -> Result<()> {
        let option = offered.get(choice).ok_or("invalid improvement index")?;
        if must_spend_stone && !option.costs_stone {
            return Err("chosen improvement must cost at least 1 stone".into());
        }
        let item = self
            .public
            .improvement_market
            .get(option.index)
            .copied()
            .ok_or("improvement unavailable")?;
        if item.id() != option.improvement_id {
            return Err("improvement market changed".into());
        }
        let p = &mut self.public.players[player_id];
        buy_improvement(
            p,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            &mut self.public.well_food_schedule,
            self.public.round,
            item,
            PurchaseArgs {
                instant_bake: 0,
                allocation: None,
                mode: PurchaseMode::Pay,
                substitution_plan: None,
                card_defs: &self.card_set.definitions,
                via_minor: false,
            },
        )
    }
}

/// Buy one major improvement at its printed cost, with no instant baking and
/// no Fireplace exchange. Used by A095 釣り師's granted "Major or Minor
/// Improvement" action, which reaches the market outside the Major Improvement
/// space: the market lookup, the discount rules (`major_cost`) and the Well's
/// delayed-food side effect are exactly the space path's, but the granted
/// action never bakes and cannot ask which Fireplace to exchange, so it always
/// pays the printed cost (`PurchaseMode::Pay`) instead of silently exchanging
/// an owned Fireplace the way the legacy `PurchaseMode::Auto` detail does.
pub(crate) fn buy_major_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    card_defs: &[crate::cards::CardDefinition],
) -> Result<()> {
    buy_improvement(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode: PurchaseMode::Pay,
            substitution_plan: None,
            card_defs,
            via_minor: false,
        },
    )
}

/// Buy a Major Improvement for an `on_play` real action grant (A139 / D002 / D003).
/// Handles cost payment, fireplace exchange logic, and well scheduling.
pub(crate) fn buy_major_for_on_play(
    game: &mut Game,
    player_id: usize,
    item: Improvement,
    mode: PurchaseMode,
) -> Result<Option<Improvement>> {
    let round = game.public.round;
    let player = game
        .public
        .players
        .get_mut(player_id)
        .ok_or_else(|| format!("invalid player id {player_id}"))?;
    let before_fireplaces: Vec<Improvement> = player
        .improvements
        .iter()
        .copied()
        .filter(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
        .collect();
    buy_improvement(
        player,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        &mut game.public.well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode,
            substitution_plan: None,
            card_defs: &game.card_set.definitions,
            via_minor: false,
        },
    )?;
    let exchanged = if matches!(item, Improvement::Hearth4 | Improvement::Hearth5) {
        before_fireplaces
            .into_iter()
            .find(|fp| !player.improvements.contains(fp))
    } else {
        None
    };
    crate::card_events::trigger_wares_salesman_for_building_resources(
        &mut game.public.players,
        &game.card_set,
        crate::card_events::building_resources_converted_to_food_by_improvement(item),
        None,
    );
    Ok(exchanged)
}

fn buy_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
) -> Result<()> {
    buy_improvement_on_space(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        options,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn buy_improvement_on_space(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
    active_space: Option<Space>,
) -> Result<()> {
    let PurchaseArgs {
        instant_bake,
        allocation,
        mode,
        substitution_plan,
        card_defs,
        via_minor,
    } = options;
    let pos = market
        .iter()
        .position(|&x| x == item)
        .ok_or("improvement unavailable")?;
    let is_hearth = matches!(item, Improvement::Hearth4 | Improvement::Hearth5);
    let exchange = match mode {
        PurchaseMode::Pay => None,
        PurchaseMode::Auto if is_hearth => p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)),
        PurchaseMode::Auto => None,
        PurchaseMode::Exchange(old) => {
            if !is_hearth
                || !matches!(old, Improvement::Fireplace2 | Improvement::Fireplace3)
                || !p.improvements.contains(&old)
            {
                return Err("invalid Fireplace-to-Hearth exchange".into());
            }
            Some(old)
        }
    };
    let paid_supply = {
        let credit = crate::cards::payer_before_improvement_cost(card_defs, p)?;
        let mut supply = credit.supply.clone();
        if exchange.is_none() {
            let costs = payable_major_cost_with_plan_on_space(
                card_defs,
                &credit,
                item,
                via_minor,
                substitution_plan,
                active_space,
            )?;
            for (good, n) in costs {
                supply.pay(good, n)?;
            }
        }
        supply
    };
    if let Some(old) = exchange {
        if substitution_plan.is_some_and(|plan| !plan.is_empty()) {
            return Err(
                "cost substitution is not applicable when exchanging a Fireplace for a Hearth"
                    .into(),
            );
        }
        let index = p
            .improvements
            .iter()
            .position(|&i| i == old)
            .expect("validated exchange");
        p.improvements.remove(index);
        market.push(old);
    }
    p.supply = paid_supply;
    market.remove(pos);
    p.improvements.push(item);
    if item == Improvement::Well {
        for r in round + 1..=14u8.min(round.saturating_add(5)) {
            delayed_well.entry(r).or_default().push(p.id);
            well_food_schedule.entry(r).or_default().push(p.id);
        }
    }
    if (instant_bake > 0 || allocation.is_some_and(|a| !a.is_empty()))
        && !matches!(item, Improvement::ClayOven | Improvement::StoneOven)
    {
        return Err("only ovens grant immediate bake".into());
    }
    if let Some(plan) = allocation {
        bake_allocated(p, plan)?;
    } else {
        bake_bread(p, instant_bake)?;
    }
    grant_animals_after_major_improvement(p, card_defs)
}

pub(crate) fn animal_plan_with_cooked_overflow(
    player: &Player,
    animal: Animal,
    amount: u32,
) -> AnimalPlan {
    let mut plan = crate::card_events::auto_animal_plan(player, animal, amount);
    // Preserve housed animals; cook only overflow that would be discarded.
    if plan.discard > 0 && cook_value(player, animal).is_some() {
        plan.cook = std::mem::take(&mut plan.discard);
    }
    plan
}

pub(crate) fn grant_animals_after_major_improvement(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            let crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { animal, amount } =
                *effect
            else {
                continue;
            };
            let before = player.animal_count(animal);
            let plan = animal_plan_with_cooked_overflow(player, animal, amount);
            place_animals(player, &plan, amount, definitions)?;
            if player.animal_count(animal) > before {
                crate::card_events::award_animal_acquisition_bonuses_with_definitions(
                    definitions,
                    player,
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod advanced_fencing_and_baking_tests;

impl Game {
    /// Resolve species-specific round-end extra breeding rules (A165 pattern).
    pub fn resolve_round_end_extra_breeds(
        &mut self,
        player_id: usize,
        is_harvest_round: bool,
    ) -> Result<Vec<crate::card_special_ops::ExtraBreedOutcome>> {
        let round = self.public.round;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::resolve_round_end_extra_breeds(
            player,
            round,
            is_harvest_round,
            &BTreeMap::new(),
        )
    }

    /// Resolve tiered decline-improvement grants (B103 pattern).
    pub fn apply_decline_improvement_grants(
        &mut self,
        player_id: usize,
        choice: &crate::card_special_ops::DeclineImprovementChoice,
    ) -> Result<crate::card_special_ops::DeclineImprovementOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_decline_improvement_grants(player, choice)
    }

    /// Pay an occupation food fee using accumulated space food + supply (B155 pattern).
    pub fn pay_occupation_cost_with_accumulated_space(
        &mut self,
        player_id: usize,
        fee: u32,
        preferred_from_space: Option<u32>,
    ) -> Result<crate::card_special_ops::OccupationSpacePaymentPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_occupation_cost_with_space(
            player,
            &mut self.public.accumulations,
            fee,
            preferred_from_space,
        )
    }

    /// Pay an improvement cost using fixed-ratio substitutions (D117 pattern).
    pub fn pay_improvement_cost_with_fixed_ratio(
        &mut self,
        player_id: usize,
        target: crate::card_special_ops::ImprovementCostTarget,
        base_costs: &BTreeMap<Good, u32>,
        requested_substitutions: Option<&[(String, u32)]>,
    ) -> Result<crate::card_special_ops::FixedRatioSubstitutionPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_fixed_ratio_improvement_cost(
            player,
            target,
            base_costs,
            requested_substitutions,
        )
    }

    /// Apply post-space distinct building-resource exchanges (E082 pattern).
    pub fn apply_post_space_building_exchanges(
        &mut self,
        player_id: usize,
        space: Space,
        choices: &[crate::card_special_ops::BuildingResourceExchangeChoice],
    ) -> Result<Vec<crate::card_special_ops::BuildingResourceExchangeChoice>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_post_space_building_resource_exchanges(
            player, space, choices,
        )
    }
}

#[cfg(test)]
mod stable_building_rule_tests;

#[cfg(test)]
mod m6_passive_engine_tests;

/// Boundary tests for the B013/B126 room-cost ruling (2026-11-20 static
/// review #386/#387, implementation-side card): both cards are a FIXED
/// REPLACEMENT of the room material count — B013 makes wooden rooms cost
/// exactly 2 wood + 2 reeds, B126 makes a room cost exactly 3 of the current
/// house material + 2 reeds — never a discount of the base value. The tests
/// pin the payment at two different base room costs (2 wood / 3 wood), the
/// clay-room exclusion for B013, the payer (owner's own supply), the card
/// destination (played area, passive persists) and the firing point (from
/// play onward, not before).
#[cfg(test)]
mod b013_b126_room_cost_replacement_tests;

#[cfg(test)]
mod m6_extra_passive_engine_tests;

#[cfg(test)]
mod grow_with_minor_regression_tests;
#[cfg(test)]
mod m6_bake_detection_tests;

#[cfg(test)]
mod audit_p2_1_exhaustive_tests;

#[cfg(test)]
mod plow_up_to_tests;

#[cfg(test)]
mod p1_tests {
    include!("p1_tests.rs");
}

#[cfg(test)]
mod renovation_followup_tests {
    include!("renovation_followup_tests.rs");
}

/// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
/// card 3/4): B095 (Master Bricklayer). The official text discounts the stone
/// cost of MAJOR improvements by the number of rooms built FROM the initial
/// house, so the initial 2-room wooden house never counts. Boundaries 0/1/3
/// built rooms must move the Well's stone cost 3 -> 2 -> 0 (saturated); the
/// discount must not apply without the card, must not leak into renovations,
/// and a real purchase must pay the discounted stone from the owner's own
/// supply while the improvement lands in the owner's improvements.
#[cfg(test)]
mod b095_major_stone_discount_boundary_tests;

#[cfg(test)]
mod a017_market_detail_tests;
#[cfg(test)]
mod explicit_cost_substitution_tests;

pub(crate) fn action_accommodated_all_accumulated_animals(action: &Action) -> bool {
    matches!(
        action.space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) && matches!(
        &action.detail,
        Detail::Animals(plan)
            if plan.cook == 0
                && plan.discard == 0
                && (plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                    + plan.to_stables.len() as u32
                    + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>()
                    + u32::from(plan.pet))
                    > 0
    )
}

fn selected_round_space_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    current: u8,
    rounds: &[u8],
) -> Result<crate::cards::CardSet> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        // E139 ウサギ飼い (Bunny Breeder): the food amount is the chosen
        // round's offset from the current round, so materialize the
        // placement here (payload amount = `target - current`) instead of
        // converting a `Choose*` target set. In round 14 no future round
        // exists, so an empty selection converts to an empty placement.
        if let CardEffect::OnPlayPlaceFoodOnChosenFutureRound = effect {
            let amount = match rounds {
                [] if current >= 14 => 0,
                [round] if *round > current && *round <= 14 => u32::from(*round - current),
                _ => return Err("invalid E139 future-round selection".into()),
            };
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(rounds.to_vec()),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount,
                }],
                action: None,
                from_supply: false,
            };
            selections += 1;
            continue;
        }
        if let CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } = effect {
            if matches!(
                targets,
                RoundSpaceTargets::ChooseOffsets { .. }
                    | RoundSpaceTargets::ChooseConsecutive { .. }
                    | RoundSpaceTargets::ChooseFutureOdd { .. }
            ) {
                targets.validate_selection(current, rounds)?;
                *targets = RoundSpaceTargets::Absolute(rounds.to_vec());
                selections += 1;
            }
        }
    }
    if selections != 1 {
        return Err("card must have exactly one round-space selection".into());
    }
    Ok(temporary)
}

fn selected_round_space_order_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    first_payload: crate::model::RoundSpacePayload,
) -> Result<crate::cards::CardSet> {
    use crate::cards::CardEffect;

    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds,
            first,
            second,
        } = effect
        {
            if first_payload != *first && first_payload != *second {
                return Err("selected round-space payload is not an option".into());
            }
            let (start, alternate) = if first_payload == *first {
                (*first, *second)
            } else {
                (*second, *first)
            };
            let payloads = (0..*rounds)
                .map(|index| if index % 2 == 0 { start } else { alternate })
                .collect();
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets((1..=*rounds).collect()),
                payloads,
                action: None,
                from_supply: false,
            };
            selections += 1;
        }
    }
    if selections != 1 {
        return Err("card must have exactly one alternating round-space choice".into());
    }
    Ok(temporary)
}

fn require_none(d: &Detail) -> Result<()> {
    if !matches!(d, Detail::None) {
        Err("unexpected detail".into())
    } else {
        Ok(())
    }
}
pub(crate) fn may_plow_two(p: &Player, defs: &[crate::cards::CardDefinition]) -> bool {
    p.played_cards.iter().any(|id| id == "E017")
        && defs.iter().any(|d| {
            d.id == "E017"
                && d.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::SkimmerPlow
                        }
                    )
                })
        })
}

pub(crate) fn skimmer_plow_pairs(p: &Player) -> impl Iterator<Item = [usize; 2]> + '_ {
    (0..FARM_CELLS)
        .filter_map(|first| {
            let mut after = p.clone();
            plow(&mut after, first).ok().map(|()| (first, after))
        })
        .flat_map(|(first, after)| {
            (0..FARM_CELLS).filter_map(move |second| {
                plow(&mut after.clone(), second)
                    .ok()
                    .map(|()| [first, second])
            })
        })
}

fn plow(p: &mut Player, i: usize) -> Result<()> {
    plow_at(p, i, true)
}

/// Place one field tile on cell `i`. `adjacent` keeps the Farmland
/// action's adjacency rule (a new field must touch an existing one once the
/// player has any); `false` allows a detached field, which C017 新しい畑
/// (Newly-Plowed Field) prints ("it need not be adjacent to another field").
pub(crate) fn plow_at(p: &mut Player, i: usize, adjacent: bool) -> Result<()> {
    if i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return Err("field needs empty tile".into());
    }
    if adjacent
        && p.farm_fields() > 0
        && !neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
    {
        return Err("field must touch existing field".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    p.farm[i].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// Deterministic on-play field placement for `CardEffect::OnPlayPlowField`
/// (A002 移動耕作 / B068 マメ畑 / C017 新しい畑). Cells are scanned in index
/// order and the first legal one is used: empty, no stable, and — unless
/// `adjacent` is false — adjacent to an existing field whenever the
/// player already has one (the same placement vocabulary the Farmland action
/// uses). `vegetable_only` records the placed field in
/// `Player::vegetable_only_fields` (B068 マメ畑: the card becomes a field
/// where only vegetables can be planted). The play executor cannot represent
/// a play-time pause (the same constraint `auto_animal_plan` works around),
/// so the cell choice is derived from the board instead of asked for; if no
/// legal cell remains before all `fields` are placed, the whole operation
/// fails with `Err("no empty cell available for plowing")`: fields already
/// placed stand (partial placement — the caller owns transaction/rollback,
/// and the play path aborts the play on error).
/// Returns the number of fields actually placed (equals `fields` on `Ok`).
pub fn auto_plow_fields(
    p: &mut Player,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<u32> {
    let mut placed = 0;
    for _ in 0..fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (!adjacent
                    || p.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
        }) else {
            return Err("no empty cell available for plowing".into());
        };
        plow_at(p, cell, adjacent)?;
        if vegetable_only {
            p.vegetable_only_fields.insert(cell);
        }
        placed += 1;
    }
    Ok(placed)
}

/// Up-to variant of [`auto_plow_fields`] for 「畑2つまで耕せる」-style
/// effects (A020) and the action-less round-start field deliveries
/// (A019/B020, `RoundSpacePayload::FieldTile`): places fields in farm
/// order while legal cells remain and stops early instead of failing
/// when the farm cannot take all `fields`. The printed cards are
/// permissive (置ける / 耕せる), so a full farm simply places fewer
/// fields. Planning runs on a copy first: a candidate cell that
/// [`plow_at`] rejects (e.g. a future building site lock) is skipped
/// rather than aborting the placement, and the planned cells are then
/// applied to the real player in the same deterministic farm order.
/// Never marks vegetable-only fields (A020 has no such printed
/// restriction). Returns the number of fields actually placed.
pub fn auto_plow_up_to_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<u32> {
    Ok(place_auto_fields(p, fields, adjacent)?.len() as u32)
}

pub(crate) fn place_auto_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<Vec<usize>> {
    let mut preview = p.clone();
    let mut planned_cells = Vec::new();
    let mut excluded = [false; FARM_CELLS];
    while (planned_cells.len() as u32) < fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            !excluded[i]
                && matches!(preview.farm[i].tile, Tile::Empty)
                && !preview.farm[i].stable
                && (!adjacent
                    || preview.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(preview.farm[j].tile, Tile::Field { .. })))
        }) else {
            break;
        };
        if plow_at(&mut preview, cell, adjacent).is_ok() {
            planned_cells.push(cell);
        } else {
            excluded[cell] = true;
        }
    }
    for cell in &planned_cells {
        plow_at(p, *cell, adjacent)?;
    }
    Ok(planned_cells)
}

fn grow(p: &mut Player, room_only: bool, round: u8) -> Result<()> {
    if p.family >= 5
        || crate::persistent_effects::is_action_prohibited(
            p,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        )
        || (room_only
            && crate::persistent_effects::effective_housing_capacity(p, round) <= p.family as usize)
    {
        return Err("family growth not permitted".into());
    }
    p.family += 1;
    p.newborns += 1;
    Ok(())
}
pub fn sow(p: &mut Player, assignments: &[Plant]) -> Result<()> {
    let mut visited = BTreeSet::new();
    for a in assignments {
        if a.cell >= FARM_CELLS
            || !visited.insert(a.cell)
            || !matches!(
                p.farm[a.cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        {
            return Err("invalid empty field".into());
        }
        // B068 マメ畑 (Beanfield): the field the card becomes accepts only
        // vegetables, so grain is rejected here — the same choke point the
        // GrainUtilization / Cultivation sow actions go through.
        if a.crop == Crop::Grain && p.vegetable_only_fields.contains(&a.cell) {
            return Err("only vegetables may be planted on this field".into());
        }
        let good = match a.crop {
            Crop::Grain => Good::Grain,
            Crop::Vegetable => Good::Vegetable,
        };
        // B115 板金工の親方: the player MAY place 1 additional crop of the sown type
        // on each field. The choice is per field (a.extra).
        let extra = if a.extra && p.extra_sow_crop_per_field > 0 {
            1
        } else {
            0
        };
        p.supply.pay(good, 1 + extra)?;
        p.farm[a.cell].tile = Tile::Field {
            crop: Some(a.crop),
            remaining: crate::field_sow_occ_ops::sow_yield_per_field(
                a.crop,
                extra,
                p.sow_yield_delta,
            ),
        };
    }
    Ok(())
}

struct PurchaseArgs<'a> {
    instant_bake: u32,
    allocation: Option<&'a [BakeAllocation]>,
    mode: PurchaseMode,
    substitution_plan: Option<&'a crate::model::CostSubstitutionPlan>,
    card_defs: &'a [crate::cards::CardDefinition],
    via_minor: bool,
}

impl Game {
    fn payable_fireplace_options(
        &self,
        player: usize,
    ) -> Result<Vec<crate::pending::ImprovementOption>> {
        let mut options = Vec::new();
        let p = &self.public.players[player];
        for (index, &item) in self.public.improvement_market.iter().enumerate() {
            if !matches!(item, Improvement::Fireplace2 | Improvement::Fireplace3) {
                continue;
            }
            if let Some(mut cost) =
                payable_major_cost_with_cards(&self.card_set.definitions, p, item, false)?
            {
                cost.retain(|_, quantity| *quantity > 0);
                let costs_stone = cost.contains_key(&Good::Stone);
                options.push(crate::pending::ImprovementOption {
                    index,
                    improvement_id: item.id().into(),
                    cost,
                    costs_stone,
                });
            }
        }
        Ok(options)
    }

    pub(crate) fn buy_offered_major_improvement(
        &mut self,
        player_id: usize,
        offered: &[crate::pending::ImprovementOption],
        choice: usize,
        must_spend_stone: bool,
    ) -> Result<()> {
        let option = offered.get(choice).ok_or("invalid improvement index")?;
        if must_spend_stone && !option.costs_stone {
            return Err("chosen improvement must cost at least 1 stone".into());
        }
        let item = self
            .public
            .improvement_market
            .get(option.index)
            .copied()
            .ok_or("improvement unavailable")?;
        if item.id() != option.improvement_id {
            return Err("improvement market changed".into());
        }
        let p = &mut self.public.players[player_id];
        buy_improvement(
            p,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            &mut self.public.well_food_schedule,
            self.public.round,
            item,
            PurchaseArgs {
                instant_bake: 0,
                allocation: None,
                mode: PurchaseMode::Pay,
                substitution_plan: None,
                card_defs: &self.card_set.definitions,
                via_minor: false,
            },
        )
    }
}

/// Buy one major improvement at its printed cost, with no instant baking and
/// no Fireplace exchange. Used by A095 釣り師's granted "Major or Minor
/// Improvement" action, which reaches the market outside the Major Improvement
/// space: the market lookup, the discount rules (`major_cost`) and the Well's
/// delayed-food side effect are exactly the space path's, but the granted
/// action never bakes and cannot ask which Fireplace to exchange, so it always
/// pays the printed cost (`PurchaseMode::Pay`) instead of silently exchanging
/// an owned Fireplace the way the legacy `PurchaseMode::Auto` detail does.
pub(crate) fn buy_major_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    card_defs: &[crate::cards::CardDefinition],
) -> Result<()> {
    buy_improvement(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode: PurchaseMode::Pay,
            substitution_plan: None,
            card_defs,
            via_minor: false,
        },
    )
}

/// Buy a Major Improvement for an `on_play` real action grant (A139 / D002 / D003).
/// Handles cost payment, fireplace exchange logic, and well scheduling.
pub(crate) fn buy_major_for_on_play(
    game: &mut Game,
    player_id: usize,
    item: Improvement,
    mode: PurchaseMode,
) -> Result<Option<Improvement>> {
    let round = game.public.round;
    let player = game
        .public
        .players
        .get_mut(player_id)
        .ok_or_else(|| format!("invalid player id {player_id}"))?;
    let before_fireplaces: Vec<Improvement> = player
        .improvements
        .iter()
        .copied()
        .filter(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
        .collect();
    buy_improvement(
        player,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        &mut game.public.well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode,
            substitution_plan: None,
            card_defs: &game.card_set.definitions,
            via_minor: false,
        },
    )?;
    let exchanged = if matches!(item, Improvement::Hearth4 | Improvement::Hearth5) {
        before_fireplaces
            .into_iter()
            .find(|fp| !player.improvements.contains(fp))
    } else {
        None
    };
    crate::card_events::trigger_wares_salesman_for_building_resources(
        &mut game.public.players,
        &game.card_set,
        crate::card_events::building_resources_converted_to_food_by_improvement(item),
        None,
    );
    Ok(exchanged)
}

fn buy_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
) -> Result<()> {
    buy_improvement_on_space(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        options,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn buy_improvement_on_space(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
    active_space: Option<Space>,
) -> Result<()> {
    let PurchaseArgs {
        instant_bake,
        allocation,
        mode,
        substitution_plan,
        card_defs,
        via_minor,
    } = options;
    let pos = market
        .iter()
        .position(|&x| x == item)
        .ok_or("improvement unavailable")?;
    let is_hearth = matches!(item, Improvement::Hearth4 | Improvement::Hearth5);
    let exchange = match mode {
        PurchaseMode::Pay => None,
        PurchaseMode::Auto if is_hearth => p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)),
        PurchaseMode::Auto => None,
        PurchaseMode::Exchange(old) => {
            if !is_hearth
                || !matches!(old, Improvement::Fireplace2 | Improvement::Fireplace3)
                || !p.improvements.contains(&old)
            {
                return Err("invalid Fireplace-to-Hearth exchange".into());
            }
            Some(old)
        }
    };
    let paid_supply = {
        let credit = crate::cards::payer_before_improvement_cost(card_defs, p)?;
        let mut supply = credit.supply.clone();
        if exchange.is_none() {
            let costs = payable_major_cost_with_plan_on_space(
                card_defs,
                &credit,
                item,
                via_minor,
                substitution_plan,
                active_space,
            )?;
            for (good, n) in costs {
                supply.pay(good, n)?;
            }
        }
        supply
    };
    if let Some(old) = exchange {
        if substitution_plan.is_some_and(|plan| !plan.is_empty()) {
            return Err(
                "cost substitution is not applicable when exchanging a Fireplace for a Hearth"
                    .into(),
            );
        }
        let index = p
            .improvements
            .iter()
            .position(|&i| i == old)
            .expect("validated exchange");
        p.improvements.remove(index);
        market.push(old);
    }
    p.supply = paid_supply;
    market.remove(pos);
    p.improvements.push(item);
    if item == Improvement::Well {
        for r in round + 1..=14u8.min(round.saturating_add(5)) {
            delayed_well.entry(r).or_default().push(p.id);
            well_food_schedule.entry(r).or_default().push(p.id);
        }
    }
    if (instant_bake > 0 || allocation.is_some_and(|a| !a.is_empty()))
        && !matches!(item, Improvement::ClayOven | Improvement::StoneOven)
    {
        return Err("only ovens grant immediate bake".into());
    }
    if let Some(plan) = allocation {
        bake_allocated(p, plan)?;
    } else {
        bake_bread(p, instant_bake)?;
    }
    grant_animals_after_major_improvement(p, card_defs)
}

pub(crate) fn animal_plan_with_cooked_overflow(
    player: &Player,
    animal: Animal,
    amount: u32,
) -> AnimalPlan {
    let mut plan = crate::card_events::auto_animal_plan(player, animal, amount);
    // Preserve housed animals; cook only overflow that would be discarded.
    if plan.discard > 0 && cook_value(player, animal).is_some() {
        plan.cook = std::mem::take(&mut plan.discard);
    }
    plan
}

pub(crate) fn grant_animals_after_major_improvement(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            let crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { animal, amount } =
                *effect
            else {
                continue;
            };
            let before = player.animal_count(animal);
            let plan = animal_plan_with_cooked_overflow(player, animal, amount);
            place_animals(player, &plan, amount, definitions)?;
            if player.animal_count(animal) > before {
                crate::card_events::award_animal_acquisition_bonuses_with_definitions(
                    definitions,
                    player,
                )?;
            }
        }
    }
    Ok(())
}