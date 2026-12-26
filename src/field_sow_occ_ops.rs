//! Shared Rust foundation primitives for Issue #787:
//! Unwired foundation points for field-gain, sowing, and occupation cost /
//! cost-substitution cards (`D049`, `D152`, `A028`, `B155`, `E060`, `D082`,
//! `B145`, `D088`, `D095`, `D117`, `A132`, `A154`, `E017`, `B159`, plus
//! PR #745 field-gain event parity).
//!
//! All state stored on [`Player`] uses `#[serde(default, skip_serializing_if = "...")]`
//! so `LOG_VERSION=5` `state_hash`, saved games, and MCTS digests stay
//! byte-identical when none of these card rules are active.

use crate::cards::future_site_locked;
use crate::engine::Plant;
use crate::model::{
    neighbors, Animal, CostSubstitutionScope, Crop, Good, Improvement, Player, Space, Supply, Tile,
    FARM_CELLS,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical building resources (`Wood`, `Clay`, `Reed`, `Stone`).
pub const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

// ============================================================================
// 1. Pre-Occupation-Cost Trigger (`before_pay_occupation_cost`: D049 / D152)
// ============================================================================

/// Passive rule granting food immediately *before* paying an occupation's food
/// cost (e.g. `D049` Bookshelf: +3 food; `D152` Patron: +2 food for subsequent
/// occupations).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BeforePayOccupationCostRule {
    /// Card ID granting the rule (e.g. `"D049"`, `"D152"`).
    pub source_card: String,
    /// Food gained immediately prior to paying the occupation cost.
    pub food_gain: u32,
    /// When `true` (e.g. `D152` Patron), only triggers for occupations played
    /// *after* `source_card` is already in play. Self-play is always excluded.
    #[serde(default)]
    pub only_subsequent_occupations: bool,
}

impl BeforePayOccupationCostRule {
    pub fn new(
        source_card: impl Into<String>,
        food_gain: u32,
        only_subsequent_occupations: bool,
    ) -> Self {
        Self {
            source_card: source_card.into(),
            food_gain,
            only_subsequent_occupations,
        }
    }

    /// `D049` 本棚 (Bookshelf): gain 3 food immediately before paying an occupation cost.
    pub fn d049_bookshelf() -> Self {
        Self::new("D049", 3, false)
    }

    /// `D152` パトロン (Patron): gain 2 food immediately before paying any
    /// subsequent occupation's cost.
    pub fn d152_patron() -> Self {
        Self::new("D152", 2, true)
    }
}

/// Register a [`BeforePayOccupationCostRule`] on `player`, deduplicating by exact rule.
pub fn register_before_pay_occupation_rule(player: &mut Player, rule: BeforePayOccupationCostRule) {
    if !player.before_pay_occupation_rules.contains(&rule) {
        player.before_pay_occupation_rules.push(rule);
    }
}

/// Compute total food granted right before paying the occupation cost for
/// `card_being_played`. Never triggers for `source_card == card_being_played`.
pub fn total_before_pay_occupation_food(
    rules: &[BeforePayOccupationCostRule],
    card_being_played: &str,
) -> u32 {
    rules
        .iter()
        .filter(|rule| rule.source_card != card_being_played)
        .fold(0u32, |acc, rule| acc.saturating_add(rule.food_gain))
}

/// Effective food available to `player` for legality checks (`can_place` on
/// `Lessons` / `ExtraLessons`) after accounting for `before_pay_occupation_cost`
/// triggers.
pub fn effective_food_before_occupation_cost(player: &Player, card_being_played: &str) -> u32 {
    player
        .supply
        .food
        .saturating_add(total_before_pay_occupation_food(
            &player.before_pay_occupation_rules,
            card_being_played,
        ))
}

/// Execute all active `before_pay_occupation_cost` triggers for `player` right
/// before `play_validate_pay` runs, crediting the gained food to `player.supply`.
/// Returns the total food granted.
pub fn apply_before_pay_occupation_cost(player: &mut Player, card_being_played: &str) -> u32 {
    let bonus =
        total_before_pay_occupation_food(&player.before_pay_occupation_rules, card_being_played);
    if bonus > 0 {
        player.supply.gain(Good::Food, bonus);
    }
    bonus
}

// ============================================================================
// 2. Board-Space Occupation Payment (`B155` Art Teacher) & Unified Fee Plan
// ============================================================================

/// Passive rule allowing occupation food costs to be paid using accumulated
/// food sitting on a specific board action space (e.g. `B155` Art Teacher:
/// `Space::TravelingPlayers`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BoardSpaceOccupationPaymentRule {
    /// Card ID granting the rule (e.g. `"B155"`).
    pub source_card: String,
    /// Accumulating board space whose food may be spent to pay occupation fees.
    pub space: Space,
    /// Optional cap on food taken from `space` per occupation play (`None` = unlimited).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_food_per_play: Option<u32>,
}

impl BoardSpaceOccupationPaymentRule {
    pub fn new(
        source_card: impl Into<String>,
        space: Space,
        max_food_per_play: Option<u32>,
    ) -> Self {
        Self {
            source_card: source_card.into(),
            space,
            max_food_per_play,
        }
    }

    /// `B155` 美術教師 (Art Teacher): pay occupation food costs from accumulated
    /// food on `Space::TravelingPlayers`.
    pub fn b155_art_teacher() -> Self {
        Self::new("B155", Space::TravelingPlayers, None)
    }
}

/// Register a [`BoardSpaceOccupationPaymentRule`] on `player`, deduplicating.
pub fn register_board_space_occupation_payment(
    player: &mut Player,
    rule: BoardSpaceOccupationPaymentRule,
) {
    if !player.board_space_occ_payment_rules.contains(&rule) {
        player.board_space_occ_payment_rules.push(rule);
    }
}

/// Resolved multi-channel occupation cost payment plan combining:
/// 1. `before_pay_occupation_cost` food gains (`D049` / `D152`),
/// 2. board-space accumulated food (`B155` Art Teacher),
/// 3. player supply food,
/// 4. 1-for-1 occupation cost substitutions (`A028` Forest School via
///    `player.cost_substitutions`), and
/// 5. ratio-based occupation substitutions (`E060` Working Gloves via
///    `player.occupation_cost_substitutions`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccupationPaymentPlan {
    pub before_food_gained: u32,
    pub supply_food_paid: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_space_food_paid: Vec<(Space, u32)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub substitute_goods_paid: BTreeMap<Good, u32>,
}

