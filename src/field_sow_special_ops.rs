//! Shared foundation primitives for Issue #1015 (sowing & field-related 6 cards:
//! A017, A020, A105, C020, D141, E018):
//!
//! 1. **Round-Gate & Round-Banded Play Cost** (A020 Double-Turn Plow: 1 grain in rounds 1-3,
//!    1 grain + 1 food in rounds 4-5, unplayable in rounds 6+; C020 Mole Plow: round 9+).
//! 2. **Player-Count Eligibility Projection** (D141 Seed Seller: 3+ players only, ineligible in 2p).
//! 3. **Field-Gained Event & Per-Tile Reward Dispatcher** (A105 Barrow Pusher: +1 clay and +1 food
//!    per newly gained field tile across all plow sources, plus up-to-N plowing for A020).
//! 4. **Worker-Space Bonus Plow & Resource Bonus Rules** (C020 Mole Plow on Farmland/Cultivation;
//!    D141 Seed Seller strictly on Grain Seeds, not Grain Utilization / Sow).
//! 5. **Animal-Accommodation Completion Event & Once-Per-Game Optional Plow** (A017 Reclamation
//!    Plow: once per game, after accommodating all animals taken from an accumulation space, plow
//!    1 field; declining preserves the once-per-game charge).
//! 6. **Post-Minor-Improvement Optional Paid-Plow Pending Channel** (E018 Seed Almanac: after
//!    playing a subsequent minor improvement from hand, optionally pay 1 food to plow 1 field).
//!
//! All state stored on [`Player`] lives inside [`FieldSowSpecialState`] with
//! `#[serde(default, skip_serializing_if = "FieldSowSpecialState::is_empty")]` and is excluded
//! from `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`, legacy saves, and
//! MCTS digest compatibility when no rule is active.

use crate::model::{Good, Player, Space};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Minimum valid Agricola round number.
pub const MIN_ROUND: u8 = 1;
/// Maximum valid Agricola round number.
pub const MAX_ROUND: u8 = 14;

// ---------------------------------------------------------------------------
// 1. Round-Gate & Round-Banded Play Cost (A020, C020)
// ---------------------------------------------------------------------------

/// Inclusive round-window playability gate for cards restricted to specific rounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoundPlayGate {
    /// Earliest round in which the card may be played (`None` = round 1).
    pub min_round: Option<u8>,
    /// Latest round in which the card may be played (`None` = round 14).
    pub max_round: Option<u8>,
}

impl RoundPlayGate {
    pub const fn new(min_round: Option<u8>, max_round: Option<u8>) -> Self {
        Self {
            min_round,
            max_round,
        }
    }

    /// Canonical round gate for C020 (もぐら鋤 / Mole Plow): playable in round 9 or later.
    pub const fn c020_mole_plow() -> Self {
        Self {
            min_round: Some(9),
            max_round: None,
        }
    }

    /// Canonical round window for A020 (畝立て鋤 / Double-Turn Plow): playable in rounds 1-5 only.
    pub const fn a020_double_turn_plow() -> Self {
        Self {
            min_round: Some(1),
            max_round: Some(5),
        }
    }

    /// Returns `true` when `round` is within `[MIN_ROUND, MAX_ROUND]` and satisfies the gate.
    pub fn is_playable_in_round(&self, round: u8) -> bool {
        if !(MIN_ROUND..=MAX_ROUND).contains(&round) {
            return false;
        }
        if self.min_round.is_some_and(|min| round < min) {
            return false;
        }
        if self.max_round.is_some_and(|max| round > max) {
            return false;
        }
        true
    }
}

/// One inclusive round band mapping `[min_round, max_round]` to a resource cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundCostBand {
    pub min_round: u8,
    pub max_round: u8,
    pub cost: BTreeMap<Good, u32>,
}

impl RoundCostBand {
    pub fn new(min_round: u8, max_round: u8, cost: BTreeMap<Good, u32>) -> Self {
        Self {
            min_round,
            max_round,
            cost,
        }
    }

    pub fn matches_round(&self, round: u8) -> bool {
        (MIN_ROUND..=MAX_ROUND).contains(&round)
            && (self.min_round..=self.max_round).contains(&round)
    }
}

/// Round-dependent play cost rule (e.g. A020 Double-Turn Plow).
/// Rounds not covered by any band are unplayable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBandedCostRule {
    pub card_id: String,
    pub bands: Vec<RoundCostBand>,
}

impl RoundBandedCostRule {
    pub fn new(card_id: impl Into<String>, bands: Vec<RoundCostBand>) -> Self {
        Self {
            card_id: card_id.into(),
            bands,
        }
    }

    /// Canonical round-banded cost for A020 (畝立て鋤 / Double-Turn Plow):
    /// - Rounds 1-3: 1 grain
    /// - Rounds 4-5: 1 grain + 1 food
    /// - Rounds 6-14: unplayable (`None`)
    pub fn a020_double_turn_plow() -> Self {
        Self::new(
            "A020",
            vec![
                RoundCostBand::new(1, 3, BTreeMap::from([(Good::Grain, 1)])),
                RoundCostBand::new(4, 5, BTreeMap::from([(Good::Grain, 1), (Good::Food, 1)])),
            ],
        )
    }

    /// Resolve the resource cost for `round`, or `None` if unplayable in `round`.
    pub fn cost_for_round(&self, round: u8) -> Option<&BTreeMap<Good, u32>> {
        self.bands
            .iter()
            .find(|band| band.matches_round(round))
            .map(|band| &band.cost)
    }

