//! Foundation primitives for Issue #758:
//! 1. **Alternative Action Substitution** (e.g. C140 包装の達人 / Packaging Artist:
//!    replace a Minor Improvement action with a Bake Bread action).
//! 2. **Major Improvement Access Expansion** (e.g. D131 職人技術奨励者 / Craftsmanship Promoter:
//!    build lower-row Major Improvements on the supply board via a Minor Improvement action).
//! 3. **Occupation Cost Substitution** (e.g. E060 軍手 / Working Gloves:
//!    substitute 1 building resource — wood, clay, reed, or stone — for up to 2 food
//!    when paying an occupation cost).
//!
//! All state fields on [`Player`] use `#[serde(default, skip_serializing_if = "Vec::is_empty")]`
//! and are excluded from `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`,
//! legacy save compatibility, and MCTS digest stability when no rule is active.

use crate::model::{Good, Improvement, Player};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The four Agricola building resources (wood, clay, reed, stone) in canonical order.
pub const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Returns `true` if `good` is one of the four building resources (wood, clay, reed, stone).
pub fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Kind of action being taken or offered as an alternative/access trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionSourceKind {
    /// A "Minor Improvement" action (e.g. Meeting Place, card-granted Minor Improvement
    /// action, or House Redevelopment).
    MinorImprovement,
    /// A "Major Improvement" action.
    MajorImprovement,
    /// An "Occupation" action.
    Occupation,
    /// A "Sow" action.
    Sow,
    /// A "Bake Bread" action.
    BakeBread,
    /// A "Build Fences" action.
    Fence,
    /// A "Plow 1 Field" action.
    Plow,
    /// A "Renovate" action.
    Renovate,
    /// A non-action card effect that says "play a minor improvement" without granting
    /// a "Minor Improvement" action (e.g. Equipper B131, per BGA #73640).
    PlayMinorEffect,
}

// ---------------------------------------------------------------------------
// 1. Alternative Action Substitution (e.g. C140 Packaging Artist)
// ---------------------------------------------------------------------------

/// Persistent rule allowing a player who gains `trigger` to perform `replacement` instead.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AlternativeActionRule {
    /// Card ID that grants this rule (e.g. `"C140"`).
    pub card_id: String,
    /// The original action being gained (e.g. `ActionSourceKind::MinorImprovement`).
    pub trigger: ActionSourceKind,
    /// The substitute action offered instead (e.g. `ActionSourceKind::BakeBread`).
    pub replacement: ActionSourceKind,
    /// Whether the player may decline the substitution and take the original action.
    #[serde(default = "default_true")]
    pub optional: bool,
}

fn default_true() -> bool {
    true
}

impl AlternativeActionRule {
    pub fn new(
        card_id: impl Into<String>,
        trigger: ActionSourceKind,
        replacement: ActionSourceKind,
        optional: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            trigger,
            replacement,
            optional,
        }
    }

    /// Canonical rule for C140 (包装の達人 / Packaging Artist):
    /// whenever the owner gains a Minor Improvement action, they may take a
    /// Bake Bread action instead.
    pub fn c140_packaging_artist() -> Self {
        Self::new(
            "C140",
            ActionSourceKind::MinorImprovement,
            ActionSourceKind::BakeBread,
            true,
        )
    }
}

/// One candidate substitute action surfaced during legal action resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternativeActionOption {
    /// Index in the effective rules, including any derived rule at the end.
    pub rule_index: usize,
    /// Source card ID granting the option.
    pub card_id: String,
    /// Original action being replaced.
    pub trigger: ActionSourceKind,
    /// Substitute action to perform.
    pub replacement: ActionSourceKind,
    /// Whether declining this option is allowed.
    pub optional: bool,
    /// Whether the substitute action is currently executable given live player state.
    pub executable: bool,
}

/// Result of resolving an alternative action choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlternativeActionOutcome {
    /// The player declined optional substitution and proceeds with the original action.
    Declined,
    /// The player substituted a Bake Bread action and baked grain into food.
    BakedBread {
        card_id: String,
        grain_baked: u32,
        food_gained: u32,
    },
    /// The player chose another substitute action handled by the caller's action flow.
    Substituted {
        card_id: String,
        replacement: ActionSourceKind,
    },
}

/// Keep the stored rule for normal, projected and B003 plays.
pub(crate) fn register_played_card_alternative(player: &mut Player, card_id: &str) {
    if card_id == "C140" {
        register_alternative_action_rule(player, AlternativeActionRule::c140_packaging_artist());
    }
}

// B003 plays did not store a rule in v5. Derive it from the played zone
// without changing the Player snapshots in saved work continuations.
fn effective_rules(player: &Player) -> impl Iterator<Item = &AlternativeActionRule> {
    static C140: std::sync::OnceLock<AlternativeActionRule> = std::sync::OnceLock::new();
    let stored = &player.alternative_action_rules;
    let missing = player.played_cards.iter().any(|id| id == "C140")
        && !stored.iter().any(|rule| rule.card_id == "C140");
    let derived = missing.then(|| C140.get_or_init(AlternativeActionRule::c140_packaging_artist));
    stored.iter().chain(derived)
}

