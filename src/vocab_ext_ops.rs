//! Shared vocabulary-extension foundation primitives for Issue #759:
//! 1. **Round-Gated Resource Choice** (e.g. A114 季節労働者 / Seasonal Worker:
//!    gain 1 grain on Day Laborer, or optionally 1 vegetable instead from round 6 onward).
//! 2. **Same-Good Prior Accumulation Predicate** (e.g. A161 菜園の世話人 / Patch Caretaker:
//!    gain 1 vegetable when using an accumulation space whose good kind was already taken
//!    from another accumulation space earlier in the same work phase, evaluated before
//!    recording the current space).
//! 3. **Per-Animal-Gained Event Payload Reward** (e.g. C052 猟師の帽子 / Huntsman's Hat:
//!    gain 1 food per new wild boar gained from an action space effect; also exposes
//!    the cooking-improvement prerequisite helper).
//! 4. **Cross-Space Accumulation Threshold / Range Mapping** (e.g. D110 養魚家 / Fish Farmer:
//!    mutually exclusive Fishing food count mapping: 1 -> Reed Bank, 2 -> Clay Pit,
//!    3+ -> Forest, each granting 2 additional food).
//!
//! All state fields added to [`Player`] use `#[serde(default, skip_serializing_if = "Vec::is_empty")]`
//! and are excluded from `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`,
//! `verified_basic_card_set`, legacy save compatibility, and MCTS digest stability.

use crate::model::{Animal, Good, Player, Space};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// 1. Round-Gated Resource Choice (A114 Seasonal Worker)
// ---------------------------------------------------------------------------

/// A single resource-gain option gated by an optional inclusive round window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GainOption {
    pub good: Good,
    pub amount: u32,
    /// Earliest round (1-based, inclusive) in which this option may be chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_round: Option<u8>,
    /// Latest round (1-based, inclusive) in which this option may be chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_round: Option<u8>,
}

impl GainOption {
    /// Create an unconditional gain option available in every round.
    pub fn always(good: Good, amount: u32) -> Self {
        Self {
            good,
            amount,
            from_round: None,
            until_round: None,
        }
    }

    /// Create a gain option available from `from_round` (inclusive) onward.
    pub fn from_round(good: Good, amount: u32, from_round: u8) -> Self {
        Self {
            good,
            amount,
            from_round: Some(from_round),
            until_round: None,
        }
    }

    /// Returns `true` if this option is legal in `round`.
    pub fn is_available_in_round(self, round: u8) -> bool {
        if let Some(min_round) = self.from_round {
            if round < min_round {
                return false;
            }
        }
        if let Some(max_round) = self.until_round {
            if round > max_round {
                return false;
            }
        }
        true
    }
}

/// Persistent rule offering a choice among [`GainOption`]s after using `trigger_space`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RoundGatedGainRule {
    pub card_id: String,
    pub trigger_space: Space,
    pub options: Vec<GainOption>,
}

impl RoundGatedGainRule {
    pub fn new(card_id: impl Into<String>, trigger_space: Space, options: Vec<GainOption>) -> Self {
        Self {
            card_id: card_id.into(),
            trigger_space,
            options,
        }
    }

    /// A114 季節労働者 (Seasonal Worker): each Day Laborer use grants 1 grain,
    /// or optionally 1 vegetable instead from round 6 onward.
    pub fn a114_seasonal_worker() -> Self {
        Self::new(
            "A114",
            Space::DayLaborer,
            vec![
                GainOption::always(Good::Grain, 1),
                GainOption::from_round(Good::Vegetable, 1, 6),
            ],
        )
    }

    /// A worker detail may name a printed reward, not a reward amount.
    /// Without one, use the first legal option from this rule.
    pub(crate) fn selected_gain(
        &self,
        space: Space,
        round: u8,
        requested: Option<Good>,
    ) -> Option<GainOption> {
        self.legal_options(space, round)
            .into_iter()
            .map(|(_, option)| option)
            .find(|option| requested.is_none_or(|good| option.good == good))
    }

