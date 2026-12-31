//! Foundation primitives for Issue #772 unimplemented card mechanisms:
//!
//! 1. Species-specific round-end extra breeding (`A165` Pig Breeder pattern).
//! 2. Decline improvement action with tiered grant (`B103` Field Merchant pattern).
//! 3. Accumulated-space-funded occupation cost payment (`B155` Art Teacher pattern).
//! 4. Fixed-ratio wood-to-food improvement cost substitution (`D117` Wood Expert pattern).
//! 5. Post-Day-Laborer distinct building-resource exchange (`E082` Profiteering pattern).
//!
//! All state lives in [`CardSpecialOpsState`] on [`crate::model::Player`] with
//! `#[serde(default, skip_serializing_if = "CardSpecialOpsState::is_empty")]` and is
//! excluded from `PlayerHashMaterialV5` so `LOG_VERSION=5` `state_hash`, saves, and
//! MCTS digests stay byte-identical when no special mechanism is active.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::breeding::BirthDestination;
use crate::model::{Animal, Good, Player, Space};

/// Per-player state holding active Issue #772 special mechanism rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSpecialOpsState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round_end_extra_breeds: Vec<RoundEndExtraBreedRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decline_improvement_grants: Vec<DeclineImprovementGrantRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub space_funded_occupation_costs: Vec<SpaceFundedOccupationCostRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_ratio_improvement_substitutions: Vec<FixedRatioCostSubstitutionRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_space_building_exchanges: Vec<PostSpaceBuildingResourceExchangeRule>,
    /// Stables the owner built during their current turn without placing a
    /// person (C094). "Same turn" build conditions (D166/A167/B027) add this
    /// to the placed action's own delta. Cleared when the turn ends.
    #[serde(default, skip_serializing_if = "stable_count_is_zero")]
    pub free_action_stables_this_turn: u8,
    /// D024 兄弟愛 (Brotherly Love, Issue #3084): simultaneous-pair stage
    /// for the owner's 3rd+4th placements (offer / declared / first
    /// placed / second pending; see `src/engine/work.rs`). Zero is
    /// inactive and keeps the enclosing `special_ops` empty, so games
    /// without the card keep their exact serialized form and hashes.
    #[serde(default, skip_serializing_if = "stable_count_is_zero")]
    pub simultaneous_placement_stage: u8,
    /// C053 三つ足やかん (Gypsy's Crock): goods converted through cooking
    /// improvements during this player's current work turn. A consecutive
    /// batch boundary is the whole turn, so separate uses accumulate here;
    /// the engine grants only the incremental floor(total / 2) bonus.
    #[serde(default, skip_serializing_if = "c053_goods_is_zero")]
    pub c053_cooking_goods_this_turn: u32,
    /// D134 牡蠣食べ (Oyster Eater): number of the owner's upcoming work
    /// placements that must be skipped this round after any Fishing use.
    /// Zero keeps the enclosing `special_ops` empty.
    #[serde(default, skip_serializing_if = "stable_count_is_zero")]
    pub d134_skip_next_placements: u8,
    /// D074 Royal Wood: actual wood paid on qualifier actions this turn.
    #[serde(default, skip_serializing_if = "zero_u32")]
    pub d074_wood_paid_this_turn: u32,
    /// Whether any qualifying D074 action already recorded payment this turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub d074_qualifying_this_turn: bool,
}

fn c053_goods_is_zero(value: &u32) -> bool {
    *value == 0
}

fn zero_u32(value: &u32) -> bool {
    *value == 0
}

fn stable_count_is_zero(count: &u8) -> bool {
    *count == 0
}

impl CardSpecialOpsState {
    /// Returns `true` when no special-mechanism rules are registered.
    pub fn is_empty(&self) -> bool {
        self.round_end_extra_breeds.is_empty()
            && self.decline_improvement_grants.is_empty()
            && self.space_funded_occupation_costs.is_empty()
            && self.fixed_ratio_improvement_substitutions.is_empty()
            && self.post_space_building_exchanges.is_empty()
            && self.free_action_stables_this_turn == 0
            && self.simultaneous_placement_stage == 0
            && self.c053_cooking_goods_this_turn == 0
            && self.d134_skip_next_placements == 0
            && self.d074_wood_paid_this_turn == 0
            && !self.d074_qualifying_this_turn
    }
}

// ============================================================================
// 1. Species-Specific Round-End Extra Breeding (A165 pattern)
// ============================================================================

/// Rule granting an extra species-specific breed at the end of a specific round
/// if the owner has at least `min_animals` of that species and legal housing
/// capacity for 1 newborn (e.g. A165 Pig Breeder: round 12, boar-only, >= 2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundEndExtraBreedRule {
    pub card_id: String,
    pub trigger_round: u8,
    pub species: Animal,
    #[serde(default = "default_breed_min_animals")]
    pub min_animals: u32,
    /// When `true`, the extra breed still resolves even if `trigger_round` is
    /// a harvest round.
    #[serde(default = "default_true")]
    pub allow_on_harvest_round: bool,
    #[serde(default = "default_true")]
    pub once_per_game: bool,
    #[serde(default)]
    pub triggered: bool,
}

fn default_breed_min_animals() -> u32 {
    2
}

fn default_true() -> bool {
    true
}

impl RoundEndExtraBreedRule {
    /// Canonical A165 (Pig Breeder / 猪飼い) rule: at the end of round 12,
    /// breed 1 boar if the owner has >= 2 boars and housing room.
    pub fn pig_breeder_a165() -> Self {
        Self {
            card_id: "A165".to_string(),
            trigger_round: 12,
            species: Animal::Boar,
            min_animals: 2,
            allow_on_harvest_round: true,
            once_per_game: true,
            triggered: false,
        }
    }
}

/// Outcome of evaluating a single [`RoundEndExtraBreedRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraBreedOutcome {
    pub card_id: String,
    pub species: Animal,
    /// `Some(dest)` when a newborn was placed, `None` when skipped (insufficient
    /// animals or no legal housing capacity).
    pub destination: Option<BirthDestination>,
}

/// Find the first legal non-discard housing destination for one animal of `species`.
pub fn find_housing_destination(player: &Player, species: Animal) -> Option<BirthDestination> {
    find_round_end_housing_destination(player, species, false)
}

fn find_round_end_housing_destination(
    player: &Player,
    species: Animal,
    a165_c089: bool,
) -> Option<BirthDestination> {
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal == Some(species) && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal.is_none() && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(index) = player.farm.iter().enumerate().find_map(|(index, cell)| {
        let available = if a165_c089 {
            crate::breeding::normal_birth_stable_free_space(player, index, species) > 0
        } else {
            cell.stable
                && matches!(cell.tile, Tile::Empty)
                && player.unfenced_stable_free_for(index, species) > 0
        };
        available.then_some(index)
    }) {
        return Some(BirthDestination::Stable(index));
    }
    if player.pet.is_none() {
        return Some(BirthDestination::Pet);
    }
    None
}

