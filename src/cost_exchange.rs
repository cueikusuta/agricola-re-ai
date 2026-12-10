//! Unified cost, substitution, discount, multi-rate exchange, and cooking/baking engine.
//!
//! Covers vocabulary categories V08 (extended play costs: OR costs, dynamic costs,
//! non-resource payments) and V04 (discounts, cost substitution, multi-rate / variable-rate
//! exchanges, cooking & baking extensions) through a single payment/conversion model.

use crate::model::{Animal, Good, Improvement, Player, HARVEST_ROUNDS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Dynamic quantity source evaluated against the current game/player state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantitySource {
    FamilyCount,
    RemainingHarvests,
    RoomCount,
    CurrentRound,
    CompletedHarvests,
    /// Number of grain harvested during the current harvest field phase (D113).
    HarvestedGrainCount,
}

/// Quantity expression shared by both dynamic play costs (V08) and exchange caps (V04).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityExpr {
    Fixed(u32),
    Source(QuantitySource),
    Per { source: QuantitySource, factor: u32 },
}

impl QuantityExpr {
    pub fn eval(&self, ctx: &CostEvalContext) -> u32 {
        match *self {
            QuantityExpr::Fixed(n) => n,
            QuantityExpr::Source(src) => ctx.eval_source(src),
            QuantityExpr::Per { source, factor } => ctx.eval_source(source).saturating_mul(factor),
        }
    }
}

/// Evaluation snapshot for dynamic costs and exchange caps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostEvalContext {
    pub round: u8,
    pub family: u8,
    pub rooms: usize,
    pub remaining_harvests: u32,
    pub completed_harvests: u32,
    pub harvested_grain_count: u32,
}

impl CostEvalContext {
    pub fn from_player_and_round(player: &Player, round: u8) -> Self {
        let completed_harvests = HARVEST_ROUNDS.iter().filter(|&&hr| hr < round).count() as u32;
        let remaining_harvests = HARVEST_ROUNDS.iter().filter(|&&hr| hr >= round).count() as u32;
        Self {
            round,
            family: player.family,
            rooms: player.rooms(),
            remaining_harvests,
            completed_harvests,
            harvested_grain_count: 0,
        }
    }

    pub fn eval_source(&self, src: QuantitySource) -> u32 {
        match src {
            QuantitySource::FamilyCount => u32::from(self.family),
            QuantitySource::RemainingHarvests => self.remaining_harvests,
            QuantitySource::RoomCount => self.rooms as u32,
            QuantitySource::CurrentRound => u32::from(self.round),
            QuantitySource::CompletedHarvests => self.completed_harvests,
            QuantitySource::HarvestedGrainCount => self.harvested_grain_count,
        }
    }
}

/// Atomic payment unit shared by card play costs and exchange inputs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentItem {
    Good { good: Good, amount: QuantityExpr },
    Animal { animal: Animal, amount: u32 },
    ReturnImprovement { options: Vec<Improvement> },
    ReturnStable { amount: u32 },
    SpendFence { amount: u32 },
    ReturnOrCookAnimal { animal: Animal, amount: u32 },
}

impl PaymentItem {
    pub fn fixed_good(good: Good, amount: u32) -> Self {
        Self::Good {
            good,
            amount: QuantityExpr::Fixed(amount),
        }
    }

    pub fn dynamic_good(good: Good, amount: QuantityExpr) -> Self {
        Self::Good { good, amount }
    }
}

/// Round-band entry for round-dependent dynamic costs (e.g. A020 Double-Turn Plow).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoundCostBand {
    pub min_round: u8,
    pub max_round: u8,
    pub cost: CostExpr,
}

/// Unified cost expression supporting AND, OR, dynamic quantities, round bands,
/// and non-resource payments.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostExpr {
    Item(PaymentItem),
    AllOf(Vec<CostExpr>),
    OneOf(Vec<CostExpr>),
    ByRound(Vec<RoundCostBand>),
}

impl CostExpr {
    pub fn from_legacy_goods(goods: &[(Good, u32)]) -> Self {
        Self::AllOf(
            goods
                .iter()
                .map(|&(good, amount)| Self::Item(PaymentItem::fixed_good(good, amount)))
                .collect(),
        )
    }

    pub fn fixed_goods(goods: &[(Good, u32)]) -> Self {
        Self::from_legacy_goods(goods)
    }

    pub fn one_of(options: Vec<CostExpr>) -> Self {
        Self::OneOf(options)
    }

    pub fn all_of(parts: Vec<CostExpr>) -> Self {
        Self::AllOf(parts)
    }

    pub fn animal(animal: Animal, amount: u32) -> Self {
        Self::Item(PaymentItem::Animal { animal, amount })
    }

    pub fn return_improvement(options: Vec<Improvement>) -> Self {
        Self::Item(PaymentItem::ReturnImprovement { options })
    }

    pub fn return_stable(amount: u32) -> Self {
        Self::Item(PaymentItem::ReturnStable { amount })
    }

    pub fn spend_fence(amount: u32) -> Self {
        Self::Item(PaymentItem::SpendFence { amount })
    }

    pub fn by_round(bands: Vec<RoundCostBand>) -> Self {
        Self::ByRound(bands)
    }

    /// Returns true if this cost expression can expand into more than one payment choice
    /// (e.g. contains a `OneOf` with >= 2 branches).
    pub fn has_choice(&self) -> bool {
        match self {
            CostExpr::Item(_) => false,
            CostExpr::OneOf(opts) => opts.len() > 1 || opts.iter().any(Self::has_choice),
            CostExpr::AllOf(parts) => parts.iter().any(Self::has_choice),
            CostExpr::ByRound(bands) => bands.iter().any(|b| b.cost.has_choice()),
        }
    }

