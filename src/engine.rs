<<<<<<< HEAD
//! Transactional rule application. Detail policies live outside this module.
mod construction;
pub(crate) use construction::{affordable_room_bundle, build_room_bundle};

use construction::*;
pub(crate) use construction::{
    build_free_stable, build_room_with_payment, build_room_with_reed_discount,
    build_room_with_reed_discount_for_batch, build_stable_with_clay, build_stable_with_wood,
    can_build_room_with_reed_discount, can_pay_room_with_wood, can_renovate_with_cost,
    check_wood_sites, default_room_build_sites, free_stable_site_candidates, renovate_with_cost,
    renovation_offer, renovation_quote, renovation_target, room_build_candidates, room_quote,
    settle_renovation_decision, stable_site_available, take_clay_from_cells, ConstructionQuote,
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
use crate::card_stack::{CardStack, CardStackKey};
use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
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
    /// Play a minor improvement selecting a specific alternative play-cost
    /// option index (0-based in `raw_card_cost_options` order for `V08_PLAY_COST`).
    PlayMinorCostOption {
        card_id: String,
        cost_option: usize,
    },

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
    /// C018 回転鋤 (Roll-Over Plow): cell of the cultivated field to clear and
    /// cell of the empty farm space to plow.
    FieldClearAndPlow {
        clear_field: usize,
        plow_cell: usize,
    },
    /// B157 塩作り (Salt Making): which animal was chosen to pay (Sheep/Boar/Cattle).
    PlaceOnFutureRoundSpacesAnimalCost {
        animal: Animal,
    },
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

/// A126 熟練職人 (Master Workman) reads the board as it stands before this
/// placement: the gain only applies when the used space is the round card
/// revealed in one of the definition's rounds (1-based reveal order, so
/// `public.revealed[i]` is the round `i+1` card, exactly like
/// `used_space_is_revealed_in`). The four definition rows have disjoint
/// round lists, so at most one matches a placement.
pub(crate) fn workman_placement_gain(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
    space: Space,
) -> Option<(Good, u32)> {
    if !p.played_cards.iter().any(|id| id == "A126") {
        return None;
    }
    let slot = crate::action_timing_ops::revealed_round_space_index(&public.revealed, space)?;
    defs.iter()
        .find(|card| card.id == "A126")?
        .effects
        .iter()
        .find_map(|effect| match effect {
            crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                rounds,
                good,
                amount,
            } if rounds.contains(&slot) => Some((*good, *amount)),
            _ => None,
        })
}

pub(crate) fn stock_protector_income(
    definitions: &[crate::cards::CardDefinition],
    player: &Player,
    space: Space,
) -> u32 {
    if space != Space::Fencing || !player.played_cards.iter().any(|id| id == "B094") {
        return 0;
    }
    definitions
        .iter()
        .find(|c| c.id == "B094")
        .and_then(|c| {
            c.effects.iter().find_map(|e| match e {
                crate::cards::CardEffect::StockProtectorFencing { wood } => Some(*wood),
                _ => None,
            })
        })
        .unwrap_or(0)
}

pub(crate) fn knapper_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if !player.played_cards.iter().any(|id| id == "A124") {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "A124")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds,
                    good: Good::Stone,
                    amount,
                } if rounds.iter().any(|&slot| {
                    slot.checked_sub(1)
                        .and_then(|index| public.revealed.get(usize::from(index)))
                        .is_some_and(|card| Space::from(*card) == space)
                }) =>
                {
                    Some(*amount)
                }
                _ => None,
            })
        })
        .unwrap_or_default()
}

pub(crate) fn outrider_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if public
        .revealed
        .last()
        .is_none_or(|card| Space::from(*card) != space)
        || !player.played_cards.iter().any(|id| id == "C160")
    {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "C160")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard {
                    good: Good::Grain,
                    amount,
                } => Some(*amount),
                _ => None,
            })
        })
        .unwrap_or_default()
}

/// One list of the guaranteed pre-placement gains, for both payment previews
/// and actual payment. A missing space means only unconditional placement
/// income is available.
pub(crate) fn placement_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Option<Space>,
) -> [(&'static str, Good, u32); 5] {
    let (workman_good, workman_amount) = space
        .and_then(|space| workman_placement_gain(defs, player, public, space))
        .unwrap_or((Good::Wood, 0));
    [
        ("C158", Good::Food, campaigner_income(defs, player, public)),
        (
            "A124",
            Good::Stone,
            space.map_or(0, |space| knapper_income(defs, player, public, space)),
        ),
        (
            "C160",
            Good::Grain,
            space.map_or(0, |space| outrider_income(defs, player, public, space)),
        ),
        (
            "B094",
            Good::Wood,
            space.map_or(0, |space| stock_protector_income(defs, player, space)),
        ),
        ("A126", workman_good, workman_amount),
    ]
}

pub(crate) fn checked_placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> Option<std::borrow::Cow<'a, Player>> {
    let mut payer = std::borrow::Cow::Borrowed(player);
    for (_, good, amount) in placement_income(defs, player, public, space) {
        if amount == 0 {
            continue;
        }
        let total = payer.supply.get(good).checked_add(amount)?;
        payer.to_mut().supply.set(good, total);
    }
    Some(payer)
}

pub(crate) fn placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> std::borrow::Cow<'a, Player> {
    checked_placement_payer(defs, player, public, space)
        .unwrap_or(std::borrow::Cow::Borrowed(player))
}

/// Wrapper for `construction::can_renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn can_renovate_player_with_cost(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> bool {
    can_renovate_with_cost(p, cost_mode, target_house)
}

/// Wrapper for `construction::renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn renovate_player_with_cost(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Result<()> {
    renovate_with_cost(p, cost_mode, target_house)
}

#[allow(dead_code)]
fn can_buy_simple(p: &Player, market: &[Improvement]) -> bool {
    market.iter().any(|&i| can_buy_major_item(p, i, market))
}

fn can_buy(defs: &[crate::cards::CardDefinition], p: &Player, market: &[Improvement]) -> bool {
    market
        .iter()
        .any(|&i| affordable_with_cards(defs, p, i, false) || can_exchange_fireplace_for(p, i))
}

/// Printed cost of a major improvement with the owner's discounts applied.
/// Shared with A095 釣り師's granted Major-or-Minor action, whose candidate
/// list shows the same discounted price the Major Improvement space charges.
pub(crate) fn major_cost(p: &Player, i: Improvement) -> Vec<(Good, u32)> {
    apply_global_major_discounts(p, i.cost())
}

fn apply_global_major_discounts(p: &Player, cost: Vec<(Good, u32)>) -> Vec<(Good, u32)> {
    let clay_discount = if p.played_cards.iter().any(|id| id == "C122") {
        1
    } else {
        0
    };
    cost.into_iter()
        .map(|(good, amount)| {
            (
                good,
                match good {
                    Good::Wood => amount.saturating_sub(p.improvement_wood_discount),
                    Good::Clay => amount.saturating_sub(clay_discount),
                    Good::Stone => {
                        let bonus = if p.major_stone_discount_by_rooms {
                            p.rooms().saturating_sub(2) as u32
                        } else {
                            0
                        };
                        amount.saturating_sub(p.stone_cost_discount.saturating_add(bonus))
                    }
                    _ => amount,
                },
            )
        })
        .collect()
}

fn major_cost_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> Result<Vec<(Good, u32)>> {
    let base = if via_minor {
        match crate::cards::major_via_minor_cost_override_for_defs(defs, &p.played_cards, i)? {
            Some((override_cost, crate::cards::MajorCostOverrideMode::Fixed)) => {
                return Ok(override_cost);
            }
            Some((override_cost, crate::cards::MajorCostOverrideMode::Override)) => override_cost,
            None => i.cost(),
        }
    } else {
        i.cost()
    };
    let scoped_discounts = crate::cards::scoped_major_discounts_for_defs(defs, &p.played_cards, i);
    let after_scoped = if scoped_discounts.is_empty() {
        base
    } else {
        base.into_iter()
            .map(|(good, amount)| {
                let d = scoped_discounts
                    .iter()
                    .find_map(|&(g, n)| (g == good).then_some(n))
                    .unwrap_or(0);
                (good, amount.saturating_sub(d))
            })
            .collect()
    };
    Ok(apply_global_major_discounts(p, after_scoped))
}

fn payable_major_cost_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> Result<Option<BTreeMap<Good, u32>>> {
    let base: BTreeMap<Good, u32> = major_cost_with_cards(defs, p, i, via_minor)?
        .into_iter()
        .collect();
    let payer = crate::cards::payer_before_improvement_cost(defs, p)?;
    Ok(payer.resolve_cost_with_substitutions(
        crate::model::CostSubstitutionScope::ImprovementCost,
        &base,
    ))
}

