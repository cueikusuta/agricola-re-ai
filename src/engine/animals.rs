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
            if *i >= FARM_CELLS || p.farm[*i].stable_animal != Some(animal) {
                return Err("stable animal mismatch".into());
            }
            // An unfenced stable can hold several animals of one species
            // (`stable_extra` counts those beyond the first), so a take removes
            // from the extra count first and only then empties the cell.
            let held = 1 + p.farm[*i].stable_extra;
            if count == 0 || count > held {
                return Err("stable animal mismatch".into());
            }
            let left = held - count;
            p.farm[*i].stable_extra = left.saturating_sub(1);
            if left == 0 {
                p.farm[*i].stable_animal = None;
            }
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
    let stable_count =
        u32::try_from(plan.to_stables.len()).map_err(|_| "animal quantity overflow")?;
    let assigned = plan
        .to_pastures
        .iter()
        .map(|x| x.1)
        .chain(plan.to_cards.iter().map(|x| x.quantity))
        .chain([stable_count, u32::from(plan.pet), plan.cook, plan.discard])
        .try_fold(0u32, |total, amount| total.checked_add(amount))
        .ok_or("animal quantity overflow")?;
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
    // E053 ボアスピア (Boar Spear): record the boars that stay boars after this
    // placement (housed, not cooked into food and not discarded for lack of
    // room) as eligible for the owner's optional 4-food-per-boar conversion.
    // The counter is cleared at the start of every work action, and
    // breeding-phase births never reach this funnel, so it only ever holds
    // boars gained by the action currently executing.
    if plan.animal == Animal::Boar {
        p.boars_gained_pending_convert += n.saturating_sub(plan.cook).saturating_sub(plan.discard);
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
        if *i >= FARM_CELLS || !p.farm[*i].stable || !matches!(p.farm[*i].tile, Tile::Empty) {
            return Err("invalid stable assignment".into());
        }
        // The first entry for a cell must claim an empty stable; repeat
        // entries add one more animal of the same species up to the cell
        // capacity (E012 / C089). Mixed species in one stable never pass:
        // a cell with a different `stable_animal` fails the species check.
        if p.farm[*i].stable_animal.is_none() {
            if !seen.insert(200 + *i as u8) {
                return Err("invalid stable assignment".into());
            }
            p.farm[*i].stable_animal = Some(plan.animal);
            p.farm[*i].stable_extra = 0;
        } else if p.farm[*i].stable_animal == Some(plan.animal) {
            let held = 1 + p.farm[*i].stable_extra + 1;
            if held > p.unfenced_stable_cell_capacity(*i) {
                return Err("invalid stable assignment".into());
            }
            p.farm[*i].stable_extra += 1;
        } else {
            return Err("invalid stable assignment".into());
        }
    }
    if plan.pet {
        if p.forbids_house_animals() {
            return Err("house animals are forbidden".into());
        }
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
        // C053 三つ足やかん (Gypsy's Crock): the animals cooked in this one
        // accommodation form one simultaneous batch (1 additional food per
        // pair).
        crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus(p, plan.cook);
        // E085 皮なめし職人 (Master Tanner): each cooked boar/cattle lets the
        // owner place 1 of that food on the card (best-effort from the yield
        // that just landed in the supply).
        crate::d_round_and_cooking_ops::place_e085_food_from_supply(p, plan.animal, plan.cook);
        // B029 料理教室: accommodating overflow animals by cooking them is the
        // pot-improvement half of the printed same-turn pair. Harvest breeding
        // runs after the work phase's per-turn flags are cleared
        // (`prepare_pre_harvest`), so a stale Lessons flag can never combine
        // with it.
        crate::special_rule_cards_ops::cookery_lesson_note_pot_improvement_use(p);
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
    // One cell legitimately appears in both lists: `stables` names the species
    // and `stable_extras` the animals beyond the first, so each list only has to
    // be free of repeated cells.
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
    used.clear();
    for (i, extra) in stable_extras {
        if *i >= FARM_CELLS
            || !used.insert(*i)
            || *extra == 0
            || !p.farm[*i].stable
            || !matches!(p.farm[*i].tile, Tile::Empty)
            || p.farm[*i].stable_animal.is_none()
            // `stable_extra` counts the animals beyond the first, so the head
            // in the cell is `1 + extra`; compare that against the capacity.
            || 1 + *extra > p.unfenced_stable_cell_capacity(*i)
        {
            return Err("bad extra stable animal".into());
        }
        p.farm[*i].stable_extra = *extra;
    }
    // C089 厩の親方: at most one unfenced stable may hold more than the base
    // capacity. The per-cell checks above ran before every extra landed, so
    // the "exactly one enhanced stable" rule is enforced on the final layout.
    if p.c089_stable_master {
        let base = p.unfenced_stable_capacity();
        let enhanced = p
            .farm
            .iter()
            .filter(|c| c.stable && matches!(c.tile, Tile::Empty) && 1 + c.stable_extra > base)
            .count();
        if enhanced > 1 {
            return Err("C089: only one unfenced stable may hold extra animals".into());
        }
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
mod d012_house_animal_tests {
    use super::*;
    use crate::model::{Animal, Player};

    fn pet_plan() -> AnimalPlan {
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, 1);
        plan.discard = 0;
        plan.pet = true;
        plan
    }

    #[test]
    fn d012_forbids_placing_an_animal_in_the_house() {
        let mut player = Player::new(0, 0);
        player.played_cards.push("D012".into());
        assert!(player.forbids_house_animals());
        assert_eq!(
            place_animals(&mut player, &pet_plan(), 1, &[]).unwrap_err(),
            "house animals are forbidden"
        );
        assert!(player.pet.is_none());
    }

    #[test]
    fn pet_is_allowed_without_d012() {
        let mut player = Player::new(0, 0);
        place_animals(&mut player, &pet_plan(), 1, &[]).unwrap();
        assert_eq!(player.pet, Some(Animal::Sheep));
    }
}