    /// Return `(option_index, option)` pairs legal when using `space` in `round`.
    pub fn legal_options(&self, space: Space, round: u8) -> Vec<(usize, GainOption)> {
        if self.trigger_space != space {
            return Vec::new();
        }
        self.options
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, opt)| opt.is_available_in_round(round))
            .collect()
    }
}

/// Result of resolving a [`RoundGatedGainRule`] choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundGatedChoiceOutcome {
    pub card_id: String,
    pub chosen_index: usize,
    pub good: Good,
    pub amount: u32,
}

/// Register a [`RoundGatedGainRule`] on `player` without duplicating identical rules.
pub fn register_round_gated_gain_rule(player: &mut Player, rule: RoundGatedGainRule) {
    if !player.round_gated_gain_rules.contains(&rule) {
        player.round_gated_gain_rules.push(rule);
    }
}

/// Legal options available from a single [`RoundGatedGainRule`] on a given space and round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalRoundGatedGain {
    pub rule_index: usize,
    pub card_id: String,
    pub options: Vec<(usize, GainOption)>,
}

/// Enumerate all active [`LegalRoundGatedGain`] entries for `player` when
/// using `space` in `round`.
pub fn legal_round_gated_gains_for_player(
    player: &Player,
    space: Space,
    round: u8,
) -> Vec<LegalRoundGatedGain> {
    player
        .round_gated_gain_rules
        .iter()
        .enumerate()
        .filter_map(|(rule_index, rule)| {
            let options = rule.legal_options(space, round);
            if options.is_empty() {
                None
            } else {
                Some(LegalRoundGatedGain {
                    rule_index,
                    card_id: rule.card_id.clone(),
                    options,
                })
            }
        })
        .collect()
}

/// Validate and apply the chosen `option_index` of `player.round_gated_gain_rules[rule_index]`.
pub fn apply_round_gated_gain(
    player: &mut Player,
    rule_index: usize,
    option_index: usize,
    space: Space,
    round: u8,
) -> Result<RoundGatedChoiceOutcome, String> {
    let rule = player
        .round_gated_gain_rules
        .get(rule_index)
        .ok_or_else(|| format!("invalid round-gated gain rule index {rule_index}"))?;
    if rule.trigger_space != space {
        return Err(format!(
            "rule {} triggers on {:?}, not {:?}",
            rule.card_id, rule.trigger_space, space
        ));
    }
    let option = rule.options.get(option_index).copied().ok_or_else(|| {
        format!(
            "invalid option index {option_index} for rule {}",
            rule.card_id
        )
    })?;
    if !option.is_available_in_round(round) {
        return Err(format!(
            "option {option_index} for rule {} is not available in round {round}",
            rule.card_id
        ));
    }
    let card_id = rule.card_id.clone();
    player.supply.gain(option.good, option.amount);
    Ok(RoundGatedChoiceOutcome {
        card_id,
        chosen_index: option_index,
        good: option.good,
        amount: option.amount,
    })
}

// ---------------------------------------------------------------------------
// 2. Same-Good Prior Accumulation Predicate (A161 Patch Caretaker)
// ---------------------------------------------------------------------------

/// Canonical category of items accumulated on an accumulation space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumulationGoodKind {
    Good(Good),
    Animal(Animal),
}

/// Returns the accumulated good or animal kind for `space` in a `players`-player game,
/// or `None` if `space` is not an accumulation space.
pub fn accumulation_good_kind(space: Space, players: usize) -> Option<AccumulationGoodKind> {
    match space {
        Space::SheepMarket => Some(AccumulationGoodKind::Animal(Animal::Sheep)),
        Space::PigMarket => Some(AccumulationGoodKind::Animal(Animal::Boar)),
        Space::CattleMarket => Some(AccumulationGoodKind::Animal(Animal::Cattle)),
        // MeetingPlace accumulates food only in the cardless layout; A161
        // exists solely in the card game where it is not an accumulation
        // space (`Space::is_accumulation_space`), matching the dispatcher.
        Space::MeetingPlace => None,
        _ => space
            .accumulation_for(players)
            .map(|(good, _)| AccumulationGoodKind::Good(good)),
    }
}

