//! Shared action-timing primitives and scenario test harness for Issue #833.
//!
//! Covers the shared mechanisms required by the 12 action-timing cards:
//! - **On-action-space-use & cumulative/positional predicates**:
//!   - B092 (Little Stick Knitter): Sheep Market from round 5+ -> Family Growth if room
//!   - B094 (Stock Protector): Fencing -> gain 2 wood before, additional worker placement after
//!   - B108 (Oven Firing Boy): wood cumulative space -> extra Bake Bread action
//!   - B112 (Silokeeper): most recently revealed round action space -> gain 1 grain
//!   - B120 (Sweep): action space adjacent to most recently placed round space card -> gain 2 clay
//! - **Before-worker-space triggers**:
//!   - A124 (Knapper): round spaces 5-7 -> gain 1 stone
//!   - A126 (Master Workman): round spaces 1-4 -> gain 1 wood/clay/reed/stone by slot
//!   - C112 (Thresher): Grain Utilization / Farmland / Cultivation -> optional 1 food -> 1 grain
//!   - D016 (Wooden Whey Bucket): Sheep Market -> optional 1-wood stable; Cattle Market -> optional free stable
//! - **Anytime exchanges & actions**:
//!   - B080 (Hard Porcelain): anytime tiered clay -> stone (2->1, 3->2, 4->3)
//!   - B104 (Sheep Exchange): anytime 1 farm sheep -> 1 boar, 1 vegetable, or 1 stone
//!   - E014 (Anytime Room Build): while all other players have more family members, Build Room without a person
//!
//! All state added to [`Player`] uses `#[serde(default, skip_serializing_if = "Vec::is_empty")]`
//! and is excluded from `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`,
//! legacy save compatibility, and MCTS digest stability when no rule is active.

use crate::engine::{
    bake_bread_max, build_free_stable, build_room_with_reed_discount, can_bake_bread,
    can_build_room_with_reed_discount, default_room_build_sites, place_animals,
    stable_site_available, AnimalLocation, AnimalPlan, CardAnimalMove,
};
use crate::model::{
    Animal, Config, Game, Good, Improvement, Pasture, Player, RoundCard, Space, Tile, FARM_CELLS,
};
use serde::{Deserialize, Serialize};

/// Timing phase at which an action-timing rule triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionTimingPhase {
    /// Immediately before resolving the chosen worker action space (A124, A126, C112, D016, B094 wood, B120).
    BeforeWorkerSpace,
    /// When an action space is used / resolved (B092, B094 extra worker, B108, B112).
    OnActionSpaceUse,
    /// Immediately after resolving the core action space.
    AfterActionSpaceUse,
    /// Anytime during the player's turn without placing a person (B080, B104, E014).
    Anytime,
}

/// Board-layout convention for B120 (Sweep / 掃除屋) adjacency relative to the
/// most recently placed round space card.
///
/// Per `docs/rule-decisions.md` (2026-12-04):
/// - `PhysicalLeft` follows the 2016 Lookout printed card text ("left of the card
///   that has been most recently placed on a round space": slots 2..=7 -> slot - 1,
///   slots 9..=13 -> slot - 1; slots 1, 8, and 14 have no adjacent card to their left).
/// - `BgaAbove` follows the BGA vertical board adaptation ("above the most recently
///   placed round space card": slots 2..=13 -> slot - 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjacentRoundSpaceLayout {
    PhysicalLeft,
    BgaAbove,
}

/// Condition evaluated against the used action space, current round, and revealed round deck.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionSpaceCondition {
    /// Matches a single exact action space (e.g. B094 `Fencing`, D016 `SheepMarket` / `CattleMarket`).
    SpaceIs(Space),
    /// Matches any space in the given list (e.g. C112 `GrainUtilization`, `Farmland`, `Cultivation`).
    SpaceIn(Vec<Space>),
    /// Matches any wood-accumulating space (`Forest`, `Copse`, `Grove`; e.g. B108).
    WoodCumulativeSpace,
    /// Matches `SheepMarket` when `round >= min_round` (e.g. B092 with `min_round = 5`).
    SheepMarketFromRound(u8),
    /// Matches when the used space is a revealed round card in one of the 1-based slots (e.g. A124 `[5, 6, 7]`, A126 `[1, 2, 3, 4]`).
    RoundSpaceIn(Vec<u8>),
    /// Matches the most recently revealed round space card (e.g. B112).
    MostRecentlyRevealed,
    /// Matches the round space adjacent to the most recently revealed round space card (e.g. B120).
    AdjacentToMostRecentRoundSpace(AdjacentRoundSpaceLayout),
}

/// Action granted by an action-timing or anytime card effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantedTimingAction {
    /// Family Growth if room is available (B092).
    FamilyGrowthIfRoom,
    /// Place 1 additional remaining worker immediately (B094).
    AdditionalWorkerPlacement,
    /// Take an additional Bake Bread action (B108).
    BakeBread,
    /// Take a Build Room action without placing a person, paying normal cost (E014).
    BuildRoomWithoutPerson,
}

/// Effect performed when an [`ActionTimingRule`] fires.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionTimingEffect {
    /// Gain a fixed resource into `player.supply` (B094 pre-wood, B112 grain, B120 clay, A124 stone).
    GainGood { good: Good, amount: u32 },
    /// Gain a resource determined by the 1-based revealed round-space slot (A126: 1->wood, 2->clay, 3->reed, 4->stone).
    GainGoodByRoundSpaceTable { table: Vec<(u8, Good)>, amount: u32 },
    /// Optionally exchange one resource for another (C112: 1 food -> 1 grain).
    OptionalExchangeGood {
        give_good: Good,
        give_amount: u32,
        receive_good: Good,
        receive_amount: u32,
    },
    /// Optionally build 1 stable at the given wood cost (D016: 1 wood on Sheep Market, 0 on Cattle Market).
    OptionalBuildStable { wood_cost: u32 },
    /// Grant an extra action (B092, B094, B108, E014).
    GrantAction(GrantedTimingAction),
    /// D119 (Wood Barterer / 森の労役者): the owner picks EITHER a flat gain
    /// or a one-for-one exchange repeated up to `max_exchanges` times. The two
    /// branches are exclusive on the printed card, so one effect carries both
    /// and the answer travels as a [`GainOrExchangeChoice`] through
    /// [`apply_gain_or_exchange_choice`]; [`apply_timing_rule_effect`] refuses
    /// to pick a branch on the owner's behalf.
    ///
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    OptionalGainOrOneForOneExchange {
        gain_good: Good,
        gain_amount: u32,
        give_good: Good,
        receive_good: Good,
        max_exchanges: u32,
    },
}

/// Persistent action-timing rule stored on a [`Player`] when a timing card is played.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ActionTimingRule {
    pub card_id: String,
    pub phase: ActionTimingPhase,
    pub condition: ActionSpaceCondition,
    pub effect: ActionTimingEffect,
    #[serde(default)]
    pub optional: bool,
}

/// The implemented C112 offer in the real work phase. The preexisting rule
/// declaration remains the single source for its three spaces and price.
pub(crate) fn c112_exchange(
    player: &crate::model::Player,
    card: &crate::cards::CardDefinition,
    space: Space,
) -> Option<(Good, u32, Good, u32)> {
    if card.id != "C112" {
        return None;
    }
    card.effects.iter().find_map(|effect| {
        let crate::cards::CardEffect::Passive {
            rule: crate::cards::PassiveRule::ActionTiming(rule),
        } = effect
        else {
            return None;
        };
        match (&rule.phase, &rule.condition, &rule.effect) {
            (
                ActionTimingPhase::BeforeWorkerSpace,
                ActionSpaceCondition::SpaceIn(spaces),
                ActionTimingEffect::OptionalExchangeGood {
                    give_good,
                    give_amount,
                    receive_good,
                    receive_amount,
                },
            ) if rule.optional
                && spaces.contains(&space)
                && player.supply.get(*give_good) >= *give_amount =>
            {
                Some((*give_good, *give_amount, *receive_good, *receive_amount))
            }
            _ => None,
        }
    })
}

