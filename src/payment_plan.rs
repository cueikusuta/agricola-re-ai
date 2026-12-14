//! V04 Cost Discounts, Substitutions & Payment-Plan Foundation.
//!
//! Pure, deterministic payment-plan solver supporting cost overrides, flat
//! discounts, choice discounts, resource substitutions, and free overrides
//! scoped by [`CostContext`]. Designed with zero side effects on existing game
//! state (`Player`, `PublicState`, `LOG_VERSION=5` `state_hash`, or MCTS digest).

use crate::model::{Good, Player, Supply};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Canonical ordering of all goods for deterministic iteration.
const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Food,
    Good::Grain,
    Good::Vegetable,
];

/// Upper bound on intermediate states explored during choice-discount and
/// substitution branching to prevent combinatorial explosion.
pub const MAX_EXPLORED_STATES: usize = 4096;

/// Action/payment context used to scope cost modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostContext {
    RoomBuild,
    Renovation,
    FenceBuild,
    StableBuild,
    MajorImprovement,
    MinorImprovement,
    Occupation,
}

/// Deterministic, normalized bundle of goods (zero-quantity entries are omitted).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ResourceBundle {
    goods: BTreeMap<Good, u32>,
}

impl ResourceBundle {
    /// Creates an empty (zero-cost) resource bundle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Alias for [`ResourceBundle::new`].
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates a bundle containing a single good and quantity.
    pub fn single(good: Good, amount: u32) -> Self {
        let mut bundle = Self::new();
        bundle.add(good, amount);
        bundle
    }

    /// Creates a bundle from `(Good, u32)` pairs, summing duplicate goods.
    pub fn from_entries<I>(entries: I) -> Self
    where
        I: IntoIterator<Item = (Good, u32)>,
    {
        let mut bundle = Self::new();
        for (good, amount) in entries {
            bundle.add(good, amount);
        }
        bundle
    }

    /// Builds a bundle from a [`Supply`] snapshot.
    pub fn from_supply(supply: &Supply) -> Self {
        let mut bundle = Self::new();
        for good in ALL_GOODS {
            let amount = supply.get(good);
            if amount > 0 {
                bundle.goods.insert(good, amount);
            }
        }
        bundle
    }

    /// Builds a bundle from a [`Player`]'s current supply.
    pub fn from_player_inventory(player: &Player) -> Self {
        Self::from_supply(&player.supply)
    }

    /// Returns `true` if the bundle contains no positive quantities.
    pub fn is_empty(&self) -> bool {
        self.goods.is_empty()
    }

    /// Returns the quantity of `good` in this bundle (0 if absent).
    pub fn get(&self, good: Good) -> u32 {
        self.goods.get(&good).copied().unwrap_or(0)
    }

    /// Adds `amount` of `good` to this bundle (panics on `u32` overflow).
    pub fn add(&mut self, good: Good, amount: u32) {
        if amount == 0 {
            return;
        }
        let next = self
            .get(good)
            .checked_add(amount)
            .expect("resource bundle counter overflow");
        self.goods.insert(good, next);
    }

    /// Subtracts `amount` of `good`, saturating at 0 and removing zero entries.
    pub fn saturating_sub_good(&mut self, good: Good, amount: u32) -> u32 {
        let current = self.get(good);
        let applied = current.min(amount);
        let remaining = current - applied;
        if remaining == 0 {
            self.goods.remove(&good);
        } else {
            self.goods.insert(good, remaining);
        }
        applied
    }

    /// Subtracts `other` from `self`, returning `None` if any good in `other`
    /// exceeds the quantity available in `self`.
    pub fn sub_checked(&self, other: &ResourceBundle) -> Option<ResourceBundle> {
        let mut remaining = self.clone();
        for (&good, &needed) in &other.goods {
            let have = remaining.get(good);
            if have < needed {
                return None;
            }
            let left = have - needed;
            if left == 0 {
                remaining.goods.remove(&good);
            } else {
                remaining.goods.insert(good, left);
            }
        }
        Some(remaining)
    }

    /// Returns the sum of all resource quantities in this bundle.
    pub fn total(&self) -> u32 {
        self.goods
            .values()
            .copied()
            .fold(0u32, |acc, v| acc.saturating_add(v))
    }