#[allow(dead_code)]
fn payable_major_cost_with_plan(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<BTreeMap<Good, u32>> {
    payable_major_cost_with_plan_on_space(defs, p, i, via_minor, plan, None)
}

pub(crate) fn major_improvement_cost_on_space(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    let base = major_cost_with_cards(defs, p, i, via_minor)?
        .into_iter()
        .collect();
    Ok(if p.space_scoped_discounts.is_empty() {
        base
    } else {
        crate::field_sow_occ_ops::apply_space_scoped_discounts(
            &base,
            &p.space_scoped_discounts,
            active_space,
            crate::field_sow_occ_ops::DiscountTarget::ImprovementCost,
        )
    })
}

fn payable_major_cost_with_plan_on_space(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    plan: Option<&crate::model::CostSubstitutionPlan>,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    let costs = major_improvement_cost_on_space(defs, p, i, via_minor, active_space)?;
    p.resolve_cost_with_substitution_plan(
        crate::model::CostSubstitutionScope::ImprovementCost,
        &costs,
        plan,
    )
}

pub(crate) fn payable_major_cost(p: &Player, i: Improvement) -> Option<BTreeMap<Good, u32>> {
    let base: BTreeMap<Good, u32> = major_cost(p, i).into_iter().collect();
    p.resolve_cost_with_substitutions(crate::model::CostSubstitutionScope::ImprovementCost, &base)
}

// Discounted affordability, shared with the detail policies so a space the
// engine considers legal (can_buy uses the same math) always admits a detail.
pub(crate) fn affordable_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> bool {
    matches!(
        payable_major_cost_with_cards(defs, p, i, via_minor),
        Ok(Some(_))
    )
}

pub(crate) fn affordable(p: &Player, i: Improvement) -> bool {
    affordable_with_cards(&[], p, i, false)
}

mod site_manager;

/// A preview settles the same optional play on a disposable clone. Committed
/// work always records the pause, even when the headless caller will choose
/// the default immediately.
#[derive(Clone, Copy)]
pub(crate) enum PostWorkMode<'a> {
    Commit(bool),
    HarvestPreview {
        fireplace_choice: Option<usize>,
        site_manager_choice: Option<(usize, &'a [BakeAllocation])>,
        paid_plow: Option<&'a [usize]>,
    },
}

#[derive(Clone, Copy)]
enum WorkResolution {
    Live { allow_pause: bool },
    LiveWebRoundBoundary,
    ReplayPaused { offer_trigger_order: bool },
    ReplayComplete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PostWorkStamp {
    None,
    B060,
    Default,
}

impl PostWorkStamp {
    fn from_headless(space: Space, pending: &crate::pending::PendingDecision) -> Self {
        if space == Space::Fishing && pending.is_b060_fishing_offer() {
            Self::B060
        } else if pending
            .context
            .get(crate::card_events::BYPASSED_TRIGGER_ORDER)
            == Some(&serde_json::Value::Bool(true))
            && pending.headless_default_resolution().is_some()
        {
            Self::Default
        } else {
            Self::None
        }
    }

    fn marker(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::B060 => Some("headless_b060_fishing"),
            Self::Default => Some("headless_post_work"),
        }
    }
}

impl Game {
    /// List currently executable alternative-action options for `player_id` when
    /// gaining `trigger` (e.g. C140 Minor Improvement -> Bake Bread).
    pub fn legal_alternative_actions(
        &self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
    ) -> Vec<crate::alt_action_access::AlternativeActionOption> {
        self.public
            .players
            .get(player_id)
            .map(|p| crate::alt_action_access::legal_alternative_actions(p, trigger))
            .unwrap_or_default()
    }

    /// Execute (or decline) an alternative action for `player_id` on `trigger`.
    pub fn execute_alternative_action(
        &mut self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
        chosen_rule_index: Option<usize>,
    ) -> Result<crate::alt_action_access::AlternativeActionOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::execute_alternative_action(player, trigger, chosen_rule_index)
    }

    /// Check whether `player_id` can build `improvement` via `source` under active
    /// `MajorAccessRule`s, respecting supply availability and normal cost checks.
    pub fn can_build_major_with_minor_action(
        &self,
        player_id: usize,
        improvement: Improvement,
        source: crate::alt_action_access::ActionSourceKind,
    ) -> bool {
        self.public.players.get(player_id).is_some_and(|p| {
            crate::alt_action_access::can_build_major_with_minor_action(
                p,
                improvement,
                &self.public.improvement_market,
                source,
            )
        })
    }

    /// Enumerate legal occupation cost payment plans (including building-resource
    /// substitutions such as E060) for `player_id`.
    pub fn occupation_cost_substitution_plans(
        &self,
        player_id: usize,
        food_cost: u32,
    ) -> Vec<crate::alt_action_access::BuildingResourceSubstitutionPlan> {
        self.public
            .players
            .get(player_id)
            .map(|p| {
                crate::alt_action_access::enumerate_occupation_substitution_plans(p, food_cost)
            })
            .unwrap_or_default()
    }

    /// Check whether `player_id` has at least one legal execution for an immediate
    /// `on_play` real action grant (A139 / D002 / D003).
    pub fn can_execute_on_play_real_action(
        &self,
        player_id: usize,
        grant: &crate::on_play_real_actions::OnPlayRealActionGrant,
    ) -> bool {
        crate::on_play_real_actions::can_execute_on_play_grant(self, player_id, grant)
    }

    /// Validate and execute (or decline) an immediate `on_play` real game action
    /// (A139 Major Improvement / D002 Renovation / D003 Sow).
    pub fn execute_on_play_real_action(
        &mut self,
        player_id: usize,
        grant: &crate::on_play_real_actions::OnPlayRealActionGrant,
        choice: crate::on_play_real_actions::OnPlayRealActionChoice,
    ) -> Result<crate::on_play_real_actions::OnPlayRealActionOutcome> {
        crate::on_play_real_actions::execute_on_play_real_action(self, player_id, grant, choice)
    }

    /// Enumerate legal round-gated resource-gain options (e.g. A114 Seasonal Worker)
    /// for `player_id` on `space` in the current round.
    pub fn legal_round_gated_gains(
        &self,
        player_id: usize,
        space: Space,
    ) -> Vec<crate::vocab_ext_ops::LegalRoundGatedGain> {
        let round = self.public.round;
        self.public
            .players
            .get(player_id)
            .map(|p| crate::vocab_ext_ops::legal_round_gated_gains_for_player(p, space, round))
            .unwrap_or_default()
    }

    /// Apply a chosen round-gated resource-gain option for `player_id` in the current round.
    pub fn apply_round_gated_gain(
        &mut self,
        player_id: usize,
        rule_index: usize,
        option_index: usize,
        space: Space,
    ) -> Result<crate::vocab_ext_ops::RoundGatedChoiceOutcome> {
        let round = self.public.round;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::vocab_ext_ops::apply_round_gated_gain(player, rule_index, option_index, space, round)
    }

    /// Evaluate and apply same-good prior-accumulation rules (e.g. A161 Patch Caretaker)
    /// for `player_id` against `player.work_phase_used_spaces` before recording `current_space`.
    pub fn apply_same_good_accumulation_rewards(
        &mut self,
        player_id: usize,
        current_space: Space,
    ) -> Result<Vec<crate::vocab_ext_ops::SameGoodRewardOutcome>> {
        let players_count = self.config.players;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        let prior = player.work_phase_used_spaces.clone();
        Ok(crate::vocab_ext_ops::apply_same_good_accumulation_rewards(
            player,
            &prior,
            current_space,
            players_count,
        ))
    }

    /// Evaluate and apply per-animal-gained payload rules (e.g. C052 Huntsman's Hat)
    /// for `player_id`.
    pub fn apply_per_animal_gained_rules(
        &mut self,
        player_id: usize,
        payload: &crate::vocab_ext_ops::AnimalGainPayload,
    ) -> Result<Vec<crate::vocab_ext_ops::PerAnimalRewardOutcome>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::vocab_ext_ops::apply_per_animal_gained_rules(
            player, payload,
        ))
    }

    /// Evaluate and apply cross-space accumulation threshold rules (e.g. D110 Fish Farmer)
    /// for `player_id` on `used_space` against `self.public.accumulations`.
    pub fn apply_accumulation_threshold_rules(
        &mut self,
        player_id: usize,
        used_space: Space,
    ) -> Result<Vec<crate::vocab_ext_ops::AccumulationThresholdOutcome>> {
        let accumulations = self.public.accumulations.clone();
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::vocab_ext_ops::apply_accumulation_threshold_rules(
            player,
            used_space,
            &accumulations,
        ))
    }

    /// Validate and apply a [`crate::alt_action_access::BuildingResourceSubstitutionPlan`]
    /// to `player_id`'s supply.
    pub fn apply_occupation_cost_substitution(
        &mut self,
        player_id: usize,
        food_cost: u32,
        plan: &crate::alt_action_access::BuildingResourceSubstitutionPlan,
    ) -> Result<()> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::apply_occupation_substitution_plan(player, food_cost, plan)
    }

    /// Effective housing capacity for `player_id` in the current round, including
    /// conditional (e.g. C010) and active temporary (e.g. A127) housing modifiers.
    pub fn effective_housing_capacity(&self, player_id: usize) -> usize {
        self.public
            .players
            .get(player_id)
            .map(|p| crate::persistent_effects::effective_housing_capacity(p, self.public.round))
            .unwrap_or(0)
    }

    /// Returns `true` if `player_id` is persistently prohibited from renovating
    /// (e.g. A010 Wooden Shed).
    pub fn is_renovation_forbidden(&self, player_id: usize) -> bool {
        self.public
            .players
            .get(player_id)
            .is_some_and(crate::persistent_effects::is_renovation_forbidden)
    }

    /// Resolve expiring temporary housing rules across all players for `ending_round`,
    /// returning `(player_id, outcome)` for players that had at least one rule expire.
    pub fn resolve_temporary_housing_expiries(
        &mut self,
        ending_round: u8,
    ) -> Vec<(
        usize,
        crate::persistent_effects::TemporaryHousingExpiryOutcome,
    )> {
        let mut outcomes = Vec::new();
        for player in &mut self.public.players {
            let outcome =
                crate::persistent_effects::resolve_temporary_housing_expiry(player, ending_round);
            if !outcome.expired_card_ids.is_empty() {
                outcomes.push((player.id, outcome));
            }
        }
        outcomes
    }

    /// D019 粉砕鋤 (Crusher Plow): after using a clay accumulation space
    /// (`ClayPit` or `Hollow`), pay 1 clay (placed onto that space) to plow 1
    /// field atomically.
    pub fn apply_d019_crusher_plow(&mut self, player_id: usize, space: Space) -> Result<()> {
        if !matches!(
            space.accumulation_for(self.config.players),
            Some((Good::Clay, _))
        ) {
            return Err("D019 requires a clay accumulation space".into());
        }
        let owns_d019 = self.public.players.get(player_id).is_some_and(|p| {
            p.played_cards.iter().any(|card_id| {
                self.card_set.definition(card_id).is_some_and(|def| {
                    def.effects.iter().any(|eff| {
                        matches!(eff, crate::cards::CardEffect::AfterClaySpacePlaceClayToPlow)
                    })
                })
            })
        });
        if !owns_d019 {
            return Err("player does not own D019".into());
        }
        let snapshot_public = self.public.clone();
        if let Err(err) = crate::accum_hetero_ops::place_good_on_space(
            &mut self.public,
            self.config.players,
            space,
            Good::Clay,
            1,
            crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
        ) {
            self.public = snapshot_public;
            return Err(err);
        }
        if let Err(err) = self.public.players[player_id].plow_field() {
            self.public = snapshot_public;
            return Err(err);
        }
        Ok(())
    }

    /// D068 小さなかご (Small Basket): after using `ReedBank`, pay 1 reed to
    /// gain 1 vegetable. In 4+ player games, the paid reed is placed onto
    /// `ReedBank`; in 1–3 player games, it is paid to the general supply.
    pub fn apply_d068_small_basket(&mut self, player_id: usize, space: Space) -> Result<()> {
        if space != Space::ReedBank {
            return Err("D068 requires ReedBank".into());
        }
        let owns_d068 = self.public.players.get(player_id).is_some_and(|p| {
            p.played_cards.iter().any(|card_id| {
                self.card_set.definition(card_id).is_some_and(|def| {
                    def.effects.iter().any(|eff| {
                        matches!(
                            eff,
                            crate::cards::CardEffect::AfterReedBankExchangeReedForVegetable
                        )
                    })
                })
            })
        });
        if !owns_d068 {
            return Err("player does not own D068".into());
        }
        if self.config.players >= 4 {
            crate::accum_hetero_ops::place_good_on_space(
                &mut self.public,
                self.config.players,
                Space::ReedBank,
                Good::Reed,
                1,
                crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
            )?;
        } else {
            self.public.players[player_id].supply.pay(Good::Reed, 1)?;
        }
        self.public.players[player_id]
            .supply
            .gain(Good::Vegetable, 1);
        Ok(())
    }

    /// D101 菓子職人 (Confectioner): after using `GrainUtilization`, pay 1 food
    /// (placed onto `GrainUtilization` for the next user) to gain 1 bonus point.
    pub fn apply_d101_confectioner(&mut self, player_id: usize, space: Space) -> Result<()> {
        if space != Space::GrainUtilization {
            return Err("D101 requires GrainUtilization".into());
        }
        let owns_d101 = self.public.players.get(player_id).is_some_and(|p| {
            p.played_cards.iter().any(|card_id| {
                self.card_set.definition(card_id).is_some_and(|def| {
                    def.effects.iter().any(|eff| {
                        matches!(
                            eff,
                            crate::cards::CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint
                        )
                    })
                })
            })
        });
        if !owns_d101 {
            return Err("player does not own D101".into());
        }
        crate::accum_hetero_ops::place_good_on_space(
            &mut self.public,
            self.config.players,
            Space::GrainUtilization,
            Good::Food,
            1,
            crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
        )?;
        self.public.players[player_id].bonus_points += 1;
        Ok(())
    }

    /// Plow up to `max_fields` legal farmyard tiles for `player_id` and dispatch
    /// `after_field_gained` rewards (Issue #1015: A020/A105).
    pub fn plow_up_to_fields_with_rewards(
        &mut self,
        player_id: usize,
        max_fields: u32,
        source: crate::field_sow_special_ops::FieldGainSource,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(
            crate::field_sow_special_ops::plow_up_to_fields_with_rewards(
                player, max_fields, source,
            ),
        )
    }

    /// Resolve an active worker-space bonus plow rule (e.g. C020 Mole Plow on
    /// Farmland / Cultivation) for `player_id`.
    pub fn apply_worker_space_bonus_plow(
        &mut self,
        player_id: usize,
        space: Space,
        card_id: &str,
        accept: bool,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::apply_worker_space_bonus_plow(player, space, card_id, accept)
    }

    /// Apply active worker-space resource bonus rules (e.g. D141 Seed Seller on
    /// `Space::GrainSeeds`) for `player_id`.
    pub fn apply_worker_space_resource_bonuses(
        &mut self,
        player_id: usize,
        space: Space,
    ) -> Result<BTreeMap<Good, u32>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::field_sow_special_ops::apply_worker_space_resource_bonuses(player, space))
    }

    /// Resolve an eligible animal-accommodation plow rule (e.g. A017 Reclamation Plow)
    /// for `player_id`.
    pub fn resolve_animal_accommodation_plow(
        &mut self,
        player_id: usize,
        ctx: crate::field_sow_special_ops::AnimalAccommodationContext,
        card_id: &str,
        accept: bool,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::resolve_animal_accommodation_plow(
            player, ctx, card_id, accept,
        )
    }

    /// Enqueue legal post-minor-improvement paid-plow offers (e.g. E018 Seed Almanac)
    /// on `player_id` after playing `played_minor_card_id`.
    pub fn enqueue_post_minor_paid_plow_offers(
        &mut self,
        player_id: usize,
        played_minor_card_id: &str,
        from_hand: bool,
    ) -> Result<usize> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(
            crate::field_sow_special_ops::enqueue_post_minor_paid_plow_offers(
                player,
                played_minor_card_id,
                from_hand,
            ),
        )
    }

    /// Resolve the next queued post-minor-improvement paid-plow offer on `player_id`.
    pub fn resolve_next_paid_plow_offer(
        &mut self,
        player_id: usize,
        decision: crate::field_sow_special_ops::PaidPlowDecision,
    ) -> Result<crate::field_sow_special_ops::PaidPlowOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::resolve_next_paid_plow_offer(player, decision)
    }

    pub(crate) fn dispatch_room_build_rewards(
        &mut self,
        actor: usize,
        previous: &Player,
    ) -> Result<()> {
        crate::card_events::dispatch_room_build_rewards(
            &self.card_set,
            actor,
            previous,
            &mut self.public.players,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

    /// Apply post-placement card rewards identically in committed moves and
    /// harvest previews, before the space becomes occupied.
    ///
    /// All three triggers go through the phase dispatcher rather than the legacy
    /// `cards::*` hooks, so the event budget and per-card use limits apply on
    /// the production path too. The legacy functions stay for the equivalence
    /// tests: #266 requires staged migration, so the old path is kept as the
    /// differential reference rather than deleted.
    ///
    /// Returns the ChainStep where a pause occurred (if any) so the caller can
    /// record the correct resume position (Issue #268 P1-3).
    ///
    /// When `allow_pause` is false (one-shot `apply` API), ChooseTriggerOrder
    /// pauses are disabled in the post-work chain so the one-shot path never
    /// encounters a pause it cannot represent. When `allow_pause` is true
    /// (`apply_with_plans`), pauses are enabled and propagated to the engine
    /// for the full resume contract.
    pub(crate) fn apply_post_work_card_effects(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
        mode: PostWorkMode<'_>,
        // t_128d1f02: PRE-action public accumulation snapshots, taken by
        // the caller on the pre-action `self` clone (this method runs on
        // the post-action `next` copy). Accumulation spaces pay out
        // everything they hold, so a space's pre-count equals the amount
        // the action took from it and the tier cards can compare against
        // it without a per-action goods ledger.
        previous_accumulations: &std::collections::BTreeMap<Space, u32>,
        previous_animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    ) -> std::result::Result<(Transition, Option<crate::pending::ChainStep>), String> {
        let (allow_pause, fireplace_choice, mut site_manager_choice, mut selected_plow) = match mode
        {
            PostWorkMode::Commit(allow_pause) => (allow_pause, None, None, None),
            PostWorkMode::HarvestPreview {
                fireplace_choice,
                site_manager_choice,
                paid_plow,
            } => (false, fireplace_choice, site_manager_choice, paid_plow),
        };
        // No cards means no card effects; skip the dispatch entirely so the
        // cardless hot path keeps its Step 2 cost.
        if !self.card_set.enabled()
            && fireplace_choice.is_none()
            && site_manager_choice.is_none()
            && selected_plow.is_none()
        {
            return Ok((Transition::Completed, None));
        }
        self.dispatch_room_build_rewards(player, previous)?;
        // Immediate purchases and optional renovations from newly played cards
        // run before the remaining post-work effects.
        // Optional `operation: renovate` on a card played by this action
        // (e.g., A013 Renovation Company) and post-play improvement choices
        // (e.g., E122 Cottar). Runs BEFORE `AfterClayConstruction` so
        // confirming the renovation lets `renovation_qualifies` see
        // `previous.house != player.house` and fire all `AfterRenovation*`
        // triggers (D081, B016, B134, A120, etc.).
        let mut preview_fireplaces = None;
        let mut preview_site_manager_baked = false;
        if previous.played_cards.len() < self.public.players[player].played_cards.len() {
            let prev_len = previous.played_cards.len();
            let played = self.public.players[player].played_cards.clone();
            let played_minor_improvement = played.iter().skip(prev_len).any(|card_id| {
                self.card_set
                    .definition(card_id)
                    .is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement)
            });
            'new_cards: for (card_index, card_id) in played.iter().enumerate() {
                let Some(card) = self.card_set.definition(card_id) else {
                    continue;
                };
                for (effect_index, effect) in card.effects.iter().enumerate() {
                    // Cards already in play before this action: check for
                    // AfterImprovementChooseGain (E122 Cottar) when a minor
                    // improvement was just played.
                    if card_index < prev_len {
                        if played_minor_improvement {
                            if let crate::cards::CardEffect::AfterImprovementChooseGain {
                                options,
                            } = effect
                            {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::ChooseGain {
                                        source_card: card_id.clone(),
                                        options: options
                                            .iter()
                                            .map(|&(good, amount)| crate::pending::GainOption {
                                                good,
                                                amount,
                                            })
                                            .collect(),
                                    },
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "Interrupt",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                    }
                    // Newly played cards in this action: check for OnPlayFurrows,
                    // OnPlayBuildFireplace (A139 Hollow Warden), the D095 Site
                    // Manager purchase and OnPlayRenovate (A013, etc.).
                    else {
                        if matches!(effect, crate::cards::CardEffect::OnPlayFurrows)
                            && crate::on_play_real_actions::is_furrows(card)
                        {
                            let options = crate::on_play_real_actions::furrows_sow_options(
                                &self.public.players[player],
                            );
                            if !options.is_empty() {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::FurrowsSow { options },
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        if card_id == "D095"
                            && matches!(effect, crate::cards::CardEffect::OnPlaySiteManagerPurchase)
                        {
                            let options = self.site_manager_options(player)?;
                            if !options.is_empty() {
                                if matches!(mode, PostWorkMode::HarvestPreview { .. }) {
                                    let (index, baking) =
                                        site_manager_choice.take().unwrap_or((0, &[]));
                                    self.resolve_site_manager_purchase(
                                        player, &options, index, baking,
                                    )?;
                                    preview_site_manager_baked = !baking.is_empty();
                                    break 'new_cards;
                                } else {
                                    let decision = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::SiteManagerPurchase {
                                            options,
                                        },
                                        String::new(),
                                        serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        }),
                                    );
                                    return Ok((
                                        Transition::Paused(Box::new(decision)),
                                        Some(crate::pending::ChainStep::AfterCardPlay),
                                    ));
                                }
                            }
                        }
                        if matches!(effect, crate::cards::CardEffect::OnPlayBuildFireplace) {
                            let available_improvements = self.payable_fireplace_options(player)?;
                            if card_id == "A139" && fireplace_choice.is_some() {
                                preview_fireplaces = Some(available_improvements);
                                break 'new_cards;
                            }
                            if !available_improvements.is_empty() {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::ImprovementAction {
                                        source_card: card_id.clone(),
                                        available_improvements,
                                        trigger_space: action.space,
                                        must_spend_stone: false,
                                    },
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        // E138 Livestock Expert: mandatory species choice on the
                        // play turn when the round bound holds and the owner
                        // already keeps animals. Queued here (post-work) because
                        // the play executor cannot pause (Issue #268); the
                        // specific scan resumes in `resume_post_work`.
                        if let crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost {
                            max_round,
                        } = effect
                        {
                            if let Some(mut decision) =
                                crate::card_events::build_choose_animal_double_decision(
                                    &self.public.players[player],
                                    player,
                                    card_id,
                                    self.public.round,
                                    *max_round,
                                )
                            {
                                // `commit_pause_decision` derives the resume
                                // position from these context fields; without
                                // them the post-work resume scan would re-queue
                                // the same choice after resolution.
                                decision.context = serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                });
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        if let crate::cards::CardEffect::OnPlayRenovate {
                            cost,
                            optional: true,
                            target_house,
                        } = effect
                        {
                            if let Some(kind) = crate::engine::renovation_offer(
                                &self.public.players[player],
                                &self.card_set,
                                card_id,
                                *cost,
                                *target_house,
                            ) {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    kind,
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                    }
                }
            }
        }
        if site_manager_choice.is_some() {
            return Err("this work did not grant the Site Manager purchase".into());
        }
        if let Some(choice) = fireplace_choice {
            let options =
                preview_fireplaces.ok_or("this work did not grant the Hollow Warden purchase")?;
            self.buy_offered_major_improvement(player, &options, choice, false)?;
        }
        let mut after = None;
        while let Some((pos, mut decision)) = crate::field_sow_special_ops::after_minor_plow_offer(
            &self.card_set,
            previous,
            &self.public.players[player],
            action.space,
            &action.detail,
            after,
        ) {
            if matches!(mode, PostWorkMode::Commit(_)) {
                return Ok((
                    Transition::Paused(Box::new(decision)),
                    Some(crate::pending::ChainStep::AfterMinorFromHand),
                ));
            }
            // D002/D003 and their pass-left have already been projected. Use
            // the regular field/payment resolver (also pays other observers)
            // before projecting the rest of the worker's effects.
            if self.pending.is_some() {
                return Err("another decision is pending".into());
            }
            let resolution = if matches!(&decision.kind,
                crate::pending::PendingKind::PlowFields {source_card, ..} if source_card == "E018"
            ) && selected_plow.is_some()
            {
                crate::pending::PendingResolution::PlowFields {
                    site_indices: selected_plow.take().unwrap_or_default().to_vec(),
                }
            } else {
                decision
                    .kind
                    .default_resolution()
                    .ok_or("preview needs a plow choice")?
            };
            decision.state_hash_before = self.state_hash();
            self.pending = Some(decision);
            self.resolve_pending_and_resume(resolution)?;
            after = Some(pos);
        }
        if selected_plow.is_some() {
            return Err("this work did not grant the paid plow".into());
        }
        if let Some(decision) = self.pending.take() {
            return Ok((
                Transition::Paused(Box::new(decision)),
                Some(crate::pending::ChainStep::AfterCardPlay),
            ));
        }
        // Bake trigger: only when this action actually baked bread, matching
        // cards::after_harvest_baking's own gate (round >= 2, harvest round).
        if preview_site_manager_baked || is_bake_bread_detail(&action.detail) {
            let result = crate::card_events::dispatch_after_harvest_bake_with_accumulations(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterHarvestBake)));
            }
            let result = crate::card_events::dispatch_after_bake_bread(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause,
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterBakeBread)));
            }
        }
        // Clay-construction trigger: `previous` is the pre-action player, so a
        // longer improvements list means this action bought one.
        let bought = if previous.improvements.len() < self.public.players[player].improvements.len()
        {
            self.public.players[player].improvements.last().copied()
        } else {
            None
        };
        let result = crate::card_events::dispatch_after_clay_construction_with_accumulations(
            &self.card_set,
            player,
            previous,
            bought,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
        )?;
        if let Transition::Paused(_) = result {
            return Ok((
                result,
                Some(crate::pending::ChainStep::AfterClayConstruction),
            ));
        }
        // Worker trigger: AfterWorkerGain and AfterWorkerGainIfUsed, in the
        // active player's played_cards order.
        let worker_detail = if matches!(
            action.space,
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
                | Space::FarmExpansion
        ) {
            Some(action.detail.clone())
        } else {
            action.day_laborer_gain().map(Detail::DayLaborerGain)
        };
        let previous_family = self.public.players[player].family;
        let result =
            crate::card_events::dispatch_after_worker_with_board_context_and_accumulations(
                &self.card_set,
                player,
                action.space,
                worker_detail,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                self.public.start_player,
                &self.public.used,
                &self.public.used_by_player,
                self.config.players,
                self.config.additional_action_space_enabled,
                &mut self.public.accumulations,
                &self.public.animal_accumulations,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
                &mut self.public.well_food_schedule,
                Some(previous.clone()),
                // t_128d1f02 pre-placement snapshots: the caller passes the
                // PRE-action public accumulations (this method runs on the
                // post-action clone), so the accumulation-count tier cards
                // (A103/A107/A146/B162/D140/D143/D146/E055) can compare what was
                // standing before the action took it. The worker ordinal is the
                // just-placed worker's position among this player's workers this
                // round. This dispatch precedes `commit_worker_placement`.
                Some(previous_accumulations),
                Some(previous_animal_accumulations),
                self.public.workers_placed[player] + 1,
                action_accommodated_all_accumulated_animals(action),
                self.public.revealed.clone(),
            )?;
        crate::card_events::settle_family_growth(self, player, previous_family)?;
        if let Transition::Paused(_) = result {
            return Ok((result, Some(crate::pending::ChainStep::AfterWorker)));
        }
        // D165 猪追い (Pig Stalker): when the owner uses an animal accumulation
        // space and occupies an immediately above/below space on the 2016 Revised
        // board, grant `amount` of `animal` (1 boar; at most once per use).
        {
            let triggers: Vec<(crate::model::Animal, u32)> = self.public.players[player]
                .played_cards
                .iter()
                .filter_map(|id| self.card_set.definition(id))
                .flat_map(|card| card.effects.iter())
                .filter_map(|eff| match eff {
                    crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain {
                        animal,
                        amount,
                    } => Some((*animal, *amount)),
                    _ => None,
                })
                .collect();
            if !triggers.is_empty() {
                let revealed_spaces: Vec<Space> = self
                    .public
                    .revealed
                    .iter()
                    .copied()
                    .map(|rc| match rc {
                        RoundCard::MajorImprovement => Space::MajorImprovement,
                        RoundCard::Fencing => Space::Fencing,
                        RoundCard::GrainUtilization => Space::GrainUtilization,
                        RoundCard::SheepMarket => Space::SheepMarket,
                        RoundCard::FamilyGrowthWithRoom => Space::FamilyGrowthWithRoom,
                        RoundCard::HouseRedevelopment => Space::HouseRedevelopment,
                        RoundCard::WesternQuarry => Space::WesternQuarry,
                        RoundCard::VegetableSeeds => Space::VegetableSeeds,
                        RoundCard::PigMarket => Space::PigMarket,
                        RoundCard::CattleMarket => Space::CattleMarket,
                        RoundCard::EasternQuarry => Space::EasternQuarry,
                        RoundCard::FamilyGrowthNoRoom => Space::FamilyGrowthNoRoom,
                        RoundCard::Cultivation => Space::Cultivation,
                        RoundCard::FarmRedevelopment => Space::FarmRedevelopment,
                    })
                    .collect();
                let layout = crate::harvest_window_and_adjacency::BoardLayout::revised_2016(
                    self.config.players,
                    &revealed_spaces,
                );
                if layout.d165_pig_stalker_triggers(
                    &self.public,
                    player,
                    action.space,
                    crate::harvest_window_and_adjacency::AdjacencyAxis::AboveOrBelow,
                ) {
                    for (animal, amount) in triggers {
                        let plan = crate::card_events::auto_animal_plan(
                            &self.public.players[player],
                            animal,
                            amount,
                        );
                        crate::engine::place_animals(
                            &mut self.public.players[player],
                            &plan,
                            amount,
                            &self.card_set.definitions,
                        )
                        .map_err(|e| format!("pig stalker placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut self.public.players[player],
                        )?;
                    }
                }
            }
        }
        if let PostWorkMode::Commit(order_is_interactive) = mode {
            if let Some(mut offer) = self.stock_protector_offer(player, action.space, false) {
                if !order_is_interactive {
                    // This offer follows the entire After phase. Preserve the
                    // mode of that phase even when none of its effects paused.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
        }
        Ok((Transition::Completed, None))
    }

    pub(crate) fn stock_protector_offer(
        &self,
        player: usize,
        space: Space,
        placement_already_applied: bool,
    ) -> Option<crate::pending::PendingDecision> {
        let placed = self.public.workers_placed[player];
        if stock_protector_income(
            &self.card_set.definitions,
            &self.public.players[player],
            space,
        ) == 0
            || placed + u8::from(!placement_already_applied) >= self.public.work_quota[player]
        {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B094".into(),
                payload: serde_json::json!({"type":"b094_followup"}),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }

    /// Spaces that exist on the board for the current mode/round, before the
    /// unused/extra-exclusivity and per-space rule filters are applied.
    fn space_pool(&self) -> Vec<Space> {
        let players = self.config.players;
        let mut list = Space::regular_for(players);
        if self.card_set.enabled() {
            list.push(Space::Lessons);
            if players >= 3 {
                list.push(Space::ExtraLessons);
            }
        }
        list.extend(self.public.revealed.iter().copied().map(Space::from));
        if self.config.additional_action_space_enabled {
            list.extend(Space::extra_for(players));
        }
        list
    }

    /// Structurally available spaces: revealed, unused, and not blocked by the
    /// mutually exclusive extra-space rule. This deliberately ignores whether a
    /// candidate generator can produce a detail, so the rule engine accepts
    /// every legal detail, including ones the default policies would never
    /// propose. Detail-level legality is enforced by `execute_work` and the
    /// final `validate` invariant check in the transactional apply path.
    pub fn available_spaces(&self) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        self.available_spaces_for_resume()
    }

    /// Same space filter as [`Self::available_spaces`] but WITHOUT the
    /// `pending.is_some()` short-circuit. The resume legality re-check runs
    /// while the decision is still stored, so it needs the revealed/unused/
    /// mutual-exclusion filter on its own (Issue #268 R2-P1-1).
    pub(crate) fn available_spaces_for_resume(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let players = self.config.players;
        let mut list = self.space_pool();
        list.retain(|&s| {
            !self.public.used.contains(&s)
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
        });
        list
    }

    /// Candidate-narrowed listing used by AI policies. It is a subset of
    /// `available_spaces` and must not be used to define legal action sets.
    pub fn legal_spaces(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[self.public.active_player],
            &self.public,
            None,
        );
        let me = payer.as_ref();
        let players = self.config.players;
        let mut list = self.available_spaces();
        let hand = &self.cards.hands[self.public.active_player];
        let own_cards = hand
            .iter()
            .filter_map(|id| self.card_set.definition(id))
            .collect::<Vec<_>>();
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        let play_context =
            crate::cards::CardPlayContext::for_seat(&self.public, self.public.active_player);
        let minor_affordable = |payer: &Player| {
            own_cards.iter().any(|c| {
                c.kind == crate::cards::CardKind::MinorImprovement
                    && crate::cards::can_play_in_context(&self.card_set, c, payer, play_context, 0)
                    && self.engine_card_prereqs_met(c, self.public.active_player)
            })
        };
        let round_space_payer = |space| {
            placement_payer(
                &self.card_set.definitions,
                &self.public.players[self.public.active_player],
                &self.public,
                Some(space),
            )
        };
        // Check for A025 (Bassinet) and A026 (Sleeping Corner) passive effects.
        let has_bassinet = self.player_has_passive(
            self.public.active_player,
            crate::cards::PassiveRule::BassinetFirstOccupied,
        );
        // A025 Bassinet: at most one space per round — the first
        // non-accumulating space used CHRONOLOGICALLY this work phase, while
        // it is occupied by exactly one person. The owner may enter that space
        // even though it is already used.
        let bassinet_target = if has_bassinet && !me.bassinet_first_occupied_used {
            self.bassinet_first_shared_space(self.public.active_player)
        } else {
            None
        };
        // A026 Sleeping Corner: the "Wish for Children" space —
        // FamilyGrowthWithRoom (Basic Wish for Children, room required) only.
        // "Urgent Wish for Children" / ModestFamilyGrowth is a different action
        // space and is not covered by 「子供がほしい」. The single occupant must
        // be ANOTHER player (occupied_by_others: true) — re-entering a space
        // the owner's own worker occupies is the base rule's double use.
        let sleeping_target = me.has_sleeping_corner
            && self
                .public
                .space_occupants
                .get(&Space::FamilyGrowthWithRoom)
                .copied()
                .unwrap_or(0)
                == 1
            && self
                .public
                .space_occupant_owner
                .get(&Space::FamilyGrowthWithRoom)
                .copied()
                != Some(self.public.active_player);
        let sleeping_target = sleeping_target.then_some(Space::FamilyGrowthWithRoom);
        // C129 二人目の配偶者 (Second Spouse): the owner may enter the Urgent
        // Wish for Children space (FamilyGrowthNoRoom, rounds 12-13) when it
        // is occupied by exactly one other player's first person of the round
        // and the owner has no person there.
        let c129_target = self
            .c129_can_share_urgent_wish(self.public.active_player)
            .then_some(Space::FamilyGrowthNoRoom);
        // Already-used spaces this player may still enter this round via
        // A025/A026/C129.
        for target in [bassinet_target, sleeping_target, c129_target]
            .into_iter()
            .flatten()
        {
            if !list.contains(&target) {
                list.push(target);
            }
        }
        // B151 小百姓: every USED space except the Meeting Place is enterable
        // while the owner lives in a 2-room wooden house — add them back so
        // the AI candidates see them (the apply gate accepts them through
        // `passive_shared_space_allowed`).
        let little_peasant_open = self.little_peasant_active(self.public.active_player);
        if little_peasant_open {
            for s in self.space_pool() {
                if s != Space::MeetingPlace
                    && self.public.used.contains(&s)
                    && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                    && !list.contains(&s)
                {
                    list.push(s);
                }
            }
        }
        // Occupation ignore (A028/B158/E021/E150/A114/etc.): add spaces that are
        // enterable via passive occupation-ignore rules.
        for s in self.space_pool() {
            if self.public.used.contains(&s)
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                && self.occupancy_ignore_allowed(self.public.active_player, s)
                && !list.contains(&s)
            {
                list.push(s);
            }
        }
        list.retain(|&s| {
            let occupied = self.public.space_occupants.get(&s).copied().unwrap_or(0);
            let is_accumulating = s.accumulation_for(players).is_some();
            // A025 Bassinet: only the first qualifying space is enterable.
            let bassinet_allows = Some(s) == bassinet_target && !is_accumulating && occupied == 1;
            // A026 Sleeping Corner: the Wish-for-Children space with one occupant.
            let sleeping_corner_allows = Some(s) == sleeping_target && occupied == 1;
            // C129 Second Spouse: Urgent Wish for Children shared with another
            // player's first person of the round, rounds 12-13.
            let c129_allows = Some(s) == c129_target;
            // B151 小百姓: any used space except the Meeting Place.
            let little_peasant_allows = little_peasant_open && s != Space::MeetingPlace;
            let occ_ignore_allows = self.occupancy_ignore_allowed(self.public.active_player, s);
            if (self.public.used.contains(&s)
                && !bassinet_allows
                && !sleeping_corner_allows
                && !c129_allows
                && !little_peasant_allows
                && !occ_ignore_allows)
                || s.additional_for(players) && group_occupied(&self.public.used, players)
            {
                return false;
            }
            match s {
                Space::Farmland => available_field(me),
                Space::FarmExpansion => {
                    can_build(me)
                        || affordable_room_bundle(me, 0, Some(self.public.round)).is_some()
                }
                Space::Fencing => {
                    checked_placement_payer(&self.card_set.definitions, me, &self.public, Some(s))
                        .is_some_and(|payer| can_fence(&payer))
                }
                Space::GrainUtilization => {
                    let payer = round_space_payer(s);
                    can_sow(&payer)
                        || can_bake(&payer)
                        || self.can_unlock_bake_before_work(self.public.active_player)
                }
                Space::MajorImprovement => {
                    let payer = round_space_payer(s);
                    can_buy(
                        &self.card_set.definitions,
                        &payer,
                        &self.public.improvement_market,
                    ) || minor_affordable(&payer)
                }
                Space::Lessons => own_cards.iter().any(|c| {
                    c.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play_in_context(
                            &self.card_set,
                            c,
                            me,
                            play_context,
                            u32::from(occupations > 0),
                        )
                }),
                Space::ExtraLessons => {
                    let fee = if players == 3 || occupations >= 2 {
                        2
                    } else {
                        1
                    };
                    own_cards.iter().any(|c| {
                        c.kind == crate::cards::CardKind::Occupation
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                c,
                                me,
                                play_context,
                                fee,
                            )
                    })
                }
                Space::FamilyGrowthWithRoom => {
                    crate::persistent_effects::can_grow_family_with_room(me, self.public.round)
                }
                Space::FamilyGrowthNoRoom => {
                    me.family < 5
                        && !crate::persistent_effects::is_action_prohibited(
                            me,
                            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
                        )
                }
                Space::ModestFamilyGrowth => {
                    self.public.round >= 5
                        && crate::persistent_effects::can_grow_family_with_room(
                            me,
                            self.public.round,
                        )
                }
                Space::Cultivation => available_field(me) || can_sow(&round_space_payer(s)),
                Space::HouseRedevelopment | Space::FarmRedevelopment => {
                    let payer = placement_payer(
                        &self.card_set.definitions,
                        &self.public.players[self.public.active_player],
                        &self.public,
                        Some(s),
                    );
                    can_renovate(&payer)
                }
                _ => true,
            }
        });
        list
    }

    /// A025 Bassinet: the single space this player may enter this round —
    /// the first non-accumulating space used CHRONOLOGICALLY in the work
    /// phase (recorded in [`PublicState::first_non_accum_space_used`]), while
    /// it is occupied by exactly one person. Returns `None` when the player
    /// has no Bassinet, already used the ability this round, no
    /// non-accumulating space has been used yet, or that space no longer
    /// holds exactly one person (a later-used space can never qualify: only
    /// the first one is covered).
    fn bassinet_first_shared_space(&self, player: usize) -> Option<Space> {
        let me = &self.public.players[player];
        let has_bassinet = me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::BassinetFirstOccupied
                        }
                    )
                })
            })
        });
        if !has_bassinet || me.bassinet_first_occupied_used {
            return None;
        }
        let first = self.public.first_non_accum_space_used?;
        // Defensive: the recorder only stores non-accumulating spaces, but a
        // hand-built state (or an old save migrated by `serde(default)`) must
        // never turn an accumulating space into a share target.
        if first.accumulation_for(self.config.players).is_some() {
            return None;
        }
        // The occupant must be ANOTHER player: the Bassinet covers a space
        // "occupied by exactly one other player"; the owner's own first
        // placement can never qualify (official text: 他のプレイヤーが1人で
        // 使っている場合).
        if self
            .public
            .space_occupant_owner
            .get(&first)
            .copied()
            .is_some_and(|owner| owner == player)
        {
            return None;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&first)
            .copied()
            .unwrap_or(0);
        (occupied == 1).then_some(first)
    }

    fn engine_card_prereqs_met(&self, card: &crate::cards::CardDefinition, player: usize) -> bool {
        for effect in &card.effects {
            match effect {
                crate::cards::CardEffect::Prerequisite {
                    rule: crate::cards::CardRequirement::WorkerOnSpace(space),
                } => {
                    if !crate::pass_left_special_ops::has_worker_on_space(
                        &self.public.used_by_player,
                        player,
                        *space,
                    ) {
                        return false;
                    }
                }
                crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                    count,
                } if crate::pass_left_special_ops::distinct_building_resource_types(
                    &self.public.accumulations,
                    self.public.players.len(),
                ) < usize::from(*count) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        true
    }

    fn apply_post_play_engine_effects(&mut self, player: usize, card_id: &str) -> Result<()> {
        let Some(card) = self.card_set.definition(card_id).cloned() else {
            return Ok(());
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::WorkerOnSpace(space),
            } = effect
            {
                if !crate::pass_left_special_ops::has_worker_on_space(
                    &self.public.used_by_player,
                    player,
                    *space,
                ) {
                    return Err("worker must be on required action space".into());
                }
            }
        }
        for effect in &card.effects {
            if let crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { space } = effect {
                // Returning a person must also release the occupancy count,
                // first-owner index and active placement record, not just
                // the used-space sets and the player's worker counter.
                crate::worker_relocation::retrieve_worker_mid_round(
                    &mut self.public,
                    player,
                    *space,
                    crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                )?;
            }
        }
        Ok(())
    }

    /// Whether `player` holds a played card granting `rule` (A025 Bassinet).
    fn player_has_passive(&self, player: usize, rule: crate::cards::PassiveRule) -> bool {
        self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive { rule: r } if *r == rule
                    )
                })
            })
        })
    }

    /// A025 Bassinet bookkeeping shared by EVERY worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`): if
    /// this placement enters an already-used space through the Bassinet
    /// exception, consume the once-per-round ability. Must run BEFORE
    // [`Self::commit_worker_placement`] increments the occupant count — the
    /// exception requires exactly one occupant BEFORE the sharer arrives.
    pub(crate) fn consume_bassinet_share(&mut self, player: usize, space: Space) {
        if self.public.players[player].bassinet_first_occupied_used {
            return;
        }
        if !self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied) {
            return;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 || space.accumulation_for(self.config.players).is_some() {
            return;
        }
        if Some(space) != self.bassinet_first_shared_space(player) {
            return;
        }
        self.public.players[player].bassinet_first_occupied_used = true;
    }

    /// Space/worker bookkeeping shared by every worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`) so the
    /// round's chronological first-non-accumulating-space record (A025), the
    /// occupant count (A025/A026) and the used set can never drift between
    /// paths.
    pub(crate) fn commit_worker_placement(&mut self, player: usize, space: Space) {
        if self.public.first_non_accum_space_used.is_none()
            && space.accumulation_for(self.config.players).is_none()
        {
            self.public.first_non_accum_space_used = Some(space);
        }
        self.public.used.insert(space);
        if space == Space::FamilyGrowthNoRoom
            && self.public.workers_placed[player] == 0
            && !self.public.space_occupants.contains_key(&space)
            && self.card_set.definition("C129").is_some()
        {
            self.public.c129_urgent_wish_first_worker = Some(player);
        }
        if self.public.used_by_player.len() <= player {
            self.public
                .used_by_player
                .resize_with(player + 1, BTreeSet::new);
        }
        self.public.used_by_player[player].insert(space);
        // A161 checks whether THIS card owner, rather than any opponent, has
        // already used a same-good accumulation space in the current work
        // phase. Keep the history only while that effect is relevant so
        // cardless/other-card state hashes remain byte-identical. On the
        // placement where A161 is first played, seed the history from the
        // already-recorded first owners before adding this current space.
        let tracks_work_phase_spaces = self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                    )
                })
            })
        });
        if tracks_work_phase_spaces {
            let prior_spaces = self
                .public
                .space_occupant_owner
                .iter()
                .filter_map(|(used_space, owner)| (*owner == player).then_some(*used_space))
                .collect::<Vec<_>>();
            let player_state = &mut self.public.players[player];
            player_state.work_phase_used_spaces.extend(prior_spaces);
            player_state.work_phase_used_spaces.insert(space);
        }
        // First-occupant identity (A025/A026): the sharer must be a different
        // player, so record WHO placed first. Kept when later placements land
        // (`or_insert`), cleared with the counts at round start.
        self.public
            .space_occupant_owner
            .entry(space)
            .or_insert(player);
        *self.public.space_occupants.entry(space).or_default() += 1;
        self.public.workers_placed[player] += 1;
        self.public
            .round_placement_history
            .record_placement(player, space);
        let allow_co_occupancy = self.public.space_occupancy_ledger.is_occupied(space);
        let _ = self.public.space_occupancy_ledger.place_worker(
            space,
            player,
            crate::worker_placement_ops::WorkerTokenKind::RegularFamily,
            allow_co_occupancy,
        );
    }

    pub(crate) fn occupancy_ignore_allowed(&self, player: usize, space: Space) -> bool {
        use crate::cards::PassiveRule;
        let ledger = &self.public.space_occupancy_ledger;
        let occupants = ledger.occupants_of(space);
        if occupants.is_empty() {
            return false;
        }
        let others_only = occupants.iter().all(|tok| tok.player != player);
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationLessons)
            && matches!(space, Space::Lessons | Space::ExtraLessons)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationNeighborRound13)
            && self.public.revealed.get(12).copied().map(Space::from) == Some(space)
            && self.config.players >= 3
            && occupants.iter().all(|tok| {
                tok.player != player
                    && (tok.player == (player + 1) % self.config.players
                        || tok.player == (player + self.config.players - 1) % self.config.players)
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationUrgentWishFirstPerson)
            && space == Space::FamilyGrowthNoRoom
            && occupants.iter().all(|tok| {
                tok.player != player
                    && self
                        .public
                        .round_placement_history
                        .player_nth_placement(tok.player, 1)
                        .is_some_and(|rec| rec.space == space)
                    && self
                        .public
                        .round_placement_history
                        .player_records(tok.player)
                        .filter(|rec| rec.space == space)
                        .count()
                        == 1
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationWishForChildren)
            && crate::worker_placement_ops::e021_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9,
        ) && (1..=9).contains(&self.public.round)
            && space.accumulation_for(self.config.players).is_none()
            && ledger
                .occupants_of(Space::DayLaborer)
                .iter()
                .any(|tok| tok.player == player)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationStoneAndBuildingResource,
        ) && crate::worker_placement_ops::e150_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        false
    }

    /// Record returning-home round ledger facts for a committed work-phase action:
    /// worker placement origin, any newborns born on `space`, positive work-phase
    /// supply gains, and the play round for newly played cards (Issues #633 & #685).
    pub(crate) fn record_work_phase_commit(
        &mut self,
        player: usize,
        space: Space,
        previous_player: &Player,
    ) {
        let ordinal = self.public.workers_placed[player];
        let players = self.config.players;
        let card_mode = self.card_set.enabled();
        self.public
            .returning_home
            .record_worker_placement(player, space, ordinal, players, card_mode);
        let newborn_delta = self.public.players[player]
            .newborns
            .saturating_sub(previous_player.newborns);
        for _ in 0..newborn_delta {
            self.public
                .returning_home
                .record_newborn_placement(player, space);
        }
        let after_player = self.public.players[player].clone();
        self.public
            .returning_home
            .record_supply_delta(player, previous_player, &after_player);
        let round = self.public.round;
        let p = &mut self.public.players[player];
        for card_id in &p.played_cards {
            p.card_play_rounds.entry(card_id.clone()).or_insert(round);
        }
    }

    /// Execute the ordered pre-harvest returning-home stages (`ReturningHomeStart` ->
    /// `WorkerReturning` + real worker-return boundary -> `DuringReturningHome` ->
    /// `AfterReturningHome`). Idempotent per round via `completed_stages`.
    ///
    /// A stage that pauses for a player decision makes this return `Err`: the
    /// current call sites (commit path, previews, harvest resume) cannot yet
    /// route a `Continuation::ReturningHome` pause back into the remaining
    /// pipeline, so failing loudly is safer than marking stages complete or
    /// skipping the harvest. Unreachable today (no card wires effects yet);
    /// when card wiring lands, resume chaining must be implemented here.
    pub fn run_pre_harvest_returning_home_stages(&mut self) -> Result<()> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        let stages = [
            ReturningHomeStage::ReturningHomeStart,
            ReturningHomeStage::WorkerReturning,
            ReturningHomeStage::DuringReturningHome,
            ReturningHomeStage::AfterReturningHome,
        ];
        for stage in stages {
            if self.public.returning_home.is_stage_completed(stage) {
                continue;
            }
            let transition = execute_returning_home_queue(self, stage, Vec::new())?;
            if let Transition::Paused(_) = transition {
                return Err(format!(
                    "returning-home stage {stage:?} paused for a decision; paused returning-home decisions are not yet wired into this path"
                ));
            }
            if stage == ReturningHomeStage::WorkerReturning {
                self.public.returning_home.workers_returned = true;
            }
        }
        Ok(())
    }

    /// Execute the post-harvest `RoundEnd` stage. Idempotent per round.
    ///
    /// Returns `Err` if the stage pauses for a player decision; see
    /// [`Self::run_pre_harvest_returning_home_stages`] for why.
    pub fn run_post_harvest_round_end_stage(&mut self) -> Result<()> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        if !self
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd)
        {
            let transition =
                execute_returning_home_queue(self, ReturningHomeStage::RoundEnd, Vec::new())?;
            if let Transition::Paused(_) = transition {
                return Err(
                    "round-end stage paused for a decision; paused returning-home decisions are not yet wired into this path".to_string(),
                );
            }
        }
        Ok(())
    }

    fn c129_can_share_urgent_wish(&self, player: usize) -> bool {
        let space = Space::FamilyGrowthNoRoom;
        // Occupancy must be exactly one person by BOTH occupancy records: the
        // legacy per-space count map and the shared SpaceOccupancyLedger
        // (issue #1597's common placement base). Real placements update the
        // two together in `commit_worker_placement`, so taking the larger
        // count is a no-op there; it only closes the gap for states where one
        // record carries a co-occupant the other has not replayed (for
        // example a second person of the round recorded only in the shared
        // ledger). Two or more occupants are not a single-occupant share.
        let occupants = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0)
            .max(
                u8::try_from(self.public.space_occupancy_ledger.occupants_of(space).len())
                    .unwrap_or(u8::MAX),
            );
        (12..=13).contains(&self.public.round)
            && occupants == 1
            && self
                .public
                .c129_urgent_wish_first_worker
                .is_some_and(|first| {
                    first != player && self.public.space_occupant_owner.get(&space) == Some(&first)
                })
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren,
            )
    }

    /// Whether `player` may place on an already-used `space` via A025 Bassinet
    /// (first non-accumulating single-occupant space, once per round) or A026
    /// Sleeping Corner (the Wish-for-Children space with one occupant).
    /// Shared by `legal_spaces`, the apply gate and `preview_harvest` so every
    /// entry point agrees.
    pub(crate) fn passive_shared_space_allowed(&self, player: usize, space: Space) -> bool {
        // B151 小百姓 (Little Peasant): every action space EXCEPT the Meeting
        // Place counts as unoccupied for the owner while they live in a
        // 2-room wooden house — no exactly-one-occupant condition (unlike
        // A025/A026 below). The additional-space mutual-exclusion rule stays
        // engine-level data and is enforced separately by every caller, so
        // it is not part of this gate.
        if space != Space::MeetingPlace && self.little_peasant_active(player) {
            return true;
        }
        if self.occupancy_ignore_allowed(player, space) {
            return true;
        }
        let me = &self.public.players[player];
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 {
            return false;
        }
        // The single occupant must be a DIFFERENT player: both official texts
        // cover a space "another player is using alone" (A025: 他のプレイヤー
        // が1人で使っている最初の累積でないアクションスペース, A026: 他のプレイ
        // ヤーの労働者がいる), and the base rule (2016 Lookout p.8) already
        // forbids using one space twice in a work phase. A re-entry by the
        // first occupant themselves is therefore never a share.
        if self.public.space_occupant_owner.get(&space).copied() == Some(player) {
            return false;
        }
        if me.has_sleeping_corner && space == Space::FamilyGrowthWithRoom {
            return true;
        }
        if space == Space::FamilyGrowthNoRoom && self.c129_can_share_urgent_wish(player) {
            return true;
        }
        self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied)
            && !me.bassinet_first_occupied_used
            && space.accumulation_for(self.config.players).is_none()
            && Some(space) == self.bassinet_first_shared_space(player)
    }

    /// B151 小百姓 (Little Peasant): true when `player` owns the card and
    /// lives in a 2-room wooden house — the live condition of the printed
    /// occupancy rule. The Meeting Place exception is checked by the callers.
    fn little_peasant_active(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.house == House::Wood
            && me.rooms() == 2
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
            )
    }

    /// Dispatch the after-sow trigger (`card_events::dispatch_after_sow_with_payload`)
    /// for the player who just resolved a Sow, recording the rich `SowPayload` on
    /// `Player::last_sow_payload`. Called by the engine's sow sites
    /// (GrainUtilization / Cultivation) right after `engine::sow` succeeded with
    /// at least one planting.
    pub(crate) fn dispatch_after_sow_with_payload(
        &mut self,
        player: usize,
        payload: crate::sow_hooks::SowPayload,
    ) -> Result<()> {
        crate::card_events::dispatch_after_sow_with_payload(
            &self.card_set,
            player,
            Some(&payload),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// C084 ライ麦飼料 family (A084/C084/D167) and B139 森林科学者: dispatch
    /// the round-end trigger for every player
    /// (`card_events::dispatch_round_end`). Called by `next_worker_or_round`
    /// after the harvest (if any) resolved and before the round counter
    /// advances; each card's own condition gates whether anything happens
    /// (the C084 family only on non-harvest rounds, B139 in every round's
    /// Return Home phase when no wood stands on the board). The live public
    /// accumulation ledger is threaded read-only for B139's board condition.
    pub fn dispatch_round_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_round_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.public.accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// Owner-specific end-of-work gains, also projected during harvest planning.
    pub(crate) fn dispatch_owner_work_phase_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_work_phase_owner_usage(
            &self.card_set,
            &mut self.public.players,
            &self.public.used_by_player,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

    /// B117 情報屋 / B160 飲み屋の亭主: dispatch the end-of-work-phase trigger
    /// for every player (`card_events::dispatch_work_phase_end`). Called by
    /// `next_worker_or_round` once the round's quota is filled, before the
    /// harvest begins.
    fn dispatch_work_phase_end(&mut self) -> Result<()> {
        self.dispatch_owner_work_phase_end()?;
        crate::card_events::dispatch_work_phase_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// One-shot transactional apply that CANNOT represent a card-effect
    /// interrupt.
    ///
    /// Contract (Issue #268 / R2-P0-2): if the action's post-work card chain
    /// would pause on an Interrupt-phase choice, the call returns a precise
    /// `Err` and the game state is left byte-for-byte unchanged (the pause is
    /// detected on a working clone before any commit). Callers that must
    /// support interrupts use [`Self::apply_with_plans`] and then
    /// `Game::resolve_pending_and_resume`.
    pub fn apply(&mut self, action: Action) -> Result<()> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_harvest_policy(action, &SimpleHarvestDetails)
    }

    /// Apply a worker action while exposing card and round-start decisions to
    /// the caller. Resolve a returned pause with `resolve_pending_and_resume`.
    pub fn apply_with_decisions(&mut self, action: Action) -> Result<Transition> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_plans(action, None, None, &SimpleHarvestDetails)
    }
    /// One-shot apply with an explicit harvest policy. Same interrupt contract
    /// as [`Self::apply`]: a pause is rejected with a precise `Err` and no
    /// state change.
    pub fn apply_with_harvest_policy(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<()> {
        self.apply_with_plans_impl(action.canonical_market_detail(), None, None, policy, false)
            .map(|_| ())
    }

    /// Web retains owner E102 offers at the new round without switching
    /// unrelated post-work decisions to a different execution mode.
    pub(crate) fn apply_web_round_boundary(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition> {
        self.apply_work_with_pause_options(
            action.canonical_market_detail(),
            None,
            None,
            policy,
            WorkResolution::LiveWebRoundBoundary,
        )
    }

    /// Read-only, transactional validation using the exact same engine path as
    /// `apply`. Human input and AI selections share this validator; it never
    /// modifies `self` and rejects illegal details before any state change.
    pub fn validate_action(&self, action: &Action) -> Result<()> {
        self.probe_action(action).map(|_| ())
    }

    /// The transition and its discarded projection let an interactive caller
    /// quote the resources actually held at the pause, not before the worker.
    pub(crate) fn probe_action(&self, action: &Action) -> Result<(Transition, Self)> {
        let mut projected = self.search_clone();
        let step = projected.apply_with_decisions(action.clone())?;
        Ok((step, projected))
    }

    /// Staged detail query for the active player. See [`DetailHints`].
    pub fn detail_hints(&self, space: Space) -> DetailHints {
        use crate::cards::CardKind;
        let active = self.public.active_player;
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[active],
            &self.public,
            Some(space),
        );
        let me = payer.as_ref();
        let mut hints = DetailHints::default();
        let plow_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && (me.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(me.farm[j].tile, Tile::Field { .. })))
        };
        let room_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && neighbors(i)
                    .iter()
                    .any(|&j| matches!(me.farm[j].tile, Tile::Room))
        };
        if matches!(space, Space::Farmland | Space::Cultivation) {
            hints.plow_cells = (0..FARM_CELLS).filter(|&i| plow_legal(i)).collect();
            if may_plow_two(me, &self.card_set.definitions) {
                hints.skimmer_plow_pairs = skimmer_plow_pairs(me).collect();
            }
        }
        if matches!(space, Space::FarmExpansion) {
            hints.room_cells = (0..FARM_CELLS).filter(|&i| room_legal(i)).collect();
            hints.stable_cells = (0..FARM_CELLS)
                .filter(|&i| stable_site_available(me, i))
                .collect();
        }
        if matches!(space, Space::GrainUtilization | Space::Cultivation) {
            hints.sow_fields = (0..FARM_CELLS)
                .filter(|&i| {
                    matches!(
                        me.farm[i].tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
                })
                .collect();
        }
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .count();
        let hand = &self.cards.hands[active];
        let play_context = crate::cards::CardPlayContext::for_seat(&self.public, active);
        let grown = matches!(
            space,
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth
        )
        .then(|| me.clone())
        .and_then(|mut p| grow(&mut p, true, self.public.round).ok().map(|()| p));
        let playable = |kind: CardKind, fee: u32| -> Vec<String> {
            hand.iter()
                .filter(|id| {
                    self.card_set.definition(id).is_some_and(|card| {
                        card.kind == kind
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                card,
                                if card.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                                    )
                                }) {
                                    grown.as_ref().unwrap_or(me)
                                } else {
                                    me
                                },
                                play_context,
                                fee,
                            )
                            && self.engine_card_prereqs_met(card, active)
                    })
                })
                .cloned()
                .collect()
        };
        match space {
            Space::Lessons => {
                hints.occupations = playable(CardKind::Occupation, u32::from(occupations > 0));
            }
            Space::ExtraLessons => {
                let fee = if self.config.players == 3 || occupations >= 2 {
                    2
                } else {
                    1
                };
                hints.occupations = playable(CardKind::Occupation, fee);
            }
            Space::MajorImprovement => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        affordable_with_cards(&self.card_set.definitions, me, i, false)
                            || can_exchange_fireplace_for(me, i)
                    })
                    .collect();
            }
            Space::MeetingPlace => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        crate::cards::major_via_minor_allowed(&self.card_set, &me.played_cards, i)
                            && (affordable_with_cards(&self.card_set.definitions, me, i, true)
                                || can_exchange_fireplace_for(me, i))
                    })
                    .collect();
            }
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
            }
            _ => {}
        }
        hints
    }

    /// Bounded, read-only fencing suggestions for the active player. It does
    /// not enumerate every connected subset: it offers single- and two-cell
    /// new pastures, one-cell extensions of existing pastures, and the
    /// deterministic splits the default policy already finds. The engine still
    /// validates any submitted construction.
    pub fn fence_hints(&self) -> crate::hints::FenceHints {
        self.fence_hints_for(Space::Fencing)
    }

    pub(crate) fn fence_hints_for(&self, space: Space) -> crate::hints::FenceHints {
        use crate::hints::{FenceHints, FenceProposal};
        let owner = &self.public.players[self.public.active_player];
        let payer =
            checked_placement_payer(&self.card_set.definitions, owner, &self.public, Some(space));
        let Some(payer) = payer else {
            return FenceHints {
                available_wood: owner.supply.wood,
                available_clay: owner.supply.clay,
                free_fence_wood: owner.free_fence_wood,
                remaining_segments: 15usize.saturating_sub(owner.fence_budget_used()),
                extendable_cells: Vec::new(),
                proposals: Vec::new(),
            };
        };
        let p = payer.as_ref();
        let free = p.free_fence_wood;
        let budget = p.fence_material_budget();
        let remaining = 15usize.saturating_sub(p.fence_budget_used());
        let mut proposals: Vec<FenceProposal> = Vec::new();
        let mut extendable = BTreeSet::new();
        for pasture in &p.pastures {
            for &cell in &pasture.cells {
                for adj in neighbors(cell) {
                    if matches!(p.farm[adj].tile, Tile::Empty) {
                        extendable.insert(adj);
                    }
                }
            }
        }
        let touches_existing = |region: &[usize]| {
            region.iter().any(|&i| {
                neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
            })
        };
        // Splits first: they are rare but important, so never crowd them out.
        if let Some(regions) = split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, None, "split") {
                proposals.push(proposal);
            }
        }
        if let Some((regions, occupancy)) = split_occupied_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        } else if let Some((regions, occupancy)) = general_split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        }
        // Two-cell new pastures: guarantee multi-cell shapes are visible even
        // when there are many single-cell options.
        let mut multi = 0usize;
        for a in 0..FARM_CELLS {
            if multi >= 8 {
                break;
            }
            if !matches!(p.farm[a].tile, Tile::Empty) {
                continue;
            }
            for b in neighbors(a) {
                if multi >= 8 {
                    break;
                }
                if b < a || !matches!(p.farm[b].tile, Tile::Empty) {
                    continue;
                }
                if !p.pastures.is_empty() && !touches_existing(&[a, b]) {
                    continue;
                }
                if let Some(proposal) = fence_proposal(p, budget, vec![vec![a, b]], None, "new") {
                    proposals.push(proposal);
                    multi += 1;
                }
            }
        }
        // Single-cell new pastures, bounded so the dialog stays readable.
        let mut singles = 0usize;
        for i in 0..FARM_CELLS {
            if singles >= 8 {
                break;
            }
            if !matches!(p.farm[i].tile, Tile::Empty) {
                continue;
            }
            if !p.pastures.is_empty() && !touches_existing(&[i]) {
                continue;
            }
            if let Some(proposal) = fence_proposal(p, budget, vec![vec![i]], None, "new") {
                proposals.push(proposal);
                singles += 1;
            }
        }
        FenceHints {
            available_wood: p.supply.wood,
            available_clay: p.supply.clay,
            free_fence_wood: free,
            remaining_segments: remaining,
            extendable_cells: extendable.into_iter().collect(),
            proposals,
        }
    }

    /// Full transactional apply that CAN report a card-effect interrupt.
    ///
    /// Contract (Issue #268): a work action whose post-work card chain hits an
    /// Interrupt-phase choice returns [`Transition::Paused`]; the mid-action
    /// state is committed and the decision (with its typed continuation) is
    /// stored in `Game::pending`. The caller completes the action with
    /// `Game::resolve_pending_and_resume`.
    pub(crate) fn apply_with_plans(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
    ) -> std::result::Result<Transition, String> {
        self.apply_with_plans_impl(
            action.canonical_market_detail(),
            forced,
            forced_breeding,
            policy,
            true,
        )
    }

    /// Shared implementation of the transactional apply. `allow_pause` selects
    /// the interrupt contract: when `true` a pause is committed and returned
    /// (the full API); when `false` a pause is rejected with a precise `Err`
    /// BEFORE any state is committed, leaving the game untouched (the one-shot
    /// `apply`/`apply_with_harvest_policy` API, which cannot represent a paused
    /// state). See [`Self::apply`].
    ///
    /// New requests canonicalize empty market payments before this point.
    /// Replay passes the recorded detail unchanged: wrapped v5 events could
    /// have completed without firing A017. Keep validating the original
    /// transition and its hashes, never retry a mismatched replay.
    fn apply_with_plans_impl(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        allow_pause: bool,
    ) -> std::result::Result<Transition, String> {
        self.apply_work_with_pause_options(
            action,
            forced,
            forced_breeding,
            policy,
            WorkResolution::Live { allow_pause },
        )
    }

    // Work effects can change the actual final placement (for example E003
    // returns one of the workers). Strict replay checks the recorded plan
    // shape only after the work and its effects have run.
    fn apply_work_with_pause_options(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        resolution: WorkResolution,
    ) -> std::result::Result<Transition, String> {
        let (allow_pause, offer_trigger_order) = match resolution {
            WorkResolution::Live { allow_pause } => (allow_pause, allow_pause),
            WorkResolution::ReplayPaused {
                offer_trigger_order,
            } => (true, offer_trigger_order),
            WorkResolution::LiveWebRoundBoundary | WorkResolution::ReplayComplete => (false, false),
        };
        let player = self.public.active_player;
        if !self.available_spaces().contains(&action.space)
            && !self.passive_shared_space_allowed(player, action.space)
        {
            return Err(format!("illegal space {:?}", action.space));
        }
        // A before-work effect can suspend before the regular detail guard.
        // Never expose such a decision for an unowned two-field action.
        if matches!(action.detail, Detail::CultivateTwo { .. })
            && !may_plow_two(&self.public.players[player], &self.card_set.definitions)
        {
            return Err("cultivation details required".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // The event budget guards against unbounded effect chains WITHIN one
        // action, so each action starts from the full budget again.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        // Before-work card triggers (e.g., D017 Drill Harrow: optional plow before
        // unconditional Sow). Runs BEFORE `execute_work` so the action sees the
        // modified board/supply after resolution.
        if next.card_set.enabled() {
            if let Some((before_decision, next_stage, next_card_index, next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
                    0,
                )?
            {
                if !allow_pause {
                    let Some(default) = before_decision.headless_default_resolution() else {
                        return Err(
                            "action paused on a pending decision; apply cannot represent an                              interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                .into(),
                        );
                    };
                    self.commit_before_work_pause_decision(
                        next,
                        Box::new(before_decision),
                        player,
                        &action,
                        &forced,
                        &forced_breeding,
                        next_card_index,
                        next_stage,
                        next_owner,
                        before,
                        record,
                    )?;
                    let mut transition = self.resolve_pending_and_resume(default)?;
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(ref second) = transition else {
                            return Ok(transition);
                        };
                        let Some(next_default) = second.headless_default_resolution() else {
                            return Err(
                                "action paused on a pending decision; apply cannot represent an                                  interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                    .into(),
                            );
                        };
                        transition = self.resolve_pending_and_resume(next_default)?;
                    }
                    return Err("headless default resolution did not converge".into());
                }
                return self.commit_before_work_pause_decision(
                    next,
                    Box::new(before_decision),
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    next_card_index,
                    next_stage,
                    next_owner,
                    before,
                    record,
                );
            }
        }
        next.execute_worker_with_field_gains(&self.public.players[player], &action)?;
        let (card_transition, pause_step) = if let Some(play_pending) = next.pending.take() {
            (
                Transition::Paused(Box::new(play_pending)),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            next.apply_post_work_card_effects(
                player,
                &action,
                &self.public.players[player],
                PostWorkMode::Commit(offer_trigger_order),
                &self.public.accumulations,
                &self.public.animal_accumulations,
            )?
        };
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        match card_transition {
            Transition::Completed => {}
            Transition::Paused(pending) if !allow_pause => {
                // R2-P0-2 / PR #392 headless contract: `apply` /
                // `apply_with_harvest_policy` cannot represent a paused state.
                // A decision with a deterministic, legal default (the A-deck
                // after_worker_space cards, whose handlers only offer legal
                // options) is instead committed and resolved with that default
                // inside this same transaction — so the AI, headless runners
                // and batch simulations never stall on it. The default travels
                // as a real `pending_resolution` event, so replay and the
                // re-run hash stay exact. Every other decision keeps the
                // precise Err below: `next` is NOT committed, so the game is
                // byte-for-byte unchanged.
                let Some(default) = pending.headless_default_resolution() else {
                    return Err(
                        "action paused on a pending decision; apply cannot represent an \
                         interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                            .into(),
                    );
                };
                let post_work_stamp = PostWorkStamp::from_headless(action.space, &pending);
                self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                    post_work_stamp,
                )?;
                // Resolve the default and run its continuation. The resumed
                // chain may pause again on another default-resolvable decision
                // (two A-deck cards in play at once); keep resolving those so
                // the one-shot contract still completes, but refuse a decision
                // that genuinely needs a player rather than guessing.
                let mut transition = self.resolve_pending_and_resume(default)?;
                for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                    let Transition::Paused(ref second) = transition else {
                        return Ok(transition);
                    };
                    let Some(next_default) = second.headless_default_resolution() else {
                        return Err(
                            "action paused on a pending decision; apply cannot represent an \
                             interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                .into(),
                        );
                    };
                    transition = self.resolve_pending_and_resume(next_default)?;
                }
                return Err("headless default resolution did not converge".into());
            }
            Transition::Paused(pending) => {
                // Preserve the original headless post-work entry in replayed saves.
                let post_work_stamp = if offer_trigger_order {
                    PostWorkStamp::None
                } else {
                    PostWorkStamp::from_headless(action.space, &pending)
                };
                if !offer_trigger_order && post_work_stamp == PostWorkStamp::None {
                    return Err("recorded automatic post-work mode did not bypass an order".into());
                }
                let transition = self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                    post_work_stamp,
                )?;
                return Ok(transition);
            }
        }
        // A025 Bassinet: consume the once-per-round ability when this
        // placement enters the round's first non-accumulating space through
        // the shared-entry exception, then run the shared space/worker
        // bookkeeping (chronological-first record, occupants, used set).
        next.consume_bassinet_share(player, action.space);
        next.commit_worker_placement(player, action.space);
        next.record_work_phase_commit(player, action.space, &self.public.players[player]);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        if matches!(resolution, WorkResolution::ReplayComplete)
            && (forced.is_some() != will_harvest || forced_breeding.is_some() != will_harvest)
        {
            return Err("replay harvest decisions missing or unexpected".into());
        }
        if !will_harvest && (forced.is_some() || forced_breeding.is_some()) {
            return Err("harvest plans supplied on non-harvest move".into());
        }
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = forced {
                value
            } else {
                let mut preview = next.clone();
                preview.dispatch_owner_work_phase_end()?;
                preview.run_pre_harvest_returning_home_stages()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            preview.dispatch_owner_work_phase_end()?;
            preview.run_pre_harvest_returning_home_stages()?;
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = forced_breeding {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload: serde_json::to_value(RecordedAction::Work {
                    player,
                    action,
                    harvest_plans,
                    breeding_plans,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        // Unlike post-work offers, B109 opens during occupation play. It
        // becomes answerable only after placement has fully settled.
        if next.pending.as_ref().is_some_and(|pending| {
            pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
        }) {
            let action_hash = next.state_hash();
            let pending = next.pending.as_mut().expect("B109 offer exists");
            pending.id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.state_hash_before = action_hash;
        }
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        if !allow_pause && matches!(transition, Transition::Paused(_)) {
            let original = self.clone();
            *self = next;
            let mut current = transition;
            for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                let Transition::Paused(ref pending) = current else {
                    return Ok(current);
                };
                if matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                    && crate::round_boundary::keep_live_web_round_boundary(pending)
                {
                    return Ok(current);
                }
                let Some(default) = pending.headless_default_resolution() else {
                    *self = original;
                    return Err("round-start decision requires a player choice".into());
                };
                current = match self.resolve_pending_and_resume(default) {
                    Ok(value) => value,
                    Err(error) => {
                        *self = original;
                        return Err(error);
                    }
                };
            }
            *self = original;
            return Err("round-start decisions did not converge".into());
        }
        *self = next;
        Ok(transition)
    }

    /// Returns true if `player` owns a `before_bake_bread` card (B067 手押し台車,
    /// D066 陶磁器) that can supply grain before baking AND the player owns a
    /// baking improvement, unlocking `Space::GrainUtilization` even with 0 grain.
    fn can_unlock_bake_before_work(&self, player: usize) -> bool {
        if !self.card_set.enabled() {
            return false;
        }
        let me = &self.public.players[player];
        let has_bake_imp = me.improvements.iter().any(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
                    | Improvement::ClayOven
                    | Improvement::StoneOven
            )
        });
        if !has_bake_imp {
            return false;
        }
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        me.played_cards.iter().any(|cid| {
            self.card_set.definition(cid).is_some_and(|def| {
                def.effects.iter().any(|eff| match eff {
                    crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                        good,
                        amount,
                    } => *good == Good::Grain && *amount > 0 && accum_workers > 0,
                    crate::cards::CardEffect::BeforeBakeOptionalExchange {
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    crate::cards::CardEffect::BeforeBakeBreadOptionalExchange {
                        give: pay_good,
                        give_amount: pay_amount,
                        receive: gain_good,
                        receive_amount: gain_amount,
                        ..
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    _ => false,
                })
            })
        })
    }

    /// Apply mandatory `before_bake_bread` effects (e.g. B067 手押し台車) for
    /// `player` immediately before a Bake Bread action executes.
    fn apply_before_bake_gains_for(&mut self, player: usize) -> Result<()> {
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        crate::card_events::apply_before_bake_gains(
            &self.card_set,
            &mut self.public.players[player],
            accum_workers,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

    /// Commit the mid-action state of a paused card-effect decision and stamp
    /// the engine-level metadata (Issue #268): the decision id, the
    /// pre-decision `state_hash_before`, the typed post-work continuation, and
    /// the paused `work` event (whose `after` is the paused hash). Shared by
    /// the pause path (`apply_with_plans`, full interrupt contract) and the
    /// PR #392 headless path (one-shot `apply`, which then resolves a
    /// deterministic default) so the two cannot drift apart.
    #[allow(clippy::too_many_arguments)]
    fn commit_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        pause_step: Option<crate::pending::ChainStep>,
        before: String,
        record: bool,
        post_work_stamp: PostWorkStamp,
    ) -> Result<Transition> {
        if let Some(context) = pending.context.as_object_mut() {
            context.remove(crate::card_events::BYPASSED_TRIGGER_ORDER);
        }
        // P1-3 FIX (origin/main): capture the pre-action player BEFORE the
        // commit, so the ClayConstruction trigger on resume sees the player
        // without the improvement this action bought.
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        // P0-1: commit the mid-action state (worker action + partial card
        // effects applied) so resume does not lose mid-action modifications.
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        // Build continuation from the pause context (card index, effect index)
        // and the work completion data needed to finish the action.
        let after = pending
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .and_then(|ci| {
                pending
                    .context
                    .get("effect_index")
                    .and_then(|v| v.as_u64())
                    .map(|ei| crate::pending::ChainPosition {
                        card_index: ci as usize,
                        effect_index: ei as usize,
                    })
            })
            .unwrap_or(crate::pending::ChainPosition {
                card_index: 0,
                effect_index: 0,
            });
        // P1-3: pass the actual ChainStep from apply_post_work_card_effects
        // through the pause path.
        let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
        // The phase the pause occurred in: a #270 ChooseTriggerOrder pause
        // records the phase it collected the simultaneous triggers in ("After")
        // in its context; the classic #268 Interrupt pause has none, so it
        // defaults to Interrupt.
        let pause_phase = pending
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        let resume = crate::pending::PostWorkResume {
            step,
            phase: pause_phase,
            after,
            // First segment of the logical action: the space/worker
            // bookkeeping has NOT been applied yet (it happens at
            // completion in `resume_post_work`).
            space_applied: false,
        };
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::PostWork {
            player,
            resume,
            completion,
        };
        // Commit the stamped decision to self so it survives.
        self.pending = Some((*pending).clone());
        // Record the work event NOW, with `after` = the paused state.
        // The mid-action state is committed (P0-1), so the event log must
        // be able to reproduce it; the resolution event (logged by
        // `resolve_pending_and_resume`) then chains to the final state.
        if record {
            let mut payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            if let Some(marker) = post_work_stamp.marker() {
                payload["Work"][marker] = serde_json::Value::Bool(true);
            }
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_before_work_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        next_card_index: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        before: String,
        record: bool,
    ) -> Result<Transition> {
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::BeforeWork {
            player,
            stage,
            next_owner,
            next_card_index,
            completion,
        };
        self.pending = Some((*pending).clone());
        if record {
            let payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    /// Resume a work action paused in the before-work card phase, executing
    /// any remaining before-work triggers, then the core work action, post-work
    /// card effects, and worker/round completion.
    pub(crate) fn resume_before_work(
        &mut self,
        player: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        next_card_index: usize,
        completion: crate::pending::WorkCompletion,
    ) -> Result<Transition> {
        let mut next = self.clone();
        if next.card_set.enabled() {
            if let Some((mut decision, next_stage, next_idx, next_next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &completion.action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    stage,
                    next_card_index,
                    next_owner,
                )?
            {
                let decision_id = next.next_decision_id;
                next.next_decision_id += 1;
                decision.id = decision_id;
                decision.state_hash_before = next.state_hash();
                decision.continuation = crate::pending::Continuation::BeforeWork {
                    player,
                    stage: next_stage,
                    next_owner: next_next_owner,
                    next_card_index: next_idx,
                    completion: Box::new(completion),
                };
                next.pending = Some(decision.clone());
                *self = next;
                return Ok(Transition::Paused(Box::new(decision)));
            }
        }
        let pre_work_player = next.public.players[player].clone();
        let pre_work_accum = next.public.accumulations.clone();
        let pre_work_animal_accum = next.public.animal_accumulations.clone();
        next.execute_worker_with_field_gains(&pre_work_player, &completion.action)?;
        let (card_transition, pause_step) = next.apply_post_work_card_effects(
            player,
            &completion.action,
            &pre_work_player,
            PostWorkMode::Commit(true),
            &pre_work_accum,
            &pre_work_animal_accum,
        )?;
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        if let Transition::Paused(mut pending) = card_transition {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.id = decision_id;
            pending.state_hash_before = next.state_hash();
            let after = pending
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .and_then(|ci| {
                    pending
                        .context
                        .get("effect_index")
                        .and_then(|v| v.as_u64())
                        .map(|ei| crate::pending::ChainPosition {
                            card_index: ci as usize,
                            effect_index: ei as usize,
                        })
                })
                .unwrap_or(crate::pending::ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                });
            let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
            let pause_phase = pending
                .context
                .get("phase")
                .and_then(|v| v.as_str())
                .map(|s| match s {
                    "After" => crate::card_events::TriggerPhase::After,
                    _ => crate::card_events::TriggerPhase::Interrupt,
                })
                .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
            let mut updated_completion = completion;
            updated_completion.previous_player = pre_work_player;
            pending.continuation = crate::pending::Continuation::PostWork {
                player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase: pause_phase,
                    after,
                    space_applied: false,
                },
                completion: Box::new(updated_completion),
            };
            next.pending = Some((*pending).clone());
            *self = next;
            return Ok(Transition::Paused(pending));
        }
        next.consume_bassinet_share(player, completion.action.space);
        next.commit_worker_placement(player, completion.action.space);
        next.record_work_phase_commit(player, completion.action.space, &pre_work_player);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.dispatch_owner_work_phase_end()?;
                preview.run_pre_harvest_returning_home_stages()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.dispatch_owner_work_phase_end()?;
            preview.run_pre_harvest_returning_home_stages()?;
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (p, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut p.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// An occupation may open B109 during the core action. At the last worker,
    /// the decision must finish before harvest or the next round, not afterwards.
    fn defer_last_work_occupation_offer(
        &mut self,
        player: usize,
        transition: Transition,
        step: Option<crate::pending::ChainStep>,
    ) -> (Transition, Option<crate::pending::ChainStep>) {
        if matches!(transition, Transition::Completed)
            && self.pending.as_ref().is_some_and(|pending| {
                pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
            })
            && self
                .public
                .workers_placed
                .iter()
                .zip(&self.public.work_quota)
                .enumerate()
                .all(|(seat, (&placed, &quota))| placed + u8::from(seat == player) == quota)
        {
            let pending = self.pending.take().expect("B109 offer just checked");
            return (
                Transition::Paused(Box::new(pending)),
                Some(crate::pending::ChainStep::FinishPlacement),
            );
        }
        (transition, step)
    }

    /// Does the current placement finish a round that includes a harvest?
    /// The UI uses this to pause before the harvest choices are committed.
    pub fn will_harvest_after_work(&self) -> bool {
        if self.public.finished {
            return false;
        }
        let mut placed = self.public.workers_placed.clone();
        placed[self.public.active_player] += 1;
        placed == self.public.work_quota && HARVEST_ROUNDS.contains(&self.public.round)
    }

    /// Read-only harvest preview for an explicitly chosen final placement.
    /// The result contains public information only; the internal preview
    /// retains hidden data but is never sent to the browser.
    pub fn preview_harvest(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_furrows(action, feeding, None)
    }

    /// Preview final-worker harvest with an explicit D003 planting already
    /// chosen by the player. None preserves the existing headless decline.
    pub(crate) fn preview_harvest_with_furrows(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, planting, None, None)
    }

    /// Preview a real, explicit optional construction decision on a discarded copy.
    /// No payment is guessed for a missing choice.
    pub fn preview_harvest_with_construction(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        choice: &crate::pending::PendingResolution,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, None, Some(choice), None)
    }

    /// A present owner-plow selection is explicit: zero positions decline,
    /// one position accepts. No selection retains the headless default.
    pub(crate) fn preview_harvest_with_card_details(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
        mut construction: Option<&crate::pending::PendingResolution>,
        plow: Option<(crate::pending::OwnerPlowSource, &[usize])>,
    ) -> Result<PublicState> {
        use crate::pending::OwnerPlowSource;
        let paid_plow = plow
            .filter(|(source, _)| *source == OwnerPlowSource::SeedAlmanac)
            .map(|(_, sites)| sites);
        let mut worker_plow = plow.filter(|(source, _)| *source != OwnerPlowSource::SeedAlmanac);
        let id = self.public.active_player;
        if !self.will_harvest_after_work()
            || (!self.available_spaces().contains(&action.space)
                && !self.passive_shared_space_allowed(id, action.space))
        {
            return Err("not a legal last placement before harvest".into());
        }
        let mut next = self.clone();
        let id = next.public.active_player;
        let action = &action.clone().canonical_market_detail();
        next.execute_worker_with_field_gains(&self.public.players[id], action)?;
        // The D002 renovation or decline must precede harvest. Preserve the
        // old headless default only when no explicit Web choice was supplied.
        let has_dwelling_plan = |p: &Player| p.played_cards.iter().any(|id| id == "D002");
        let grants_dwelling_plan = !has_dwelling_plan(&self.public.players[id])
            && has_dwelling_plan(&next.public.players[id])
            && next.card_set.definition("D002").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_dwelling_plan(
                    card,
                    &next.public.players[id],
                    &next.card_set,
                )
            });
        if grants_dwelling_plan {
            let default = crate::pending::PendingResolution::Renovate {
                confirmed: can_renovate_with_cost(
                    &next.public.players[id],
                    crate::cards::RenovateCost::Normal,
                    None,
                ),
            };
            crate::on_play_real_actions::finish_dwelling_plan(
                &mut next,
                id,
                construction.take().unwrap_or(&default),
            )?;
        } else if matches!(
            construction,
            Some(
                crate::pending::PendingResolution::Renovate { .. }
                    | crate::pending::PendingResolution::RenovateWithWood
            )
        ) {
            return Err("this work action did not grant the Dwelling Plan renovation".into());
        }
        // A preview never chooses a field or seed. It can project a given
        // Furrows choice only when this action produced that exact grant.
        let has_furrows = |p: &Player| p.played_cards.iter().any(|card_id| card_id == "D003");
        let grants_furrows = !has_furrows(&self.public.players[id])
            && has_furrows(&next.public.players[id])
            && next.card_set.definition("D003").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_furrows(card, &next.public.players[id])
            });
        if let Some(planting) = planting {
            if !grants_furrows
                || !crate::on_play_real_actions::furrows_sow_options(&next.public.players[id])
                    .contains(planting)
            {
                return Err("planting is not a legal Furrows choice for this work action".into());
            }
        }
        if grants_furrows {
            crate::on_play_real_actions::finish_furrows(&mut next, id, planting)?;
        }
        let fireplace_choice = match construction {
            Some(crate::pending::PendingResolution::ImprovementAction { improvement_index }) => {
                construction = None;
                Some(*improvement_index)
            }
            _ => None,
        };
        let site_manager_choice = match construction {
            Some(crate::pending::PendingResolution::SiteManagerPurchase {
                option_index,
                baking,
            }) => {
                construction = None;
                Some((*option_index, baking.as_slice()))
            }
            _ => None,
        };
        let (transition, _) = next.apply_post_work_card_effects(
            id,
            action,
            &self.public.players[id],
            PostWorkMode::HarvestPreview {
                fireplace_choice,
                site_manager_choice,
                paid_plow,
            },
            &self.public.accumulations,
            &self.public.animal_accumulations,
        )?;
        // PR #392 headless contract inside the read-only preview: a decision
        // with a deterministic, legal default (the A-deck after_worker_space
        // cards) is resolved with that default on the discarded clone, so the
        // UI preview stays usable for games that play those cards. A decision
        // that genuinely needs a player choice keeps the precise error: the
        // preview never guesses a player's choice. The pending hash is stamped
        // here because the preview commits nothing — the same stamp
        // `commit_pause_decision` writes on the committed path.
        let mut transition = transition;
        while let Transition::Paused(ref pending) = transition {
            let choice = if pending.player == id
                && worker_plow.is_some_and(|(requested, _)| {
                    OwnerPlowSource::offer(pending).is_some_and(|(source, _)| source == requested)
                }) {
                worker_plow
                    .take()
                    .map(|(_, sites)| crate::pending::PendingResolution::PlowFields {
                        site_indices: sites.to_vec(),
                    })
            } else if matches!(pending.kind, crate::pending::PendingKind::BuildRooms { .. })
                || (pending.player == id
                    && pending.b166_purchase().is_some()
                    && matches!(
                        construction,
                        Some(crate::pending::PendingResolution::Custom { .. })
                    ))
            {
                construction.take().cloned()
            } else {
                None
            };
            let Some(resolution) = choice.or_else(|| pending.kind.default_resolution()) else {
                return Err("preview cannot handle paused decision".into());
            };
            let hash = next.state_hash();
            if let Some(pending) = next.pending.as_mut() {
                pending.state_hash_before = hash;
            }
            transition = if pending.is_a149_room_offer() {
                next.preview_pending_room_event(resolution)?
            } else {
                next.resolve_pending_and_resume(resolution)?
            };
        }
        if construction.is_some() {
            return Err("this work action did not offer the requested construction".into());
        }
        if worker_plow.is_some() {
            return Err("this work action did not offer the requested plow choice".into());
        }
        // A025 Bassinet: same shared logic as in apply_with_plans_impl.
        next.consume_bassinet_share(id, action.space);
        next.commit_worker_placement(id, action.space);
        next.dispatch_owner_work_phase_end()?;
        next.run_pre_harvest_returning_home_stages()?;
        if let Some(plans) = feeding {
            next.apply_before_harvest_plans(plans)?;
            next.harvest_fields_with_plan(plans)?;
            next.feed_after_fields(plans)?;
        } else {
            next.harvest_fields()?;
        }
        Ok(next.public)
    }

    /// Read-only legality probe for free actions. Reuse the *same* transactional
    /// path as `apply_free`, including its invariant checks, so the probe
    /// cannot disagree with the committed rule engine. No events or state are
    /// added to `self` (only to the discarded clone).
    pub fn validate_free(&self, player: usize, free: &FreeAction) -> Result<()> {
        let mut probe = self.search_clone();
        probe.apply_free(player, free.clone())
    }

    /// Current V10 action window for `player`.
    ///
    /// Deterministic and observation-independent: depends only on public phase,
    /// active player, and pending state.
    pub fn current_action_window(&self, player: usize) -> ActionWindow {
        if self.public.finished || player >= self.public.players.len() {
            return ActionWindow::Closed;
        }
        if self.pending.is_some() {
            return ActionWindow::Closed;
        }
        if self.public.active_player == player {
            ActionWindow::OwnTurnBeforeWork
        } else {
            ActionWindow::Closed
        }
    }

    /// Whether executing `free` crosses an irreversible hard-commit boundary
    /// (preventing Undo across it).
    pub fn is_hard_commit(&self, free: &FreeAction) -> bool {
        match free {
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                ..
            } => self
                .card_set
                .definition(card_id)
                .and_then(|def| def.effects.get(usize::from(*effect_index)))
                .is_some_and(|eff| {
                    matches!(
                        eff,
                        crate::cards::CardEffect::Anytime(spec)
                            if spec.commit_boundary
                                == crate::cards::CommitBoundary::HardCommitImmediate
                    )
                }),
            _ => false,
        }
    }

    /// Enumerate canonical legal V10 `FreeAction::CardAnytime` moves for
    /// `player` in the current window. Depends strictly on `self.public` and
    /// `self.card_set` (never on hidden hands or undealt decks).
    pub fn legal_anytime_actions(&self, player: usize) -> Vec<FreeAction> {
        let window = self.current_action_window(player);
        if window == ActionWindow::Closed
            || self.free_actions_this_turn >= MAX_FREE_ACTIONS_PER_TURN
        {
            return Vec::new();
        }
        let Some(p) = self.public.players.get(player) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for card_id in &p.played_cards {
            let Some(def) = self.card_set.definition(card_id) else {
                continue;
            };
            for (idx, effect) in def.effects.iter().enumerate() {
                let Ok(effect_index) = u8::try_from(idx) else {
                    continue;
                };
                let crate::cards::CardEffect::Anytime(spec) = effect else {
                    continue;
                };
                if !spec
                    .allowed_windows
                    .iter()
                    .any(|allowed| window.matches_spec(*allowed))
                {
                    continue;
                }
                if !self.anytime_frequency_available(player, card_id, spec.frequency) {
                    continue;
                }
                match &spec.action {
                    crate::cards::AnytimeActionKind::ExchangeFarmAnimal(rule) => {
                        if rule.card_id == *card_id {
                            for choice in rule.legal_choices(p, &self.card_set.definitions) {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::FarmAnimalExchange(choice),
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::Exchange { rates, .. } => {
                        for (rate_idx, rate) in rates.iter().enumerate() {
                            let Ok(rate_idx_u8) = u8::try_from(rate_idx) else {
                                continue;
                            };
                            if rate
                                .cost
                                .iter()
                                .all(|(good, amt)| p.supply.get(*good) >= *amt)
                            {
                                let payload = if rates.len() == 1 {
                                    AnytimePayload::Quantity(1)
                                } else {
                                    AnytimePayload::RateMix(vec![(rate_idx_u8, 1)])
                                };
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload,
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::DepositToCard { good, .. } => {
                        if p.supply.get(*good) >= 1 {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Quantity(1),
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::SpendCardCounterForMajorImprovement {
                        cost,
                    } => {
                        let stored = self.card_counter_total(player, card_id);
                        if stored >= *cost {
                            for imp in &self.public.improvement_market {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::ActionDetail(Box::new(Detail::Buy {
                                        improvement: *imp,
                                        instant_bake: 0,
                                    })),
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                        cost,
                        targets,
                        ..
                    } => {
                        let has_target = targets
                            .resolve(self.public.round, p)
                            .into_iter()
                            .flatten()
                            .any(|r| r <= 14);
                        let can_pay = cost.iter().all(|(good, amt)| p.supply.get(*good) >= *amt);
                        if has_target && can_pay {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                        animal_choices,
                        targets,
                        ..
                    } => {
                        let has_target = targets
                            .resolve(self.public.round, p)
                            .into_iter()
                            .flatten()
                            .any(|r| r <= 14);
                        let can_pay = animal_choices
                            .iter()
                            .any(|animal| p.animal_count(*animal) >= 1);
                        if has_target && can_pay {
                            for animal in animal_choices {
                                if p.animal_count(*animal) >= 1 {
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload:
                                            AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost {
                                                animal: *animal,
                                            },
                                    });
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::RenovateToStone { extra_cost } => {
                        if p.house != House::Stone {
                            let mut needed: BTreeMap<Good, u32> = BTreeMap::new();
                            *needed.entry(Good::Reed).or_insert(0) += 1;
                            *needed.entry(Good::Stone).or_insert(0) += p.rooms() as u32;
                            for (good, amt) in extra_cost {
                                *needed.entry(*good).or_insert(0) += *amt;
                            }
                            if needed.iter().all(|(good, amt)| p.supply.get(*good) >= *amt) {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::Simple,
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                        requires_cultivated_fields,
                        fields_to_clear,
                        plow_amount,
                    } => {
                        let planted = p
                            .farm
                            .iter()
                            .filter(|c| {
                                matches!(
                                    c.tile,
                                    Tile::Field {
                                        crop: Some(_),
                                        remaining
                                    } if remaining >= 1
                                )
                            })
                            .count();
                        if *fields_to_clear == 1
                            && *plow_amount == 1
                            && planted >= usize::from(*requires_cultivated_fields)
                        {
                            for (clear_field, clear_cell) in p.farm.iter().enumerate() {
                                if !matches!(
                                    clear_cell.tile,
                                    Tile::Field {
                                        crop: Some(_),
                                        remaining
                                    } if remaining >= 1
                                ) {
                                    continue;
                                }
                                for (plow_cell, plow_target) in p.farm.iter().enumerate() {
                                    if !matches!(plow_target.tile, Tile::Empty)
                                        || plow_target.stable
                                    {
                                        continue;
                                    }
                                    if crate::cards::future_site_locked(p, plow_cell) {
                                        continue;
                                    }
                                    if p.farm_fields() > 0
                                        && !neighbors(plow_cell)
                                            .iter()
                                            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
                                    {
                                        continue;
                                    }
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload: AnytimePayload::FieldClearAndPlow {
                                            clear_field,
                                            plow_cell,
                                        },
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    fn anytime_frequency_available(
        &self,
        player: usize,
        card_id: &str,
        frequency: crate::cards::AnytimeFrequency,
    ) -> bool {
        match frequency {
            crate::cards::AnytimeFrequency::Unlimited => true,
            crate::cards::AnytimeFrequency::OncePerTurn => {
                self.card_uses_turn
                    .get(&(player, card_id.to_owned()))
                    .copied()
                    .unwrap_or(0)
                    == 0
            }
            crate::cards::AnytimeFrequency::OncePerRound => {
                self.public.card_uses.get(card_id).copied().unwrap_or(0) == 0
            }
            crate::cards::AnytimeFrequency::OncePerGame => {
                self.public
                    .card_uses_game
                    .get(card_id)
                    .copied()
                    .unwrap_or(0)
                    == 0
            }
        }
    }

    fn card_counter_total(&self, player: usize, card_id: &str) -> u32 {
        self.public
            .card_accumulations
            .get(&player)
            .and_then(|cards| cards.get(card_id))
            .map(|goods| goods.values().copied().sum())
            .unwrap_or(0)
    }

    /// Execute a free action with full transactional rollback and `Transition`
    /// reporting (`docs/vocab-design/anytime-free-actions.md` §6.3).
    pub fn apply_free_with_transition(
        &mut self,
        player: usize,
        free: FreeAction,
    ) -> Result<crate::pending::Transition> {
        if self.public.finished || player >= self.public.players.len() {
            return Err("not an active game/player".into());
        }
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        if self.free_actions_this_turn >= MAX_FREE_ACTIONS_PER_TURN {
            return Err("maximum free actions per turn exceeded".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // Same per-action budget reset as apply_with_plans.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        let is_card_anytime = matches!(free, FreeAction::CardAnytime { .. });
        next.execute_free(player, &free)?;
        if is_card_anytime {
            next.dispatch_room_build_rewards(player, &self.public.players[player])?;
        }
        next.free_actions_this_turn = next
            .free_actions_this_turn
            .checked_add(1)
            .ok_or("free action counter overflow")?;
        if is_card_anytime {
            crate::validation::check_card_anytime_or_full(&next, self, player)?;
        } else {
            crate::validation::check_free_action_or_full(&next, self, player)?;
        }
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "free".into(),
                payload: serde_json::to_value(RecordedAction::Free {
                    player,
                    action: free,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        let transition = match next.pending.clone() {
            Some(decision) => crate::pending::Transition::Paused(Box::new(decision)),
            None => crate::pending::Transition::Completed,
        };
        *self = next;
        Ok(transition)
    }

    pub fn apply_free(&mut self, player: usize, free: FreeAction) -> Result<()> {
        self.apply_free_with_transition(player, free).map(|_| ())
    }
    pub fn replay(config: Config, events: &[Event]) -> Result<Self> {
        Self::replay_with_cards(config, crate::cards::CardSet::default(), events)
    }
    pub fn replay_with_cards(
        config: Config,
        cards: crate::cards::CardSet,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup(config, cards, None, events)
    }
    /// Replay with explicitly drafted hands, or with a seed-based random deal.
    /// Existing callers preserve the historical game-seed start-player draw.
    pub fn replay_with_setup(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player(config, cards, hands, None, events)
    }

    /// Replay a draft whose first start player was publicly drawn before picking.
    pub fn replay_with_setup_and_start_player(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player_inner(
            config,
            cards,
            hands,
            first_start_player,
            events,
            false,
        )
    }
    /// Internal replay with optional pause-at-end handling for load_json verification.
    pub(crate) fn replay_with_setup_and_start_player_inner(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
        expect_pause_at_end: bool,
    ) -> Result<Self> {
        let mut g = match (hands, first_start_player) {
            (Some(hands), Some(starter)) => {
                Game::with_cards_and_hands_with_start_player(config, cards, hands, starter)?
            }
            (Some(hands), None) => Game::with_cards_and_hands(config, cards, hands)?,
            (None, None) => Game::with_cards(config, cards)?,
            (None, Some(_)) => return Err("start player override requires draft hands".into()),
        };
        for index in 0..events.len() {
            g.apply_recorded_at(events, index, expect_pause_at_end)?;
        }
        Ok(g)
    }

    /// Replay exactly one event at a known log boundary. A work event followed by
    /// a resolution must stop at its original pause, even if the headless policy
    /// would immediately supply a default answer. Saves may also end at a pause.
    pub(crate) fn apply_recorded_at(
        &mut self,
        events: &[Event],
        index: usize,
        expect_pause_at_end: bool,
    ) -> Result<()> {
        let event = &events[index];
        if event.kind != "work" {
            return self.apply_recorded(event);
        }
        let paused = events.get(index + 1).map_or(expect_pause_at_end, |next| {
            next.kind == "pending_resolution"
        });
        // The next event can be either a human order choice or the
        // automatic B060 decline. The work event records the entry mode,
        // and the corresponding resolution still has to pass normal replay.
        let headless_b060 = match event
            .payload
            .get("Work")
            .and_then(|work| work.get("headless_b060_fishing"))
        {
            None => false,
            Some(serde_json::Value::Bool(true)) => true,
            Some(_) => return Err("invalid recorded B060 decision mode".into()),
        };
        if headless_b060 {
            let next = events
                .get(index + 1)
                .ok_or("recorded B060 decline is required")?;
            let decline: RecordedAction =
                serde_json::from_value(next.payload.clone()).map_err(|e| e.to_string())?;
            if next.kind != "pending_resolution"
                || !matches!(decline,
                    RecordedAction::PendingResolution {
                        player, resolution: crate::pending::PendingResolution::Custom { payload },
                        from_resume: true, ..
                    } if Some(player) == event.player
                        && payload == serde_json::json!({"confirmed": false}))
            {
                return Err("recorded B060 decline is required".into());
            }
        }
        let next = events.get(index + 1);
        let headless_post_work = match event
            .payload
            .get("Work")
            .and_then(|work| work.get("headless_post_work"))
        {
            None => false,
            Some(serde_json::Value::Bool(true)) => true,
            Some(_) => return Err("invalid recorded automatic post-work mode".into()),
        };
        let stamp = match (headless_b060, headless_post_work) {
            (true, false) => PostWorkStamp::B060,
            (false, true) if next.is_some_and(|event| event.kind == "pending_resolution") => {
                PostWorkStamp::Default
            }
            (false, false) => PostWorkStamp::None,
            _ => return Err("invalid recorded automatic post-work continuation".into()),
        };
        if paused {
            self.apply_recorded_with_pause(event, stamp, next)
        } else {
            self.apply_recorded_no_pause(event)
        }
    }

    /// Apply one committed event, checking the before/after state hashes.
    /// [`Self::replay_with_setup`] and the M12 episode-data conversion share
    /// this single validation path so they cannot drift apart.
    pub fn apply_recorded(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Determine if this is a harvest turn by checking the state
                // before the action (current replay state).
                let is_harvest_turn = self.will_harvest_after_work();
                if is_harvest_turn {
                    // Harvest turn: the original game used apply_with_harvest_policy
                    // with the recorded feeding/breeding plans.
                    struct ReplayHarvestPolicy {
                        feeding: Vec<FeedingPlan>,
                        breeding: Vec<BreedingPlan>,
                    }
                    impl HarvestDetailPolicy for ReplayHarvestPolicy {
                        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                            self.feeding[obs.player_id].clone()
                        }
                        fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                            self.breeding[obs.player_id].clone()
                        }
                    }
                    let feeding = harvest_plans
                        .unwrap_or_else(|| vec![FeedingPlan::default(); self.config.players]);
                    let breeding = breeding_plans.unwrap_or_else(|| {
                        (0..self.config.players)
                            .map(|i| BreedingPlan::simple(&self.public.players[i]))
                            .collect()
                    });
                    let policy = ReplayHarvestPolicy { feeding, breeding };
                    self.apply_with_plans_impl(action, None, None, &policy, false)?;
                } else {
                    // Replay the original one-shot detail, including pre-fix v5 wrappers.
                    self.apply_with_plans_impl(action, None, None, &SimpleHarvestDetails, false)?;
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution {
                player,
                decision_id,
                resolution,
                from_resume,
            } => {
                if event.kind != "pending_resolution" || event.player != Some(player) {
                    return Err("replay pending_resolution metadata/player mismatch".into());
                }
                // Verify the decision ID matches (if we have a pending decision)
                if let Some(pending) = self.pending.as_ref() {
                    if pending.id != decision_id {
                        return Err("replay pending decision ID mismatch".into());
                    }
                    if let (
                        crate::pending::PendingKind::RoundSpace { round, entries },
                        crate::pending::PendingResolution::RoundSpace { entry, .. },
                    ) = (&pending.kind, &resolution)
                    {
                        let delivery = entries
                            .get(*entry)
                            .ok_or("invalid replay reservation index")?;
                        let expected = serde_json::json!({ "round": round, "delivery": delivery });
                        if event
                            .payload
                            .get("PendingResolution")
                            .and_then(|v| v.get("round_space"))
                            != Some(&expected)
                        {
                            return Err("replay reservation metadata mismatch".into());
                        }
                    }
                }
                // A149 logs old enough to omit the annotation must reproduce
                // their historical counter totals. New logs must prove the
                // actual room addition from the replayed decision; the
                // annotation is neither a grant nor a worker action.
                let room_event = event
                    .payload
                    .get("PendingResolution")
                    .and_then(|v| v.get("room_construction"))
                    .map(|value| serde_json::from_value(value.clone()))
                    .transpose()
                    .map_err(|e| format!("invalid room construction event: {e}"))?;
                if let Some(pending) = self.pending.as_ref().filter(|p| p.is_a149_room_grant()) {
                    if player != pending.player || (!from_resume && room_event.is_some()) {
                        return Err("replay room construction metadata/player mismatch".into());
                    }
                    self.replay_pending_room_event(resolution, room_event.as_ref(), &event.after)?;
                } else if room_event.is_some() {
                    return Err("recorded room construction requires a real A149 grant".into());
                } else {
                    // Replay every other decision and its continuation unchanged.
                    self.resolve_pending_and_resume(resolution).map(|_| ())?;
                }
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that DID pause in the
    /// original game. Uses `apply_with_plans` (allow_pause=true) to match
    /// the pausing behavior, and expects the next event to be a
    /// `pending_resolution` that will resolve the pause.
    fn apply_recorded_with_pause(
        &mut self,
        event: &Event,
        stamp: PostWorkStamp,
        next: Option<&Event>,
    ) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Preserve the submitted detail and original pause contract.
                if stamp == PostWorkStamp::B060 && action.space != Space::Fishing {
                    return Err("recorded B060 decision requires Fishing".into());
                }
                let transition = self.apply_work_with_pause_options(
                    action,
                    harvest_plans.clone(),
                    breeding_plans.clone(),
                    &SimpleHarvestDetails,
                    WorkResolution::ReplayPaused {
                        offer_trigger_order: stamp == PostWorkStamp::None,
                    },
                )?;
                if stamp == PostWorkStamp::B060
                    && !matches!(&transition, Transition::Paused(pending) if pending.is_b060_fishing_offer())
                {
                    return Err("recorded B060 decision does not match Fishing".into());
                }
                if stamp == PostWorkStamp::Default {
                    let Transition::Paused(pending) = &transition else {
                        return Err("recorded automatic post-work mode did not pause".into());
                    };
                    if !matches!(
                        pending.continuation,
                        crate::pending::Continuation::PostWork { .. }
                    ) {
                        return Err("recorded automatic decision is not post-work".into());
                    }
                    let expected = pending
                        .headless_default_resolution()
                        .filter(|_| !pending.is_b060_fishing_offer())
                        .ok_or("recorded post-work choice has no supported default")?;
                    let following =
                        next.ok_or("recorded default post-work resolution is required")?;
                    let decoded: RecordedAction = serde_json::from_value(following.payload.clone())
                        .map_err(|err| err.to_string())?;
                    if following.player != Some(pending.player)
                        || !matches!(decoded, RecordedAction::PendingResolution {
                            player, decision_id, resolution, from_resume: true, ..
                        } if player == pending.player && decision_id == pending.id && resolution == expected)
                    {
                        return Err("recorded default post-work resolution is required".into());
                    }
                }
                // The work event's `after` hash should be the paused state (if paused)
                // or the final state (if completed). Since we detected a pending_resolution
                // next, we expect a pause.
                if transition == Transition::Completed
                    && (harvest_plans.is_some() || breeding_plans.is_some())
                {
                    return Err("replay harvest decisions missing or unexpected".into());
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in with-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that did NOT pause in the
    /// original game. Uses `apply_with_harvest_policy` (allow_pause=false) to
    /// match the one-shot apply behavior. Used for work events without a
    /// following pending_resolution, and for all free/pending_resolution events.
    fn apply_recorded_no_pause(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                self.apply_work_with_pause_options(
                    action,
                    harvest_plans,
                    breeding_plans,
                    &SimpleHarvestDetails,
                    WorkResolution::ReplayComplete,
                )?;
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in no-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }
}
/// This is the single implementation shared by `next_worker_or_round`
/// and the validation layer (`check_incremental`/`check_free_action`).
/// Returns the index of the next player who has not placed all their workers,
/// or `n` (player count) if all players have placed their quota (round should advance).
pub fn expected_active_player(
    start_player: usize,
    workers_placed: &[u8],
    work_quota: &[u8],
) -> usize {
    let n = workers_placed.len();
    let mut next = start_player;
    for _ in 0..n {
        next = (next + 1) % n;
        if workers_placed[next] < work_quota[next] {
            return next;
        }
    }
    n // all players have placed their quota
}

impl Game {
    /// Resolve one already-removed reservation. The caller snapshots the game,
    /// so a rejected choice rolls back the removal and any resource changes.
    /// Card-stacking vocabulary: create the on-play token stacks a played
    /// card declares (`CardEffect::CardStackLoad`). Called from every play
    /// executor arm once the card sits in the played zone, so the full game
    /// state — including the registry keyed by (player, card_id) — is
    /// available. Stacks are created non-empty: the effect always lists its
    /// tokens, and an empty declaration would register an entry the state
    /// validator rejects. Replaying a play reconstructs the identical stack.
    /// `pub(crate)`: the "Major or Minor Improvement" pending-resume play path
    /// (`model.rs::apply_pending_resolution`) is a play executor arm too.
    pub(crate) fn load_played_card_stacks(&mut self, player: usize, card_id: &str) {
        if !self.card_set.enabled() {
            return;
        }
        let Some(card) = self.card_set.definition(card_id) else {
            return;
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::CardStackLoad { tokens } = effect {
                if tokens.is_empty() {
                    continue;
                }
                let key = CardStackKey {
                    player,
                    card_id: card_id.to_string(),
                };
                self.public
                    .card_stacks
                    .insert(key, CardStack::new_stack(tokens.clone()));
            }
        }
    }
    pub(crate) fn execute_round_space_delivery(
        &mut self,
        player: usize,
        delivery: crate::model::RoundSpaceDelivery,
        detail: Option<&Detail>,
    ) -> Result<()> {
        use crate::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
        let action = delivery.action.ok_or("reservation has no action")?;
        if let RoundSpaceAction::BuildRoom {
            required_house: Some(house),
        } = &action
        {
            if self.public.players[player].house != *house {
                return if detail.is_none() {
                    Ok(())
                } else {
                    Err("reservation condition not met".into())
                };
            }
        }
        match delivery.payload {
            RoundSpacePayload::Good { good, amount } => {
                let supply = &mut self.public.players[player].supply;
                let total = supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                supply.set(good, total);
            }
            RoundSpacePayload::Animal { animal, amount } => {
                let plan = crate::card_events::auto_animal_plan(
                    &self.public.players[player],
                    animal,
                    amount,
                );
                place_animals(
                    &mut self.public.players[player],
                    &plan,
                    amount,
                    &self.card_set.definitions,
                )?;
            }
            _ => {}
        }
        let Some(detail) = detail else { return Ok(()) };
        match (&action, detail) {
            (RoundSpaceAction::BuildStable, Detail::Build { rooms, stables })
                if rooms.is_empty() && stables.len() == 1 =>
            {
                build_stable_with_wood(&mut self.public.players[player], stables[0], 0)
            }
            (RoundSpaceAction::BuildRoom { .. }, Detail::Build { rooms, stables })
                if rooms.len() == 1 && stables.is_empty() =>
            {
                let p = &mut self.public.players[player];
                let i = rooms[0];
                if i >= FARM_CELLS
                    || !matches!(p.farm[i].tile, Tile::Empty)
                    || p.farm[i].stable
                    || !neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Room))
                {
                    return Err("room location illegal".into());
                }
                p.farm[i].tile = Tile::Room;
                Ok(())
            }
            (RoundSpaceAction::Plow { food_cost }, Detail::Plow { cell }) => {
                let p = &mut self.public.players[player];
                p.supply.pay(Good::Food, *food_cost)?;
                plow(p, *cell)
            }
            (RoundSpaceAction::ChooseAction { options }, detail) => {
                let effective_detail = match detail {
                    Detail::WithCostSubstitution { detail: inner, .. } => {
                        if matches!(inner.as_ref(), Detail::WithCostSubstitution { .. }) {
                            return Err("nested cost substitution details are not allowed".into());
                        }
                        inner.as_ref()
                    }
                    other => other,
                };
                let (required, space) = match effective_detail {
                    Detail::Sow { bake: 0, .. } => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::SowDetailed { baking, .. } if baking.is_empty() => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::Fence { .. } | Detail::FenceDetailed { .. } => {
                        (RoundSpaceGrantedAction::Fence, Space::Fencing)
                    }
                    Detail::PlayMinor { card_id }
                        if options.contains(&RoundSpaceGrantedAction::MinorImprovement) =>
                    {
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            true,
                            None,
                        )?;
                        return Ok(());
                    }
                    Detail::PlayMinor { .. }
                    | Detail::PlayMinorChoice { .. }
                    | Detail::PlayMinorWithPlow { .. }
                    | Detail::PlayMinorWithRoundSpaces { .. }
                    | Detail::PlayMinorCostOption { .. } => (
                        RoundSpaceGrantedAction::MinorImprovement,
                        Space::MajorImprovement,
                    ),
                    Detail::PlayOccupationWithRoundSpaces { card_id, rounds }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        let temporary = selected_round_space_card_set(
                            &self.card_set,
                            card_id,
                            self.public.round,
                            rounds,
                        )?;
                        let original =
                            std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
                        let nested = crate::model::RoundSpaceDelivery {
                            card_id: delivery.card_id.clone(),
                            payload: RoundSpacePayload::Marker,
                            action: Some(action.clone()),
                        };
                        let result = self.execute_round_space_delivery(
                            player,
                            nested,
                            Some(&Detail::PlayOccupation {
                                card_id: card_id.clone(),
                            }),
                        );
                        self.card_set = original;
                        return result;
                    }
                    Detail::PlayOccupationChoice { card_id, option }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        let double_spec: Option<(u8, Vec<Good>)> =
                            card.effects.iter().find_map(|e| {
                                match e {
                                crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                                    max_round,
                                    goods,
                                } => Some((*max_round, goods.clone())),
                                _ => None,
                            }
                            });
                        let (max_round, goods) =
                            double_spec.ok_or("card does not offer an occupation choice")?;
                        if *option >= goods.len() {
                            return Err("occupation choice index out of range".into());
                        }
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::Occupation,
                            0,
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        if self.public.round <= max_round {
                            let good = goods[*option];
                            let cur = self.public.players[player].supply.get(good);
                            self.public.players[player].supply.gain(good, cur);
                        }
                        return Ok(());
                    }
                    Detail::PlayOccupation { card_id }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::Occupation,
                            0,
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        return Ok(());
                    }
                    _ => return Err("detail does not match a granted action".into()),
                };
                if !options.contains(&required) {
                    return Err("action not granted by reservation".into());
                }
                if required == RoundSpaceGrantedAction::Sow {
                    self.dispatch_granted_sow_effects(player, detail, true)?;
                }
                self.execute_work(
                    player,
                    &Action {
                        space,
                        detail: detail.clone(),
                    },
                )?;
                if required == RoundSpaceGrantedAction::Sow {
                    self.dispatch_granted_sow_effects(player, detail, false)?;
                }
                Ok(())
            }
            _ => Err("detail does not match reservation".into()),
        }
    }

    fn dispatch_granted_sow_effects(
        &mut self,
        player: usize,
        detail: &Detail,
        before: bool,
    ) -> Result<()> {
        // Legacy effects share WorkerPlaced dispatch. Filter to the applicable
        // sow timing so no worker-space effect fires for a worker-free action.
        let mut sow_cards = (*self.card_set).clone();
        for card in &mut sow_cards.definitions {
            card.effects.retain(|effect| {
                if before {
                    matches!(effect, crate::cards::CardEffect::AfterSowGain { .. })
                } else {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterSowGainPerDistinctCrop { .. }
                        | crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
                    )
                }
            });
        }
        crate::card_events::dispatch_after_worker_with_accumulations(
            &sow_cards,
            player,
            Space::GrainUtilization,
            Some(detail.clone()),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            self.public.start_player,
            &self.public.used,
            &mut self.public.accumulations,
            &self.public.animal_accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            false,
            &mut self.public.well_food_schedule,
        )?;
        Ok(())
    }

    pub(crate) fn next_worker_or_round(
        &mut self,
        feeding: Option<&[FeedingPlan]>,
        breeding: Option<&[BreedingPlan]>,
    ) -> Result<()> {
        let n = self.public.players.len();
        let next = expected_active_player(
            self.public.active_player,
            &self.public.workers_placed,
            &self.public.work_quota,
        );
        if next < n {
            self.public.active_player = next;
            self.free_actions_this_turn = 0;
            self.card_uses_turn.clear();
            return Ok(());
        }
        // B117 情報屋 / B160 飲み屋の亭主: the work phase ends here — every
        // player placed their quota — and the printed trigger resolves
        // BEFORE the harvest starts. `public.used` still holds this round's
        // occupied spaces for B160's all-spaces-occupied condition.
        if self.card_set.enabled() {
            self.dispatch_work_phase_end()?;
        }
        self.run_pre_harvest_returning_home_stages()?;
        // Return card-hosted workers (Issue #593: D103 Canal Boatman)
        let _ = crate::worker_relocation::return_card_hosted_workers(&mut self.public);
        if HARVEST_ROUNDS.contains(&self.public.round) {
            self.harvest(
                feeding.ok_or("missing feeding decisions")?,
                breeding.ok_or("missing breeding decisions")?,
            )?;
            if self.pending.is_some() {
                return Ok(());
            }
        }
        self.run_post_harvest_round_end_stage()?;
        // C084 ライ麦飼料 family (A084/C084/D167): the round has fully
        // resolved (workers placed, harvest done). The dispatch fires in
        // every round; each card's own condition (non-harvest rounds only)
        // gates whether anything happens.
        if self.card_set.enabled() {
            self.dispatch_round_end()?;
        }
        // A165 猪飼い (Pig Breeder): the round-12-end species-specific extra
        // breed resolves on this same boundary, after the ordinary round-end
        // dispatch and while the round counter still holds 12. An open pending
        // decision means the boundary has not finished resolving; the resumed
        // pass reruns it, and the rule's once-per-game flag keeps the breed to
        // exactly one offspring.
        if self.card_set.enabled() && self.pending.is_none() {
            self.resolve_round_end_extra_breeds_for_owners()?;
        }
        if self.public.round == 14 {
            self.public.finished = true
        } else {
            self.start_round()?;
        }
        Ok(())
    }
    /// Regular, resumed and harvest-preview work share this boundary. A
    /// reservation calls execute_work directly: its decision owns the delta.
    pub(crate) fn execute_worker_with_field_gains(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<()> {
        use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};
        crate::card_events::grant_placement_income(
            &self.card_set,
            &mut self.public,
            before.id,
            action.space,
            &mut self.event_budget,
            &self.card_use_limits,
        )?;
        self.execute_work(before.id, action)?;
        crate::card_events::settle_family_growth(self, before.id, before.family)?;
        let source = match action.space {
            Space::Farmland | Space::Cultivation => FieldGainSource::PlowAction,
            _ => FieldGainSource::CardPlow,
        };
        let chosen = action.detail.chosen_field_order().unwrap_or_default();
        settle_field_gains(
            &self.card_set,
            &mut self.public.players,
            before,
            self.public.round,
            source,
            chosen,
        )
    }

    pub(crate) fn execute_work(&mut self, id: usize, act: &Action) -> Result<()> {
        let space = act.space;
        let detail = &act.detail;
        if let Detail::WithCostSubstitution {
            detail: inner,
            plan,
        } = detail
        {
            if matches!(inner.as_ref(), Detail::WithCostSubstitution { .. }) {
                return Err("nested cost substitution details are not allowed".into());
            }
            return self.execute_work_with_substitution(id, space, inner, Some(plan));
        }
        self.execute_work_with_substitution(id, space, detail, None)
    }

    fn pay_for_card_play(
        &mut self,
        player: usize,
        card_id: &str,
        kind: crate::cards::CardKind,
        extra_food: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    ) -> Result<()> {
        self.pay_for_card_play_with_cost_option(
            player,
            card_id,
            kind,
            extra_food,
            substitution_plan,
            None,
        )
    }

    fn pay_for_card_play_with_cost_option(
        &mut self,
        player: usize,
        card_id: &str,
        kind: crate::cards::CardKind,
        extra_food: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        cost_option: Option<usize>,
    ) -> Result<()> {
        let context = crate::cards::CardPlayContext::with_worker_spaces(
            self.public.round,
            self.public.used_by_player.get(player),
        )
        .with_card_counters(self.public.card_accumulations.get(&player));
        crate::cards::play_validate_pay_with_plan(crate::cards::PlayValidatePayArgs {
            set: &self.card_set,
            hand: &mut self.cards.hands[player],
            player: &mut self.public.players[player],
            id: card_id,
            kind,
            context,
            extra_food,
            substitution_plan,
            cost_option,
        })
    }

    fn execute_work_with_substitution(
        &mut self,
        id: usize,
        space: Space,
        detail: &Detail,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    ) -> Result<()> {
        // Keep the old 1:1 payment wrapper independent: on redevelopment it
        // pays only for the improvement/fences after the renovation.
        let (detail, wood_sites, wood_renovation) = match detail {
            Detail::WithConstructionPayment { detail, payment } => {
                match (space, detail.as_ref(), payment) {
                    (
                        Space::FarmExpansion,
                        Detail::Build { rooms, .. },
                        ConstructionPayment::Rooms { wood_sites },
                    ) => {
                        check_wood_sites(rooms, wood_sites)?;
                        (detail.as_ref(), wood_sites.as_slice(), false)
                    }
                    (
                        Space::HouseRedevelopment | Space::FarmRedevelopment,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. },
                        ConstructionPayment::Renovation,
                    ) => (detail.as_ref(), &[][..], true),
                    _ => return Err("construction payment is not valid for this action".into()),
                }
            }
            _ => (detail, &[][..], false),
        };
        if matches!(detail, Detail::DayLaborerGain(_)) && space != Space::DayLaborer {
            return Err("worker gain requires Day Laborer".into());
        }
        if let Detail::PlayMinorWithPlow { card_id, cells } = detail {
            let ordinary = match space {
                Space::MeetingPlace | Space::MajorImprovement => Detail::PlayMinor {
                    card_id: card_id.clone(),
                },
                Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => Detail::GrowWithMinor {
                    card_id: card_id.clone(),
                },
                _ => return Err("field choice is not valid at this action".into()),
            };
            let mut temporary = (*self.card_set).clone();
            let card = temporary
                .definitions
                .iter_mut()
                .find(|c| c.id == *card_id)
                .ok_or("unknown card")?;
            let (maximum, chosen) = card
                .effects
                .iter_mut()
                .find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayPlowUpTo { maximum, sites } => {
                        Some((*maximum, sites))
                    }
                    _ => None,
                })
                .ok_or("card does not offer field placement")?;
            if cells.len() > usize::from(maximum) {
                return Err("too many fields chosen".into());
            }
            *chosen = Some(cells.clone());
            let original = std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
            let result =
                self.execute_work_with_substitution(id, space, &ordinary, substitution_plan);
            self.card_set = original;
            return result;
        }
        if let Detail::PlayMinorRoundSpaceOrder {
            card_id,
            first_payload,
        } = detail
        {
            if !matches!(space, Space::MeetingPlace | Space::MajorImprovement) {
                return Err("round-space order choice is not valid at this action".into());
            }
            let temporary =
                selected_round_space_order_card_set(&self.card_set, card_id, *first_payload)?;
            let original = std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
            let ordinary = Detail::PlayMinor {
                card_id: card_id.clone(),
            };
            let result =
                self.execute_work_with_substitution(id, space, &ordinary, substitution_plan);
            self.card_set = original;
            return result;
        }
        if let Detail::PlayMinorWithRoundSpaces { card_id, rounds }
        | Detail::PlayOccupationWithRoundSpaces { card_id, rounds } = detail
        {
            let ordinary = match detail {
                Detail::PlayMinorWithRoundSpaces { .. }
                    if matches!(space, Space::MeetingPlace | Space::MajorImprovement) =>
                {
                    Detail::PlayMinor {
                        card_id: card_id.clone(),
                    }
                }
                Detail::PlayOccupationWithRoundSpaces { .. }
                    if matches!(space, Space::Lessons | Space::ExtraLessons) =>
                {
                    Detail::PlayOccupation {
                        card_id: card_id.clone(),
                    }
                }
                _ => return Err("round-space card selection is not valid at this action".into()),
            };
            let temporary =
                selected_round_space_card_set(&self.card_set, card_id, self.public.round, rounds)?;
            let original = std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
            let result =
                self.execute_work_with_substitution(id, space, &ordinary, substitution_plan);
            self.card_set = original;
            return result;
        }
        if substitution_plan.is_some_and(|plan| !plan.is_empty()) {
            let supports_substitution = matches!(
                (space, detail),
                (
                    Space::MeetingPlace,
                    Detail::PlayMinor { .. }
                        | Detail::PlayMinorChoice { .. }
                        | Detail::Buy { .. }
                        | Detail::BuyDetailed { .. }
                        | Detail::BuyWithMode { .. }
                ) | (
                    Space::Lessons | Space::ExtraLessons,
                    Detail::PlayOccupation { .. } | Detail::PlayOccupationChoice { .. }
                ) | (
                    Space::Fencing,
                    Detail::Fence { .. } | Detail::FenceDetailed { .. }
                ) | (
                    Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth,
                    Detail::GrowWithMinor { .. }
                ) | (
                    Space::MajorImprovement,
                    Detail::PlayMinor { .. }
                        | Detail::PlayMinorChoice { .. }
                        | Detail::Buy { .. }
                        | Detail::BuyDetailed { .. }
                        | Detail::BuyWithMode { .. }
                ) | (
                    Space::HouseRedevelopment,
                    Detail::Renovate {
                        bonus_improvement: Some(_),
                        ..
                    } | Detail::RenovateDetailed {
                        bonus_improvement: Some(_),
                        ..
                    }
                )
            ) || matches!(
                (space, detail),
                (
                    Space::FarmRedevelopment,
                    Detail::Renovate { pastures, .. } | Detail::RenovateDetailed { pastures, .. }
                ) if !pastures.is_empty()
            );
            if !supports_substitution {
                return Err("cost substitution is not supported for this action".into());
            }
        }
        let p = &mut self.public.players[id];
        match space {
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers => {
                require_none(detail)?;
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                let (kind, _) = space
                    .accumulation_for(self.config.players)
                    .ok_or("not an accumulation space")?;
                p.supply.gain(kind, n);
            }
            Space::MeetingPlace => {
                // Handle card play first (before borrowing p for the rest).
                // PlayMinor is valid even when the card set is disabled: the
                // legacy main-branch semantics accept the detail and rely on
                // cards::play to reject plays when no set exists.
                match detail {
                    Detail::None => {}
                    Detail::PlayMinor { card_id } | Detail::PlayMinorCostOption { card_id, .. }
                        if self.card_set.enabled() =>
                    {
                        let cost_option = match detail {
                            Detail::PlayMinorCostOption { cost_option, .. } => Some(*cost_option),
                            _ => None,
                        };
                        // Fail closed (same rule as the MajorImprovement arm).
                        if let Some(card) = self.card_set.definition(card_id) {
                            let choice_effects = card
                                .effects
                                .iter()
                                .filter(|e| {
                                    matches!(
                                        e,
                                        crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                            | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayPayAlternativeCost {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayBuyAnimalWithFood {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                            | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                                                ..
                                            }
                                    )
                                })
                                .count();
                            if choice_effects > 0 {
                                return Err(
                                    "card requires a choice: use PlayMinorChoice with the chosen option"
                                        .into(),
                                );
                            }
                        }
                        // Validate and pay costs
                        self.pay_for_card_play_with_cost_option(
                            id,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            substitution_plan,
                            cost_option,
                        )?;
                        // Canonical zone move: hand -> played (2016 Lookout p.6)
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                        self.load_played_card_stacks(id, card_id);
                        // Dispatch Replace/Before phases for the new card only
                        // MeetingPlace + PlayMinor is a "Minor Improvement" action → improvement action path
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            id,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            true, // is_improvement_action
                            Some(space),
                        )?;
                        self.apply_post_play_engine_effects(id, card_id)?;
                    }
                    Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                        // Same chain as the MajorImprovement arm: option
                        // index is action data (validated against the card's
                        // OnPlayChoiceGain option list), applied after the
                        // dispatcher's Before scan.
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        let choice_options: Option<Vec<crate::cards::ChoiceGainOption>> =
                            card.effects.iter().find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                    Some(options.clone())
                                }
                                _ => None,
                            });
                        let return_stables_spec: Option<(u32, Good, u32)> =
                            card.effects.iter().find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                    max_stables,
                                    good,
                                    amount_per_stable,
                                } => Some((*max_stables, *good, *amount_per_stable)),
                                _ => None,
                            });
                        if let Some(ref options) = choice_options {
                            if options.is_empty() {
                                return Err("card does not offer an on-play choice".into());
                            }
                            if *option >= options.len() {
                                return Err("on-play choice index out of range".into());
                            }
                        } else if let Some((max_stables, _, _)) = return_stables_spec {
                            if *option > max_stables as usize {
                                return Err("on-play choice index out of range".into());
                            }
                            if *option > self.public.players[id].occupied_stables() {
                                return Err("not enough stables on farm to return".into());
                            }
                        } else if crate::cards::has_minor_choice(card) {
                            // Pay the explicit alternative after the normal pre-cost
                            // income has been credited, so that wood can fund the choice.
                            if !matches!(card_id.as_str(), "A064" | "C044") {
                                crate::cards::validate_minor_choice(
                                    card,
                                    &self.public.players[id],
                                    *option,
                                )?;
                            }
                        } else {
                            return Err("card does not offer an on-play choice".into());
                        }
                        self.pay_for_card_play(
                            id,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            substitution_plan,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                        self.load_played_card_stacks(id, card_id);
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            id,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                            Some(space),
                        )?;
                        // Points were applied centrally by dispatch_play; do not
                        // apply them a second time on this choice-play path.
                        // An explicit alternative payment rides the same option
                        // index as the chosen gain (C040 ズタ袋 pairs
                        // OnPlayPayAlternativeCost with OnPlayChoiceGain), so
                        // settle the payment before the gain. Cards carrying
                        // only one of the two effects behave as before.
                        if let Some(card) = self.card_set.definition(card_id).cloned() {
                            if crate::cards::has_minor_choice(&card) {
                                crate::cards::apply_minor_choice(
                                    &self.card_set.definitions,
                                    &card,
                                    &mut self.public.players[id],
                                    *option,
                                )?;
                            }
                        }
                        if let Some(ref options) = choice_options {
                            crate::cards::apply_choice_gain(
                                &mut self.public.players[id],
                                options,
                                *option,
                            )?;
                        } else if let Some((max_stables, good, amount_per_stable)) =
                            return_stables_spec
                        {
                            crate::cards::apply_return_stables_for_good(
                                &mut self.public.players[id],
                                max_stables,
                                good,
                                amount_per_stable,
                                *option,
                            )?;
                        }
                    }
                    Detail::Buy {
                        improvement,
                        instant_bake,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) && !crate::alt_action_access::major_access_rule_allows(
                            p,
                            *improvement,
                            crate::alt_action_access::ActionSourceKind::MinorImprovement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                        )?;
                    }
                    Detail::BuyDetailed {
                        improvement,
                        instant_baking,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                        )?;
                    }
                    Detail::BuyWithMode {
                        improvement,
                        instant_baking,
                        mode,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: *mode,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                        )?;
                    }
                    _ => return Err("invalid starting-player details".into()),
                }
                // Now handle the rest of the action
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                self.public.players[id].supply.food += n;
                self.public.start_player = id;
            }
            Space::Lessons | Space::ExtraLessons => {
                // Occupation play: Lessons requires an occupation selection.
                // (2016 Lookout p.8: multiple card effects → active player's
                // chosen order; here the play IS the selection.)
                let (card_id, chosen_option) = match detail {
                    Detail::PlayOccupation { card_id } => (card_id, None),
                    Detail::PlayOccupationChoice { card_id, option } => (card_id, Some(*option)),
                    _ => return Err("occupation selection required".into()),
                };
                if let Some(card) = self.card_set.definition(card_id) {
                    let double_spec: Option<(u8, Vec<Good>)> =
                        card.effects.iter().find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                                max_round,
                                goods,
                            } => Some((*max_round, goods.clone())),
                            _ => None,
                        });
                    if let Some((max_round, goods)) = double_spec {
                        if let Some(opt) = chosen_option {
                            if opt >= goods.len() {
                                return Err("occupation choice index out of range".into());
                            }
                        } else if self.public.round <= max_round {
                            return Err(
                                "card requires a choice: use PlayOccupationChoice with the chosen option"
                                    .into(),
                            );
                        }
                    } else if chosen_option.is_some() {
                        return Err("card does not offer an occupation choice".into());
                    }
                }
                let count = self.public.players[id]
                    .played_cards
                    .iter()
                    .filter(|pid| {
                        self.card_set
                            .definition(pid)
                            .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(count > 0)
                } else if self.config.players == 3 || count >= 2 {
                    2
                } else {
                    1
                };
                self.pay_for_card_play(
                    id,
                    card_id,
                    crate::cards::CardKind::Occupation,
                    fee,
                    substitution_plan,
                )?;
                // Canonical zone move: hand -> played (2016 Lookout p.6)
                let mut ctx = CardMoveCtx {
                    cards: &mut self.cards,
                    players: &mut self.public.players,
                    improvement_market: &mut self.public.improvement_market,
                };
                play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                self.load_played_card_stacks(id, card_id);
                // Dispatch Replace/Before phases for the new card only
                // Lessons/ExtraLessons + PlayOccupation is an occupation action → NOT improvement action path
                dispatch_play_with_accumulations_and_space(
                    &self.card_set,
                    id,
                    card_id,
                    fee,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.card_accumulations,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    &self.public.used,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                    false, // is_improvement_action
                    Some(space),
                )?;
                if let Some(opt) = chosen_option {
                    if let Some(card) = self.card_set.definition(card_id) {
                        if let Some((max_round, goods)) =
                            card.effects.iter().find_map(|e| {
                                match e {
                                crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                                    max_round,
                                    goods,
                                } => Some((*max_round, goods)),
                                _ => None,
                            }
                            })
                        {
                            if self.public.round <= max_round {
                                let good = goods[opt];
                                let cur = self.public.players[id].supply.get(good);
                                self.public.players[id].supply.gain(good, cur);
                            }
                        }
                    }
                }
            }
            Space::DayLaborer => {
                if let Detail::DayLaborerGain(good) = detail {
                    // Validate against actual played cards before changing the
                    // supply. The normal After phase grants the reward once,
                    // including when the player first chooses a trigger order.
                    let allowed = p.played_cards.iter().any(|id| {
                        self.card_set.definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    crate::cards::CardEffect::AfterWorkerRoundGatedGain { rule }
                                        if &rule.card_id == id
                                            && rule.selected_gain(space, self.public.round, Some(*good)).is_some()
                                )
                            })
                        })
                    });
                    if !allowed {
                        return Err("worker gain not available for this player and round".into());
                    }
                } else {
                    require_none(detail)?;
                }
                p.supply.food += 2;
            }
            Space::GrainSeeds => {
                require_none(detail)?;
                p.supply.grain += 1;
            }
            Space::VegetableSeeds => {
                require_none(detail)?;
                p.supply.vegetable += 1;
            }
            Space::ResourceMarket => {
                match (self.config.players, detail) {
                    (2, Detail::None) => p.supply.stone += 1,
                    (3, Detail::MarketChoice(Good::Reed)) => p.supply.reed += 1,
                    (3, Detail::MarketChoice(Good::Stone)) => p.supply.stone += 1,
                    (4, Detail::None) => {
                        p.supply.reed += 1;
                        p.supply.stone += 1;
                    }
                    _ => return Err("incorrect resource market selection".into()),
                }
                p.supply.food += 1;
            }
            Space::Farmland => match detail {
                Detail::Plow { cell } => plow(p, *cell)?,
                Detail::PlowTwo { cells } if may_plow_two(p, &self.card_set.definitions) => {
                    for &cell in cells {
                        plow(p, cell)?;
                    }
                }
                _ => return Err("plow details required".into()),
            },
            Space::FarmExpansion => {
                if let Detail::Build { rooms, stables } = detail {
                    if rooms.is_empty() && stables.is_empty() {
                        return Err("build at least one item".into());
                    }
                    let reserved_wood = (stables.len() as u32).saturating_mul(2);
                    if rooms.len() >= 2 && p.played_cards.iter().any(|id| id == "A014") {
                        build_room_bundle(
                            p,
                            rooms,
                            wood_sites,
                            0,
                            Some(&self.card_set),
                            Some(self.public.round),
                            true,
                        )?;
                    } else {
                        for (idx, &i) in rooms.iter().enumerate() {
                            if wood_sites.contains(&i) {
                                build_room_paid_at_round(
                                    p,
                                    i,
                                    Some(&self.card_set),
                                    Some(self.public.round),
                                )?;
                            } else {
                                build_room_for_batch(
                                    p,
                                    i,
                                    rooms.len() - idx,
                                    reserved_wood,
                                    Some(self.public.round),
                                )?;
                            }
                        }
                    }
                    let has_c056 = p.played_cards.iter().any(|id| id == "C056");
                    let mut clay_stable_used = false;
                    for (idx, &i) in stables.iter().enumerate() {
                        let remaining_stables = (stables.len() - idx) as u32;
                        if has_c056
                            && !clay_stable_used
                            && p.supply.clay >= 1
                            && p.supply.wood < 2 * remaining_stables
                        {
                            build_stable_with_clay(p, i, 1)?;
                            clay_stable_used = true;
                        } else {
                            build_stable(p, i)?;
                        }
                    }
                } else {
                    return Err("build details required".into());
                }
            }
            Space::Fencing => match detail {
                Detail::Fence { pastures } => {
                    build_pastures_with_plan(p, pastures, None, substitution_plan)?
                }
                Detail::FenceDetailed {
                    pastures,
                    occupancy,
                } => build_pastures_with_plan(p, pastures, Some(occupancy), substitution_plan)?,
                _ => return Err("pasture details required".into()),
            },
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                // Round gate for ModestFamilyGrowth must be checked BEFORE any card play
                // (legacy semantics: gate error before paying costs)
                if space == Space::ModestFamilyGrowth && self.public.round < 5 {
                    return Err("modest family growth is only available from round 5".into());
                }
                // Get player reference first for grow check
                let round = self.public.round;
                let p = &mut self.public.players[id];
                // Family growth condition check BEFORE card play (2016 Lookout rules:
                // "family growth first, then minor improvement").
                // The card's own housing space (e.g., B010) must NOT count for this action's room check.
                grow(p, true, round)?;
                // Growth offers the same explicit alternatives as a normal minor purchase.
                let growth_minor = match detail {
                    Detail::GrowWithMinor { card_id }
                        if matches!(card_id.as_str(), "A064" | "C044") =>
                    {
                        return Err(format!("{card_id} requires a selected payment"));
                    }
                    Detail::GrowWithMinor { card_id } => Some((card_id, None)),
                    Detail::PlayMinorChoice { card_id, option }
                        if matches!(card_id.as_str(), "A064" | "C044") =>
                    {
                        Some((card_id, Some(*option)))
                    }
                    _ => None,
                };
                if let Some((card_id, payment)) = growth_minor {
                    if !self.card_set.enabled() {
                        return Err("card set not enabled for GrowWithMinor".into());
                    }
                    // Validate and pay costs
                    self.pay_for_card_play(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                    )?;
                    if let Some(option) = payment {
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        crate::cards::apply_minor_choice(
                            &self.card_set.definitions,
                            card,
                            &mut self.public.players[id],
                            option,
                        )?;
                    }
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    // FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor is a family growth action → NOT improvement action path
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false, // is_improvement_action
                        Some(space),
                    )?;
                    self.apply_post_play_engine_effects(id, card_id)?;
                } else if !matches!(detail, Detail::None) {
                    return Err("invalid growth details".into());
                }
            }
            Space::FamilyGrowthNoRoom => {
                let round = self.public.round;
                let p = &mut self.public.players[id];
                require_none(detail)?;
                grow(p, false, round)?;
            }
            Space::GrainUtilization => match detail {
                Detail::Sow { plantings, bake } => {
                    if plantings.is_empty() && *bake == 0 {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::GrainUtilization),
                            true,
                            plantings,
                            &[],
                        )
                    });
                    if *bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_bread(&mut self.public.players[id], *bake)?;
                    // After-sow trigger fires once the sow resolved (official timing:
                    // after each Sow). An action that only baked never sowed and never fires it.
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
                Detail::SowDetailed { plantings, baking } => {
                    if plantings.is_empty() && baking.is_empty() {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::GrainUtilization),
                            true,
                            plantings,
                            &[],
                        )
                    });
                    if !baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_allocated(&mut self.public.players[id], baking)?;
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
                _ => return Err("sow/bake details required".into()),
            },
            Space::Cultivation => {
                let (newly_plowed, plantings) = match detail {
                    Detail::Cultivate {
                        plow: cell,
                        plantings,
                    } => (cell.as_slice(), plantings),
                    Detail::CultivateTwo { cells, plantings }
                        if may_plow_two(p, &self.card_set.definitions) =>
                    {
                        (cells.as_slice(), plantings)
                    }
                    _ => return Err("cultivation details required".into()),
                };
                if newly_plowed.is_empty() && plantings.is_empty() {
                    return Err("must cultivate".into());
                }
                {
                    for &cell in newly_plowed {
                        plow(p, cell)?;
                    }
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::Cultivation),
                            true,
                            plantings,
                            newly_plowed,
                        )
                    });
                    // Cultivation's plow half is not a sow; the trigger needs
                    // at least one planting.
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
            }
            Space::MajorImprovement => match detail {
                // Handle card play first (before borrowing p for the rest)
                Detail::PlayMinor { card_id } | Detail::PlayMinorCostOption { card_id, .. }
                    if self.card_set.enabled() =>
                {
                    let cost_option = match detail {
                        Detail::PlayMinorCostOption { cost_option, .. } => Some(*cost_option),
                        _ => None,
                    };
                    // Fail closed: choice-requiring OnPlayChoiceGain cards
                    // (C007 刈り鋏) must be played through PlayMinorChoice so
                    // the chosen option is action data, never auto-resolved.
                    if let Some(card) = self.card_set.definition(card_id) {
                        let choice_effects =
                            card.effects
                                .iter()
                                .filter(|e| {
                                    matches!(
                                    e,
                                    crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                        | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayPayAlternativeCost {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayBuyAnimalWithFood {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                        | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                                            ..
                                        }
                                )
                                })
                                .count();
                        if choice_effects > 0 {
                            return Err(
                                "card requires a choice: use PlayMinorChoice with the chosen option"
                                    .into(),
                            );
                        }
                    }
                    // Validate and pay costs (use internal fn; cards::play does full legacy for direct callers)
                    self.pay_for_card_play_with_cost_option(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                        cost_option,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    // MajorImprovement + PlayMinor is a "Minor Improvement" action (on Major Improvement space) → improvement action path
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        true, // is_improvement_action
                        Some(space),
                    )?;
                    self.apply_post_play_engine_effects(id, card_id)?;
                }
                Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                    // Choice-requiring cards (C007 刈り鋏): validate the option
                    // index against the card's OnPlayChoiceGain options first,
                    // then run the same play chain; the chosen option is
                    // applied after the dispatcher's Before scan (which is a
                    // no-op for OnPlayChoiceGain).
                    let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                    let choice_options: Option<Vec<crate::cards::ChoiceGainOption>> =
                        card.effects.iter().find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                Some(options.clone())
                            }
                            _ => None,
                        });
                    let return_stables_spec: Option<(u32, Good, u32)> =
                        card.effects.iter().find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                max_stables,
                                good,
                                amount_per_stable,
                            } => Some((*max_stables, *good, *amount_per_stable)),
                            _ => None,
                        });
                    if let Some(ref options) = choice_options {
                        if options.is_empty() {
                            return Err("card does not offer an on-play choice".into());
                        }
                        if *option >= options.len() {
                            return Err("on-play choice index out of range".into());
                        }
                    } else if let Some((max_stables, _, _)) = return_stables_spec {
                        if *option > max_stables as usize {
                            return Err("on-play choice index out of range".into());
                        }
                        if *option > self.public.players[id].occupied_stables() {
                            return Err("not enough stables on farm to return".into());
                        }
                    } else if crate::cards::has_minor_choice(card) {
                        // Pay the explicit alternative after the normal pre-cost
                        // income has been credited, so that wood can fund the choice.
                        if !matches!(card_id.as_str(), "A064" | "C044") {
                            crate::cards::validate_minor_choice(
                                card,
                                &self.public.players[id],
                                *option,
                            )?;
                        }
                    } else {
                        return Err("card does not offer an on-play choice".into());
                    }
                    // Validate and pay costs
                    self.pay_for_card_play(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false,
                        Some(space),
                    )?;
                    // Apply the chosen on-play gain or stable-return option
                    // (C007/E076), after any explicit alternative payment that
                    // rides the same option index (C040 ズタ袋 pairs
                    // OnPlayPayAlternativeCost with OnPlayChoiceGain). Cards
                    // carrying only one of the two effects behave as before.
                    if let Some(card) = self.card_set.definition(card_id).cloned() {
                        if crate::cards::has_minor_choice(&card) {
                            crate::cards::apply_minor_choice(
                                &self.card_set.definitions,
                                &card,
                                &mut self.public.players[id],
                                *option,
                            )?;
                        }
                    }
                    if let Some(ref options) = choice_options {
                        crate::cards::apply_choice_gain(
                            &mut self.public.players[id],
                            options,
                            *option,
                        )?;
                    } else if let Some((max_stables, good, amount_per_stable)) = return_stables_spec
                    {
                        crate::cards::apply_return_stables_for_good(
                            &mut self.public.players[id],
                            max_stables,
                            good,
                            amount_per_stable,
                            *option,
                        )?;
                    }
                    self.apply_post_play_engine_effects(id, card_id)?;
                }
                Detail::Buy {
                    improvement,
                    instant_bake,
                } => {
                    if *instant_bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: *instant_bake,
                            allocation: None,
                            mode: PurchaseMode::Auto,
                            substitution_plan,
                            card_defs: &self.card_set.definitions,
                            via_minor: false,
                        },
                    )?;
                    crate::card_events::trigger_wares_salesman_for_building_resources(
                        &mut self.public.players,
                        &self.card_set,
                        crate::card_events::building_resources_converted_to_food_by_improvement(
                            *improvement,
                        ),
                        None,
                    );
                }
                Detail::BuyDetailed {
                    improvement,
                    instant_baking,
                } => {
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: PurchaseMode::Auto,
                            substitution_plan,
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
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: *mode,
                            substitution_plan,
                            card_defs: &self.card_set.definitions,
                            via_minor: false,
                        },
                    )?;
                }
                _ => return Err("improvement required".into()),
            },
            Space::HouseRedevelopment => match detail {
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if !pastures.is_empty() {
                        return Err("no fences on house redevelopment".into());
                    }
                    renovate_for_action(p, &self.card_set, wood_renovation)?;
                    if let Some(i) = bonus_improvement {
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_on_space(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *i,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: false,
                            },
                            Some(Space::HouseRedevelopment),
                        )?;
                    } else if *instant_bake > 0 {
                        return Err("instant bake without oven".into());
                    }
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if !pastures.is_empty() || occupancy.is_some() {
                        return Err("fencing is not allowed on house redevelopment".into());
                    }
                    renovate_for_action(p, &self.card_set, wood_renovation)?;
                    if let Some(improvement) = bonus_improvement {
                        if !instant_baking.is_empty() {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_on_space(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: *purchase_mode,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: false,
                            },
                            Some(Space::HouseRedevelopment),
                        )?;
                    } else if !instant_baking.is_empty() || *purchase_mode != PurchaseMode::Auto {
                        return Err(
                            "improvement detail supplied without a bonus improvement".into()
                        );
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::FarmRedevelopment => match detail {
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if bonus_improvement.is_some() || *instant_bake > 0 {
                        return Err("no improvement on farm redevelopment".into());
                    }
                    renovate_for_action(p, &self.card_set, wood_renovation)?;
                    if !pastures.is_empty() {
                        build_pastures_with_plan_on_space(
                            p,
                            pastures,
                            None,
                            substitution_plan,
                            Some(Space::FarmRedevelopment),
                        )?;
                    }
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if bonus_improvement.is_some()
                        || !instant_baking.is_empty()
                        || *purchase_mode != PurchaseMode::Auto
                        || (pastures.is_empty() && occupancy.is_some())
                    {
                        return Err("only fencing follows farm redevelopment".into());
                    }
                    renovate_for_action(p, &self.card_set, wood_renovation)?;
                    if !pastures.is_empty() {
                        build_pastures_with_plan_on_space(
                            p,
                            pastures,
                            occupancy.as_deref(),
                            substitution_plan,
                            Some(Space::FarmRedevelopment),
                        )?;
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket | Space::AnimalMarket => {
                if let Detail::Animals(plan) = detail {
                    let species = match space {
                        Space::SheepMarket => Some(Animal::Sheep),
                        Space::PigMarket => Some(Animal::Boar),
                        Space::CattleMarket => Some(Animal::Cattle),
                        _ => None,
                    };
                    if let Some(kind) = species {
                        if plan.animal != kind {
                            return Err("wrong species".into());
                        }
                    }
                    let quantity = if space == Space::AnimalMarket {
                        if plan.animal == Animal::Cattle {
                            p.supply.pay(Good::Food, 1)?;
                        } else if plan.animal == Animal::Sheep {
                            p.supply.food += 1;
                        }
                        1
                    } else {
                        self.public.animal_accumulations.remove(&space).unwrap_or(0)
                    };
                    place_animals(p, plan, quantity, &self.card_set.definitions)?;
                    // A153/B154: market/accumulation acquisition completed —
                    // the spec trigger `after_animal_acquisition` evaluates
                    // after every acquisition route.
                    crate::card_events::award_animal_acquisition_bonuses(&self.card_set, p)?;
                } else {
                    return Err("animal placement required".into());
                }
            }
        }
        // Collect any heterogeneous / bonus goods placed on this action space
        // (Issue #794: e.g. C093, C114, C130, D101, E015). Fast-paths when
        // `space_extra_goods` is empty.
        crate::accum_hetero_ops::collect_space_extra_goods(&mut self.public, id, space);
        // End of a worker action: a space that shrank during the action (a
        // field sown on under A011, grain spent under C086, a pasture removed
        // under B011/C012) has already returned its surplus animals to the
        // general supply.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }
    fn execute_free(&mut self, id: usize, act: &FreeAction) -> Result<()> {
        let p = &mut self.public.players[id];
        match act {
            FreeAction::ConvertCrop { good, quantity } => {
                if !matches!(good, Good::Grain | Good::Vegetable) || *quantity == 0 {
                    return Err("invalid crop conversion".into());
                }
                let food_per_good =
                    match good {
                        Good::Grain => 1,
                        Good::Vegetable => {
                            if p.improvements
                                .iter()
                                .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                            {
                                3
                            } else if p.improvements.iter().any(|i| {
                                matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)
                            }) {
                                2
                            } else {
                                1
                            }
                        }
                        _ => return Err("only raw grain/vegetables can be converted".into()),
                    };
                p.supply.pay(*good, *quantity)?;
                p.supply.gain(
                    Good::Food,
                    quantity.checked_mul(food_per_good).ok_or("food overflow")?,
                );
            }
            FreeAction::DiscardGood { good, quantity } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                p.supply.pay(*good, *quantity)?;
            }
            FreeAction::PlaceWoodOnCard { card_id, quantity } => {
                if *quantity == 0 {
                    return Err("place zero wood".into());
                }
                p.supply.pay(Good::Wood, *quantity)?;
                crate::card_animal_hold::store_wood(p, card_id, *quantity)?;
            }
            FreeAction::CookAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("cook zero".into());
                }
                let worth = cook_value(p, *animal).ok_or("no cooking improvement")?;
                take_animals(p, *animal, source, *quantity)?;
                p.supply.food += quantity * worth;
                if *animal == Animal::Sheep {
                    // D036 品種登録 (Breed Registry): converting sheep to food
                    // forfeits its bonus.
                    p.sheep_converted_to_food = true;
                }
                // D056 屠畜場 (Fatstock Stretcher): each cooking conversion of
                // a sheep or wild boar gains 1 additional food.
                crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus(p, *animal, *quantity);
            }
            FreeAction::DiscardAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                take_animals(p, *animal, source, *quantity)?;
            }
            FreeAction::RearrangeAnimals {
                pasture,
                stables,
                stable_extras,
                pet,
                cards,
            } => {
                rearrange_animals(
                    p,
                    pasture,
                    stables,
                    stable_extras,
                    *pet,
                    cards,
                    &self.card_set.definitions,
                )?;
                // A shrinking space (a field that was sown on, grain that was
                // spent, a pasture that was removed) returns its surplus
                // animals to the general supply immediately.
                crate::card_animal_hold::enforce_capacity(p, &self.card_set.definitions);
            }
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                payload,
            } => {
                self.execute_card_anytime(id, card_id, *effect_index, payload)?;
            }
        }
        // Same end-of-transaction guarantee as execute_work: any capacity that
        // shrank in this free action (spent grain, removed pasture) has
        // already returned its surplus animals.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }

    fn execute_card_anytime(
        &mut self,
        id: usize,
        card_id: &str,
        effect_index: u8,
        payload: &AnytimePayload,
    ) -> Result<()> {
        let window = self.current_action_window(id);
        if window == ActionWindow::Closed {
            return Err("anytime free action window is closed for this player".into());
        }
        if !self.public.players[id]
            .played_cards
            .iter()
            .any(|c| c == card_id)
        {
            return Err(format!("player {id} does not own played card {card_id}"));
        }
        let spec = self
            .card_set
            .definition(card_id)
            .and_then(|def| def.effects.get(usize::from(effect_index)))
            .and_then(|eff| match eff {
                crate::cards::CardEffect::Anytime(spec) => Some(spec.clone()),
                _ => None,
            })
            .ok_or_else(|| {
                format!("card {card_id} effect {effect_index} is not an anytime action")
            })?;
        if !spec
            .allowed_windows
            .iter()
            .any(|allowed| window.matches_spec(*allowed))
        {
            return Err("anytime card effect is not allowed in current action window".into());
        }
        if !self.anytime_frequency_available(id, card_id, spec.frequency) {
            return Err(format!("anytime card {card_id} frequency limit reached"));
        }

        match &spec.action {
            crate::cards::AnytimeActionKind::ExchangeFarmAnimal(rule) => {
                let AnytimePayload::FarmAnimalExchange(choice) = payload else {
                    return Err("expected farm animal exchange choice".into());
                };
                if rule.card_id != card_id {
                    return Err("farm animal exchange card mismatch".into());
                }
                rule.apply_choice(
                    &mut self.public.players[id],
                    choice,
                    &self.card_set.definitions,
                )?;
            }
            crate::cards::AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                if rates.is_empty() {
                    return Err("anytime exchange has no configured rates".into());
                }
                let selections: Vec<(usize, u32)> = match payload {
                    AnytimePayload::Simple => vec![(0, 1)],
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("anytime exchange quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err(
                                "batch quantity not allowed for this anytime exchange".into()
                            );
                        }
                        vec![(0, *q)]
                    }
                    AnytimePayload::RateMix(entries) => {
                        if entries.is_empty() {
                            return Err("anytime exchange rate_mix must not be empty".into());
                        }
                        let mut seen = BTreeSet::new();
                        let mut total_count: u32 = 0;
                        let mut parsed = Vec::with_capacity(entries.len());
                        for &(rate_idx, count) in entries {
                            if count == 0 {
                                return Err("anytime exchange rate count must be positive".into());
                            }
                            if !seen.insert(rate_idx) {
                                return Err("duplicate rate index in anytime rate_mix".into());
                            }
                            let idx = usize::from(rate_idx);
                            if idx >= rates.len() {
                                return Err("rate index out of range for anytime exchange".into());
                            }
                            total_count = total_count
                                .checked_add(count)
                                .ok_or("anytime exchange count overflow")?;
                            parsed.push((idx, count));
                        }
                        if total_count > 1 && !allow_batch_quantity {
                            return Err(
                                "batch rate_mix not allowed for this anytime exchange".into()
                            );
                        }
                        parsed
                    }
                    _ => return Err("unsupported payload for anytime exchange".into()),
                };
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                let mut total_gain: BTreeMap<Good, u32> = BTreeMap::new();
                for (rate_idx, count) in selections {
                    let rate = &rates[rate_idx];
                    for &(good, amt) in &rate.cost {
                        let scaled = amt.checked_mul(count).ok_or("cost overflow")?;
                        let entry = total_cost.entry(good).or_insert(0);
                        *entry = entry.checked_add(scaled).ok_or("cost overflow")?;
                    }
                    for &(good, amt) in &rate.gain {
                        let scaled = amt.checked_mul(count).ok_or("gain overflow")?;
                        let entry = total_gain.entry(good).or_insert(0);
                        *entry = entry.checked_add(scaled).ok_or("gain overflow")?;
                    }
                }
                let p = &mut self.public.players[id];
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for anytime exchange"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                for (good, amt) in total_gain {
                    p.supply.gain(good, amt);
                }
            }
            crate::cards::AnytimeActionKind::DepositToCard {
                good,
                allow_batch_quantity,
            } => {
                let qty = match payload {
                    AnytimePayload::Simple => 1,
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("deposit quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err("batch deposit not allowed for this card".into());
                        }
                        *q
                    }
                    _ => return Err("unsupported payload for anytime deposit".into()),
                };
                self.public.players[id].supply.pay(*good, qty)?;
                let entry = self
                    .public
                    .card_accumulations
                    .entry(id)
                    .or_default()
                    .entry(card_id.to_owned())
                    .or_default()
                    .entry(*good)
                    .or_insert(0);
                *entry = entry.checked_add(qty).ok_or("card counter overflow")?;
            }
            crate::cards::AnytimeActionKind::SpendCardCounterForMajorImprovement { cost } => {
                let imp = match payload {
                    AnytimePayload::ActionDetail(detail) => match detail.as_ref() {
                        Detail::Buy { improvement, .. } => *improvement,
                        _ => {
                            return Err(
                                "expected Detail::Buy for major improvement anytime action".into()
                            )
                        }
                    },
                    _ => {
                        return Err(
                            "expected ActionDetail payload for major improvement anytime action"
                                .into(),
                        )
                    }
                };
                let market_pos = self
                    .public
                    .improvement_market
                    .iter()
                    .position(|m| *m == imp)
                    .ok_or("requested major improvement is not in the market")?;
                let stored = self.card_counter_total(id, card_id);
                if stored < *cost {
                    return Err("insufficient goods stored on card".into());
                }
                let mut remaining = *cost;
                if let Some(player_cards) = self.public.card_accumulations.get_mut(&id) {
                    if let Some(goods) = player_cards.get_mut(card_id) {
                        for amt in goods.values_mut() {
                            if remaining == 0 {
                                break;
                            }
                            let take = (*amt).min(remaining);
                            *amt -= take;
                            remaining -= take;
                        }
                        goods.retain(|_, v| *v > 0);
                    }
                    if player_cards.get(card_id).is_some_and(BTreeMap::is_empty) {
                        player_cards.remove(card_id);
                    }
                    if player_cards.is_empty() {
                        self.public.card_accumulations.remove(&id);
                    }
                }
                self.public.improvement_market.remove(market_pos);
                self.public.players[id].improvements.push(imp);
                grant_animals_after_major_improvement(
                    &mut self.public.players[id],
                    &self.card_set.definitions,
                )?;
                if imp == Improvement::Well {
                    for delta in 1..=5u8 {
                        let target = self.public.round + delta;
                        if target <= 14 {
                            self.delayed_well.entry(target).or_default().push(id);
                            self.public
                                .well_food_schedule
                                .entry(target)
                                .or_default()
                                .push(id);
                        }
                    }
                }
            }
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                cost,
                payload: rs_payload,
                targets,
                allow_batch_quantity,
            } => {
                let qty = match payload {
                    AnytimePayload::Simple => 1,
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("placement quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err("batch placement not allowed for this card".into());
                        }
                        *q
                    }
                    _ => return Err("unsupported payload for anytime round-space placement".into()),
                };
                let rounds: Vec<u8> = targets
                    .resolve(self.public.round, &self.public.players[id])
                    .into_iter()
                    .flatten()
                    .filter(|&r| r <= 14)
                    .collect();
                if rounds.is_empty() {
                    return Err("no remaining future round spaces to place on".into());
                }
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                for &(good, amt) in cost {
                    let scaled = amt.checked_mul(qty).ok_or("cost overflow")?;
                    let entry = total_cost.entry(good).or_insert(0);
                    *entry = entry.checked_add(scaled).ok_or("cost overflow")?;
                }
                let p = &mut self.public.players[id];
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for round-space placement"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                for round in rounds {
                    match *rs_payload {
                        crate::model::RoundSpacePayload::Good { good, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Good {
                                    good,
                                    amount: scaled,
                                },
                            );
                        }
                        crate::model::RoundSpacePayload::Animal { animal, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Animal {
                                    animal,
                                    amount: scaled,
                                },
                            );
                        }
                        other => {
                            for _ in 0..qty {
                                p.schedule_round_space_delivery(round, card_id, other);
                            }
                        }
                    }
                }
            }
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                animal_choices,
                payload: rs_payload,
                targets,
                allow_batch_quantity,
            } => {
                // The payload from legal_anytime_actions is PlaceOnFutureRoundSpacesAnimalCost { animal }
                let (animal, qty) = match payload {
                    AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal } => (*animal, 1),
                    AnytimePayload::Simple => {
                        // Should not happen - legal_anytime_actions always creates animal-specific payloads
                        return Err("expected PlaceOnFutureRoundSpacesAnimalCost payload".into());
                    }
                    AnytimePayload::Quantity(q) => {
                        // Should not happen for this variant - quantity is always 1 per animal
                        if *q == 0 {
                            return Err("placement quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err("batch placement not allowed for this card".into());
                        }
                        // We still need to know which animal - but Quantity payload doesn't carry it
                        return Err("unsupported Quantity payload for anytime round-space placement with animal cost".into());
                    }
                    _ => return Err(
                        "unsupported payload for anytime round-space placement with animal cost"
                            .into(),
                    ),
                };
                let rounds: Vec<u8> = targets
                    .resolve(self.public.round, &self.public.players[id])
                    .into_iter()
                    .flatten()
                    .filter(|&r| r <= 14)
                    .collect();
                if rounds.is_empty() {
                    return Err("no remaining future round spaces to place on".into());
                }
                // Verify the animal is in the allowed choices
                if !animal_choices.contains(&animal) {
                    return Err("chosen animal not in allowed choices".into());
                }
                let p = &mut self.public.players[id];
                // Check and pay the animal cost (1 animal)
                if p.animal_count(animal) < qty {
                    return Err(format!(
                        "insufficient {:?} on farm for round-space placement",
                        animal
                    ));
                }
                for _ in 0..qty {
                    // Remove animal from farm (pastures, stables, pet)
                    crate::action_timing_ops::remove_one_animal_from_farm(p, animal)?;
                }
                for round in rounds {
                    match *rs_payload {
                        crate::model::RoundSpacePayload::Good { good, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Good {
                                    good,
                                    amount: scaled,
                                },
                            );
                        }
                        crate::model::RoundSpacePayload::Animal { animal, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Animal {
                                    animal,
                                    amount: scaled,
                                },
                            );
                        }
                        other => {
                            for _ in 0..qty {
                                p.schedule_round_space_delivery(round, card_id, other);
                            }
                        }
                    }
                }
            }
            crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                requires_cultivated_fields,
                fields_to_clear,
                plow_amount,
            } => {
                let AnytimePayload::FieldClearAndPlow {
                    clear_field,
                    plow_cell,
                } = payload
                else {
                    return Err("expected field clear and plow payload".into());
                };
                if *fields_to_clear != 1
                    || *plow_amount != 1
                    || usize::from(*requires_cultivated_fields) != 3
                {
                    return Err("unsupported field clear and plow parameters".into());
                }
                let p = &mut self.public.players[id];
                if *plow_cell >= FARM_CELLS
                    || !matches!(p.farm[*plow_cell].tile, Tile::Empty)
                    || p.farm[*plow_cell].stable
                {
                    return Err("field needs empty tile".into());
                }
                if p.farm_fields() > 0
                    && !neighbors(*plow_cell)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
                {
                    return Err("field must touch existing field".into());
                }
                if crate::cards::future_site_locked(p, *plow_cell) {
                    return Err("future building site locks this space".into());
                }
                crate::field_crop_batch2_ops::apply_c018_turnplow(
                    &mut p.farm,
                    *clear_field,
                    *plow_cell,
                    true,
                    crate::field_crop_batch2_ops::AnytimeFieldActionPolicy::AnytimeFreeAction,
                )?;
                take_clay_from_cells(p, &[*plow_cell]);
            }
            crate::cards::AnytimeActionKind::RenovateToStone { extra_cost } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("expected Simple payload for anytime renovation".into());
                }
                let p = &mut self.public.players[id];
                if p.house == House::Stone {
                    return Err("house is already Stone".into());
                }
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                *total_cost.entry(Good::Reed).or_insert(0) += 1;
                *total_cost.entry(Good::Stone).or_insert(0) += p.rooms() as u32;
                for &(good, amt) in extra_cost {
                    let entry = total_cost.entry(good).or_insert(0);
                    *entry = entry.checked_add(amt).ok_or("renovation cost overflow")?;
                }
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for anytime renovation"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                p.house = House::Stone;
            }
        }

        match spec.frequency {
            crate::cards::AnytimeFrequency::Unlimited => {}
            crate::cards::AnytimeFrequency::OncePerTurn => {
                *self
                    .card_uses_turn
                    .entry((id, card_id.to_owned()))
                    .or_insert(0) += 1;
            }
            crate::cards::AnytimeFrequency::OncePerRound => {
                *self.public.card_uses.entry(card_id.to_owned()).or_insert(0) += 1;
            }
            crate::cards::AnytimeFrequency::OncePerGame => {
                *self
                    .public
                    .card_uses_game
                    .entry(card_id.to_owned())
                    .or_insert(0) += 1;
            }
        }
        Ok(())
    }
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
// E017's ordered double plow now rides the generic
// `CardEffect::PlowField { trigger: AfterWorkerSpaces }` on the card
// definition (PR #900 supersedes #1740's engine-specific path), so no
// definition enables the `PlowTwo`/`CultivateTwo` details anymore.
pub(crate) fn may_plow_two(_p: &Player, _defs: &[crate::cards::CardDefinition]) -> bool {
    false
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

    /// A165 猪飼い (Pig Breeder): resolve the species-specific round-end extra
    /// breeding foundation (`crate::card_special_ops`) for every owner whose
    /// played cards include A165. The rule registers idempotently, so the
    /// once-per-game breed fires exactly once at the end of round 12 even when
    /// this boundary reruns after a pending decision resumes. The foundation's
    /// housing order is deterministic (same-species pasture -> empty pasture ->
    /// unfenced stable -> pet), so no player decision is involved.
    pub(crate) fn resolve_round_end_extra_breeds_for_owners(&mut self) -> Result<()> {
        if self.card_set.definition("A165").is_none() {
            return Ok(());
        }
        let is_harvest_round = HARVEST_ROUNDS.contains(&self.public.round);
        let owners: Vec<usize> = self
            .public
            .players
            .iter()
            .enumerate()
            .filter(|(_, player)| player.played_cards.iter().any(|id| id == "A165"))
            .map(|(id, _)| id)
            .collect();
        for player_id in owners {
            crate::card_special_ops::register_round_end_extra_breed_rule(
                &mut self.public.players[player_id],
                crate::card_special_ops::RoundEndExtraBreedRule::pig_breeder_a165(),
            );
            self.resolve_round_end_extra_breeds(player_id, is_harvest_round)?;
        }
        Ok(())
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
// D126 畑の耕作者 card-stack tests through the real engine paths. Lives as an
// in-src test module (the `tests/` integration tree is a protected path this
// change may not touch); `cargo nextest` runs it with the rest of the lib
// tests. Port of PR #825's `tests/d126_field_cultivator.rs`.
#[cfg(test)]
mod d126_field_cultivator_tests;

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
=======
//! Transactional rule application. Detail policies live outside this module.
mod construction;
pub(crate) use construction::{affordable_room_bundle, build_room_bundle};

pub(crate) use construction::available_field;
use construction::*;
pub(crate) use construction::{
    action_renovation_payment, build_free_stable, build_room_with_payment,
    build_room_with_reed_discount, build_room_with_reed_discount_for_batch, build_stable_with_clay,
    build_stable_with_wood, can_build_room_with_reed_discount, can_pay_room_with_wood,
    can_renovate_with_cost, check_wood_sites, default_room_build_sites,
    free_stable_site_candidates, renovate_for_action, renovate_with_cost, renovation_offer,
    renovation_quote, room_build_candidates, room_quote, settle_renovation_decision,
    stable_site_available, take_clay_from_cells, work_renovation_quotes, ConstructionQuote,
};
mod fencing;
use fencing::*;
pub(crate) use fencing::{
    build_free_single_cell_pasture, build_pastures_with_plan, build_pastures_with_plan_on_space,
    build_specified_pasture, can_fence, fence_edges, free_single_cell_pasture_candidates,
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
mod anytime;
mod card_hooks;
mod improvements;
mod replay;
mod swagman;
mod types;
mod work;
pub(crate) use improvements::{
    affordable, affordable_with_cards, animal_plan_with_cooked_overflow, buy_major_for_on_play,
    buy_major_improvement, grant_after_improvement_printed_cost_gain,
    grant_animals_after_major_improvement, major_cost, major_improvement_cost_on_space,
    payable_major_cost, schedule_after_major_improvement,
};
use improvements::{
    buy_improvement, buy_improvement_on_space, can_buy, major_cost_with_cards, PurchaseArgs,
};
pub use replay::expected_active_player;
pub use types::*;

use crate::breeding::BreedingPlan;
use crate::card_events::{
    dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
};
use crate::card_stack::{CardStack, CardStackKey};
use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use crate::pending::Transition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Result<T> = std::result::Result<T, String>;

#[cfg(test)]
mod future_round_reservation_tests;

#[cfg(test)]
mod a019_handplow_tests;

#[cfg(test)]
mod b020_chain_float_tests;

pub(crate) fn is_bake_bread_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Sow { bake, .. }
        | Detail::Buy {
            instant_bake: bake, ..
        }
        | Detail::HardworkingMan {
            instant_bake: bake, ..
        }
        | Detail::Renovate {
            instant_bake: bake, ..
        } => *bake > 0,
        Detail::SowDetailed { baking, .. }
        | Detail::AgrarianFences { baking, .. }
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

pub(crate) fn wood_sow_cells(p: &Player) -> impl Iterator<Item = usize> + '_ {
    p.card_fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.spec.card_id == "D075" && p.supply.wood > 0)
        .flat_map(|(index, field)| {
            field
                .slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.is_none())
                .map(move |(slot, _)| card_field_sow_cell(index, slot))
        })
}