/// Preview the same optional seed payment used by the work-phase decision.
pub(crate) fn c112_grain_payer(
    player: &crate::model::Player,
    card: &crate::cards::CardDefinition,
    space: Space,
) -> Option<crate::model::Player> {
    if !player.played_cards.iter().any(|id| id == &card.id) {
        return None;
    }
    let (pay, cost, gain, amount) = c112_exchange(player, card, space)?;
    let mut projected = player.clone();
    projected.supply.pay(pay, cost).ok()?;
    let total = projected.supply.get(gain).checked_add(amount)?;
    projected.supply.set(gain, total);
    Some(projected)
}

/// Grain charged by the submitted work before any optional acquisition.
pub(crate) fn c112_requested_grain(
    detail: &crate::engine::Detail,
    player: &crate::model::Player,
) -> u32 {
    use crate::engine::Detail;
    let seed_cost = |plantings: &[crate::engine::Plant]| {
        plantings
            .iter()
            // D075 encodes wood in a tagged slot, not as an actual grain seed.
            .filter(|p| !p.is_wood() && p.crop == crate::model::Crop::Grain)
            .map(|p| 1 + u32::from(p.extra && player.extra_sow_crop_per_field > 0))
            .fold(0u32, u32::saturating_add)
    };
    match detail {
        Detail::Sow { plantings, bake } => seed_cost(plantings).saturating_add(*bake),
        Detail::SowDetailed { plantings, baking }
        | Detail::AgrarianFences {
            plantings, baking, ..
        } => baking
            .iter()
            .map(|entry| entry.grain)
            .fold(seed_cost(plantings), u32::saturating_add),
        Detail::WithCostSubstitution { detail, plan } => {
            let requested = c112_requested_grain(detail, player);
            if matches!(detail.as_ref(), Detail::AgrarianFences { .. }) {
                plan.substitutions
                    .iter()
                    .filter(|payment| payment.material_to == crate::model::Good::Grain)
                    .map(|payment| payment.amount)
                    .fold(requested, u32::saturating_add)
            } else {
                requested
            }
        }
        Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. } => {
            seed_cost(plantings)
        }
        _ => 0,
    }
}

impl ActionTimingRule {
    pub fn new(
        card_id: impl Into<String>,
        phase: ActionTimingPhase,
        condition: ActionSpaceCondition,
        effect: ActionTimingEffect,
        optional: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            phase,
            condition,
            effect,
            optional,
        }
    }

    /// B092 (Little Stick Knitter / 靴下編み): from round 5+, Sheep Market grants Family Growth if room.
    pub fn b092_little_stick_knitter() -> Self {
        Self::new(
            "B092",
            ActionTimingPhase::OnActionSpaceUse,
            ActionSpaceCondition::SheepMarketFromRound(5),
            ActionTimingEffect::GrantAction(GrantedTimingAction::FamilyGrowthIfRoom),
            false,
        )
    }

    /// B094 (Stock Protector / 家畜警護) before-step: gain 2 wood before Fencing.
    pub fn b094_stock_protector_wood() -> Self {
        Self::new(
            "B094",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::SpaceIs(Space::Fencing),
            ActionTimingEffect::GainGood {
                good: Good::Wood,
                amount: 2,
            },
            false,
        )
    }

    /// B094 (Stock Protector / 家畜警護) after-step: place 1 additional worker after Fencing.
    pub fn b094_stock_protector_extra_worker() -> Self {
        Self::new(
            "B094",
            ActionTimingPhase::OnActionSpaceUse,
            ActionSpaceCondition::SpaceIs(Space::Fencing),
            ActionTimingEffect::GrantAction(GrantedTimingAction::AdditionalWorkerPlacement),
            false,
        )
    }

    /// B108 (Oven Firing Boy / かまど焚き): wood cumulative space grants an extra Bake Bread action.
    pub fn b108_oven_firing_boy() -> Self {
        Self::new(
            "B108",
            ActionTimingPhase::OnActionSpaceUse,
            ActionSpaceCondition::WoodCumulativeSpace,
            ActionTimingEffect::GrantAction(GrantedTimingAction::BakeBread),
            false,
        )
    }

    /// B112 (Silokeeper / サイロ番): most recently revealed round space grants 1 grain.
    pub fn b112_silokeeper() -> Self {
        Self::new(
            "B112",
            ActionTimingPhase::OnActionSpaceUse,
            ActionSpaceCondition::MostRecentlyRevealed,
            ActionTimingEffect::GainGood {
                good: Good::Grain,
                amount: 1,
            },
            false,
        )
    }

    /// B120 (Sweep / 掃除屋): action space adjacent to the most recently placed round space card grants 2 clay.
    pub fn b120_sweep(layout: AdjacentRoundSpaceLayout) -> Self {
        Self::new(
            "B120",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::AdjacentToMostRecentRoundSpace(layout),
            ActionTimingEffect::GainGood {
                good: Good::Clay,
                amount: 2,
            },
            false,
        )
    }

    /// A124 (Knapper / 石材研磨師): before using an action space card on round spaces 5-7, gain 1 stone.
    pub fn a124_knapper() -> Self {
        Self::new(
            "A124",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::RoundSpaceIn(vec![5, 6, 7]),
            ActionTimingEffect::GainGood {
                good: Good::Stone,
                amount: 1,
            },
            false,
        )
    }

    /// A126 (Master Workman / 熟練職人): before using an action space card on round spaces 1/2/3/4,
    /// gain 1 wood/clay/reed/stone respectively.
    pub fn a126_master_workman() -> Self {
        Self::new(
            "A126",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::RoundSpaceIn(vec![1, 2, 3, 4]),
            ActionTimingEffect::GainGoodByRoundSpaceTable {
                table: vec![
                    (1, Good::Wood),
                    (2, Good::Clay),
                    (3, Good::Reed),
                    (4, Good::Stone),
                ],
                amount: 1,
            },
            false,
        )
    }

    /// C112 (Thresher / 脱穀者): immediately before Grain Utilization, Farmland, or Cultivation,
    /// optionally buy 1 grain for 1 food.
    pub fn c112_thresher() -> Self {
        Self::new(
            "C112",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::SpaceIn(vec![
                Space::GrainUtilization,
                Space::Farmland,
                Space::Cultivation,
            ]),
            ActionTimingEffect::OptionalExchangeGood {
                give_good: Good::Food,
                give_amount: 1,
                receive_good: Good::Grain,
                receive_amount: 1,
            },
            true,
        )
    }

    /// D016 (Wooden Whey Bucket / 木製ホエイ桶) Sheep Market branch: optionally build 1 stable for 1 wood.
    pub fn d016_wooden_whey_bucket_sheep() -> Self {
        Self::new(
            "D016",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::SpaceIs(Space::SheepMarket),
            ActionTimingEffect::OptionalBuildStable { wood_cost: 1 },
            true,
        )
    }

    /// D016 (Wooden Whey Bucket / 木製ホエイ桶) Cattle Market branch: optionally build 1 stable for free.
    pub fn d016_wooden_whey_bucket_cattle() -> Self {
        Self::new(
            "D016",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::SpaceIs(Space::CattleMarket),
            ActionTimingEffect::OptionalBuildStable { wood_cost: 0 },
            true,
        )
    }

    /// D119 (Wood Barterer / 森の労役者): immediately before the owner uses an
    /// action space that carries the Build Fences (柵の建設) or Build Rooms
    /// (部屋の建設) action, they may either gain 2 wood or exchange up to 2 wood
    /// into 1 reed each (1:1, so 0/1/2 units). The matching revised-board
    /// spaces are Fencing, Farm Expansion and Farm Redevelopment
    /// (data/bga-card-specs/D119.json `conditions[0].params.spaces`).
    ///
    /// The rule is keyed on the action space itself, so a card-granted
    /// fencing / room-building action that never occupies a board space
    /// (B093 親友 and friends) cannot reach it — the ruling recorded in the
    /// spec's `review.notes` and contract case
    /// `D119-not-triggered-by-card-granted-action`.
    pub fn d119_wood_barter() -> Self {
        Self::new(
            "D119",
            ActionTimingPhase::BeforeWorkerSpace,
            ActionSpaceCondition::SpaceIn(vec![
                Space::Fencing,
                Space::FarmExpansion,
                Space::FarmRedevelopment,
            ]),
            ActionTimingEffect::OptionalGainOrOneForOneExchange {
                gain_good: Good::Wood,
                gain_amount: 2,
                give_good: Good::Wood,
                receive_good: Good::Reed,
                max_exchanges: 2,
            },
            true,
        )
    }
}