fn place_newborn_in_destination(
    player: &mut Player,
    species: Animal,
    dest: &BirthDestination,
    a165_c089: bool,
) -> Result<(), String> {
    match dest {
        BirthDestination::Pasture(id) => {
            let index = player
                .pastures
                .iter()
                .position(|p| p.id == *id)
                .ok_or_else(|| format!("extra breed pasture {id} not found"))?;
            let pasture = &player.pastures[index];
            if pasture.animal.is_some() && pasture.animal != Some(species) {
                return Err("different species cannot share a pasture".into());
            }
            if pasture.quantity >= player.pasture_capacity(pasture) {
                return Err("extra breed exceeds pasture capacity".into());
            }
            let target = &mut player.pastures[index];
            target.quantity += 1;
            target.animal = Some(species);
            Ok(())
        }
        BirthDestination::Stable(index) => {
            if a165_c089
                && crate::breeding::normal_birth_stable_free_space(player, *index, species) > 0
                && player.farm[*index].stable_animal == Some(species)
            {
                player.farm[*index].stable_extra += 1;
                return Ok(());
            }
            if !player.try_place_unfenced_stable(*index, species) {
                return Err("unfenced stable has no compatible capacity".into());
            }
            Ok(())
        }
        BirthDestination::Pet => {
            if player.pet.is_some() {
                return Err("house already contains a pet".into());
            }
            player.pet = Some(species);
            Ok(())
        }
        BirthDestination::Discard => {
            Err("extra breed requires housing capacity; discard is not allowed".into())
        }
        BirthDestination::Card(card_id) => {
            let definitions = &crate::cards::card_set_full_catalog_ref().definitions;
            crate::card_animal_hold::place(player, card_id, species, definitions)
                .map_err(|e| format!("cannot place extra breed newborn on card {card_id}: {e}"))
        }
    }
}

/// Evaluate and apply all matching [`RoundEndExtraBreedRule`]s on `player` for `round`.
///
/// `preferred_destinations` optionally maps `card_id -> BirthDestination` when a
/// caller wants to choose a specific housing slot; omitted entries use the default
/// deterministic housing order (same-species pasture -> empty pasture -> stable -> pet).
pub fn resolve_round_end_extra_breeds(
    player: &mut Player,
    round: u8,
    is_harvest_round: bool,
    preferred_destinations: &BTreeMap<String, BirthDestination>,
) -> Result<Vec<ExtraBreedOutcome>, String> {
    let mut snapshot = player.clone();
    let rule_count = snapshot.special_ops.round_end_extra_breeds.len();
    let mut outcomes = Vec::new();

    for idx in 0..rule_count {
        let rule = snapshot.special_ops.round_end_extra_breeds[idx].clone();
        if rule.trigger_round != round {
            continue;
        }
        if rule.once_per_game && rule.triggered {
            continue;
        }
        if is_harvest_round && !rule.allow_on_harvest_round {
            continue;
        }

        let eligible = snapshot.animal_count(rule.species) >= rule.min_animals;
        if !eligible {
            outcomes.push(ExtraBreedOutcome {
                card_id: rule.card_id,
                species: rule.species,
                destination: None,
            });
            continue;
        }

        // A165's printed round-12 breed uses the existing normal C089
        // single-stable residual capacity. Other rules keep their old contract.
        let a165_c089 = rule.card_id == "A165";
        let chosen = if let Some(dest) = preferred_destinations.get(&rule.card_id) {
            place_newborn_in_destination(&mut snapshot, rule.species, dest, a165_c089)?;
            Some(dest.clone())
        } else if let Some(dest) =
            find_round_end_housing_destination(&snapshot, rule.species, a165_c089)
        {
            place_newborn_in_destination(&mut snapshot, rule.species, &dest, a165_c089)?;
            Some(dest)
        } else {
            None
        };

        if chosen.is_some() && rule.once_per_game {
            snapshot.special_ops.round_end_extra_breeds[idx].triggered = true;
        }
        outcomes.push(ExtraBreedOutcome {
            card_id: rule.card_id,
            species: rule.species,
            destination: chosen,
        });
    }

    *player = snapshot;
    Ok(outcomes)
}

/// Idempotently register `rule` on `player`'s special-ops state. A rule with
/// the same `card_id` is left untouched (its `triggered` flag is preserved),
/// so deriving a registration from the owner's played cards can never reset a
/// fired once-per-game breed.
pub fn register_round_end_extra_breed_rule(player: &mut Player, rule: RoundEndExtraBreedRule) {
    if !player
        .special_ops
        .round_end_extra_breeds
        .iter()
        .any(|existing| existing.card_id == rule.card_id)
    {
        player.special_ops.round_end_extra_breeds.push(rule);
    }
}

// ============================================================================
// 2. Decline Improvement Action with Tiered Grant (B103 pattern)
// ============================================================================

/// Which kind of improvement action opportunity the player received.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementActionTier {
    /// Minor Improvement only (e.g. Meeting Place, Family Growth with Room).
    MinorOnly,
    /// Major or Minor Improvement (e.g. Major Improvement, House/Farm Redevelopment).
    MajorOrMinor,
}

/// Rule granting differentiated rewards when the owner declines an improvement
/// opportunity (e.g. B103 Field Merchant: 1 food for Minor, 1 vegetable for Major/Minor).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclineImprovementGrantRule {
    pub card_id: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub minor_only_reward: BTreeMap<Good, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub major_or_minor_reward: BTreeMap<Good, u32>,
    #[serde(default = "default_true")]
    pub optional: bool,
}

impl DeclineImprovementGrantRule {
    /// Canonical B103 (Field Merchant / 畑の取引人) rule:
    /// declining Minor Improvement grants 1 food; declining Major/Minor grants 1 vegetable.
    pub fn field_merchant_b103() -> Self {
        let mut minor_only_reward = BTreeMap::new();
        minor_only_reward.insert(Good::Food, 1);
        let mut major_or_minor_reward = BTreeMap::new();
        major_or_minor_reward.insert(Good::Vegetable, 1);
        Self {
            card_id: "B103".to_string(),
            minor_only_reward,
            major_or_minor_reward,
            optional: true,
        }
    }
}

/// Owner decision when an improvement opportunity is declined (or used).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclineImprovementChoice {
    pub tier: ImprovementActionTier,
    /// `true` when the player chooses NOT to play an improvement and claim decline grants.
    pub declined: bool,
    /// Optional explicit order/subset of rule `card_id`s to resolve.
    /// `None` applies all registered rules in registration order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activate_card_ids: Option<Vec<String>>,
}

/// Result of resolving decline-improvement grant rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclineImprovementOutcome {
    pub applied_cards: Vec<String>,
    pub granted: BTreeMap<Good, u32>,
}

