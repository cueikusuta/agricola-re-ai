//! Round-start hand-comparison, cooking bonus, harvest-round grain, and greenhouse vegetable
//! helpers for `D048`, `D056`, `D067`, and `D069`.
//!
//! Covered cards:
//! - `D048` 市民のはりぼて (Civic Facade): Before the start of each round, if you have more
//!   occupations than improvements in hand, gain 1 food.
//! - `D056` 屠畜場 (Fatstock Stretcher): Whenever you convert a sheep or wild boar into food using
//!   a cooking improvement, gain 1 additional food.
//! - `D067` 刈り取りフック (Reap Hook): Place 1 grain on the next 3 upcoming round spaces
//!   chosen from rounds 4, 7, 9, 11, 13, and 14; collect each grain at the start of its round.
//! - `D069` 小温室 (Small Greenhouse): Add 4 and 7 to the current round and place 1 vegetable on
//!   each corresponding round space; at the start of those rounds, you may pay 1 food to buy that
//!   vegetable.

use crate::model::{Animal, Good, Player, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Candidate harvest round spaces for `D067` 刈り取りフック (Reap Hook).
pub const REAPING_HOOK_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Applies `D048` 市民のはりぼて (Civic Facade) before round start: grants 1 food if
/// `occupations_in_hand > improvements_in_hand`. Returns food gained (`0` or `1`).
pub fn apply_civic_effigy_round_start(
    supply: &mut Supply,
    occupations_in_hand: u32,
    improvements_in_hand: u32,
) -> u32 {
    if occupations_in_hand > improvements_in_hand {
        supply.gain(Good::Food, 1);
        1
    } else {
        0
    }
}

/// Animal species cooked via a cooking improvement for `D056` 屠畜場 (Fatstock Stretcher).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookedAnimalKind {
    Sheep,
    Boar,
    Cattle,
}

/// Computes the bonus food granted by `D056` 屠畜場 (Fatstock Stretcher): +1 food per sheep or boar
/// converted via a cooking improvement (cattle gives 0 bonus).
pub fn slaughterhouse_bonus_food(animal: CookedAnimalKind, animals_cooked: u32) -> u32 {
    match animal {
        CookedAnimalKind::Sheep | CookedAnimalKind::Boar => animals_cooked,
        CookedAnimalKind::Cattle => 0,
    }
}

/// Returns the additional food `D056` 屠畜場 (Fatstock Stretcher) grants `owner`
/// per animal converted into food via a cooking improvement: 1 food per sheep
/// or wild boar for the card owner, 0 otherwise (cattle and non-owners never
/// qualify).
pub fn slaughterhouse_bonus_per_animal(owner: &Player, animal: Animal) -> u32 {
    if !owner.played_cards.iter().any(|id| id == "D056") {
        return 0;
    }
    let kind = match animal {
        Animal::Sheep => CookedAnimalKind::Sheep,
        Animal::Boar => CookedAnimalKind::Boar,
        Animal::Cattle => CookedAnimalKind::Cattle,
    };
    slaughterhouse_bonus_food(kind, 1)
}

/// Applies the `D056` 屠畜場 (Fatstock Stretcher) bonus for a completed cooking
/// conversion outside the harvest feeding phase: the owner gains 1 food per
/// sheep or wild boar converted. Returns the food granted.
pub fn apply_slaughterhouse_bonus(owner: &mut Player, animal: Animal, animals_cooked: u32) -> u32 {
    let bonus = slaughterhouse_bonus_per_animal(owner, animal).saturating_mul(animals_cooked);
    if bonus > 0 {
        owner.supply.gain(Good::Food, bonus);
    }
    bonus
}

/// Returns up to the next 3 upcoming harvest rounds (`> current_round`) from `[4, 7, 9, 11, 13, 14]`
/// for `D067` 刈り取りフック (Reap Hook).
pub fn reaping_hook_grain_rounds(current_round: u8) -> Vec<u8> {
    REAPING_HOOK_ROUNDS
        .into_iter()
        .filter(|&round| round > current_round)
        .take(3)
        .collect()
}

/// Computes the valid future round spaces (`current_round + 4` and `current_round + 7`, clamped to
/// `<= 14`) for `D069` 小温室 (Small Greenhouse).
pub fn small_greenhouse_rounds(current_round: u8) -> Vec<u8> {
    let mut rounds = Vec::new();
    for offset in [4_u8, 7_u8] {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            rounds.push(target);
        }
    }
    rounds
}

/// Applies the optional round-start vegetable purchase for `D069` 小温室 (Small Greenhouse):
/// pay 1 food to buy 1 vegetable. Returns vegetables gained (`0` or `1`).
pub fn apply_small_greenhouse_purchase(
    supply: &mut Supply,
    choose_buy: bool,
) -> Result<u32, String> {
    if !choose_buy {
        return Ok(0);
    }
    supply.pay(Good::Food, 1)?;
    supply.gain(Good::Vegetable, 1);
    Ok(1)
}