    /// Returns `true` if the card has a legal cost band in `round`.
    pub fn is_playable_in_round(&self, round: u8) -> bool {
        self.cost_for_round(round).is_some()
    }

    /// Returns `true` if the card is playable in `round` and `player.supply` can cover the cost.
    pub fn can_afford_in_round(&self, player: &Player, round: u8) -> bool {
        let Some(cost) = self.cost_for_round(round) else {
            return false;
        };
        can_afford_cost(player, cost)
    }

    /// Validate round playability and pay the resolved cost from `player.supply`.
    pub fn pay_for_round(
        &self,
        player: &mut Player,
        round: u8,
    ) -> Result<BTreeMap<Good, u32>, String> {
        let Some(cost) = self.cost_for_round(round) else {
            return Err(format!(
                "card {} is not playable in round {}",
                self.card_id, round
            ));
        };
        pay_cost(player, cost)?;
        Ok(cost.clone())
    }
}

// ---------------------------------------------------------------------------
// 2. Player-Count Eligibility Projection (D141: 3+ players only)
// ---------------------------------------------------------------------------

/// Player-count eligibility window for separating 3+ player cards (such as D141)
/// from 2-player pools and verification projections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlayerCountEligibility {
    pub min_players: u8,
    pub max_players: Option<u8>,
}

impl PlayerCountEligibility {
    pub const fn new(min_players: u8, max_players: Option<u8>) -> Self {
        Self {
            min_players,
            max_players,
        }
    }

    /// Eligible in 2, 3, and 4 player games.
    pub const fn standard_2_to_4() -> Self {
        Self {
            min_players: 2,
            max_players: Some(4),
        }
    }

    /// Eligible only in 3+ player games (canonical for D141 Seed Seller).
    pub const fn three_plus_players() -> Self {
        Self {
            min_players: 3,
            max_players: None,
        }
    }

    /// Returns `true` when `player_count` is inside the eligibility window.
    pub fn is_eligible(&self, player_count: usize) -> bool {
        if player_count < usize::from(self.min_players) {
            return false;
        }
        if self
            .max_players
            .is_some_and(|max| player_count > usize::from(max))
        {
            return false;
        }
        true
    }
}

/// Project a list of `(card_id, eligibility)` pairs to the card IDs legal for `player_count`.
pub fn filter_eligible_card_ids<'a>(
    entries: &'a [(&'a str, PlayerCountEligibility)],
    player_count: usize,
) -> Vec<&'a str> {
    entries
        .iter()
        .filter(|(_, eligibility)| eligibility.is_eligible(player_count))
        .map(|(card_id, _)| *card_id)
        .collect()
}

// ---------------------------------------------------------------------------
// 3. Field-Gained Event & Per-Tile Reward Dispatcher (A105 + A020 up-to-N)
// ---------------------------------------------------------------------------

/// Origin of newly gained field tiles for `after_field_gained` hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldGainSource {
    FarmlandSpace,
    CultivationSpace,
    CardOnPlay,
    WorkerSpaceBonusPlow,
    AnimalAccommodationPlow,
    PostMinorPaidPlow,
    FutureRoundDelivery,
    Other,
}

/// Event emitted whenever a player gains one or more new field tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldGainedEvent {
    pub source: FieldGainSource,
    pub fields_gained: u32,
}

/// Persistent rule triggered whenever the owner gains new field tiles (e.g. A105 Barrow Pusher).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterFieldGainedRule {
    pub card_id: String,
    pub per_field_rewards: BTreeMap<Good, u32>,
}

impl AfterFieldGainedRule {
    pub fn new(card_id: impl Into<String>, per_field_rewards: BTreeMap<Good, u32>) -> Self {
        Self {
            card_id: card_id.into(),
            per_field_rewards,
        }
    }

    /// Canonical rule for A105 (猫車押し / Barrow Pusher):
    /// each newly gained field tile grants 1 clay and 1 food.
    pub fn a105_barrow_pusher() -> Self {
        Self::new("A105", BTreeMap::from([(Good::Clay, 1), (Good::Food, 1)]))
    }
}

/// Result of plowing fields and/or dispatching `after_field_gained` rewards.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldGainRewardOutcome {
    pub fields_gained: u32,
    pub triggered_cards: Vec<String>,
    pub total_rewards: BTreeMap<Good, u32>,
}

/// Returns `true` if `player` currently has at least one legal farmyard cell to plow.
pub fn can_plow_field(player: &Player) -> bool {
    let mut probe = player.clone();
    probe.plow_field().is_ok()
}

/// Dispatch an `after_field_gained` event to all active [`AfterFieldGainedRule`]s on `player`.
pub fn dispatch_field_gained(
    player: &mut Player,
    event: FieldGainedEvent,
) -> FieldGainRewardOutcome {
    if event.fields_gained == 0 {
        return FieldGainRewardOutcome::default();
    }
    let rules = player.field_sow_special.after_field_gained_rules.clone();
    let mut outcome = FieldGainRewardOutcome {
        fields_gained: event.fields_gained,
        triggered_cards: Vec::new(),
        total_rewards: BTreeMap::new(),
    };
    for rule in rules {
        let mut granted_any = false;
        for (good, per_tile) in &rule.per_field_rewards {
            let total = per_tile
                .checked_mul(event.fields_gained)
                .expect("field-gained reward overflow");
            if total > 0 {
                player.supply.gain(*good, total);
                *outcome.total_rewards.entry(*good).or_insert(0) += total;
                granted_any = true;
            }
        }
        if granted_any {
            outcome.triggered_cards.push(rule.card_id);
        }
    }
    outcome
}