pub(crate) fn can_sow(p: &Player) -> bool {
    if wood_sow_cells(p).next().is_some() {
        return true;
    }
    if (p.supply.grain > 0 || p.supply.vegetable > 0)
        && p.pastures.iter().any(|pasture| p.can_sow_b072(pasture))
    {
        return true;
    }
    p.farm.iter().enumerate().any(|(i, cell)| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) && (p.supply.vegetable > 0
            || (p.supply.grain > 0 && !p.vegetable_only_fields.contains(&i)))
    }) || p.card_fields.iter().any(|cf| {
        // E072 アーティチョーク畑: played cards that ARE fields are normal sow
        // targets too, so an empty card-field slot keeps Sow available exactly
        // like an empty farmyard field.
        cf.empty_slots() > 0
            && (p.supply.vegetable > 0
                && cf.allows_crop(crate::card_field::CardFieldCrop::Vegetable)
                || p.supply.grain > 0 && cf.allows_crop(crate::card_field::CardFieldCrop::Grain))
    })
}
pub(super) fn can_exchange_fireplace_for(p: &Player, i: Improvement) -> bool {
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

/// A126 熟練職人 (Master Workman) reads the board as it stands before this
/// placement: the gain only applies when the used space is the round card
/// revealed in one of the definition's rounds (1-based reveal order, so
/// `public.revealed[i]` is the round `i+1` card, exactly like
/// `used_space_is_revealed_in`). The four definition rows have disjoint
/// round lists, so at most one matches a placement.
pub(crate) fn workman_placement_gain(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
    space: Space,
) -> Option<(Good, u32)> {
    if !p.played_cards.iter().any(|id| id == "A126") {
        return None;
    }
    let slot = crate::action_timing_ops::revealed_round_space_index(&public.revealed, space)?;
    defs.iter()
        .find(|card| card.id == "A126")?
        .effects
        .iter()
        .find_map(|effect| match effect {
            crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                rounds,
                good,
                amount,
            } if rounds.contains(&slot) => Some((*good, *amount)),
            _ => None,
        })
}