/// The owner's answer to an [`ActionTimingEffect::OptionalGainOrOneForOneExchange`]
/// offer (D119 森の労役者: gain 2 wood, or exchange 0/1/2 wood for 1 reed each).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GainOrExchangeChoice {
    /// Decline the printed 「どちらかを選んで行える」.
    Decline,
    /// Take the flat gain branch.
    Gain,
    /// Take the exchange branch `count` times (each exchange turns one
    /// `give_good` into one `receive_good`).
    Exchange { count: u32 },
}

/// Outcome of resolving a single [`ActionTimingRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionTimingOutcome {
    Declined,
    NoOp,
    GainedGood {
        good: Good,
        amount: u32,
    },
    ExchangedGood {
        gave_good: Good,
        gave_amount: u32,
        received_good: Good,
        received_amount: u32,
    },
    BuiltStable {
        cell: usize,
        wood_cost: u32,
    },
    PendingGrantedAction(GrantedTimingAction),
}

/// Outcome of executing a [`GrantedTimingAction`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantedActionOutcome {
    FamilyGrown { new_family: u8 },
    AdditionalWorkerPlacementReady { remaining_workers: u8 },
    BakedBread { grain_baked: u32, food_gained: u32 },
    BuiltRoom { cell: usize },
}

// ---------------------------------------------------------------------------
// 1. Action-space classification & positional predicates
// ---------------------------------------------------------------------------

/// Returns `true` if `space` is an accumulation space (either goods or animals).
pub fn is_cumulative_space(space: Space) -> bool {
    space.accumulation().is_some()
        || matches!(
            space,
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket
        )
}

/// Returns `true` if `space` is a wood-accumulating space (`Forest`, `Copse`, `Grove`).
pub fn is_wood_cumulative_space(space: Space) -> bool {
    matches!(space.accumulation(), Some((Good::Wood, _)))
}

/// Converts a round-card [`Space`] back to its [`RoundCard`] variant, if applicable.
pub fn round_card_for_space(space: Space) -> Option<RoundCard> {
    match space {
        Space::MajorImprovement => Some(RoundCard::MajorImprovement),
        Space::Fencing => Some(RoundCard::Fencing),
        Space::GrainUtilization => Some(RoundCard::GrainUtilization),
        Space::SheepMarket => Some(RoundCard::SheepMarket),
        Space::FamilyGrowthWithRoom => Some(RoundCard::FamilyGrowthWithRoom),
        Space::HouseRedevelopment => Some(RoundCard::HouseRedevelopment),
        Space::WesternQuarry => Some(RoundCard::WesternQuarry),
        Space::VegetableSeeds => Some(RoundCard::VegetableSeeds),
        Space::PigMarket => Some(RoundCard::PigMarket),
        Space::CattleMarket => Some(RoundCard::CattleMarket),
        Space::EasternQuarry => Some(RoundCard::EasternQuarry),
        Space::FamilyGrowthNoRoom => Some(RoundCard::FamilyGrowthNoRoom),
        Space::Cultivation => Some(RoundCard::Cultivation),
        Space::FarmRedevelopment => Some(RoundCard::FarmRedevelopment),
        _ => None,
    }
}

/// Returns the 1-based round-space slot (`1..=14`) where `space` was revealed, or `None`
/// if `space` is not a revealed round card.
pub fn revealed_round_space_index(revealed: &[RoundCard], space: Space) -> Option<u8> {
    let card = round_card_for_space(space)?;
    revealed
        .iter()
        .position(|&c| c == card)
        .map(|idx| (idx + 1) as u8)
}

/// Returns `true` if `space` is a revealed round card in one of the 1-based `slots`.
pub fn is_round_space_in(revealed: &[RoundCard], space: Space, slots: &[u8]) -> bool {
    match revealed_round_space_index(revealed, space) {
        Some(slot) => slots.contains(&slot),
        None => false,
    }
}

/// Looks up a [`Good`] in `table` keyed by the 1-based revealed round-space slot of `space`.
pub fn round_space_table_good(
    revealed: &[RoundCard],
    space: Space,
    table: &[(u8, Good)],
) -> Option<Good> {
    let slot = revealed_round_space_index(revealed, space)?;
    table.iter().find(|&&(s, _)| s == slot).map(|&(_, g)| g)
}

/// Returns the most recently revealed round space card, if any round has been revealed.
pub fn most_recently_revealed_space(revealed: &[RoundCard]) -> Option<Space> {
    revealed.last().copied().map(Space::from)
}

/// Returns `true` if `space` is the most recently revealed round action space (B112).
pub fn is_most_recently_revealed_action_space(revealed: &[RoundCard], space: Space) -> bool {
    most_recently_revealed_space(revealed) == Some(space)
}

/// Returns the round space adjacent to the most recently placed round space card (B120).
pub fn adjacent_round_space(
    revealed: &[RoundCard],
    layout: AdjacentRoundSpaceLayout,
) -> Option<Space> {
    let current_slot = revealed.len();
    match (layout, current_slot) {
        (AdjacentRoundSpaceLayout::PhysicalLeft, 2..=7 | 9..=13)
        | (AdjacentRoundSpaceLayout::BgaAbove, 2..=13) => {
            revealed.get(current_slot - 2).copied().map(Space::from)
        }
        _ => None,
    }
}

/// Returns `true` if `space` is adjacent to the most recently placed round space card under `layout`.
pub fn is_adjacent_to_most_recent_round_space(
    revealed: &[RoundCard],
    space: Space,
    layout: AdjacentRoundSpaceLayout,
) -> bool {
    adjacent_round_space(revealed, layout) == Some(space)
}