/// Compute a deterministic payment plan for an occupation with food cost `fee`.
///
/// When `prefer_board_space` is `true`, accumulated food from eligible board
/// spaces (e.g. `B155` on `Space::TravelingPlayers`) is drawn before spending
/// `player.supply.food`. Returns `None` if the fee cannot be covered across all
/// available channels.
pub fn plan_occupation_payment(
    player: &Player,
    accumulations: &BTreeMap<Space, u32>,
    fee: u32,
    card_being_played: &str,
    prefer_board_space: bool,
) -> Option<OccupationPaymentPlan> {
    let before_food =
        total_before_pay_occupation_food(&player.before_pay_occupation_rules, card_being_played);
    let mut plan = OccupationPaymentPlan {
        before_food_gained: before_food,
        ..OccupationPaymentPlan::default()
    };
    if fee == 0 {
        return Some(plan);
    }

    let mut remaining_fee = fee;
    let mut avail_food = player.supply.food.saturating_add(before_food);
    let mut avail_accum = accumulations.clone();

    if prefer_board_space {
        spend_board_space_food(
            &player.board_space_occ_payment_rules,
            &mut avail_accum,
            &mut remaining_fee,
            &mut plan.board_space_food_paid,
        );
    }

    let from_supply = remaining_fee.min(avail_food);
    plan.supply_food_paid = from_supply;
    avail_food -= from_supply;
    remaining_fee -= from_supply;

    if !prefer_board_space && remaining_fee > 0 {
        spend_board_space_food(
            &player.board_space_occ_payment_rules,
            &mut avail_accum,
            &mut remaining_fee,
            &mut plan.board_space_food_paid,
        );
    }

    if remaining_fee == 0 {
        return Some(plan);
    }

    let mut remaining_supply = player.supply.clone();
    remaining_supply.food = avail_food;

    // 1-for-1 occupation cost substitutions (e.g. A028 Forest School: wood for food).
    for rule in &player.cost_substitutions {
        if rule.scope != CostSubstitutionScope::OccupationCost
            || rule.material_from != Good::Food
            || remaining_fee == 0
        {
            continue;
        }
        let avail = remaining_supply.get(rule.material_to);
        let cap = rule.max_per_action.unwrap_or(u32::MAX);
        let used = remaining_fee.min(avail).min(cap);
        if used > 0 {
            remaining_supply.set(rule.material_to, avail - used);
            *plan
                .substitute_goods_paid
                .entry(rule.material_to)
                .or_default() += used;
            remaining_fee -= used;
        }
    }

    // Ratio-based occupation substitutions (e.g. E060 Working Gloves: 1 building
    // resource covers up to 2 food).
    for rule in &player.occupation_cost_substitutions {
        if remaining_fee == 0 || rule.food_covered_per_unit == 0 || rule.max_units_per_play == 0 {
            continue;
        }
        let mut units_left = rule.max_units_per_play;
        for &good in &rule.allowed_resources {
            if remaining_fee == 0 || units_left == 0 {
                break;
            }
            let avail = remaining_supply.get(good);
            if avail == 0 {
                continue;
            }
            let needed_units = remaining_fee.div_ceil(rule.food_covered_per_unit);
            let used = needed_units.min(avail).min(units_left);
            if used > 0 {
                remaining_supply.set(good, avail - used);
                *plan.substitute_goods_paid.entry(good).or_default() += used;
                let covered = used.saturating_mul(rule.food_covered_per_unit);
                remaining_fee = remaining_fee.saturating_sub(covered);
                units_left -= used;
            }
        }
    }

    if remaining_fee == 0 {
        Some(plan)
    } else {
        None
    }
}

pub(crate) fn spend_board_space_food(
    rules: &[BoardSpaceOccupationPaymentRule],
    avail_accum: &mut BTreeMap<Space, u32>,
    remaining_fee: &mut u32,
    paid_log: &mut Vec<(Space, u32)>,
) {
    for rule in rules {
        if *remaining_fee == 0 {
            break;
        }
        let avail = avail_accum.get(&rule.space).copied().unwrap_or(0);
        let cap = rule.max_food_per_play.unwrap_or(u32::MAX);
        let take = (*remaining_fee).min(avail).min(cap);
        if take > 0 {
            avail_accum.insert(rule.space, avail - take);
            paid_log.push((rule.space, take));
            *remaining_fee -= take;
        }
    }
}

/// Unified legality check for whether `player` can afford an occupation fee
/// of `fee` food (considering pre-pay triggers, supply, board-space payment,
/// and occupation cost substitutions).
pub fn can_afford_occupation_fee(
    player: &Player,
    accumulations: &BTreeMap<Space, u32>,
    fee: u32,
    card_being_played: &str,
) -> bool {
    plan_occupation_payment(player, accumulations, fee, card_being_played, false).is_some()
}

/// Atomically execute an occupation fee payment, crediting `before_pay_occupation_cost`
/// food first, then deducting supply food, board-space food, and any substitute goods.
pub fn execute_occupation_payment(
    player: &mut Player,
    accumulations: &mut BTreeMap<Space, u32>,
    fee: u32,
    card_being_played: &str,
    prefer_board_space: bool,
) -> Result<OccupationPaymentPlan, String> {
    let plan = plan_occupation_payment(
        player,
        accumulations,
        fee,
        card_being_played,
        prefer_board_space,
    )
    .ok_or_else(|| "cannot afford occupation cost".to_string())?;

    if plan.before_food_gained > 0 {
        player.supply.gain(Good::Food, plan.before_food_gained);
    }
    if plan.supply_food_paid > 0 {
        player.supply.pay(Good::Food, plan.supply_food_paid)?;
    }
    for &(space, amount) in &plan.board_space_food_paid {
        let entry = accumulations
            .get_mut(&space)
            .ok_or_else(|| "board space accumulation missing".to_string())?;
        if *entry < amount {
            return Err("insufficient accumulated food on board space".to_string());
        }
        *entry -= amount;
    }
    for (&good, &amount) in &plan.substitute_goods_paid {
        player.supply.pay(good, amount)?;
    }
    Ok(plan)
}

// ============================================================================
// 3. Animal Play Costs (`D082`), Space-Scoped Discounts, Flexible Substitutions
// ============================================================================

/// How a player fulfills a V08 `return_or_cook_animal` play cost (e.g. `D082`
/// Hunting Trophy: return or cook 1 Boar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimalPaymentMode {
    /// Return the animal(s) to the general supply (no food gained).
    ReturnToSupply,
    /// Cook the animal(s) using an owned Fireplace or Hearth, gaining food.
    Cook,
}

/// Non-resource animal play cost (e.g. `D082` Hunting Trophy: 1 Boar, cookable).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnimalPlayCost {
    pub animal: Animal,
    pub count: u32,
    pub allow_cook: bool,
}

impl AnimalPlayCost {
    /// `D082` 狩りの記念品 (Hunting Trophy): return or cook 1 wild boar.
    pub const fn d082_hunting_trophy() -> Self {
        Self {
            animal: Animal::Boar,
            count: 1,
            allow_cook: true,
        }
    }
}

/// Food gained per animal cooked with `player`'s best owned cooking improvement
/// (matches `harvest::animal_food` rates).
pub fn cooking_food_per_animal(player: &Player, animal: Animal) -> Option<u32> {
    if player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 2,
            Animal::Cattle => 3,
        })
    } else {
        None
    }
}

/// Check whether `player` can pay `cost` using `mode`.
pub fn can_pay_animal_play_cost(
    player: &Player,
    cost: &AnimalPlayCost,
    mode: AnimalPaymentMode,
) -> bool {
    if player.animal_count(cost.animal) < cost.count {
        return false;
    }
    match mode {
        AnimalPaymentMode::ReturnToSupply => true,
        AnimalPaymentMode::Cook => {
            cost.allow_cook && cooking_food_per_animal(player, cost.animal).is_some()
        }
    }
}

/// Pay an [`AnimalPlayCost`] by removing `cost.count` animals of `cost.animal`
/// from any valid farm location (pastures, unfenced stables, card animal
/// holdings, or pet). When `mode == AnimalPaymentMode::Cook`, credits the
/// cooked food to `player.supply` and returns the food gained (0 for return).
pub fn pay_animal_play_cost(
    player: &mut Player,
    cost: &AnimalPlayCost,
    mode: AnimalPaymentMode,
) -> Result<u32, String> {
    if !can_pay_animal_play_cost(player, cost, mode) {
        return Err("cannot pay animal play cost".to_string());
    }
    let food_gained = match mode {
        AnimalPaymentMode::ReturnToSupply => 0,
        AnimalPaymentMode::Cook => {
            let rate = cooking_food_per_animal(player, cost.animal)
                .ok_or_else(|| "no cooking improvement to cook animal".to_string())?;
            rate.saturating_mul(cost.count)
        }
    };
    remove_animals_from_any_location(player, cost.animal, cost.count)?;
    if food_gained > 0 {
        player.supply.gain(Good::Food, food_gained);
        // D056 屠畜場 (Fatstock Stretcher): paying an animal play cost by
        // cooking (e.g. D082 狩りの記念品) is a cooking conversion too.
        crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus(player, cost.animal, cost.count);
        // C053 三つ足やかん (Gypsy's Crock): the animals cooked to pay this
        // cost in one use form one simultaneous batch (1 additional food per
        // pair).
        crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus(player, cost.count);
        // B029 料理教室: cooking an animal to pay a card's animal play cost is
        // the pot-improvement half of the printed same-turn pair (this runs
        // inside the owner's own work turn).
        crate::special_rule_cards_ops::cookery_lesson_note_pot_improvement_use(player);
    }
    Ok(food_gained)
}