/// Register an [`AlternativeActionRule`] on `player`, deduplicating identical entries.
pub fn register_alternative_action_rule(player: &mut Player, rule: AlternativeActionRule) {
    if !player.alternative_action_rules.contains(&rule) {
        player.alternative_action_rules.push(rule);
    }
}

/// Returns `true` if `player` can currently execute `action` as a substitute action.
pub fn can_execute_substitute_action(player: &Player, action: ActionSourceKind) -> bool {
    match action {
        ActionSourceKind::BakeBread => crate::engine::can_bake_bread(player),
        _ => true,
    }
}

/// List all alternative-action rules on `player` matching `trigger`, including
/// whether each option is currently executable.
pub fn matching_alternative_actions(
    player: &Player,
    trigger: ActionSourceKind,
) -> Vec<AlternativeActionOption> {
    effective_rules(player)
        .enumerate()
        .filter(|(_, rule)| rule.trigger == trigger)
        .map(|(rule_index, rule)| AlternativeActionOption {
            rule_index,
            card_id: rule.card_id.clone(),
            trigger: rule.trigger,
            replacement: rule.replacement,
            optional: rule.optional,
            executable: can_execute_substitute_action(player, rule.replacement),
        })
        .collect()
}

/// List only currently executable alternative-action options on `player` for `trigger`.
pub fn legal_alternative_actions(
    player: &Player,
    trigger: ActionSourceKind,
) -> Vec<AlternativeActionOption> {
    matching_alternative_actions(player, trigger)
        .into_iter()
        .filter(|opt| opt.executable)
        .collect()
}

/// C140's explicit typed bake requires the real played card, the exact
/// minor-action replacement rule, and an owned registered baking source.
/// Keep the old physical-only automatic substitute API for legacy logs.
pub(crate) fn c140_registered_substitute_available(
    set: &crate::cards::CardSet,
    player: &Player,
) -> bool {
    player.played_cards.iter().any(|id| id == "C140")
        && matching_alternative_actions(player, ActionSourceKind::MinorImprovement)
            .iter()
            .any(|option| {
                option.card_id == "C140" && option.replacement == ActionSourceKind::BakeBread
            })
        && crate::engine::can_bake_registered(set, player)
}

/// Execute (or decline) an alternative action for `trigger`.
///
/// - `chosen_rule_index = None`: declines substitution (fails if any matching rule is mandatory).
/// - `chosen_rule_index = Some(idx)`: validates that rule `idx` matches `trigger` and executes
///   its replacement action (for `BakeBread`, delegates to `crate::engine::bake_bread_max`).
pub fn execute_alternative_action(
    player: &mut Player,
    trigger: ActionSourceKind,
    chosen_rule_index: Option<usize>,
) -> Result<AlternativeActionOutcome, String> {
    let Some(idx) = chosen_rule_index else {
        if player
            .alternative_action_rules
            .iter()
            .any(|r| r.trigger == trigger && !r.optional)
        {
            return Err("mandatory alternative action cannot be declined".into());
        }
        return Ok(AlternativeActionOutcome::Declined);
    };

    let rule = effective_rules(player)
        .nth(idx)
        .ok_or_else(|| format!("alternative action rule index {idx} out of bounds"))?;
    if rule.trigger != trigger {
        return Err(format!(
            "alternative action rule {} triggers on {:?}, not {:?}",
            rule.card_id, rule.trigger, trigger
        ));
    }
    let card_id = rule.card_id.clone();
    let replacement = rule.replacement;

    match replacement {
        ActionSourceKind::BakeBread => {
            let (grain_baked, food_gained) = crate::engine::bake_bread_max(player)?;
            Ok(AlternativeActionOutcome::BakedBread {
                card_id,
                grain_baked,
                food_gained,
            })
        }
        other => Ok(AlternativeActionOutcome::Substituted {
            card_id,
            replacement: other,
        }),
    }
}

// ---------------------------------------------------------------------------
// 2. Major Improvement Access Expansion (e.g. D131 Craftsmanship Promoter)
// ---------------------------------------------------------------------------

/// Row of the 2016 Revised Edition Major Improvement supply board.
///
/// - `Upper`: Fireplace (2), Fireplace (3), Cooking Hearth (4), Cooking Hearth (5), Well (BGA #103994).
/// - `Lower`: Clay Oven, Stone Oven, Joinery, Pottery, Basketmaker's Workshop (D131 scope).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorBoardRow {
    Upper,
    Lower,
}

impl MajorBoardRow {
    pub const UPPER_IMPROVEMENTS: [Improvement; 5] = [
        Improvement::Fireplace2,
        Improvement::Fireplace3,
        Improvement::Hearth4,
        Improvement::Hearth5,
        Improvement::Well,
    ];

    pub const LOWER_IMPROVEMENTS: [Improvement; 5] = [
        Improvement::ClayOven,
        Improvement::StoneOven,
        Improvement::Joinery,
        Improvement::Pottery,
        Improvement::Basketry,
    ];