/// Plow up to `max_fields` legal farmyard tiles on `player`, then dispatch
/// `after_field_gained` rewards for the exact number of tiles plowed.
///
/// Covers A020's "immediately plow up to 2 fields" as well as bonus plows from
/// A017, C020, and E018 while automatically chaining into A105 Barrow Pusher.
pub fn plow_up_to_fields_with_rewards(
    player: &mut Player,
    max_fields: u32,
    source: FieldGainSource,
) -> FieldGainRewardOutcome {
    let mut plowed = 0u32;
    for _ in 0..max_fields {
        if player.plow_field().is_ok() {
            plowed += 1;
        } else {
            break;
        }
    }
    dispatch_field_gained(
        player,
        FieldGainedEvent {
            source,
            fields_gained: plowed,
        },
    )
}

// ---------------------------------------------------------------------------
// 4. Worker-Space Bonus Plow & Resource Bonus Rules (C020, D141)
// ---------------------------------------------------------------------------

/// Persistent rule granting an optional or mandatory additional plow when using
/// specific worker action spaces (e.g. C020 Mole Plow on Farmland / Cultivation).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerSpaceBonusPlowRule {
    pub card_id: String,
    pub spaces: Vec<Space>,
    pub max_fields: u32,
    #[serde(default = "default_true")]
    pub optional: bool,
}

impl WorkerSpaceBonusPlowRule {
    pub fn new(
        card_id: impl Into<String>,
        spaces: Vec<Space>,
        max_fields: u32,
        optional: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            spaces,
            max_fields,
            optional,
        }
    }

    /// Canonical rule for C020 (もぐら鋤 / Mole Plow):
    /// each time you use Farmland or Cultivation, optionally plow 1 additional field.
    pub fn c020_mole_plow() -> Self {
        Self::new("C020", vec![Space::Farmland, Space::Cultivation], 1, true)
    }

    pub fn matches_space(&self, space: Space) -> bool {
        self.spaces.contains(&space)
    }
}

/// Persistent rule granting extra resources when using specific worker action spaces
/// (e.g. D141 Seed Seller on Grain Seeds, explicitly excluding Grain Utilization / Sow).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerSpaceResourceBonusRule {
    pub card_id: String,
    pub spaces: Vec<Space>,
    pub rewards: BTreeMap<Good, u32>,
}

impl WorkerSpaceResourceBonusRule {
    pub fn new(
        card_id: impl Into<String>,
        spaces: Vec<Space>,
        rewards: BTreeMap<Good, u32>,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            spaces,
            rewards,
        }
    }

    /// Canonical ongoing rule for D141 (種屋 / Seed Seller):
    /// each time you use the Grain Seeds action space (not Grain Utilization / Sow),
    /// gain 1 additional grain.
    pub fn d141_seed_seller() -> Self {
        Self::new(
            "D141",
            vec![Space::GrainSeeds],
            BTreeMap::from([(Good::Grain, 1)]),
        )
    }

    pub fn matches_space(&self, space: Space) -> bool {
        self.spaces.contains(&space)
    }
}

/// Return all active worker-space bonus plow rules on `player` matching `space`.
pub fn matching_worker_space_bonus_plows(
    player: &Player,
    space: Space,
) -> Vec<&WorkerSpaceBonusPlowRule> {
    player
        .field_sow_special
        .worker_space_bonus_plow_rules
        .iter()
        .filter(|rule| rule.matches_space(space))
        .collect()
}

/// Resolve a matching worker-space bonus plow rule (`card_id`) after using `space`.
pub fn apply_worker_space_bonus_plow(
    player: &mut Player,
    space: Space,
    card_id: &str,
    accept: bool,
) -> Result<FieldGainRewardOutcome, String> {
    let rule = player
        .field_sow_special
        .worker_space_bonus_plow_rules
        .iter()
        .find(|r| r.card_id == card_id && r.matches_space(space))
        .cloned()
        .ok_or_else(|| {
            format!(
                "no active worker-space bonus plow rule for card {} on {:?}",
                card_id, space
            )
        })?;

    if !accept {
        if !rule.optional {
            return Err(format!(
                "worker-space bonus plow rule {} is mandatory and cannot be declined",
                card_id
            ));
        }
        return Ok(FieldGainRewardOutcome::default());
    }

    Ok(plow_up_to_fields_with_rewards(
        player,
        rule.max_fields,
        FieldGainSource::WorkerSpaceBonusPlow,
    ))
}

/// Apply all matching worker-space resource bonus rules (e.g. D141 on `Space::GrainSeeds`).
pub fn apply_worker_space_resource_bonuses(
    player: &mut Player,
    space: Space,
) -> BTreeMap<Good, u32> {
    let rules = player
        .field_sow_special
        .worker_space_resource_bonus_rules
        .clone();
    let mut granted = BTreeMap::new();
    for rule in rules {
        if !rule.matches_space(space) {
            continue;
        }
        for (good, amount) in rule.rewards {
            if amount > 0 {
                player.supply.gain(good, amount);
                *granted.entry(good).or_insert(0) += amount;
            }
        }
    }
    granted
}

// ---------------------------------------------------------------------------
// 5. Animal-Accommodation Completion & Once-Per-Game Plow (A017)
// ---------------------------------------------------------------------------

/// Context describing the outcome of an animal-accommodation step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalAccommodationContext {
    /// True when the animals were taken from an animal accumulation space
    /// (e.g. Sheep Market, Pig Market, Cattle Market).
    pub from_accumulation_space: bool,
    /// Total number of animals taken from the source.
    pub animals_taken: u32,
    /// Number of those animals actually accommodated on the farm/cards (not cooked/discarded).
    pub animals_accommodated: u32,
}

