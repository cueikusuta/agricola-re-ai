use super::*;

pub(super) fn cook_value(p: &Player, animal: Animal) -> Option<u32> {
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
    }
    Ok(())
}

pub fn place_animals(p: &mut Player, plan: &AnimalPlan, n: u32) -> Result<()> {
    let assigned: u32 = plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
        + plan.to_stables.len() as u32
        + u32::from(plan.pet)
        + plan.cook
        + plan.discard;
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
    for past in &p.pastures {
        if past.quantity > p.pasture_capacity(past) {
            return Err("pasture overflow".into());
        }
    }
    if plan.cook > 0 {
        p.supply.food += plan.cook * cook_value(p, plan.animal).expect("checked above")
    }
    Ok(())
}

pub(crate) fn rearrange_animals(
    p: &mut Player,
    pasture: &[(u8, Option<Animal>, u32)],
    stables: &[(usize, Animal)],
    pet: Option<Animal>,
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