    /// Returns an iterator over `(Good, u32)` entries in deterministic [`Good`] order.
    pub fn iter(&self) -> impl Iterator<Item = (Good, u32)> + '_ {
        self.goods.iter().map(|(&g, &n)| (g, n))
    }

    /// Exposes the underlying normalized map.
    pub fn as_map(&self) -> &BTreeMap<Good, u32> {
        &self.goods
    }

    /// Returns `true` if `self` (as an inventory) can afford `cost`.
    pub fn can_afford(&self, cost: &ResourceBundle) -> bool {
        cost.goods.iter().all(|(&g, &n)| self.get(g) >= n)
    }

    /// Returns `true` if `player`'s current supply can pay this bundle.
    pub fn can_be_paid_by(&self, player: &Player) -> bool {
        self.goods
            .iter()
            .all(|(&good, &amount)| player.supply.get(good) >= amount)
    }

    /// Atomically deducts this bundle from `player.supply`.
    ///
    /// Fail-closed: validates every good before performing any mutation so
    /// `player` is never partially mutated on error.
    pub fn deduct_from_player(&self, player: &mut Player) -> Result<(), String> {
        for (&good, &amount) in &self.goods {
            let have = player.supply.get(good);
            if have < amount {
                return Err(format!(
                    "insufficient {:?}: need {}, have {}",
                    good, amount, have
                ));
            }
        }
        for (&good, &amount) in &self.goods {
            player.supply.pay(good, amount)?;
        }
        Ok(())
    }
}

/// Declarative cost modifier scoped to a [`CostContext`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CostModifier {
    CostOverride {
        context: CostContext,
        replacement: ResourceBundle,
    },
    FlatDiscount {
        context: CostContext,
        good: Good,
        amount: u32,
    },
    ChoiceDiscount {
        context: CostContext,
        eligible_goods: Vec<Good>,
        amount: u32,
    },
    ResourceSubstitution {
        context: CostContext,
        from: Good,
        to: Good,
        ratio_from: u32,
        ratio_to: u32,
        max_uses: Option<u32>,
    },
    FreeOverride {
        context: CostContext,
    },
}

impl CostModifier {
    /// Returns the [`CostContext`] this modifier applies to.
    pub fn context(&self) -> CostContext {
        match self {
            CostModifier::CostOverride { context, .. }
            | CostModifier::FlatDiscount { context, .. }
            | CostModifier::ChoiceDiscount { context, .. }
            | CostModifier::ResourceSubstitution { context, .. }
            | CostModifier::FreeOverride { context } => *context,
        }
    }
}

/// Concrete, validated payment plan with modifier application trace.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PaymentPlan {
    pub context: CostContext,
    pub paid: ResourceBundle,
    pub applied_modifiers: Vec<String>,
}

impl Ord for PaymentPlan {
    fn cmp(&self, other: &Self) -> Ordering {
        self.paid
            .total()
            .cmp(&other.paid.total())
            .then_with(|| self.paid.cmp(&other.paid))
            .then_with(|| self.context.cmp(&other.context))
            .then_with(|| self.applied_modifiers.cmp(&other.applied_modifiers))
    }
}