impl AnimalAccommodationContext {
    pub const fn new(
        from_accumulation_space: bool,
        animals_taken: u32,
        animals_accommodated: u32,
    ) -> Self {
        Self {
            from_accumulation_space,
            animals_taken,
            animals_accommodated,
        }
    }

    /// Evaluates the `all_accumulated_animals_accommodated` predicate for A017.
    pub const fn all_accumulated_animals_accommodated(&self) -> bool {
        self.from_accumulation_space
            && self.animals_taken > 0
            && self.animals_accommodated == self.animals_taken
    }
}

/// Persistent rule triggered after animal accommodation (e.g. A017 Reclamation Plow).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalAccommodationPlowRule {
    pub card_id: String,
    pub max_fields: u32,
    #[serde(default = "default_true")]
    pub optional: bool,
    #[serde(default = "default_true")]
    pub once_per_game: bool,
    #[serde(default = "default_true")]
    pub require_all_accumulated_accommodated: bool,
}

impl AnimalAccommodationPlowRule {
    pub fn new(
        card_id: impl Into<String>,
        max_fields: u32,
        optional: bool,
        once_per_game: bool,
        require_all_accumulated_accommodated: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            max_fields,
            optional,
            once_per_game,
            require_all_accumulated_accommodated,
        }
    }

    /// Canonical rule for A017 (開墾鋤 / Reclamation Plow):
    /// once per game, after accommodating all animals taken from an accumulation space,
    /// optionally plow 1 field.
    pub fn a017_reclamation_plow() -> Self {
        Self::new("A017", 1, true, true, true)
    }
}

/// Return all active animal-accommodation plow rules on `player` that can fire for `ctx`.
pub fn eligible_animal_accommodation_plows(
    player: &Player,
    ctx: AnimalAccommodationContext,
) -> Vec<&AnimalAccommodationPlowRule> {
    player
        .field_sow_special
        .animal_accommodation_plow_rules
        .iter()
        .filter(|rule| {
            if rule.once_per_game
                && player
                    .field_sow_special
                    .used_once_per_game_cards
                    .contains(&rule.card_id)
            {
                return false;
            }
            if rule.require_all_accumulated_accommodated {
                ctx.all_accumulated_animals_accommodated()
            } else {
                ctx.animals_accommodated > 0
            }
        })
        .collect()
}

/// Resolve an eligible animal-accommodation plow rule (`card_id`).
///
/// Declining an optional once-per-game rule does NOT consume its charge.
/// Accepting consumes the once-per-game charge when at least 1 field is plowed
/// and triggers `after_field_gained` rewards (such as A105).
pub fn resolve_animal_accommodation_plow(
    player: &mut Player,
    ctx: AnimalAccommodationContext,
    card_id: &str,
    accept: bool,
) -> Result<FieldGainRewardOutcome, String> {
    let rule = player
        .field_sow_special
        .animal_accommodation_plow_rules
        .iter()
        .find(|r| r.card_id == card_id)
        .cloned()
        .ok_or_else(|| {
            format!(
                "no active animal-accommodation plow rule for card {}",
                card_id
            )
        })?;

    if rule.once_per_game
        && player
            .field_sow_special
            .used_once_per_game_cards
            .contains(&rule.card_id)
    {
        return Err(format!(
            "once-per-game rule for card {} has already been used",
            card_id
        ));
    }

    let condition_met = if rule.require_all_accumulated_accommodated {
        ctx.all_accumulated_animals_accommodated()
    } else {
        ctx.animals_accommodated > 0
    };
    if !condition_met {
        return Err(format!(
            "animal-accommodation condition not met for card {}",
            card_id
        ));
    }

    if !accept {
        if !rule.optional {
            return Err(format!(
                "animal-accommodation plow rule {} is mandatory and cannot be declined",
                card_id
            ));
        }
        return Ok(FieldGainRewardOutcome::default());
    }

    let outcome = plow_up_to_fields_with_rewards(
        player,
        rule.max_fields,
        FieldGainSource::AnimalAccommodationPlow,
    );
    if outcome.fields_gained == 0 {
        return Err(format!("no valid field spot to plow for card {}", card_id));
    }
    if rule.once_per_game {
        player
            .field_sow_special
            .used_once_per_game_cards
            .insert(rule.card_id);
    }
    Ok(outcome)
}

// ---------------------------------------------------------------------------
// 6. Post-Minor-Improvement Optional Paid-Plow Pending Channel (E018)
// ---------------------------------------------------------------------------

/// Persistent rule offering an optional paid plow after the owner plays a minor
/// improvement (e.g. E018 Seed Almanac: pay 1 food to plow 1 field).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostMinorPaidPlowRule {
    pub card_id: String,
    pub cost: BTreeMap<Good, u32>,
    pub max_fields: u32,
    #[serde(default = "default_true")]
    pub from_hand_only: bool,
    #[serde(default = "default_true")]
    pub after_this_card: bool,
}

pub(crate) const SEED_ALMANAC_PAYMENT: (Good, u32) = (Good::Food, 1);

impl PostMinorPaidPlowRule {
    pub fn new(
        card_id: impl Into<String>,
        cost: BTreeMap<Good, u32>,
        max_fields: u32,
        from_hand_only: bool,
        after_this_card: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            cost,
            max_fields,
            from_hand_only,
            after_this_card,
        }
    }

    /// Canonical rule for E018 (種子図鑑 / Seed Almanac):
    /// each time you play a minor improvement from hand after this card,
    /// you may pay 1 food to plow 1 field.
    pub fn e018_seed_almanac() -> Self {
        Self::new(
            "E018",
            BTreeMap::from([SEED_ALMANAC_PAYMENT]),
            1,
            true,
            true,
        )
    }
}

