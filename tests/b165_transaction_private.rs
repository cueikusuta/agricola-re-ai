//! Transaction prototype only: no registered card or harvest/Web caller.
use agricola_re_ai::card_field::{
    register_card_field, remove_from_card_field, resow_card_field_free, CardFieldCrop,
    CardFieldRemovalCause, CardFieldRemovalEvent, CardFieldSpec,
};
use agricola_re_ai::cards::{card_set_for_game, CardDefinition};
use agricola_re_ai::engine::{place_animals, AnimalPlan};
use agricola_re_ai::model::{Animal, Crop, Improvement, Player, Tile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum GrainField {
    Farm(usize),
    Card { id: &'static str, slot: usize },
}

fn exchange(
    player: &mut Player,
    payment: &[GrainField],
    receive: Option<&AnimalPlan>,
    definitions: &[CardDefinition],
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
        match *target {
            GrainField::Farm(index) => {
                let cell = after.farm.get_mut(index).ok_or("unknown farm cell")?;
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
                    .find(|f| f.spec.card_id == id)
                    .ok_or("unknown card field")?;
                let already_paid = paid_per_card.entry(id).or_insert(0);
                if *already_paid == field.counts_as_fields() {
                    return Err("cannot pay from two slots of one declared field".into());
                }
                if !field
                    .slots
                    .get(slot)
                    .and_then(|s| s.as_ref())
                    .is_some_and(|p| p.crop == CardFieldCrop::Grain)
                {
                    return Err("card field does not contain grain".into());
                }
                *already_paid += 1;
                events.push(remove_from_card_field(
                    &mut after,
                    id,
                    slot,
                    1,
                    CardFieldRemovalCause::CardEffect,
                )?);
            }
        }
    }
    place_animals(&mut after, receive, boars, definitions)?;
    *player = after;
    Ok(events)
}

#[test]
fn standalone_exchange_uses_distinct_fields_and_preserves_normal_cooking_and_decline() {
    let deck = card_set_for_game(4, true);
    let mut p = Player::new(0, 0);
    p.supply.grain = 9;
    p.pet = Some(Animal::Sheep);
    p.improvements.push(Improvement::Fireplace2);
    for cell in &mut p.farm[2..=4] {
        cell.tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
    }
    let id = "fixture-grain-card-field";
    let mut card_spec = CardFieldSpec::standard(id);
    card_spec.plants_as_fields = 2;
    register_card_field(&mut p, card_spec).unwrap();
    for slot in [0, 1] {
        resow_card_field_free(&mut p, id, slot, CardFieldCrop::Grain).unwrap();
    }
    let initial = p.clone();
    let card = GrainField::Card { id, slot: 0 };
    let three = [GrainField::Farm(2), GrainField::Farm(3), card.clone()];
    let invalid = [
        GrainField::Farm(2),
        card.clone(),
        GrainField::Card { id, slot: 1 },
    ];
    let mut receipt = AnimalPlan::discard_all(Animal::Boar, 2);
    receipt.discard = 0;
    receipt.cook = 2;
    assert!(exchange(&mut p, &[], None, &deck.definitions)
        .unwrap()
        .is_empty());
    assert!(exchange(&mut p, &invalid, Some(&receipt), &deck.definitions).is_err());
    assert!(exchange(
        &mut p,
        &three,
        Some(&AnimalPlan::discard_all(Animal::Boar, 1)),
        &deck.definitions
    )
    .is_err());
    assert_eq!(p.farm, initial.farm);
    assert_eq!(p.card_fields, initial.card_fields);
    assert_eq!(p.supply, initial.supply);
    let removal = exchange(&mut p, &three, Some(&receipt), &deck.definitions).unwrap();
    assert_eq!(removal.len(), 1);
    assert_eq!(removal[0].amount, 1);
    assert_eq!(removal[0].cause, CardFieldRemovalCause::CardEffect);
    assert_eq!(p.supply.grain, 9);
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.pet, Some(Animal::Sheep));
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_eq!(p.farm[4].tile, initial.farm[4].tile);
    assert_eq!(p.card_fields[0].slots[1], initial.card_fields[0].slots[1]);
}