/// Apply active [`DeclineImprovementGrantRule`]s when an improvement action is declined.
pub fn apply_decline_improvement_grants(
    player: &mut Player,
    choice: &DeclineImprovementChoice,
) -> Result<DeclineImprovementOutcome, String> {
    if !choice.declined {
        return Ok(DeclineImprovementOutcome::default());
    }

    let rules = &player.special_ops.decline_improvement_grants;
    let ordered_indices: Vec<usize> = match &choice.activate_card_ids {
        None => (0..rules.len()).collect(),
        Some(ids) => {
            let mut seen = BTreeSet::new();
            let mut indices = Vec::with_capacity(ids.len());
            for cid in ids {
                if !seen.insert(cid.as_str()) {
                    return Err(format!("duplicate decline-improvement card id '{cid}'"));
                }
                let pos = rules
                    .iter()
                    .position(|r| r.card_id == *cid)
                    .ok_or_else(|| format!("unknown decline-improvement card id '{cid}'"))?;
                indices.push(pos);
            }
            indices
        }
    };

    let mut outcome = DeclineImprovementOutcome::default();
    let mut snapshot = player.clone();
    for idx in ordered_indices {
        let rule = snapshot.special_ops.decline_improvement_grants[idx].clone();
        let reward = match choice.tier {
            ImprovementActionTier::MinorOnly => &rule.minor_only_reward,
            ImprovementActionTier::MajorOrMinor => &rule.major_or_minor_reward,
        };
        for (&good, &amount) in reward {
            if amount > 0 {
                snapshot.supply.gain(good, amount);
                *outcome.granted.entry(good).or_default() += amount;
            }
        }
        outcome.applied_cards.push(rule.card_id);
    }

    *player = snapshot;
    Ok(outcome)
}

// ============================================================================
// 3. Accumulated-Space-Funded Occupation Cost Payment (B155 pattern)
// ============================================================================

/// Rule allowing the owner to pay an occupation's food cost using food
/// accumulated on a specific board space (e.g. B155 Art Teacher: `Space::TravelingPlayers`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceFundedOccupationCostRule {
    pub card_id: String,
    pub source_space: Space,
    #[serde(default = "default_true")]
    pub optional: bool,
}

impl SpaceFundedOccupationCostRule {
    /// Canonical B155 (Art Teacher / 美術教師) rule:
    /// occupation food costs may be paid from `Space::TravelingPlayers`.
    pub fn art_teacher_b155() -> Self {
        Self {
            card_id: "B155".to_string(),
            source_space: Space::TravelingPlayers,
            optional: true,
        }
    }
}

/// Breakdown of how an occupation food cost is funded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccupationSpacePaymentPlan {
    pub source_space: Option<Space>,
    pub from_space: u32,
    pub from_supply: u32,
}

/// Check whether `player` can pay an occupation food `fee` combining `player.supply.food`
/// with food accumulated on eligible spaces from `player.special_ops.space_funded_occupation_costs`.
pub fn can_pay_occupation_cost_with_space(
    player: &Player,
    accumulations: &BTreeMap<Space, u32>,
    fee: u32,
) -> bool {
    resolve_occupation_cost_payment(player, accumulations, fee, None).is_ok()
}

/// Compute a legal [`OccupationSpacePaymentPlan`] without mutating state.
///
/// When `preferred_from_space` is `Some(n)`, exactly `n` food is drawn from the first
/// eligible space (and `fee - n` from `player.supply.food`). When `None`, the engine
/// draws as much as needed (up to `fee`) from the first eligible space, then pays the
/// remainder from `player.supply.food`.
pub fn resolve_occupation_cost_payment(
    player: &Player,
    accumulations: &BTreeMap<Space, u32>,
    fee: u32,
    preferred_from_space: Option<u32>,
) -> Result<OccupationSpacePaymentPlan, String> {
    if fee == 0 {
        if let Some(req) = preferred_from_space {
            if req > 0 {
                return Err("preferred space payment exceeds zero occupation fee".into());
            }
        }
        return Ok(OccupationSpacePaymentPlan {
            source_space: None,
            from_space: 0,
            from_supply: 0,
        });
    }

    let rules = &player.special_ops.space_funded_occupation_costs;
    if rules.is_empty() {
        if let Some(req) = preferred_from_space {
            if req > 0 {
                return Err("no accumulated-space occupation funding rule active".into());
            }
        }
        if player.supply.food < fee {
            return Err("insufficient supply food for occupation cost".into());
        }
        return Ok(OccupationSpacePaymentPlan {
            source_space: None,
            from_space: 0,
            from_supply: fee,
        });
    }

    let source_space = rules[0].source_space;
    let avail_space = accumulations.get(&source_space).copied().unwrap_or(0);
    let from_space = match preferred_from_space {
        Some(req) => {
            if req > fee {
                return Err("preferred space payment exceeds occupation fee".into());
            }
            if req > avail_space {
                return Err(format!(
                    "insufficient accumulated food on {source_space:?}: needed {req}, available {avail_space}"
                ));
            }
            req
        }
        None => fee.min(avail_space),
    };
    let from_supply = fee - from_space;
    if player.supply.food < from_supply {
        return Err(format!(
            "insufficient combined food for occupation cost: fee {fee}, space {from_space}, supply {}",
            player.supply.food
        ));
    }

    Ok(OccupationSpacePaymentPlan {
        source_space: if from_space > 0 {
            Some(source_space)
        } else {
            None
        },
        from_space,
        from_supply,
    })
}

/// Pay an occupation food `fee` by deducting from the eligible accumulated space and
/// `player.supply.food`. Atomic on error.
pub fn pay_occupation_cost_with_space(
    player: &mut Player,
    accumulations: &mut BTreeMap<Space, u32>,
    fee: u32,
    preferred_from_space: Option<u32>,
) -> Result<OccupationSpacePaymentPlan, String> {
    let plan = resolve_occupation_cost_payment(player, accumulations, fee, preferred_from_space)?;
    if plan.from_supply > 0 {
        player.supply.pay(Good::Food, plan.from_supply)?;
    }
    if let Some(space) = plan.source_space {
        let current = accumulations.get(&space).copied().unwrap_or(0);
        let remaining = current
            .checked_sub(plan.from_space)
            .ok_or_else(|| "accumulated space underflow".to_string())?;
        if remaining == 0 {
            accumulations.remove(&space);
        } else {
            accumulations.insert(space, remaining);
        }
    }
    Ok(plan)
}

// ============================================================================
// 4. Fixed-Ratio Wood-to-Food Improvement Cost Substitution (D117 pattern)
// ============================================================================

/// Whether the improvement being played is a Minor or Major improvement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementCostTarget {
    Minor,
    Major,
}

/// Fixed-ratio substitution rule where up to `max_from_units` of `material_from`
/// in an improvement cost can be replaced by a flat `to_units` of `material_to`
/// (e.g. D117 Wood Expert: up to 2 wood substituted with 1 food on Minor or Major).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedRatioCostSubstitutionRule {
    pub card_id: String,
    pub material_from: Good,
    pub max_from_units: u32,
    pub material_to: Good,
    pub to_units: u32,
    #[serde(default = "default_true")]
    pub applies_to_minor: bool,
    #[serde(default = "default_true")]
    pub applies_to_major: bool,
}

impl FixedRatioCostSubstitutionRule {
    /// Canonical D117 (Wood Expert / 木の専門家) rule:
    /// whenever playing a Minor or Major improvement, substitute up to 2 wood with 1 food.
    pub fn wood_expert_d117() -> Self {
        Self {
            card_id: "D117".to_string(),
            material_from: Good::Wood,
            max_from_units: 2,
            material_to: Good::Food,
            to_units: 1,
            applies_to_minor: true,
            applies_to_major: true,
        }
    }