    /// Flatten this `CostExpr` into concrete payment options for the given context.
    /// Returns an empty vector if the card is unplayable in this context (e.g. outside
    /// every `ByRound` band).
    pub fn resolve_options(&self, ctx: &CostEvalContext) -> Vec<ResolvedCostOption> {
        let mut raw = self.resolve_raw(ctx);
        for (idx, opt) in raw.iter_mut().enumerate() {
            opt.option_index = idx;
        }
        raw
    }

    fn resolve_raw(&self, ctx: &CostEvalContext) -> Vec<ResolvedCostOption> {
        match self {
            CostExpr::Item(item) => {
                let mut opt = ResolvedCostOption::default();
                opt.add_item(item, ctx);
                vec![opt]
            }
            CostExpr::AllOf(parts) => {
                let mut acc = vec![ResolvedCostOption::default()];
                for part in parts {
                    let sub = part.resolve_raw(ctx);
                    if sub.is_empty() {
                        return Vec::new();
                    }
                    let mut next = Vec::with_capacity(acc.len().saturating_mul(sub.len()));
                    for base in &acc {
                        for rhs in &sub {
                            let mut merged = base.clone();
                            merged.merge_from(rhs);
                            next.push(merged);
                        }
                    }
                    acc = next;
                }
                acc
            }
            CostExpr::OneOf(options) => {
                let mut out = Vec::new();
                for opt in options {
                    out.extend(opt.resolve_raw(ctx));
                }
                out
            }
            CostExpr::ByRound(bands) => {
                for band in bands {
                    if ctx.round >= band.min_round && ctx.round <= band.max_round {
                        return band.cost.resolve_raw(ctx);
                    }
                }
                Vec::new()
            }
        }
    }
}

/// One concrete, flattened payment option produced from a [`CostExpr`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedCostOption {
    pub option_index: usize,
    pub goods: BTreeMap<Good, u32>,
    pub animals: BTreeMap<Animal, u32>,
    pub return_improvements: Vec<Vec<Improvement>>,
    pub return_stables: u32,
    pub spend_fences: u32,
    pub return_or_cook_animals: BTreeMap<Animal, u32>,
}

impl ResolvedCostOption {
    pub fn add_item(&mut self, item: &PaymentItem, ctx: &CostEvalContext) {
        match item {
            PaymentItem::Good { good, amount } => {
                let qty = amount.eval(ctx);
                if qty > 0 {
                    *self.goods.entry(*good).or_default() += qty;
                }
            }
            PaymentItem::Animal { animal, amount } => {
                if *amount > 0 {
                    *self.animals.entry(*animal).or_default() += *amount;
                }
            }
            PaymentItem::ReturnImprovement { options } => {
                self.return_improvements.push(options.clone());
            }
            PaymentItem::ReturnStable { amount } => {
                self.return_stables = self.return_stables.saturating_add(*amount);
            }
            PaymentItem::SpendFence { amount } => {
                self.spend_fences = self.spend_fences.saturating_add(*amount);
            }
            PaymentItem::ReturnOrCookAnimal { animal, amount } => {
                if *amount > 0 {
                    *self.return_or_cook_animals.entry(*animal).or_default() += *amount;
                }
            }
        }
    }

    pub fn merge_from(&mut self, other: &ResolvedCostOption) {
        for (&good, &qty) in &other.goods {
            *self.goods.entry(good).or_default() += qty;
        }
        for (&animal, &qty) in &other.animals {
            *self.animals.entry(animal).or_default() += qty;
        }
        self.return_improvements
            .extend(other.return_improvements.iter().cloned());
        self.return_stables = self.return_stables.saturating_add(other.return_stables);
        self.spend_fences = self.spend_fences.saturating_add(other.spend_fences);
        for (&animal, &qty) in &other.return_or_cook_animals {
            *self.return_or_cook_animals.entry(animal).or_default() += qty;
        }
    }
}

/// Scope for cost discounts, overrides, and material substitutions (V04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostScope {
    MinorImprovement,
    MajorImprovement,
    AnyImprovement,
    Fence,
    Stable,
    Room,
    Renovation,
    FenceStableRoomRenovation,
    FarmExpansionAndImprovements,
    BrickRenovation,
    BrickRoom,
    OccupationCost,
}

impl CostScope {
    pub fn applies_to(self, target: CostScope) -> bool {
        if self == target {
            return true;
        }
        match self {
            CostScope::AnyImprovement => matches!(
                target,
                CostScope::MinorImprovement | CostScope::MajorImprovement
            ),
            CostScope::FenceStableRoomRenovation => matches!(
                target,
                CostScope::Fence
                    | CostScope::Stable
                    | CostScope::Room
                    | CostScope::Renovation
                    | CostScope::BrickRenovation
                    | CostScope::BrickRoom
            ),
            CostScope::FarmExpansionAndImprovements => matches!(
                target,
                CostScope::Room
                    | CostScope::Stable
                    | CostScope::BrickRoom
                    | CostScope::MinorImprovement
                    | CostScope::MajorImprovement
                    | CostScope::AnyImprovement
            ),
            CostScope::Renovation => matches!(target, CostScope::BrickRenovation),
            CostScope::Room => matches!(target, CostScope::BrickRoom),
            _ => false,
        }
    }
}

/// Material substitution rule (e.g. D088 Millwright: up to 2 building resources -> 1 grain each).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubstituteRule {
    pub scope: CostScope,
    pub from_goods: Vec<Good>,
    pub to_good: Good,
    pub ratio_from: u32,
    pub ratio_to: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_per_good_type: Option<u32>,
    #[serde(default)]
    pub once_per_build: bool,
}