pub(crate) fn remove_animals_from_any_location(
    player: &mut Player,
    animal: Animal,
    count: u32,
) -> Result<(), String> {
    if player.animal_count(animal) < count {
        return Err("not enough animals on farm".to_string());
    }
    let mut remaining = count;

    for pasture in &mut player.pastures {
        if remaining == 0 {
            break;
        }
        if pasture.animal == Some(animal) {
            let take = remaining.min(pasture.quantity);
            pasture.quantity -= take;
            remaining -= take;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }

    for cell in &mut player.farm {
        if remaining == 0 {
            break;
        }
        if cell.stable_animal == Some(animal) {
            let take_extra = remaining.min(cell.stable_extra);
            cell.stable_extra -= take_extra;
            remaining -= take_extra;
            if remaining > 0 {
                cell.stable_animal = None;
                remaining -= 1;
            }
        }
    }

    for holding in &mut player.card_animal_holdings {
        if remaining == 0 {
            break;
        }
        holding.animals.retain(|&a| {
            if a == animal && remaining > 0 {
                remaining -= 1;
                false
            } else {
                true
            }
        });
    }

    if remaining > 0 && player.pet == Some(animal) {
        player.pet = None;
        remaining -= 1;
    }

    if remaining == 0 {
        Ok(())
    } else {
        Err("internal error: animal count mismatch during removal".to_string())
    }
}

/// Target category for an action-space-scoped cost discount (e.g. `D082`
/// Hunting Trophy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscountTarget {
    ImprovementCost,
    FenceBuilding,
    RoomBuilding,
    Renovation,
}

/// Cost discount that applies *only* when triggered from `required_space`
/// (e.g. `D082`: -1 building resource on `Space::HouseRedevelopment`
/// improvement purchases, and -3 wood on `Space::FarmRedevelopment` fencing).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpaceScopedDiscountRule {
    pub source_card: String,
    pub required_space: Space,
    pub target: DiscountTarget,
    pub allowed_goods: Vec<Good>,
    pub amount: u32,
}

impl SpaceScopedDiscountRule {
    pub fn new(
        source_card: impl Into<String>,
        required_space: Space,
        target: DiscountTarget,
        allowed_goods: Vec<Good>,
        amount: u32,
    ) -> Self {
        Self {
            source_card: source_card.into(),
            required_space,
            target,
            allowed_goods,
            amount,
        }
    }

    /// `D082` 狩りの記念品 (Hunting Trophy) passive discounts:
    /// - `Space::HouseRedevelopment` improvement cost: -1 building resource
    /// - `Space::FarmRedevelopment` fence building cost: -3 wood
    pub fn d082_hunting_trophy() -> Vec<Self> {
        vec![
            Self::new(
                "D082",
                Space::HouseRedevelopment,
                DiscountTarget::ImprovementCost,
                BUILDING_RESOURCES.to_vec(),
                1,
            ),
            Self::new(
                "D082",
                Space::FarmRedevelopment,
                DiscountTarget::FenceBuilding,
                vec![Good::Wood],
                3,
            ),
        ]
    }
}

/// Register a [`SpaceScopedDiscountRule`] on `player`, deduplicating.
pub fn register_space_scoped_discount(player: &mut Player, rule: SpaceScopedDiscountRule) {
    if !player.space_scoped_discounts.contains(&rule) {
        player.space_scoped_discounts.push(rule);
    }
}

/// Apply all matching [`SpaceScopedDiscountRule`]s for `(active_space, target)`
/// to `base_costs`, reducing matching goods deterministically down to 0.
pub fn apply_space_scoped_discounts(
    base_costs: &BTreeMap<Good, u32>,
    rules: &[SpaceScopedDiscountRule],
    active_space: Option<Space>,
    target: DiscountTarget,
) -> BTreeMap<Good, u32> {
    let mut discounted = base_costs.clone();
    let Some(space) = active_space else {
        return discounted;
    };
    for rule in rules {
        if rule.required_space != space || rule.target != target {
            continue;
        }
        let mut remaining_discount = rule.amount;
        for &good in &rule.allowed_goods {
            if remaining_discount == 0 {
                break;
            }
            if let Some(cost) = discounted.get_mut(&good) {
                let cut = (*cost).min(remaining_discount);
                *cost -= cut;
                remaining_discount -= cut;
            }
        }
    }
    discounted.retain(|_, &mut amount| amount > 0);
    discounted
}

/// Scope for flexible ratio/multi-good cost substitutions (`B145`, `D088`,
/// `D095`, `D117`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexibleCostScope {
    RoomBuilding,
    Renovation,
    FenceBuilding,
    StableBuilding,
    MajorImprovement,
    MinorImprovement,
    AnyImprovement,
}

impl FlexibleCostScope {
    pub fn matches(self, requested: Self) -> bool {
        if self == requested {
            return true;
        }
        matches!(
            (self, requested),
            (
                Self::AnyImprovement,
                Self::MajorImprovement | Self::MinorImprovement
            )
        )
    }
}

/// General ratio and multi-good cost substitution rule supporting:
/// - `B145` Brushwood Collector: pay 1 wood in place of 1 or 2 reed on room
///   building or renovation (`from_units_covered_per_payment = 2`, `to_good = Wood`).
/// - `D088` Millwright: pay 1 grain per building resource (up to 2 total) on
///   fences, stables, rooms, or renovation.
/// - `D095` Site Manager: when building a Major Improvement, pay 1 food for up
///   to 1 unit of *each* building resource type (max 4 types).
/// - `D117` Wood Expert: when playing any improvement, pay 1 food for up to 2
///   wood (`from_units_covered_per_payment = 2`, `to_good = Food`, `max_total_payments = Some(1)`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FlexibleCostSubstitutionRule {
    pub source_card: String,
    pub scope: FlexibleCostScope,
    pub from_goods: Vec<Good>,
    pub from_units_covered_per_payment: u32,
    pub to_good: Good,
    pub to_units_per_payment: u32,
    /// Optional cap on units of each individual `from_good` covered per action
    /// (e.g. `Some(1)` for `D095` Site Manager: at most 1 of each building resource).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_from_units_per_good: Option<u32>,
    /// Optional cap on total payment applications per action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total_payments: Option<u32>,
}

impl FlexibleCostSubstitutionRule {
    /// `B145` 柴結び (Brushwood Collector): substitute 1–2 reed with 1 wood
    /// on room building or renovation.
    pub fn b145_brushwood_collector() -> Vec<Self> {
        [
            FlexibleCostScope::RoomBuilding,
            FlexibleCostScope::Renovation,
        ]
        .into_iter()
        .map(|scope| Self {
            source_card: "B145".to_string(),
            scope,
            from_goods: vec![Good::Reed],
            from_units_covered_per_payment: 2,
            to_good: Good::Wood,
            to_units_per_payment: 1,
            max_from_units_per_good: Some(2),
            max_total_payments: Some(1),
        })
        .collect()
    }

