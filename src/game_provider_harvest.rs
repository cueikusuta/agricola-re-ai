use crate::card_field::{
    remove_from_card_field, CardFieldCrop, CardFieldRemovalCause, CardFieldRemovalEvent,
};
use crate::cards::{CardKind, CardSet};
use crate::engine::{place_animals, AnimalPlan};
use crate::model::{Animal, Crop, Player, Tile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", content = "field", rename_all = "snake_case")]
pub enum GrainField {
    Farm(usize),
    Card { id: String, slot: usize },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub payment: Vec<GrainField>,
    pub boars: AnimalPlan,
}

pub(crate) fn eligible(player: &Player, cards: &CardSet, players: usize) -> bool {
    players == 4
        && !player.c108_next_harvest_skip.armed
        && player.played_cards.iter().any(|card| card == "B165")
        && cards
            .definition("B165")
            .is_some_and(|card| card.kind == CardKind::Occupation)
}

pub(crate) fn choices(player: &Player) -> Vec<GrainField> {
    let mut choices = Vec::new();
    for (cell, farm) in player.farm.iter().enumerate() {
        if matches!(
            farm.tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1..
            }
        ) {
            choices.push(GrainField::Farm(cell));
        }
    }
    for field in &player.card_fields {
        if field.counts_as_fields() == 0 {
            continue;
        }
        for (slot, planting) in field.slots.iter().enumerate() {
            if planting.is_some_and(|crop| crop.crop == CardFieldCrop::Grain && crop.remaining > 0)
            {
                choices.push(GrainField::Card {
                    id: field.spec.card_id.clone(),
                    slot,
                });
            }
        }
    }
    choices
}

pub(crate) fn exchange(
    player: &mut Player,
    payment: &[GrainField],
    receive: Option<&AnimalPlan>,
    cards: &CardSet,
) -> Result<Vec<CardFieldRemovalEvent>, String> {
    let boars = match payment.len() {
        0 if receive.is_none() => return Ok(Vec::new()),
        1 => 1,
        3 => 2,
        4 => 3,
        _ => return Err("choose exactly 1, 3 or 4 fields, or decline".into()),
    };
    let receive = receive
        .filter(|plan| plan.animal == Animal::Boar)
        .ok_or("an assignment for the awarded boars is required")?;
    let assigned = receive
        .to_pastures
        .iter()
        .map(|&(_, n)| u64::from(n))
        .sum::<u64>()
        + receive
            .to_cards
            .iter()
            .map(|entry| u64::from(entry.quantity))
            .sum::<u64>()
        + receive.to_stables.len() as u64
        + u64::from(receive.pet)
        + u64::from(receive.cook)
        + u64::from(receive.discard);
    if assigned != u64::from(boars) {
        return Err("assign every awarded boar exactly once".into());
    }
    if receive.cook > 0 {
        let unit = crate::engine::animal_cooking_food(player, Animal::Boar)
            .ok_or("cannot cook without improvement")?;
        let unit = unit
            + crate::d_round_and_cooking_ops::slaughterhouse_bonus_per_animal(player, Animal::Boar);
        player
            .supply
            .food
            .checked_add(receive.cook * unit)
            .ok_or("cooking exceeds the food limit")?;
    }
    let mut after = player.clone();
    let events = pay_grain_fields(&mut after, payment)?;
    place_animals(&mut after, receive, boars, &cards.definitions)?;
    crate::card_events::award_animal_acquisition_bonuses(cards, &mut after)?;
    *player = after;
    Ok(events)
}

pub(crate) fn pay_grain_fields(
    player: &mut Player,
    payment: &[GrainField],
) -> Result<Vec<CardFieldRemovalEvent>, String> {
    let mut seen = BTreeSet::new();
    let mut paid_per_card = BTreeMap::new();
    let mut events = Vec::new();
    for target in payment {
        if !seen.insert(target) {
            return Err("one grain per distinct field".into());
        }
        match target {
            GrainField::Farm(index) => {
                let cell = player.farm.get_mut(*index).ok_or("unknown farm cell")?;
                let Tile::Field {
                    crop: crop @ Some(Crop::Grain),
                    remaining,
                } = &mut cell.tile
                else {
                    return Err("farm field does not contain grain".into());
                };
                *remaining = remaining.checked_sub(1).ok_or("farm grain exhausted")?;
                if *remaining == 0 {
                    *crop = None;
                }
            }
            GrainField::Card { id, slot } => {
                let field = player
                    .card_fields
                    .iter()
                    .find(|f| f.spec.card_id == *id)
                    .ok_or("unknown card field")?;
                let already_paid = paid_per_card.entry(id).or_insert(0);
                if *already_paid == field.counts_as_fields() {
                    return Err("cannot pay from two slots of one declared field".into());
                }
                if !field
                    .slots
                    .get(*slot)
                    .and_then(|s| s.as_ref())
                    .is_some_and(|p| p.crop == CardFieldCrop::Grain)
                {
                    return Err("card field does not contain grain".into());
                }
                *already_paid += 1;
                events.push(remove_from_card_field(
                    player,
                    id,
                    *slot,
                    1,
                    CardFieldRemovalCause::CardEffect,
                )?);
            }
        }
    }
    Ok(events)
}

pub(crate) fn crop_rotation_event(
    player: &Player,
    cards: &CardSet,
    events: Vec<CardFieldRemovalEvent>,
) -> Option<CardFieldRemovalEvent> {
    if !player.played_cards.iter().any(|id| id == "E070")
        || !cards
            .definition("E070")
            .is_some_and(|card| card.kind == CardKind::MinorImprovement)
    {
        return None;
    }
    events.into_iter().find(|event| {
        event.cause == CardFieldRemovalCause::CardEffect
            && event.amount == 1
            && event.crop == CardFieldCrop::Grain
            && crate::card_field::CardFieldHookTrigger::OnCardFieldLastGoodRemoved
                .matches_removal_event("E070", event)
            && can_rotate(player, event.slot_index)
    })
}

pub(crate) fn can_rotate(player: &Player, slot: usize) -> bool {
    player.supply.vegetable > 0
        && player.card_fields.iter().any(|field| {
            field.spec.card_id == "E070"
                && field.allows_crop(CardFieldCrop::Vegetable)
                && field.slots.get(slot).is_some_and(Option::is_none)
        })
}

#[cfg(test)]
pub(crate) mod replay_fixture;