/// Cost discount rule (V04).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DiscountRule {
    pub scope: CostScope,
    pub good: Good,
    pub amount: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_paid: Option<(Good, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub non_stacking_with: Vec<String>,
}

/// Fixed cost override rule (V04, e.g. D121 Plasterer).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CostOverrideRule {
    pub scope: CostScope,
    pub cost: CostExpr,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub non_stacking_with: Vec<String>,
}

/// Unified modifier applied to costs across construction, renovation, and card play.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostModifier {
    Discount(DiscountRule),
    Substitute(SubstituteRule),
    Override(CostOverrideRule),
}

/// Explicit substitution plan: each entry replaces `units * ratio_from` of `from_good`
/// with `units * ratio_to` of `to_good`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstitutionPlan {
    pub entries: Vec<(Good, Good, u32)>,
}

/// Output item of an exchange or conversion.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GainItem {
    Good { good: Good, amount: u32 },
    Animal { animal: Animal, amount: u32 },
    Points(i32),
}

/// Single conversion rate row in a [`RateTable`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RateEntry {
    pub give: PaymentItem,
    pub receive: Vec<GainItem>,
    #[serde(default)]
    pub points: i32,
}

/// Special rate applied to the final unit (e.g. D113 Food Merchant: last grain -> 2 food for 1 veg).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LastUnitOverride {
    pub rate_index: usize,
    pub override_give: PaymentItem,
    pub override_receive: Vec<GainItem>,
}

/// Multi-rate / variable-rate exchange table (V04: E106, D113, B032, D119, D125, D137).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RateTable {
    pub rates: Vec<RateEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_cap: Option<QuantityExpr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_distinct_types: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_unit_override: Option<LastUnitOverride>,
}

/// Result summary of executing a [`RateTable`] exchange.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExchangeOutcome {
    pub total_units: u32,
    pub goods_gained: BTreeMap<Good, u32>,
    pub animals_gained: BTreeMap<Animal, u32>,
    pub points_gained: i32,
}

/// Cooking and baking extensions (V04: C062, A060, D056, D059, E063, E064).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookingBakingModifier {
    /// C062 Cooking Hearth Extension: once per harvest per owned cooking improvement,
    /// double the food yielded by cooking 1 animal or 1 vegetable.
    CookingDoubleOncePerImprovement {
        applicable_animals: bool,
        applicable_vegetable: bool,
    },
    /// Override/add cooking rates and optionally exclude certain animals (e.g. A060 excludes boar).
    CookingRateOverride {
        vegetable: Option<u32>,
        sheep: Option<u32>,
        boar: Option<u32>,
        cattle: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        exclude_animals: Vec<Animal>,
    },
    /// Override/add bread-baking conversion (e.g. E063 Iron Oven: 1 grain -> 6 food).
    BakeRateOverride {
        max_grain_per_action: Option<u32>,
        food_per_grain: u32,
    },
}

// ---------------------------------------------------------------------------
// Non-resource payment helpers (animals, stables, fences, improvements)
// ---------------------------------------------------------------------------

/// Count total animals of `species` currently held by `player` across pastures, pet, and stables.
pub fn count_player_animals(player: &Player, species: Animal) -> u32 {
    let pasture_count: u32 = player
        .pastures
        .iter()
        .filter(|p| p.animal == Some(species))
        .map(|p| p.quantity)
        .sum();
    let pet_count = u32::from(player.pet == Some(species));
    let stable_count = player
        .farm
        .iter()
        .filter(|c| c.stable_animal == Some(species))
        .count() as u32;
    pasture_count + pet_count + stable_count
}

/// Remove `amount` animals of `species` from `player`'s farm deterministically
/// (pastures -> pet -> unfenced stables). Fails if the player has fewer than `amount`.
pub fn remove_player_animals(
    player: &mut Player,
    species: Animal,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    if count_player_animals(player, species) < amount {
        return Err(format!("not enough {species:?} to pay cost"));
    }
    let mut left = amount;
    for pasture in &mut player.pastures {
        if left == 0 {
            break;
        }
        if pasture.animal == Some(species) && pasture.quantity > 0 {
            let take = left.min(pasture.quantity);
            pasture.quantity -= take;
            left -= take;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }
    if left > 0 && player.pet == Some(species) {
        player.pet = None;
        left -= 1;
    }
    for cell in &mut player.farm {
        if left == 0 {
            break;
        }
        if cell.stable_animal == Some(species) {
            cell.stable_animal = None;
            left -= 1;
        }
    }
    debug_assert_eq!(left, 0);
    Ok(())
}

/// Count built stables on the player's farm that can be returned to supply.
pub fn count_built_stables(player: &Player) -> u32 {
    player.farm.iter().filter(|c| c.stable).count() as u32
}

/// Remove `amount` built stables from the player's farm (preferring empty stables first).
pub fn return_built_stables(player: &mut Player, amount: u32) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    if count_built_stables(player) < amount {
        return Err("not enough built stables to return".into());
    }
    let mut left = amount;
    for cell in &mut player.farm {
        if left == 0 {
            break;
        }
        if cell.stable && cell.stable_animal.is_none() {
            cell.stable = false;
            left -= 1;
        }
    }
    for cell in &mut player.farm {
        if left == 0 {
            break;
        }
        if cell.stable {
            cell.stable = false;
            cell.stable_animal = None;
            left -= 1;
        }
    }
    Ok(())
}

/// Remaining fences in the player's personal supply (15 total minus built and spent).
pub fn remaining_supply_fences(player: &Player) -> u32 {
    15u32
        .saturating_sub(player.fences.len() as u32)
        .saturating_sub(u32::from(player.spent_fences))
}

