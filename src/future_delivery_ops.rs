//! Shared foundation for Issue #806 future-round delivery operations.
//!
//! Consolidates the four reusable primitives needed across the 13 deferred
//! future-round reservation cards (`B041/B045/B066/B093/B096/B125/B157/B164/
//! C047/C064/C166/E045/E104`) on top of the existing `Player::round_space_deliveries`
//! ledger without introducing a parallel reservation store:
//!
//! 1. **Livestock delivery accommodation** (`build_livestock_delivery_plan`,
//!    `resolve_livestock_delivery`): deterministic pasture/stable/pet placement
//!    with configurable overflow handling (discard, cook-if-possible, or fail).
//! 2. **Once-per-round optional-payment windows** (`FutureDeliveryWindowState`,
//!    `OptionalPaymentScheduleRule`, `execute_optional_payment_schedule`):
//!    atomic resource payment + future-round scheduling with per-card, per-round
//!    usage tracking (e.g. C064).
//! 3. **Farm-resident livestock payment & species-offset scheduling**
//!    (`FarmAnimalSource`, `SpeciesOffsetSchedule`, `pay_farm_animal_and_schedule`):
//!    atomic payment strictly from on-farm livestock (pastures, unfenced stables,
//!    pet; never off-farm card holdings) mapped to species-specific round offsets
//!    (e.g. B157: Sheep +3 / Boar +5 / Cattle +7).
//! 4. **Owner-chosen future-round reservation with post-collection actions**
//!    (`ChosenRoundReservationSpec`, `reserve_owner_chosen_round`): validates an
//!    allowed offset window (e.g. B093: 2..=4 rounds) and delegates directly to
//!    `Player::reserve_round_space_action` / `reserve_round_space_delivery`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cards::CardDefinition;
use crate::engine::{place_animals, AnimalPlan};
use crate::model::{
    Animal, Good, Improvement, Player, RoundSpaceAction, RoundSpaceDelivery, RoundSpacePayload,
    Tile,
};

/// Last playable round in Agricola: Revised Edition (2016).
pub const MAX_ROUND: u8 = 14;

/// How excess livestock on a future-round delivery should be handled when
/// pastures, unfenced stables, and the pet slot are full.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimalOverflowPolicy {
    /// Discard unaccommodated animals (official default rule).
    Discard,
    /// Cook unaccommodated animals if the player owns a Fireplace or Hearth,
    /// otherwise discard them.
    CookIfPossibleThenDiscard,
    /// Reject the delivery if any animal cannot be accommodated on the farm.
    FailOnOverflow,
}

/// Structured outcome of resolving a future-round livestock delivery.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivestockDeliveryOutcome {
    pub placed_in_pastures: u32,
    pub placed_in_stables: u32,
    pub placed_as_pet: bool,
    pub cooked: u32,
    pub discarded: u32,
    pub food_gained: u32,
}

/// Per-card, per-round usage counter for optional-payment future-round
/// delivery windows (e.g. C064 once-per-round payment).
///
/// Uses string card IDs and integer round keys so `serde_json` serialization
/// is deterministic and omits the field completely when empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FutureDeliveryWindowState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uses_by_card_and_round: BTreeMap<String, BTreeMap<u8, u32>>,
}

impl FutureDeliveryWindowState {
    pub fn is_empty(&self) -> bool {
        self.uses_by_card_and_round.values().all(BTreeMap::is_empty)
    }

    pub fn uses_in_round(&self, card_id: &str, round: u8) -> u32 {
        self.uses_by_card_and_round
            .get(card_id)
            .and_then(|rounds| rounds.get(&round))
            .copied()
            .unwrap_or(0)
    }

    pub fn record_use(&mut self, card_id: &str, round: u8) {
        let entry = self
            .uses_by_card_and_round
            .entry(card_id.to_owned())
            .or_default()
            .entry(round)
            .or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

/// Rule describing a once-per-round (or bounded-per-round) optional resource
/// payment that atomically schedules future-round deliveries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionalPaymentScheduleRule {
    pub card_id: String,
    pub cost_good: Good,
    pub cost_amount: u32,
    pub max_uses_per_round: u32,
    /// Positive round offsets relative to `current_round` (e.g. `[1, 2]`).
    pub offsets: Vec<u8>,
    pub payload: RoundSpacePayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<RoundSpaceAction>,
    /// When true, the payment is rejected if every offset lands past round 14.
    pub require_at_least_one_valid_round: bool,
}

/// Receipt returned by atomic scheduling helpers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledDeliveryReceipt {
    pub scheduled_rounds: Vec<u8>,
    pub dropped_rounds: Vec<u8>,
}