pub(crate) fn stock_protector_income(
    definitions: &[crate::cards::CardDefinition],
    player: &Player,
    space: Space,
) -> u32 {
    if space != Space::Fencing || !player.played_cards.iter().any(|id| id == "B094") {
        return 0;
    }
    definitions
        .iter()
        .find(|c| c.id == "B094")
        .and_then(|c| {
            c.effects.iter().find_map(|e| match e {
                crate::cards::CardEffect::StockProtectorFencing { wood } => Some(*wood),
                _ => None,
            })
        })
        .unwrap_or(0)
}

pub(crate) fn knapper_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if !player.played_cards.iter().any(|id| id == "A124") {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "A124")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds,
                    good: Good::Stone,
                    amount,
                } if rounds.iter().any(|&slot| {
                    slot.checked_sub(1)
                        .and_then(|index| public.revealed.get(usize::from(index)))
                        .is_some_and(|card| Space::from(*card) == space)
                }) =>
                {
                    Some(*amount)
                }
                _ => None,
            })
        })
        .unwrap_or_default()
}

pub(crate) fn outrider_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if public
        .revealed
        .last()
        .is_none_or(|card| Space::from(*card) != space)
        || !player.played_cards.iter().any(|id| id == "C160")
    {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "C160")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard {
                    good: Good::Grain,
                    amount,
                } => Some(*amount),
                _ => None,
            })
        })
        .unwrap_or_default()
}