/// Quote a confirmed hand play, not a tableau count: a traveling minor may
/// already have passed left, or may have played an occupation as part of its
/// own effect. Only cards in play before the action can observe it.
pub(crate) fn after_minor_plow_offer(
    set: &crate::cards::CardSet,
    previous: &Player,
    owner: &Player,
    space: crate::model::Space,
    detail: &crate::engine::Detail,
    after: Option<crate::pending::ChainPosition>,
) -> Option<(
    crate::pending::ChainPosition,
    crate::pending::PendingDecision,
)> {
    use crate::cards::{CardEffect, CardKind, PlowFieldTrigger};
    use crate::engine::Detail;
    use crate::model::Space;
    use crate::pending::{ChainPosition, PendingDecision, PendingKind};
    let detail = match detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    let played = match (space, detail) {
        (
            Space::MeetingPlace
            | Space::MajorImprovement
            | Space::FamilyGrowthWithRoom
            | Space::ModestFamilyGrowth,
            Detail::PlayMinorCostOption { card_id, .. },
        ) if card_id == "D080" => card_id,
        (
            Space::MeetingPlace | Space::MajorImprovement,
            Detail::PlayMinor { card_id }
            | Detail::PlayMinorChoice { card_id, .. }
            | Detail::PlayMinorRoundSpaceOrder { card_id, .. }
            | Detail::PlayMinorWithRoundSpaces { card_id, .. }
            | Detail::PlayMinorWithPlow { card_id, .. },
        ) => card_id,
        (
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth,
            Detail::GrowWithMinor { card_id }
            | Detail::PlayMinorChoice { card_id, .. }
            | Detail::PlayMinorWithPlow { card_id, .. },
        ) => card_id,
        _ => return None,
    };
    if set.definition(played)?.kind != CardKind::MinorImprovement {
        return None;
    }
    for (card_index, id) in previous.played_cards.iter().enumerate() {
        if id == played || !owner.played_cards.contains(id) {
            continue;
        }
        let Some(card) = set.definition(id) else {
            continue;
        };
        for (effect_index, effect) in card.effects.iter().enumerate() {
            let CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterMinorFromHand,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((good, amount)),
            } = effect
            else {
                continue;
            };
            let pos = ChainPosition {
                card_index,
                effect_index,
            };
            if after.is_some_and(|a| pos <= a) || owner.supply.get(*good) < *amount {
                continue;
            }
            let sites = crate::sow_hooks::valid_plow_sites_for_player(owner);
            if sites.is_empty() {
                return None;
            }
            let kind = PendingKind::PlowFields {
                source_card: id.clone(),
                valid_sites: sites,
                amount: 1,
                trigger_space: space,
                once_per_game: false,
                cost: Some((*good, *amount)),
            };
            return Some((
                pos,
                PendingDecision::new(
                    0,
                    owner.id,
                    kind,
                    String::new(),
                    serde_json::json!({"card":id,"minor":played,"card_index":card_index,"effect_index":effect_index,"phase":"After"}),
                ),
            ));
        }
    }
    None
}

/// Queued optional paid-plow decision waiting for owner resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPaidPlowOffer {
    pub card_id: String,
    pub trigger_minor_card_id: String,
    pub cost: BTreeMap<Good, u32>,
    pub max_fields: u32,
}

/// Player choice for a [`PendingPaidPlowOffer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaidPlowDecision {
    Accept,
    Decline,
}

/// Result of resolving a [`PendingPaidPlowOffer`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaidPlowOutcome {
    pub card_id: String,
    pub accepted: bool,
    pub cost_paid: BTreeMap<Good, u32>,
    pub field_gain: FieldGainRewardOutcome,
}

/// Enqueue legal [`PendingPaidPlowOffer`]s on `player` after they play a minor
/// improvement (`played_minor_card_id`).
///
/// Only enqueues offers where:
/// - `from_hand_only` is satisfied,
/// - `after_this_card` is satisfied (`played_minor_card_id != rule.card_id`),
/// - `player.supply` can currently afford `rule.cost`, and
/// - `player` has at least one legal empty farmyard cell to plow.
///
/// Returns the number of offers enqueued.
pub fn enqueue_post_minor_paid_plow_offers(
    player: &mut Player,
    played_minor_card_id: &str,
    from_hand: bool,
) -> usize {
    if !can_plow_field(player) {
        return 0;
    }
    let rules = player.field_sow_special.post_minor_paid_plow_rules.clone();
    let mut enqueued = 0usize;
    for rule in rules {
        if rule.from_hand_only && !from_hand {
            continue;
        }
        if rule.after_this_card && played_minor_card_id == rule.card_id {
            continue;
        }
        if !can_afford_cost(player, &rule.cost) {
            continue;
        }
        player
            .field_sow_special
            .pending_paid_plow_offers
            .push(PendingPaidPlowOffer {
                card_id: rule.card_id,
                trigger_minor_card_id: played_minor_card_id.to_string(),
                cost: rule.cost,
                max_fields: rule.max_fields,
            });
        enqueued += 1;
    }
    enqueued
}