/// Spend `amount` fences from the player's personal supply (e.g. C054).
pub fn spend_supply_fences(player: &mut Player, amount: u32) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    if remaining_supply_fences(player) < amount {
        return Err("not enough fences in personal supply".into());
    }
    player.spent_fences = player
        .spent_fences
        .checked_add(amount as u8)
        .ok_or("spent_fences overflow")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Unified cost evaluation, modifier application, and payment execution
// ---------------------------------------------------------------------------

/// Compute the discounted goods cost for `scope` using `player.cost_modifiers`
/// and legacy discount fields on `Player`.
pub fn apply_discounts(
    base: &BTreeMap<Good, u32>,
    player: &Player,
    scope: CostScope,
) -> BTreeMap<Good, u32> {
    let mut amounts = base.clone();
    if scope == CostScope::MinorImprovement {
        if let Some(wood) = amounts.get_mut(&Good::Wood) {
            *wood = wood.saturating_sub(player.improvement_wood_discount);
        }
        if let Some(stone) = amounts.get_mut(&Good::Stone) {
            *stone = stone.saturating_sub(player.stone_cost_discount);
        }
    }
    for modifier in &player.cost_modifiers {
        if let CostModifier::Discount(rule) = modifier {
            if !rule.scope.applies_to(scope) {
                continue;
            }
            if rule
                .non_stacking_with
                .iter()
                .any(|id| player.played_cards.iter().any(|p| p == id))
            {
                continue;
            }
            if let Some((paid_good, unit)) = rule.per_paid {
                let paid = amounts.get(&paid_good).copied().unwrap_or(0);
                if let Some(quotient) = paid.checked_div(unit) {
                    let discount = quotient.saturating_mul(rule.amount);
                    if let Some(entry) = amounts.get_mut(&rule.good) {
                        *entry = entry.saturating_sub(discount);
                    }
                }
            } else if let Some(entry) = amounts.get_mut(&rule.good) {
                *entry = entry.saturating_sub(rule.amount);
            }
        }
    }
    amounts.retain(|_, v| *v > 0);
    amounts
}

/// Collect active [`SubstituteRule`]s on `player` that apply to `scope`.
pub fn active_substitute_rules(player: &Player, scope: CostScope) -> Vec<&SubstituteRule> {
    player
        .cost_modifiers
        .iter()
        .filter_map(|m| match m {
            CostModifier::Substitute(rule) if rule.scope.applies_to(scope) => Some(rule),
            _ => None,
        })
        .collect()
}

/// Deterministically compute a minimal substitution plan covering goods deficits
/// in `required` using `player`'s active [`SubstituteRule`]s for `scope`.
/// Returns `Some(plan)` if the player can pay `required` with that plan, or `None` if not.
pub fn find_auto_substitution_plan(
    player: &Player,
    required: &BTreeMap<Good, u32>,
    scope: CostScope,
) -> Option<SubstitutionPlan> {
    // Fast path: already affordable without any substitution.
    if required
        .iter()
        .all(|(&good, &amt)| player.supply.get(good) >= amt)
    {
        return Some(SubstitutionPlan::default());
    }

    let rules = active_substitute_rules(player, scope);
    if rules.is_empty() {
        return None;
    }

    // Track remaining supply after paying whatever base goods we already have,
    // and track deficits per good.
    let mut remaining_required = required.clone();
    let mut spare_supply: BTreeMap<Good, u32> = BTreeMap::new();
    for good in [
        Good::Food,
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
    ] {
        let have = player.supply.get(good);
        let need = remaining_required.get(&good).copied().unwrap_or(0);
        if have >= need {
            spare_supply.insert(good, have - need);
            remaining_required.remove(&good);
        } else {
            spare_supply.insert(good, 0);
            remaining_required.insert(good, need - have);
        }
    }

    let mut plan = SubstitutionPlan::default();
    for rule in rules {
        if rule.ratio_from == 0 || rule.ratio_to == 0 {
            continue;
        }
        let mut total_used = 0u32;
        let max_total = if rule.once_per_build {
            Some(rule.max_total.map_or(1, |m| m.min(1)))
        } else {
            rule.max_total
        };
        let mut used_per_good: BTreeMap<Good, u32> = BTreeMap::new();

        for &from_good in &rule.from_goods {
            let deficit = remaining_required.get(&from_good).copied().unwrap_or(0);
            if deficit == 0 || from_good == rule.to_good {
                continue;
            }
            let avail_to = spare_supply.get(&rule.to_good).copied().unwrap_or(0);
            let max_by_supply = avail_to / rule.ratio_to;
            if max_by_supply == 0 {
                continue;
            }
            // Number of substitution applications needed to cover `deficit`.
            let needed_apps = deficit.div_ceil(rule.ratio_from);
            let mut apps = needed_apps.min(max_by_supply);
            if let Some(cap) = max_total {
                apps = apps.min(cap.saturating_sub(total_used));
            }
            if let Some(per_cap) = rule.max_per_good_type {
                let used = used_per_good.get(&from_good).copied().unwrap_or(0);
                apps = apps.min(per_cap.saturating_sub(used));
            }
            if apps == 0 {
                continue;
            }
            let covered = apps.saturating_mul(rule.ratio_from).min(deficit);
            let spent_to = apps.saturating_mul(rule.ratio_to);
            *spare_supply.entry(rule.to_good).or_default() -= spent_to;
            let new_deficit = deficit - covered;
            if new_deficit == 0 {
                remaining_required.remove(&from_good);
            } else {
                remaining_required.insert(from_good, new_deficit);
            }
            total_used += apps;
            *used_per_good.entry(from_good).or_default() += apps;
            plan.entries.push((from_good, rule.to_good, apps));
        }
    }

    if remaining_required.values().all(|&v| v == 0) {
        Some(plan)
    } else {
        None
    }
}