/// One list of the guaranteed pre-placement gains, for both payment previews
/// and actual payment. A missing space means only unconditional placement
/// income is available.
pub(crate) fn placement_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Option<Space>,
) -> [(&'static str, Good, u32); 5] {
    let (workman_good, workman_amount) = space
        .and_then(|space| workman_placement_gain(defs, player, public, space))
        .unwrap_or((Good::Wood, 0));
    [
        ("C158", Good::Food, campaigner_income(defs, player, public)),
        (
            "A124",
            Good::Stone,
            space.map_or(0, |space| knapper_income(defs, player, public, space)),
        ),
        (
            "C160",
            Good::Grain,
            space.map_or(0, |space| outrider_income(defs, player, public, space)),
        ),
        (
            "B094",
            Good::Wood,
            space.map_or(0, |space| stock_protector_income(defs, player, space)),
        ),
        ("A126", workman_good, workman_amount),
    ]
}

pub(crate) fn checked_placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> Option<std::borrow::Cow<'a, Player>> {
    let mut payer = std::borrow::Cow::Borrowed(player);
    for (_, good, amount) in placement_income(defs, player, public, space) {
        if amount == 0 {
            continue;
        }
        let total = payer.supply.get(good).checked_add(amount)?;
        payer.to_mut().supply.set(good, total);
    }
    Some(payer)
}