/// Returns `true` if `current_space` is an accumulation space and `prior_used`
/// (evaluated BEFORE recording `current_space` for this placement) already contains
/// another accumulation space with the same [`AccumulationGoodKind`].
pub fn same_good_already_taken_before(
    prior_used: &BTreeSet<Space>,
    current_space: Space,
    players: usize,
) -> bool {
    let current_kind = match accumulation_good_kind(current_space, players) {
        Some(kind) => kind,
        None => return false,
    };
    prior_used.iter().copied().any(|prev| {
        prev != current_space && accumulation_good_kind(prev, players) == Some(current_kind)
    })
}

/// Persistent rule granting a resource whenever the owner uses an accumulation
/// space whose good kind was already taken earlier in the same work phase.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SameGoodAccumulationRule {
    pub card_id: String,
    pub reward_good: Good,
    pub reward_amount: u32,
}

impl SameGoodAccumulationRule {
    pub fn new(card_id: impl Into<String>, reward_good: Good, reward_amount: u32) -> Self {
        Self {
            card_id: card_id.into(),
            reward_good,
            reward_amount,
        }
    }

    /// A161 菜園の世話人 (Patch Caretaker): gain 1 vegetable when using an
    /// accumulation space for the same kind of good already taken this work phase.
    pub fn a161_patch_caretaker() -> Self {
        Self::new("A161", Good::Vegetable, 1)
    }
}

/// Result of applying a [`SameGoodAccumulationRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SameGoodRewardOutcome {
    pub card_id: String,
    pub good: Good,
    pub amount: u32,
}

/// Register a [`SameGoodAccumulationRule`] on `player` without duplicating identical rules.
pub fn register_same_good_accumulation_rule(player: &mut Player, rule: SameGoodAccumulationRule) {
    if !player.same_good_accumulation_rules.contains(&rule) {
        player.same_good_accumulation_rules.push(rule);
    }
}

/// Evaluate and apply all active [`SameGoodAccumulationRule`]s on `player`
/// against `prior_used` (before recording `current_space`).
pub fn apply_same_good_accumulation_rewards(
    player: &mut Player,
    prior_used: &BTreeSet<Space>,
    current_space: Space,
    players: usize,
) -> Vec<SameGoodRewardOutcome> {
    if !same_good_already_taken_before(prior_used, current_space, players) {
        return Vec::new();
    }
    let rules = player.same_good_accumulation_rules.clone();
    let mut outcomes = Vec::with_capacity(rules.len());
    for rule in rules {
        if rule.reward_amount > 0 {
            player.supply.gain(rule.reward_good, rule.reward_amount);
            outcomes.push(SameGoodRewardOutcome {
                card_id: rule.card_id,
                good: rule.reward_good,
                amount: rule.reward_amount,
            });
        }
    }
    outcomes
}

// ---------------------------------------------------------------------------
// 3. Per-Animal-Gained Event Payload Reward (C052 Huntsman's Hat)
// ---------------------------------------------------------------------------

/// Origin of newly gained animals for event-payload filtering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimalGainSource {
    /// Gained directly from the effect of an action space (e.g. Pig Market, Animal Market).
    ActionSpace,
    /// Gained from a card effect rather than an action space.
    CardEffect,
    /// Gained during the breeding phase of a harvest.
    Breeding,
}

/// Event payload describing newly gained animals (delta count, not total owned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalGainPayload {
    pub animal: Animal,
    /// Number of newly gained animals (the delta added to the player's farm/holdings).
    pub newly_gained: u32,
    pub source: AnimalGainSource,
    /// Action space that produced the gain, when `source == AnimalGainSource::ActionSpace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<Space>,
}