/// Evaluates whether `condition` holds for `space`, `round`, and `revealed`.
pub fn evaluate_condition(
    condition: &ActionSpaceCondition,
    space: Space,
    round: u8,
    revealed: &[RoundCard],
) -> bool {
    match condition {
        ActionSpaceCondition::SpaceIs(target) => space == *target,
        ActionSpaceCondition::SpaceIn(targets) => targets.contains(&space),
        ActionSpaceCondition::WoodCumulativeSpace => is_wood_cumulative_space(space),
        ActionSpaceCondition::SheepMarketFromRound(min_round) => {
            space == Space::SheepMarket && round >= *min_round
        }
        ActionSpaceCondition::RoundSpaceIn(slots) => is_round_space_in(revealed, space, slots),
        ActionSpaceCondition::MostRecentlyRevealed => {
            is_most_recently_revealed_action_space(revealed, space)
        }
        ActionSpaceCondition::AdjacentToMostRecentRoundSpace(layout) => {
            is_adjacent_to_most_recent_round_space(revealed, space, *layout)
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Rule registration, matching, and execution
// ---------------------------------------------------------------------------

/// Registers an [`ActionTimingRule`] on `player` (deduplicated).
pub fn register_action_timing_rule(player: &mut Player, rule: ActionTimingRule) {
    if !player.action_timing_rules.contains(&rule) {
        player.action_timing_rules.push(rule);
    }
}

/// Returns all rules on `rules` matching `phase`, `space`, `round`, and `revealed`.
pub fn matching_rules<'a>(
    rules: &'a [ActionTimingRule],
    phase: ActionTimingPhase,
    space: Space,
    round: u8,
    revealed: &[RoundCard],
) -> Vec<&'a ActionTimingRule> {
    rules
        .iter()
        .filter(|rule| {
            rule.phase == phase && evaluate_condition(&rule.condition, space, round, revealed)
        })
        .collect()
}

/// Applies a single matched [`ActionTimingRule`] to `player`.
///
/// For `ActionTimingEffect::GrantAction`, this returns
/// [`ActionTimingOutcome::PendingGrantedAction`] so the caller can resolve it
/// through [`apply_granted_action`] with full [`Game`] context.
pub fn apply_timing_rule_effect(
    player: &mut Player,
    rule: &ActionTimingRule,
    space: Space,
    revealed: &[RoundCard],
    accept_optional: bool,
    stable_cell: Option<usize>,
) -> Result<ActionTimingOutcome, String> {
    if rule.optional && !accept_optional {
        return Ok(ActionTimingOutcome::Declined);
    }
    match &rule.effect {
        ActionTimingEffect::GainGood { good, amount } => {
            player.supply.gain(*good, *amount);
            Ok(ActionTimingOutcome::GainedGood {
                good: *good,
                amount: *amount,
            })
        }
        ActionTimingEffect::GainGoodByRoundSpaceTable { table, amount } => {
            match round_space_table_good(revealed, space, table) {
                Some(good) => {
                    player.supply.gain(good, *amount);
                    Ok(ActionTimingOutcome::GainedGood {
                        good,
                        amount: *amount,
                    })
                }
                None => Ok(ActionTimingOutcome::NoOp),
            }
        }
        ActionTimingEffect::OptionalExchangeGood {
            give_good,
            give_amount,
            receive_good,
            receive_amount,
        } => {
            if player.supply.get(*give_good) < *give_amount {
                return Err(format!("insufficient {:?} for exchange", give_good));
            }
            player.supply.pay(*give_good, *give_amount)?;
            player.supply.gain(*receive_good, *receive_amount);
            Ok(ActionTimingOutcome::ExchangedGood {
                gave_good: *give_good,
                gave_amount: *give_amount,
                received_good: *receive_good,
                received_amount: *receive_amount,
            })
        }
        ActionTimingEffect::OptionalBuildStable { wood_cost } => {
            let cell = match stable_cell {
                Some(c) => c,
                None => (0..FARM_CELLS)
                    .find(|&i| stable_site_available(player, i))
                    .ok_or_else(|| "no valid stable site available".to_string())?,
            };
            build_free_stable(player, cell, *wood_cost)?;
            Ok(ActionTimingOutcome::BuiltStable {
                cell,
                wood_cost: *wood_cost,
            })
        }
        ActionTimingEffect::GrantAction(action) => {
            Ok(ActionTimingOutcome::PendingGrantedAction(*action))
        }
        // The owner's either/or choice cannot be defaulted here: picking a
        // branch for them would silently change the printed offer, so the
        // shared applier refuses and the caller resolves the offer through
        // `apply_gain_or_exchange_choice` with the owner's answer.
        ActionTimingEffect::OptionalGainOrOneForOneExchange { .. } => {
            Err(GAIN_OR_EXCHANGE_NEEDS_CHOICE.into())
        }
    }
}

/// Error text for [`ActionTimingEffect::OptionalGainOrOneForOneExchange`]: the
/// branch belongs to the owner, so nothing may default it.
const GAIN_OR_EXCHANGE_NEEDS_CHOICE: &str =
    "the gain-or-exchange offer needs an explicit GainOrExchangeChoice";

/// Applies the owner's [`GainOrExchangeChoice`] for a rule whose effect is
/// [`ActionTimingEffect::OptionalGainOrOneForOneExchange`] (D119 森の労役者).
///
/// The offer is transactional: an unaffordable or over-sized exchange leaves
/// `player.supply` untouched and returns the error, so a refused answer never
/// costs resources.
pub fn apply_gain_or_exchange_choice(
    player: &mut Player,
    rule: &ActionTimingRule,
    choice: GainOrExchangeChoice,
) -> Result<ActionTimingOutcome, String> {
    let ActionTimingEffect::OptionalGainOrOneForOneExchange {
        gain_good,
        gain_amount,
        give_good,
        receive_good,
        max_exchanges,
    } = &rule.effect
    else {
        return Err(format!(
            "{} carries no gain-or-exchange offer",
            rule.card_id
        ));
    };
    match choice {
        GainOrExchangeChoice::Decline => Ok(ActionTimingOutcome::Declined),
        GainOrExchangeChoice::Gain => {
            player.supply.gain(*gain_good, *gain_amount);
            Ok(ActionTimingOutcome::GainedGood {
                good: *gain_good,
                amount: *gain_amount,
            })
        }
        GainOrExchangeChoice::Exchange { count } => {
            if count > *max_exchanges {
                return Err(format!(
                    "exchange count {count} exceeds the printed maximum {max_exchanges}"
                ));
            }
            if count == 0 {
                return Ok(ActionTimingOutcome::Declined);
            }
            if player.supply.get(*give_good) < count {
                return Err(format!(
                    "insufficient {:?} for a {count}-unit exchange",
                    give_good
                ));
            }
            player.supply.pay(*give_good, count)?;
            player.supply.gain(*receive_good, count);
            Ok(ActionTimingOutcome::ExchangedGood {
                gave_good: *give_good,
                gave_amount: count,
                received_good: *receive_good,
                received_amount: count,
            })
        }
    }
}

/// Resolves a [`GrantedTimingAction`] against `game` for `player_idx`.
pub fn apply_granted_action(
    game: &mut Game,
    player_idx: usize,
    action: GrantedTimingAction,
    room_cell: Option<usize>,
) -> Result<GrantedActionOutcome, String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {}", player_idx));
    }
    match action {
        GrantedTimingAction::FamilyGrowthIfRoom => {
            let player = &game.public.players[player_idx];
            let capacity = player.rooms() + usize::from(player.extra_housing);
            if player.family >= 5 || usize::from(player.family) >= capacity {
                return Err("no room available for family growth".into());
            }
            let previous = player.family;
            let mut next = game.clone();
            next.public.players[player_idx].family += 1;
            next.public.players[player_idx].newborns += 1;
            crate::card_events::settle_family_growth(&mut next, player_idx, previous)?;
            *game = next;
            Ok(GrantedActionOutcome::FamilyGrown {
                new_family: previous + 1,
            })
        }
        GrantedTimingAction::AdditionalWorkerPlacement => {
            let placed = game.public.workers_placed[player_idx];
            let quota = game.public.work_quota[player_idx];
            if placed >= quota {
                return Err("no remaining workers available for additional placement".into());
            }
            Ok(GrantedActionOutcome::AdditionalWorkerPlacementReady {
                remaining_workers: quota - placed,
            })
        }
        GrantedTimingAction::BakeBread => {
            let player = &mut game.public.players[player_idx];
            if !can_bake_bread(player) {
                return Err("player cannot bake bread".into());
            }
            let (grain_baked, food_gained) = bake_bread_max(player)?;
            Ok(GrantedActionOutcome::BakedBread {
                grain_baked,
                food_gained,
            })
        }
        GrantedTimingAction::BuildRoomWithoutPerson => {
            let player = &mut game.public.players[player_idx];
            if !can_build_room_with_reed_discount(player, 0) {
                return Err("player cannot build a room".into());
            }
            let cell = match room_cell {
                Some(c) => c,
                None => *default_room_build_sites(player, 0, None)
                    .first()
                    .ok_or_else(|| "no valid room site available".to_string())?,
            };
            build_room_with_reed_discount(player, cell, 0)?;
            Ok(GrantedActionOutcome::BuiltRoom { cell })
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Anytime tiered resource exchange (B080 Hard Porcelain)
// ---------------------------------------------------------------------------

/// One discrete exchange tier (e.g. `2 Clay -> 1 Stone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TieredExchangeRate {
    pub give_good: Good,
    pub give_amount: u32,
    pub receive_good: Good,
    pub receive_amount: u32,
}

/// Anytime resource-exchange rule with multiple discrete tiers (B080).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TieredAnytimeExchangeRule {
    pub card_id: String,
    pub rates: Vec<TieredExchangeRate>,
}