    pub fn applies_to(&self, target: ImprovementCostTarget) -> bool {
        match target {
            ImprovementCostTarget::Minor => self.applies_to_minor,
            ImprovementCostTarget::Major => self.applies_to_major,
        }
    }
}

/// Resolved payment plan after applying fixed-ratio improvement cost substitutions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedRatioSubstitutionPlan {
    pub applied_cards: Vec<String>,
    pub substituted_from_units: u32,
    pub paid_to_units: u32,
    pub actual_payment: BTreeMap<Good, u32>,
}

/// Resolve an improvement's `base_costs` using active [`FixedRatioCostSubstitutionRule`]s.
///
/// - When `requested_substitutions` is `Some(list)`, each `(card_id, units)` entry
///   explicitly specifies how many units of `material_from` (1..=max_from_units) to
///   substitute using that rule, in exact caller-specified order. Passing `Some(&[])`
///   declines all substitutions.
/// - When `requested_substitutions` is `None`, the engine automatically applies active
///   rules in registration order whenever `player.supply` has a shortfall of
///   `material_from` and enough `material_to` (without double-spending goods needed
///   by base costs).
pub fn resolve_fixed_ratio_improvement_cost(
    player: &Player,
    target: ImprovementCostTarget,
    base_costs: &BTreeMap<Good, u32>,
    requested_substitutions: Option<&[(String, u32)]>,
) -> Result<FixedRatioSubstitutionPlan, String> {
    let mut payment: BTreeMap<Good, u32> = base_costs
        .iter()
        .filter(|&(_, &amt)| amt > 0)
        .map(|(&g, &amt)| (g, amt))
        .collect();
    let rules = &player.special_ops.fixed_ratio_improvement_substitutions;

    let mut applied_cards = Vec::new();
    let mut substituted_from_units = 0u32;
    let mut paid_to_units = 0u32;

    if let Some(requests) = requested_substitutions {
        let mut used_cards = BTreeSet::new();
        for (card_id, units) in requests {
            if *units == 0 {
                continue;
            }
            if !used_cards.insert(card_id.as_str()) {
                return Err(format!(
                    "duplicate fixed-ratio substitution card '{card_id}'"
                ));
            }
            let rule = rules
                .iter()
                .find(|r| r.card_id == *card_id)
                .ok_or_else(|| format!("unknown fixed-ratio substitution card '{card_id}'"))?;
            if !rule.applies_to(target) {
                return Err(format!(
                    "substitution card '{card_id}' does not apply to {target:?} improvements"
                ));
            }
            if *units > rule.max_from_units {
                return Err(format!(
                    "requested substitution {units} exceeds cap {} for '{card_id}'",
                    rule.max_from_units
                ));
            }
            let current_from = payment.get(&rule.material_from).copied().unwrap_or(0);
            if *units > current_from {
                return Err(format!(
                    "requested substitution {units} exceeds remaining {:?} cost {current_from}",
                    rule.material_from
                ));
            }
            let new_from = current_from - *units;
            if new_from == 0 {
                payment.remove(&rule.material_from);
            } else {
                payment.insert(rule.material_from, new_from);
            }
            *payment.entry(rule.material_to).or_default() += rule.to_units;
            applied_cards.push(card_id.clone());
            substituted_from_units += *units;
            paid_to_units += rule.to_units;
        }
    } else {
        for rule in rules {
            if !rule.applies_to(target) {
                continue;
            }
            let required_from = payment.get(&rule.material_from).copied().unwrap_or(0);
            if required_from == 0 {
                continue;
            }
            let supply_from = player.supply.get(rule.material_from);
            if supply_from >= required_from {
                continue;
            }
            let shortfall = required_from - supply_from;
            let replace_units = shortfall.min(rule.max_from_units).min(required_from);
            let current_to_needed = payment.get(&rule.material_to).copied().unwrap_or(0);
            if player.supply.get(rule.material_to) < current_to_needed + rule.to_units {
                continue;
            }
            let new_from = required_from - replace_units;
            if new_from == 0 {
                payment.remove(&rule.material_from);
            } else {
                payment.insert(rule.material_from, new_from);
            }
            *payment.entry(rule.material_to).or_default() += rule.to_units;
            applied_cards.push(rule.card_id.clone());
            substituted_from_units += replace_units;
            paid_to_units += rule.to_units;
        }
    }

    for (&good, &amount) in &payment {
        if player.supply.get(good) < amount {
            return Err(format!(
                "insufficient {good:?} for improvement cost: needed {amount}, have {}",
                player.supply.get(good)
            ));
        }
    }

    Ok(FixedRatioSubstitutionPlan {
        applied_cards,
        substituted_from_units,
        paid_to_units,
        actual_payment: payment,
    })
}

/// Pay an improvement's `base_costs` from `player.supply`, applying fixed-ratio
/// substitutions. Atomic on error.
pub fn pay_fixed_ratio_improvement_cost(
    player: &mut Player,
    target: ImprovementCostTarget,
    base_costs: &BTreeMap<Good, u32>,
    requested_substitutions: Option<&[(String, u32)]>,
) -> Result<FixedRatioSubstitutionPlan, String> {
    let plan =
        resolve_fixed_ratio_improvement_cost(player, target, base_costs, requested_substitutions)?;
    for (&good, &amount) in &plan.actual_payment {
        player.supply.pay(good, amount)?;
    }
    Ok(plan)
}

// ============================================================================
// 5. Post-Day-Laborer Distinct Building-Resource Exchange (E082 pattern)
// ============================================================================

/// Returns `true` for the four Agricola building resources (Wood, Clay, Reed, Stone).
pub fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Rule allowing the owner to swap `give_amount` of a building resource for
/// `receive_amount` of a distinct building resource after using `trigger_space`
/// (e.g. E082 Profiteering: after `Space::DayLaborer`, swap 1 building resource
/// for 1 different building resource).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostSpaceBuildingResourceExchangeRule {
    pub card_id: String,
    pub trigger_space: Space,
    #[serde(default = "default_one")]
    pub give_amount: u32,
    #[serde(default = "default_one")]
    pub receive_amount: u32,
    #[serde(default = "default_true")]
    pub require_distinct: bool,
    #[serde(default = "default_true")]
    pub optional: bool,
}

fn default_one() -> u32 {
    1
}

impl PostSpaceBuildingResourceExchangeRule {
    /// Canonical E082 (Profiteering / 不当利得) rule:
    /// after using `Space::DayLaborer`, optionally swap 1 building resource for
    /// 1 distinct building resource.
    pub fn profiteering_e082() -> Self {
        Self {
            card_id: "E082".to_string(),
            trigger_space: Space::DayLaborer,
            give_amount: 1,
            receive_amount: 1,
            require_distinct: true,
            optional: true,
        }
    }
}