impl PartialOrd for PaymentPlan {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Enumerates all distinct affordable [`PaymentPlan`]s for `base_cost` under
/// `modifiers` and `inventory`, sorted deterministically (lowest total cost
/// first, then lexicographic `paid` bundle).
///
/// Resolution pipeline (filtered to `context`):
/// 1. `FreeOverride`
/// 2. `CostOverride`
/// 3. `FlatDiscount` (saturating at 0)
/// 4. `ChoiceDiscount` (branches over valid reductions of remaining positive items)
/// 5. `ResourceSubstitution` (bounded BFS supporting `max_uses` and chained rules)
/// 6. Filter by `inventory` affordability, deduplicate by `paid`, sort.
pub fn enumerate_payment_plans(
    context: CostContext,
    base_cost: &ResourceBundle,
    modifiers: &[CostModifier],
    inventory: &ResourceBundle,
) -> Vec<PaymentPlan> {
    let mut has_free_override = false;
    let mut cost_overrides: Vec<&ResourceBundle> = Vec::new();
    let mut flat_discounts: Vec<(Good, u32)> = Vec::new();
    let mut choice_discounts: Vec<(BTreeSet<Good>, u32)> = Vec::new();
    let mut substitutions: Vec<(Good, Good, u32, u32, Option<u32>)> = Vec::new();

    for modifier in modifiers.iter().filter(|m| m.context() == context) {
        match modifier {
            CostModifier::FreeOverride { .. } => {
                has_free_override = true;
            }
            CostModifier::CostOverride { replacement, .. } => {
                cost_overrides.push(replacement);
            }
            CostModifier::FlatDiscount { good, amount, .. } => {
                if *amount > 0 {
                    flat_discounts.push((*good, *amount));
                }
            }
            CostModifier::ChoiceDiscount {
                eligible_goods,
                amount,
                ..
            } => {
                if *amount > 0 {
                    let set: BTreeSet<Good> = eligible_goods.iter().copied().collect();
                    if !set.is_empty() {
                        choice_discounts.push((set, *amount));
                    }
                }
            }
            CostModifier::ResourceSubstitution {
                from,
                to,
                ratio_from,
                ratio_to,
                max_uses,
                ..
            } => {
                if *ratio_from > 0 && *ratio_to > 0 && from != to {
                    substitutions.push((*from, *to, *ratio_from, *ratio_to, *max_uses));
                }
            }
        }
    }

    // Stage 1: FreeOverride short-circuits all costs.
    if has_free_override {
        return vec![PaymentPlan {
            context,
            paid: ResourceBundle::empty(),
            applied_modifiers: vec!["free_override".to_string()],
        }];
    }

    // Stage 2: CostOverride (or base_cost if none).
    let mut states: BTreeMap<ResourceBundle, Vec<String>> = BTreeMap::new();
    if cost_overrides.is_empty() {
        states.insert(base_cost.clone(), Vec::new());
    } else {
        for (idx, replacement) in cost_overrides.into_iter().enumerate() {
            let trace = vec![format!("cost_override#{idx}")];
            insert_canonical_state(&mut states, replacement.clone(), trace);
        }
    }

    // Stage 3: FlatDiscount (saturating at 0).
    if !flat_discounts.is_empty() {
        let mut next_states: BTreeMap<ResourceBundle, Vec<String>> = BTreeMap::new();
        for (mut bundle, mut trace) in states {
            for &(good, amount) in &flat_discounts {
                let applied = bundle.saturating_sub_good(good, amount);
                if applied > 0 {
                    trace.push(format!("flat_discount:{good:?}:-{applied}"));
                }
            }
            insert_canonical_state(&mut next_states, bundle, trace);
        }
        states = next_states;
    }

    // Stage 4: ChoiceDiscount (branches over valid distributions of reductions).
    for (eligible, amount) in &choice_discounts {
        let mut next_states: BTreeMap<ResourceBundle, Vec<String>> = BTreeMap::new();
        for (bundle, trace) in states {
            expand_choice_discount(&bundle, &trace, eligible, *amount, &mut next_states);
            if next_states.len() >= MAX_EXPLORED_STATES {
                break;
            }
        }
        states = next_states;
    }

    // Stage 5: ResourceSubstitution (bounded BFS supporting chains & max_uses).
    if !substitutions.is_empty() {
        states = expand_substitutions(states, &substitutions);
    }

    // Stage 6: Filter by inventory affordability and sort deterministically.
    let mut plans: Vec<PaymentPlan> = states
        .into_iter()
        .filter(|(paid, _)| inventory.can_afford(paid))
        .map(|(paid, applied_modifiers)| PaymentPlan {
            context,
            paid,
            applied_modifiers,
        })
        .collect();
    plans.sort();
    plans
}

/// Returns `true` if at least one affordable payment plan exists.
pub fn can_afford(
    context: CostContext,
    base_cost: &ResourceBundle,
    modifiers: &[CostModifier],
    inventory: &ResourceBundle,
) -> bool {
    !enumerate_payment_plans(context, base_cost, modifiers, inventory).is_empty()
}

/// Validates that `chosen` is affordable by `inventory` and matches a legal
/// payment plan for `(context, base_cost, modifiers)`.
pub fn validate_payment_plan(
    context: CostContext,
    base_cost: &ResourceBundle,
    modifiers: &[CostModifier],
    inventory: &ResourceBundle,
    chosen: &ResourceBundle,
) -> Result<PaymentPlan, String> {
    if !inventory.can_afford(chosen) {
        return Err(format!(
            "insufficient inventory for chosen payment bundle: {:?}",
            chosen.as_map()
        ));
    }
    enumerate_payment_plans(context, base_cost, modifiers, inventory)
        .into_iter()
        .find(|plan| &plan.paid == chosen)
        .ok_or_else(|| {
            format!(
                "chosen payment bundle {:?} is not a valid payment plan for {:?}",
                chosen.as_map(),
                context
            )
        })
}

/// Validates `chosen` against `player`'s current inventory and atomically
/// deducts it from `player.supply`. Never partially mutates `player` on error.
pub fn apply_payment_plan(
    player: &mut Player,
    context: CostContext,
    base_cost: &ResourceBundle,
    modifiers: &[CostModifier],
    chosen: &ResourceBundle,
) -> Result<PaymentPlan, String> {
    let inventory = ResourceBundle::from_player_inventory(player);
    let plan = validate_payment_plan(context, base_cost, modifiers, &inventory, chosen)?;
    plan.paid.deduct_from_player(player)?;
    Ok(plan)
}

fn insert_canonical_state(
    map: &mut BTreeMap<ResourceBundle, Vec<String>>,
    bundle: ResourceBundle,
    trace: Vec<String>,
) {
    match map.get_mut(&bundle) {
        Some(existing) => {
            if trace < *existing {
                *existing = trace;
            }
        }
        None => {
            map.insert(bundle, trace);
        }
    }
}

fn expand_choice_discount(
    bundle: &ResourceBundle,
    base_trace: &[String],
    eligible: &BTreeSet<Good>,
    amount: u32,
    out: &mut BTreeMap<ResourceBundle, Vec<String>>,
) {
    let candidates: Vec<(Good, u32)> = eligible
        .iter()
        .copied()
        .filter_map(|g| {
            let have = bundle.get(g);
            if have > 0 {
                Some((g, have))
            } else {
                None
            }
        })
        .collect();

    let total_eligible: u32 = candidates
        .iter()
        .map(|(_, have)| *have)
        .fold(0u32, |acc, v| acc.saturating_add(v));

    if total_eligible == 0 {
        insert_canonical_state(out, bundle.clone(), base_trace.to_vec());
        return;
    }

    let target = amount.min(total_eligible);
    let mut chosen: Vec<(Good, u32)> = Vec::with_capacity(candidates.len());
    distribute_choice_discount(0, target, &candidates, &mut chosen, bundle, base_trace, out);
}

fn distribute_choice_discount(
    idx: usize,
    remaining: u32,
    candidates: &[(Good, u32)],
    chosen: &mut Vec<(Good, u32)>,
    bundle: &ResourceBundle,
    base_trace: &[String],
    out: &mut BTreeMap<ResourceBundle, Vec<String>>,
) {
    if out.len() >= MAX_EXPLORED_STATES {
        return;
    }
    if remaining == 0 {
        let mut next = bundle.clone();
        let mut trace = base_trace.to_vec();
        for &(good, take) in chosen.iter() {
            if take > 0 {
                next.saturating_sub_good(good, take);
                trace.push(format!("choice_discount:{good:?}:-{take}"));
            }
        }
        insert_canonical_state(out, next, trace);
        return;
    }
    if idx >= candidates.len() {
        return;
    }

    let suffix_cap: u32 = candidates[idx + 1..]
        .iter()
        .map(|(_, cap)| *cap)
        .fold(0u32, |acc, v| acc.saturating_add(v));
    let (good, cap) = candidates[idx];
    let min_take = remaining.saturating_sub(suffix_cap);
    let max_take = remaining.min(cap);

    for take in min_take..=max_take {
        if take > 0 {
            chosen.push((good, take));
        }
        distribute_choice_discount(
            idx + 1,
            remaining - take,
            candidates,
            chosen,
            bundle,
            base_trace,
            out,
        );
        if take > 0 {
            chosen.pop();
        }
        if out.len() >= MAX_EXPLORED_STATES {
            break;
        }
    }
}

fn expand_substitutions(
    initial: BTreeMap<ResourceBundle, Vec<String>>,
    substitutions: &[(Good, Good, u32, u32, Option<u32>)],
) -> BTreeMap<ResourceBundle, Vec<String>> {
    let mut results: BTreeMap<ResourceBundle, Vec<String>> = BTreeMap::new();
    let mut visited: BTreeSet<(ResourceBundle, Vec<u32>)> = BTreeSet::new();
    let mut queue: VecDeque<(ResourceBundle, Vec<u32>, Vec<String>)> = VecDeque::new();

    let zero_uses = vec![0u32; substitutions.len()];
    for (bundle, base_trace) in initial {
        insert_canonical_state(&mut results, bundle.clone(), base_trace.clone());
        if visited.len() < MAX_EXPLORED_STATES
            && visited.insert((bundle.clone(), zero_uses.clone()))
        {
            queue.push_back((bundle, zero_uses.clone(), base_trace));
        }
    }

    while let Some((bundle, uses, base_trace)) = queue.pop_front() {
        if visited.len() >= MAX_EXPLORED_STATES {
            break;
        }
        for (rule_idx, &(from, to, ratio_from, ratio_to, max_uses)) in
            substitutions.iter().enumerate()
        {
            if let Some(cap) = max_uses {
                if uses[rule_idx] >= cap {
                    continue;
                }
            }
            if bundle.get(from) < ratio_from {
                continue;
            }
            let mut next_bundle = bundle.clone();
            next_bundle.saturating_sub_good(from, ratio_from);
            next_bundle.add(to, ratio_to);

            let mut next_uses = uses.clone();
            next_uses[rule_idx] += 1;

            let already_has_bundle = results.contains_key(&next_bundle);
            let mut next_trace = base_trace.clone();
            for (i, &(f, t, _, _, _)) in substitutions.iter().enumerate() {
                if next_uses[i] > 0 {
                    next_trace.push(format!("substitute:{f:?}->{t:?}x{}", next_uses[i]));
                }
            }
            insert_canonical_state(&mut results, next_bundle.clone(), next_trace);

            if !already_has_bundle
                && visited.len() < MAX_EXPLORED_STATES
                && visited.insert((next_bundle.clone(), next_uses.clone()))
            {
                queue.push_back((next_bundle, next_uses, base_trace.clone()));
            }
        }
    }

    results
}
