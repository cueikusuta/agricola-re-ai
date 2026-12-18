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
    let mut after = player.clone();
    let mut seen = BTreeSet::new();
    let mut paid_per_card = BTreeMap::new();
    let mut events = Vec::new();
    for target in payment {
        if !seen.insert(target) {
            return Err("one grain per distinct field".into());
        }
        match target {
            GrainField::Farm(index) => {
                let cell = after.farm.get_mut(*index).ok_or("unknown farm cell")?;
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
                let field = after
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
                    &mut after,
                    id,
                    *slot,
                    1,
                    CardFieldRemovalCause::CardEffect,
                )?);
            }
        }
    }
    place_animals(&mut after, receive, boars, &cards.definitions)?;
    crate::card_events::award_animal_acquisition_bonuses(cards, &mut after)?;
    *player = after;
    Ok(events)
}