/// Validate an explicit [`SubstitutionPlan`] against `player`'s active rules for `scope`
/// and return the adjusted goods map to pay from `player.supply`.
pub fn apply_substitution_plan(
    player: &Player,
    base_goods: &BTreeMap<Good, u32>,
    scope: CostScope,
    plan: &SubstitutionPlan,
) -> Result<BTreeMap<Good, u32>, String> {
    let mut adjusted = base_goods.clone();
    if plan.entries.is_empty() {
        return Ok(adjusted);
    }
    let rules = active_substitute_rules(player, scope);
    if rules.is_empty() {
        return Err("no substitution rule active for this scope".into());
    }
    let mut rule_totals: Vec<u32> = vec![0; rules.len()];
    let mut rule_per_good: Vec<BTreeMap<Good, u32>> = vec![BTreeMap::new(); rules.len()];

    for &(from_good, to_good, apps) in &plan.entries {
        if apps == 0 {
            continue;
        }
        let mut matched_idx = None;
        for (idx, rule) in rules.iter().enumerate() {
            if rule.to_good == to_good && rule.from_goods.contains(&from_good) {
                let max_total = if rule.once_per_build {
                    Some(rule.max_total.map_or(1, |m| m.min(1)))
                } else {
                    rule.max_total
                };
                if let Some(cap) = max_total {
                    if rule_totals[idx].saturating_add(apps) > cap {
                        continue;
                    }
                }
                if let Some(per_cap) = rule.max_per_good_type {
                    let prev = rule_per_good[idx].get(&from_good).copied().unwrap_or(0);
                    if prev.saturating_add(apps) > per_cap {
                        continue;
                    }
                }
                matched_idx = Some(idx);
                break;
            }
        }
        let idx = matched_idx.ok_or("substitution exceeds active rule limits or is disallowed")?;
        let rule = rules[idx];
        let current_need = adjusted.get(&from_good).copied().unwrap_or(0);
        let reduce = apps.saturating_mul(rule.ratio_from);
        if current_need == 0 {
            return Err("cannot substitute a good not present in the cost".into());
        }
        let next_need = current_need.saturating_sub(reduce);
        if next_need == 0 {
            adjusted.remove(&from_good);
        } else {
            adjusted.insert(from_good, next_need);
        }
        *adjusted.entry(to_good).or_default() += apps.saturating_mul(rule.ratio_to);
        rule_totals[idx] += apps;
        *rule_per_good[idx].entry(from_good).or_default() += apps;
    }
    Ok(adjusted)
}

/// Check if `player` can pay `base_goods` under `scope` (accounting for discounts and substitutions).
/// Convenience wrapper around [`can_pay_goods_with_modifiers`] for `(Good, u32)` slices.
pub fn can_pay_good_pairs_with_modifiers(
    player: &Player,
    pairs: &[(Good, u32)],
    scope: CostScope,
) -> bool {
    let mut map = BTreeMap::new();
    for &(g, amt) in pairs {
        if amt > 0 {
            *map.entry(g).or_default() += amt;
        }
    }
    can_pay_goods_with_modifiers(player, &map, scope)
}

/// Convenience wrapper around [`pay_goods_with_modifiers`] for `(Good, u32)` slices.
pub fn pay_good_pairs_with_modifiers(
    player: &mut Player,
    pairs: &[(Good, u32)],
    scope: CostScope,
) -> Result<(), String> {
    let mut map = BTreeMap::new();
    for &(g, amt) in pairs {
        if amt > 0 {
            *map.entry(g).or_default() += amt;
        }
    }
    pay_goods_with_modifiers(player, &map, scope, None)
}

pub fn can_pay_goods_with_modifiers(
    player: &Player,
    base_goods: &BTreeMap<Good, u32>,
    scope: CostScope,
) -> bool {
    let discounted = apply_discounts(base_goods, player, scope);
    find_auto_substitution_plan(player, &discounted, scope).is_some()
}

/// Pay `base_goods` from `player` under `scope` (applying discounts and either an explicit
/// substitution plan or automatic deficit substitution).
pub fn pay_goods_with_modifiers(
    player: &mut Player,
    base_goods: &BTreeMap<Good, u32>,
    scope: CostScope,
    explicit_plan: Option<&SubstitutionPlan>,
) -> Result<(), String> {
    let discounted = apply_discounts(base_goods, player, scope);
    let plan = match explicit_plan {
        Some(p) => p.clone(),
        None => find_auto_substitution_plan(player, &discounted, scope)
            .ok_or_else(|| "insufficient resources even with substitutions".to_string())?,
    };
    let final_goods = apply_substitution_plan(player, &discounted, scope, &plan)?;
    for (&good, &amt) in &final_goods {
        if player.supply.get(good) < amt {
            return Err(format!("insufficient {good:?}"));
        }
    }
    for (good, amt) in final_goods {
        player.supply.pay(good, amt)?;
    }
    Ok(())
}

/// Check whether `player` can pay one concrete [`ResolvedCostOption`] (plus `extra_food`).
pub fn can_pay_resolved_option(
    player: &Player,
    option: &ResolvedCostOption,
    scope: CostScope,
    extra_food: u32,
) -> bool {
    let mut goods = option.goods.clone();
    if extra_food > 0 {
        *goods.entry(Good::Food).or_default() += extra_food;
    }
    if !can_pay_goods_with_modifiers(player, &goods, scope) {
        return false;
    }
    for (&animal, &qty) in &option.animals {
        if count_player_animals(player, animal) < qty {
            return false;
        }
    }
    for (&animal, &qty) in &option.return_or_cook_animals {
        let already = option.animals.get(&animal).copied().unwrap_or(0);
        if count_player_animals(player, animal) < already.saturating_add(qty) {
            return false;
        }
    }
    if option.return_stables > 0 && count_built_stables(player) < option.return_stables {
        return false;
    }
    if option.spend_fences > 0 && remaining_supply_fences(player) < option.spend_fences {
        return false;
    }
    // Check that each required improvement return can be matched by a distinct owned improvement.
    if !option.return_improvements.is_empty() {
        let mut available = player.improvements.clone();
        for candidates in &option.return_improvements {
            let Some(pos) = available.iter().position(|imp| candidates.contains(imp)) else {
                return false;
            };
            available.remove(pos);
        }
    }
    true
}