impl AnimalGainPayload {
    pub fn from_action_space(animal: Animal, newly_gained: u32, space: Space) -> Self {
        Self {
            animal,
            newly_gained,
            source: AnimalGainSource::ActionSpace,
            space: Some(space),
        }
    }
}

/// Persistent rule granting `reward_per_animal` of `reward_good` for each newly
/// gained animal matching `animal` and optional `required_source`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PerAnimalGainedRule {
    pub card_id: String,
    pub animal: Animal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_source: Option<AnimalGainSource>,
    pub reward_good: Good,
    pub reward_per_animal: u32,
}

impl PerAnimalGainedRule {
    pub fn new(
        card_id: impl Into<String>,
        animal: Animal,
        required_source: Option<AnimalGainSource>,
        reward_good: Good,
        reward_per_animal: u32,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            animal,
            required_source,
            reward_good,
            reward_per_animal,
        }
    }

    /// C052 猟師の帽子 (Huntsman's Hat): for each new wild boar gained from an
    /// action space effect, also gain 1 food.
    pub fn c052_huntsmans_hat() -> Self {
        Self::new(
            "C052",
            Animal::Boar,
            Some(AnimalGainSource::ActionSpace),
            Good::Food,
            1,
        )
    }

    /// Compute the total reward amount for `payload` (returns `0` if not triggered).
    pub fn reward_for(&self, payload: &AnimalGainPayload) -> u32 {
        if payload.animal != self.animal || payload.newly_gained == 0 {
            return 0;
        }
        if let Some(required) = self.required_source {
            if payload.source != required {
                return 0;
            }
        }
        payload.newly_gained.saturating_mul(self.reward_per_animal)
    }
}

/// Result of applying a [`PerAnimalGainedRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerAnimalRewardOutcome {
    pub card_id: String,
    pub good: Good,
    pub amount: u32,
}

/// Returns `true` if `player` owns a cooking improvement (Fireplace or Cooking Hearth),
/// matching C052's `has_improvement(cooking_improvement)` prerequisite.
pub fn has_cooking_improvement(player: &Player) -> bool {
    player.improvements.iter().any(|imp| imp.is_cooking())
}

/// Register a [`PerAnimalGainedRule`] on `player` without duplicating identical rules.
pub fn register_per_animal_gained_rule(player: &mut Player, rule: PerAnimalGainedRule) {
    if !player.per_animal_gained_rules.contains(&rule) {
        player.per_animal_gained_rules.push(rule);
    }
}

/// Evaluate and apply all active [`PerAnimalGainedRule`]s on `player` for `payload`.
pub fn apply_per_animal_gained_rules(
    player: &mut Player,
    payload: &AnimalGainPayload,
) -> Vec<PerAnimalRewardOutcome> {
    let rules = player.per_animal_gained_rules.clone();
    let mut outcomes = Vec::new();
    for rule in rules {
        let amount = rule.reward_for(payload);
        if amount > 0 {
            player.supply.gain(rule.reward_good, amount);
            outcomes.push(PerAnimalRewardOutcome {
                card_id: rule.card_id,
                good: rule.reward_good,
                amount,
            });
        }
    }
    outcomes
}

// ---------------------------------------------------------------------------
// 4. Cross-Space Accumulation Threshold / Range Mapping (D110 Fish Farmer)
// ---------------------------------------------------------------------------

/// Persistent rule that triggers on `trigger_space` when `inspected_space`'s
/// accumulated count lies within `[min_accumulated, max_accumulated]` (inclusive).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AccumulationThresholdRule {
    pub card_id: String,
    pub trigger_space: Space,
    pub inspected_space: Space,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_accumulated: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_accumulated: Option<u32>,
    pub reward_good: Good,
    pub reward_amount: u32,
}