impl TieredAnytimeExchangeRule {
    /// Canonical rule for B080 (Hard Porcelain / 硬磁器):
    /// exchange 2/3/4 clay for 1/2/3 stone at any time.
    pub fn b080_hard_porcelain() -> Self {
        Self {
            card_id: "B080".to_string(),
            rates: vec![
                TieredExchangeRate {
                    give_good: Good::Clay,
                    give_amount: 2,
                    receive_good: Good::Stone,
                    receive_amount: 1,
                },
                TieredExchangeRate {
                    give_good: Good::Clay,
                    give_amount: 3,
                    receive_good: Good::Stone,
                    receive_amount: 2,
                },
                TieredExchangeRate {
                    give_good: Good::Clay,
                    give_amount: 4,
                    receive_good: Good::Stone,
                    receive_amount: 3,
                },
            ],
        }
    }
}

/// Returns indices of all tiers in `rule` currently affordable by `player`.
pub fn available_tiered_rates(player: &Player, rule: &TieredAnytimeExchangeRule) -> Vec<usize> {
    rule.rates
        .iter()
        .enumerate()
        .filter(|(_, rate)| player.supply.get(rate.give_good) >= rate.give_amount)
        .map(|(idx, _)| idx)
        .collect()
}

/// Applies the chosen tier (`rate_index`) of `rule` to `player.supply`.
pub fn apply_tiered_exchange(
    player: &mut Player,
    rule: &TieredAnytimeExchangeRule,
    rate_index: usize,
) -> Result<TieredExchangeRate, String> {
    let rate = *rule
        .rates
        .get(rate_index)
        .ok_or_else(|| format!("invalid exchange rate index {}", rate_index))?;
    player.supply.pay(rate.give_good, rate.give_amount)?;
    player.supply.gain(rate.receive_good, rate.receive_amount);
    Ok(rate)
}

// ---------------------------------------------------------------------------
// 4. Anytime farm-animal exchange (B104)
// ---------------------------------------------------------------------------

/// One receive option for a farm-animal exchange (either a good or another animal).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FarmAnimalExchangeOption {
    Good { good: Good, amount: u32 },
    Animal { animal: Animal, amount: u32 },
}

/// Anytime farm-animal exchange rule (B104: 1 farm sheep -> 1 boar, 1 vegetable, or 1 stone).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FarmAnimalExchangeRule {
    pub card_id: String,
    pub give_animal: Animal,
    pub give_amount: u32,
    pub receive_options: Vec<FarmAnimalExchangeOption>,
}

impl FarmAnimalExchangeRule {
    /// Canonical rule for B104: exchange 1 sheep on farm for 1 boar, 1 vegetable, or 1 stone.
    pub fn b104_sheep_exchange() -> Self {
        Self {
            card_id: "B104".to_string(),
            give_animal: Animal::Sheep,
            give_amount: 1,
            receive_options: vec![
                FarmAnimalExchangeOption::Animal {
                    animal: Animal::Boar,
                    amount: 1,
                },
                FarmAnimalExchangeOption::Good {
                    good: Good::Vegetable,
                    amount: 1,
                },
                FarmAnimalExchangeOption::Good {
                    good: Good::Stone,
                    amount: 1,
                },
            ],
        }
    }
}

/// Returns `true` if `player` currently holds at least one `animal` on their farm.
pub fn has_animal_on_farm(player: &Player, animal: Animal) -> bool {
    !crate::hints::animal_locations(player, animal).is_empty()
}

/// Removes one animal from pastures, unfenced stables or the house, never a card.
pub fn remove_one_animal_from_farm(player: &mut Player, animal: Animal) -> Result<(), String> {
    remove_farm_animal_at(player, animal, None)
}

pub(crate) fn remove_farm_animal_at(
    player: &mut Player,
    animal: Animal,
    source: Option<&AnimalLocation>,
) -> Result<(), String> {
    for pasture in &mut player.pastures {
        if source.is_none_or(|s| *s == AnimalLocation::Pasture(pasture.id))
            && pasture.animal == Some(animal)
            && pasture.quantity > 0
        {
            pasture.quantity -= 1;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            return Ok(());
        }
    }
    for (i, cell) in player.farm.iter_mut().enumerate() {
        if source.is_none_or(|s| *s == AnimalLocation::Stable(i))
            && cell.stable_animal == Some(animal)
        {
            if cell.stable_extra > 0 {
                cell.stable_extra -= 1;
            } else {
                cell.stable_animal = None;
            }
            return Ok(());
        }
    }
    if source.is_none_or(|s| *s == AnimalLocation::Pet) && player.pet == Some(animal) {
        player.pet = None;
        return Ok(());
    }
    Err(format!("no {animal:?} at the selected farm location"))
}

pub(crate) fn place_received_animals_default(
    player: &mut Player,
    animal: Animal,
    amount: u32,
) -> Result<(), String> {
    let mut remaining = amount;
    if remaining > 0 && player.pet.is_none() {
        player.pet = Some(animal);
        remaining -= 1;
    }
    if remaining > 0 {
        for cell in &mut player.farm {
            if remaining == 0 {
                break;
            }
            if cell.stable && cell.stable_animal.is_none() && matches!(cell.tile, Tile::Empty) {
                cell.stable_animal = Some(animal);
                remaining -= 1;
            }
        }
    }
    if remaining > 0 {
        return Err(format!(
            "cannot place {} {:?} without an explicit AnimalPlan",
            remaining, animal
        ));
    }
    Ok(())
}

/// Transactionally executes a [`FarmAnimalExchangeRule`] option on `player`.
///
/// Rolls back all mutations if animal placement fails.
pub fn apply_farm_animal_exchange(
    player: &mut Player,
    rule: &FarmAnimalExchangeRule,
    option_index: usize,
    animal_plan: Option<&AnimalPlan>,
) -> Result<FarmAnimalExchangeOption, String> {
    exchange_at(player, rule, None, option_index, animal_plan, &[])
}

fn exchange_at(
    player: &mut Player,
    rule: &FarmAnimalExchangeRule,
    source: Option<&AnimalLocation>,
    option_index: usize,
    animal_plan: Option<&AnimalPlan>,
    definitions: &[crate::cards::CardDefinition],
) -> Result<FarmAnimalExchangeOption, String> {
    let option = *rule
        .receive_options
        .get(option_index)
        .ok_or_else(|| format!("invalid farm animal exchange option {}", option_index))?;
    if !has_animal_on_farm(player, rule.give_animal) {
        return Err(format!(
            "insufficient {:?} on farm (need {})",
            rule.give_animal, rule.give_amount
        ));
    }

    let snapshot = player.clone();
    let result = (|| -> Result<FarmAnimalExchangeOption, String> {
        for _ in 0..rule.give_amount {
            remove_farm_animal_at(player, rule.give_animal, source)?;
        }
        match option {
            FarmAnimalExchangeOption::Good { good, amount } => {
                player.supply.gain(good, amount);
            }
            FarmAnimalExchangeOption::Animal { animal, amount } => {
                if let Some(plan) = animal_plan {
                    if plan.animal != animal {
                        return Err(format!(
                            "AnimalPlan kind {:?} does not match received {:?}",
                            plan.animal, animal
                        ));
                    }
                    place_animals(player, plan, amount, definitions)?;
                } else {
                    place_received_animals_default(player, animal, amount)?;
                }
            }
        }
        Ok(option)
    })();

    if result.is_err() {
        *player = snapshot;
    }
    result
}