/// Register the printed special-ops rules that start working when a card is
/// played. Called from the play dispatcher (`card_events::dispatch_play`)
/// once the played card's own on-play effects have resolved. Idempotent: a
/// card id that already has its rule registered is skipped, so replays and
/// repeated play paths cannot double-register a rule. The state is excluded
/// from `PlayerHashMaterialV5`, so registration never moves the
/// `LOG_VERSION=5` state hash.
pub fn register_played_card_special_ops(player: &mut Player, card_id: &str) {
    if card_id == "B103"
        && !player
            .special_ops
            .decline_improvement_grants
            .iter()
            .any(|rule| rule.card_id == "B103")
    {
        player
            .special_ops
            .decline_improvement_grants
            .push(DeclineImprovementGrantRule::field_merchant_b103());
    }
    if card_id == "E082"
        && !player
            .special_ops
            .post_space_building_exchanges
            .iter()
            .any(|rule| rule.card_id == "E082")
    {
        player
            .special_ops
            .post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule::profiteering_e082());
    }
}

/// Owner choice for a single post-space building-resource exchange.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingResourceExchangeChoice {
    pub card_id: String,
    pub give: Good,
    pub receive: Good,
}

/// Validate a single building-resource exchange choice against `player`, `space`, and `rule`.
pub fn validate_building_resource_exchange(
    player: &Player,
    space: Space,
    rule: &PostSpaceBuildingResourceExchangeRule,
    choice: &BuildingResourceExchangeChoice,
) -> Result<(), String> {
    if space != rule.trigger_space {
        return Err(format!(
            "exchange card '{}' triggers on {:?}, not {:?}",
            rule.card_id, rule.trigger_space, space
        ));
    }
    if !is_building_resource(choice.give) {
        return Err(format!(
            "{:?} is not a building resource (wood/clay/reed/stone)",
            choice.give
        ));
    }
    if !is_building_resource(choice.receive) {
        return Err(format!(
            "{:?} is not a building resource (wood/clay/reed/stone)",
            choice.receive
        ));
    }
    if rule.require_distinct && choice.give == choice.receive {
        return Err(format!(
            "exchange card '{}' requires distinct building resources (got {:?} -> {:?})",
            rule.card_id, choice.give, choice.receive
        ));
    }
    if player.supply.get(choice.give) < rule.give_amount {
        return Err(format!(
            "insufficient {:?} for exchange: needed {}, have {}",
            choice.give,
            rule.give_amount,
            player.supply.get(choice.give)
        ));
    }
    Ok(())
}