impl AccumulationThresholdRule {
    pub fn new(
        card_id: impl Into<String>,
        trigger_space: Space,
        inspected_space: Space,
        min_accumulated: Option<u32>,
        max_accumulated: Option<u32>,
        reward_good: Good,
        reward_amount: u32,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            trigger_space,
            inspected_space,
            min_accumulated,
            max_accumulated,
            reward_good,
            reward_amount,
        }
    }

    /// D110 養魚家 (Fish Farmer): mutually exclusive mapping from Fishing food
    /// count (1 / 2 / 3+) to Reed Bank / Clay Pit / Forest, each granting 2 food.
    pub fn d110_fish_farmer_rules() -> Vec<Self> {
        vec![
            Self::new(
                "D110",
                Space::ReedBank,
                Space::Fishing,
                Some(1),
                Some(1),
                Good::Food,
                2,
            ),
            Self::new(
                "D110",
                Space::ClayPit,
                Space::Fishing,
                Some(2),
                Some(2),
                Good::Food,
                2,
            ),
            Self::new(
                "D110",
                Space::Forest,
                Space::Fishing,
                Some(3),
                None,
                Good::Food,
                2,
            ),
        ]
    }

    /// Returns `true` if `used_space` matches `trigger_space` and `inspected_space`'s
    /// count in `accumulations` satisfies both bounds.
    pub fn matches(&self, used_space: Space, accumulations: &BTreeMap<Space, u32>) -> bool {
        if self.trigger_space != used_space {
            return false;
        }
        let count = accumulations
            .get(&self.inspected_space)
            .copied()
            .unwrap_or(0);
        if let Some(min) = self.min_accumulated {
            if count < min {
                return false;
            }
        }
        if let Some(max) = self.max_accumulated {
            if count > max {
                return false;
            }
        }
        true
    }
}

/// Result of applying an [`AccumulationThresholdRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccumulationThresholdOutcome {
    pub card_id: String,
    pub good: Good,
    pub amount: u32,
}

/// Register an [`AccumulationThresholdRule`] on `player` without duplicating identical rules.
pub fn register_accumulation_threshold_rule(player: &mut Player, rule: AccumulationThresholdRule) {
    if !player.accumulation_threshold_rules.contains(&rule) {
        player.accumulation_threshold_rules.push(rule);
    }
}

/// Register all D110 Fish Farmer threshold branches on `player`.
pub fn register_d110_fish_farmer(player: &mut Player) {
    for rule in AccumulationThresholdRule::d110_fish_farmer_rules() {
        register_accumulation_threshold_rule(player, rule);
    }
}