    /// `D095` 現場監督 (Site Manager): substitute up to 1 unit of each building
    /// resource with 1 food each when building a Major Improvement.
    pub fn d095_site_manager() -> Self {
        Self {
            source_card: "D095".to_string(),
            scope: FlexibleCostScope::MajorImprovement,
            from_goods: BUILDING_RESOURCES.to_vec(),
            from_units_covered_per_payment: 1,
            to_good: Good::Food,
            to_units_per_payment: 1,
            max_from_units_per_good: Some(1),
            max_total_payments: Some(4),
        }
    }

    /// `D088` 石臼職人 (Millwright): substitute up to 2 building resources
    /// with 1 grain each on fences, stables, rooms, or renovation.
    pub fn d088_millwright() -> Vec<Self> {
        [
            FlexibleCostScope::FenceBuilding,
            FlexibleCostScope::StableBuilding,
            FlexibleCostScope::RoomBuilding,
            FlexibleCostScope::Renovation,
        ]
        .into_iter()
        .map(|scope| Self {
            source_card: "D088".to_string(),
            scope,
            from_goods: BUILDING_RESOURCES.to_vec(),
            from_units_covered_per_payment: 1,
            to_good: Good::Grain,
            to_units_per_payment: 1,
            max_from_units_per_good: None,
            max_total_payments: Some(2),
        })
        .collect()
    }

    /// `D117` 木の専門家 (Wood Expert): substitute up to 2 wood with 1 food
    /// whenever playing a Major or Minor Improvement.
    pub fn d117_wood_expert() -> Self {
        Self {
            source_card: "D117".to_string(),
            scope: FlexibleCostScope::AnyImprovement,
            from_goods: vec![Good::Wood],
            from_units_covered_per_payment: 2,
            to_good: Good::Food,
            to_units_per_payment: 1,
            max_from_units_per_good: Some(2),
            max_total_payments: Some(1),
        }
    }
}

/// Register D088 in both play entry points. Fences only cost wood, so the
/// existing 1:1 fence rule covers hints, explicit payment and automatic payment.
/// Other builds retain the multi-resource rule and its shared two-resource cap.
pub(crate) fn register_millwright_substitutions(player: &mut Player) {
    let fence_rule = crate::model::CostSubstitutionRule {
        scope: CostSubstitutionScope::FenceBuilding,
        material_from: Good::Wood,
        material_to: Good::Grain,
        max_per_action: Some(2),
    };
    if !player.cost_substitutions.contains(&fence_rule) {
        player.cost_substitutions.push(fence_rule);
    }
    for rule in FlexibleCostSubstitutionRule::d088_millwright() {
        if rule.scope != FlexibleCostScope::FenceBuilding {
            register_flexible_cost_substitution(player, rule);
        }
    }
}

/// Register a [`FlexibleCostSubstitutionRule`] on `player`, deduplicating.
pub fn register_flexible_cost_substitution(
    player: &mut Player,
    rule: FlexibleCostSubstitutionRule,
) {
    if !player.flexible_cost_substitutions.contains(&rule) {
        player.flexible_cost_substitutions.push(rule);
    }
}

/// Resolve `base_costs` against `supply` using active [`FlexibleCostSubstitutionRule`]s
/// matching `scope`. Primary goods are paid first; shortfalls are covered by
/// matching substitution rules without double-spending resources already committed.
/// Returns the concrete `BTreeMap<Good, u32>` payment if affordable, else `None`.
pub fn resolve_flexible_cost(
    supply: &Supply,
    base_costs: &BTreeMap<Good, u32>,
    rules: &[FlexibleCostSubstitutionRule],
    scope: FlexibleCostScope,
) -> Option<BTreeMap<Good, u32>> {
    let mut remaining_supply = supply.clone();
    let mut actual_payment = BTreeMap::<Good, u32>::new();
    let mut shortfalls = BTreeMap::<Good, u32>::new();

    for (&good, &amount) in base_costs {
        if amount == 0 {
            continue;
        }
        let avail = remaining_supply.get(good);
        let primary = amount.min(avail);
        if primary > 0 {
            remaining_supply.set(good, avail - primary);
            *actual_payment.entry(good).or_default() += primary;
        }
        if amount > primary {
            shortfalls.insert(good, amount - primary);
        }
    }

    if shortfalls.is_empty() {
        return Some(actual_payment);
    }

    for rule in rules {
        if !rule.scope.matches(scope)
            || rule.from_units_covered_per_payment == 0
            || rule.to_units_per_payment == 0
        {
            continue;
        }
        let mut payments_left = rule.max_total_payments.unwrap_or(u32::MAX);
        for &from_good in &rule.from_goods {
            if payments_left == 0 {
                break;
            }
            let shortfall = shortfalls.get(&from_good).copied().unwrap_or(0);
            if shortfall == 0 {
                continue;
            }
            let coverable_units = shortfall.min(rule.max_from_units_per_good.unwrap_or(u32::MAX));
            if coverable_units == 0 {
                continue;
            }
            let needed_payments = coverable_units.div_ceil(rule.from_units_covered_per_payment);
            let avail_to = remaining_supply.get(rule.to_good);
            let affordable_payments = avail_to / rule.to_units_per_payment;
            let payments = needed_payments.min(payments_left).min(affordable_payments);
            if payments == 0 {
                continue;
            }
            let to_spent = payments.saturating_mul(rule.to_units_per_payment);
            let units_covered =
                coverable_units.min(payments.saturating_mul(rule.from_units_covered_per_payment));
            remaining_supply.set(rule.to_good, avail_to - to_spent);
            *actual_payment.entry(rule.to_good).or_default() += to_spent;
            payments_left -= payments;

            let new_shortfall = shortfall - units_covered;
            if new_shortfall == 0 {
                shortfalls.remove(&from_good);
            } else {
                shortfalls.insert(from_good, new_shortfall);
            }
        }
        if shortfalls.is_empty() {
            break;
        }
    }

    if shortfalls.is_empty() {
        Some(actual_payment)
    } else {
        None
    }
}

/// Pay `base_costs` from `player.supply` using [`resolve_flexible_cost`].
pub fn pay_flexible_cost(
    player: &mut Player,
    base_costs: &BTreeMap<Good, u32>,
    rules: &[FlexibleCostSubstitutionRule],
    scope: FlexibleCostScope,
) -> Result<BTreeMap<Good, u32>, String> {
    let resolved = resolve_flexible_cost(&player.supply, base_costs, rules, scope)
        .ok_or_else(|| "insufficient goods for flexible cost payment".to_string())?;
    for (&good, &amount) in &resolved {
        player.supply.pay(good, amount)?;
    }
    Ok(resolved)
}

// ============================================================================
// 4. Sow Yield Delta (`E017`), Multi-Cell Plow, Field-Gain & Cross-Player Hooks
// ============================================================================

/// Compute total crop tokens placed on a single sown field:
/// - Base: `3` for `Crop::Grain`, `2` for `Crop::Vegetable`.
/// - `extra_from_player`: `0` or `1` from `B115` (`extra_sow_crop_per_field`).
/// - `yield_delta`: signed per-field modifier (e.g. `-1` for `E017` Skimmer Plow
///   so Grain places 2 and Vegetable places 1).
///
/// Clamped to a minimum of `1` token.
pub fn sow_yield_per_field(crop: Crop, extra_from_player: u32, yield_delta: i32) -> u8 {
    let base: i32 = match crop {
        Crop::Grain => 3,
        Crop::Vegetable => 2,
    };
    let total = base
        .saturating_add(extra_from_player as i32)
        .saturating_add(yield_delta)
        .max(1);
    total.min(u8::MAX as i32) as u8
}