/// Apply zero or more post-space building-resource exchanges in caller-specified order.
///
/// An empty `choices` slice represents the owner declining all optional exchanges.
/// Validation and execution are atomic: if a later choice fails, `player` is left unchanged.
pub fn apply_post_space_building_resource_exchanges(
    player: &mut Player,
    space: Space,
    choices: &[BuildingResourceExchangeChoice],
) -> Result<Vec<BuildingResourceExchangeChoice>, String> {
    if choices.is_empty() {
        return Ok(Vec::new());
    }

    let mut snapshot = player.clone();
    let mut used_cards = BTreeSet::new();
    let mut applied = Vec::with_capacity(choices.len());

    for choice in choices {
        if !used_cards.insert(choice.card_id.as_str()) {
            return Err(format!(
                "duplicate post-space building-resource exchange card '{}'",
                choice.card_id
            ));
        }
        let rule = snapshot
            .special_ops
            .post_space_building_exchanges
            .iter()
            .find(|r| r.card_id == choice.card_id)
            .cloned()
            .ok_or_else(|| {
                format!(
                    "unknown post-space building-resource exchange card '{}'",
                    choice.card_id
                )
            })?;
        validate_building_resource_exchange(&snapshot, space, &rule, choice)?;
        snapshot.supply.pay(choice.give, rule.give_amount)?;
        snapshot.supply.gain(choice.receive, rule.receive_amount);
        applied.push(choice.clone());
    }

    *player = snapshot;
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game, Improvement, Pasture};

    fn player_with_boar_pasture(boars: u32, pasture_cells: Vec<usize>) -> Player {
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: pasture_cells,
            animal: if boars > 0 { Some(Animal::Boar) } else { None },
            quantity: boars,
        });
        p
    }

    // ---- 1. A165 Round-End Extra Breeding ----

    #[test]
    fn a165_real_round_twelve_breed_uses_c089_residual_boar_capacity() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, AnimalPlan, Detail};

        let set = card_set_for_game(4, true);
        let mut game = (1..=50000)
            .find_map(|seed| {
                let game = Game::with_cards(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: true,
                    },
                    set.clone(),
                )
                .unwrap();
                let hand = &game.cards.hands[game.public.start_player];
                (hand.iter().any(|id| id == "C089") && hand.iter().any(|id| id == "A165"))
                    .then_some(game)
            })
            .expect("ordinary four-player starting hand containing C089 and A165");
        let owner = game.public.start_player;
        let filler = |game: &mut Game| {
            let legal = game.legal_spaces();
            let space = [
                Space::Fishing,
                Space::TravelingPlayers,
                Space::ClayPit,
                Space::ReedBank,
                Space::Grove,
                Space::Hollow,
                Space::Copse,
                Space::GrainSeeds,
                Space::Forest,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("ordinary unused resource action");
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        };

        // No injected cards, resources, animals or round state. The owner
        // is the normal drawn starter and never takes Meeting Place.
        for round in 1..=11 {
            assert_eq!(game.public.round, round);
            while game.public.round == round {
                if game.public.active_player != owner {
                    filler(&mut game);
                    continue;
                }
                let first = game.public.workers_placed[owner] == 0;
                let (space, detail) = match (round, first) {
                    (1, true) => (Space::Forest, Detail::None),
                    (1, false) => (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "C089".into(),
                        },
                    ),
                    (2, false) => (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "A165".into(),
                        },
                    ),
                    (5, false) => {
                        let pile = game.public.animal_accumulations[&Space::SheepMarket];
                        let mut plan = AnimalPlan::discard_all(Animal::Sheep, pile - 1);
                        plan.pet = true;
                        (Space::SheepMarket, Detail::Animals(plan))
                    }
                    (_, true) => (Space::DayLaborer, Detail::None),
                    _ => {
                        filler(&mut game);
                        continue;
                    }
                };
                game.apply(Action { space, detail }).unwrap();
            }
        }
        let player = &game.public.players[owner];
        let stable = player.farm.iter().position(|cell| cell.stable).unwrap();
        assert_eq!(game.public.round, 12);
        assert!(player.played_cards.iter().any(|id| id == "A165"));
        assert_eq!(player.farm[stable].stable_animal, Some(Animal::Boar));
        assert_eq!(player.farm[stable].stable_extra, 0);
        assert_eq!(player.pet, Some(Animal::Sheep));
        assert_eq!(player.animal_count(Animal::Boar), 1);

        // Market purchase leaves either exactly one slot or no slot.
        // The actual round-end dispatch must breed only the first case.
        for market_boars in [1, 2] {
            let mut branch = game.clone();
            while branch.public.round == 12 {
                if branch.public.active_player != owner {
                    filler(&mut branch);
                    continue;
                }
                if branch.public.workers_placed[owner] == 0 {
                    branch
                        .apply(Action {
                            space: Space::DayLaborer,
                            detail: Detail::None,
                        })
                        .unwrap();
                } else {
                    let pile = branch.public.animal_accumulations[&Space::PigMarket];
                    assert!(pile >= market_boars);
                    let mut plan = AnimalPlan::discard_all(Animal::Boar, pile - market_boars);
                    plan.to_stables = vec![stable; market_boars as usize];
                    branch
                        .apply(Action {
                            space: Space::PigMarket,
                            detail: Detail::Animals(plan),
                        })
                        .unwrap();
                    let player = &branch.public.players[owner];
                    assert_eq!(player.animal_count(Animal::Boar), 1 + market_boars);
                    assert_eq!(player.farm[stable].stable_extra, market_boars);
                    assert_eq!(player.pet, Some(Animal::Sheep));
                }
            }
            assert_eq!(branch.public.round, 13);
            let player = &branch.public.players[owner];
            assert_eq!(player.animal_count(Animal::Boar), 3);
            assert_eq!(player.farm[stable].stable_extra, 2);
            assert_eq!(player.pet, Some(Animal::Sheep));
            let rule = player
                .special_ops
                .round_end_extra_breeds
                .iter()
                .find(|rule| rule.card_id == "A165")
                .unwrap();
            assert_eq!(rule.triggered, market_boars == 1);
            let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(loaded.public, branch.public);
            assert_eq!(loaded.state_hash(), branch.state_hash());
        }
    }

    #[test]
    fn a165_breeds_boar_only_on_round_12_and_respects_once_per_game() {
        // 2-cell pasture => capacity 4; 2 boars present, plus 2 sheep in another pasture.
        let mut p = player_with_boar_pasture(2, vec![0, 1]);
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![2, 3],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        p.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());

        // Round 11: does not fire.
        let r11 = resolve_round_end_extra_breeds(&mut p, 11, false, &BTreeMap::new()).unwrap();
        assert!(r11.is_empty());
        assert_eq!(p.animal_count(Animal::Boar), 2);
        assert_eq!(p.animal_count(Animal::Sheep), 2);

        // Round 12 (even if flagged as harvest round): breeds 1 boar, not sheep.
        let r12 = resolve_round_end_extra_breeds(&mut p, 12, true, &BTreeMap::new()).unwrap();
        assert_eq!(r12.len(), 1);
        assert_eq!(r12[0].card_id, "A165");
        assert_eq!(r12[0].species, Animal::Boar);
        assert_eq!(r12[0].destination, Some(BirthDestination::Pasture(0)));
        assert_eq!(p.animal_count(Animal::Boar), 3);
        assert_eq!(p.animal_count(Animal::Sheep), 2);

        // Second call on round 12 does not double-fire (once_per_game).
        let repeat = resolve_round_end_extra_breeds(&mut p, 12, true, &BTreeMap::new()).unwrap();
        assert!(repeat.is_empty());
        assert_eq!(p.animal_count(Animal::Boar), 3);
    }

    #[test]
    fn a165_skips_when_under_threshold_or_no_housing_capacity() {
        // Under threshold (1 boar).
        let mut p1 = player_with_boar_pasture(1, vec![0, 1]);
        p1.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());
        let out1 = resolve_round_end_extra_breeds(&mut p1, 12, false, &BTreeMap::new()).unwrap();
        assert_eq!(out1[0].destination, None);
        assert_eq!(p1.animal_count(Animal::Boar), 1);

        // At threshold (2 boars) but 1-cell pasture is full (cap 2) and pet is occupied.
        let mut p2 = player_with_boar_pasture(2, vec![0]);
        p2.pet = Some(Animal::Sheep);
        p2.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());
        let out2 = resolve_round_end_extra_breeds(&mut p2, 12, false, &BTreeMap::new()).unwrap();
        assert_eq!(out2[0].destination, None);
        assert_eq!(p2.animal_count(Animal::Boar), 2);
    }

    #[test]
    fn extra_breed_rejects_discard_and_supports_multi_rule_order() {
        let mut p = player_with_boar_pasture(2, vec![0, 1]);
        p.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());
        p.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule {
                card_id: "EXTRA_BOAR_2".to_string(),
                trigger_round: 12,
                species: Animal::Boar,
                min_animals: 2,
                allow_on_harvest_round: true,
                once_per_game: true,
                triggered: false,
            });

        // Explicit Discard destination must be rejected without mutating player.
        let mut bad_prefs = BTreeMap::new();
        bad_prefs.insert("A165".to_string(), BirthDestination::Discard);
        assert!(resolve_round_end_extra_breeds(&mut p, 12, false, &bad_prefs).is_err());
        assert_eq!(p.animal_count(Animal::Boar), 2);

        // Two rules fill the 4-capacity pasture from 2 -> 3 -> 4 in order.
        let out = resolve_round_end_extra_breeds(&mut p, 12, false, &BTreeMap::new()).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].card_id, "A165");
        assert_eq!(out[1].card_id, "EXTRA_BOAR_2");
        assert_eq!(p.animal_count(Animal::Boar), 4);
    }

    // ---- 2. B103 Decline Improvement Action with Tiered Grant ----

    #[test]
    fn b103_grants_tiered_rewards_on_decline_and_noop_when_not_declined() {
        let mut p = Player::new(0, 0);
        p.special_ops
            .decline_improvement_grants
            .push(DeclineImprovementGrantRule::field_merchant_b103());

        // Not declined => no reward.
        let no_decline = apply_decline_improvement_grants(
            &mut p,
            &DeclineImprovementChoice {
                tier: ImprovementActionTier::MajorOrMinor,
                declined: false,
                activate_card_ids: None,
            },
        )
        .unwrap();
        assert!(no_decline.applied_cards.is_empty());
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.vegetable, 0);

        // Decline MinorOnly => +1 food.
        let minor = apply_decline_improvement_grants(
            &mut p,
            &DeclineImprovementChoice {
                tier: ImprovementActionTier::MinorOnly,
                declined: true,
                activate_card_ids: None,
            },
        )
        .unwrap();
        assert_eq!(minor.applied_cards, vec!["B103"]);
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.vegetable, 0);

        // Decline MajorOrMinor => +1 vegetable.
        let major = apply_decline_improvement_grants(
            &mut p,
            &DeclineImprovementChoice {
                tier: ImprovementActionTier::MajorOrMinor,
                declined: true,
                activate_card_ids: None,
            },
        )
        .unwrap();
        assert_eq!(major.applied_cards, vec!["B103"]);
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.vegetable, 1);
    }

    #[test]
    fn decline_improvement_respects_multi_effect_order_and_rejects_duplicates() {
        let mut p = Player::new(0, 0);
        p.special_ops
            .decline_improvement_grants
            .push(DeclineImprovementGrantRule::field_merchant_b103());
        let mut second_minor = BTreeMap::new();
        second_minor.insert(Good::Wood, 1);
        p.special_ops
            .decline_improvement_grants
            .push(DeclineImprovementGrantRule {
                card_id: "CUSTOM_DECLINE".to_string(),
                minor_only_reward: second_minor,
                major_or_minor_reward: BTreeMap::new(),
                optional: true,
            });

        // Duplicate id fails cleanly.
        assert!(apply_decline_improvement_grants(
            &mut p,
            &DeclineImprovementChoice {
                tier: ImprovementActionTier::MinorOnly,
                declined: true,
                activate_card_ids: Some(vec!["B103".into(), "B103".into()]),
            },
        )
        .is_err());
        assert_eq!(p.supply.food, 0);

        // Explicit reverse order.
        let out = apply_decline_improvement_grants(
            &mut p,
            &DeclineImprovementChoice {
                tier: ImprovementActionTier::MinorOnly,
                declined: true,
                activate_card_ids: Some(vec!["CUSTOM_DECLINE".into(), "B103".into()]),
            },
        )
        .unwrap();
        assert_eq!(out.applied_cards, vec!["CUSTOM_DECLINE", "B103"]);
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.food, 1);
    }

    // ---- 3. B155 Accumulated-Space-Funded Occupation Cost Payment ----

    #[test]
    fn b155_pays_occupation_cost_from_traveling_players_and_supply() {
        let mut p = Player::new(0, 1);
        p.special_ops
            .space_funded_occupation_costs
            .push(SpaceFundedOccupationCostRule::art_teacher_b155());
        let mut acc = BTreeMap::new();
        acc.insert(Space::TravelingPlayers, 1);

        assert!(can_pay_occupation_cost_with_space(&p, &acc, 2));
        assert!(!can_pay_occupation_cost_with_space(&p, &acc, 3));

        // Combined payment: 1 from TravelingPlayers + 1 from supply.
        let plan = pay_occupation_cost_with_space(&mut p, &mut acc, 2, None).unwrap();
        assert_eq!(plan.source_space, Some(Space::TravelingPlayers));
        assert_eq!(plan.from_space, 1);
        assert_eq!(plan.from_supply, 1);
        assert_eq!(p.supply.food, 0);
        assert!(!acc.contains_key(&Space::TravelingPlayers));
    }

    #[test]
    fn b155_supports_preferred_split_and_rejects_insufficient_or_inactive() {
        let mut p = Player::new(0, 1);
        let mut acc = BTreeMap::new();
        acc.insert(Space::TravelingPlayers, 3);

        // Without rule active, cannot draw from TravelingPlayers.
        assert!(pay_occupation_cost_with_space(&mut p, &mut acc, 2, None).is_err());
        assert_eq!(p.supply.food, 1);
        assert_eq!(acc.get(&Space::TravelingPlayers), Some(&3));

        // Activate B155 and request only 1 from space + 1 from supply.
        p.special_ops
            .space_funded_occupation_costs
            .push(SpaceFundedOccupationCostRule::art_teacher_b155());
        let plan = pay_occupation_cost_with_space(&mut p, &mut acc, 2, Some(1)).unwrap();
        assert_eq!(plan.from_space, 1);
        assert_eq!(plan.from_supply, 1);
        assert_eq!(p.supply.food, 0);
        assert_eq!(acc.get(&Space::TravelingPlayers), Some(&2));

        // Insufficient combined food (0 supply + 2 space < 3 fee) leaves state untouched.
        assert!(pay_occupation_cost_with_space(&mut p, &mut acc, 3, None).is_err());
        assert_eq!(p.supply.food, 0);
        assert_eq!(acc.get(&Space::TravelingPlayers), Some(&2));
    }

    // ---- 4. D117 Fixed-Ratio Wood-to-Food Improvement Cost Substitution ----

    #[test]
    fn d117_substitutes_up_to_2_wood_with_1_food_on_minor_and_major() {
        // Minor improvement costing 3 wood: pay 1 wood + 1 food.
        let mut p = Player::new(0, 1);
        p.supply.wood = 1;
        p.special_ops
            .fixed_ratio_improvement_substitutions
            .push(FixedRatioCostSubstitutionRule::wood_expert_d117());

        let mut minor_cost = BTreeMap::new();
        minor_cost.insert(Good::Wood, 3);
        let minor_plan = pay_fixed_ratio_improvement_cost(
            &mut p,
            ImprovementCostTarget::Minor,
            &minor_cost,
            None,
        )
        .unwrap();
        assert_eq!(minor_plan.substituted_from_units, 2);
        assert_eq!(minor_plan.paid_to_units, 1);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.food, 0);

        // Major improvement (Joinery: 2 wood + 2 stone): substitute 2 wood with 1 food.
        p.supply.food = 1;
        p.supply.stone = 2;
        let joinery_cost: BTreeMap<Good, u32> = Improvement::Joinery.cost().into_iter().collect();
        let major_plan = pay_fixed_ratio_improvement_cost(
            &mut p,
            ImprovementCostTarget::Major,
            &joinery_cost,
            None,
        )
        .unwrap();
        assert_eq!(major_plan.substituted_from_units, 2);
        assert_eq!(major_plan.paid_to_units, 1);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn d117_handles_1_wood_cost_decline_and_no_double_spend() {
        let mut p = Player::new(0, 1);
        p.special_ops
            .fixed_ratio_improvement_substitutions
            .push(FixedRatioCostSubstitutionRule::wood_expert_d117());

        // Cost is 2 wood + 1 food, player only has 1 food => cannot double-spend food!
        let mut wood_and_food = BTreeMap::new();
        wood_and_food.insert(Good::Wood, 2);
        wood_and_food.insert(Good::Food, 1);
        assert!(pay_fixed_ratio_improvement_cost(
            &mut p,
            ImprovementCostTarget::Minor,
            &wood_and_food,
            None,
        )
        .is_err());
        assert_eq!(p.supply.food, 1);

        // Cost is 1 wood: "up to 2 wood" allows replacing 1 wood with 1 food.
        let mut one_wood = BTreeMap::new();
        one_wood.insert(Good::Wood, 1);
        let plan =
            pay_fixed_ratio_improvement_cost(&mut p, ImprovementCostTarget::Minor, &one_wood, None)
                .unwrap();
        assert_eq!(plan.substituted_from_units, 1);
        assert_eq!(plan.paid_to_units, 1);
        assert_eq!(p.supply.food, 0);

        // Declining substitution (Some(&[])) pays full wood.
        p.supply.wood = 2;
        p.supply.food = 1;
        let mut two_wood = BTreeMap::new();
        two_wood.insert(Good::Wood, 2);
        let declined = pay_fixed_ratio_improvement_cost(
            &mut p,
            ImprovementCostTarget::Minor,
            &two_wood,
            Some(&[]),
        )
        .unwrap();
        assert_eq!(declined.substituted_from_units, 0);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.food, 1);
    }

    // ---- 5. E082 Post-Day-Laborer Distinct Building-Resource Exchange ----

    #[test]
    fn e082_swaps_distinct_building_resource_and_rejects_illegal_swaps() {
        let mut p = Player::new(0, 2);
        p.supply.wood = 1;
        p.special_ops
            .post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule::profiteering_e082());

        // Declining (empty slice) is legal and leaves supply unchanged.
        let declined =
            apply_post_space_building_resource_exchanges(&mut p, Space::DayLaborer, &[]).unwrap();
        assert!(declined.is_empty());
        assert_eq!(p.supply.wood, 1);

        // Same-type swap rejected.
        assert!(apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[BuildingResourceExchangeChoice {
                card_id: "E082".into(),
                give: Good::Wood,
                receive: Good::Wood,
            }],
        )
        .is_err());

        // Non-building resource rejected.
        assert!(apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[BuildingResourceExchangeChoice {
                card_id: "E082".into(),
                give: Good::Food,
                receive: Good::Stone,
            }],
        )
        .is_err());

        // Wrong space rejected.
        assert!(apply_post_space_building_resource_exchanges(
            &mut p,
            Space::Forest,
            &[BuildingResourceExchangeChoice {
                card_id: "E082".into(),
                give: Good::Wood,
                receive: Good::Stone,
            }],
        )
        .is_err());

        // Legal swap: 1 Wood -> 1 Stone on DayLaborer.
        let applied = apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[BuildingResourceExchangeChoice {
                card_id: "E082".into(),
                give: Good::Wood,
                receive: Good::Stone,
            }],
        )
        .unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.stone, 1);
    }

    #[test]
    fn e082_multi_effect_order_and_atomic_rollback() {
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.special_ops
            .post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule::profiteering_e082());
        p.special_ops
            .post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule {
                card_id: "E082_CHAIN".into(),
                trigger_space: Space::DayLaborer,
                give_amount: 1,
                receive_amount: 1,
                require_distinct: true,
                optional: true,
            });

        // Failure on second choice rolls back the first cleanly.
        assert!(apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[
                BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Wood,
                    receive: Good::Clay,
                },
                BuildingResourceExchangeChoice {
                    card_id: "E082_CHAIN".into(),
                    give: Good::Reed, // player has 0 reed
                    receive: Good::Stone,
                },
            ],
        )
        .is_err());
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.clay, 0);

        // Chained order: Wood -> Clay, then Clay -> Stone.
        let applied = apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[
                BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Wood,
                    receive: Good::Clay,
                },
                BuildingResourceExchangeChoice {
                    card_id: "E082_CHAIN".into(),
                    give: Good::Clay,
                    receive: Good::Stone,
                },
            ],
        )
        .unwrap();
        assert_eq!(applied.len(), 2);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.stone, 1);
    }

    #[test]
    fn e082_play_registration_is_idempotent_and_id_gated() {
        // Other cards register nothing.
        let mut p = Player::new(0, 0);
        register_played_card_special_ops(&mut p, "E121");
        assert!(p.special_ops.post_space_building_exchanges.is_empty());

        // Playing E082 registers exactly the canonical Profiteering rule.
        register_played_card_special_ops(&mut p, "E082");
        assert_eq!(
            p.special_ops.post_space_building_exchanges,
            vec![PostSpaceBuildingResourceExchangeRule::profiteering_e082()]
        );

        // Repeated registration (replay / second play path) must not duplicate.
        register_played_card_special_ops(&mut p, "E082");
        assert_eq!(p.special_ops.post_space_building_exchanges.len(), 1);

        // The registered rule drives the real exchange.
        p.supply.clay = 1;
        let applied = apply_post_space_building_resource_exchanges(
            &mut p,
            Space::DayLaborer,
            &[BuildingResourceExchangeChoice {
                card_id: "E082".into(),
                give: Good::Clay,
                receive: Good::Wood,
            }],
        )
        .unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 1);
    }

    // ---- 6. Serde Round-Trip & LOG_VERSION=5 state_hash Stability ----

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let empty = CardSpecialOpsState::default();
        assert!(empty.is_empty());
        let empty_json = serde_json::to_string(&empty).unwrap();
        assert_eq!(empty_json, "{}");

        let mut game = Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        });
        let baseline_hash = game.state_hash();

        // Populate all 5 special mechanisms on player 0.
        let ops = &mut game.public.players[0].special_ops;
        ops.round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());
        ops.decline_improvement_grants
            .push(DeclineImprovementGrantRule::field_merchant_b103());
        ops.space_funded_occupation_costs
            .push(SpaceFundedOccupationCostRule::art_teacher_b155());
        ops.fixed_ratio_improvement_substitutions
            .push(FixedRatioCostSubstitutionRule::wood_expert_d117());
        ops.post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule::profiteering_e082());

        // LOG_VERSION=5 state_hash MUST remain byte-identical.
        assert_eq!(game.state_hash(), baseline_hash);

        // Full serde round-trip preserves all 5 rules.
        let serialized = serde_json::to_string(&game).unwrap();
        let restored: Game = serde_json::from_str(&serialized).unwrap();
        assert_eq!(
            restored.public.players[0].special_ops,
            game.public.players[0].special_ops
        );
        assert_eq!(restored.state_hash(), baseline_hash);
    }

    #[test]
    fn game_delegation_methods_work_end_to_end() {
        let mut game = Game::new(Config {
            seed: 99,
            additional_action_space_enabled: false,
            players: 4,
        });
        game.public.round = 12;
        game.public.accumulations.insert(Space::TravelingPlayers, 2);

        let p0 = &mut game.public.players[0];
        p0.supply.food = 1;
        p0.supply.wood = 2;
        p0.pastures.push(Pasture {
            id: 0,
            cells: vec![0, 1],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        p0.special_ops
            .round_end_extra_breeds
            .push(RoundEndExtraBreedRule::pig_breeder_a165());
        p0.special_ops
            .decline_improvement_grants
            .push(DeclineImprovementGrantRule::field_merchant_b103());
        p0.special_ops
            .space_funded_occupation_costs
            .push(SpaceFundedOccupationCostRule::art_teacher_b155());
        p0.special_ops
            .fixed_ratio_improvement_substitutions
            .push(FixedRatioCostSubstitutionRule::wood_expert_d117());
        p0.special_ops
            .post_space_building_exchanges
            .push(PostSpaceBuildingResourceExchangeRule::profiteering_e082());

        let breed = game.resolve_round_end_extra_breeds(0, false).unwrap();
        assert_eq!(breed.len(), 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 3);

        let decline = game
            .apply_decline_improvement_grants(
                0,
                &DeclineImprovementChoice {
                    tier: ImprovementActionTier::MajorOrMinor,
                    declined: true,
                    activate_card_ids: None,
                },
            )
            .unwrap();
        assert_eq!(decline.applied_cards, vec!["B103"]);
        assert_eq!(game.public.players[0].supply.vegetable, 1);

        let occ_plan = game
            .pay_occupation_cost_with_accumulated_space(0, 2, None)
            .unwrap();
        assert_eq!(occ_plan.from_space, 2);
        assert_eq!(occ_plan.from_supply, 0);

        let mut cost = BTreeMap::new();
        cost.insert(Good::Wood, 2);
        let imp_plan = game
            .pay_improvement_cost_with_fixed_ratio(
                0,
                ImprovementCostTarget::Minor,
                &cost,
                Some(&[("D117".into(), 2)]),
            )
            .unwrap();
        assert_eq!(imp_plan.substituted_from_units, 2);
        assert_eq!(game.public.players[0].supply.food, 0);

        let ex = game
            .apply_post_space_building_exchanges(
                0,
                Space::DayLaborer,
                &[BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Wood,
                    receive: Good::Reed,
                }],
            )
            .unwrap();
        assert_eq!(ex.len(), 1);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.reed, 1);
    }
}