/// Evaluate and apply all matching [`AccumulationThresholdRule`]s on `player`
/// for `used_space` against the `accumulations` snapshot.
pub fn apply_accumulation_threshold_rules(
    player: &mut Player,
    used_space: Space,
    accumulations: &BTreeMap<Space, u32>,
) -> Vec<AccumulationThresholdOutcome> {
    let rules = player.accumulation_threshold_rules.clone();
    let mut outcomes = Vec::new();
    for rule in rules {
        if rule.matches(used_space, accumulations) && rule.reward_amount > 0 {
            player.supply.gain(rule.reward_good, rule.reward_amount);
            outcomes.push(AccumulationThresholdOutcome {
                card_id: rule.card_id,
                good: rule.reward_good,
                amount: rule.reward_amount,
            });
        }
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game, Improvement};

    // -----------------------------------------------------------------------
    // 1. A114 Seasonal Worker: Round-Gated Resource Choice
    // -----------------------------------------------------------------------

    #[test]
    fn a114_before_round_6_only_grain_is_legal() {
        let mut player = Player::new(0, 0);
        register_round_gated_gain_rule(&mut player, RoundGatedGainRule::a114_seasonal_worker());

        let legal_r5 = legal_round_gated_gains_for_player(&player, Space::DayLaborer, 5);
        assert_eq!(legal_r5.len(), 1);
        assert_eq!(legal_r5[0].rule_index, 0);
        assert_eq!(legal_r5[0].options.len(), 1);
        assert_eq!(legal_r5[0].options[0].0, 0);
        assert_eq!(legal_r5[0].options[0].1.good, Good::Grain);

        // Vegetable option (index 1) must be rejected in round 5.
        assert!(apply_round_gated_gain(&mut player, 0, 1, Space::DayLaborer, 5).is_err());
        assert_eq!(player.supply.get(Good::Vegetable), 0);

        // Grain option (index 0) succeeds in round 5.
        let outcome = apply_round_gated_gain(&mut player, 0, 0, Space::DayLaborer, 5).unwrap();
        assert_eq!(outcome.card_id, "A114");
        assert_eq!(outcome.good, Good::Grain);
        assert_eq!(outcome.amount, 1);
        assert_eq!(player.supply.get(Good::Grain), 1);
    }

    #[test]
    fn a114_from_round_6_allows_vegetable_instead_of_grain() {
        let mut player = Player::new(0, 0);
        register_round_gated_gain_rule(&mut player, RoundGatedGainRule::a114_seasonal_worker());

        let legal_r6 = legal_round_gated_gains_for_player(&player, Space::DayLaborer, 6);
        assert_eq!(legal_r6.len(), 1);
        assert_eq!(legal_r6[0].options.len(), 2);
        assert_eq!(legal_r6[0].options[0].1.good, Good::Grain);
        assert_eq!(legal_r6[0].options[1].1.good, Good::Vegetable);

        // Non-DayLaborer space does not trigger.
        assert!(legal_round_gated_gains_for_player(&player, Space::Forest, 6).is_empty());
        assert!(apply_round_gated_gain(&mut player, 0, 1, Space::Forest, 6).is_err());

        // Choosing vegetable in round 6 credits 1 vegetable and 0 grain.
        let outcome = apply_round_gated_gain(&mut player, 0, 1, Space::DayLaborer, 6).unwrap();
        assert_eq!(outcome.good, Good::Vegetable);
        assert_eq!(outcome.amount, 1);
        assert_eq!(player.supply.get(Good::Vegetable), 1);
        assert_eq!(player.supply.get(Good::Grain), 0);
    }

    // -----------------------------------------------------------------------
    // 2. A161 Patch Caretaker: Same-Good Prior Accumulation Predicate
    // -----------------------------------------------------------------------

    #[test]
    fn a161_triggers_only_when_same_good_taken_earlier_this_work_phase() {
        let mut player = Player::new(0, 0);
        register_same_good_accumulation_rule(
            &mut player,
            SameGoodAccumulationRule::a161_patch_caretaker(),
        );

        let mut prior = BTreeSet::new();
        // First wood space (Forest): no prior wood space -> does not trigger.
        let first = apply_same_good_accumulation_rewards(&mut player, &prior, Space::Forest, 4);
        assert!(first.is_empty());
        assert_eq!(player.supply.get(Good::Vegetable), 0);
        prior.insert(Space::Forest);

        // Different good (ClayPit): does not trigger.
        let diff = apply_same_good_accumulation_rewards(&mut player, &prior, Space::ClayPit, 4);
        assert!(diff.is_empty());
        assert_eq!(player.supply.get(Good::Vegetable), 0);
        prior.insert(Space::ClayPit);

        // Second wood space (Grove): Forest was already taken -> gains 1 vegetable.
        let second_wood =
            apply_same_good_accumulation_rewards(&mut player, &prior, Space::Grove, 4);
        assert_eq!(second_wood.len(), 1);
        assert_eq!(second_wood[0].card_id, "A161");
        assert_eq!(second_wood[0].good, Good::Vegetable);
        assert_eq!(second_wood[0].amount, 1);
        assert_eq!(player.supply.get(Good::Vegetable), 1);
        prior.insert(Space::Grove);

        // Second clay space (Hollow): ClayPit was already taken -> gains another vegetable.
        let second_clay =
            apply_same_good_accumulation_rewards(&mut player, &prior, Space::Hollow, 4);
        assert_eq!(second_clay.len(), 1);
        assert_eq!(player.supply.get(Good::Vegetable), 2);

        // Non-accumulation space (DayLaborer) never triggers.
        let non_accum =
            apply_same_good_accumulation_rewards(&mut player, &prior, Space::DayLaborer, 4);
        assert!(non_accum.is_empty());
        assert_eq!(player.supply.get(Good::Vegetable), 2);
    }

    #[test]
    fn a161_never_counts_current_space_against_itself() {
        let mut prior = BTreeSet::new();
        prior.insert(Space::Forest);
        // Even if Forest is already present in the set, it does not self-match.
        assert!(!same_good_already_taken_before(&prior, Space::Forest, 4));
        // A distinct wood accumulation space (Copse) matches Forest.
        assert!(same_good_already_taken_before(&prior, Space::Copse, 4));
    }

    // -----------------------------------------------------------------------
    // 3. C052 Huntsman's Hat: Per-Animal-Gained Event Payload Reward
    // -----------------------------------------------------------------------

    #[test]
    fn c052_grants_one_food_per_new_boar_from_action_space() {
        let mut player = Player::new(0, 0);
        assert!(!has_cooking_improvement(&player));
        player.improvements.push(Improvement::Fireplace2);
        assert!(has_cooking_improvement(&player));

        register_per_animal_gained_rule(&mut player, PerAnimalGainedRule::c052_huntsmans_hat());

        // 1 boar from Pig Market -> +1 food.
        let one_boar = AnimalGainPayload::from_action_space(Animal::Boar, 1, Space::PigMarket);
        let res1 = apply_per_animal_gained_rules(&mut player, &one_boar);
        assert_eq!(res1.len(), 1);
        assert_eq!(res1[0].card_id, "C052");
        assert_eq!(res1[0].amount, 1);
        assert_eq!(player.supply.get(Good::Food), 1);

        // 3 boars from Pig Market -> +3 food.
        let three_boars = AnimalGainPayload::from_action_space(Animal::Boar, 3, Space::PigMarket);
        let res3 = apply_per_animal_gained_rules(&mut player, &three_boars);
        assert_eq!(res3.len(), 1);
        assert_eq!(res3[0].amount, 3);
        assert_eq!(player.supply.get(Good::Food), 4);

        // Sheep from Sheep Market -> 0 food.
        let sheep = AnimalGainPayload::from_action_space(Animal::Sheep, 2, Space::SheepMarket);
        assert!(apply_per_animal_gained_rules(&mut player, &sheep).is_empty());

        // Boar from Breeding or CardEffect -> 0 food.
        let breeding_boar = AnimalGainPayload {
            animal: Animal::Boar,
            newly_gained: 1,
            source: AnimalGainSource::Breeding,
            space: None,
        };
        assert!(apply_per_animal_gained_rules(&mut player, &breeding_boar).is_empty());
        assert_eq!(player.supply.get(Good::Food), 4);
    }

    // -----------------------------------------------------------------------
    // 4. D110 Fish Farmer: Cross-Space Accumulation Threshold Mapping
    // -----------------------------------------------------------------------

    #[test]
    fn d110_mutually_exclusive_fishing_mapping() {
        let mut player = Player::new(0, 0);
        register_d110_fish_farmer(&mut player);

        // Fishing == 0 -> none trigger.
        let mut acc = BTreeMap::new();
        acc.insert(Space::Fishing, 0);
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ReedBank, &acc).is_empty());
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ClayPit, &acc).is_empty());
        assert!(apply_accumulation_threshold_rules(&mut player, Space::Forest, &acc).is_empty());
        assert_eq!(player.supply.get(Good::Food), 0);

        // Fishing == 1 -> Reed Bank ONLY.
        acc.insert(Space::Fishing, 1);
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ClayPit, &acc).is_empty());
        assert!(apply_accumulation_threshold_rules(&mut player, Space::Forest, &acc).is_empty());
        let r1 = apply_accumulation_threshold_rules(&mut player, Space::ReedBank, &acc);
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].amount, 2);
        assert_eq!(player.supply.get(Good::Food), 2);

        // Fishing == 2 -> Clay Pit ONLY (Reed Bank must NOT trigger).
        acc.insert(Space::Fishing, 2);
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ReedBank, &acc).is_empty());
        assert!(apply_accumulation_threshold_rules(&mut player, Space::Forest, &acc).is_empty());
        let r2 = apply_accumulation_threshold_rules(&mut player, Space::ClayPit, &acc);
        assert_eq!(r2.len(), 1);
        assert_eq!(r2[0].amount, 2);
        assert_eq!(player.supply.get(Good::Food), 4);

        // Fishing == 3 (and >= 3) -> Forest ONLY (Reed Bank & Clay Pit must NOT trigger).
        acc.insert(Space::Fishing, 4);
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ReedBank, &acc).is_empty());
        assert!(apply_accumulation_threshold_rules(&mut player, Space::ClayPit, &acc).is_empty());
        let r3 = apply_accumulation_threshold_rules(&mut player, Space::Forest, &acc);
        assert_eq!(r3.len(), 1);
        assert_eq!(r3[0].amount, 2);
        assert_eq!(player.supply.get(Good::Food), 6);
    }

    // -----------------------------------------------------------------------
    // 5. Game Delegate, Serde Round-Trip & LOG_VERSION=5 state_hash Stability
    // -----------------------------------------------------------------------

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!baseline_player_json.contains("round_gated_gain_rules"));
        assert!(!baseline_player_json.contains("same_good_accumulation_rules"));
        assert!(!baseline_player_json.contains("per_animal_gained_rules"));
        assert!(!baseline_player_json.contains("accumulation_threshold_rules"));

        register_round_gated_gain_rule(
            &mut game.public.players[0],
            RoundGatedGainRule::a114_seasonal_worker(),
        );
        register_same_good_accumulation_rule(
            &mut game.public.players[0],
            SameGoodAccumulationRule::a161_patch_caretaker(),
        );
        register_per_animal_gained_rule(
            &mut game.public.players[0],
            PerAnimalGainedRule::c052_huntsmans_hat(),
        );
        register_d110_fish_farmer(&mut game.public.players[0]);

        // LOG_VERSION=5 state_hash must stay identical (excluded from PlayerHashMaterialV5).
        assert_eq!(game.state_hash(), baseline_hash);

        // Serde round-trip preserves all 4 rule collections cleanly.
        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].round_gated_gain_rules,
            game.public.players[0].round_gated_gain_rules
        );
        assert_eq!(
            decoded.public.players[0].same_good_accumulation_rules,
            game.public.players[0].same_good_accumulation_rules
        );
        assert_eq!(
            decoded.public.players[0].per_animal_gained_rules,
            game.public.players[0].per_animal_gained_rules
        );
        assert_eq!(
            decoded.public.players[0].accumulation_threshold_rules,
            game.public.players[0].accumulation_threshold_rules
        );
        assert_eq!(decoded.state_hash(), baseline_hash);
    }

    #[test]
    fn game_delegate_methods_operate_on_live_state() {
        let mut game = Game::new(Config::default());
        register_round_gated_gain_rule(
            &mut game.public.players[0],
            RoundGatedGainRule::a114_seasonal_worker(),
        );
        register_d110_fish_farmer(&mut game.public.players[0]);

        game.public.round = 6;
        let opts = game.legal_round_gated_gains(0, Space::DayLaborer);
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].options.len(), 2);

        let chosen = game
            .apply_round_gated_gain(0, 0, 1, Space::DayLaborer)
            .unwrap();
        assert_eq!(chosen.good, Good::Vegetable);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 1);

        game.public.accumulations.insert(Space::Fishing, 2);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let fish_res = game
            .apply_accumulation_threshold_rules(0, Space::ClayPit)
            .unwrap();
        assert_eq!(fish_res.len(), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
    }
}