/// Sow `assignments` on `player`'s farm applying `yield_delta` (e.g. `-1` for
/// `E017` Skimmer Plow) in addition to `player.extra_sow_crop_per_field` (`B115`).
/// Validates atomically before mutating. Returns the number of fields sown.
pub fn sow_with_yield_delta(
    player: &mut Player,
    assignments: &[Plant],
    yield_delta: i32,
) -> Result<usize, String> {
    let mut preview = player.clone();
    let mut visited = BTreeSet::new();
    for a in assignments {
        if a.cell >= FARM_CELLS
            || !visited.insert(a.cell)
            || !matches!(
                preview.farm[a.cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        {
            return Err("invalid empty field".to_string());
        }
        if a.crop == Crop::Grain && preview.vegetable_only_fields.contains(&a.cell) {
            return Err("only vegetables may be planted on this field".to_string());
        }
        let good = match a.crop {
            Crop::Grain => Good::Grain,
            Crop::Vegetable => Good::Vegetable,
        };
        let extra = if a.extra && preview.extra_sow_crop_per_field > 0 {
            1
        } else {
            0
        };
        preview.supply.pay(good, 1 + extra)?;
        preview.farm[a.cell].tile = Tile::Field {
            crop: Some(a.crop),
            remaining: sow_yield_per_field(a.crop, extra, yield_delta),
        };
    }
    *player = preview;
    Ok(assignments.len())
}

/// Source path through which a field tile was placed on a player's farm
/// (covers all paths noted in Issue #787's PR #745 wiring audit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldGainSource {
    /// Standard Farmland / Cultivation plow action (including `E017` multi-plow).
    PlowAction,
    /// Card-triggered on-play or immediate plow (`A002`, `A020`, `B068`, `C017`).
    CardPlow,
    /// Round-start plow action (`RoundSpaceAction::Plow`, e.g. `A019`, `B020`).
    RoundSpacePlow,
    /// Action-less round-space field tile delivery (`RoundSpacePayload::FieldTile`,
    /// `is_plow = false`).
    RoundSpaceFieldDelivery,
}

impl FieldGainSource {
    pub const fn is_plow(self) -> bool {
        !matches!(self, Self::RoundSpaceFieldDelivery)
    }
}

/// Emitted for every newly placed field tile, carrying adjacency context
/// evaluated *before* the tile is placed (needed by `B159` Lieutenant General).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldGainEvent {
    pub gainer: usize,
    pub cell: usize,
    pub source: FieldGainSource,
    pub is_plow: bool,
    /// `true` iff `cell` was orthogonally adjacent to at least one pre-existing
    /// `Tile::Field` on `gainer`'s farm before this placement (always `false`
    /// for a player's very first field).
    pub adjacent_to_existing_field: bool,
    pub round: u8,
}

/// Returns `true` iff `cell` is orthogonally adjacent to at least one existing
/// `Tile::Field` on `player`'s farm.
pub fn is_adjacent_to_existing_field(player: &Player, cell: usize) -> bool {
    cell < FARM_CELLS
        && neighbors(cell)
            .iter()
            .any(|&j| matches!(player.farm[j].tile, Tile::Field { .. }))
}

fn collect_cell_clay(player: &mut Player, cell: usize) {
    if cell < FARM_CELLS && player.farm[cell].clay_tokens > 0 {
        let taken = player.farm[cell].clay_tokens;
        player.farm[cell].clay_tokens = 0;
        if player.played_cards.iter().any(|id| id == "A040") {
            player.supply.gain(Good::Food, taken * 2);
        } else {
            player.supply.gain(Good::Clay, taken);
        }
    }
}

fn place_single_field_with_event(
    player: &mut Player,
    cell: usize,
    require_adjacent: bool,
    source: FieldGainSource,
    round: u8,
) -> Result<FieldGainEvent, String> {
    if cell >= FARM_CELLS
        || !matches!(player.farm[cell].tile, Tile::Empty)
        || player.farm[cell].stable
    {
        return Err("field needs empty tile".to_string());
    }
    let adjacent_to_existing = is_adjacent_to_existing_field(player, cell);
    if require_adjacent && player.fields() > 0 && !adjacent_to_existing {
        return Err("field must touch existing field".to_string());
    }
    if future_site_locked(player, cell) {
        return Err("future building site locks this space".to_string());
    }
    // C037 Dwelling Mound: charge (or refuse) the mandatory per-tile food
    // cost at the same placement boundary as `engine::plow_at`. The preview
    // clone this runs on is discarded on error, so the charge is atomic.
    player.pay_field_tile_food_cost()?;
    player.farm[cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    collect_cell_clay(player, cell);
    Ok(FieldGainEvent {
        gainer: player.id,
        cell,
        source,
        is_plow: source.is_plow(),
        adjacent_to_existing_field: adjacent_to_existing,
        round,
    })
}

/// Atomically plow one or more chosen `cells` (supporting `E017` Skimmer Plow's
/// 2-cell plow choice) and return one [`FieldGainEvent`] per placed field.
/// Sequential adjacency is evaluated step-by-step on a preview clone so plowing
/// two adjacent cells when starting from 0 fields succeeds cleanly.
pub fn plow_cells_with_events(
    player: &mut Player,
    cells: &[usize],
    require_adjacent: bool,
    source: FieldGainSource,
    round: u8,
) -> Result<Vec<FieldGainEvent>, String> {
    let mut preview = player.clone();
    let mut events = Vec::with_capacity(cells.len());
    for &cell in cells {
        let ev =
            place_single_field_with_event(&mut preview, cell, require_adjacent, source, round)?;
        events.push(ev);
    }
    *player = preview;
    Ok(events)
}

/// Deterministic up-to-`max_fields` placement (covering `A020` `auto_plow_up_to_fields`,
/// `A019` `RoundSpaceAction::Plow`, and `RoundSpacePayload::FieldTile`) that emits
/// a [`FieldGainEvent`] for every placed field so downstream field-gain hooks never
/// miss a placement.
pub fn auto_plow_up_to_with_events(
    player: &mut Player,
    max_fields: u32,
    require_adjacent: bool,
    source: FieldGainSource,
    round: u8,
) -> Result<Vec<FieldGainEvent>, String> {
    let mut preview = player.clone();
    let mut events = Vec::new();
    let mut excluded = [false; FARM_CELLS];

    while (events.len() as u32) < max_fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            !excluded[i]
                && matches!(preview.farm[i].tile, Tile::Empty)
                && !preview.farm[i].stable
                && (!require_adjacent
                    || preview.fields() == 0
                    || is_adjacent_to_existing_field(&preview, i))
        }) else {
            break;
        };
        match place_single_field_with_event(&mut preview, cell, require_adjacent, source, round) {
            Ok(ev) => events.push(ev),
            Err(_) => excluded[cell] = true,
        }
    }

    *player = preview;
    Ok(events)
}

/// Cross-player field-gain trigger specification (e.g. `B159` Lieutenant
/// General: whenever another player places a new field tile adjacent to an
/// existing field, owner gets 1 food, or 1 grain in round 14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossPlayerFieldGainTrigger {
    pub source_card: String,
    pub require_adjacent_to_existing: bool,
    pub normal_good: Good,
    pub final_round_good: Option<Good>,
    pub amount: u32,
}

impl CrossPlayerFieldGainTrigger {
    /// `B159` 農家の大将 (Lieutenant General): 1 food (round 14: 1 grain) when
    /// another player places a field adjacent to an existing field.
    pub fn b159_lieutenant_general() -> Self {
        Self {
            source_card: "B159".to_string(),
            require_adjacent_to_existing: true,
            normal_good: Good::Food,
            final_round_good: Some(Good::Grain),
            amount: 1,
        }
    }
}

