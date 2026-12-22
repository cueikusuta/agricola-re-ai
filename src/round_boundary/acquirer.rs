//! E102's printed purchase list and transaction; called by the round-opening
//! offer, not by the deterministic generic round-start dispatcher.
use crate::cards::CardDefinition;
use crate::model::{Animal, Good, Player};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purchase {
    Wood,
    Clay,
    Reed,
    Stone,
    Sheep,
    Boar,
    Cattle,
    CookSheep,
    CookBoar,
    CookCattle,
    Grain,
    Vegetable,
}

const OPTIONS: [Purchase; 12] = [
    Purchase::Wood,
    Purchase::Clay,
    Purchase::Reed,
    Purchase::Stone,
    Purchase::Sheep,
    Purchase::Boar,
    Purchase::Cattle,
    Purchase::CookSheep,
    Purchase::CookBoar,
    Purchase::CookCattle,
    Purchase::Grain,
    Purchase::Vegetable,
];

impl Purchase {
    fn good(self) -> Option<Good> {
        Some(match self {
            Self::Wood => Good::Wood,
            Self::Clay => Good::Clay,
            Self::Reed => Good::Reed,
            Self::Stone => Good::Stone,
            Self::Grain => Good::Grain,
            Self::Vegetable => Good::Vegetable,
            _ => return None,
        })
    }

    fn animal(self) -> Option<Animal> {
        Some(match self {
            Self::Sheep | Self::CookSheep => Animal::Sheep,
            Self::Boar | Self::CookBoar => Animal::Boar,
            Self::Cattle | Self::CookCattle => Animal::Cattle,
            _ => return None,
        })
    }
}

fn settle(
    player: &Player,
    purchase: Purchase,
    definitions: &[CardDefinition],
) -> Result<Player, String> {
    let mut updated = player.clone();
    let food = u32::from(updated.family);
    updated.supply.pay(Good::Food, food)?;
    if let Some(good) = purchase.good() {
        let after = updated
            .supply
            .get(good)
            .checked_add(1)
            .ok_or("purchase would overflow")?;
        updated.supply.set(good, after);
    } else {
        let animal = purchase.animal().ok_or("unknown livestock purchase")?;
        if animal == Animal::Sheep && updated.sheep_gained_excluding_breeding == u32::MAX {
            return Err("sheep acquisition counter would overflow".into());
        }
        if matches!(
            purchase,
            Purchase::CookSheep | Purchase::CookBoar | Purchase::CookCattle
        ) {
            let cooking_food = crate::engine::animal_cooking_food(&updated, animal)
                .ok_or("cannot cook without a cooking improvement")?;
            updated
                .supply
                .food
                .checked_add(cooking_food)
                .ok_or("cooking food would overflow")?;
            let mut allocation = crate::engine::AnimalPlan::discard_all(animal, 1);
            allocation.discard = 0;
            allocation.cook = 1;
            crate::engine::place_animals(&mut updated, &allocation, 1, definitions)?;
            return Ok(updated);
        }
        let mut allocation = crate::card_events::auto_animal_plan(&updated, animal, 1);
        if allocation.discard != 0 {
            for card_id in &updated.played_cards {
                let mut probe = updated.clone();
                if crate::card_animal_hold::place(&mut probe, card_id, animal, definitions).is_ok()
                {
                    allocation.discard = 0;
                    allocation.to_cards.push(crate::engine::CardAnimalMove {
                        card_id: card_id.clone(),
                        quantity: 1,
                    });
                    break;
                }
            }
        }
        if allocation.discard != 0 {
            return Err("there is no legal place for the purchased animal".into());
        }
        crate::engine::place_animals(&mut updated, &allocation, 1, definitions)?;
    }
    Ok(updated)
}

pub(super) fn choices(player: &Player, definitions: &[CardDefinition]) -> Vec<Purchase> {
    if u32::from(player.family) > player.supply.food {
        return vec![];
    }
    OPTIONS
        .into_iter()
        .filter(|&choice| settle(player, choice, definitions).is_ok())
        .collect()
}

pub(super) fn buy(
    player: &mut Player,
    purchase: Purchase,
    cards: &crate::cards::CardSet,
) -> Result<(), String> {
    let mut updated = settle(player, purchase, &cards.definitions)?;
    if purchase
        .animal()
        .is_some_and(|animal| updated.animal_count(animal) > player.animal_count(animal))
    {
        crate::card_events::award_animal_acquisition_bonuses(cards, &mut updated)?;
    }
    *player = updated;
    Ok(())
}