/// A single explicit farm exchange: payment and housing must be chosen together.
/// No raw resource gains, cooking, discards, or client-provided quantities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FarmAnimalExchangeChoice {
    pub source: AnimalLocation,
    pub option: u8,
    pub destination: Option<AnimalLocation>,
}

impl FarmAnimalExchangeRule {
    pub(crate) fn apply_choice(
        &self,
        player: &mut Player,
        choice: &FarmAnimalExchangeChoice,
        definitions: &[crate::cards::CardDefinition],
    ) -> Result<(), String> {
        let option = usize::from(choice.option);
        let plan = match (self.receive_options.get(option), &choice.destination) {
            (Some(FarmAnimalExchangeOption::Good { .. }), None) => None,
            (Some(FarmAnimalExchangeOption::Animal { animal, amount: 1 }), Some(location)) => {
                let mut plan = AnimalPlan::discard_all(*animal, 0);
                match location {
                    AnimalLocation::Pet => plan.pet = true,
                    AnimalLocation::Stable(i) => plan.to_stables.push(*i),
                    AnimalLocation::Pasture(id) => plan.to_pastures.push((*id, 1)),
                    AnimalLocation::Card(id) => plan.to_cards.push(CardAnimalMove {
                        card_id: id.clone(),
                        quantity: 1,
                    }),
                }
                Some(plan)
            }
            _ => return Err("invalid farm exchange choice or housing".into()),
        };
        exchange_at(
            player,
            self,
            Some(&choice.source),
            option,
            plan.as_ref(),
            definitions,
        )?;
        Ok(())
    }

    pub(crate) fn legal_choices(
        &self,
        player: &Player,
        definitions: &[crate::cards::CardDefinition],
    ) -> Vec<FarmAnimalExchangeChoice> {
        let mut choices = Vec::new();
        for (source, _) in crate::hints::animal_locations(player, self.give_animal) {
            for (index, outcome) in self.receive_options.iter().enumerate() {
                let Ok(option) = u8::try_from(index) else {
                    continue;
                };
                let mut offer = |destination| {
                    let choice = FarmAnimalExchangeChoice {
                        source: source.clone(),
                        option,
                        destination,
                    };
                    // Test after removing the sheep: its own pen can be reused
                    // if empty, but not if another sheep is still there.
                    if self
                        .apply_choice(&mut player.clone(), &choice, definitions)
                        .is_ok()
                    {
                        choices.push(choice);
                    }
                };
                match outcome {
                    FarmAnimalExchangeOption::Good { .. } => offer(None),
                    FarmAnimalExchangeOption::Animal { .. } => {
                        offer(Some(AnimalLocation::Pet));
                        for pasture in &player.pastures {
                            offer(Some(AnimalLocation::Pasture(pasture.id)));
                        }
                        for (i, cell) in player.farm.iter().enumerate() {
                            if cell.stable {
                                offer(Some(AnimalLocation::Stable(i)));
                            }
                        }
                        for h in &player.card_animal_holdings {
                            offer(Some(AnimalLocation::Card(h.card_id.clone())));
                        }
                    }
                }
            }
        }
        choices
    }
}

// ---------------------------------------------------------------------------
// 5. Anytime family-comparison room build (E014)
// ---------------------------------------------------------------------------

/// Returns `true` iff every other player in `players` strictly has more family members
/// than `players[player_idx]` (E014 condition).
pub fn all_other_players_have_more_family(players: &[Player], player_idx: usize) -> bool {
    if players.len() <= 1 || player_idx >= players.len() {
        return false;
    }
    let own_family = players[player_idx].family;
    players
        .iter()
        .enumerate()
        .all(|(idx, p)| idx == player_idx || p.family > own_family)
}

/// Returns `true` if `player_idx` can currently take an E014 anytime Build Room action
/// without placing a person.
pub fn can_use_anytime_room_build(game: &Game, player_idx: usize) -> bool {
    all_other_players_have_more_family(&game.public.players, player_idx)
        && can_build_room_with_reed_discount(&game.public.players[player_idx], 0)
}

/// Executes an E014 anytime Build Room action without consuming a worker.
pub fn apply_anytime_room_build(
    game: &mut Game,
    player_idx: usize,
    cell: Option<usize>,
) -> Result<usize, String> {
    if !all_other_players_have_more_family(&game.public.players, player_idx) {
        return Err("not all other players have more family members".into());
    }
    match apply_granted_action(
        game,
        player_idx,
        GrantedTimingAction::BuildRoomWithoutPerson,
        cell,
    )? {
        GrantedActionOutcome::BuiltRoom { cell } => Ok(cell),
        _ => Err("unexpected outcome for anytime room build".into()),
    }
}

// ---------------------------------------------------------------------------
// 6. Action-Timing Scenario Harness
// ---------------------------------------------------------------------------

/// Reusable deterministic scenario builder for testing action-timing cards against
/// a real [`Game`] state.
#[derive(Clone, Debug)]
pub struct ActionTimingScenario {
    game: Game,
}

impl ActionTimingScenario {
    /// Creates a new scenario with `players` (2..=4) and deterministic `seed`.
    pub fn new(players: usize, seed: u64) -> Self {
        let game = Game::new(Config {
            seed,
            additional_action_space_enabled: false,
            players,
        });
        Self { game }
    }

    /// Sets the current round number (`1..=14`).
    pub fn with_round(mut self, round: u8) -> Self {
        self.game.public.round = round;
        self
    }

    /// Sets the exact sequence of revealed round cards (index `0` = round space 1).
    pub fn with_revealed(mut self, revealed: Vec<RoundCard>) -> Self {
        self.game.public.revealed = revealed;
        self
    }

    /// Registers an [`ActionTimingRule`] on `player_idx`.
    pub fn with_timing_rule(mut self, player_idx: usize, rule: ActionTimingRule) -> Self {
        register_action_timing_rule(&mut self.game.public.players[player_idx], rule);
        self
    }

    /// Sets a resource amount in `player_idx`'s supply.
    pub fn with_good(mut self, player_idx: usize, good: Good, amount: u32) -> Self {
        self.game.public.players[player_idx]
            .supply
            .set(good, amount);
        self
    }

    /// Sets `player_idx`'s family count and syncs `work_quota`.
    pub fn with_family(mut self, player_idx: usize, family: u8) -> Self {
        self.game.public.players[player_idx].family = family;
        if player_idx < self.game.public.work_quota.len() {
            self.game.public.work_quota[player_idx] = family;
        }
        self
    }

    /// Marks `cell` as an extra room on `player_idx`'s farm.
    pub fn with_extra_room(mut self, player_idx: usize, cell: usize) -> Self {
        if cell < FARM_CELLS {
            self.game.public.players[player_idx].farm[cell].tile = Tile::Room;
        }
        self
    }

    /// Adds a major [`Improvement`] to `player_idx`.
    pub fn with_improvement(mut self, player_idx: usize, improvement: Improvement) -> Self {
        self.game.public.players[player_idx]
            .improvements
            .push(improvement);
        self
    }

    /// Places a pet animal in `player_idx`'s house.
    pub fn with_pet(mut self, player_idx: usize, animal: Animal) -> Self {
        self.game.public.players[player_idx].pet = Some(animal);
        self
    }

    /// Adds a pasture containing `quantity` of `animal` on `cells`.
    pub fn with_pasture_animals(
        mut self,
        player_idx: usize,
        cells: Vec<usize>,
        animal: Animal,
        quantity: u32,
    ) -> Self {
        let player = &mut self.game.public.players[player_idx];
        let id = (player.pastures.len() as u8) + 1;
        for &cell in &cells {
            if cell < FARM_CELLS {
                player.farm[cell].tile = Tile::Pasture { id };
            }
        }
        player.pastures.push(Pasture {
            id,
            cells,
            animal: Some(animal),
            quantity,
        });
        self
    }