/// Evaluate cross-player field-gain triggers in clockwise seat order starting
/// after `event.gainer`. Returns `(owner_idx, good, amount)` rewards to grant.
pub fn collect_other_player_field_gain_rewards(
    player_count: usize,
    event: &FieldGainEvent,
    triggers: &[(usize, CrossPlayerFieldGainTrigger)],
) -> Vec<(usize, Good, u32)> {
    if player_count <= 1 {
        return Vec::new();
    }
    let mut rewards = Vec::new();
    for offset in 1..player_count {
        let seat = (event.gainer + offset) % player_count;
        for (owner, trigger) in triggers {
            if *owner != seat {
                continue;
            }
            if trigger.require_adjacent_to_existing && !event.adjacent_to_existing_field {
                continue;
            }
            let good = if event.round >= 14 {
                trigger.final_round_good.unwrap_or(trigger.normal_good)
            } else {
                trigger.normal_good
            };
            rewards.push((seat, good, trigger.amount));
        }
    }
    rewards
}

/// Only physical field tiles count. B068 uses a farm cell to implement a
/// vegetable-only card field; neither that cell nor virtual card fields are tiles.
fn field_tiles(player: &Player) -> [bool; FARM_CELLS] {
    std::array::from_fn(|i| {
        matches!(player.farm[i].tile, Tile::Field { .. })
            && !player.vegetable_only_fields.contains(&i)
    })
}

/// Resolve the actual delta at one transaction boundary, never in the speculative
/// plow planner. No observer state, duplicate log events or card-specific flags.
pub(crate) fn settle_field_gains(
    game: &mut crate::model::Game,
    before: &Player,
    source: FieldGainSource,
    chosen: &[usize],
) -> Result<(), String> {
    use crate::cards::{CardEffect, PassiveRule};
    let gainer = before.id;
    let round = game.public.round;
    let set = &game.card_set;
    let players = &game.public.players;
    let after = &players[gainer];
    if !set.enabled() || before.farm_fields() >= after.farm_fields() {
        return Ok(());
    }
    let mut existing = field_tiles(before);
    let final_tiles = field_tiles(after);
    let added: Vec<_> = (0..FARM_CELLS)
        .filter(|&i| final_tiles[i] && !existing[i])
        .collect();
    if added.is_empty() {
        return Ok(());
    }
    // Only a card in play before this placement can reward the gainer.
    // Use the same physical-tile events as the other players' listeners.
    let mut own_rewards = Vec::new();
    let mut rules = Vec::new();
    for owner in std::iter::once(before).chain(players.iter().filter(|p| p.id != gainer)) {
        for id in &owner.played_cards {
            let Some(card) = set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::Passive { rule } = effect else {
                    continue;
                };
                match rule {
                    PassiveRule::OwnFieldGain(rule) if owner.id == gainer => {
                        own_rewards.extend(
                            rule.per_field_rewards
                                .iter()
                                .map(|(&good, &n)| (gainer, good, n)),
                        );
                    }
                    PassiveRule::OtherFieldGain(rule) if owner.id != gainer => {
                        rules.push((owner.id, rule.clone()));
                    }
                    _ => {}
                }
            }
        }
    }
    let owns_e164 = before.played_cards.iter().any(|id| id.as_str() == "E164");
    if rules.is_empty() && own_rewards.is_empty() && !owns_e164 {
        return Ok(());
    }
    // For simultaneous automatic deliveries the same deterministic selector is
    // called once per delivered tile. Index order is not placement order.
    let order = if added.len() == 1 {
        added
    } else if !chosen.is_empty() {
        chosen.to_vec()
    } else {
        let mut copy = before.clone();
        let mut cells = Vec::with_capacity(added.len());
        for _ in &added {
            cells.extend(crate::engine::place_auto_fields(&mut copy, 1, true)?);
        }
        cells
    };
    let mut rewards = Vec::new();
    let mut e164_sheep = 0u32;
    for cell in order {
        if cell >= FARM_CELLS || existing[cell] || !final_tiles[cell] {
            return Err("invalid field placement sequence".into());
        }
        let event = FieldGainEvent {
            gainer,
            cell,
            round,
            source,
            is_plow: source.is_plow(),
            adjacent_to_existing_field: neighbors(cell).iter().any(|&i| existing[i]),
        };
        rewards.extend_from_slice(&own_rewards);
        if owns_e164 && event.is_plow {
            e164_sheep = e164_sheep.saturating_add(1);
        }
        rewards.extend(collect_other_player_field_gain_rewards(
            players.len(),
            &event,
            &rules,
        ));
        existing[cell] = true;
    }
    if existing != final_tiles {
        return Err("incomplete field placement sequence".into());
    }
    if e164_sheep > 0 {
        let player = &mut game.public.players[gainer];
        let plan = crate::card_events::auto_animal_plan(player, Animal::Sheep, e164_sheep);
        crate::engine::place_animals(player, &plan, e164_sheep, &game.card_set.definitions)?;
        crate::card_events::award_animal_acquisition_bonuses(&game.card_set, player)?;
    }
    for (owner, good, amount) in rewards {
        let player = &mut game.public.players[owner];
        let before_family = player.family;
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
        if good == Good::Grain {
            crate::card_events::settle_grain_receipt(
                player,
                &mut game.public.card_accumulations,
                &mut game.public.card_uses_game,
                round,
                amount,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
            if game.public.players[owner].family != before_family {
                crate::card_events::settle_family_growth(game, owner, before_family)?;
            }
        }
    }
    Ok(())
}

/// Optional cross-player resource-grant-for-bonus-points offer (e.g. `A132`
/// Publican on `before_sow` and `A154` Paymaster on food accumulation space
/// use: give 1 grain from owner's supply to the acting player for +1 bonus point).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossPlayerResourceGrantOffer {
    pub owner: usize,
    pub recipient: usize,
    pub source_card: String,
    pub give_good: Good,
    pub give_amount: u32,
    pub bonus_points: i32,
}

/// Returns `true` if `owner` has enough `offer.give_good` in `supply` to accept.
pub fn can_accept_resource_grant_for_points(
    owner: &Player,
    offer: &CrossPlayerResourceGrantOffer,
) -> bool {
    owner.supply.get(offer.give_good) >= offer.give_amount
}

/// Atomically execute an accepted [`CrossPlayerResourceGrantOffer`]: transfer
/// `give_amount` of `give_good` from `players[owner]` to `players[recipient]`
/// and award `bonus_points` to `players[owner].bonus_points`.
pub fn execute_resource_grant_for_points(
    players: &mut [Player],
    offer: &CrossPlayerResourceGrantOffer,
) -> Result<(), String> {
    if offer.owner == offer.recipient {
        return Err("cross-player grant cannot target self".to_string());
    }
    if offer.owner >= players.len() || offer.recipient >= players.len() {
        return Err("player index out of bounds".to_string());
    }
    if !can_accept_resource_grant_for_points(&players[offer.owner], offer) {
        return Err("owner lacks required resource for grant".to_string());
    }
    players[offer.owner]
        .supply
        .pay(offer.give_good, offer.give_amount)?;
    players[offer.recipient]
        .supply
        .gain(offer.give_good, offer.give_amount);
    players[offer.owner].bonus_points += offer.bonus_points;
    Ok(())
}