    /// Classify a Major Improvement into its supply board row.
    pub const fn of(improvement: Improvement) -> Self {
        match improvement {
            Improvement::Fireplace2
            | Improvement::Fireplace3
            | Improvement::Hearth4
            | Improvement::Hearth5
            | Improvement::Well => Self::Upper,
            Improvement::ClayOven
            | Improvement::StoneOven
            | Improvement::Joinery
            | Improvement::Pottery
            | Improvement::Basketry => Self::Lower,
            // D060 大製陶所 (Large Pottery) is a card-based improvement, not a
            // supply-board major improvement: it is absent from
            // `UPPER_IMPROVEMENTS`/`LOWER_IMPROVEMENTS` (the partition test
            // compares those two arrays to `Improvement::ALL`, which still has
            // 10 entries) and never flows through board-row access in the base
            // game. This arm exists only for match exhaustiveness.
            Improvement::LargePottery => Self::Lower,
        }
    }

    /// Return the 5 Major Improvements belonging to this board row.
    pub const fn improvements(self) -> &'static [Improvement] {
        match self {
            Self::Upper => &Self::UPPER_IMPROVEMENTS,
            Self::Lower => &Self::LOWER_IMPROVEMENTS,
        }
    }
}

/// Convenience helper returning the supply board row of `improvement`.
pub const fn major_board_row(improvement: Improvement) -> MajorBoardRow {
    MajorBoardRow::of(improvement)
}

/// Which Major Improvements a [`MajorAccessRule`] unlocks.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorAccessScope {
    /// All Major Improvements on the given board row (e.g. `Lower` for D131).
    Row(MajorBoardRow),
    /// An explicit subset of Major Improvements (e.g. Joinery & Well for D026).
    Specific(Vec<Improvement>),
    /// Any Major Improvement on the supply board (e.g. E024).
    Any,
}

/// Persistent rule expanding which Major Improvements can be built via an alternate action
/// (typically a `MinorImprovement` action).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MajorAccessRule {
    /// Card ID that grants this access expansion (e.g. `"D131"`).
    pub card_id: String,
    /// Which Major Improvements are unlocked.
    pub scope: MajorAccessScope,
    /// The action kind through which those Major Improvements become buildable.
    pub via_action: ActionSourceKind,
}

impl MajorAccessRule {
    pub fn new(
        card_id: impl Into<String>,
        scope: MajorAccessScope,
        via_action: ActionSourceKind,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            scope,
            via_action,
        }
    }

    /// Canonical rule for D131 (職人技術奨励者 / Craftsmanship Promoter):
    /// any of the 5 lower-row Major Improvements (`ClayOven`, `StoneOven`, `Joinery`,
    /// `Pottery`, `Basketry`) may be built when taking a `MinorImprovement` action.
    pub fn d131_craftsmanship_promoter() -> Self {
        Self::new(
            "D131",
            MajorAccessScope::Row(MajorBoardRow::Lower),
            ActionSourceKind::MinorImprovement,
        )
    }

    /// Returns `true` if this rule grants access to `improvement` under `source`.
    pub fn allows(&self, improvement: Improvement, source: ActionSourceKind) -> bool {
        if self.via_action != source {
            return false;
        }
        match &self.scope {
            MajorAccessScope::Row(row) => MajorBoardRow::of(improvement) == *row,
            MajorAccessScope::Specific(list) => list.contains(&improvement),
            MajorAccessScope::Any => true,
        }
    }
}

/// Register a [`MajorAccessRule`] on `player`, deduplicating identical entries.
pub fn register_major_access_rule(player: &mut Player, rule: MajorAccessRule) {
    if !player.major_access_rules.contains(&rule) {
        player.major_access_rules.push(rule);
    }
}

/// Returns `true` if any active [`MajorAccessRule`] on `player` authorizes building
/// `improvement` via `source` (without checking supply or affordability).
pub fn major_access_rule_allows(
    player: &Player,
    improvement: Improvement,
    source: ActionSourceKind,
) -> bool {
    player
        .major_access_rules
        .iter()
        .any(|rule| rule.allows(improvement, source))
}

/// Full legality check: returns `true` iff `player` has an active [`MajorAccessRule`]
/// permitting `improvement` via `source`, `improvement` is still available in `market`,
/// and `player` can legally pay its normal cost (including active discounts, substitutions,
/// or Fireplace-to-Hearth exchange).
pub fn can_build_major_with_minor_action(
    player: &Player,
    improvement: Improvement,
    market: &[Improvement],
    source: ActionSourceKind,
) -> bool {
    major_access_rule_allows(player, improvement, source)
        && crate::engine::can_buy_major_item(player, improvement, market)
}

/// Return all Major Improvements currently in `market` that `player` can legally build
/// via `source` under active [`MajorAccessRule`]s, in market order.
pub fn buildable_majors_via_minor_action(
    player: &Player,
    market: &[Improvement],
    source: ActionSourceKind,
) -> Vec<Improvement> {
    market
        .iter()
        .copied()
        .filter(|&imp| can_build_major_with_minor_action(player, imp, market, source))
        .collect()
}

// ---------------------------------------------------------------------------
// 3. Occupation Cost Substitution (e.g. E060 Working Gloves)
// ---------------------------------------------------------------------------