    /// Evaluates and applies all matching rules on `player_idx` for `(phase, space)`.
    ///
    /// Returns the list of `(card_id, ActionTimingOutcome)` pairs in rule registration order.
    pub fn trigger_space_timing(
        &mut self,
        player_idx: usize,
        phase: ActionTimingPhase,
        space: Space,
        accept_optional: bool,
        stable_cell: Option<usize>,
    ) -> Result<Vec<(String, ActionTimingOutcome)>, String> {
        let round = self.game.public.round;
        let revealed = self.game.public.revealed.clone();
        let matched: Vec<ActionTimingRule> = matching_rules(
            &self.game.public.players[player_idx].action_timing_rules,
            phase,
            space,
            round,
            &revealed,
        )
        .into_iter()
        .cloned()
        .collect();

        let mut outcomes = Vec::with_capacity(matched.len());
        for rule in matched {
            let outcome = apply_timing_rule_effect(
                &mut self.game.public.players[player_idx],
                &rule,
                space,
                &revealed,
                accept_optional,
                stable_cell,
            )?;
            outcomes.push((rule.card_id, outcome));
        }
        Ok(outcomes)
    }

    /// Executes a [`GrantedTimingAction`] for `player_idx`.
    pub fn run_granted_action(
        &mut self,
        player_idx: usize,
        action: GrantedTimingAction,
        room_cell: Option<usize>,
    ) -> Result<GrantedActionOutcome, String> {
        apply_granted_action(&mut self.game, player_idx, action, room_cell)
    }

    /// Resolves a gain-or-exchange offer (D119 森の労役者) on `player_idx`
    /// with the owner's explicit [`GainOrExchangeChoice`].
    pub fn run_gain_or_exchange_choice(
        &mut self,
        player_idx: usize,
        rule: &ActionTimingRule,
        choice: GainOrExchangeChoice,
    ) -> Result<ActionTimingOutcome, String> {
        apply_gain_or_exchange_choice(&mut self.game.public.players[player_idx], rule, choice)
    }

    /// Executes an anytime tiered exchange (e.g. B080) for `player_idx`.
    pub fn run_tiered_exchange(
        &mut self,
        player_idx: usize,
        rule: &TieredAnytimeExchangeRule,
        rate_index: usize,
    ) -> Result<TieredExchangeRate, String> {
        apply_tiered_exchange(&mut self.game.public.players[player_idx], rule, rate_index)
    }

    /// Executes an anytime farm-animal exchange (e.g. B104) for `player_idx`.
    pub fn run_farm_animal_exchange(
        &mut self,
        player_idx: usize,
        rule: &FarmAnimalExchangeRule,
        option_index: usize,
        animal_plan: Option<&AnimalPlan>,
    ) -> Result<FarmAnimalExchangeOption, String> {
        apply_farm_animal_exchange(
            &mut self.game.public.players[player_idx],
            rule,
            option_index,
            animal_plan,
        )
    }

