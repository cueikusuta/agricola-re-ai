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

/// Settle a one-animal award after the receiving farmer's optional livestock
/// changes. The changes affect only animals already on that farm; the award is
/// placed last. Probes, invalid answers and overflows leave the farm untouched.
pub(crate) fn settle_one_animal_delivery(
    player: &mut Player,
    incoming: Animal,
    before_placement: &[FreeAction],
    plan: &AnimalPlan,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    let total = plan
        .to_pastures
        .iter()
        .map(|(_, count)| *count)
        .chain(plan.to_cards.iter().map(|entry| entry.quantity))
        .chain([
            u32::try_from(plan.to_stables.len()).map_err(|_| "too many stables")?,
            u32::from(plan.pet),
            plan.cook,
            plan.discard,
        ])
        .try_fold(0u32, u32::checked_add);
    if plan.animal != incoming || total != Some(1) {
        return Err("answer must place exactly the awarded animal".into());
    }
    if before_placement.len() > FARM_CELLS {
        return Err("too many livestock adjustments".into());
    }
    let cooking_food = |p: &Player, kind, quantity| {
        cook_value(p, kind)
            .and_then(|value| {
                value.checked_add(
                    crate::d_round_and_cooking_ops::slaughterhouse_bonus_per_animal(p, kind),
                )
            })
            .and_then(|value| value.checked_mul(quantity))
            .and_then(|value| p.supply.food.checked_add(value))
            .ok_or("livestock cooking unavailable or food overflow")
    };
    let mut projected = player.clone();
    for action in before_placement {
        match action {
            FreeAction::CookAnimal {
                animal,
                source,
                quantity,
            } if *quantity > 0 => {
                let food = cooking_food(&projected, *animal, *quantity)?;
                take_animals(&mut projected, *animal, source, *quantity)?;
                projected.supply.food = food;
                if *animal == Animal::Sheep {
                    projected.sheep_converted_to_food = true;
                }
            }
            FreeAction::DiscardAnimal {
                animal,
                source,
                quantity,
            } if *quantity > 0 => {
                take_animals(&mut projected, *animal, source, *quantity)?;
            }
            FreeAction::RearrangeAnimals {
                pasture,
                stables,
                pet,
                stable_extras,
                cards,
            } => {
                rearrange_animals(
                    &mut projected,
                    pasture,
                    stables,
                    stable_extras,
                    *pet,
                    cards,
                    definitions,
                )?;
                crate::card_animal_hold::enforce_capacity(&mut projected, definitions);
            }
            _ => return Err("only livestock adjustments can precede delivery".into()),
        }
    }
    if plan.cook > 0 {
        cooking_food(&projected, incoming, plan.cook)?;
    }
    if incoming == Animal::Sheep && projected.sheep_gained_excluding_breeding == u32::MAX {
        return Err("sheep receipts overflow".into());
    }
    place_animals(&mut projected, plan, 1, definitions)?;
    *player = projected;
    Ok(())
}

#[cfg(test)]
mod single_animal_delivery_tests {
    use super::*;

    #[test]
    fn receiving_sheep_can_cook_existing_pet_or_cook_the_new_sheep() {
        let mut owner = Player::new(0, 0);
        owner.pet = Some(Animal::Boar);
        owner.improvements.push(Improvement::Hearth4);
        let mut keep = AnimalPlan::discard_all(Animal::Sheep, 0);
        keep.pet = true;
        let cook_pet = FreeAction::CookAnimal {
            animal: Animal::Boar,
            source: AnimalLocation::Pet,
            quantity: 1,
        };
        let mut alternate = owner.clone();
        settle_one_animal_delivery(&mut alternate, Animal::Sheep, &[cook_pet], &keep, &[]).unwrap();
        assert_eq!(alternate.pet, Some(Animal::Sheep));
        assert_eq!(alternate.supply.food, 3);
        assert!(!alternate.sheep_converted_to_food);
        let mut cook = AnimalPlan::discard_all(Animal::Sheep, 0);
        cook.cook = 1;
        settle_one_animal_delivery(&mut owner, Animal::Sheep, &[], &cook, &[]).unwrap();
        assert_eq!(owner.pet, Some(Animal::Boar));
        assert_eq!(owner.supply.food, 2);
        assert!(owner.sheep_converted_to_food);
    }

    #[test]
    fn invalid_award_rolls_back_prior_livestock_changes() {
        let mut owner = Player::new(0, 0);
        owner.pet = Some(Animal::Boar);
        let discard_pet = FreeAction::DiscardAnimal {
            animal: Animal::Boar,
            source: AnimalLocation::Pet,
            quantity: 1,
        };
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, 0);
        plan.to_stables.push(0);
        assert!(
            settle_one_animal_delivery(&mut owner, Animal::Sheep, &[discard_pet], &plan, &[],)
                .is_err()
        );
        assert_eq!(owner.pet, Some(Animal::Boar));
        assert_eq!(owner.sheep_gained_excluding_breeding, 0);
        let excessive = AnimalPlan::discard_all(Animal::Sheep, u32::MAX);
        assert!(
            settle_one_animal_delivery(&mut owner, Animal::Sheep, &[], &excessive, &[]).is_err()
        );
    }
}