/// Execute payment of one concrete [`ResolvedCostOption`] (plus `extra_food`).
pub fn pay_resolved_option(
    player: &mut Player,
    option: &ResolvedCostOption,
    scope: CostScope,
    extra_food: u32,
    mut market: Option<&mut Vec<Improvement>>,
) -> Result<(), String> {
    if !can_pay_resolved_option(player, option, scope, extra_food) {
        return Err("cannot pay selected cost option".into());
    }
    let mut goods = option.goods.clone();
    if extra_food > 0 {
        *goods.entry(Good::Food).or_default() += extra_food;
    }
    pay_goods_with_modifiers(player, &goods, scope, None)?;

    for (&animal, &qty) in &option.animals {
        remove_player_animals(player, animal, qty)?;
    }
    for (&animal, &qty) in &option.return_or_cook_animals {
        remove_player_animals(player, animal, qty)?;
    }
    if option.return_stables > 0 {
        return_built_stables(player, option.return_stables)?;
    }
    if option.spend_fences > 0 {
        spend_supply_fences(player, option.spend_fences)?;
    }
    for candidates in &option.return_improvements {
        let pos = player
            .improvements
            .iter()
            .position(|imp| candidates.contains(imp))
            .ok_or("required improvement to return is not owned")?;
        let returned = player.improvements.remove(pos);
        if let Some(ref mut mkt) = market {
            mkt.push(returned);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unified multi-rate / variable-rate exchange execution (V04)
// ---------------------------------------------------------------------------

/// Execute a [`RateTable`] exchange given `selections` = `[(rate_index, count), ...]`.
///
/// Reuses the same [`PaymentItem`] and [`QuantityExpr`] machinery as play costs so
/// limits, payments, and gains share a single validated path.
pub fn execute_rate_table(
    player: &mut Player,
    table: &RateTable,
    selections: &[(usize, u32)],
    ctx: &CostEvalContext,
    apply_last_unit: bool,
) -> Result<ExchangeOutcome, String> {
    let mut total_units = 0u32;
    let mut distinct_rates = BTreeSet::new();

    for &(idx, count) in selections {
        if count == 0 {
            continue;
        }
        if idx >= table.rates.len() {
            return Err("exchange rate index out of range".into());
        }
        total_units = total_units
            .checked_add(count)
            .ok_or("exchange unit count overflow")?;
        distinct_rates.insert(idx);
    }

    if let Some(ref cap_expr) = table.shared_cap {
        let cap = cap_expr.eval(ctx);
        if total_units > cap {
            return Err(format!(
                "exchange total units ({total_units}) exceeds shared cap ({cap})"
            ));
        }
    }
    if let Some(max_distinct) = table.max_distinct_types {
        if distinct_rates.len() as u32 > max_distinct {
            return Err("exchange exceeds max distinct rate types".into());
        }
    }

    // Build aggregate cost option and aggregate gains atomically before mutating player.
    let mut aggregate_cost = ResolvedCostOption::default();
    let mut outcome = ExchangeOutcome {
        total_units,
        ..ExchangeOutcome::default()
    };

    let mut last_unit_applied = false;
    for &(idx, count) in selections {
        if count == 0 {
            continue;
        }
        let entry = &table.rates[idx];
        let use_override_units = if apply_last_unit && !last_unit_applied {
            if let Some(ref ov) = table.last_unit_override {
                if ov.rate_index == idx {
                    last_unit_applied = true;
                    1u32
                } else {
                    0u32
                }
            } else {
                0u32
            }
        } else {
            0u32
        };
        let normal_units = count - use_override_units;

        for _ in 0..normal_units {
            aggregate_cost.add_item(&entry.give, ctx);
            for gain in &entry.receive {
                match *gain {
                    GainItem::Good { good, amount } => {
                        *outcome.goods_gained.entry(good).or_default() += amount;
                    }
                    GainItem::Animal { animal, amount } => {
                        *outcome.animals_gained.entry(animal).or_default() += amount;
                    }
                    GainItem::Points(pts) => {
                        outcome.points_gained += pts;
                    }
                }
            }
            outcome.points_gained += entry.points;
        }

        if use_override_units > 0 {
            let ov = table.last_unit_override.as_ref().expect("checked above");
            aggregate_cost.add_item(&ov.override_give, ctx);
            for gain in &ov.override_receive {
                match *gain {
                    GainItem::Good { good, amount } => {
                        *outcome.goods_gained.entry(good).or_default() += amount;
                    }
                    GainItem::Animal { animal, amount } => {
                        *outcome.animals_gained.entry(animal).or_default() += amount;
                    }
                    GainItem::Points(pts) => {
                        outcome.points_gained += pts;
                    }
                }
            }
        }
    }

    // Pay using the unified cost engine (no extra discounts/substitutions on exchanges).
    let mut empty_check_player = player.clone();
    empty_check_player.cost_modifiers.clear();
    if !can_pay_resolved_option(
        &empty_check_player,
        &aggregate_cost,
        CostScope::OccupationCost,
        0,
    ) {
        return Err("insufficient resources to execute exchange".into());
    }
    let saved_modifiers = std::mem::take(&mut player.cost_modifiers);
    let pay_res = pay_resolved_option(player, &aggregate_cost, CostScope::OccupationCost, 0, None);
    player.cost_modifiers = saved_modifiers;
    pay_res?;

    // Apply gains.
    for (&good, &amt) in &outcome.goods_gained {
        player.supply.gain(good, amt);
    }
    if outcome.points_gained != 0 {
        player.bonus_points += outcome.points_gained;
    }
    Ok(outcome)
}

// ---------------------------------------------------------------------------
// Unified cooking & baking helpers (V04)
// ---------------------------------------------------------------------------

/// Number of owned major cooking improvements (Fireplaces and Cooking Hearths).
pub fn cooking_improvement_count(player: &Player) -> u32 {
    player
        .improvements
        .iter()
        .filter(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
            )
        })
        .count() as u32
}

/// Number of double-food cooking charges granted per harvest by C062 Cooking Hearth Extension
/// (1 per owned cooking improvement).
pub fn double_cooking_charges_per_harvest(player: &Player) -> u32 {
    let has_c062 = player.cooking_baking_modifiers.iter().any(|m| {
        matches!(
            m,
            CookingBakingModifier::CookingDoubleOncePerImprovement { .. }
        )
    });
    if has_c062 {
        cooking_improvement_count(player)
    } else {
        0
    }
}

/// Effective food yield when cooking 1 `animal`, accounting for owned major improvements
/// and any [`CookingBakingModifier::CookingRateOverride`].
pub fn effective_animal_cook_value(player: &Player, animal: Animal) -> Option<u32> {
    let hearth = player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5));
    let fireplace = player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3));
    let mut best = if hearth {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if fireplace {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 2,
            Animal::Cattle => 3,
        })
    } else {
        None
    };

    for m in &player.cooking_baking_modifiers {
        if let CookingBakingModifier::CookingRateOverride {
            sheep,
            boar,
            cattle,
            exclude_animals,
            ..
        } = m
        {
            if exclude_animals.contains(&animal) {
                continue;
            }
            let rate = match animal {
                Animal::Sheep => *sheep,
                Animal::Boar => *boar,
                Animal::Cattle => *cattle,
            };
            if let Some(r) = rate {
                best = Some(best.map_or(r, |prev| prev.max(r)));
            }
        }
    }
    best
}