/// On-farm location of a livestock animal eligible for farm-only payments
/// (explicitly excluding off-farm `card_animal_holdings`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FarmAnimalSource {
    Pet,
    UnfencedStable(usize),
    Pasture(u8),
}

/// Snapshot of an eligible on-farm livestock slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarmAnimalSlot {
    pub source: FarmAnimalSource,
    pub animal: Animal,
    pub count: u32,
}

/// Maps each livestock species to a future round offset (e.g. B157: 3 / 5 / 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeciesOffsetSchedule {
    pub sheep_offset: u8,
    pub boar_offset: u8,
    pub cattle_offset: u8,
}

impl SpeciesOffsetSchedule {
    pub const fn offset_for(&self, animal: Animal) -> u8 {
        match animal {
            Animal::Sheep => self.sheep_offset,
            Animal::Boar => self.boar_offset,
            Animal::Cattle => self.cattle_offset,
        }
    }
}

/// Request for atomically paying one on-farm animal and scheduling a
/// species-mapped future-round delivery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarmAnimalScheduleRequest {
    pub current_round: u8,
    pub card_id: String,
    pub source: FarmAnimalSource,
    pub animal: Animal,
    pub offset_schedule: SpeciesOffsetSchedule,
    pub delivered_payload: RoundSpacePayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<RoundSpaceAction>,
    pub require_valid_target_round: bool,
}

/// Specification for an owner-chosen future-round reservation (e.g. B093).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenRoundReservationSpec {
    pub card_id: String,
    pub min_offset: u8,
    pub max_offset: u8,
    pub payload: RoundSpacePayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<RoundSpaceAction>,
}

/// Summary of collecting one card's action-less deliveries for a round.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundCollectionSummary {
    pub goods_gained: BTreeMap<Good, u32>,
    pub livestock_outcomes: Vec<LivestockDeliveryOutcome>,
    pub preserved_deliveries: usize,
}

/// Cooking food value for `animal` based on the player's major improvements
/// (Fireplace2/3 or Hearth4/5).
pub fn cook_value_for_player(player: &Player, animal: Animal) -> Option<u32> {
    if player
        .improvements
        .iter()
        .any(|imp| matches!(imp, Improvement::Hearth4 | Improvement::Hearth5))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if player
        .improvements
        .iter()
        .any(|imp| matches!(imp, Improvement::Fireplace2 | Improvement::Fireplace3))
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

/// Build a deterministic [`AnimalPlan`] for livestock arriving on a future
/// round space, applying `overflow_policy` to any animals that do not fit in
/// pastures, unfenced stables, or the pet slot.
pub fn build_livestock_delivery_plan(
    player: &Player,
    animal: Animal,
    amount: u32,
    overflow_policy: AnimalOverflowPolicy,
) -> Result<AnimalPlan, String> {
    let mut plan = AnimalPlan {
        animal,
        to_pastures: Vec::new(),
        to_stables: Vec::new(),
        pet: false,
        cook: 0,
        discard: 0,
        to_cards: Vec::new(),
    };
    if amount == 0 {
        return Ok(plan);
    }

    let mut remaining = amount;

    for pasture in &player.pastures {
        if remaining == 0 {
            break;
        }
        if pasture.animal.is_some() && pasture.animal != Some(animal) {
            continue;
        }
        let free = player
            .pasture_capacity(pasture)
            .saturating_sub(pasture.quantity);
        if free > 0 {
            let take = free.min(remaining);
            plan.to_pastures.push((pasture.id, take));
            remaining -= take;
        }
    }

    for (idx, cell) in player.farm.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
            plan.to_stables.push(idx);
            remaining -= 1;
        }
    }

    if remaining > 0 && player.pet.is_none() {
        plan.pet = true;
        remaining -= 1;
    }

    if remaining > 0 {
        match overflow_policy {
            AnimalOverflowPolicy::Discard => {
                plan.discard = remaining;
            }
            AnimalOverflowPolicy::CookIfPossibleThenDiscard => {
                if cook_value_for_player(player, animal).is_some() {
                    plan.cook = remaining;
                } else {
                    plan.discard = remaining;
                }
            }
            AnimalOverflowPolicy::FailOnOverflow => {
                return Err("insufficient livestock capacity for future-round delivery".into());
            }
        }
    }

    Ok(plan)
}