    /// Executes an anytime room build without a person (E014) for `player_idx`.
    pub fn run_anytime_room_build(
        &mut self,
        player_idx: usize,
        cell: Option<usize>,
    ) -> Result<usize, String> {
        apply_anytime_room_build(&mut self.game, player_idx, cell)
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn player(&self, player_idx: usize) -> &Player {
        &self.game.public.players[player_idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_revealed_rounds(count: usize) -> Vec<RoundCard> {
        RoundCard::ALL.iter().copied().take(count).collect()
    }

    #[test]
    fn b092_sheep_market_grants_family_growth_from_round_5() {
        let mut scenario = ActionTimingScenario::new(2, 1)
            .with_round(4)
            .with_extra_room(0, 1)
            .with_timing_rule(0, ActionTimingRule::b092_little_stick_knitter());

        let r4 = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::OnActionSpaceUse,
                Space::SheepMarket,
                true,
                None,
            )
            .unwrap();
        assert!(r4.is_empty());

        scenario.game_mut().public.round = 5;
        let r5 = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::OnActionSpaceUse,
                Space::SheepMarket,
                true,
                None,
            )
            .unwrap();
        assert_eq!(
            r5,
            vec![(
                "B092".to_string(),
                ActionTimingOutcome::PendingGrantedAction(GrantedTimingAction::FamilyGrowthIfRoom)
            )]
        );
        let grown = scenario
            .run_granted_action(0, GrantedTimingAction::FamilyGrowthIfRoom, None)
            .unwrap();
        assert_eq!(grown, GrantedActionOutcome::FamilyGrown { new_family: 3 });
        assert_eq!(scenario.player(0).family, 3);
        assert_eq!(scenario.player(0).newborns, 1);
    }

    #[test]
    fn b094_fencing_grants_wood_before_and_extra_worker_after() {
        let mut scenario = ActionTimingScenario::new(2, 2)
            .with_timing_rule(0, ActionTimingRule::b094_stock_protector_wood())
            .with_timing_rule(0, ActionTimingRule::b094_stock_protector_extra_worker());

        let before = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Fencing,
                true,
                None,
            )
            .unwrap();
        assert_eq!(
            before,
            vec![(
                "B094".to_string(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Wood,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.wood, 2);

        scenario.game_mut().public.workers_placed[0] = 1;
        let after = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::OnActionSpaceUse,
                Space::Fencing,
                true,
                None,
            )
            .unwrap();
        assert_eq!(
            after,
            vec![(
                "B094".to_string(),
                ActionTimingOutcome::PendingGrantedAction(
                    GrantedTimingAction::AdditionalWorkerPlacement
                )
            )]
        );
        let extra = scenario
            .run_granted_action(0, GrantedTimingAction::AdditionalWorkerPlacement, None)
            .unwrap();
        assert_eq!(
            extra,
            GrantedActionOutcome::AdditionalWorkerPlacementReady {
                remaining_workers: 1
            }
        );
    }

    #[test]
    fn b108_wood_cumulative_space_grants_bake_bread() {
        assert!(is_wood_cumulative_space(Space::Forest));
        assert!(is_wood_cumulative_space(Space::Copse));
        assert!(is_wood_cumulative_space(Space::Grove));
        assert!(!is_wood_cumulative_space(Space::ClayPit));
        assert!(is_cumulative_space(Space::SheepMarket));
        assert!(!is_cumulative_space(Space::DayLaborer));

        let mut scenario = ActionTimingScenario::new(2, 3)
            .with_improvement(0, Improvement::Fireplace2)
            .with_good(0, Good::Grain, 2)
            .with_timing_rule(0, ActionTimingRule::b108_oven_firing_boy());

        let outcomes = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::OnActionSpaceUse,
                Space::Forest,
                true,
                None,
            )
            .unwrap();
        assert_eq!(
            outcomes,
            vec![(
                "B108".to_string(),
                ActionTimingOutcome::PendingGrantedAction(GrantedTimingAction::BakeBread)
            )]
        );
        let baked = scenario
            .run_granted_action(0, GrantedTimingAction::BakeBread, None)
            .unwrap();
        assert_eq!(
            baked,
            GrantedActionOutcome::BakedBread {
                grain_baked: 2,
                food_gained: 4
            }
        );
    }

    #[test]
    fn b112_most_recently_revealed_action_space_grants_grain() {
        let revealed = sample_revealed_rounds(3);
        let latest = Space::from(revealed[2]);
        let older = Space::from(revealed[0]);

        let mut scenario = ActionTimingScenario::new(2, 4)
            .with_round(3)
            .with_revealed(revealed)
            .with_timing_rule(0, ActionTimingRule::b112_silokeeper());

        let miss = scenario
            .trigger_space_timing(0, ActionTimingPhase::OnActionSpaceUse, older, true, None)
            .unwrap();
        assert!(miss.is_empty());

        let hit = scenario
            .trigger_space_timing(0, ActionTimingPhase::OnActionSpaceUse, latest, true, None)
            .unwrap();
        assert_eq!(
            hit,
            vec![(
                "B112".to_string(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Grain,
                    amount: 1
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.grain, 1);
    }

    #[test]
    fn b120_sweep_supports_physical_left_and_bga_above_layouts() {
        let r8 = sample_revealed_rounds(8);
        assert_eq!(
            adjacent_round_space(&r8, AdjacentRoundSpaceLayout::PhysicalLeft),
            None
        );
        assert_eq!(
            adjacent_round_space(&r8, AdjacentRoundSpaceLayout::BgaAbove),
            Some(Space::from(r8[6]))
        );

        let r6 = sample_revealed_rounds(6);
        let target = Space::from(r6[4]);
        let mut scenario = ActionTimingScenario::new(2, 5)
            .with_round(6)
            .with_revealed(r6)
            .with_timing_rule(
                0,
                ActionTimingRule::b120_sweep(AdjacentRoundSpaceLayout::PhysicalLeft),
            );

        let hit = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, target, true, None)
            .unwrap();
        assert_eq!(
            hit,
            vec![(
                "B120".to_string(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Clay,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.clay, 2);
    }

    #[test]
    fn a124_and_a126_round_space_slot_triggers() {
        let revealed = sample_revealed_rounds(7);
        let mut scenario = ActionTimingScenario::new(2, 6)
            .with_round(7)
            .with_revealed(revealed.clone())
            .with_timing_rule(0, ActionTimingRule::a124_knapper())
            .with_timing_rule(0, ActionTimingRule::a126_master_workman());

        scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(revealed[0]),
                true,
                None,
            )
            .unwrap();
        scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(revealed[3]),
                true,
                None,
            )
            .unwrap();
        assert_eq!(scenario.player(0).supply.wood, 1);
        assert_eq!(scenario.player(0).supply.stone, 1);

        scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(revealed[5]),
                true,
                None,
            )
            .unwrap();
        assert_eq!(scenario.player(0).supply.stone, 2);
    }

    #[test]
    fn c112_thresher_optional_food_to_grain_exchange() {
        let mut scenario = ActionTimingScenario::new(2, 7)
            .with_good(0, Good::Food, 2)
            .with_timing_rule(0, ActionTimingRule::c112_thresher());

        let declined = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Farmland,
                false,
                None,
            )
            .unwrap();
        assert_eq!(
            declined,
            vec![("C112".to_string(), ActionTimingOutcome::Declined)]
        );
        assert_eq!(scenario.player(0).supply.food, 2);
        assert_eq!(scenario.player(0).supply.grain, 0);

        let accepted = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Cultivation,
                true,
                None,
            )
            .unwrap();
        assert_eq!(
            accepted,
            vec![(
                "C112".to_string(),
                ActionTimingOutcome::ExchangedGood {
                    gave_good: Good::Food,
                    gave_amount: 1,
                    received_good: Good::Grain,
                    received_amount: 1,
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.food, 1);
        assert_eq!(scenario.player(0).supply.grain, 1);
    }

    #[test]
    fn d016_wooden_whey_bucket_builds_discounted_and_free_stables() {
        let mut scenario = ActionTimingScenario::new(2, 8)
            .with_good(0, Good::Wood, 1)
            .with_timing_rule(0, ActionTimingRule::d016_wooden_whey_bucket_sheep())
            .with_timing_rule(0, ActionTimingRule::d016_wooden_whey_bucket_cattle());

        let sheep_res = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::SheepMarket,
                true,
                Some(2),
            )
            .unwrap();
        assert_eq!(
            sheep_res,
            vec![(
                "D016".to_string(),
                ActionTimingOutcome::BuiltStable {
                    cell: 2,
                    wood_cost: 1
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.wood, 0);
        assert!(scenario.player(0).farm[2].stable);

        let cattle_res = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::CattleMarket,
                true,
                Some(3),
            )
            .unwrap();
        assert_eq!(
            cattle_res,
            vec![(
                "D016".to_string(),
                ActionTimingOutcome::BuiltStable {
                    cell: 3,
                    wood_cost: 0
                }
            )]
        );
        assert!(scenario.player(0).farm[3].stable);
    }

    #[test]
    fn b080_hard_porcelain_tiered_clay_to_stone_exchange() {
        let rule = TieredAnytimeExchangeRule::b080_hard_porcelain();
        let mut scenario = ActionTimingScenario::new(2, 9).with_good(0, Good::Clay, 3);

        assert_eq!(
            available_tiered_rates(scenario.player(0), &rule),
            vec![0, 1]
        );
        let chosen = scenario.run_tiered_exchange(0, &rule, 1).unwrap();
        assert_eq!(chosen.give_amount, 3);
        assert_eq!(chosen.receive_amount, 2);
        assert_eq!(scenario.player(0).supply.clay, 0);
        assert_eq!(scenario.player(0).supply.stone, 2);
    }

    #[test]
    fn b104_farm_sheep_exchange_for_goods_and_boar_with_rollback() {
        let rule = FarmAnimalExchangeRule::b104_sheep_exchange();
        let mut scenario =
            ActionTimingScenario::new(2, 10).with_pasture_animals(0, vec![2], Animal::Sheep, 2);

        assert!(has_animal_on_farm(scenario.player(0), Animal::Sheep));

        scenario
            .run_farm_animal_exchange(0, &rule, 2, None)
            .unwrap();
        assert_eq!(scenario.player(0).animal_count(Animal::Sheep), 1);
        assert_eq!(scenario.player(0).supply.stone, 1);

        scenario
            .run_farm_animal_exchange(0, &rule, 0, None)
            .unwrap();
        assert_eq!(scenario.player(0).animal_count(Animal::Sheep), 0);
        assert_eq!(scenario.player(0).animal_count(Animal::Boar), 1);

        assert!(scenario
            .run_farm_animal_exchange(0, &rule, 1, None)
            .is_err());
        assert_eq!(scenario.player(0).supply.vegetable, 0);
    }

    #[test]
    fn e014_anytime_room_build_requires_all_other_players_more_family() {
        let mut scenario = ActionTimingScenario::new(3, 11)
            .with_family(0, 2)
            .with_family(1, 3)
            .with_family(2, 2)
            .with_good(0, Good::Wood, 5)
            .with_good(0, Good::Reed, 2);

        assert!(!can_use_anytime_room_build(scenario.game(), 0));
        assert!(scenario.run_anytime_room_build(0, None).is_err());

        scenario.game_mut().public.players[2].family = 3;
        assert!(can_use_anytime_room_build(scenario.game(), 0));
        let workers_before = scenario.game().public.workers_placed[0];
        let cell = scenario.run_anytime_room_build(0, None).unwrap();
        assert!(matches!(scenario.player(0).farm[cell].tile, Tile::Room));
        assert_eq!(scenario.game().public.workers_placed[0], workers_before);
        assert_eq!(scenario.player(0).supply.wood, 0);
        assert_eq!(scenario.player(0).supply.reed, 0);
    }

    #[test]
    fn empty_action_timing_rules_preserve_v5_serialization_and_hash() {
        let baseline = Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        });
        let player_json = serde_json::to_string(&baseline.public.players[0]).unwrap();
        assert!(!player_json.contains("action_timing_rules"));

        let mut with_rule = baseline.clone();
        register_action_timing_rule(
            &mut with_rule.public.players[0],
            ActionTimingRule::a124_knapper(),
        );
        assert_eq!(baseline.state_hash(), with_rule.state_hash());

        let roundtrip: Game =
            serde_json::from_str(&serde_json::to_string(&with_rule).unwrap()).unwrap();
        assert_eq!(
            roundtrip.public.players[0].action_timing_rules,
            with_rule.public.players[0].action_timing_rules
        );
    }
}