/// Collect clockwise-ordered `A132` (Publican) `before_sow` wheat-grant offers
/// for other players when `unconstrained_sow` is `true` and the owner has at
/// least 1 grain in supply.
pub fn collect_before_sow_grant_offers(
    players: &[Player],
    sower: usize,
    unconstrained_sow: bool,
    publican_owners: &[(usize, String)],
) -> Vec<CrossPlayerResourceGrantOffer> {
    if !unconstrained_sow || players.len() <= 1 {
        return Vec::new();
    }
    let mut offers = Vec::new();
    for offset in 1..players.len() {
        let seat = (sower + offset) % players.len();
        for (owner, card_id) in publican_owners {
            if *owner != seat {
                continue;
            }
            if players[seat].supply.get(Good::Grain) >= 1 {
                offers.push(CrossPlayerResourceGrantOffer {
                    owner: seat,
                    recipient: sower,
                    source_card: card_id.clone(),
                    give_good: Good::Grain,
                    give_amount: 1,
                    bonus_points: 1,
                });
            }
        }
    }
    offers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alt_action_access::{
        register_occupation_cost_substitution, OccupationCostSubstitution,
    };
    use crate::model::{CostSubstitutionRule, Pasture};

    fn empty_accum() -> BTreeMap<Space, u32> {
        BTreeMap::new()
    }

    // ---- Pillar 1: before_pay_occupation_cost (D049 / D152) ----

    #[test]
    fn d049_bookshelf_allows_occupation_from_zero_food_and_nets_surplus() {
        let mut p = Player::new(0, 0);
        register_before_pay_occupation_rule(&mut p, BeforePayOccupationCostRule::d049_bookshelf());

        assert_eq!(effective_food_before_occupation_cost(&p, "A085"), 3);
        let mut accum = empty_accum();
        assert!(can_afford_occupation_fee(&p, &accum, 2, "A085"));

        let plan = execute_occupation_payment(&mut p, &mut accum, 2, "A085", false)
            .expect("D049 grants 3 food before 2-food fee");
        assert_eq!(plan.before_food_gained, 3);
        assert_eq!(plan.supply_food_paid, 2);
        assert_eq!(p.supply.food, 1);
    }

    #[test]
    fn d152_patron_does_not_trigger_on_self_play_but_triggers_on_subsequent_occ() {
        let mut p = Player::new(0, 0);
        register_before_pay_occupation_rule(&mut p, BeforePayOccupationCostRule::d152_patron());

        assert_eq!(effective_food_before_occupation_cost(&p, "D152"), 0);
        assert!(!can_afford_occupation_fee(&p, &empty_accum(), 1, "D152"));

        assert_eq!(effective_food_before_occupation_cost(&p, "B101"), 2);
        let gained = apply_before_pay_occupation_cost(&mut p, "B101");
        assert_eq!(gained, 2);
        assert_eq!(p.supply.food, 2);
    }

    // ---- Pillar 2: B155 Art Teacher + A028 + E060 unified occupation payment ----

    #[test]
    fn b155_art_teacher_pays_occupation_fee_from_traveling_players_accumulation() {
        let mut p = Player::new(0, 0);
        register_board_space_occupation_payment(
            &mut p,
            BoardSpaceOccupationPaymentRule::b155_art_teacher(),
        );
        let mut accum = BTreeMap::new();
        accum.insert(Space::TravelingPlayers, 3);

        assert!(can_afford_occupation_fee(&p, &accum, 2, "A090"));
        let plan = execute_occupation_payment(&mut p, &mut accum, 2, "A090", true)
            .expect("B155 pays from TravelingPlayers");
        assert_eq!(
            plan.board_space_food_paid,
            vec![(Space::TravelingPlayers, 2)]
        );
        assert_eq!(plan.supply_food_paid, 0);
        assert_eq!(accum[&Space::TravelingPlayers], 1);
    }

    #[test]
    fn unified_occupation_payment_supports_a028_wood_and_e060_building_resource() {
        // A028 Forest School: wood substitutes 1-for-1 for occupation food.
        let mut p1 = Player::new(0, 0);
        p1.supply.wood = 2;
        p1.cost_substitutions.push(CostSubstitutionRule {
            scope: CostSubstitutionScope::OccupationCost,
            material_from: Good::Food,
            material_to: Good::Wood,
            max_per_action: None,
        });
        let mut accum = empty_accum();
        let plan1 = execute_occupation_payment(&mut p1, &mut accum, 2, "A091", false)
            .expect("A028 wood pays 2-food fee");
        assert_eq!(plan1.substitute_goods_paid.get(&Good::Wood), Some(&2));
        assert_eq!(p1.supply.wood, 0);

        // E060 Working Gloves: 1 clay covers 2-food fee.
        let mut p2 = Player::new(1, 0);
        p2.supply.clay = 1;
        register_occupation_cost_substitution(
            &mut p2,
            OccupationCostSubstitution::e060_working_gloves(),
        );
        let plan2 = execute_occupation_payment(&mut p2, &mut accum, 2, "A092", false)
            .expect("E060 1 clay covers 2-food fee");
        assert_eq!(plan2.substitute_goods_paid.get(&Good::Clay), Some(&1));
        assert_eq!(p2.supply.clay, 0);
    }

    // ---- Pillar 3: D082 animal cost + space-scoped discounts + flexible subs ----

    #[test]
    fn d082_animal_play_cost_supports_return_or_cook_with_hearth_and_rejects_cook_without_oven() {
        let cost = AnimalPlayCost::d082_hunting_trophy();
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![1],
            animal: Some(Animal::Boar),
            quantity: 2,
        });

        // No cooking improvement: return works, cook is rejected.
        assert!(can_pay_animal_play_cost(
            &p,
            &cost,
            AnimalPaymentMode::ReturnToSupply
        ));
        assert!(!can_pay_animal_play_cost(
            &p,
            &cost,
            AnimalPaymentMode::Cook
        ));

        // Return 1 boar.
        let gained = pay_animal_play_cost(&mut p, &cost, AnimalPaymentMode::ReturnToSupply)
            .expect("return boar succeeds");
        assert_eq!(gained, 0);
        assert_eq!(p.animal_count(Animal::Boar), 1);

        // Add Hearth4 -> cooking boar yields 3 food.
        p.improvements.push(Improvement::Hearth4);
        assert!(can_pay_animal_play_cost(&p, &cost, AnimalPaymentMode::Cook));
        let cooked_food =
            pay_animal_play_cost(&mut p, &cost, AnimalPaymentMode::Cook).expect("cook boar");
        assert_eq!(cooked_food, 3);
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.animal_count(Animal::Boar), 0);
        // Pasture geometry stays intact even when emptied.
        assert_eq!(p.pastures.len(), 1);
        assert_eq!(p.pastures[0].animal, None);
    }

    #[test]
    fn d082_space_scoped_discounts_apply_only_on_matching_redevelopment_space() {
        let rules = SpaceScopedDiscountRule::d082_hunting_trophy();

        // Improvement cost: Clay 2, Stone 2.
        let imp_cost = BTreeMap::from([(Good::Clay, 2), (Good::Stone, 2)]);
        let on_house = apply_space_scoped_discounts(
            &imp_cost,
            &rules,
            Some(Space::HouseRedevelopment),
            DiscountTarget::ImprovementCost,
        );
        assert_eq!(on_house.get(&Good::Clay), Some(&1));
        assert_eq!(on_house.get(&Good::Stone), Some(&2));

        // On MajorImprovement space, D082 does NOT apply.
        let on_major = apply_space_scoped_discounts(
            &imp_cost,
            &rules,
            Some(Space::MajorImprovement),
            DiscountTarget::ImprovementCost,
        );
        assert_eq!(on_major, imp_cost);

        // Fence cost: 5 wood on FarmRedevelopment -> reduced by 3 wood to 2.
        let fence_cost = BTreeMap::from([(Good::Wood, 5)]);
        let on_farm = apply_space_scoped_discounts(
            &fence_cost,
            &rules,
            Some(Space::FarmRedevelopment),
            DiscountTarget::FenceBuilding,
        );
        assert_eq!(on_farm.get(&Good::Wood), Some(&2));
    }

    #[test]
    fn b145_d095_d088_d117_flexible_cost_substitutions_resolve_accurately() {
        // B145 Brushwood Collector: 1 wood replaces 2 reed on room building.
        let mut p_b145 = Player::new(0, 0);
        p_b145.supply.wood = 6; // 5 for room + 1 to replace 2 reed
        let room_cost = BTreeMap::from([(Good::Wood, 5), (Good::Reed, 2)]);
        let paid = pay_flexible_cost(
            &mut p_b145,
            &room_cost,
            &FlexibleCostSubstitutionRule::b145_brushwood_collector(),
            FlexibleCostScope::RoomBuilding,
        )
        .expect("B145 pays 5+1 wood for wooden room");
        assert_eq!(paid.get(&Good::Wood), Some(&6));
        assert_eq!(p_b145.supply.wood, 0);

        // D095 Site Manager: up to 1 of each building resource paid with 1 food.
        let mut p_d095 = Player::new(1, 2);
        p_d095.supply.wood = 1;
        p_d095.supply.stone = 1;
        // Joinery costs Wood 2, Stone 2 -> shortfall 1 wood + 1 stone -> 2 food covers both.
        let joinery_cost = BTreeMap::from([(Good::Wood, 2), (Good::Stone, 2)]);
        let paid_d095 = pay_flexible_cost(
            &mut p_d095,
            &joinery_cost,
            &[FlexibleCostSubstitutionRule::d095_site_manager()],
            FlexibleCostScope::MajorImprovement,
        )
        .expect("D095 covers 1 wood + 1 stone with 2 food");
        assert_eq!(paid_d095.get(&Good::Food), Some(&2));
        assert_eq!(p_d095.supply.food, 0);

        // D095 cannot cover 2 units of the SAME resource (max 1 per good).
        let mut p_d095_fail = Player::new(2, 2);
        let clay2 = BTreeMap::from([(Good::Clay, 2)]);
        assert!(resolve_flexible_cost(
            &p_d095_fail.supply,
            &clay2,
            &[FlexibleCostSubstitutionRule::d095_site_manager()],
            FlexibleCostScope::MajorImprovement,
        )
        .is_none());
        p_d095_fail.supply.clay = 1;
        assert!(resolve_flexible_cost(
            &p_d095_fail.supply,
            &clay2,
            &[FlexibleCostSubstitutionRule::d095_site_manager()],
            FlexibleCostScope::MajorImprovement,
        )
        .is_some());

        // D088 Millwright: 2 grain covers 2 wood on fence building.
        let mut p_d088 = Player::new(3, 0);
        p_d088.supply.wood = 2;
        p_d088.supply.grain = 2;
        let fences4 = BTreeMap::from([(Good::Wood, 4)]);
        let paid_d088 = pay_flexible_cost(
            &mut p_d088,
            &fences4,
            &FlexibleCostSubstitutionRule::d088_millwright(),
            FlexibleCostScope::FenceBuilding,
        )
        .expect("D088 covers 2 wood with 2 grain");
        assert_eq!(paid_d088.get(&Good::Grain), Some(&2));

        // D117 Wood Expert: 1 food covers up to 2 wood on any improvement.
        let mut p_d117 = Player::new(4, 1);
        let wood2 = BTreeMap::from([(Good::Wood, 2)]);
        let paid_d117 = pay_flexible_cost(
            &mut p_d117,
            &wood2,
            &[FlexibleCostSubstitutionRule::d117_wood_expert()],
            FlexibleCostScope::MinorImprovement,
        )
        .expect("D117 covers 2 wood with 1 food");
        assert_eq!(paid_d117.get(&Good::Food), Some(&1));
    }

    // ---- Pillar 4: E017 sow yield delta & multi-plow, B159, A132/A154 ----

    #[test]
    fn e017_sow_yield_delta_reduces_grain_to_2_and_vegetable_to_1_and_engine_sow_respects_it() {
        assert_eq!(sow_yield_per_field(Crop::Grain, 0, -1), 2);
        assert_eq!(sow_yield_per_field(Crop::Vegetable, 0, -1), 1);
        // Combined with B115 (+1 extra) and E017 (-1 delta) => net base.
        assert_eq!(sow_yield_per_field(Crop::Grain, 1, -1), 3);

        let mut p = Player::new(0, 0);
        p.sow_yield_delta = -1;
        p.supply.grain = 2;
        p.supply.vegetable = 1;
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        crate::engine::sow(
            &mut p,
            &[
                Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: 2,
                    crop: Crop::Vegetable,
                    extra: false,
                },
            ],
        )
        .expect("engine::sow succeeds with E017 yield delta");

        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );

        let sown = sow_with_yield_delta(
            &mut p,
            &[Plant {
                cell: 3,
                crop: Crop::Grain,
                extra: false,
            }],
            -1,
        )
        .expect("sow_with_yield_delta succeeds");
        assert_eq!(sown, 1);
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }

    #[test]
    fn e017_multi_plow_and_b159_lieutenant_general_adjacency_and_round14_grain() {
        let mut p = Player::new(0, 0);
        // First field (cell 1) is NOT adjacent to an existing field; second
        // field (cell 2) IS adjacent to cell 1.
        let events = plow_cells_with_events(&mut p, &[1, 2], true, FieldGainSource::PlowAction, 5)
            .expect("plowing 2 adjacent cells from empty farm succeeds");
        assert_eq!(events.len(), 2);
        assert!(!events[0].adjacent_to_existing_field);
        assert!(events[1].adjacent_to_existing_field);
        assert!(events[0].is_plow);

        let triggers = vec![(1, CrossPlayerFieldGainTrigger::b159_lieutenant_general())];
        // First field does NOT trigger B159.
        assert!(collect_other_player_field_gain_rewards(3, &events[0], &triggers).is_empty());
        // Second field (adjacent) triggers B159 for 1 food in round 5.
        assert_eq!(
            collect_other_player_field_gain_rewards(3, &events[1], &triggers),
            vec![(1, Good::Food, 1)]
        );

        // In round 14, B159 awards 1 grain instead of 1 food.
        let r14_events = auto_plow_up_to_with_events(
            &mut p,
            1,
            true,
            FieldGainSource::RoundSpaceFieldDelivery,
            14,
        )
        .expect("round-space field delivery succeeds");
        assert_eq!(r14_events.len(), 1);
        assert!(!r14_events[0].is_plow);
        assert!(r14_events[0].adjacent_to_existing_field);
        assert_eq!(
            collect_other_player_field_gain_rewards(3, &r14_events[0], &triggers),
            vec![(1, Good::Grain, 1)]
        );
    }

    #[test]
    fn a132_publican_before_sow_grant_transfers_grain_and_awards_bonus_point() {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[2].supply.grain = 2;

        // Constrained sow does not trigger A132.
        assert!(
            collect_before_sow_grant_offers(&players, 0, false, &[(2, "A132".to_string())])
                .is_empty()
        );

        let offers = collect_before_sow_grant_offers(&players, 0, true, &[(2, "A132".to_string())]);
        assert_eq!(offers.len(), 1);
        execute_resource_grant_for_points(&mut players, &offers[0])
            .expect("A132 grain transfer succeeds");
        assert_eq!(players[2].supply.grain, 1);
        assert_eq!(players[0].supply.grain, 1);
        assert_eq!(players[2].bonus_points, 1);
    }

    #[test]
    fn player_default_serialization_omits_new_fields_for_v5_hash_compatibility() {
        let p = Player::new(0, 2);
        let val = serde_json::to_value(&p).expect("serialize default player");
        let obj = val.as_object().expect("player serializes as JSON object");
        for key in [
            "before_pay_occupation_rules",
            "board_space_occ_payment_rules",
            "space_scoped_discounts",
            "flexible_cost_substitutions",
            "sow_yield_delta",
        ] {
            assert!(
                !obj.contains_key(key),
                "default Player must omit '{key}' to preserve LOG_VERSION=5 state_hash"
            );
        }
    }
}