/// Resolve a future-round livestock delivery against `player` using
/// [`crate::engine::place_animals`].
pub fn resolve_livestock_delivery(
    player: &mut Player,
    animal: Animal,
    amount: u32,
    overflow_policy: AnimalOverflowPolicy,
    definitions: &[CardDefinition],
) -> Result<LivestockDeliveryOutcome, String> {
    let plan = build_livestock_delivery_plan(player, animal, amount, overflow_policy)?;
    let food_before = player.supply.get(Good::Food);
    if amount > 0 {
        place_animals(player, &plan, amount, definitions)?;
    }
    let food_gained = player.supply.get(Good::Food).saturating_sub(food_before);
    Ok(LivestockDeliveryOutcome {
        placed_in_pastures: plan.to_pastures.iter().map(|entry| entry.1).sum(),
        placed_in_stables: plan.to_stables.len() as u32,
        placed_as_pet: plan.pet,
        cooked: plan.cook,
        discarded: plan.discard,
        food_gained,
    })
}

fn validate_grant_action_compatibility(
    payload: RoundSpacePayload,
    action: &RoundSpaceAction,
) -> Result<(), String> {
    if matches!(
        payload,
        RoundSpacePayload::Good { amount: 0, .. }
            | RoundSpacePayload::Animal { amount: 0, .. }
            | RoundSpacePayload::Stable
    ) {
        return Err("invalid payload for bank-supplied round-space action".into());
    }
    let compatible = matches!(
        (&payload, action),
        (RoundSpacePayload::Room, RoundSpaceAction::BuildRoom { .. })
            | (RoundSpacePayload::FieldTile, RoundSpaceAction::Plow { .. })
            | (
                RoundSpacePayload::Good { .. } | RoundSpacePayload::Marker,
                RoundSpaceAction::ChooseAction { .. }
            )
    );
    if !compatible {
        return Err("incompatible round-space payload and action".into());
    }
    if let RoundSpaceAction::ChooseAction { options } = action {
        if options.is_empty() {
            return Err("choose-action round-space delivery requires at least one option".into());
        }
    }
    Ok(())
}

/// Returns true if `player` can currently activate `rule` during
/// `current_round`.
pub fn can_use_optional_payment_window(
    player: &Player,
    rule: &OptionalPaymentScheduleRule,
    current_round: u8,
) -> bool {
    if current_round == 0 || current_round > MAX_ROUND {
        return false;
    }
    if rule.card_id.is_empty() || rule.max_uses_per_round == 0 || rule.offsets.is_empty() {
        return false;
    }
    if rule.offsets.contains(&0) {
        return false;
    }
    if player
        .future_delivery_windows
        .uses_in_round(&rule.card_id, current_round)
        >= rule.max_uses_per_round
    {
        return false;
    }
    if player.supply.get(rule.cost_good) < rule.cost_amount {
        return false;
    }
    if let Some(action) = &rule.action {
        if validate_grant_action_compatibility(rule.payload, action).is_err() {
            return false;
        }
    }
    let has_valid_target = rule
        .offsets
        .iter()
        .any(|offset| current_round.saturating_add(*offset) <= MAX_ROUND);
    !rule.require_at_least_one_valid_round || has_valid_target
}

/// Atomically pay `rule.cost_good` / `rule.cost_amount`, schedule all in-range
/// future-round deliveries on `player.round_space_deliveries`, and increment
/// `player.future_delivery_windows`.
///
/// Any validation or payment failure leaves `player` untouched.
pub fn execute_optional_payment_schedule(
    player: &mut Player,
    rule: &OptionalPaymentScheduleRule,
    current_round: u8,
) -> Result<ScheduledDeliveryReceipt, String> {
    if current_round == 0 || current_round > MAX_ROUND {
        return Err("invalid current round".into());
    }
    if rule.card_id.is_empty() {
        return Err("card_id must not be empty".into());
    }
    if rule.max_uses_per_round == 0 {
        return Err("max_uses_per_round must be positive".into());
    }
    if rule.offsets.is_empty() || rule.offsets.contains(&0) {
        return Err("delivery offsets must be non-empty and positive".into());
    }
    let used = player
        .future_delivery_windows
        .uses_in_round(&rule.card_id, current_round);
    if used >= rule.max_uses_per_round {
        return Err("optional payment window already exhausted for this round".into());
    }
    if let Some(action) = &rule.action {
        validate_grant_action_compatibility(rule.payload, action)?;
    }

    let mut scheduled_rounds = Vec::new();
    let mut dropped_rounds = Vec::new();
    for offset in &rule.offsets {
        let target = current_round.saturating_add(*offset);
        if target <= MAX_ROUND {
            scheduled_rounds.push(target);
        } else {
            dropped_rounds.push(target);
        }
    }
    if rule.require_at_least_one_valid_round && scheduled_rounds.is_empty() {
        return Err("no target round falls within rounds 1..=14".into());
    }

    player.supply.pay(rule.cost_good, rule.cost_amount)?;

    for &target_round in &scheduled_rounds {
        if let Some(action) = &rule.action {
            player.schedule_round_space_grant_action(
                current_round,
                target_round,
                &rule.card_id,
                rule.payload,
                action.clone(),
            )?;
        } else {
            player.schedule_round_space_delivery(target_round, &rule.card_id, rule.payload);
        }
    }
    player
        .future_delivery_windows
        .record_use(&rule.card_id, current_round);

    Ok(ScheduledDeliveryReceipt {
        scheduled_rounds,
        dropped_rounds,
    })
}