pub(crate) fn placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> std::borrow::Cow<'a, Player> {
    checked_placement_payer(defs, player, public, space)
        .unwrap_or(std::borrow::Cow::Borrowed(player))
}

/// Wrapper for `construction::can_renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn can_renovate_player_with_cost(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> bool {
    can_renovate_with_cost(p, cost_mode, target_house)
}

/// Wrapper for `construction::renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn renovate_player_with_cost(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Result<()> {
    renovate_with_cost(p, cost_mode, target_house)
}

mod site_manager;

/// A preview settles the same optional play on a disposable clone. Committed
/// work always records the pause, even when the headless caller will choose
/// the default immediately.
#[derive(Clone, Copy)]
pub(crate) enum PostWorkMode<'a> {
    Commit(bool),
    HarvestPreview {
        fireplace_choice: Option<usize>,
        site_manager_choice: Option<(usize, &'a [BakeAllocation])>,
        paid_plow: Option<&'a [usize]>,
    },
}

#[derive(Clone, Copy)]
pub(super) enum WorkResolution {
    Live { allow_pause: bool },
    LiveWebRoundBoundary,
    ReplayPaused { offer_trigger_order: bool },
    ReplayWebWaresSalesman,
    ReplayComplete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PostWorkStamp {
    None,
    B060,
    Default,
    WebWaresSalesman,
}

impl PostWorkStamp {
    fn from_headless(space: Space, pending: &crate::pending::PendingDecision) -> Self {
        if space == Space::Fishing && pending.is_b060_fishing_offer() {
            Self::B060
        } else if crate::paper_knife::web_offer(pending).is_some()
            || (pending
                .context
                .get(crate::card_events::BYPASSED_TRIGGER_ORDER)
                == Some(&serde_json::Value::Bool(true))
                && pending.headless_default_resolution().is_some())
        {
            Self::Default
        } else {
            Self::None
        }
    }

    fn marker(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::B060 => Some("headless_b060_fishing"),
            Self::Default => Some("headless_post_work"),
            Self::WebWaresSalesman => Some("web_wares_salesman"),
        }
    }
}