/// Resolve the next queued [`PendingPaidPlowOffer`] in FIFO order.
pub fn resolve_next_paid_plow_offer(
    player: &mut Player,
    decision: PaidPlowDecision,
) -> Result<PaidPlowOutcome, String> {
    if player.field_sow_special.pending_paid_plow_offers.is_empty() {
        return Err("no pending paid-plow offer to resolve".into());
    }
    let offer = player.field_sow_special.pending_paid_plow_offers.remove(0);
    match decision {
        PaidPlowDecision::Decline => Ok(PaidPlowOutcome {
            card_id: offer.card_id,
            accepted: false,
            cost_paid: BTreeMap::new(),
            field_gain: FieldGainRewardOutcome::default(),
        }),
        PaidPlowDecision::Accept => {
            if !can_afford_cost(player, &offer.cost) {
                return Err(format!(
                    "cannot afford paid-plow offer for card {}",
                    offer.card_id
                ));
            }
            if !can_plow_field(player) {
                return Err(format!(
                    "no valid field spot for paid-plow offer from card {}",
                    offer.card_id
                ));
            }
            pay_cost(player, &offer.cost)?;
            let field_gain = plow_up_to_fields_with_rewards(
                player,
                offer.max_fields,
                FieldGainSource::PostMinorPaidPlow,
            );
            Ok(PaidPlowOutcome {
                card_id: offer.card_id,
                accepted: true,
                cost_paid: offer.cost,
                field_gain,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Player-Stored State Container & Registration Helpers
// ---------------------------------------------------------------------------

/// Per-player state for Issue #1015 sowing & field-related special operations.
///
/// Omitted from JSON serialization when empty (`is_empty()`), keeping `LOG_VERSION=5`
/// `state_hash`, legacy saves, and MCTS digests byte-identical when unused.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldSowSpecialState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_field_gained_rules: Vec<AfterFieldGainedRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worker_space_bonus_plow_rules: Vec<WorkerSpaceBonusPlowRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worker_space_resource_bonus_rules: Vec<WorkerSpaceResourceBonusRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animal_accommodation_plow_rules: Vec<AnimalAccommodationPlowRule>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_once_per_game_cards: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_minor_paid_plow_rules: Vec<PostMinorPaidPlowRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_paid_plow_offers: Vec<PendingPaidPlowOffer>,
}

impl FieldSowSpecialState {
    pub fn is_empty(&self) -> bool {
        self.after_field_gained_rules.is_empty()
            && self.worker_space_bonus_plow_rules.is_empty()
            && self.worker_space_resource_bonus_rules.is_empty()
            && self.animal_accommodation_plow_rules.is_empty()
            && self.used_once_per_game_cards.is_empty()
            && self.post_minor_paid_plow_rules.is_empty()
            && self.pending_paid_plow_offers.is_empty()
    }
}

pub fn register_after_field_gained_rule(player: &mut Player, rule: AfterFieldGainedRule) {
    if !player
        .field_sow_special
        .after_field_gained_rules
        .contains(&rule)
    {
        player.field_sow_special.after_field_gained_rules.push(rule);
    }
}

pub fn register_worker_space_bonus_plow_rule(player: &mut Player, rule: WorkerSpaceBonusPlowRule) {
    if !player
        .field_sow_special
        .worker_space_bonus_plow_rules
        .contains(&rule)
    {
        player
            .field_sow_special
            .worker_space_bonus_plow_rules
            .push(rule);
    }
}

pub fn register_worker_space_resource_bonus_rule(
    player: &mut Player,
    rule: WorkerSpaceResourceBonusRule,
) {
    if !player
        .field_sow_special
        .worker_space_resource_bonus_rules
        .contains(&rule)
    {
        player
            .field_sow_special
            .worker_space_resource_bonus_rules
            .push(rule);
    }
}

pub fn register_animal_accommodation_plow_rule(
    player: &mut Player,
    rule: AnimalAccommodationPlowRule,
) {
    if !player
        .field_sow_special
        .animal_accommodation_plow_rules
        .contains(&rule)
    {
        player
            .field_sow_special
            .animal_accommodation_plow_rules
            .push(rule);
    }
}

pub fn register_post_minor_paid_plow_rule(player: &mut Player, rule: PostMinorPaidPlowRule) {
    if !player
        .field_sow_special
        .post_minor_paid_plow_rules
        .contains(&rule)
    {
        player
            .field_sow_special
            .post_minor_paid_plow_rules
            .push(rule);
    }
}

// ---------------------------------------------------------------------------
// Internal Helpers
// ---------------------------------------------------------------------------

fn default_true() -> bool {
    true
}

fn can_afford_cost(player: &Player, cost: &BTreeMap<Good, u32>) -> bool {
    cost.iter()
        .all(|(good, amount)| player.supply.get(*good) >= *amount)
}

fn pay_cost(player: &mut Player, cost: &BTreeMap<Good, u32>) -> Result<(), String> {
    if !can_afford_cost(player, cost) {
        return Err("insufficient resources for cost".into());
    }
    for (good, amount) in cost {
        player.supply.pay(*good, *amount)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game, Tile};

    fn new_player() -> Player {
        let game = Game::new(Config::default());
        let mut player = game.public.players[0].clone();
        player.supply = crate::model::Supply::default();
        player
    }

    #[test]
    fn a020_round_banded_cost_and_up_to_two_fields() {
        let rule = RoundBandedCostRule::a020_double_turn_plow();
        let gate = RoundPlayGate::a020_double_turn_plow();

        // Rounds 1-3: 1 grain only.
        for r in 1..=3 {
            assert!(gate.is_playable_in_round(r));
            assert_eq!(
                rule.cost_for_round(r),
                Some(&BTreeMap::from([(Good::Grain, 1)]))
            );
        }
        // Rounds 4-5: 1 grain + 1 food.
        for r in 4..=5 {
            assert!(gate.is_playable_in_round(r));
            assert_eq!(
                rule.cost_for_round(r),
                Some(&BTreeMap::from([(Good::Grain, 1), (Good::Food, 1)]))
            );
        }
        // Rounds 6-14 (and 0/15): unplayable.
        for r in [0, 6, 7, 14, 15] {
            assert!(!gate.is_playable_in_round(r));
            assert_eq!(rule.cost_for_round(r), None);
        }

        let mut player = new_player();
        player.supply.grain = 1;
        player.supply.food = 0;
        assert!(rule.can_afford_in_round(&player, 3));
        assert!(!rule.can_afford_in_round(&player, 4));

        player.supply.food = 1;
        let paid = rule.pay_for_round(&mut player, 4).unwrap();
        assert_eq!(paid, BTreeMap::from([(Good::Grain, 1), (Good::Food, 1)]));
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, 0);
        assert!(rule.pay_for_round(&mut player, 6).is_err());

        // Plow up to 2 fields when only 1 empty cell remains.
        for cell in &mut player.farm {
            cell.tile = Tile::Room;
        }
        player.farm[14].tile = Tile::Empty;
        let outcome = plow_up_to_fields_with_rewards(&mut player, 2, FieldGainSource::CardOnPlay);
        assert_eq!(outcome.fields_gained, 1);
        assert_eq!(player.fields(), 1);
    }

    #[test]
    fn c020_round_gate_and_worker_space_bonus_plow() {
        let gate = RoundPlayGate::c020_mole_plow();
        for r in 1..=8 {
            assert!(!gate.is_playable_in_round(r));
        }
        for r in 9..=14 {
            assert!(gate.is_playable_in_round(r));
        }

        let mut player = new_player();
        register_worker_space_bonus_plow_rule(
            &mut player,
            WorkerSpaceBonusPlowRule::c020_mole_plow(),
        );

        assert_eq!(
            matching_worker_space_bonus_plows(&player, Space::Farmland).len(),
            1
        );
        assert_eq!(
            matching_worker_space_bonus_plows(&player, Space::Cultivation).len(),
            1
        );
        assert!(matching_worker_space_bonus_plows(&player, Space::Forest).is_empty());

        // Declining optional C020 plows nothing.
        let declined =
            apply_worker_space_bonus_plow(&mut player, Space::Farmland, "C020", false).unwrap();
        assert_eq!(declined.fields_gained, 0);
        assert_eq!(player.fields(), 0);

        // Accepting on Cultivation plows 1 field.
        let accepted =
            apply_worker_space_bonus_plow(&mut player, Space::Cultivation, "C020", true).unwrap();
        assert_eq!(accepted.fields_gained, 1);
        assert_eq!(player.fields(), 1);

        // Non-matching space errors.
        assert!(apply_worker_space_bonus_plow(&mut player, Space::Forest, "C020", true).is_err());
    }

    #[test]
    fn d141_three_plus_eligibility_and_grain_seeds_only_bonus() {
        let elig = PlayerCountEligibility::three_plus_players();
        assert!(!elig.is_eligible(2));
        assert!(elig.is_eligible(3));
        assert!(elig.is_eligible(4));

        let entries = [
            ("A017", PlayerCountEligibility::standard_2_to_4()),
            ("D141", PlayerCountEligibility::three_plus_players()),
        ];
        assert_eq!(filter_eligible_card_ids(&entries, 2), vec!["A017"]);
        assert_eq!(filter_eligible_card_ids(&entries, 3), vec!["A017", "D141"]);
        assert_eq!(filter_eligible_card_ids(&entries, 4), vec!["A017", "D141"]);

        let mut player = new_player();
        register_worker_space_resource_bonus_rule(
            &mut player,
            WorkerSpaceResourceBonusRule::d141_seed_seller(),
        );

        // GrainUtilization (Sow) MUST NOT trigger D141.
        let sow_bonus = apply_worker_space_resource_bonuses(&mut player, Space::GrainUtilization);
        assert!(sow_bonus.is_empty());
        assert_eq!(player.supply.grain, 0);

        // GrainSeeds triggers +1 grain.
        let grain_bonus = apply_worker_space_resource_bonuses(&mut player, Space::GrainSeeds);
        assert_eq!(grain_bonus, BTreeMap::from([(Good::Grain, 1)]));
        assert_eq!(player.supply.grain, 1);
    }

    #[test]
    fn a105_barrow_pusher_rewards_every_field_gained_across_sources() {
        let mut player = new_player();
        register_after_field_gained_rule(&mut player, AfterFieldGainedRule::a105_barrow_pusher());

        // Plowing 2 fields (e.g. A020) yields 2 clay + 2 food.
        let outcome = plow_up_to_fields_with_rewards(&mut player, 2, FieldGainSource::CardOnPlay);
        assert_eq!(outcome.fields_gained, 2);
        assert_eq!(outcome.triggered_cards, vec!["A105".to_string()]);
        assert_eq!(
            outcome.total_rewards,
            BTreeMap::from([(Good::Clay, 2), (Good::Food, 2)])
        );
        assert_eq!(player.supply.clay, 2);
        assert_eq!(player.supply.food, 2);

        // 0 fields gained yields nothing.
        let zero = dispatch_field_gained(
            &mut player,
            FieldGainedEvent {
                source: FieldGainSource::FarmlandSpace,
                fields_gained: 0,
            },
        );
        assert!(zero.triggered_cards.is_empty());
        assert_eq!(player.supply.clay, 2);
        assert_eq!(player.supply.food, 2);
    }

    #[test]
    fn a017_animal_accommodation_once_per_game_optional_plow_chains_a105() {
        let mut player = new_player();
        register_animal_accommodation_plow_rule(
            &mut player,
            AnimalAccommodationPlowRule::a017_reclamation_plow(),
        );
        register_after_field_gained_rule(&mut player, AfterFieldGainedRule::a105_barrow_pusher());

        // Not all animals accommodated -> not eligible.
        let partial = AnimalAccommodationContext::new(true, 3, 2);
        assert!(eligible_animal_accommodation_plows(&player, partial).is_empty());
        assert!(resolve_animal_accommodation_plow(&mut player, partial, "A017", true).is_err());

        // Not from an accumulation space -> not eligible.
        let non_accum = AnimalAccommodationContext::new(false, 2, 2);
        assert!(eligible_animal_accommodation_plows(&player, non_accum).is_empty());

        // All accumulated animals accommodated -> eligible.
        let full = AnimalAccommodationContext::new(true, 2, 2);
        assert_eq!(eligible_animal_accommodation_plows(&player, full).len(), 1);

        // Declining preserves the once-per-game charge.
        let declined = resolve_animal_accommodation_plow(&mut player, full, "A017", false).unwrap();
        assert_eq!(declined.fields_gained, 0);
        assert_eq!(eligible_animal_accommodation_plows(&player, full).len(), 1);

        // Accepting plows 1 field, chains A105 (+1 clay, +1 food), and consumes once-per-game.
        let accepted = resolve_animal_accommodation_plow(&mut player, full, "A017", true).unwrap();
        assert_eq!(accepted.fields_gained, 1);
        assert_eq!(player.fields(), 1);
        assert_eq!(player.supply.clay, 1);
        assert_eq!(player.supply.food, 1);
        assert!(eligible_animal_accommodation_plows(&player, full).is_empty());
        assert!(resolve_animal_accommodation_plow(&mut player, full, "A017", true).is_err());
    }

    #[test]
    fn e018_post_minor_paid_plow_pending_channel_accept_decline_and_after_this_card() {
        let mut player = new_player();
        player.supply.food = 2;
        register_post_minor_paid_plow_rule(&mut player, PostMinorPaidPlowRule::e018_seed_almanac());
        register_after_field_gained_rule(&mut player, AfterFieldGainedRule::a105_barrow_pusher());

        // Playing E018 itself must NOT trigger E018 (`after_this_card`).
        assert_eq!(
            enqueue_post_minor_paid_plow_offers(&mut player, "E018", true),
            0
        );

        // Playing a minor improvement not from hand must NOT trigger (`from_hand_only`).
        assert_eq!(
            enqueue_post_minor_paid_plow_offers(&mut player, "A017", false),
            0
        );

        // Playing a subsequent minor improvement from hand enqueues 1 offer.
        assert_eq!(
            enqueue_post_minor_paid_plow_offers(&mut player, "A017", true),
            1
        );
        let declined =
            resolve_next_paid_plow_offer(&mut player, PaidPlowDecision::Decline).unwrap();
        assert!(!declined.accepted);
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.fields(), 0);

        // Next minor improvement: accept -> pays 1 food, plows 1 field, chains A105 (+1 clay, +1 food).
        assert_eq!(
            enqueue_post_minor_paid_plow_offers(&mut player, "C020", true),
            1
        );
        let accepted = resolve_next_paid_plow_offer(&mut player, PaidPlowDecision::Accept).unwrap();
        assert!(accepted.accepted);
        assert_eq!(accepted.cost_paid, BTreeMap::from([(Good::Food, 1)]));
        assert_eq!(accepted.field_gain.fields_gained, 1);
        assert_eq!(player.fields(), 1);
        // 2 food - 1 paid + 1 from A105 = 2 food; 1 clay from A105.
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.supply.clay, 1);

        // Empty queue errors cleanly.
        assert!(resolve_next_paid_plow_offer(&mut player, PaidPlowDecision::Decline).is_err());
    }

    #[test]
    fn engine_wrappers_and_v5_state_hash_serde_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!baseline_player_json.contains("field_sow_special"));

        // Register all 5 rule types on Player 0.
        register_after_field_gained_rule(
            &mut game.public.players[0],
            AfterFieldGainedRule::a105_barrow_pusher(),
        );
        register_worker_space_bonus_plow_rule(
            &mut game.public.players[0],
            WorkerSpaceBonusPlowRule::c020_mole_plow(),
        );
        register_worker_space_resource_bonus_rule(
            &mut game.public.players[0],
            WorkerSpaceResourceBonusRule::d141_seed_seller(),
        );
        register_animal_accommodation_plow_rule(
            &mut game.public.players[0],
            AnimalAccommodationPlowRule::a017_reclamation_plow(),
        );
        register_post_minor_paid_plow_rule(
            &mut game.public.players[0],
            PostMinorPaidPlowRule::e018_seed_almanac(),
        );

        // LOG_VERSION=5 state_hash must remain identical when only metadata rules are registered.
        assert_eq!(game.state_hash(), baseline_hash);

        // Full Game serde round-trip preserves all field_sow_special state.
        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].field_sow_special,
            game.public.players[0].field_sow_special
        );
        assert_eq!(decoded.state_hash(), baseline_hash);

        // Exercise Game engine wrapper methods.
        let grain = game
            .apply_worker_space_resource_bonuses(0, Space::GrainSeeds)
            .unwrap();
        assert_eq!(grain, BTreeMap::from([(Good::Grain, 1)]));
        let plow = game
            .plow_up_to_fields_with_rewards(0, 1, FieldGainSource::CardOnPlay)
            .unwrap();
        assert_eq!(plow.fields_gained, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
    }
}