/// Effective food yield when converting 1 vegetable to food during harvest feeding.
pub fn effective_vegetable_cook_value(player: &Player) -> u32 {
    let mut best = if player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
    {
        3
    } else if player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
    {
        2
    } else {
        1
    };
    for m in &player.cooking_baking_modifiers {
        if let CookingBakingModifier::CookingRateOverride {
            vegetable: Some(r), ..
        } = m
        {
            best = best.max(*r);
        }
    }
    best
}

/// Return any custom bake-bread rate overrides registered on `player` (e.g. E063 / E064).
pub fn custom_bake_overrides(player: &Player) -> Vec<(u32, u32)> {
    player
        .cooking_baking_modifiers
        .iter()
        .filter_map(|m| match *m {
            CookingBakingModifier::BakeRateOverride {
                max_grain_per_action,
                food_per_grain,
            } => Some((max_grain_per_action.unwrap_or(u32::MAX), food_per_grain)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Player;

    fn test_player() -> Player {
        Player::new(0, 0)
    }

    #[test]
    fn or_cost_expands_nested_all_of_and_one_of() {
        // C044 Chicken Coop: (2 wood OR 2 clay) + 1 reed
        let expr = CostExpr::all_of(vec![
            CostExpr::one_of(vec![
                CostExpr::fixed_goods(&[(Good::Wood, 2)]),
                CostExpr::fixed_goods(&[(Good::Clay, 2)]),
            ]),
            CostExpr::fixed_goods(&[(Good::Reed, 1)]),
        ]);
        let p = test_player();
        let ctx = CostEvalContext::from_player_and_round(&p, 1);
        let opts = expr.resolve_options(&ctx);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].option_index, 0);
        assert_eq!(opts[0].goods.get(&Good::Wood), Some(&2));
        assert_eq!(opts[0].goods.get(&Good::Reed), Some(&1));
        assert_eq!(opts[1].option_index, 1);
        assert_eq!(opts[1].goods.get(&Good::Clay), Some(&2));
        assert_eq!(opts[1].goods.get(&Good::Reed), Some(&1));
    }

    #[test]
    fn dynamic_cost_by_round_and_family_size() {
        // A020: R1-3 => 1 grain; R4-5 => 1 grain + 1 food; R6+ => unplayable
        let a020 = CostExpr::by_round(vec![
            RoundCostBand {
                min_round: 1,
                max_round: 3,
                cost: CostExpr::fixed_goods(&[(Good::Grain, 1)]),
            },
            RoundCostBand {
                min_round: 4,
                max_round: 5,
                cost: CostExpr::fixed_goods(&[(Good::Grain, 1), (Good::Food, 1)]),
            },
        ]);
        let p = test_player();
        let r3 = a020.resolve_options(&CostEvalContext::from_player_and_round(&p, 3));
        assert_eq!(r3.len(), 1);
        assert_eq!(r3[0].goods.get(&Good::Grain), Some(&1));
        assert_eq!(r3[0].goods.get(&Good::Food), None);

        let r5 = a020.resolve_options(&CostEvalContext::from_player_and_round(&p, 5));
        assert_eq!(r5.len(), 1);
        assert_eq!(r5[0].goods.get(&Good::Grain), Some(&1));
        assert_eq!(r5[0].goods.get(&Good::Food), Some(&1));

        let r6 = a020.resolve_options(&CostEvalContext::from_player_and_round(&p, 6));
        assert!(r6.is_empty());

        // B036: 1 clay + 1 food per family member
        let b036 = CostExpr::all_of(vec![
            CostExpr::Item(PaymentItem::dynamic_good(
                Good::Clay,
                QuantityExpr::Source(QuantitySource::FamilyCount),
            )),
            CostExpr::Item(PaymentItem::dynamic_good(
                Good::Food,
                QuantityExpr::Source(QuantitySource::FamilyCount),
            )),
        ]);
        let mut p3 = test_player();
        p3.family = 3;
        let opts = b036.resolve_options(&CostEvalContext::from_player_and_round(&p3, 6));
        assert_eq!(opts[0].goods.get(&Good::Clay), Some(&3));
        assert_eq!(opts[0].goods.get(&Good::Food), Some(&3));
    }

    #[test]
    fn non_resource_animal_and_improvement_payments() {
        let mut p = test_player();
        p.pet = Some(Animal::Sheep);
        let cost = CostExpr::animal(Animal::Sheep, 1);
        let ctx = CostEvalContext::from_player_and_round(&p, 1);
        let opt = &cost.resolve_options(&ctx)[0];
        assert!(can_pay_resolved_option(
            &p,
            opt,
            CostScope::MinorImprovement,
            0
        ));
        pay_resolved_option(&mut p, opt, CostScope::MinorImprovement, 0, None).unwrap();
        assert_eq!(p.pet, None);
        assert!(!can_pay_resolved_option(
            &p,
            opt,
            CostScope::MinorImprovement,
            0
        ));
    }

    #[test]
    fn substitute_rule_millwright_up_to_two_grain() {
        let mut p = test_player();
        p.supply.wood = 3;
        p.supply.reed = 2;
        p.supply.grain = 2;
        p.cost_modifiers
            .push(CostModifier::Substitute(SubstituteRule {
                scope: CostScope::FenceStableRoomRenovation,
                from_goods: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
                to_good: Good::Grain,
                ratio_from: 1,
                ratio_to: 1,
                max_total: Some(2),
                max_per_good_type: None,
                once_per_build: false,
            }));
        let mut room_cost = BTreeMap::new();
        room_cost.insert(Good::Wood, 5);
        room_cost.insert(Good::Reed, 2);
        assert!(can_pay_goods_with_modifiers(
            &p,
            &room_cost,
            CostScope::Room
        ));
        pay_goods_with_modifiers(&mut p, &room_cost, CostScope::Room, None).unwrap();
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.grain, 0);
    }

    #[test]
    fn multi_rate_exchange_shared_cap_and_last_unit_override() {
        // E106 Emergency Seller: family_count cap, wood/clay -> 2 food, reed/stone -> 3 food
        let mut p = test_player();
        p.family = 3;
        p.supply.wood = 2;
        p.supply.reed = 2;
        let table = RateTable {
            rates: vec![
                RateEntry {
                    give: PaymentItem::fixed_good(Good::Wood, 1),
                    receive: vec![GainItem::Good {
                        good: Good::Food,
                        amount: 2,
                    }],
                    points: 0,
                },
                RateEntry {
                    give: PaymentItem::fixed_good(Good::Clay, 1),
                    receive: vec![GainItem::Good {
                        good: Good::Food,
                        amount: 2,
                    }],
                    points: 0,
                },
                RateEntry {
                    give: PaymentItem::fixed_good(Good::Reed, 1),
                    receive: vec![GainItem::Good {
                        good: Good::Food,
                        amount: 3,
                    }],
                    points: 0,
                },
                RateEntry {
                    give: PaymentItem::fixed_good(Good::Stone, 1),
                    receive: vec![GainItem::Good {
                        good: Good::Food,
                        amount: 3,
                    }],
                    points: 0,
                },
            ],
            shared_cap: Some(QuantityExpr::Source(QuantitySource::FamilyCount)),
            max_distinct_types: None,
            last_unit_override: None,
        };
        let ctx = CostEvalContext::from_player_and_round(&p, 5);
        // Exceeding family_count=3 fails
        assert!(execute_rate_table(&mut p, &table, &[(0, 2), (2, 2)], &ctx, false).is_err());
        // Within cap: 1 wood (2 food) + 2 reed (6 food) = 8 food
        let out = execute_rate_table(&mut p, &table, &[(0, 1), (2, 2)], &ctx, false).unwrap();
        assert_eq!(out.total_units, 3);
        assert_eq!(out.goods_gained.get(&Good::Food), Some(&8));
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.reed, 0);

        // D113 Food Merchant: 3 food -> 1 veg, last grain -> 2 food -> 1 veg
        let mut p2 = test_player();
        p2.supply.food = 5;
        let d113 = RateTable {
            rates: vec![RateEntry {
                give: PaymentItem::fixed_good(Good::Food, 3),
                receive: vec![GainItem::Good {
                    good: Good::Vegetable,
                    amount: 1,
                }],
                points: 0,
            }],
            shared_cap: Some(QuantityExpr::Fixed(2)),
            max_distinct_types: None,
            last_unit_override: Some(LastUnitOverride {
                rate_index: 0,
                override_give: PaymentItem::fixed_good(Good::Food, 2),
                override_receive: vec![GainItem::Good {
                    good: Good::Vegetable,
                    amount: 1,
                }],
            }),
        };
        let ctx2 = CostEvalContext::from_player_and_round(&p2, 4);
        let out2 = execute_rate_table(&mut p2, &d113, &[(0, 2)], &ctx2, true).unwrap();
        assert_eq!(out2.goods_gained.get(&Good::Vegetable), Some(&2));
        assert_eq!(p2.supply.food, 0);
        assert_eq!(p2.supply.vegetable, 2);
    }
}
