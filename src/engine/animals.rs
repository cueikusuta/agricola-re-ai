use super::*;

pub(crate) fn cook_value(p: &Player, animal: Animal) -> Option<u32> {
    if p.improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if p
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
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

pub(super) fn take_animals(
    p: &mut Player,
    animal: Animal,
    location: &AnimalLocation,
    count: u32,
) -> Result<()> {
    match location {
        AnimalLocation::Pet => {
            if count != 1 || p.pet != Some(animal) {
                return Err("pet mismatch".into());
            }
            p.pet = None;
        }
        AnimalLocation::Stable(i) => {
            if count != 1 || *i >= FARM_CELLS || p.farm[*i].stable_animal != Some(animal) {
                return Err("stable animal mismatch".into());
            }
            p.farm[*i].stable_animal = None;
        }
        AnimalLocation::Pasture(id) => {
            let pasture = p
                .pastures
                .iter_mut()
                .find(|x| x.id == *id)
                .ok_or("pasture absent")?;
            if pasture.animal != Some(animal) || pasture.quantity < count {
                return Err("pasture animal mismatch".into());
            }
            pasture.quantity -= count;
            if pasture.quantity == 0 {
                pasture.animal = None
            }
        }
        AnimalLocation::Card(card_id) => {
            let held = crate::card_animal_hold::holding(p, card_id)
                .map(|h| h.animals.iter().filter(|a| **a == animal).count() as u32)
                .unwrap_or(0);
            if held < count {
                return Err("card animal mismatch".into());
            }
            for _ in 0..count {
                crate::card_animal_hold::remove_one(p, card_id, animal)?;
            }
        }
    }
    Ok(())
}

pub fn place_animals(
    p: &mut Player,
    plan: &AnimalPlan,
    n: u32,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    let assigned: u32 = plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
        + plan.to_stables.len() as u32
        + u32::from(plan.pet)
        + plan.cook
        + plan.discard
        + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>();
    if assigned != n {
        return Err("animal quantity mismatch".into());
    }
    if plan.cook > 0 && cook_value(p, plan.animal).is_none() {
        return Err("cannot cook without improvement".into());
    }
    // D036 品種登録 (Breed Registry): animals taken from a market space are
    // gained outside the breeding phase, and cooking here converts them to food.
    // Breeding-phase gains flow through a different path and stay untracked.
    if plan.animal == Animal::Sheep {
        p.sheep_gained_excluding_breeding += n;
        if plan.cook > 0 {
            p.sheep_converted_to_food = true;
        }
    }
    let mut seen = BTreeSet::new();
    for (id, n) in &plan.to_pastures {
        if *n == 0 || !seen.insert(*id) {
            return Err("repeated/zero pasture assignment".into());
        }
        let past = p
            .pastures
            .iter_mut()
            .find(|x| x.id == *id)
            .ok_or("unknown pasture id")?;
        if past.animal.is_some() && past.animal != Some(plan.animal) {
            return Err("mixed pasture species".into());
        }
        past.animal = Some(plan.animal);
        past.quantity += n;
    }
    for i in &plan.to_stables {
        if *i >= FARM_CELLS
            || !seen.insert(200 + *i as u8)
            || !p.farm[*i].stable
            || !matches!(p.farm[*i].tile, Tile::Empty)
            || p.farm[*i].stable_animal.is_some()
        {
            return Err("invalid stable assignment".into());
        }
        p.farm[*i].stable_animal = Some(plan.animal)
    }
    if plan.pet {
        if p.pet.is_some() {
            return Err("pet already occupied".into());
        }
        p.pet = Some(plan.animal)
    }
    // Card-holding placements: they must respect the slot's species rule and
    // its dynamic capacity (see crate::card_animal_hold).
    let mut seen_cards = BTreeSet::new();
    for move_entry in &plan.to_cards {
        if move_entry.quantity == 0 || !seen_cards.insert(move_entry.card_id.clone()) {
            return Err("repeated/zero card assignment".into());
        }
        for _ in 0..move_entry.quantity {
            crate::card_animal_hold::place(p, &move_entry.card_id, plan.animal, definitions)?;
        }
    }
    for past in &p.pastures {
        if past.quantity > p.pasture_capacity(past) {
            return Err("pasture overflow".into());
        }
    }
    if plan.cook > 0 {
        p.supply.food += plan.cook * cook_value(p, plan.animal).expect("checked above");
        // D056 屠畜場 (Fatstock Stretcher): cooking animals taken from a
        // market or granted by a card is a cooking conversion too.
        crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus(p, plan.animal, plan.cook);
        // C053 三つ足やかん (Gypsy's Crock): 「鍋進歩を使って品物2つを同時に
        // 食料に変えるたび、追加で食料1を得る。」 Cooking several animals of
        // one market acquisition in the same plan is one simultaneous
        // conversion batch on the cooking improvement (BGA bug #168989:
        // newly acquired animals count).
        if plan.cook >= crate::c053_gypsys_crock_ops::GOODS_PER_BATCH
            && crate::c053_gypsys_crock_ops::player_has_gypsys_crock(p)
        {
            let bonus = crate::c053_gypsys_crock_ops::gypsys_crock_bonus_food(plan.cook);
            p.supply.food = p
                .supply
                .food
                .checked_add(bonus)
                .ok_or("food count overflow")?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn rearrange_animals(
    p: &mut Player,
    pasture: &[(u8, Option<Animal>, u32)],
    stables: &[(usize, Animal)],
    stable_extras: &[(usize, u32)],
    pet: Option<Animal>,
    cards: &[CardAnimalState],
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    let before = [Animal::Sheep, Animal::Boar, Animal::Cattle].map(|a| p.animal_count(a));
    if pasture.len() != p.pastures.len()
        || pasture
            .iter()
            .map(|(id, _, _)| *id)
            .collect::<BTreeSet<_>>()
            .len()
            != pasture.len()
    {
        return Err("must name each pasture exactly once".into());
    }
    if cards.len() != p.card_animal_holdings.len()
        || cards
            .iter()
            .map(|entry| entry.card_id.clone())
            .collect::<BTreeSet<_>>()
            .len()
            != cards.len()
    {
        return Err("must name each card holding exactly once".into());
    }
    for old in &mut p.pastures {
        let (_, kind, n) = pasture
            .iter()
            .find(|(id, _, _)| *id == old.id)
            .ok_or("missing pasture id")?;
        if (*n > 0) != kind.is_some() {
            return Err("invalid pasture species/count".into());
        }
        old.animal = *kind;
        old.quantity = *n;
    }
    for c in &mut p.farm {
        c.stable_animal = None;
        c.stable_extra = 0;
    }
    let mut used = BTreeSet::new();
    for (i, kind) in stables {
        if *i >= FARM_CELLS
            || !used.insert(*i)
            || !p.farm[*i].stable
            || !matches!(p.farm[*i].tile, Tile::Empty)
        {
            return Err("bad unfenced stable".into());
        }
        p.farm[*i].stable_animal = Some(*kind);
    }
    for (i, extra) in stable_extras {
        if *i >= FARM_CELLS
            || !used.insert(*i)
            || *extra == 0
            || !p.farm[*i].stable
            || !matches!(p.farm[*i].tile, Tile::Empty)
            || p.farm[*i].stable_animal.is_none()
            || *extra > p.unfenced_stable_capacity()
        {
            return Err("bad extra stable animal".into());
        }
        p.farm[*i].stable_extra = *extra;
    }
    // Card holdings are rewritten from the submitted final state; every
    // species rule and dynamic capacity is re-checked here.
    for entry in cards {
        let index = p
            .card_animal_holdings
            .iter()
            .position(|holding| holding.card_id == entry.card_id)
            .ok_or("missing card holding id")?;
        let accepted = crate::card_animal_hold::accepts_state(
            p,
            &p.card_animal_holdings[index],
            &entry.animals,
            definitions,
        );
        if !accepted {
            return Err("card holding capacity exceeded".into());
        }
        p.card_animal_holdings[index].animals = entry.animals.clone();
    }
    p.pet = pet;
    let after = [Animal::Sheep, Animal::Boar, Animal::Cattle].map(|a| p.animal_count(a));
    if before != after {
        return Err("rearrange must conserve animals".into());
    }
    if p.pastures
        .iter()
        .any(|q| q.quantity > p.pasture_capacity(q))
    {
        return Err("pasture overflow".into());
    }
    Ok(())
}

#[cfg(test)]
mod c053_gypsys_crock_tests {
    use super::*;

    #[test]
    fn c053_grants_bonus_food_when_two_market_animals_are_cooked() {
        let mut p = Player::new(0, 0);
        p.improvements.push(Improvement::Fireplace2);
        p.played_cards.push("C053".into());
        let plan = AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 2,
            discard: 0,
            to_cards: vec![],
        };
        place_animals(&mut p, &plan, 2, &[]).unwrap();
        // 2 sheep cooked at the fireplace (2 food each) plus the C053 batch
        // bonus of 1: newly acquired animals count (BGA bug #168989).
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn c053_needs_the_card_and_a_full_batch_when_cooking_market_animals() {
        let mut without_card = Player::new(0, 0);
        without_card.improvements.push(Improvement::Fireplace2);
        let plan = AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 2,
            discard: 0,
            to_cards: vec![],
        };
        place_animals(&mut without_card, &plan, 2, &[]).unwrap();
        assert_eq!(without_card.supply.food, 4);

        let mut single = Player::new(0, 0);
        single.improvements.push(Improvement::Fireplace2);
        single.played_cards.push("C053".into());
        let one = AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 1,
            discard: 0,
            to_cards: vec![],
        };
        place_animals(&mut single, &one, 1, &[]).unwrap();
        // One cooked animal alone grants no bonus (C053-one-good).
        assert_eq!(single.supply.food, 2);
    }
}