/// Persistent rule allowing building resources to substitute for occupation food costs.
///
/// For E060 (軍手 / Working Gloves): each time paying an occupation cost, the owner may
/// pay 1 chosen building resource (wood, clay, reed, or stone) in place of up to 2 food
/// (including a 1-food cost with no change; max 1 building resource per occupation play).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OccupationCostSubstitution {
    /// Card ID that grants this substitution rule (e.g. `"E060"`).
    pub card_id: String,
    /// Eligible substitute resources (canonical order recommended).
    pub allowed_resources: Vec<Good>,
    /// Maximum food cost covered by 1 unit of a substitute resource (2 for E060).
    pub food_covered_per_unit: u32,
    /// Maximum units of substitute resources usable per occupation play (1 for E060).
    pub max_units_per_play: u32,
}

impl OccupationCostSubstitution {
    pub fn new(
        card_id: impl Into<String>,
        allowed_resources: Vec<Good>,
        food_covered_per_unit: u32,
        max_units_per_play: u32,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            allowed_resources,
            food_covered_per_unit,
            max_units_per_play,
        }
    }

    /// Canonical rule for E060 (軍手 / Working Gloves):
    /// pay 1 building resource (wood/clay/reed/stone) in place of up to 2 food,
    /// at most once per occupation play.
    pub fn e060_working_gloves() -> Self {
        Self::new("E060", BUILDING_RESOURCES.to_vec(), 2, 1)
    }
}

/// Register an [`OccupationCostSubstitution`] rule on `player`, deduplicating identical entries.
pub fn register_occupation_cost_substitution(
    player: &mut Player,
    rule: OccupationCostSubstitution,
) {
    if !player.occupation_cost_substitutions.contains(&rule) {
        player.occupation_cost_substitutions.push(rule);
    }
}

/// Concrete, deterministic payment plan for an occupation food cost using optional
/// building-resource substitution.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingResourceSubstitutionPlan {
    /// Food paid directly from `player.supply.food`.
    pub food_paid: u32,
    /// Building resources paid in place of food (deterministic `BTreeMap` ordering).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub substituted_resources: BTreeMap<Good, u32>,
    /// Effective food cost covered by `substituted_resources` (capped at `food_cost`,
    /// so substituting 1 building resource for a 1-food cost yields `food_offset == 1`
    /// with no change returned).
    pub food_offset: u32,
}

impl BuildingResourceSubstitutionPlan {
    /// Plan that pays the entire occupation cost in food with no substitution.
    pub fn food_only(food_cost: u32) -> Self {
        Self {
            food_paid: food_cost,
            substituted_resources: BTreeMap::new(),
            food_offset: 0,
        }
    }

    /// Total number of substitute resource units spent in this plan.
    pub fn total_substituted_units(&self) -> u32 {
        self.substituted_resources.values().copied().sum()
    }

    /// Returns `true` if this plan substitutes at least one resource for food.
    pub fn uses_substitution(&self) -> bool {
        !self.substituted_resources.is_empty()
    }
}

/// Enumerate all legal, deterministic [`BuildingResourceSubstitutionPlan`]s for paying
/// `food_cost` from `player.supply` using active `player.occupation_cost_substitutions`.
///
/// - When `food_cost == 0`, only the zero-cost food-only plan is returned.
/// - When `player.supply.food >= food_cost`, the pure-food plan is listed first.
/// - Substitution plans follow rule order and canonical resource order, with no
///   over-substitution beyond the minimum units needed to cover `food_cost`.
pub fn enumerate_occupation_substitution_plans(
    player: &Player,
    food_cost: u32,
) -> Vec<BuildingResourceSubstitutionPlan> {
    let mut plans = Vec::new();
    if food_cost == 0 {
        plans.push(BuildingResourceSubstitutionPlan::food_only(0));
        return plans;
    }

    if player.supply.food >= food_cost {
        plans.push(BuildingResourceSubstitutionPlan::food_only(food_cost));
    }

    for rule in &player.occupation_cost_substitutions {
        if rule.food_covered_per_unit == 0 || rule.max_units_per_play == 0 {
            continue;
        }
        let max_useful_units = food_cost.div_ceil(rule.food_covered_per_unit);
        let unit_limit = rule.max_units_per_play.min(max_useful_units);

        // Collect unique allowed resources in rule order.
        let mut allowed = Vec::new();
        for &good in &rule.allowed_resources {
            if !allowed.contains(&good) {
                allowed.push(good);
            }
        }

        // Enumerate 1..=unit_limit combinations across allowed resources.
        let mut current = BTreeMap::new();
        enumerate_rule_combos(
            player,
            food_cost,
            rule.food_covered_per_unit,
            unit_limit,
            &allowed,
            0,
            0,
            &mut current,
            &mut plans,
        );
    }

    plans
}