/// List all livestock currently kept ON THE FARM (pet slot, unfenced stables,
/// pastures), explicitly excluding off-farm `card_animal_holdings`.
pub fn list_farm_animal_sources(
    player: &Player,
    animal_filter: Option<Animal>,
) -> Vec<FarmAnimalSlot> {
    let mut slots = Vec::new();

    if let Some(pet_animal) = player.pet {
        let matches_filter = match animal_filter {
            Some(expected) => pet_animal == expected,
            None => true,
        };
        if matches_filter {
            slots.push(FarmAnimalSlot {
                source: FarmAnimalSource::Pet,
                animal: pet_animal,
                count: 1,
            });
        }
    }

    for (idx, cell) in player.farm.iter().enumerate() {
        if cell.stable && matches!(cell.tile, Tile::Empty) {
            if let Some(stable_animal) = cell.stable_animal {
                let matches_filter = match animal_filter {
                    Some(expected) => stable_animal == expected,
                    None => true,
                };
                if matches_filter {
                    slots.push(FarmAnimalSlot {
                        source: FarmAnimalSource::UnfencedStable(idx),
                        animal: stable_animal,
                        count: 1,
                    });
                }
            }
        }
    }

    for pasture in &player.pastures {
        if pasture.quantity == 0 {
            continue;
        }
        if let Some(pasture_animal) = pasture.animal {
            let matches_filter = match animal_filter {
                Some(expected) => pasture_animal == expected,
                None => true,
            };
            if matches_filter {
                slots.push(FarmAnimalSlot {
                    source: FarmAnimalSource::Pasture(pasture.id),
                    animal: pasture_animal,
                    count: pasture.quantity,
                });
            }
        }
    }

    slots
}

fn verify_farm_animal_source(
    player: &Player,
    source: FarmAnimalSource,
    animal: Animal,
) -> Result<(), String> {
    match source {
        FarmAnimalSource::Pet => {
            if player.pet == Some(animal) {
                Ok(())
            } else {
                Err("pet slot does not hold the specified animal".into())
            }
        }
        FarmAnimalSource::UnfencedStable(idx) => {
            let Some(cell) = player.farm.get(idx) else {
                return Err("stable cell index out of bounds".into());
            };
            if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal == Some(animal)
            {
                Ok(())
            } else {
                Err("unfenced stable does not hold the specified animal".into())
            }
        }
        FarmAnimalSource::Pasture(pasture_id) => {
            let Some(pasture) = player.pastures.iter().find(|p| p.id == pasture_id) else {
                return Err("pasture not found".into());
            };
            if pasture.animal == Some(animal) && pasture.quantity > 0 {
                Ok(())
            } else {
                Err("pasture does not hold the specified animal".into())
            }
        }
    }
}

