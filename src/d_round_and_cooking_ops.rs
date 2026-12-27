//! Round-start hand-comparison, cooking bonus, harvest-round grain, and greenhouse vegetable
//! helpers for `C053`, `D048`, `D056`, `D067`, `D069`, and `E085`.
//!
//! Covered cards:
//! - `C053` 三つ足やかん: Whenever you use a cooking improvement to convert
//!   2 goods into food at the same time, gain 1 additional food.
//! - `D048` 市民のはりぼて (Civic Facade): Before the start of each round, if you have more
//!   occupations than improvements in hand, gain 1 food.
//! - `D056` 屠畜場 (Fatstock Stretcher): Whenever you convert a sheep or wild boar into food using
//!   a cooking improvement, gain 1 additional food.
//! - `D067` 刈り取りフック (Reap Hook): Place 1 grain on the next 3 upcoming round spaces
//!   chosen from rounds 4, 7, 9, 11, 13, and 14; collect each grain at the start of its round.
//! - `D069` 小温室 (Small Greenhouse): Add 4 and 7 to the current round and place 1 vegetable on
//!   each corresponding round space; at the start of those rounds, you may pay 1 food to buy that
//!   vegetable.
//! - `E085` 皮なめし職人 (Master Tanner): each boar/cattle-to-food conversion lets the owner
//!   place 1 of that food on the card (`e085_placement_allowance`); while the card's food equals
//!   the owner's physical room count the card is a room for 1 person
//!   (`Player::e085_counts_as_room`).

use crate::cards::{CardKind, CardSet};
use crate::model::{Animal, Good, Player, Supply};

/// D048's printed room prerequisite is a minimum, not exactly three rooms.
/// Kept card-specific because the existing room-count vocabulary is exact.
pub(crate) fn civic_facade_can_play(player: &Player) -> bool {
    player.rooms() >= 3
}

/// Resolve D048 from the owner's actual, private hand before round-start
/// distributions or card plays can change it. Only the public food gain is
/// written back: neither hand identities nor kind counts are stored on Player.
///
/// This native hook accompanies the per-card definition (the B029/D056 pattern),
/// rather than declaring an unconditional StartRoundGain as an approximation.
pub(crate) fn resolve_civic_facade_round_start(
    set: &CardSet,
    player: &mut Player,
    hand: &[String],
) -> Result<u32, String> {
    if set.definition("D048").is_none() || !player.played_cards.iter().any(|id| id == "D048") {
        return Ok(0);
    }
    let mut occupations = 0;
    let mut improvements = 0;
    for card in hand.iter().filter_map(|id| set.definition(id)) {
        match card.kind {
            CardKind::Occupation => occupations += 1,
            CardKind::MinorImprovement => improvements += 1,
            // Multi-role cards are not assigned a role without a choice.
            CardKind::MultiType => {}
        }
    }
    if occupations > improvements {
        player
            .supply
            .food
            .checked_add(1)
            .ok_or("resource overflow")?;
    }
    Ok(apply_civic_effigy_round_start(
        &mut player.supply,
        occupations,
        improvements,
    ))
}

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

/// Computes the bonus food `C053` 三つ足やかん grants for one
/// use of a cooking improvement: 1 additional food per pair of goods
/// converted to food at the same time in that single use
/// (`goods_converted / 2`), for the card owner only. Goods includes animals.
pub fn gypsy_crock_bonus_food(owner: &Player, goods_converted: u32) -> u32 {
    if !owner.played_cards.iter().any(|id| id == "C053") {
        return 0;
    }
    goods_converted / 2
}

/// Applies the `C053` 三つ足やかん bonus for cooking conversions outside the
/// harvest feeding phase. The 2026-12-27 ruling counts all cooking-improvement
/// conversions in the same turn as one batch, so each conversion adds to the
/// player's per-turn total and only the incremental pair bonus is granted.
/// Returns the food granted by this call. (The feeding phase uses
/// `gypsy_crock_feeding_bonus` directly so the bonus joins the owed split,
/// like the `D056` bonus.)
pub fn apply_gypsy_crock_bonus(owner: &mut Player, goods_converted: u32) -> u32 {
    if !owner.played_cards.iter().any(|id| id == "C053") {
        return 0;
    }
    let previous = owner.special_ops.c053_cooking_goods_this_turn;
    let total = previous.saturating_add(goods_converted);
    owner.special_ops.c053_cooking_goods_this_turn = total;
    let bonus = gypsy_crock_bonus_food(owner, total)
        .saturating_sub(gypsy_crock_bonus_food(owner, previous));
    if bonus > 0 {
        owner.supply.gain(Good::Food, bonus);
    }
    bonus
}

/// Computes the `C053` 三つ足やかん bonus for one harvest feeding phase from
/// the convertible stocks snapshot taken at the start of `feed`: animals
/// slaughtered plus, when a cooking improvement rate applies, vegetables
/// converted through it form one simultaneous batch.
pub fn gypsy_crock_feeding_bonus(
    owner: &Player,
    vegetables_before: u32,
    sheep_before: u32,
    boar_before: u32,
    cattle_before: u32,
) -> u32 {
    let mut cooked_goods = (sheep_before - owner.animal_count(Animal::Sheep))
        + (boar_before - owner.animal_count(Animal::Boar))
        + (cattle_before - owner.animal_count(Animal::Cattle));
    if owner.improvements.iter().any(|i| i.is_cooking()) {
        cooked_goods += vegetables_before - owner.supply.vegetable;
    }
    gypsy_crock_bonus_food(owner, cooked_goods)
}

/// Returns how many of `conversions` boar/cattle-to-food conversions may still
/// place 1 food on the owner's `E085` 皮なめし職人 (Master Tanner). The printed
/// 「その食料のうち1つをこのカードの上に置いてもよい」 is resolved as: place while
/// the card's food count is still below the owner's physical room count —
/// placements at or above the threshold have no printed effect, and the
/// threshold is re-reached after building more rooms (the BGA wiki reading).
/// Owners without `E085`, sheep conversions, and zero-conversion calls
/// place nothing.
pub fn e085_placement_allowance(owner: &Player, species: Animal, conversions: u32) -> u32 {
    if conversions == 0
        || !matches!(species, Animal::Boar | Animal::Cattle)
        || !owner.played_cards.iter().any(|id| id == "E085")
    {
        return 0;
    }
    (owner.rooms() as u32)
        .saturating_sub(owner.e085_food_on_card)
        .min(conversions)
}

/// Supply-side `E085` placement for conversion paths whose yield lands in the
/// supply first (`AnimalPlan` cook flows via `place_animals` and the
/// `FreeAction::CookAnimal` free action): moves at most one food per conversion
/// from the supply onto the card, capped by the threshold allowance and by the
/// food actually available (best-effort, like the sibling optional exchanges).
pub fn place_e085_food_from_supply(owner: &mut Player, species: Animal, conversions: u32) {
    let allowance = e085_placement_allowance(owner, species, conversions);
    let placed = allowance.min(owner.supply.food);
    if placed > 0 {
        owner.supply.food -= placed;
        owner.e085_food_on_card += placed;
    }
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