impl Game {
    fn can_use_hardworking_man(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|def| {
                def.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::HardworkingManPersonalSpace
                        }
                    )
                })
            })
        }) && self
            .public
            .players
            .iter()
            .enumerate()
            .all(|(i, other)| i == player || other.rooms() > me.rooms())
    }

    /// Spaces that exist on the board for the current mode/round, before the
    /// unused/extra-exclusivity and per-space rule filters are applied.
    fn space_pool(&self) -> Vec<Space> {
        let players = self.config.players;
        let mut list = Space::regular_for(players);
        if self.card_set.enabled() {
            list.push(Space::Lessons);
            if players >= 3 {
                list.push(Space::ExtraLessons);
                if self.can_use_hardworking_man(self.public.active_player) {
                    list.push(Space::HardworkingMan);
                }
            }
        }
        list.extend(self.public.revealed.iter().copied().map(Space::from));
        if self.card_set.enabled()
            && (crate::card_action_space_ops::a162_gap_open(
                &self.public,
                self.public.active_player,
            ) || self.a162_bassinet_share_allowed(self.public.active_player))
        {
            list.push(Space::ForestClayGap);
        }
        if self.config.additional_action_space_enabled {
            list.extend(Space::extra_for(players));
        }
        list
    }

    /// Structurally available spaces: revealed, unused, and not blocked by the
    /// mutually exclusive extra-space rule. This deliberately ignores whether a
    /// candidate generator can produce a detail, so the rule engine accepts
    /// every legal detail, including ones the default policies would never
    /// propose. Detail-level legality is enforced by `execute_work` and the
    /// final `validate` invariant check in the transactional apply path.
    pub fn available_spaces(&self) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        self.available_spaces_for_resume()
    }

    /// Same space filter as [`Self::available_spaces`] but WITHOUT the
    /// `pending.is_some()` short-circuit. The resume legality re-check runs
    /// while the decision is still stored, so it needs the revealed/unused/
    /// mutual-exclusion filter on its own (Issue #268 R2-P1-1).
    pub(crate) fn available_spaces_for_resume(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let players = self.config.players;
        let mut list = self.space_pool();
        list.retain(|&s| {
            (!self.public.used.contains(&s)
                || (s == Space::ForestClayGap
                    && self.a162_bassinet_share_allowed(self.public.active_player)))
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
        });
        list
    }

    /// Candidate-narrowed listing used by AI policies. It is a subset of
    /// `available_spaces` and must not be used to define legal action sets.
    pub fn legal_spaces(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[self.public.active_player],
            &self.public,
            None,
        );
        let me = payer.as_ref();
        let players = self.config.players;
        let mut list = self.available_spaces();
        let hand = &self.cards.hands[self.public.active_player];
        let own_cards = hand
            .iter()
            .filter_map(|id| self.card_set.definition(id))
            .collect::<Vec<_>>();
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        let play_context =
            crate::cards::CardPlayContext::for_seat(&self.public, self.public.active_player);
        let minor_affordable = |payer: &Player| {
            own_cards.iter().any(|c| {
                // MultiType (D025) rides the minor-improvement channel only.
                matches!(
                    c.kind,
                    crate::cards::CardKind::MinorImprovement | crate::cards::CardKind::MultiType
                ) && crate::cards::can_play_in_context(&self.card_set, c, payer, play_context, 0)
                    && self.engine_card_prereqs_met(c, self.public.active_player)
            })
        };
        let round_space_payer = |space| {
            let mut payer = placement_payer(
                &self.card_set.definitions,
                &self.public.players[self.public.active_player],
                &self.public,
                Some(space),
            );
            // C112 can supply the first grain for the action being selected.
            if matches!(space, Space::GrainUtilization | Space::Cultivation)
                && me.supply.food > 0
                && payer.supply.grain == 0
                && me.played_cards.iter().any(|id| id == "C112")
            {
                payer.to_mut().supply.grain = 1;
            }
            payer
        };
        // Check for A025 (Bassinet) and A026 (Sleeping Corner) passive effects.
        let has_bassinet = self.player_has_passive(
            self.public.active_player,
            crate::cards::PassiveRule::BassinetFirstOccupied,
        );
        // A025 Bassinet: at most one space per round — the first
        // non-accumulating space used CHRONOLOGICALLY this work phase, while
        // it is occupied by exactly one person. The owner may enter that space
        // even though it is already used.
        let bassinet_target = if has_bassinet && !me.bassinet_first_occupied_used {
            self.bassinet_first_shared_space(self.public.active_player)
        } else {
            None
        };
        // A026 Sleeping Corner: either "Wish for Children" space —
        // FamilyGrowthWithRoom ("Basic Wish for Children", room required) or
        // FamilyGrowthNoRoom ("Urgent Wish for Children", without room; the
        // printed 「子供がほしい」のアクションスペースはすべて, confirmed by
        // BGA Bug #69857 via the PR #774 card audit). ModestFamilyGrowth is
        // an engine-specific extra action space and remains excluded. The
        // single occupant must be ANOTHER player (occupied_by_others: true)
        // — re-entering a space the owner's own worker occupies is the base
        // rule's double use.
        let sleeping_corner_space = |space: Space| {
            me.has_sleeping_corner
                && matches!(
                    space,
                    Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
                )
                && self
                    .public
                    .space_occupants
                    .get(&space)
                    .copied()
                    .unwrap_or(0)
                    == 1
                && self.public.space_occupant_owner.get(&space).copied()
                    != Some(self.public.active_player)
        };
        // C129 二人目の配偶者 (Second Spouse): the owner may enter the Urgent
        // Wish for Children space (FamilyGrowthNoRoom, rounds 12-13) when it
        // is occupied by exactly one other player's first person of the round
        // and the owner has no person there.
        let c129_target = self
            .c129_can_share_urgent_wish(self.public.active_player)
            .then_some(Space::FamilyGrowthNoRoom);
        let sleeping_fgwr = sleeping_corner_space(Space::FamilyGrowthWithRoom)
            .then_some(Space::FamilyGrowthWithRoom);
        let sleeping_fgno =
            sleeping_corner_space(Space::FamilyGrowthNoRoom).then_some(Space::FamilyGrowthNoRoom);
        // Already-used spaces this player may still enter this round via
        // A025/A026/C129.
        for target in [bassinet_target, sleeping_fgwr, sleeping_fgno, c129_target]
            .into_iter()
            .flatten()
        {
            if !list.contains(&target) {
                list.push(target);
            }
        }
        // B151 小百姓: every USED space except the Meeting Place is enterable
        // while the owner lives in a 2-room wooden house — add them back so
        // the AI candidates see them (the apply gate accepts them through
        // `passive_shared_space_allowed`).
        let little_peasant_open = self.little_peasant_active(self.public.active_player);
        if little_peasant_open {
            for s in self.space_pool() {
                if s != Space::MeetingPlace
                    && self.public.used.contains(&s)
                    && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                    && !list.contains(&s)
                {
                    list.push(s);
                }
            }
        }
        // Occupation ignore (A028/B158/E021/E150/A114/etc.): add spaces that are
        // enterable via passive occupation-ignore rules.
        for s in self.space_pool() {
            if self.public.used.contains(&s)
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                && self.occupancy_ignore_allowed(self.public.active_player, s)
                && !list.contains(&s)
            {
                list.push(s);
            }
        }
        list.retain(|&s| {
            let occupied = self.public.space_occupants.get(&s).copied().unwrap_or(0);
            let is_accumulating = s.accumulation_for(players).is_some();
            // A025 Bassinet: only the first qualifying space is enterable.
            let bassinet_allows = Some(s) == bassinet_target && !is_accumulating && occupied == 1;
            // A026 Sleeping Corner: either Wish-for-Children space with one
            // other occupant.
            let sleeping_corner_allows = sleeping_corner_space(s);
            // C129 Second Spouse: Urgent Wish for Children shared with another
            // player's first person of the round, rounds 12-13.
            let c129_allows = Some(s) == c129_target;
            // B151 小百姓: any used space except the Meeting Place.
            let little_peasant_allows = little_peasant_open && s != Space::MeetingPlace;
            let occ_ignore_allows = self.occupancy_ignore_allowed(self.public.active_player, s);
            if (self.public.used.contains(&s)
                && !bassinet_allows
                && !sleeping_corner_allows
                && !c129_allows
                && !little_peasant_allows
                && !occ_ignore_allows)
                || s.additional_for(players) && group_occupied(&self.public.used, players)
            {
                return false;
            }
            match s {
                Space::Farmland => available_field(me),
                Space::FarmExpansion => {
                    can_build(me)
                        || affordable_room_bundle(me, 0, Some(self.public.round)).is_some()
                }
                Space::Fencing => {
                    checked_placement_payer(&self.card_set.definitions, me, &self.public, Some(s))
                        .is_some_and(|payer| can_fence(&payer))
                }
                Space::GrainUtilization => {
                    let payer = round_space_payer(s);
                    can_sow(&payer)
                        || can_bake(&payer)
                        || self.can_unlock_bake_before_work(self.public.active_player)
                        || (me.played_cards.iter().any(|id| id == "B026") && can_fence(&payer))
                }
                Space::MajorImprovement => {
                    let payer = round_space_payer(s);
                    can_buy(
                        &self.card_set.definitions,
                        &payer,
                        &self.public.improvement_market,
                    ) || minor_affordable(&payer)
                }
                Space::Lessons => own_cards.iter().any(|c| {
                    c.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play_in_context(
                            &self.card_set,
                            c,
                            me,
                            play_context,
                            u32::from(occupations > 0),
                        )
                }),
                Space::ExtraLessons => {
                    let fee = if players == 3 || occupations >= 2 {
                        2
                    } else {
                        1
                    };
                    own_cards.iter().any(|c| {
                        c.kind == crate::cards::CardKind::Occupation
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                c,
                                me,
                                play_context,
                                fee,
                            )
                    })
                }
                Space::FamilyGrowthWithRoom => {
                    crate::persistent_effects::can_grow_family_with_room(me, self.public.round)
                }
                Space::FamilyGrowthNoRoom => {
                    me.family < 5
                        && !crate::persistent_effects::is_action_prohibited(
                            me,
                            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
                        )
                }
                Space::ModestFamilyGrowth => {
                    self.public.round >= 5
                        && crate::persistent_effects::can_grow_family_with_room(
                            me,
                            self.public.round,
                        )
                }
                Space::Cultivation => available_field(me) || can_sow(&round_space_payer(s)),
                Space::HouseRedevelopment | Space::FarmRedevelopment => {
                    let payer = placement_payer(
                        &self.card_set.definitions,
                        &self.public.players[self.public.active_player],
                        &self.public,
                        Some(s),
                    );
                    can_renovate(&payer)
                        || action_renovation_payment(&payer, None, Some(&self.card_set)).is_some()
                }
                _ => true,
            }
        });
        list
    }

    /// A025 Bassinet: the single space this player may enter this round —
    /// the first non-accumulating space used CHRONOLOGICALLY in the work
    /// phase (recorded in [`PublicState::first_non_accum_space_used`]), while
    /// it is occupied by exactly one person. Returns `None` when the player
    /// has no Bassinet, already used the ability this round, no
    /// non-accumulating space has been used yet, or that space no longer
    /// holds exactly one person (a later-used space can never qualify: only
    /// the first one is covered).
    fn bassinet_first_shared_space(&self, player: usize) -> Option<Space> {
        let me = &self.public.players[player];
        let has_bassinet = me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::BassinetFirstOccupied
                        }
                    )
                })
            })
        });
        if !has_bassinet || me.bassinet_first_occupied_used {
            return None;
        }
        let first = self.public.first_non_accum_space_used?;
        if first == Space::ForestClayGap
            && (!crate::card_action_space_ops::a162_sources_occupied(&self.public)
                || !crate::card_action_space_ops::a162_gap_history_is_valid(&self.public))
        {
            return None;
        }
        // Defensive: the recorder only stores non-accumulating spaces, but a
        // hand-built state (or an old save migrated by `serde(default)`) must
        // never turn an accumulating space into a share target.
        if first.accumulation_for(self.config.players).is_some() {
            return None;
        }
        // The occupant must be ANOTHER player: the Bassinet covers a space
        // "occupied by exactly one other player"; the owner's own first
        // placement can never qualify (official text: 他のプレイヤーが1人で
        // 使っている場合).
        if self
            .public
            .space_occupant_owner
            .get(&first)
            .copied()
            .is_some_and(|owner| owner == player)
        {
            return None;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&first)
            .copied()
            .unwrap_or(0);
        (occupied == 1).then_some(first)
    }

    fn engine_card_prereqs_met(&self, card: &crate::cards::CardDefinition, player: usize) -> bool {
        for effect in &card.effects {
            match effect {
                crate::cards::CardEffect::Prerequisite {
                    rule: crate::cards::CardRequirement::WorkerOnSpace(space),
                } => {
                    if !crate::pass_left_special_ops::has_worker_on_space(
                        &self.public.used_by_player,
                        player,
                        *space,
                    ) {
                        return false;
                    }
                }
                crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                    count,
                } if crate::pass_left_special_ops::distinct_building_resource_types(
                    &self.public.accumulations,
                    self.public.players.len(),
                ) < usize::from(*count) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        true
    }

    pub(super) fn apply_post_play_engine_effects(
        &mut self,
        player: usize,
        card_id: &str,
    ) -> Result<()> {
        let Some(card) = self.card_set.definition(card_id).cloned() else {
            return Ok(());
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::WorkerOnSpace(space),
            } = effect
            {
                if !crate::pass_left_special_ops::has_worker_on_space(
                    &self.public.used_by_player,
                    player,
                    *space,
                ) {
                    return Err("worker must be on required action space".into());
                }
            }
        }
        for effect in &card.effects {
            if let crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { space } = effect {
                // Returning a person must also release the occupancy count,
                // first-owner index and active placement record, not just
                // the used-space sets and the player's worker counter.
                crate::worker_relocation::retrieve_worker_mid_round(
                    &mut self.public,
                    player,
                    *space,
                    crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                )?;
            }
        }

        // Register card-provided action spaces (A039, A162, D116, E161).
        self.register_card_action_spaces(player, card_id);

        Ok(())
    }

    /// Registers card action spaces for cards that provide them.
    fn register_card_action_spaces(&mut self, player: usize, card_id: &str) {
        match card_id {
            "A039" => self.public.card_action_spaces.register_a039_chapel(player),
            "A162" => self
                .public
                .card_action_spaces
                .register_a162_forest_tallyman(player),
            "D116" => self
                .public
                .card_action_spaces
                .register_d116_tree_inspector(player),
            "E161" => self
                .public
                .card_action_spaces
                .register_e161_elder_baker(player),
            _ => {}
        }
    }

    /// Whether `player` holds a played card granting `rule` (A025 Bassinet).
    fn player_has_passive(&self, player: usize, rule: crate::cards::PassiveRule) -> bool {
        self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive { rule: r } if *r == rule
                    )
                })
            })
        })
    }

    /// A025 Bassinet bookkeeping shared by EVERY worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`): if
    /// this placement enters an already-used space through the Bassinet
    /// exception, consume the once-per-round ability. Must run BEFORE
    // [`Self::commit_worker_placement`] increments the occupant count — the
    /// exception requires exactly one occupant BEFORE the sharer arrives.
    pub(crate) fn consume_bassinet_share(&mut self, player: usize, space: Space) {
        if self.public.players[player].bassinet_first_occupied_used {
            return;
        }
        if !self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied) {
            return;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 || space.accumulation_for(self.config.players).is_some() {
            return;
        }
        if Some(space) != self.bassinet_first_shared_space(player) {
            return;
        }
        self.public.players[player].bassinet_first_occupied_used = true;
    }

    /// Space/worker bookkeeping shared by every worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`) so the
    /// round's chronological first-non-accumulating-space record (A025), the
    /// occupant count (A025/A026) and the used set can never drift between
    /// paths.
    pub(crate) fn commit_worker_placement(&mut self, player: usize, space: Space) {
        if self.public.first_non_accum_space_used.is_none()
            && space.accumulation_for(self.config.players).is_none()
        {
            self.public.first_non_accum_space_used = Some(space);
        }
        self.public.used.insert(space);
        if space == Space::FamilyGrowthNoRoom
            && self.public.workers_placed[player] == 0
            && !self.public.space_occupants.contains_key(&space)
            && self.card_set.definition("C129").is_some()
        {
            self.public.c129_urgent_wish_first_worker = Some(player);
        }
        if self.public.used_by_player.len() <= player {
            self.public
                .used_by_player
                .resize_with(player + 1, BTreeSet::new);
        }
        self.public.used_by_player[player].insert(space);
        // A161 checks whether THIS card owner, rather than any opponent, has
        // already used a same-good accumulation space in the current work
        // phase. Keep the history only while that effect is relevant so
        // cardless/other-card state hashes remain byte-identical. On the
        // placement where A161 is first played, seed the history from the
        // already-recorded first owners before adding this current space.
        let tracks_work_phase_spaces = self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                    )
                })
            })
        });
        if tracks_work_phase_spaces {
            let prior_spaces = self
                .public
                .space_occupant_owner
                .iter()
                .filter_map(|(used_space, owner)| (*owner == player).then_some(*used_space))
                .collect::<Vec<_>>();
            let player_state = &mut self.public.players[player];
            player_state.work_phase_used_spaces.extend(prior_spaces);
            player_state.work_phase_used_spaces.insert(space);
        }
        // B029 料理教室 (Cookery Lesson): placing a worker on a 授業 (Lessons)
        // action space is the Lessons half of the printed same-turn pair; the
        // cooking half is recorded by the cooking-conversion sites. 「授業」
        // covers every Lessons space (Lessons + 3p ExtraLessons), matching the
        // C131 個人教師 reading in docs/rule-decisions.md.
        if matches!(space, Space::Lessons | Space::ExtraLessons) {
            crate::special_rule_cards_ops::cookery_lesson_note_lessons_use(
                &mut self.public.players[player],
            );
        }
        // First-occupant identity (A025/A026): the sharer must be a different
        // player, so record WHO placed first. Kept when later placements land
        // (`or_insert`), cleared with the counts at round start.
        self.public
            .space_occupant_owner
            .entry(space)
            .or_insert(player);
        *self.public.space_occupants.entry(space).or_default() += 1;
        self.public.workers_placed[player] += 1;
        self.public
            .round_placement_history
            .record_placement(player, space);
        self.public.space_occupancy_ledger.record_validated_worker(
            space,
            player,
            crate::worker_placement_ops::WorkerTokenKind::RegularFamily,
        );
    }

    /// Commit a card action space placement (A039, A162, D116, E161).
    /// Increments the worker count.
    pub(crate) fn commit_card_action_space_placement(&mut self, player: usize, _card_id: &str) {
        self.public.workers_placed[player] += 1;
        // Card action spaces have their own occupancy tracking in CardActionSpaceRegistry.
        // They are not recorded in RoundPlacementHistory which tracks board spaces.
    }

    pub(crate) fn occupancy_ignore_allowed(&self, player: usize, space: Space) -> bool {
        use crate::cards::PassiveRule;
        if space == Space::ForestClayGap {
            return false;
        }
        let ledger = &self.public.space_occupancy_ledger;
        let occupants = ledger.occupants_of(space);
        if occupants.is_empty() {
            return false;
        }
        let others_only = occupants.iter().all(|tok| tok.player != player);
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationLessons)
            && matches!(space, Space::Lessons | Space::ExtraLessons)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationNeighborRound13)
            && self.public.revealed.get(12).copied().map(Space::from) == Some(space)
            && self.config.players >= 3
            && occupants.iter().all(|tok| {
                tok.player != player
                    && (tok.player == (player + 1) % self.config.players
                        || tok.player == (player + self.config.players - 1) % self.config.players)
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationUrgentWishFirstPerson)
            && space == Space::FamilyGrowthNoRoom
            && occupants.iter().all(|tok| {
                tok.player != player
                    && self
                        .public
                        .round_placement_history
                        .player_nth_placement(tok.player, 1)
                        .is_some_and(|rec| rec.space == space)
                    && self
                        .public
                        .round_placement_history
                        .player_records(tok.player)
                        .filter(|rec| rec.space == space)
                        .count()
                        == 1
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationWishForChildren)
            && crate::worker_placement_ops::e021_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9,
        ) && (1..=9).contains(&self.public.round)
            && space.accumulation_for(self.config.players).is_none()
            && ledger
                .occupants_of(Space::DayLaborer)
                .iter()
                .any(|tok| tok.player == player)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationStoneAndBuildingResource,
        ) && crate::worker_placement_ops::e150_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        false
    }

    /// Record returning-home round ledger facts for a committed work-phase action:
    /// worker placement origin, any newborns born on `space`, positive work-phase
    /// supply gains, and the play round for newly played cards (Issues #633 & #685).
    pub(crate) fn record_work_phase_commit(
        &mut self,
        player: usize,
        space: Space,
        previous_player: &Player,
    ) {
        let ordinal = self.public.workers_placed[player];
        let players = self.config.players;
        let card_mode = self.card_set.enabled();
        self.public
            .returning_home
            .record_worker_placement(player, space, ordinal, players, card_mode);
        let newborn_delta = self.public.players[player]
            .newborns
            .saturating_sub(previous_player.newborns);
        // placement.newborn@1: attribute the newborns this placement's action
        // created to the just-committed placement through the single update
        // funnel (this is the commit path for every worker-placement commit
        // site; the late-birth resume path in `crate::model::pending_resume`
        // is the funnel's other entry).
        self.public
            .returning_home
            .attribute_newborns_to_placement(player, space, newborn_delta);
        let after_player = self.public.players[player].clone();
        self.public
            .returning_home
            .record_supply_delta(player, previous_player, &after_player);
        let round = self.public.round;
        let p = &mut self.public.players[player];
        for card_id in &p.played_cards {
            p.card_play_rounds.entry(card_id.clone()).or_insert(round);
        }
    }

    /// The common boundary for committed work and feeding/breeding projections.
    /// WorkPhaseEnd stays before returning home; the existing round-end
    /// dispatcher remains after the harvest.
    pub(crate) fn prepare_pre_harvest(&mut self) -> Result<()> {
        use crate::returning_home::ReturningHomeStage;
        if self.card_set.enabled()
            && !self
                .public
                .returning_home
                .is_stage_completed(ReturningHomeStage::ReturningHomeStart)
        {
            self.dispatch_work_phase_end()?;
        }
        self.run_pre_harvest_returning_home_stages()?;
        let _ = crate::worker_relocation::return_card_hosted_workers(&mut self.public);
        // B029 料理教室 (Cookery Lesson): every work turn of the round is over
        // before the harvest, so a Lessons flag from the last placement can
        // never combine with feeding-phase cooking or a round-end bake (the
        // printed trigger requires both uses 「同じ手番中に」).
        for p in &mut self.public.players {
            p.cookery_lesson_turn = crate::model::CookeryLessonTurnActivity::default();
        }
        Ok(())
    }

    pub(crate) fn pause_at_night_school(&mut self) -> Result<Option<Transition>> {
        use crate::returning_home::ReturningHomeStage;
        if self.config.players != 4
            || self.pending.is_some()
            || self.public.workers_placed != self.public.work_quota
            || (crate::returning_home::copy_offers(self).is_empty()
                && !(0..self.public.players.len())
                    .any(|owner| crate::returning_home::night_school_cost(self, owner).is_some()))
            || self
                .public
                .returning_home
                .is_stage_completed(ReturningHomeStage::AfterReturningHome)
        {
            return Ok(None);
        }
        if !self
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::ReturningHomeStart)
        {
            self.dispatch_work_phase_end()?;
        }
        self.run_returning_home_stages(true)?;
        Ok(self
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone()))))
    }

    pub(crate) fn open_night_school_harvest(&mut self) -> Result<Transition> {
        use crate::pending::{Continuation, PendingDecision, PendingKind};
        self.prepare_pre_harvest()?;
        if self
            .public
            .players
            .iter()
            .flat_map(|p| &p.played_cards)
            .any(|card| {
                matches!(card.as_str(), "C029" | "C098")
                    && crate::harvest::field_bonus_exchange_rule(&self.card_set, card).is_some()
            })
        {
            // Let the harvest engine collect and order all genuine field bonuses.
            // Its provisional feeding/breeding plans will not be executed.
            let mut trial = self.clone();
            trial.finish_night_school_round()?;
            if let Some(offer) = trial.pending.as_mut().filter(|pending| {
                crate::returning_home::night_school_field_bonus(pending).is_some()
            }) {
                offer.context["night_school_field_choices"] = serde_json::Value::Bool(true);
                let transition = Transition::Paused(Box::new(offer.clone()));
                *self = trial;
                return Ok(transition);
            }
        }
        let id = self.next_decision_id;
        self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
        let context = serde_json::json!({"type":crate::returning_home::NIGHT_SCHOOL_HARVEST_TYPE});
        let pending = PendingDecision {
            id,
            player: 0,
            kind: PendingKind::Custom {
                source_card: "A152".into(),
                payload: context.clone(),
            },
            state_hash_before: self.state_hash(),
            context,
            continuation: Continuation::None,
        };
        self.pending = Some(pending.clone());
        Ok(Transition::Paused(Box::new(pending)))
    }

    /// CPU-owned C098 still precedes the human's feeding handoff.
    pub(crate) fn decline_night_school_cpu_field_choices(&mut self) -> Result<bool> {
        if !self.pending().is_some_and(|pending| {
            pending.player != 0
                && pending.context["night_school_field_choices"] == true
                && crate::returning_home::night_school_field_bonus(pending).is_some()
        }) {
            return Ok(false);
        }
        self.resolve_pending_and_resume(
            crate::pending::PendingResolution::HarvestBonusAndRefreshPlans {
                choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline,
            },
        )?;
        Ok(true)
    }

    /// A synchronous caller owns its policy; record the plans it chose so
    /// replay need not reconstruct that caller. Project the same decline and
    /// returning-home continuation, without resolving or advancing real work.
    fn plan_automatic_night_school_decline(
        &self,
        pending: &crate::pending::PendingDecision,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<crate::pending::PendingResolution> {
        let crate::pending::Continuation::ReturningHome(cont) = &pending.continuation else {
            return Err("Night-School Student is not in the returning-home phase".into());
        };
        let mut projected = self.search_clone();
        projected.pending = None;
        let payload = serde_json::json!({"action":"decline"});
        crate::returning_home::apply_returning_home_resolution(&mut projected, pending, &payload)?;
        if !matches!(
            crate::returning_home::resume_returning_home_continuation(
                &mut projected,
                (**cont).clone()
            )?,
            Transition::Completed
        ) {
            return Err(
                "Night-School Student declined before the returning-home queue finished".into(),
            );
        }
        if crate::returning_home::is_copy_offer(pending)
            && projected.pause_at_night_school()?.is_some()
        {
            return Ok(crate::returning_home::night_school_decline());
        }
        projected.prepare_pre_harvest()?;
        let (feeding, breeding) = projected.night_school_harvest_plans(policy)?;
        Ok(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({
                "action":"decline",
                "feeding":feeding,
                "breeding":breeding,
            }),
        })
    }

    fn night_school_harvest_plans(
        &self,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<(Vec<FeedingPlan>, Vec<BreedingPlan>)> {
        let mut fields = self.search_clone();
        fields.harvest_fields()?;
        let feeding = (0..self.public.players.len())
            .map(|owner| policy.plan_feeding(&fields.observation(owner).expect("valid player")))
            .collect::<Vec<_>>();
        for plan in &feeding {
            plan.validate()?;
        }
        let mut fed = self.search_clone();
        fed.apply_before_harvest_plans(&feeding)?;
        fed.harvest_fields_with_plan(&feeding)?;
        fed.feed_after_fields(&feeding)?;
        let breeding = (0..self.public.players.len())
            .map(|owner| policy.plan_breeding(&fed.observation(owner).expect("valid player")))
            .collect::<Vec<_>>();
        Ok((feeding, breeding))
    }

    /// Finish the end of the round after the returning-home answer.
    pub(crate) fn finish_night_school_round(&mut self) -> Result<()> {
        self.prepare_pre_harvest()?;
        if !HARVEST_ROUNDS.contains(&self.public.round) {
            return self.next_worker_or_round(None, None);
        }
        let (feeding, breeding) = self.night_school_harvest_plans(&SimpleHarvestDetails)?;
        self.next_worker_or_round(Some(&feeding), Some(&breeding))
    }

    /// Execute the ordered pre-harvest returning-home stages (`ReturningHomeStart` ->
    /// `WorkerReturning` + real worker-return boundary -> `DuringReturningHome` ->
    /// `AfterReturningHome`). Idempotent per round via `completed_stages`.
    ///
    /// A stage that pauses for a player decision makes this return `Err`: the
    /// current call sites (commit path, previews, harvest resume) cannot yet
    /// route a `Continuation::ReturningHome` pause back into the remaining
    /// pipeline, so failing loudly is safer than marking stages complete or
    /// skipping the harvest. Only mandatory gains are collected here today;
    /// optional cards need resume chaining before they can be collected.
    pub fn run_pre_harvest_returning_home_stages(&mut self) -> Result<()> {
        self.run_returning_home_stages(false)
    }

    fn run_returning_home_stages(&mut self, allow_offers: bool) -> Result<()> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        // The work phase is over: later gains no longer count for A053.
        self.public.count_work_phase_building_gains(false);
        let stages = [
            ReturningHomeStage::ReturningHomeStart,
            ReturningHomeStage::WorkerReturning,
            ReturningHomeStage::DuringReturningHome,
            ReturningHomeStage::AfterReturningHome,
        ];
        for stage in stages {
            if self.public.returning_home.is_stage_completed(stage) {
                continue;
            }
            let mut effects = if allow_offers && stage == ReturningHomeStage::AfterReturningHome {
                crate::returning_home::night_school_effects(self)
            } else {
                crate::returning_home::scheduled_gains(self, stage)
            };
            if allow_offers && stage == ReturningHomeStage::ReturningHomeStart {
                effects.extend(crate::returning_home::copy_offers(self));
            }
            let transition = execute_returning_home_queue(self, stage, effects)?;
            if let Transition::Paused(pending) = transition {
                if allow_offers
                    && (crate::returning_home::is_night_school_offer(&pending)
                        || crate::returning_home::is_copy_offer(&pending))
                {
                    return Ok(());
                }
                return Err(format!(
                    "returning-home stage {stage:?} paused for a decision; paused returning-home decisions are not yet wired into this path"
                ));
            }
            if stage == ReturningHomeStage::WorkerReturning {
                self.public.returning_home.workers_returned = true;
            }
        }
        Ok(())
    }

    /// Execute the post-harvest `RoundEnd` stage. Idempotent per round.
    ///
    /// Card-declared optional payments (A029 ビールベンチ,
    /// `CardEffect::ReturningHomeOptionalPayment`) schedule here through
    /// `returning_home::scheduled_round_end_effects` and pause with the
    /// owner's Accept/Decline decision (stored on `Game::pending` with a
    /// `Continuation::ReturningHome` at the `RoundEnd` stage). The returned
    /// `Transition::Paused` tells the round-flow callers
    /// (`next_worker_or_round`, `finish_harvest_resume`) to stop before the
    /// round-end dispatch; the resolution resumes the remaining queue and the
    /// round tail via [`Self::finish_round_end_after_pause`]. The one-shot
    /// headless path resolves the pause with the stored decline default, so
    /// `apply` never surfaces it.
    pub fn run_post_harvest_round_end_stage(&mut self) -> Result<Transition> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        if !self
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd)
        {
            let effects = crate::returning_home::scheduled_round_end_effects(self);
            let transition =
                execute_returning_home_queue(self, ReturningHomeStage::RoundEnd, effects)?;
            if let Transition::Paused(pending) = transition {
                return Ok(Transition::Paused(pending));
            }
        }
        Ok(Transition::Completed)
    }

    /// The tail of `next_worker_or_round` after the `RoundEnd` stage completed:
    /// round-end card dispatch, the A165 猪飼い extra breeds, and the round
    /// advance. Shared with the returning-home pause resume
    /// (`Continuation::ReturningHome` at `ReturningHomeStage::RoundEnd`), so a
    /// paused optional payment (A029) and the uninterrupted round flow take
    /// exactly the same boundary.
    pub(crate) fn finish_round_end_after_pause(&mut self) -> Result<()> {
        // C084 ライ麦飼料 family (A084/C084/D167): the round has fully
        // resolved (workers placed, harvest done). The dispatch fires in
        // every round; each card's own condition (non-harvest rounds only)
        // gates whether anything happens.
        if self.card_set.enabled() {
            self.dispatch_round_end()?;
        }
        // A165 猪飼い (Pig Breeder): the round-12-end species-specific extra
        // breed resolves on this same boundary, after the ordinary round-end
        // dispatch and while the round counter still holds 12. An open pending
        // decision means the boundary has not finished resolving; the resumed
        // pass reruns it, and the rule's once-per-game flag keeps the breed to
        // exactly one offspring.
        if self.card_set.enabled() && self.pending.is_none() {
            self.resolve_round_end_extra_breeds_for_owners()?;
        }
        if self.public.round == 14 {
            self.public.finished = true;
        } else {
            self.start_round()?;
        }
        Ok(())
    }

    /// C125 夜間労働者 (Nightworker): accumulation spaces eligible for the
    /// owner's optional before-work-phase placement — free-to-enter
    /// accumulation spaces of a building material (wood/clay/reed/stone)
    /// whose count in the owner's personal supply is 0. Food accumulations
    /// are excluded (`card_effect_special_ops::is_building_material`), and
    /// the same revealed/unused/mutual-exclusion filter
    /// `available_spaces_for_resume` uses keeps unrevealed and occupied
    /// spaces out. Returns an empty list when the owner has no free worker
    /// left in this work phase.
    pub(crate) fn before_work_phase_worker_options(&self, owner: usize) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        let placed = self.public.workers_placed.get(owner).copied().unwrap_or(0);
        let quota = self.public.work_quota.get(owner).copied().unwrap_or(0);
        if placed >= quota {
            return vec![];
        }
        let players = self.config.players;
        self.available_spaces_for_resume()
            .into_iter()
            .filter(|&space| {
                let Some((good, _)) = space.accumulation_for(players) else {
                    return false;
                };
                crate::card_effect_special_ops::is_building_material(good)
                    && self.public.players[owner].supply.get(good) == 0
            })
            .collect()
    }

    /// C125 夜間労働者 (Nightworker): create the optional night-placement
    /// offer at the start of a work phase, for the first eligible owner in
    /// seat order. Does nothing when no owner qualifies (card not played,
    /// no free worker, or every building material already counted in the
    /// owner's personal supply) or when a decision is already stored.
    pub(crate) fn offer_before_work_phase_placement(&mut self) -> Result<()> {
        if self.public.finished || self.pending.is_some() || !self.card_set.enabled() {
            return Ok(());
        }
        for owner in 0..self.public.players.len() {
            if !self.player_has_passive(
                owner,
                crate::cards::PassiveRule::BeforeWorkPhaseWorkerPlacement,
            ) {
                continue;
            }
            let options = self.before_work_phase_worker_options(owner);
            if options.is_empty() {
                continue;
            }
            let decision_id = self.next_decision_id;
            self.next_decision_id += 1;
            self.pending = Some(crate::pending::PendingDecision::new(
                decision_id,
                owner,
                crate::pending::PendingKind::BeforeWorkPhaseWorkerPlacement {
                    source_card: "C125".to_string(),
                    options,
                },
                self.state_hash(),
                serde_json::json!({ "type": "before_work_phase_placement", "owner": owner }),
            ));
            return Ok(());
        }
        Ok(())
    }

    /// C125 夜間労働者: apply an accepted night placement — move the space's
    /// whole accumulation into the owner's personal supply and place one
    /// person there against the normal worker quota. The printed text has
    /// the game continue from the start player afterwards, so
    /// `active_player` is deliberately left untouched. (Level-1 scope: the
    /// placement is a rules placement, not a regular worker action, so
    /// after-worker card triggers do not fire on it.)
    pub(crate) fn apply_before_work_phase_worker_placement(
        &mut self,
        owner: usize,
        space: Space,
    ) -> Result<()> {
        let Some((good, _)) = space.accumulation_for(self.config.players) else {
            return Err("night placement space is not an accumulation space".into());
        };
        let n = self.public.accumulations.remove(&space).unwrap_or(0);
        self.public.players[owner].supply.gain(good, n);
        self.commit_worker_placement(owner, space);
        Ok(())
    }

    fn c129_can_share_urgent_wish(&self, player: usize) -> bool {
        let space = Space::FamilyGrowthNoRoom;
        // Occupancy must be exactly one person by BOTH occupancy records: the
        // legacy per-space count map and the shared SpaceOccupancyLedger
        // (issue #1597's common placement base). Real placements update the
        // two together in `commit_worker_placement`, so taking the larger
        // count is a no-op there; it only closes the gap for states where one
        // record carries a co-occupant the other has not replayed (for
        // example a second person of the round recorded only in the shared
        // ledger). Two or more occupants are not a single-occupant share.
        let occupants = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0)
            .max(
                u8::try_from(self.public.space_occupancy_ledger.occupants_of(space).len())
                    .unwrap_or(u8::MAX),
            );
        (12..=13).contains(&self.public.round)
            && occupants == 1
            && self
                .public
                .c129_urgent_wish_first_worker
                .is_some_and(|first| {
                    first != player && self.public.space_occupant_owner.get(&space) == Some(&first)
                })
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren,
            )
    }

    /// Whether `player` may place on an already-used `space` via A025 Bassinet
    /// (first non-accumulating single-occupant space, once per round) or A026
    /// Sleeping Corner (the Wish-for-Children space with one occupant).
    /// Shared by `legal_spaces`, the apply gate and `preview_harvest` so every
    /// entry point agrees.
    pub(crate) fn passive_shared_space_allowed(&self, player: usize, space: Space) -> bool {
        if space == Space::ForestClayGap {
            return self.a162_bassinet_share_allowed(player);
        }
        // B151 小百姓 (Little Peasant): every action space EXCEPT the Meeting
        // Place counts as unoccupied for the owner while they live in a
        // 2-room wooden house — no exactly-one-occupant condition (unlike
        // A025/A026 below). The additional-space mutual-exclusion rule stays
        // engine-level data and is enforced separately by every caller, so
        // it is not part of this gate.
        if space != Space::MeetingPlace && self.little_peasant_active(player) {
            return true;
        }
        if self.occupancy_ignore_allowed(player, space) {
            return true;
        }
        let me = &self.public.players[player];
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 {
            return false;
        }
        // The single occupant must be a DIFFERENT player: both official texts
        // cover a space "another player is using alone" (A025: 他のプレイヤー
        // が1人で使っている最初の累積でないアクションスペース, A026: 他のプレイ
        // ヤーの労働者がいる), and the base rule (2016 Lookout p.8) already
        // forbids using one space twice in a work phase. A re-entry by the
        // first occupant themselves is therefore never a share.
        if self.public.space_occupant_owner.get(&space).copied() == Some(player) {
            return false;
        }
        // A026 Sleeping Corner: either Wish-for-Children space (Basic or
        // Urgent) with exactly one occupant — the owner check above already
        // rejects a self-share (occupied_by_others: true).
        if me.has_sleeping_corner
            && matches!(
                space,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
            )
        {
            return true;
        }
        if space == Space::FamilyGrowthNoRoom && self.c129_can_share_urgent_wish(player) {
            return true;
        }
        self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied)
            && !me.bassinet_first_occupied_used
            && space.accumulation_for(self.config.players).is_none()
            && Some(space) == self.bassinet_first_shared_space(player)
    }

    /// A025 may enter the Forest Tallyman's first occupied, non-accumulating
    /// space. Ordinary occupancy-ignoring cards do not grant this access.
    pub(crate) fn a162_bassinet_share_allowed(&self, player: usize) -> bool {
        self.bassinet_first_shared_space(player) == Some(Space::ForestClayGap)
    }

    /// B151 小百姓 (Little Peasant): true when `player` owns the card and
    /// lives in a 2-room wooden house — the live condition of the printed
    /// occupancy rule. The Meeting Place exception is checked by the callers.
    fn little_peasant_active(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.house == House::Wood
            && me.rooms() == 2
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
            )
    }

    /// Dispatch the after-sow trigger (`card_events::dispatch_after_sow_with_payload`)
    /// for the player who just resolved a Sow, recording the rich `SowPayload` on
    /// `Player::last_sow_payload`. Called by the engine's sow sites
    /// (GrainUtilization / Cultivation) right after `engine::sow` succeeded with
    /// at least one planting.
    pub(crate) fn dispatch_after_sow_with_payload(
        &mut self,
        player: usize,
        payload: crate::sow_hooks::SowPayload,
    ) -> Result<()> {
        crate::card_events::dispatch_after_sow_with_payload(
            &self.card_set,
            player,
            Some(&payload),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// Execute a granted-action pending resolution (e.g., E115 Seed Servant:
    /// `CardEffect::GrantActionAfterSpace`). `None` declines the optional
    /// granted action. The accepted `Detail` shapes mirror the ordinary
    /// Bake Bread / Sow spaces (`Detail::Sow` / `Detail::SowDetailed`), and
    /// execution goes through the same canonical baking / sow helpers, so a
    /// granted action and the space action can never disagree. A granted
    /// Sow fires the after-sow trigger just like `SowOneField`; a successful
    /// granted bake dispatches the same post-harvest Bake event as ordinary
    /// baking, without treating the granted action as another worker action.
    pub(crate) fn execute_granted_action(
        &mut self,
        player: usize,
        action: crate::turn_flow_ops::GrantedActionKind,
        detail: Option<&Detail>,
    ) -> Result<()> {
        use crate::turn_flow_ops::GrantedActionKind;
        let Some(detail) = detail else {
            return Ok(());
        };
        match (action, detail) {
            (GrantedActionKind::BakeBread, Detail::Sow { plantings, bake })
                if plantings.is_empty() && *bake > 0 =>
            {
                bake_bread(&mut self.public.players[player], *bake)?;
                self.dispatch_granted_post_harvest_bake(player)
            }
            (GrantedActionKind::BakeBread, Detail::SowDetailed { plantings, baking })
                if plantings.is_empty() && !baking.is_empty() =>
            {
                bake_allocated(&mut self.public.players[player], baking)?;
                self.dispatch_granted_post_harvest_bake(player)
            }
            (GrantedActionKind::Sow, Detail::Sow { plantings, bake: 0 })
                if !plantings.is_empty() =>
            {
                sow(&mut self.public.players[player], plantings)?;
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    &self.public.players[player],
                    None,
                    false,
                    plantings,
                    &[],
                );
                self.dispatch_after_sow_with_payload(player, payload)?;
                Ok(())
            }
            (GrantedActionKind::Sow, Detail::SowDetailed { plantings, baking })
                if !plantings.is_empty() && baking.is_empty() =>
            {
                sow(&mut self.public.players[player], plantings)?;
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    &self.public.players[player],
                    None,
                    false,
                    plantings,
                    &[],
                );
                self.dispatch_after_sow_with_payload(player, payload)?;
                Ok(())
            }
            _ => Err("invalid detail for granted action".into()),
        }
    }

    fn dispatch_granted_post_harvest_bake(&mut self, player: usize) -> Result<()> {
        // The only registered post-harvest Bake effect is A063, an automatic
        // gain. Do not invent another post-work chain or a worker-space use.
        crate::card_events::dispatch_after_harvest_bake_with_accumulations(
            &self.card_set,
            player,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            &mut self.pending,
            false,
        )?;
        Ok(())
    }

    /// C084 ライ麦飼料 family (A084/C084/D167) and B139 森林科学者: dispatch
    /// the round-end trigger for every player
    /// (`card_events::dispatch_round_end`). Called by `next_worker_or_round`
    /// after the harvest (if any) resolved and before the round counter
    /// advances; each card's own condition gates whether anything happens
    /// (the C084 family only on non-harvest rounds, B139 in every round's
    /// Return Home phase when no wood stands on the board). The live public
    /// accumulation ledger is threaded read-only for B139's board condition.
    pub fn dispatch_round_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_round_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.public.accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// Owner-specific end-of-work gains, also projected during harvest planning.
    pub(crate) fn dispatch_owner_work_phase_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_work_phase_owner_usage(
            &self.card_set,
            &mut self.public.players,
            &self.public.used_by_player,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

    /// B117 情報屋 / B160 飲み屋の亭主: dispatch the end-of-work-phase trigger
    /// for every player (`card_events::dispatch_work_phase_end`). Called by
    /// `next_worker_or_round` once the round's quota is filled, before the
    /// harvest begins.
    fn dispatch_work_phase_end(&mut self) -> Result<()> {
        self.dispatch_owner_work_phase_end()?;
        let family_before: Vec<_> = self.public.players.iter().map(|p| p.family).collect();
        crate::card_events::dispatch_work_phase_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        // A final work-phase receipt (such as B160) can empty B021. Notify
        // listeners before returning home and the ensuing feeding stage.
        for (seat, before) in family_before.into_iter().enumerate() {
            if self.public.players[seat].family > before {
                crate::card_events::settle_family_growth(self, seat, before)?;
            }
        }
        Ok(())
    }

    /// One-shot transactional apply that CANNOT represent a card-effect
    /// interrupt.
    ///
    /// Contract (Issue #268 / R2-P0-2): if the action's post-work card chain
    /// would pause on an Interrupt-phase choice, the call returns a precise
    /// `Err` and the game state is left byte-for-byte unchanged (the pause is
    /// detected on a working clone before any commit). Callers that must
    /// support interrupts use [`Self::apply_with_plans`] and then
    /// `Game::resolve_pending_and_resume`.
    pub fn apply(&mut self, action: Action) -> Result<()> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_harvest_policy(action, &SimpleHarvestDetails)
    }

    /// Apply a worker action while exposing card and round-start decisions to
    /// the caller. Resolve a returned pause with `resolve_pending_and_resume`.
    pub fn apply_with_decisions(&mut self, action: Action) -> Result<Transition> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_plans(action, None, None, &SimpleHarvestDetails)
    }
    /// One-shot apply with an explicit harvest policy. Same interrupt contract
    /// as [`Self::apply`]: a pause is rejected with a precise `Err` and no
    /// state change.
    pub fn apply_with_harvest_policy(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<()> {
        self.apply_with_plans_impl(action.canonical_market_detail(), None, None, policy, false)
            .map(|_| ())
    }

    /// Web retains owner E102 offers at the new round without switching
    /// unrelated post-work decisions to a different execution mode.
    pub(crate) fn apply_web_round_boundary(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition> {
        self.apply_work_with_pause_options(
            action.canonical_market_detail(),
            None,
            None,
            policy,
            WorkResolution::LiveWebRoundBoundary,
        )
    }

    /// Read-only, transactional validation using the exact same engine path as
    /// `apply`. Human input and AI selections share this validator; it never
    /// modifies `self` and rejects illegal details before any state change.
    pub fn validate_action(&self, action: &Action) -> Result<()> {
        self.probe_action(action).map(|_| ())
    }

    /// The transition and its discarded projection let an interactive caller
    /// quote the resources actually held at the pause, not before the worker.
    pub(crate) fn probe_action(&self, action: &Action) -> Result<(Transition, Self)> {
        let mut projected = self.search_clone();
        let step = projected.apply_with_decisions(action.clone())?;
        Ok((step, projected))
    }

    /// Staged detail query for the active player. See [`DetailHints`].
    pub fn detail_hints(&self, space: Space) -> DetailHints {
        use crate::cards::CardKind;
        let active = self.public.active_player;
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[active],
            &self.public,
            Some(space),
        );
        let me = payer.as_ref();
        let mut hints = DetailHints::default();
        let plow_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && (me.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(me.farm[j].tile, Tile::Field { .. })))
        };
        let room_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && neighbors(i)
                    .iter()
                    .any(|&j| matches!(me.farm[j].tile, Tile::Room))
        };
        if matches!(space, Space::Farmland | Space::Cultivation) {
            hints.plow_cells = (0..FARM_CELLS).filter(|&i| plow_legal(i)).collect();
            if may_plow_two(me, &self.card_set.definitions) {
                hints.skimmer_plow_pairs = skimmer_plow_pairs(me).collect();
            }
        }
        if matches!(space, Space::FarmExpansion) {
            hints.room_cells = (0..FARM_CELLS).filter(|&i| room_legal(i)).collect();
            hints.stable_cells = (0..FARM_CELLS)
                .filter(|&i| stable_site_available(me, i))
                .collect();
        }
        if matches!(space, Space::GrainUtilization | Space::Cultivation) {
            hints.sow_fields = (0..FARM_CELLS)
                .filter(|&i| {
                    matches!(
                        me.farm[i].tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
                })
                .chain(wood_sow_cells(me))
                .collect();
        }
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .count();
        let hand = &self.cards.hands[active];
        let play_context = crate::cards::CardPlayContext::for_seat(&self.public, active);
        let grown = matches!(
            space,
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth
        )
        .then(|| me.clone())
        .and_then(|mut p| grow(&mut p, true, self.public.round).ok().map(|()| p));
        let playable = |kind: CardKind, fee: u32| -> Vec<String> {
            hand.iter()
                .filter(|id| {
                    self.card_set.definition(id).is_some_and(|card| {
                        // MultiType (D025) rides the minor-improvement channel
                        // only; the occupation channel keeps exact-kind matching.
                        let channel_matches = card.kind == kind
                            || matches!(
                                (card.kind, kind),
                                (
                                    crate::cards::CardKind::MultiType,
                                    crate::cards::CardKind::MinorImprovement
                                )
                            );
                        channel_matches
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                card,
                                if card.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                                    )
                                }) {
                                    grown.as_ref().unwrap_or(me)
                                } else {
                                    me
                                },
                                play_context,
                                fee,
                            )
                            && self.engine_card_prereqs_met(card, active)
                    })
                })
                .cloned()
                .collect()
        };
        match space {
            Space::Lessons => {
                hints.occupations = playable(CardKind::Occupation, u32::from(occupations > 0));
            }
            Space::ExtraLessons => {
                let fee = if self.config.players == 3 || occupations >= 2 {
                    2
                } else {
                    1
                };
                hints.occupations = playable(CardKind::Occupation, fee);
            }
            Space::MajorImprovement => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        affordable_with_cards(&self.card_set.definitions, me, i, false)
                            || can_exchange_fireplace_for(me, i)
                    })
                    .collect();
            }
            Space::MeetingPlace => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        crate::cards::major_via_minor_allowed(&self.card_set, &me.played_cards, i)
                            && (affordable_with_cards(&self.card_set.definitions, me, i, true)
                                || can_exchange_fireplace_for(me, i))
                    })
                    .collect();
            }
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
            }
            Space::HouseRedevelopment | Space::FarmRedevelopment => {
                hints.renovation_targets = self
                    .worker_renovation_quotes(space)
                    .into_iter()
                    .map(|quote| quote.target)
                    .collect();
            }
            _ => {}
        }
        hints
    }

    pub(crate) fn worker_renovation_quotes(&self, space: Space) -> Vec<RenovationTargetQuote> {
        if !matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment) {
            return vec![];
        }
        let player = &self.public.players[self.public.active_player];
        let payer = placement_payer(
            &self.card_set.definitions,
            player,
            &self.public,
            Some(space),
        );
        work_renovation_quotes(&payer, &self.card_set)
    }

    /// Bounded, read-only fencing suggestions for the active player. It does
    /// not enumerate every connected subset: it offers single- and two-cell
    /// new pastures, one-cell extensions of existing pastures, and the
    /// deterministic splits the default policy already finds. The engine still
    /// validates any submitted construction.
    pub fn fence_hints(&self) -> crate::hints::FenceHints {
        self.fence_hints_for(Space::Fencing)
    }

    pub(crate) fn fence_hints_for(&self, space: Space) -> crate::hints::FenceHints {
        use crate::hints::{FenceHints, FenceProposal};
        let owner = &self.public.players[self.public.active_player];
        let payer =
            checked_placement_payer(&self.card_set.definitions, owner, &self.public, Some(space));
        let Some(payer) = payer else {
            return FenceHints {
                available_wood: owner.supply.wood,
                available_clay: owner.supply.clay,
                free_fence_wood: owner.free_fence_wood,
                remaining_segments: 15usize.saturating_sub(owner.fence_budget_used()),
                extendable_cells: Vec::new(),
                proposals: Vec::new(),
            };
        };
        let p = payer.as_ref();
        let free = p.free_fence_wood;
        let budget = p.fence_material_budget();
        let remaining = 15usize.saturating_sub(p.fence_budget_used());
        let mut proposals: Vec<FenceProposal> = Vec::new();
        let mut extendable = BTreeSet::new();
        for pasture in &p.pastures {
            for &cell in &pasture.cells {
                for adj in neighbors(cell) {
                    if matches!(p.farm[adj].tile, Tile::Empty) {
                        extendable.insert(adj);
                    }
                }
            }
        }
        let touches_existing = |region: &[usize]| {
            region.iter().any(|&i| {
                neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
            })
        };
        // Splits first: they are rare but important, so never crowd them out.
        if let Some(regions) = split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, None, "split") {
                proposals.push(proposal);
            }
        }
        if let Some((regions, occupancy)) = split_occupied_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        } else if let Some((regions, occupancy)) = general_split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        }
        // Two-cell new pastures: guarantee multi-cell shapes are visible even
        // when there are many single-cell options.
        let mut multi = 0usize;
        for a in 0..FARM_CELLS {
            if multi >= 8 {
                break;
            }
            if !matches!(p.farm[a].tile, Tile::Empty) {
                continue;
            }
            for b in neighbors(a) {
                if multi >= 8 {
                    break;
                }
                if b < a || !matches!(p.farm[b].tile, Tile::Empty) {
                    continue;
                }
                if !p.pastures.is_empty() && !touches_existing(&[a, b]) {
                    continue;
                }
                if let Some(proposal) = fence_proposal(p, budget, vec![vec![a, b]], None, "new") {
                    proposals.push(proposal);
                    multi += 1;
                }
            }
        }
        // Single-cell new pastures, bounded so the dialog stays readable.
        let mut singles = 0usize;
        for i in 0..FARM_CELLS {
            if singles >= 8 {
                break;
            }
            if !matches!(p.farm[i].tile, Tile::Empty) {
                continue;
            }
            if !p.pastures.is_empty() && !touches_existing(&[i]) {
                continue;
            }
            if let Some(proposal) = fence_proposal(p, budget, vec![vec![i]], None, "new") {
                proposals.push(proposal);
                singles += 1;
            }
        }
        FenceHints {
            available_wood: p.supply.wood,
            available_clay: p.supply.clay,
            free_fence_wood: free,
            remaining_segments: remaining,
            extendable_cells: extendable.into_iter().collect(),
            proposals,
        }
    }

    /// Full transactional apply that CAN report a card-effect interrupt.
    ///
    /// Contract (Issue #268): a work action whose post-work card chain hits an
    /// Interrupt-phase choice returns [`Transition::Paused`]; the mid-action
    /// state is committed and the decision (with its typed continuation) is
    /// stored in `Game::pending`. The caller completes the action with
    /// `Game::resolve_pending_and_resume`.
    pub(crate) fn apply_with_plans(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
    ) -> std::result::Result<Transition, String> {
        self.apply_with_plans_impl(
            action.canonical_market_detail(),
            forced,
            forced_breeding,
            policy,
            true,
        )
    }

    /// Shared implementation of the transactional apply. `allow_pause` selects
    /// the interrupt contract: when `true` a pause is committed and returned
    /// (the full API); when `false` a pause is rejected with a precise `Err`
    /// BEFORE any state is committed, leaving the game untouched (the one-shot
    /// `apply`/`apply_with_harvest_policy` API, which cannot represent a paused
    /// state). See [`Self::apply`].
    ///
    /// New requests canonicalize empty market payments before this point.
    /// Replay passes the recorded detail unchanged: wrapped v5 events could
    /// have completed without firing A017. Keep validating the original
    /// transition and its hashes, never retry a mismatched replay.
    pub(super) fn apply_with_plans_impl(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        allow_pause: bool,
    ) -> std::result::Result<Transition, String> {
        self.apply_work_with_pause_options(
            action,
            forced,
            forced_breeding,
            policy,
            WorkResolution::Live { allow_pause },
        )
    }

    // Work effects can change the actual final placement (for example E003
    // returns one of the workers). Strict replay checks the recorded plan
    // shape only after the work and its effects have run.
    pub(super) fn apply_work_with_pause_options(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        resolution: WorkResolution,
    ) -> std::result::Result<Transition, String> {
        let (allow_pause, offer_trigger_order) = match resolution {
            WorkResolution::Live { allow_pause } => (allow_pause, allow_pause),
            WorkResolution::ReplayPaused {
                offer_trigger_order,
            } => (true, offer_trigger_order),
            WorkResolution::ReplayWebWaresSalesman => (true, false),
            WorkResolution::LiveWebRoundBoundary | WorkResolution::ReplayComplete => (false, false),
        };
        let player = self.public.active_player;

        // Handle card action spaces (A039, A162, D116, E161) before board space validation.
        if let Detail::UseCardActionSpace { card_id } = &action.detail {
            // Validate that the card action space exists and is available for this player.
            use crate::card_action_space_ops::BoardOccupancySnapshot;
            let board = BoardOccupancySnapshot {
                forest_occupied: self.public.used.contains(&Space::Forest),
                clay_pit_occupied: self.public.used.contains(&Space::ClayPit),
            };
            let actor_supply = &self.public.players[player].supply;
            self.public
                .card_action_spaces
                .can_use_space(card_id, player, actor_supply, &board)
                .map_err(|e| format!("{e:?}"))?;
        } else if !self.available_spaces().contains(&action.space)
            && !self.passive_shared_space_allowed(player, action.space)
        {
            return Err(format!("illegal space {:?}", action.space));
        }
        // A before-work effect can suspend before the regular detail guard.
        // Never expose such a decision for an unowned two-field action.
        if matches!(action.detail, Detail::CultivateTwo { .. })
            && !may_plow_two(&self.public.players[player], &self.card_set.definitions)
        {
            return Err("cultivation details required".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // The event budget guards against unbounded effect chains WITHIN one
        // action, so each action starts from the full budget again.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        // Before-work card triggers (e.g., D017 Drill Harrow: optional plow before
        // unconditional Sow). Runs BEFORE `execute_work` so the action sees the
        // modified board/supply after resolution.
        if next.card_set.enabled() {
            if let Some((before_decision, next_stage, next_card_index, next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
                    0,
                )?
            {
                if !allow_pause {
                    let original = self.clone();
                    let result = self
                        .commit_before_work_pause_decision(
                            next,
                            Box::new(before_decision),
                            player,
                            &action,
                            &forced,
                            &forced_breeding,
                            next_card_index,
                            next_stage,
                            next_owner,
                            before,
                            record,
                        )
                        .and_then(|step| {
                            self.finish_automatic_work_choices(step, resolution, policy)
                        });
                    if result.is_err() {
                        *self = original;
                    }
                    return result;
                }
                return self.commit_before_work_pause_decision(
                    next,
                    Box::new(before_decision),
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    next_card_index,
                    next_stage,
                    next_owner,
                    before,
                    record,
                );
            }
        }
        next.execute_worker_with_field_gains(&self.public.players[player], &action)?;
        let (card_transition, pause_step) = if let Some(play_pending) = next.pending.take() {
            (
                Transition::Paused(Box::new(play_pending)),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            next.apply_post_work_card_effects(
                player,
                &action,
                &self.public.players[player],
                PostWorkMode::Commit(offer_trigger_order),
                &self.public.accumulations,
                &self.public.animal_accumulations,
            )?
        };
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        match card_transition {
            Transition::Completed => {}
            Transition::Paused(pending)
                if !allow_pause
                    && !(matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                        && pending.player == 0
                        && pending.wares_salesman_options().is_some()) =>
            {
                // R2-P0-2 / PR #392 headless contract: `apply` /
                // `apply_with_harvest_policy` cannot represent a paused state.
                // A decision with a deterministic, legal default (the A-deck
                // after_worker_space cards, whose handlers only offer legal
                // options) is instead committed and resolved with that default
                // inside this same transaction — so the AI, headless runners
                // and batch simulations never stall on it. The default travels
                // as a real `pending_resolution` event, so replay and the
                // re-run hash stay exact. Every other decision keeps the
                // precise Err below: `next` is NOT committed, so the game is
                // byte-for-byte unchanged.
                let original = self.clone();
                let post_work_stamp = PostWorkStamp::from_headless(action.space, &pending);
                let result = self
                    .commit_pause_decision(
                        next,
                        pending,
                        player,
                        &action,
                        &forced,
                        &forced_breeding,
                        pause_step,
                        before,
                        record,
                        post_work_stamp,
                    )
                    .and_then(|step| self.finish_automatic_work_choices(step, resolution, policy));
                if result.is_err() {
                    *self = original;
                }
                return result;
            }
            Transition::Paused(pending) => {
                // Preserve the original headless post-work entry in replayed saves.
                let post_work_stamp = if matches!(
                    resolution,
                    WorkResolution::LiveWebRoundBoundary | WorkResolution::ReplayWebWaresSalesman
                ) && pending.player == 0
                    && pending.wares_salesman_options().is_some()
                {
                    PostWorkStamp::WebWaresSalesman
                } else if offer_trigger_order {
                    PostWorkStamp::None
                } else {
                    PostWorkStamp::from_headless(action.space, &pending)
                };
                if !offer_trigger_order && post_work_stamp == PostWorkStamp::None {
                    return Err("recorded automatic post-work mode did not bypass an order".into());
                }
                let transition = self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                    post_work_stamp,
                )?;
                return Ok(transition);
            }
        }
        // Commit the placement (board space or card action space).
        if let Detail::UseCardActionSpace { card_id } = &action.detail {
            next.commit_card_action_space_placement(player, card_id);
        } else {
            // A025 Bassinet: consume the once-per-round ability when this
            // placement enters the round's first non-accumulating space through
            // the shared-entry exception, then run the shared space/worker
            // bookkeeping (chronological-first record, occupants, used set).
            next.consume_bassinet_share(player, action.space);
            next.commit_work_action(player, &action)?;
            next.record_work_phase_commit(player, action.space, &self.public.players[player]);
        }
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        if let Some(transition) = next.pause_at_night_school()? {
            crate::validation::check_full(&next)?;
            if forced.is_some() || forced_breeding.is_some() {
                return Err("harvest plans precede the Night-School Student decision".into());
            }
            if matches!(resolution, WorkResolution::ReplayComplete) {
                return Err("recorded Night-School Student decision is missing".into());
            }
            if record {
                next.log.events.push(Event {
                    player: Some(player),
                    kind: "work".into(),
                    payload: serde_json::to_value(RecordedAction::Work {
                        player,
                        action,
                        harvest_plans: None,
                        breeding_plans: None,
                    })
                    .map_err(|error| error.to_string())?,
                    before,
                    after: next.state_hash(),
                });
            }
            if allow_pause || matches!(resolution, WorkResolution::LiveWebRoundBoundary) {
                *self = next;
                return Ok(transition);
            }
            let transition = next.finish_automatic_work_choices(transition, resolution, policy)?;
            *self = next;
            return Ok(transition);
        }
        if matches!(resolution, WorkResolution::ReplayComplete)
            && (forced.is_some() != will_harvest || forced_breeding.is_some() != will_harvest)
        {
            return Err("replay harvest decisions missing or unexpected".into());
        }
        if !will_harvest && (forced.is_some() || forced_breeding.is_some()) {
            return Err("harvest plans supplied on non-harvest move".into());
        }
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = forced {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_pre_harvest()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            preview.prepare_pre_harvest()?;
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = forced_breeding {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload: serde_json::to_value(RecordedAction::Work {
                    player,
                    action,
                    harvest_plans,
                    breeding_plans,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        // Unlike post-work offers, B109 opens during occupation play. It
        // becomes answerable only after placement has fully settled.
        if next.pending.as_ref().is_some_and(|pending| {
            pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
        }) {
            let action_hash = next.state_hash();
            let pending = next.pending.as_mut().expect("B109 offer exists");
            pending.id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.state_hash_before = action_hash;
        }
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        if !allow_pause && matches!(transition, Transition::Paused(_)) {
            let original = self.clone();
            *self = next;
            let mut current = transition;
            for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                let Transition::Paused(ref pending) = current else {
                    return Ok(current);
                };
                if matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                    && (crate::round_boundary::keep_live_web_round_boundary(pending)
                        || crate::returning_home::is_ale_benches_offer(pending)
                        || pending.asset_value_options().is_some()
                        || pending.is_d132_exemption_offer())
                {
                    return Ok(current);
                }
                let Some(default) = pending.headless_default_resolution() else {
                    *self = original;
                    return Err("round-start decision requires a player choice".into());
                };
                current = match self.resolve_pending_and_resume(default) {
                    Ok(value) => value,
                    Err(error) => {
                        *self = original;
                        return Err(error);
                    }
                };
            }
            *self = original;
            return Err("round-start decisions did not converge".into());
        }
        *self = next;
        Ok(transition)
    }

    /// Preserve the second E144 question when a CPU's same converter play
    /// first opens E122. Only this actual worker/choice pair has an automatic
    /// first answer here; a human's E122 and unrelated gain choices do not.
    pub(crate) fn wares_salesman_cpu_prefix_default(
        &self,
        pending: &crate::pending::PendingDecision,
    ) -> Option<crate::pending::PendingResolution> {
        use crate::pending::{Continuation, PendingKind, PendingResolution};
        let (
            PendingKind::ChooseGain {
                source_card,
                options,
            },
            Continuation::PostWork {
                player, completion, ..
            },
        ) = (&pending.kind, &pending.continuation)
        else {
            return None;
        };
        if pending.player == 0 || pending.player != *player || source_card != "E122" {
            return None;
        }
        crate::card_events::wares_salesman_work_offer(
            &self.card_set,
            &self.public.players,
            *player,
            &completion.previous_player,
            &completion.action,
        )?;
        options
            .first()
            .cloned()
            .map(|chosen| PendingResolution::ChooseGain { chosen })
    }

    /// Drain deterministic decisions as part of the staged work transaction.
    /// The caller commits the complete result, or restores the pre-work state.
    fn finish_automatic_work_choices(
        &mut self,
        mut step: Transition,
        mode: WorkResolution,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition> {
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(pending) = &step else {
                return Ok(step);
            };
            if matches!(mode, WorkResolution::LiveWebRoundBoundary)
                && (crate::returning_home::keep_live_web_home_offer(pending)
                    || (pending.player == 0
                        && crate::paper_knife::web_sequence_offer(self, pending).is_some())
                    || pending.asset_value_options().is_some()
                    || pending.is_d132_exemption_offer()
                    || (pending.player == 0 && pending.wares_salesman_options().is_some()))
            {
                return Ok(step);
            }
            let default = if (crate::returning_home::is_night_school_offer(pending)
                || crate::returning_home::is_copy_offer(pending))
                && HARVEST_ROUNDS.contains(&self.public.round)
            {
                self.plan_automatic_night_school_decline(pending, policy)?
            } else {
                pending.headless_default_resolution().or_else(|| {
                    if matches!(mode, WorkResolution::LiveWebRoundBoundary) {
                        self.wares_salesman_cpu_prefix_default(pending)
                    } else {
                        None
                    }
                }).ok_or(
                    "action paused on a pending decision; apply cannot represent an interrupt — use apply_with_plans and Game::resolve_pending_and_resume",
                )?
            };
            step = self.resolve_pending_and_resume(default)?;
        }
        if matches!(step, Transition::Completed) {
            Ok(step)
        } else {
            Err("headless default resolution did not converge".into())
        }
    }

    /// Returns true if `player` owns a `before_bake_bread` card (B067 手押し台車,
    /// D066 陶磁器) that can supply grain before baking AND the player owns a
    /// baking improvement, unlocking `Space::GrainUtilization` even with 0 grain.
    fn can_unlock_bake_before_work(&self, player: usize) -> bool {
        if !self.card_set.enabled() {
            return false;
        }
        let me = &self.public.players[player];
        let has_bake_imp = me.improvements.iter().any(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
                    | Improvement::ClayOven
                    | Improvement::StoneOven
            )
        });
        if !has_bake_imp {
            return false;
        }
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        me.played_cards.iter().any(|cid| {
            self.card_set.definition(cid).is_some_and(|def| {
                def.effects.iter().any(|eff| match eff {
                    crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                        good,
                        amount,
                    } => *good == Good::Grain && *amount > 0 && accum_workers > 0,
                    crate::cards::CardEffect::BeforeBakeOptionalExchange {
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    crate::cards::CardEffect::BeforeBakeBreadOptionalExchange {
                        give: pay_good,
                        give_amount: pay_amount,
                        receive: gain_good,
                        receive_amount: gain_amount,
                        ..
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    _ => false,
                })
            })
        })
    }

    /// Apply mandatory `before_bake_bread` effects (e.g. B067 手押し台車) for
    /// `player` immediately before a Bake Bread action executes.
    pub(super) fn apply_before_bake_gains_for(&mut self, player: usize) -> Result<()> {
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        let round = self.public.round;
        let accumulations = &mut self.public.card_accumulations;
        let uses = &mut self.public.card_uses_game;
        crate::card_events::apply_before_bake_gains(
            &self.card_set,
            &mut self.public.players[player],
            accum_workers,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            |recipient, good, amount| {
                if good == Good::Grain {
                    crate::card_events::settle_grain_receipt(
                        recipient,
                        accumulations,
                        uses,
                        round,
                        amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            },
        )
    }

    /// Commit the mid-action state of a paused card-effect decision and stamp
    /// the engine-level metadata (Issue #268): the decision id, the
    /// pre-decision `state_hash_before`, the typed post-work continuation, and
    /// the paused `work` event (whose `after` is the paused hash). Shared by
    /// the pause path (`apply_with_plans`, full interrupt contract) and the
    /// PR #392 headless path (one-shot `apply`, which then resolves a
    /// deterministic default) so the two cannot drift apart.
    #[allow(clippy::too_many_arguments)]
    fn commit_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        pause_step: Option<crate::pending::ChainStep>,
        before: String,
        record: bool,
        post_work_stamp: PostWorkStamp,
    ) -> Result<Transition> {
        if let Some(context) = pending.context.as_object_mut() {
            context.remove(crate::card_events::BYPASSED_TRIGGER_ORDER);
        }
        // P1-3 FIX (origin/main): capture the pre-action player BEFORE the
        // commit, so the ClayConstruction trigger on resume sees the player
        // without the improvement this action bought.
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        // P0-1: commit the mid-action state (worker action + partial card
        // effects applied) so resume does not lose mid-action modifications.
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        // Build continuation from the pause context (card index, effect index)
        // and the work completion data needed to finish the action.
        let after = pending
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .and_then(|ci| {
                pending
                    .context
                    .get("effect_index")
                    .and_then(|v| v.as_u64())
                    .map(|ei| crate::pending::ChainPosition {
                        card_index: ci as usize,
                        effect_index: ei as usize,
                    })
            })
            .unwrap_or(crate::pending::ChainPosition {
                card_index: 0,
                effect_index: 0,
            });
        // P1-3: pass the actual ChainStep from apply_post_work_card_effects
        // through the pause path.
        let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
        // The phase the pause occurred in: a #270 ChooseTriggerOrder pause
        // records the phase it collected the simultaneous triggers in ("After")
        // in its context; the classic #268 Interrupt pause has none, so it
        // defaults to Interrupt.
        let pause_phase = pending
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        let resume = crate::pending::PostWorkResume {
            step,
            phase: pause_phase,
            after,
            // First segment of the logical action: the space/worker
            // bookkeeping has NOT been applied yet (it happens at
            // completion in `resume_post_work`).
            space_applied: false,
        };
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::PostWork {
            player,
            resume,
            completion,
        };
        // Commit the stamped decision to self so it survives.
        self.pending = Some((*pending).clone());
        // Record the work event NOW, with `after` = the paused state.
        // The mid-action state is committed (P0-1), so the event log must
        // be able to reproduce it; the resolution event (logged by
        // `resolve_pending_and_resume`) then chains to the final state.
        if record {
            let mut payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            if let Some(marker) = post_work_stamp.marker() {
                payload["Work"][marker] = serde_json::Value::Bool(true);
            }
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_before_work_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        next_card_index: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        before: String,
        record: bool,
    ) -> Result<Transition> {
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::BeforeWork {
            player,
            stage,
            next_owner,
            next_card_index,
            completion,
        };
        self.pending = Some((*pending).clone());
        if record {
            let payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    /// Resume a work action paused in the before-work card phase, executing
    /// any remaining before-work triggers, then the core work action, post-work
    /// card effects, and worker/round completion.
    pub(crate) fn resume_before_work(
        &mut self,
        player: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        next_card_index: usize,
        completion: crate::pending::WorkCompletion,
    ) -> Result<Transition> {
        let mut next = self.clone();
        if next.card_set.enabled() {
            if let Some((mut decision, next_stage, next_idx, next_next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &completion.action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    stage,
                    next_card_index,
                    next_owner,
                )?
            {
                let decision_id = next.next_decision_id;
                next.next_decision_id += 1;
                decision.id = decision_id;
                decision.state_hash_before = next.state_hash();
                decision.continuation = crate::pending::Continuation::BeforeWork {
                    player,
                    stage: next_stage,
                    next_owner: next_next_owner,
                    next_card_index: next_idx,
                    completion: Box::new(completion),
                };
                next.pending = Some(decision.clone());
                *self = next;
                return Ok(Transition::Paused(Box::new(decision)));
            }
        }
        let pre_work_player = next.public.players[player].clone();
        let pre_work_accum = next.public.accumulations.clone();
        let pre_work_animal_accum = next.public.animal_accumulations.clone();
        next.execute_worker_with_field_gains(&pre_work_player, &completion.action)?;
        let (card_transition, pause_step) = next.apply_post_work_card_effects(
            player,
            &completion.action,
            &pre_work_player,
            PostWorkMode::Commit(true),
            &pre_work_accum,
            &pre_work_animal_accum,
        )?;
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        if let Transition::Paused(mut pending) = card_transition {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.id = decision_id;
            pending.state_hash_before = next.state_hash();
            let after = pending
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .and_then(|ci| {
                    pending
                        .context
                        .get("effect_index")
                        .and_then(|v| v.as_u64())
                        .map(|ei| crate::pending::ChainPosition {
                            card_index: ci as usize,
                            effect_index: ei as usize,
                        })
                })
                .unwrap_or(crate::pending::ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                });
            let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
            let pause_phase = pending
                .context
                .get("phase")
                .and_then(|v| v.as_str())
                .map(|s| match s {
                    "After" => crate::card_events::TriggerPhase::After,
                    _ => crate::card_events::TriggerPhase::Interrupt,
                })
                .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
            let mut updated_completion = completion;
            updated_completion.previous_player = pre_work_player;
            pending.continuation = crate::pending::Continuation::PostWork {
                player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase: pause_phase,
                    after,
                    space_applied: false,
                },
                completion: Box::new(updated_completion),
            };
            next.pending = Some((*pending).clone());
            *self = next;
            return Ok(Transition::Paused(pending));
        }
        // Commit the placement (board space or card action space).
        if let Detail::UseCardActionSpace { card_id } = &completion.action.detail {
            next.commit_card_action_space_placement(player, card_id);
        } else {
            next.consume_bassinet_share(player, completion.action.space);
            next.commit_work_action(player, &completion.action)?;
            next.record_work_phase_commit(player, completion.action.space, &pre_work_player);
        }
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_pre_harvest()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.prepare_pre_harvest()?;
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (p, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut p.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// An occupation may open B109 during the core action. At the last worker,
    /// the decision must finish before harvest or the next round, not afterwards.
    fn defer_last_work_occupation_offer(
        &mut self,
        player: usize,
        transition: Transition,
        step: Option<crate::pending::ChainStep>,
    ) -> (Transition, Option<crate::pending::ChainStep>) {
        if matches!(transition, Transition::Completed)
            && self.pending.as_ref().is_some_and(|pending| {
                pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
            })
            && self
                .public
                .workers_placed
                .iter()
                .zip(&self.public.work_quota)
                .enumerate()
                .all(|(seat, (&placed, &quota))| placed + u8::from(seat == player) == quota)
        {
            let pending = self.pending.take().expect("B109 offer just checked");
            return (
                Transition::Paused(Box::new(pending)),
                Some(crate::pending::ChainStep::FinishPlacement),
            );
        }
        (transition, step)
    }

    /// Does the current placement finish a round that includes a harvest?
    /// The UI uses this to pause before the harvest choices are committed.
    pub fn will_harvest_after_work(&self) -> bool {
        if self.public.finished {
            return false;
        }
        let mut placed = self.public.workers_placed.clone();
        placed[self.public.active_player] += 1;
        placed == self.public.work_quota && HARVEST_ROUNDS.contains(&self.public.round)
    }

    /// Read-only harvest preview for an explicitly chosen final placement.
    /// The result contains public information only; the internal preview
    /// retains hidden data but is never sent to the browser.
    pub fn preview_harvest(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_furrows(action, feeding, None)
    }

    /// Preview final-worker harvest with an explicit D003 planting already
    /// chosen by the player. None preserves the existing headless decline.
    pub(crate) fn preview_harvest_with_furrows(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, planting, None, None)
    }

    /// Preview a real, explicit optional construction decision on a discarded copy.
    /// No payment is guessed for a missing choice.
    pub fn preview_harvest_with_construction(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        choice: &crate::pending::PendingResolution,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, None, Some(choice), None)
    }

    /// A present owner-plow selection is explicit: zero positions decline,
    /// one position accepts. No selection retains the headless default.
    pub(crate) fn preview_harvest_with_card_details(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
        construction: Option<&crate::pending::PendingResolution>,
        plow: Option<(crate::pending::OwnerPlowSource, &[usize])>,
    ) -> Result<PublicState> {
        self.preview_final_work_for_harvest(action, planting, construction, plow)?
            .project_harvest_after_final_work(feeding)
    }

    pub(crate) fn preview_final_work_for_harvest(
        &self,
        action: &Action,
        planting: Option<&Plant>,
        mut construction: Option<&crate::pending::PendingResolution>,
        plow: Option<(crate::pending::OwnerPlowSource, &[usize])>,
    ) -> Result<Self> {
        use crate::pending::OwnerPlowSource;
        let paid_plow = plow
            .filter(|(source, _)| *source == OwnerPlowSource::SeedAlmanac)
            .map(|(_, sites)| sites);
        let mut worker_plow = plow.filter(|(source, _)| *source != OwnerPlowSource::SeedAlmanac);
        let id = self.public.active_player;
        if !self.will_harvest_after_work()
            || (!self.available_spaces().contains(&action.space)
                && !self.passive_shared_space_allowed(id, action.space))
        {
            return Err("not a legal last placement before harvest".into());
        }
        let mut next = self.clone();
        let id = next.public.active_player;
        let action = &action.clone().canonical_market_detail();
        next.execute_worker_with_field_gains(&self.public.players[id], action)?;
        // The D002 renovation or decline must precede harvest. Preserve the
        // old headless default only when no explicit Web choice was supplied.
        let has_dwelling_plan = |p: &Player| p.played_cards.iter().any(|id| id == "D002");
        let grants_dwelling_plan = !has_dwelling_plan(&self.public.players[id])
            && has_dwelling_plan(&next.public.players[id])
            && next.card_set.definition("D002").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_dwelling_plan(
                    card,
                    &next.public.players[id],
                    &next.card_set,
                )
            });
        if grants_dwelling_plan {
            let default = crate::pending::PendingResolution::Renovate {
                confirmed: can_renovate_with_cost(
                    &next.public.players[id],
                    crate::cards::RenovateCost::Normal,
                    None,
                ),
            };
            crate::on_play_real_actions::finish_dwelling_plan(
                &mut next,
                id,
                construction.take().unwrap_or(&default),
            )?;
        } else if matches!(
            construction,
            Some(
                crate::pending::PendingResolution::Renovate { .. }
                    | crate::pending::PendingResolution::RenovateWithWood
            )
        ) {
            return Err("this work action did not grant the Dwelling Plan renovation".into());
        }
        // A preview never chooses a field or seed. It can project a given
        // Furrows choice only when this action produced that exact grant.
        let has_furrows = |p: &Player| p.played_cards.iter().any(|card_id| card_id == "D003");
        let grants_furrows = !has_furrows(&self.public.players[id])
            && has_furrows(&next.public.players[id])
            && next.card_set.definition("D003").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_furrows(card, &next.public.players[id])
            });
        if let Some(planting) = planting {
            if !grants_furrows
                || !crate::on_play_real_actions::furrows_sow_options(&next.public.players[id])
                    .contains(planting)
            {
                return Err("planting is not a legal Furrows choice for this work action".into());
            }
        }
        if grants_furrows {
            crate::on_play_real_actions::finish_furrows(&mut next, id, planting)?;
        }
        let fireplace_choice = match construction {
            Some(crate::pending::PendingResolution::ImprovementAction { improvement_index }) => {
                construction = None;
                Some(*improvement_index)
            }
            _ => None,
        };
        let site_manager_choice = match construction {
            Some(crate::pending::PendingResolution::SiteManagerPurchase {
                option_index,
                baking,
            }) => {
                construction = None;
                Some((*option_index, baking.as_slice()))
            }
            _ => None,
        };
        let (transition, _) = next.apply_post_work_card_effects(
            id,
            action,
            &self.public.players[id],
            PostWorkMode::HarvestPreview {
                fireplace_choice,
                site_manager_choice,
                paid_plow,
            },
            &self.public.accumulations,
            &self.public.animal_accumulations,
        )?;
        // PR #392 headless contract inside the read-only preview: a decision
        // with a deterministic, legal default (the A-deck after_worker_space
        // cards) is resolved with that default on the discarded clone, so the
        // UI preview stays usable for games that play those cards. A decision
        // that genuinely needs a player choice keeps the precise error: the
        // preview never guesses a player's choice. The pending hash is stamped
        // here because the preview commits nothing — the same stamp
        // `commit_pause_decision` writes on the committed path.
        let mut transition = transition;
        while let Transition::Paused(ref pending) = transition {
            let choice = if pending.player == id
                && worker_plow.is_some_and(|(requested, _)| {
                    OwnerPlowSource::offer(pending).is_some_and(|(source, _)| source == requested)
                }) {
                worker_plow
                    .take()
                    .map(|(_, sites)| crate::pending::PendingResolution::PlowFields {
                        site_indices: sites.to_vec(),
                    })
            } else if matches!(pending.kind, crate::pending::PendingKind::BuildRooms { .. })
                || (pending.player == id
                    && pending.b166_purchase().is_some()
                    && matches!(
                        construction,
                        Some(crate::pending::PendingResolution::Custom { .. })
                    ))
            {
                construction.take().cloned()
            } else {
                None
            };
            let Some(resolution) = choice.or_else(|| {
                crate::paper_knife::cpu_child_default(pending)
                    .or_else(|| pending.kind.default_resolution())
            }) else {
                return Err("preview cannot handle paused decision".into());
            };
            let hash = next.state_hash();
            if let Some(pending) = next.pending.as_mut() {
                pending.state_hash_before = hash;
            }
            transition = if pending.is_a149_room_offer() {
                next.preview_pending_room_event(resolution)?
            } else {
                next.resolve_pending_and_resume(resolution)?
            };
        }
        if construction.is_some() {
            return Err("this work action did not offer the requested construction".into());
        }
        if worker_plow.is_some() {
            return Err("this work action did not offer the requested plow choice".into());
        }
        // Commit the placement (board space or card action space).
        if let Detail::UseCardActionSpace { card_id } = &action.detail {
            next.commit_card_action_space_placement(id, card_id);
        } else {
            // A025 Bassinet: same shared logic as in apply_with_plans_impl.
            next.consume_bassinet_share(id, action.space);
            next.commit_work_action(id, action)?;
            next.record_work_phase_commit(id, action.space, &self.public.players[id]);
        }
        Ok(next)
    }

    /// Project fields and optional feeding after the final work action on a
    /// disposable game. Staged final-worker decisions use the same boundary.
    pub(crate) fn project_harvest_after_final_work(
        mut self,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        self.prepare_pre_harvest()?;
        self.project_harvest_after_preparation(feeding)
    }

    pub(crate) fn project_harvest_after_preparation(
        mut self,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        if let Some(plans) = feeding {
            self.apply_before_harvest_plans(plans)?;
            self.harvest_fields_with_plan(plans)?;
            self.feed_after_fields(plans)?;
        } else {
            self.harvest_fields()?;
        }
        Ok(self.public)
    }
}

pub(super) fn selected_round_space_card_set(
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

pub(super) fn selected_round_space_order_card_set(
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

pub(super) fn require_none(d: &Detail) -> Result<()> {
    if !matches!(d, Detail::None) {
        Err("unexpected detail".into())
    } else {
        Ok(())
    }
}
pub(crate) fn may_plow_two(p: &Player, defs: &[crate::cards::CardDefinition]) -> bool {
    use crate::cards::{CardEffect, PassiveRule};
    p.played_cards.iter().any(|id| {
        defs.iter().find(|def| &def.id == id).is_some_and(|def| {
            def.effects.contains(&CardEffect::Passive {
                rule: PassiveRule::OrderedPlowPair,
            })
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

pub(super) fn plow(p: &mut Player, i: usize) -> Result<()> {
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
/// (B018, `RoundSpacePayload::FieldTile`): places fields in farm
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

pub(super) fn grow(p: &mut Player, room_only: bool, round: u8) -> Result<()> {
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
    let mut card_field_visited = BTreeSet::new();
    for a in assignments {
        if a.cell < FARM_CELLS && matches!(p.farm[a.cell].tile, Tile::Pasture { .. }) {
            use crate::card_field::{
                register_card_field, sow_card_field, CardFieldCrop, CardFieldSpec,
            };

            let pasture = p
                .pastures
                .iter()
                .find(|pasture| pasture.cells.contains(&a.cell))
                .filter(|pasture| p.can_sow_b072(pasture))
                .ok_or("invalid B072 pasture")?;
            let key = format!("B072-pasture-{}", pasture.id);
            let first = p.b072_field(pasture).is_none();
            if first {
                register_card_field(p, CardFieldSpec::standard(&key))?;
            }
            let crop = match a.crop {
                Crop::Grain => CardFieldCrop::Grain,
                Crop::Vegetable => CardFieldCrop::Vegetable,
            };
            if let Err(err) = sow_card_field(p, &key, 0, crop, a.extra) {
                if first {
                    p.card_fields.pop();
                }
                return Err(err);
            }
            continue;
        }
        // E072 アーティチョーク畑: cells at or above `CARD_FIELD_CELL_BASE`
        // address a slot of a played card's virtual field (`card_as_field`,
        // `data/bga-card-specs/E072.json`). The card field sows exactly like a
        // normal field — pay 1 seed from the supply, place the standard stack
        // (3 grain / 2 vegetables) — through the shared `card_field` stack
        // rules, including the B115 extra crop.
        if let Some((field_index, slot)) = parse_card_field_sow_cell(a.cell) {
            let slot = if a.is_wood() { slot - WOOD_SLOT } else { slot };
            if !card_field_visited.insert((field_index, slot)) {
                return Err("invalid empty field".into());
            }
            let good = match a.crop {
                Crop::Grain if a.is_wood() => Good::Wood,
                Crop::Vegetable if a.is_wood() => return Err("invalid wood planting".into()),
                Crop::Grain => Good::Grain,
                Crop::Vegetable => Good::Vegetable,
            };
            let crop = crate::card_field::CardFieldCrop::from_good(good)
                .ok_or("crop is not plantable on a card field")?;
            let card_id = p
                .card_fields
                .get(field_index)
                .ok_or("card field index out of range")?
                .spec
                .card_id
                .clone();
            crate::card_field::sow_card_field(p, &card_id, slot, crop, a.extra)?;
            continue;
        }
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

    /// A165 猪飼い (Pig Breeder): resolve the species-specific round-end extra
    /// breeding foundation (`crate::card_special_ops`) for every owner whose
    /// played cards include A165. The rule registers idempotently, so the
    /// once-per-game breed fires exactly once at the end of round 12 even when
    /// this boundary reruns after a pending decision resumes. The foundation's
    /// housing order is deterministic (same-species pasture -> empty pasture ->
    /// unfenced stable -> pet), so no player decision is involved.
    pub(crate) fn resolve_round_end_extra_breeds_for_owners(&mut self) -> Result<()> {
        if self.card_set.definition("A165").is_none() {
            return Ok(());
        }
        let is_harvest_round = HARVEST_ROUNDS.contains(&self.public.round);
        let owners: Vec<usize> = self
            .public
            .players
            .iter()
            .enumerate()
            .filter(|(_, player)| player.played_cards.iter().any(|id| id == "A165"))
            .map(|(id, _)| id)
            .collect();
        for player_id in owners {
            crate::card_special_ops::register_round_end_extra_breed_rule(
                &mut self.public.players[player_id],
                crate::card_special_ops::RoundEndExtraBreedRule::pig_breeder_a165(),
            );
            self.resolve_round_end_extra_breeds(player_id, is_harvest_round)?;
        }
        Ok(())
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
// B010 移動住宅 (Caravan) scenario tests through real two-player games: the
// printed 3 wood + 3 food cost (exact payment or atomic rejection), the
// owner-only housing scope and its one-person capacity boundary, and the
// growth check that runs before the card play so only an already-played
// B010 supplies the extra housing.
#[cfg(test)]
mod b010_caravan_scenario_tests;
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

// Construction-discount (discount_cost) can/cannot-discount boundary tests
// across room/stable/improvement/renovation costs (issue #2650).
#[cfg(test)]
mod discount_cost_boundary_tests;

#[cfg(test)]
mod a017_market_detail_tests;
#[cfg(test)]
mod explicit_cost_substitution_tests;
// D126 畑の耕作者 card-stack tests through the real engine paths. Lives as an
// in-src test module (the `tests/` integration tree is a protected path this
// change may not touch); `cargo nextest` runs it with the rest of the lib
// tests. Port of PR #825's `tests/d126_field_cultivator.rs`.
#[cfg(test)]
mod d126_field_cultivator_tests;

// D127 稼ぎ頭 (Hardworking Man) regression tests through the real engine
// paths: the C128 round-based room cost, the B067 before-bake gain ordering
// and the E144 wares-salesman trigger. In-src module (the `tests/` tree is a
// protected path for this change).
#[cfg(test)]
mod d127_hardworking_man_tests;

// A065 Seed Pellets scenario coverage must stay in src/ because the external
// tests/ tree is protected for this task.
#[cfg(test)]
mod a065_scenario_tests;

// A088 生け垣管理人 (Hedge Keeper) scenario coverage through real two-player
// games: play through the occupation action, then fence. Also lives in src/
// because the external tests/ tree is protected for this task.
#[cfg(test)]
mod a088_hedge_keeper_scenario_tests;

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

#[test]
fn b072_pasture_sowing_capacity_and_harvest() {
    let mut p = Player::new(0, 0);
    for (id, cells) in [(0, vec![1usize]), (1, vec![2, 3]), (2, vec![6, 7, 8])] {
        for &cell in &cells {
            p.farm[cell].tile = Tile::Pasture { id };
        }
        p.pastures.push(Pasture {
            id,
            cells,
            animal: None,
            quantity: 0,
        });
    }
    let grain = |cell| Plant {
        cell,
        crop: Crop::Grain,
        extra: false,
    };
    p.supply.grain = 2;
    assert!(!can_sow(&p));
    assert!(sow(&mut p, &[grain(1)]).is_err());
    p.played_cards.push("B072".into());
    assert!(can_sow(&p));
    assert_eq!(p.fields(), 0);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 4);
    assert!(sow(&mut p, &[grain(6)]).is_err());
    sow(&mut p, &[grain(3)]).unwrap();
    assert!(sow(&mut p, &[grain(2)]).is_err());
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 2);
    p.supply.grain = 0;
    assert!(sow(&mut p, &[grain(1)]).is_err());
    assert_eq!(p.fields(), 1);
    p.supply.grain = 1;
    sow(&mut p, &[grain(1)]).unwrap();
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.fields(), 2);
    assert_eq!(p.pastures.len(), 3);
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 1);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 2);
    assert_eq!(p.pasture_capacity(&p.pastures[2]), 6);
    for _ in 0..3 {
        crate::card_field::harvest_card_fields(&mut p);
    }
    assert_eq!(p.supply.grain, 6);
    sow(&mut p, &[grain(2)]).unwrap();
    assert_eq!(p.fields(), 2);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 2);
}
>>>>>>> origin/main