fn remove_one_farm_animal(
    player: &mut Player,
    source: FarmAnimalSource,
    animal: Animal,
) -> Result<(), String> {
    verify_farm_animal_source(player, source, animal)?;
    match source {
        FarmAnimalSource::Pet => {
            player.pet = None;
        }
        FarmAnimalSource::UnfencedStable(idx) => {
            player.farm[idx].stable_animal = None;
        }
        FarmAnimalSource::Pasture(pasture_id) => {
            let pasture = player
                .pastures
                .iter_mut()
                .find(|p| p.id == pasture_id)
                .ok_or_else(|| "pasture not found".to_owned())?;
            pasture.quantity -= 1;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }
    Ok(())
}

/// Atomically pay one on-farm livestock animal and schedule a future-round
/// delivery at `current_round + offset_for(animal)` (e.g. B157).
///
/// Any validation failure leaves both the farm and `round_space_deliveries`
/// unchanged.
pub fn pay_farm_animal_and_schedule(
    player: &mut Player,
    request: &FarmAnimalScheduleRequest,
) -> Result<ScheduledDeliveryReceipt, String> {
    if request.current_round == 0 || request.current_round > MAX_ROUND {
        return Err("invalid current round".into());
    }
    if request.card_id.is_empty() {
        return Err("card_id must not be empty".into());
    }
    let offset = request.offset_schedule.offset_for(request.animal);
    if offset == 0 {
        return Err("species round offset must be positive".into());
    }
    verify_farm_animal_source(player, request.source, request.animal)?;

    let target_round = request.current_round.saturating_add(offset);
    if target_round > MAX_ROUND && request.require_valid_target_round {
        return Err("target round exceeds round 14".into());
    }
    if target_round <= MAX_ROUND {
        if let Some(action) = &request.action {
            validate_grant_action_compatibility(request.delivered_payload, action)?;
        }
    }

    remove_one_farm_animal(player, request.source, request.animal)?;

    let mut receipt = ScheduledDeliveryReceipt::default();
    if target_round <= MAX_ROUND {
        if let Some(action) = &request.action {
            player.schedule_round_space_grant_action(
                request.current_round,
                target_round,
                &request.card_id,
                request.delivered_payload,
                action.clone(),
            )?;
        } else {
            player.schedule_round_space_delivery(
                target_round,
                &request.card_id,
                request.delivered_payload,
            );
        }
        receipt.scheduled_rounds.push(target_round);
    } else {
        receipt.dropped_rounds.push(target_round);
    }

    Ok(receipt)
}

/// The contiguous future range, truncated to spaces still in this game.
pub(crate) fn remaining_rounds_for_animal_delivery(
    current_round: u8,
    count: u8,
) -> impl Iterator<Item = u8> {
    let first = current_round.saturating_add(1);
    let last = current_round.saturating_add(count).min(MAX_ROUND);
    (first..=last).filter(move |_| current_round != 0)
}

/// Pay one explicitly located farm animal and add a delivery to each valid
/// future space. This differs from the older single-offset animal helper.
/// Validate the whole request before changing either holdings or reservations.
pub(crate) fn pay_farm_animal_for_each_future_round(
    player: &mut Player,
    current_round: u8,
    card_id: &str,
    source: FarmAnimalSource,
    animal: Animal,
    count: u8,
    payload: RoundSpacePayload,
) -> Result<(), String> {
    if card_id.is_empty() || !matches!(payload, RoundSpacePayload::Good { amount: 1.., .. }) {
        return Err("expected a card ID and positive goods delivery".into());
    }
    let mut rounds = remaining_rounds_for_animal_delivery(current_round, count).peekable();
    if rounds.peek().is_none() {
        return Err("no remaining future round spaces to place on".into());
    }
    remove_one_farm_animal(player, source, animal)?;
    for round in rounds {
        player.schedule_round_space_delivery(round, card_id, payload);
    }
    Ok(())
}

/// Validate an owner-chosen future round within `[min_offset, max_offset]`
/// (capped at round 14) and delegate atomically to `Player::reserve_round_space_action`
/// or `Player::reserve_round_space_delivery` (e.g. B093).
pub fn reserve_owner_chosen_round(
    player: &mut Player,
    current_round: u8,
    chosen_round: u8,
    spec: &ChosenRoundReservationSpec,
) -> Result<u8, String> {
    if current_round == 0 || current_round > MAX_ROUND {
        return Err("invalid current round".into());
    }
    if spec.card_id.is_empty() {
        return Err("card_id must not be empty".into());
    }
    if spec.min_offset == 0 || spec.min_offset > spec.max_offset {
        return Err("invalid reservation offset window".into());
    }
    let min_round = current_round.saturating_add(spec.min_offset);
    let max_round = current_round.saturating_add(spec.max_offset).min(MAX_ROUND);
    if chosen_round < min_round || chosen_round > max_round {
        return Err("chosen round outside allowed future window".into());
    }

    if let Some(action) = &spec.action {
        player.reserve_round_space_action(
            current_round,
            chosen_round,
            &spec.card_id,
            spec.payload,
            action.clone(),
        )?;
    } else {
        player.reserve_round_space_delivery(
            current_round,
            chosen_round,
            &spec.card_id,
            spec.payload,
        )?;
    }
    Ok(chosen_round)
}

/// Collect all action-less `Good` and `Animal` deliveries placed by `card_id`
/// on `round`, preserving other cards' deliveries and any action-bearing or
/// board-piece deliveries untouched.
///
/// Atomic: if any delivery fails (e.g. `AnimalOverflowPolicy::FailOnOverflow`),
/// `player` is restored to its pre-call state.
pub fn collect_card_deliveries_for_round(
    player: &mut Player,
    round: u8,
    card_id: &str,
    overflow_policy: AnimalOverflowPolicy,
    definitions: &[CardDefinition],
) -> Result<RoundCollectionSummary, String> {
    let snapshot = player.clone();
    let result =
        collect_card_deliveries_inner(player, round, card_id, overflow_policy, definitions);
    if result.is_err() {
        *player = snapshot;
    }
    result
}

fn collect_card_deliveries_inner(
    player: &mut Player,
    round: u8,
    card_id: &str,
    overflow_policy: AnimalOverflowPolicy,
    definitions: &[CardDefinition],
) -> Result<RoundCollectionSummary, String> {
    let entries = player
        .round_space_deliveries
        .remove(&round)
        .unwrap_or_default();
    let mut preserved: Vec<RoundSpaceDelivery> = Vec::new();
    let mut summary = RoundCollectionSummary::default();

    for delivery in entries {
        if delivery.card_id != card_id || delivery.action.is_some() {
            preserved.push(delivery);
            continue;
        }
        match delivery.payload {
            RoundSpacePayload::Good { good, amount } => {
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or_else(|| "resource overflow".to_owned())?;
                player.supply.set(good, next);
                let total = summary.goods_gained.entry(good).or_insert(0);
                *total = total.saturating_add(amount);
            }
            RoundSpacePayload::Animal { animal, amount } => {
                let outcome = resolve_livestock_delivery(
                    player,
                    animal,
                    amount,
                    overflow_policy,
                    definitions,
                )?;
                summary.livestock_outcomes.push(outcome);
            }
            RoundSpacePayload::FieldTile
            | RoundSpacePayload::Stable
            | RoundSpacePayload::Room
            | RoundSpacePayload::Marker => {
                preserved.push(delivery);
            }
        }
    }

    summary.preserved_deliveries = preserved.len();
    if !preserved.is_empty() {
        player.round_space_deliveries.insert(round, preserved);
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Pasture, RoundSpaceGrantedAction};

    #[test]
    fn livestock_delivery_fills_pasture_stable_pet_and_discards_overflow() {
        let mut player = Player::new(0, 3);
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![1],
            animal: None,
            quantity: 0,
        });
        player.farm[2].stable = true;

        let outcome = resolve_livestock_delivery(
            &mut player,
            Animal::Sheep,
            5,
            AnimalOverflowPolicy::Discard,
            &[],
        )
        .expect("discard policy should succeed");

        assert_eq!(outcome.placed_in_pastures, 2);
        assert_eq!(outcome.placed_in_stables, 1);
        assert!(outcome.placed_as_pet);
        assert_eq!(outcome.cooked, 0);
        assert_eq!(outcome.discarded, 1);
        assert_eq!(outcome.food_gained, 0);
        assert_eq!(player.pastures[0].animal, Some(Animal::Sheep));
        assert_eq!(player.pastures[0].quantity, 2);
        assert_eq!(player.farm[2].stable_animal, Some(Animal::Sheep));
        assert_eq!(player.pet, Some(Animal::Sheep));
    }

    #[test]
    fn livestock_delivery_cooks_overflow_when_hearth_present() {
        let mut player = Player::new(0, 2);
        player.improvements.push(Improvement::Hearth4);
        player.pet = Some(Animal::Sheep);

        let outcome = resolve_livestock_delivery(
            &mut player,
            Animal::Boar,
            2,
            AnimalOverflowPolicy::CookIfPossibleThenDiscard,
            &[],
        )
        .expect("cook policy should succeed");

        assert_eq!(outcome.placed_in_pastures, 0);
        assert_eq!(outcome.placed_in_stables, 0);
        assert!(!outcome.placed_as_pet);
        assert_eq!(outcome.cooked, 2);
        assert_eq!(outcome.discarded, 0);
        assert_eq!(outcome.food_gained, 6);
        assert_eq!(player.supply.get(Good::Food), 8);
    }

    #[test]
    fn livestock_delivery_fail_on_overflow_leaves_player_unchanged() {
        let mut player = Player::new(0, 3);
        player.pet = Some(Animal::Sheep);
        let before = player.clone();

        let err = resolve_livestock_delivery(
            &mut player,
            Animal::Cattle,
            1,
            AnimalOverflowPolicy::FailOnOverflow,
            &[],
        )
        .unwrap_err();
        assert!(err.contains("insufficient livestock capacity"));
        assert_eq!(player, before);
    }

    #[test]
    fn optional_payment_window_enforces_once_per_round_and_atomicity() {
        let mut player = Player::new(0, 3);
        let rule = OptionalPaymentScheduleRule {
            card_id: "C064".to_owned(),
            cost_good: Good::Grain,
            cost_amount: 1,
            max_uses_per_round: 1,
            offsets: vec![1, 2],
            payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 2,
            },
            action: None,
            require_at_least_one_valid_round: true,
        };

        // Insufficient grain fails atomically without recording usage.
        assert!(!can_use_optional_payment_window(&player, &rule, 5));
        assert!(execute_optional_payment_schedule(&mut player, &rule, 5).is_err());
        assert!(player.future_delivery_windows.is_empty());
        assert!(player.round_space_deliveries.is_empty());

        // Gain grain mid-round and execute once.
        player.supply.gain(Good::Grain, 2);
        assert!(can_use_optional_payment_window(&player, &rule, 5));
        let receipt = execute_optional_payment_schedule(&mut player, &rule, 5)
            .expect("first use in round 5 should succeed");
        assert_eq!(receipt.scheduled_rounds, vec![6, 7]);
        assert!(receipt.dropped_rounds.is_empty());
        assert_eq!(player.supply.get(Good::Grain), 1);
        assert_eq!(player.round_space_deliveries[&6].len(), 1);
        assert_eq!(player.round_space_deliveries[&7].len(), 1);

        // Second use in the same round is rejected.
        assert!(!can_use_optional_payment_window(&player, &rule, 5));
        assert!(execute_optional_payment_schedule(&mut player, &rule, 5).is_err());
        assert_eq!(player.supply.get(Good::Grain), 1);

        // Next round opens a fresh window; late round 13 drops round 15.
        let late_receipt = execute_optional_payment_schedule(&mut player, &rule, 13)
            .expect("round 13 still has valid round 14 target");
        assert_eq!(late_receipt.scheduled_rounds, vec![14]);
        assert_eq!(late_receipt.dropped_rounds, vec![15]);
        assert_eq!(player.supply.get(Good::Grain), 0);

        // Round 14 has no valid future target.
        player.supply.gain(Good::Grain, 1);
        assert!(!can_use_optional_payment_window(&player, &rule, 14));
        assert!(execute_optional_payment_schedule(&mut player, &rule, 14).is_err());
        assert_eq!(player.supply.get(Good::Grain), 1);
    }

    #[test]
    fn farm_animal_payment_schedules_species_offsets_and_preserves_atomicity() {
        let mut player = Player::new(0, 3);
        player.pet = Some(Animal::Sheep);
        player.farm[2].stable = true;
        player.farm[2].stable_animal = Some(Animal::Boar);
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![1],
            animal: Some(Animal::Cattle),
            quantity: 2,
        });

        let slots = list_farm_animal_sources(&player, None);
        assert_eq!(slots.len(), 3);

        let schedule = SpeciesOffsetSchedule {
            sheep_offset: 3,
            boar_offset: 5,
            cattle_offset: 7,
        };

        // Wrong species on source fails atomically.
        let bad_req = FarmAnimalScheduleRequest {
            current_round: 4,
            card_id: "B157".to_owned(),
            source: FarmAnimalSource::Pet,
            animal: Animal::Boar,
            offset_schedule: schedule,
            delivered_payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 3,
            },
            action: None,
            require_valid_target_round: true,
        };
        assert!(pay_farm_animal_and_schedule(&mut player, &bad_req).is_err());
        assert_eq!(player.pet, Some(Animal::Sheep));

        // Valid Sheep from pet (+3 -> round 7).
        let sheep_req = FarmAnimalScheduleRequest {
            current_round: 4,
            card_id: "B157".to_owned(),
            source: FarmAnimalSource::Pet,
            animal: Animal::Sheep,
            offset_schedule: schedule,
            delivered_payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 2,
            },
            action: None,
            require_valid_target_round: true,
        };
        let sheep_receipt = pay_farm_animal_and_schedule(&mut player, &sheep_req)
            .expect("sheep payment should schedule round 7");
        assert_eq!(sheep_receipt.scheduled_rounds, vec![7]);
        assert_eq!(player.pet, None);

        // Valid Cattle from pasture (+7 -> round 11).
        let cattle_req = FarmAnimalScheduleRequest {
            current_round: 4,
            card_id: "B157".to_owned(),
            source: FarmAnimalSource::Pasture(0),
            animal: Animal::Cattle,
            offset_schedule: schedule,
            delivered_payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 4,
            },
            action: None,
            require_valid_target_round: true,
        };
        let cattle_receipt = pay_farm_animal_and_schedule(&mut player, &cattle_req)
            .expect("cattle payment should schedule round 11");
        assert_eq!(cattle_receipt.scheduled_rounds, vec![11]);
        assert_eq!(player.pastures[0].quantity, 1);
        assert_eq!(player.pastures[0].animal, Some(Animal::Cattle));

        // Late-round Cattle (+7 -> round 17 > 14) rejected atomically.
        let late_req = FarmAnimalScheduleRequest {
            current_round: 10,
            ..cattle_req
        };
        assert!(pay_farm_animal_and_schedule(&mut player, &late_req).is_err());
        assert_eq!(player.pastures[0].quantity, 1);
    }

    #[test]
    fn owner_chosen_round_reservation_validates_window_and_attaches_action() {
        let mut player = Player::new(0, 5);
        let spec = ChosenRoundReservationSpec {
            card_id: "B093".to_owned(),
            min_offset: 2,
            max_offset: 4,
            payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 3,
            },
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence],
            }),
        };

        // Offset +1 is outside 2..=4.
        assert!(reserve_owner_chosen_round(&mut player, 3, 4, &spec).is_err());
        // Offset +5 is outside 2..=4.
        assert!(reserve_owner_chosen_round(&mut player, 3, 8, &spec).is_err());
        assert_eq!(player.supply.get(Good::Food), 5);

        // Valid offset +3 -> round 6 deducts 3 food and attaches ChooseAction.
        let reserved = reserve_owner_chosen_round(&mut player, 3, 6, &spec)
            .expect("valid round 6 reservation should succeed");
        assert_eq!(reserved, 6);
        assert_eq!(player.supply.get(Good::Food), 2);
        let entries = &player.round_space_deliveries[&6];
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].card_id, "B093");
        assert_eq!(entries[0].action, spec.action);

        // Insufficient food for a second reservation fails atomically.
        assert!(reserve_owner_chosen_round(&mut player, 3, 7, &spec).is_err());
        assert_eq!(player.supply.get(Good::Food), 2);
        assert!(!player.round_space_deliveries.contains_key(&7));
    }

    #[test]
    fn collect_card_deliveries_isolates_cards_and_preserves_action_deliveries() {
        let mut player = Player::new(0, 1);
        player.schedule_round_space_delivery(
            5,
            "B041",
            RoundSpacePayload::Animal {
                animal: Animal::Sheep,
                amount: 1,
            },
        );
        player.schedule_round_space_delivery(
            5,
            "OTHER",
            RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 2,
            },
        );
        player
            .schedule_round_space_grant_action(
                2,
                5,
                "B041",
                RoundSpacePayload::Marker,
                RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::Sow],
                },
            )
            .expect("marker action delivery should schedule");

        let summary = collect_card_deliveries_for_round(
            &mut player,
            5,
            "B041",
            AnimalOverflowPolicy::Discard,
            &[],
        )
        .expect("collection should succeed");

        assert_eq!(summary.livestock_outcomes.len(), 1);
        assert!(summary.livestock_outcomes[0].placed_as_pet);
        assert_eq!(player.pet, Some(Animal::Sheep));
        assert_eq!(summary.preserved_deliveries, 2);
        assert_eq!(player.round_space_deliveries[&5].len(), 2);
    }

    #[test]
    fn future_delivery_window_state_serde_omits_empty_and_roundtrips_populated() {
        let baseline = Player::new(0, 3);
        let baseline_json = serde_json::to_string(&baseline).expect("serialize baseline player");
        assert!(
            !baseline_json.contains("future_delivery_windows"),
            "empty future_delivery_windows must be omitted for LOG_VERSION=5 compatibility"
        );

        let mut active = baseline;
        active.future_delivery_windows.record_use("C064", 4);
        let active_json = serde_json::to_string(&active).expect("serialize active player");
        assert!(active_json.contains("future_delivery_windows"));
        let decoded: Player = serde_json::from_str(&active_json).expect("deserialize player");
        assert_eq!(decoded.future_delivery_windows.uses_in_round("C064", 4), 1);
    }
}

#[cfg(test)]
mod contiguous_animal_delivery_tests {
    use super::*;

    #[test]
    fn species_lengths_and_round_boundary_remain_contiguous() {
        let schedule = SpeciesOffsetSchedule {
            sheep_offset: 3,
            boar_offset: 5,
            cattle_offset: 7,
        };
        for (animal, count) in [(Animal::Sheep, 3), (Animal::Boar, 5), (Animal::Cattle, 7)] {
            let mut p = Player::new(0, 0);
            p.pet = Some(animal);
            pay_farm_animal_for_each_future_round(
                &mut p,
                1,
                "fixture",
                FarmAnimalSource::Pet,
                animal,
                schedule.offset_for(animal),
                RoundSpacePayload::Good {
                    good: crate::model::Good::Food,
                    amount: 1,
                },
            )
            .unwrap();
            assert_eq!(p.pet, None);
            assert_eq!(
                p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
                (2..=count + 1).collect::<Vec<_>>()
            );
        }
        assert_eq!(
            remaining_rounds_for_animal_delivery(13, 7).collect::<Vec<_>>(),
            [14]
        );
        assert!(remaining_rounds_for_animal_delivery(14, 7).next().is_none());
    }
}