#[allow(clippy::too_many_arguments)]
fn enumerate_rule_combos(
    player: &Player,
    food_cost: u32,
    food_per_unit: u32,
    unit_limit: u32,
    allowed: &[Good],
    idx: usize,
    used_units: u32,
    current: &mut BTreeMap<Good, u32>,
    out: &mut Vec<BuildingResourceSubstitutionPlan>,
) {
    if used_units > 0 {
        let food_offset = used_units.saturating_mul(food_per_unit).min(food_cost);
        let food_paid = food_cost - food_offset;
        if player.supply.food >= food_paid {
            let plan = BuildingResourceSubstitutionPlan {
                food_paid,
                substituted_resources: current.clone(),
                food_offset,
            };
            if !out.contains(&plan) {
                out.push(plan);
            }
        }
    }

    if idx >= allowed.len() || used_units >= unit_limit {
        return;
    }

    let good = allowed[idx];
    let avail = player.supply.get(good);
    let remaining_cap = unit_limit - used_units;
    let max_take = avail.min(remaining_cap);

    // Branch 1: take 1..=max_take units of `good`.
    for take in 1..=max_take {
        current.insert(good, take);
        enumerate_rule_combos(
            player,
            food_cost,
            food_per_unit,
            unit_limit,
            allowed,
            idx + 1,
            used_units + take,
            current,
            out,
        );
    }
    current.remove(&good);

    // Branch 2: skip `good`.
    enumerate_rule_combos(
        player,
        food_cost,
        food_per_unit,
        unit_limit,
        allowed,
        idx + 1,
        used_units,
        current,
        out,
    );
}

/// Pure deterministic solver for paying an occupation `food_cost`.
///
/// - If `preferred_resource` is `Some(good)`, returns the first legal plan that
///   substitutes `good` (or `None` if `good` cannot legally be used to pay `food_cost`).
/// - If `preferred_resource` is `None`, prefers paying pure food when affordable,
///   otherwise returns the first deterministic affordable building-resource plan.
pub fn solve_occupation_cost_substitution(
    player: &Player,
    food_cost: u32,
    preferred_resource: Option<Good>,
) -> Option<BuildingResourceSubstitutionPlan> {
    let plans = enumerate_occupation_substitution_plans(player, food_cost);
    match preferred_resource {
        Some(good) => plans
            .into_iter()
            .find(|p| p.substituted_resources.get(&good).copied().unwrap_or(0) > 0),
        None => plans.into_iter().next(),
    }
}

/// Returns `true` if `player` can afford an occupation costing `food_cost`, either
/// directly with food or via an active [`OccupationCostSubstitution`] rule.
pub fn can_afford_occupation_with_substitution(player: &Player, food_cost: u32) -> bool {
    solve_occupation_cost_substitution(player, food_cost, None).is_some()
}

/// Validate that `plan` is a legal, affordable payment for `food_cost` under `player`'s
/// current supply and active `occupation_cost_substitutions`.
pub fn validate_occupation_substitution_plan(
    player: &Player,
    food_cost: u32,
    plan: &BuildingResourceSubstitutionPlan,
) -> Result<(), String> {
    if plan.food_paid.checked_add(plan.food_offset) != Some(food_cost) {
        return Err(format!(
            "occupation payment mismatch: food_paid ({}) + food_offset ({}) != food_cost ({food_cost})",
            plan.food_paid, plan.food_offset
        ));
    }
    if player.supply.food < plan.food_paid {
        return Err(format!(
            "insufficient food for occupation payment: need {}, have {}",
            plan.food_paid, player.supply.food
        ));
    }
    if plan.substituted_resources.is_empty() {
        if plan.food_offset != 0 {
            return Err("food_offset must be 0 when no resources are substituted".into());
        }
        return Ok(());
    }
    if food_cost == 0 {
        return Err("cannot substitute resources for a zero-food occupation cost".into());
    }
    for (&good, &units) in &plan.substituted_resources {
        if units == 0 {
            return Err(format!(
                "substituted quantity for {good:?} must be positive"
            ));
        }
        let avail = player.supply.get(good);
        if avail < units {
            return Err(format!(
                "insufficient {good:?} for occupation cost substitution: need {units}, have {avail}"
            ));
        }
    }

    let total_units = plan.total_substituted_units();
    let authorized = player.occupation_cost_substitutions.iter().any(|rule| {
        if rule.food_covered_per_unit == 0 || rule.max_units_per_play == 0 {
            return false;
        }
        let max_useful = food_cost.div_ceil(rule.food_covered_per_unit);
        let cap = rule.max_units_per_play.min(max_useful);
        if total_units > cap {
            return false;
        }
        if !plan
            .substituted_resources
            .keys()
            .all(|g| rule.allowed_resources.contains(g))
        {
            return false;
        }
        let expected_offset = total_units
            .saturating_mul(rule.food_covered_per_unit)
            .min(food_cost);
        plan.food_offset == expected_offset
    });

    if !authorized {
        return Err(
            "substitution plan is not authorized by any active occupation cost rule".into(),
        );
    }
    Ok(())
}

/// Atomically validate and apply `plan` to `player.supply`.
///
/// On error, `player.supply` is left completely unmodified.
pub fn apply_occupation_substitution_plan(
    player: &mut Player,
    food_cost: u32,
    plan: &BuildingResourceSubstitutionPlan,
) -> Result<(), String> {
    validate_occupation_substitution_plan(player, food_cost, plan)?;
    if plan.food_paid > 0 {
        player.supply.pay(Good::Food, plan.food_paid)?;
    }
    for (&good, &units) in &plan.substituted_resources {
        player.supply.pay(good, units)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    // -----------------------------------------------------------------------
    // 1. Alternative Action Substitution (C140 Packaging Artist)
    // -----------------------------------------------------------------------

    #[test]
    fn c140_alternative_action_offers_and_executes_bake_bread() {
        let mut player = Player::new(0, 0);
        register_alternative_action_rule(
            &mut player,
            AlternativeActionRule::c140_packaging_artist(),
        );
        // Deduplication check: registering again does not duplicate the rule.
        register_alternative_action_rule(
            &mut player,
            AlternativeActionRule::c140_packaging_artist(),
        );
        assert_eq!(player.alternative_action_rules.len(), 1);

        // Without grain or baking improvement, rule matches but is not executable.
        let matched = matching_alternative_actions(&player, ActionSourceKind::MinorImprovement);
        assert_eq!(matched.len(), 1);
        assert!(!matched[0].executable);
        assert!(legal_alternative_actions(&player, ActionSourceKind::MinorImprovement).is_empty());

        // Add ClayOven + 1 grain -> BakeBread becomes legally executable (1 grain -> 5 food).
        player.improvements.push(Improvement::ClayOven);
        player.supply.grain = 1;
        let legal = legal_alternative_actions(&player, ActionSourceKind::MinorImprovement);
        assert_eq!(legal.len(), 1);
        assert_eq!(legal[0].card_id, "C140");
        assert_eq!(legal[0].replacement, ActionSourceKind::BakeBread);

        // Non-matching triggers (e.g. Occupation, PlayMinorEffect) do not offer C140.
        assert!(legal_alternative_actions(&player, ActionSourceKind::Occupation).is_empty());
        assert!(legal_alternative_actions(&player, ActionSourceKind::PlayMinorEffect).is_empty());

        // Execute the substitute Bake Bread action.
        let outcome =
            execute_alternative_action(&mut player, ActionSourceKind::MinorImprovement, Some(0))
                .expect("bake bread substitution should succeed");
        assert_eq!(
            outcome,
            AlternativeActionOutcome::BakedBread {
                card_id: "C140".into(),
                grain_baked: 1,
                food_gained: 5,
            }
        );
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, 5);
    }

    #[test]
    fn alternative_action_decline_leaves_state_unchanged_and_mandatory_cannot_decline() {
        let mut player = Player::new(0, 2);
        player.improvements.push(Improvement::Fireplace2);
        player.supply.grain = 2;
        register_alternative_action_rule(
            &mut player,
            AlternativeActionRule::c140_packaging_artist(),
        );

        // Declining an optional rule succeeds without touching supply.
        let outcome =
            execute_alternative_action(&mut player, ActionSourceKind::MinorImprovement, None)
                .expect("declining optional alternative action should succeed");
        assert_eq!(outcome, AlternativeActionOutcome::Declined);
        assert_eq!(player.supply.grain, 2);
        assert_eq!(player.supply.food, 2);

        // Out-of-bounds or wrong trigger fails cleanly.
        assert!(execute_alternative_action(
            &mut player,
            ActionSourceKind::MinorImprovement,
            Some(5)
        )
        .is_err());
        assert!(
            execute_alternative_action(&mut player, ActionSourceKind::Occupation, Some(0)).is_err()
        );

        // Mandatory rule rejects decline.
        register_alternative_action_rule(
            &mut player,
            AlternativeActionRule::new(
                "TEST_MANDATORY",
                ActionSourceKind::Sow,
                ActionSourceKind::BakeBread,
                false,
            ),
        );
        assert!(execute_alternative_action(&mut player, ActionSourceKind::Sow, None).is_err());
    }

    // -----------------------------------------------------------------------
    // 2. Major Improvement Access Expansion (D131 Craftsmanship Promoter)
    // -----------------------------------------------------------------------

    #[test]
    fn major_board_row_classification_matches_2016_revised_supply_board() {
        for imp in MajorBoardRow::UPPER_IMPROVEMENTS {
            assert_eq!(major_board_row(imp), MajorBoardRow::Upper);
        }
        for imp in MajorBoardRow::LOWER_IMPROVEMENTS {
            assert_eq!(major_board_row(imp), MajorBoardRow::Lower);
        }
        // BGA #103994: Well is on the upper row, excluded from D131.
        assert_eq!(major_board_row(Improvement::Well), MajorBoardRow::Upper);
        // All 10 Major Improvements are partitioned cleanly across the two rows.
        assert_eq!(
            MajorBoardRow::Upper.improvements().len() + MajorBoardRow::Lower.improvements().len(),
            Improvement::ALL.len()
        );
    }

    #[test]
    fn d131_allows_lower_row_majors_via_minor_action_and_rejects_upper_row_and_non_action() {
        let mut player = Player::new(0, 0);
        register_major_access_rule(&mut player, MajorAccessRule::d131_craftsmanship_promoter());
        // Give enough resources to afford any Major Improvement.
        player.supply.wood = 5;
        player.supply.clay = 5;
        player.supply.reed = 5;
        player.supply.stone = 5;

        let market = Improvement::ALL.to_vec();

        // Lower-row majors are legal via MinorImprovement action.
        for imp in MajorBoardRow::LOWER_IMPROVEMENTS {
            assert!(
                can_build_major_with_minor_action(
                    &player,
                    imp,
                    &market,
                    ActionSourceKind::MinorImprovement
                ),
                "{imp:?} should be buildable via MinorImprovement with D131"
            );
            // BGA #73640: non-action "play a minor improvement" effects (Equipper B131) do NOT qualify.
            assert!(
                !can_build_major_with_minor_action(
                    &player,
                    imp,
                    &market,
                    ActionSourceKind::PlayMinorEffect
                ),
                "{imp:?} must NOT be buildable via PlayMinorEffect"
            );
        }

        // Upper-row majors (including Well) are disallowed by D131.
        for imp in MajorBoardRow::UPPER_IMPROVEMENTS {
            assert!(
                !can_build_major_with_minor_action(
                    &player,
                    imp,
                    &market,
                    ActionSourceKind::MinorImprovement
                ),
                "upper-row {imp:?} must NOT be buildable with D131"
            );
        }

        assert_eq!(
            buildable_majors_via_minor_action(&player, &market, ActionSourceKind::MinorImprovement),
            MajorBoardRow::LOWER_IMPROVEMENTS.to_vec()
        );

        // Insufficient resources or missing from market still fails normal checks.
        player.supply.stone = 0;
        assert!(!can_build_major_with_minor_action(
            &player,
            Improvement::ClayOven,
            &market,
            ActionSourceKind::MinorImprovement
        ));
        player.supply.stone = 5;
        let market_without_clay_oven: Vec<Improvement> = market
            .iter()
            .copied()
            .filter(|&i| i != Improvement::ClayOven)
            .collect();
        assert!(!can_build_major_with_minor_action(
            &player,
            Improvement::ClayOven,
            &market_without_clay_oven,
            ActionSourceKind::MinorImprovement
        ));
    }

    #[test]
    fn engine_meeting_place_executes_lower_row_major_with_d131_and_rejects_upper_row() {
        let mut game = Game::new(Config::default());
        game.public.players[0].supply.clay = 3;
        game.public.players[0].supply.stone = 3;
        game.public.players[0].supply.wood = 2;
        register_major_access_rule(
            &mut game.public.players[0],
            MajorAccessRule::d131_craftsmanship_promoter(),
        );

        // Upper-row Well must be rejected on MeetingPlace.
        let well_err = game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        });
        assert!(well_err.is_err());

        // Lower-row ClayOven succeeds on MeetingPlace and deducts normal cost (3 clay + 1 stone).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::ClayOven,
                instant_bake: 0,
            },
        })
        .expect("D131 should allow building ClayOven on MeetingPlace");
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].supply.stone, 2);
    }

    // -----------------------------------------------------------------------
    // 3. Occupation Cost Substitution (E060 Working Gloves)
    // -----------------------------------------------------------------------

    #[test]
    fn e060_substitutes_building_resource_for_two_food_and_one_food_without_change() {
        let mut player = Player::new(0, 0);
        register_occupation_cost_substitution(
            &mut player,
            OccupationCostSubstitution::e060_working_gloves(),
        );
        player.supply.wood = 1;
        player.supply.stone = 1;

        // 2-food occupation cost with 0 food: solvable with 1 wood (canonical first) or 1 stone.
        assert!(can_afford_occupation_with_substitution(&player, 2));
        let plans = enumerate_occupation_substitution_plans(&player, 2);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].food_paid, 0);
        assert_eq!(plans[0].food_offset, 2);
        assert_eq!(plans[0].substituted_resources.get(&Good::Wood), Some(&1));

        // Preferred resource (Stone) selects stone deterministically.
        let stone_plan = solve_occupation_cost_substitution(&player, 2, Some(Good::Stone))
            .expect("stone substitution should be legal");
        assert_eq!(stone_plan.substituted_resources.get(&Good::Stone), Some(&1));
        assert_eq!(stone_plan.food_paid, 0);
        assert_eq!(stone_plan.food_offset, 2);

        apply_occupation_substitution_plan(&mut player, 2, &stone_plan)
            .expect("applying stone plan should succeed");
        assert_eq!(player.supply.stone, 0);
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.food, 0);

        // 1-food occupation cost with 0 food: 1 wood covers 1 food with no change returned.
        let one_food_plan = solve_occupation_cost_substitution(&player, 1, Some(Good::Wood))
            .expect("1 wood should cover 1-food occupation cost");
        assert_eq!(one_food_plan.food_paid, 0);
        assert_eq!(one_food_plan.food_offset, 1);
        apply_occupation_substitution_plan(&mut player, 1, &one_food_plan)
            .expect("applying 1-food substitution should succeed");
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.food, 0);
    }

    #[test]
    fn e060_rejects_insufficient_resources_non_building_goods_and_over_substitution() {
        let mut player = Player::new(0, 0);
        register_occupation_cost_substitution(
            &mut player,
            OccupationCostSubstitution::e060_working_gloves(),
        );
        // Grain is NOT a building resource.
        player.supply.grain = 3;
        assert!(!can_afford_occupation_with_substitution(&player, 1));
        assert!(solve_occupation_cost_substitution(&player, 1, Some(Good::Grain)).is_none());

        // 3-food cost with 2 wood and 0 food: E060 caps at 1 building resource (covers 2 food),
        // leaving 1 food unpaid -> unaffordable!
        player.supply.wood = 2;
        assert!(!can_afford_occupation_with_substitution(&player, 3));

        // Manually crafted invalid plan (2 wood for 3 food) is rejected atomically.
        let invalid_plan = BuildingResourceSubstitutionPlan {
            food_paid: 0,
            substituted_resources: BTreeMap::from([(Good::Wood, 2)]),
            food_offset: 3,
        };
        assert!(apply_occupation_substitution_plan(&mut player, 3, &invalid_plan).is_err());
        assert_eq!(player.supply.wood, 2); // Supply untouched on error.

        // Adding 1 food makes 3-food cost payable (1 wood + 1 food).
        player.supply.food = 1;
        let mixed = solve_occupation_cost_substitution(&player, 3, None)
            .expect("1 wood + 1 food should cover 3-food cost");
        assert_eq!(mixed.food_paid, 1);
        assert_eq!(mixed.food_offset, 2);
        assert_eq!(mixed.substituted_resources.get(&Good::Wood), Some(&1));
        apply_occupation_substitution_plan(&mut player, 3, &mixed).unwrap();
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.supply.wood, 1);

        // Zero-food cost never allows substituting resources.
        let zero_bad = BuildingResourceSubstitutionPlan {
            food_paid: 0,
            substituted_resources: BTreeMap::from([(Good::Wood, 1)]),
            food_offset: 0,
        };
        assert!(validate_occupation_substitution_plan(&player, 0, &zero_bad).is_err());
    }

    #[test]
    fn c140_game_apply_replaces_a_minor_improvement_action_with_bake_bread() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 1,
            additional_action_space_enabled: false,
        });
        let seat = game.public.active_player;
        game.public.players[seat]
            .played_cards
            .push("C140".to_owned());
        game.public.players[seat]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[seat].supply.grain = 1;
        let food_before = game.public.players[seat].supply.food;
        let meeting_food = game
            .public
            .accumulations
            .get(&Space::MeetingPlace)
            .copied()
            .unwrap_or(0);
        assert_eq!(
            serde_json::from_value::<Detail>(serde_json::json!("substitute_bake_bread")).unwrap(),
            Detail::SubstituteBakeBread
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::SubstituteBakeBread,
        })
        .expect("C140 substitution must execute through Game::apply");

        assert_eq!(game.public.players[seat].supply.grain, 0);
        assert_eq!(
            game.public.players[seat].supply.food,
            food_before + meeting_food + 2
        );
        assert_eq!(game.public.workers_placed[seat], 1);
        assert_eq!(game.public.start_player, seat);
    }

    #[test]
    fn c140_house_redevelopment_keeps_mandatory_renovation_and_bakes() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 1,
            additional_action_space_enabled: false,
        });
        let seat = game.public.active_player;
        game.public.revealed = vec![crate::model::RoundCard::HouseRedevelopment];
        let player = &mut game.public.players[seat];
        player.played_cards.push("C140".to_owned());
        player.improvements.push(Improvement::Fireplace2);
        player.supply.grain = 1;
        player.supply.clay = 2;
        player.supply.reed = 1;
        let food_before = player.supply.food;

        game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::SubstituteBakeBread,
        })
        .expect("C140 House Redevelopment substitution must renovate and bake");

        let player = &game.public.players[seat];
        assert_eq!(player.house, crate::model::House::Clay);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, food_before + 2);
    }

    #[test]
    fn c140_substitute_rejects_a_stored_rule_without_the_played_card() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 1,
            additional_action_space_enabled: false,
        });
        let seat = game.public.active_player;
        game.public.players[seat].supply.grain = 1;
        game.public.players[seat]
            .improvements
            .push(Improvement::Fireplace2);
        register_alternative_action_rule(
            &mut game.public.players[seat],
            AlternativeActionRule::c140_packaging_artist(),
        );
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::SubstituteBakeBread,
            })
            .is_err());
    }

    #[test]
    fn c140_substitute_is_rejected_without_the_rule() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 1,
            additional_action_space_enabled: false,
        });
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::SubstituteBakeBread,
            })
            .is_err());
    }

    // -----------------------------------------------------------------------
    // 4. Serde Round-Trip & LOG_VERSION=5 state_hash Stability
    // -----------------------------------------------------------------------

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        // Empty new fields must be omitted from JSON when inactive.
        assert!(!baseline_player_json.contains("alternative_action_rules"));
        assert!(!baseline_player_json.contains("major_access_rules"));
        assert!(!baseline_player_json.contains("occupation_cost_substitutions"));

        // Register all 3 rule types on Player 0.
        register_alternative_action_rule(
            &mut game.public.players[0],
            AlternativeActionRule::c140_packaging_artist(),
        );
        register_major_access_rule(
            &mut game.public.players[0],
            MajorAccessRule::d131_craftsmanship_promoter(),
        );
        register_occupation_cost_substitution(
            &mut game.public.players[0],
            OccupationCostSubstitution::e060_working_gloves(),
        );

        // LOG_VERSION=5 state_hash must stay identical (excluded from PlayerHashMaterialV5).
        assert_eq!(game.state_hash(), baseline_hash);

        // Full Game serde round-trip preserves all 3 rule collections.
        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].alternative_action_rules,
            game.public.players[0].alternative_action_rules
        );
        assert_eq!(
            decoded.public.players[0].major_access_rules,
            game.public.players[0].major_access_rules
        );
        assert_eq!(
            decoded.public.players[0].occupation_cost_substitutions,
            game.public.players[0].occupation_cost_substitutions
        );
        assert_eq!(decoded.state_hash(), baseline_hash);
    }
}
