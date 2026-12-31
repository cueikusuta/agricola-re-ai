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
            if count == 0 || *i >= FARM_CELLS || p.farm[*i].stable_animal != Some(animal) {
                return Err("stable animal mismatch".into());
            }
            let stable = &mut p.farm[*i];
            let held = 1u32.saturating_add(stable.stable_extra);
            if count > held {
                return Err("stable animal mismatch".into());
            }
            if count == held {
                stable.stable_animal = None;
                stable.stable_extra = 0;
            } else {
                stable.stable_extra -= count;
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
        // Each entry places one animal, including an extra on the same
        // physical stable only when its live printed capacity permits it.
        if !p.try_place_unfenced_stable(*i, plan.animal) {
            return Err("cannot place animal in unfenced stable".into());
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
    // C089 厩の親方: exactly one unfenced stable may hold up to 3 same-species
    // animals (base E012 capacity 1, raised to 3). `stable_extras` counts animals
    // beyond the first, so the allowed extra is `capacity - 1`. E012 家畜の寝床
    // raises any unfenced stable to 2 same-species animals when C089 is not master.
    let extra_capacity = if p.c089_stable_master {
        p.unfenced_stable_capacity().max(3)
    } else if p.played_cards.iter().any(|c| c == "E012") {
        p.unfenced_stable_capacity().max(2)
    } else {
        p.unfenced_stable_capacity()
    };
    let mut used_extras = BTreeSet::new();
    for (i, extra) in stable_extras {
        if *i >= FARM_CELLS
            || !used_extras.insert(*i)
            || *extra == 0
            || !p.farm[*i].stable
            || !matches!(p.farm[*i].tile, Tile::Empty)
            || p.farm[*i].stable_animal.is_none()
            || *extra >= extra_capacity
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
mod stable_rearrangement_tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Config, Game, RoundCard};

    #[test]
    fn actual_e012_d084_round_seven_feeding_uses_resident_stable_slot() {
        use crate::breeding::{BirthDestination, BreedingPlan};
        use crate::harvest::{FeedingPlan, HarvestDetailPolicy};
        use crate::model::Observation;

        struct Exchange(bool);
        impl HarvestDetailPolicy for Exchange {
            fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                FeedingPlan {
                    d084_animal: (self.0 && obs.player_id == 0).then_some(Animal::Sheep),
                    ..Default::default()
                }
            }
            fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                let mut plan = BreedingPlan::simple(&obs.public.players[obs.player_id]);
                // Separate acquisition from birth: decline the same legal
                // sheep birth whether or not the feeding exchange filled the slot.
                for choice in &mut plan.births {
                    choice.destination = BirthDestination::Discard;
                }
                plan
            }
        }

        let set = card_set_for_game(3, true);
        let featured = ["D084", "E012"];
        assert!(featured.iter().all(|id| set.definition(id).is_some()));
        let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 3,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                // 本テストはラウンド7で `VegetableSeeds` を使うため、各アクションを
                // 使うラウンドまでに必要なラウンドカードが露出する種子のみ採用する。
                // GrainUtilization はラウンド3の種まき、SheepMarket はラウンド5の市場、
                // VegetableSeeds はラウンド7のアクションで使う（`revealed.len()==round`
                // よりラウンドNのカードはラウンドNのアクション前に露出済み）。
                let soon: Vec<RoundCard> = g
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(7)
                    .copied()
                    .collect();
                let by_round = |card: RoundCard, limit: u8| {
                    soon.iter()
                        .position(|&c| c == card)
                        .is_some_and(|pos| (pos as u8) + 1 <= limit)
                };
                by_round(RoundCard::GrainUtilization, 3)
                    && by_round(RoundCard::SheepMarket, 5)
                    && by_round(RoundCard::VegetableSeeds, 7)
                    .then_some(g)
            })
            .expect("legal revealed sow and sheep market with vegetable seeds by round seven");
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            g.apply(Action { space, detail }).unwrap();
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
        };
        round(
            &mut game,
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D084".into(),
                },
            ),
            (Space::Farmland, Detail::Plow { cell: 2 }),
        );
        assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
        round(
            &mut game,
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E012".into(),
                },
            ),
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3],
                },
            ),
        );
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep >= 1);
        let mut market = AnimalPlan::discard_all(Animal::Sheep, sheep - 1);
        market.to_stables = vec![3];
        round(
            &mut game,
            (Space::DayLaborer, Detail::None),
            (Space::SheepMarket, Detail::Animals(market)),
        );
        round(
            &mut game,
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
        );
        assert_eq!(game.public.round, 7);
        work(&mut game, 0, Space::VegetableSeeds, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 2, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::Grove, Detail::None);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 1);
        assert!(owner.supply.food >= 4);
        assert_eq!(owner.animal_count(Animal::Sheep), 2);
        assert_eq!(owner.farm[3].stable_extra, 0);
        for exchange in [false, true] {
            let mut branch = game.clone();
            branch
                .apply_with_harvest_policy(
                    Action {
                        space: Space::Hollow,
                        detail: Detail::None,
                    },
                    &Exchange(exchange),
                )
                .unwrap();
            assert_eq!(branch.public.round, 8);
            let owner = &branch.public.players[0];
            assert_eq!(owner.supply.vegetable, 1 - u32::from(exchange));
            assert_eq!(owner.farm[3].stable_extra, u32::from(exchange));
            assert_eq!(owner.animal_count(Animal::Sheep), 2 + u32::from(exchange));
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }
    }

    #[test]
    fn actual_e012_e083_start_empty_stable_then_birth_and_grant_share_it() {
        let set = card_set_for_game(3, true);
        assert!(set.definition("E012").is_some());
        assert!(set.definition("E083").is_some());
        let mut hands = vec![
            vec!["E012".to_owned(), "E083".to_owned()],
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "E012" && card.id != "E083");
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 3,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                [RoundCard::GrainUtilization, RoundCard::SheepMarket]
                    .into_iter()
                    .all(|card| {
                        g.public.revealed.contains(&card)
                            || g.hidden_round_deck.iter().rev().take(2).any(|c| *c == card)
                    })
                    .then_some(g)
            })
            .expect("real first-three-round sow and sheep spaces");
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            g.apply(Action { space, detail }).unwrap();
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
        };
        round(
            &mut game,
            (Space::Farmland, Detail::Plow { cell: 2 }),
            (Space::GrainSeeds, Detail::None),
        );
        round(
            &mut game,
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E012".into(),
                },
            ),
            (Space::DayLaborer, Detail::None),
        );
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep >= 3);
        let mut animals = AnimalPlan::discard_all(Animal::Sheep, sheep - 3);
        animals.to_stables = vec![3, 3];
        animals.pet = true;
        round(
            &mut game,
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3, 4],
                },
            ),
            (Space::SheepMarket, Detail::Animals(animals)),
        );
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.players[0].farm[3].stable_extra, 1);
        assert_eq!(game.public.players[0].farm[4].stable_animal, None);
        for whistle in [false, true] {
            let mut branch = game.clone();
            round(
                &mut branch,
                (
                    Space::MeetingPlace,
                    if whistle {
                        Detail::PlayMinor {
                            card_id: "E083".into(),
                        }
                    } else {
                        Detail::None
                    },
                ),
                (Space::DayLaborer, Detail::None),
            );
            assert_eq!(branch.public.round, 7);
            let owner = &branch.public.players[0];
            assert_eq!(owner.animal_count(Animal::Sheep), 3);
            assert_eq!(owner.farm[4].stable_animal, None);
            assert_eq!(
                crate::breeding::BreedingPlan::simple(owner).births[0].destination,
                crate::breeding::BirthDestination::Stable(4)
            );
            round(
                &mut branch,
                (Space::DayLaborer, Detail::None),
                (Space::Forest, Detail::None),
            );
            assert_eq!(branch.public.round, 8);
            let owner = &branch.public.players[0];
            assert_eq!(owner.farm[3].stable_extra, 1);
            assert_eq!(owner.farm[4].stable_animal, Some(Animal::Sheep));
            assert_eq!(owner.farm[4].stable_extra, u32::from(whistle));
            assert_eq!(owner.animal_count(Animal::Sheep), 4 + u32::from(whistle));
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }
    }

    #[test]
    fn actual_e012_a165_round_twelve_breeds_into_existing_boar_stable() {
        let set = card_set_for_game(4, true);
        let featured = ["A165", "E012"];
        assert!(featured.iter().all(|id| set.definition(id).is_some()));
        let mut hands = vec![
            featured.map(str::to_owned).to_vec(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (g.public.revealed.contains(&RoundCard::GrainUtilization)
                    || g.hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|c| *c == RoundCard::GrainUtilization))
                .then_some(g)
            })
            .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            let round = g.public.round;
            g.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {round} seat {seat} {space:?}: {err}"));
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 3, Space::Copse, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
            work(g, 3, Space::ReedBank, Detail::None);
        };
        round(
            &mut game,
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A165".into(),
                },
            ),
            (Space::Farmland, Detail::Plow { cell: 2 }),
        );
        assert_eq!(game.public.players[0].pet, Some(Animal::Boar));
        round(
            &mut game,
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3],
                },
            ),
        );
        assert_eq!(game.public.round, 4);
        for bedding in [false, true] {
            let mut branch = game.clone();
            round(
                &mut branch,
                (
                    Space::MeetingPlace,
                    if bedding {
                        Detail::PlayMinor {
                            card_id: "E012".into(),
                        }
                    } else {
                        Detail::None
                    },
                ),
                (Space::DayLaborer, Detail::None),
            );
            for r in 5..=11 {
                assert_eq!(branch.public.round, r);
                round(
                    &mut branch,
                    (Space::Forest, Detail::None),
                    (Space::DayLaborer, Detail::None),
                );
            }
            assert_eq!(branch.public.round, 12);
            assert_eq!(branch.public.players[0].animal_count(Animal::Boar), 1);
            let boars = branch.public.animal_accumulations[&Space::PigMarket];
            assert!(boars >= 1);
            // E012 家畜の寝床は1つの unfenced 厩を2頭まで保持できる。bedding 時は厩3に
            // 2頭（stable_extra=1）、未bedding 時は1頭（stable_extra=0）を入れる。市場に
            // 豚が1頭しか無い場合は2頭目を確保できず stable_extra は0のまま（E012の
            // 2頭目枠は他のテストで網羅済み）。
            let keep = (1 + u32::from(bedding)).min(boars);
            let mut plan = AnimalPlan::discard_all(Animal::Boar, boars - keep);
            plan.to_stables = vec![3; keep as usize];
            round(
                &mut branch,
                (Space::PigMarket, Detail::Animals(plan)),
                (Space::DayLaborer, Detail::None),
            );
            assert_eq!(branch.public.round, 13);
            let owner = &branch.public.players[0];
            assert_eq!(owner.pet, Some(Animal::Boar));
            assert_eq!(owner.farm[3].stable_animal, Some(Animal::Boar));
            assert_eq!(owner.farm[3].stable_extra, keep - 1);
            assert_eq!(owner.animal_count(Animal::Boar), 1 + keep);
            let rule = owner
                .special_ops
                .round_end_extra_breeds
                .iter()
                .find(|r| r.card_id == "A165")
                .unwrap();
            assert_eq!(rule.triggered, bedding);
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }
    }

    #[test]
    fn actual_e012_c001_same_region_rebuild_keeps_all_five_sheep() {
        let set = card_set_for_game(3, true);
        let mut hands = vec![vec!["E012".to_owned()], Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "E012");
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 3,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                let sheep_early = g.public.revealed.contains(&RoundCard::SheepMarket)
                    || g.hidden_round_deck
                        .iter()
                        .rev()
                        .take(1)
                        .any(|c| *c == RoundCard::SheepMarket);
                let grain_early = g.public.revealed.contains(&RoundCard::GrainUtilization)
                    || g.hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|c| *c == RoundCard::GrainUtilization);
                (sheep_early && grain_early).then_some(g)
            })
            .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            g.apply(Action { space, detail }).unwrap();
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
        };
        round(
            &mut game,
            (Space::Farmland, Detail::Plow { cell: 2 }),
            (Space::GrainSeeds, Detail::None),
        );
        round(
            &mut game,
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E012".into(),
                },
            ),
            (Space::DayLaborer, Detail::None),
        );
        round(
            &mut game,
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3],
                },
            ),
            (
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![3]],
                },
            ),
        );
        assert_eq!(game.public.round, 6);
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep >= 5);
        let id = game.public.players[0].pastures[0].id;
        let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 5);
        placement.to_pastures.push((id, 5));
        work(&mut game, 0, Space::SheepMarket, Detail::Animals(placement));
        let owner = &game.public.players[0];
        assert_eq!(owner.pastures[0].cells, vec![3]);
        assert_eq!(owner.pasture_capacity(&owner.pastures[0]), 6);
        assert_eq!(owner.pastures[0].quantity, 5);
        assert_eq!(owner.animal_count(Animal::Sheep), 5);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
        // Isolate the real C001 rebuild helper on the native, legally
        // constructed region. Same cells and fences: no new removal ruling.
        let mut rebuilt = owner.clone();
        let fences = rebuilt.fences.clone();
        let count = crate::pass_left_special_ops::apply_c001_overhaul_with_regions(
            &mut rebuilt,
            3,
            &[vec![3]],
        )
        .unwrap();
        assert_eq!(count, fences.len());
        assert_eq!(rebuilt.fences, fences);
        assert_eq!(rebuilt.pastures[0].cells, vec![3]);
        assert_eq!(rebuilt.pastures[0].animal, Some(Animal::Sheep));
        assert_eq!(rebuilt.pastures[0].quantity, 5);
        assert_eq!(rebuilt.animal_count(Animal::Sheep), 5);
    }

    #[test]
    fn actual_e012_two_sheep_in_one_stable_conserve_and_replay() {
        let set = card_set_for_game(3, true);
        assert!(set.definition("E012").is_some());
        let mut hands = vec![vec!["E012".to_owned()], Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "E012");
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 3,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                [RoundCard::GrainUtilization, RoundCard::SheepMarket]
                    .into_iter()
                    .all(|card| {
                        g.public.revealed.contains(&card)
                            || g.hidden_round_deck.iter().rev().take(2).any(|c| *c == card)
                    })
                    .then_some(g)
            })
            .expect("real first-three-round sow and sheep spaces");
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            let round = g.public.round;
            g.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {round} seat {seat} {space:?}: {err}"));
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
        };
        round(
            &mut game,
            (Space::Farmland, Detail::Plow { cell: 2 }),
            (Space::GrainSeeds, Detail::None),
        );
        round(
            &mut game,
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (Space::Forest, Detail::None),
        );
        assert_eq!(game.public.round, 4);
        for owns_e012 in [false, true] {
            let mut g = game.clone();
            round(
                &mut g,
                (
                    Space::MeetingPlace,
                    if owns_e012 {
                        Detail::PlayMinor {
                            card_id: "E012".into(),
                        }
                    } else {
                        Detail::None
                    },
                ),
                (Space::DayLaborer, Detail::None),
            );
            assert_eq!(
                g.public.players[0].unfenced_stable_capacity(),
                if owns_e012 { 2 } else { 1 }
            );
            let sheep = g.public.animal_accumulations[&Space::SheepMarket];
            assert!(sheep >= 3);
            // Exercise the native acquisition from a genuine occupied
            // Market in a separate branch; the rearrangement below retains
            // its original explicit receipt and negative controls.
            let mut direct = g.clone();
            work(
                &mut direct,
                0,
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3, 4],
                },
            );
            work(&mut direct, 1, Space::Fishing, Detail::None);
            work(&mut direct, 2, Space::ClayPit, Detail::None);
            let mut twice = AnimalPlan::discard_all(Animal::Sheep, sheep - 3);
            twice.to_stables = vec![3, 3];
            twice.pet = true;
            let mut too_many = AnimalPlan::discard_all(Animal::Sheep, sheep - 3);
            too_many.to_stables = vec![3, 3, 3];
            let before_direct = direct.save_json().unwrap();
            assert!(direct
                .apply(Action {
                    space: Space::SheepMarket,
                    detail: Detail::Animals(too_many)
                })
                .is_err());
            assert_eq!(direct.save_json().unwrap(), before_direct);
            let automatic =
                crate::card_events::auto_animal_plan(&direct.public.players[0], Animal::Sheep, 3);
            assert_eq!(
                automatic
                    .to_stables
                    .iter()
                    .filter(|cell| **cell == 3)
                    .count(),
                if owns_e012 { 2 } else { 1 }
            );
            if owns_e012 {
                direct
                    .apply(Action {
                        space: Space::SheepMarket,
                        detail: Detail::Animals(twice),
                    })
                    .unwrap();
                assert_eq!(direct.public.players[0].farm[3].stable_extra, 1);
                assert_eq!(
                    crate::hints::animal_locations(&direct.public.players[0], Animal::Sheep)
                        .into_iter()
                        .find(|(site, _)| *site == AnimalLocation::Stable(3)),
                    Some((AnimalLocation::Stable(3), 2))
                );
                work(&mut direct, 1, Space::Grove, Detail::None);
                work(&mut direct, 2, Space::Hollow, Detail::None);
                assert_eq!(direct.public.round, 6);
                direct
                    .apply_free(
                        0,
                        FreeAction::DiscardAnimal {
                            animal: Animal::Sheep,
                            source: AnimalLocation::Stable(3),
                            quantity: 1,
                        },
                    )
                    .unwrap();
                assert_eq!(
                    direct.public.players[0].farm[3].stable_animal,
                    Some(Animal::Sheep)
                );
                assert_eq!(direct.public.players[0].farm[3].stable_extra, 0);
                assert_eq!(direct.public.players[0].animal_count(Animal::Sheep), 2);
                assert_eq!(
                    Game::load_json(&direct.save_json().unwrap())
                        .unwrap()
                        .public,
                    direct.public
                );
                // With one sheep in the stable and one as the pet, the
                // actual R7 birth must prefer the already occupied stable's
                // free E012 slot rather than the next empty stable.
                let owner = &direct.public.players[0];
                let hints = crate::hints::breeding_hints(owner);
                assert!(hints.eligible.iter().any(|s| s.species == Animal::Sheep
                    && s.destinations.iter().any(|d| d.destination
                        == crate::breeding::BirthDestination::Stable(3)
                        && d.free_space == 1)));
                let planned = crate::breeding::BreedingPlan::simple(owner);
                assert_eq!(
                    planned.births[0].destination,
                    crate::breeding::BirthDestination::Stable(3)
                );
                let acquired = owner.sheep_gained_excluding_breeding;
                for _ in 6..=7 {
                    round(
                        &mut direct,
                        (Space::DayLaborer, Detail::None),
                        (Space::Forest, Detail::None),
                    );
                }
                assert_eq!(direct.public.round, 8);
                let owner = &direct.public.players[0];
                assert_eq!(owner.farm[3].stable_extra, 1);
                assert_eq!(owner.farm[4].stable_animal, None);
                assert_eq!(owner.animal_count(Animal::Sheep), 3);
                assert_eq!(owner.sheep_gained_excluding_breeding, acquired);
                assert_eq!(
                    Game::load_json(&direct.save_json().unwrap())
                        .unwrap()
                        .public,
                    direct.public
                );
                let mut full = owner.clone();
                assert!(planned.apply(&mut full).is_err());
                assert_eq!(&full, owner);
                let wood = owner.supply.wood;
                let before_fence = direct.save_json().unwrap();
                let invalid = Action {
                    space: Space::Fencing,
                    detail: Detail::FenceDetailed {
                        pastures: vec![vec![3]],
                        occupancy: vec![PastureOccupancy {
                            animal: Some(Animal::Sheep),
                            quantity: 1,
                        }],
                    },
                };
                assert!(direct.apply(invalid).is_err());
                assert_eq!(direct.save_json().unwrap(), before_fence);
                for detail in [
                    Detail::Fence {
                        pastures: vec![vec![3]],
                    },
                    Detail::FenceDetailed {
                        pastures: vec![vec![3]],
                        occupancy: vec![PastureOccupancy {
                            animal: Some(Animal::Sheep),
                            quantity: 2,
                        }],
                    },
                ] {
                    let mut fenced = direct.clone();
                    fenced
                        .apply(Action {
                            space: Space::Fencing,
                            detail,
                        })
                        .unwrap();
                    let p = &fenced.public.players[0];
                    assert_eq!(p.supply.wood, wood - 4);
                    assert_eq!(p.pastures.len(), 1);
                    assert_eq!(p.pastures[0].cells, vec![3]);
                    assert_eq!(p.pastures[0].animal, Some(Animal::Sheep));
                    assert_eq!(p.pastures[0].quantity, 2);
                    assert!(p.farm[3].stable);
                    assert_eq!(p.farm[3].stable_animal, None);
                    assert_eq!(p.farm[3].stable_extra, 0);
                    assert_eq!(p.animal_count(Animal::Sheep), 3);
                    assert_eq!(
                        Game::load_json(&fenced.save_json().unwrap())
                            .unwrap()
                            .public,
                        fenced.public
                    );
                }
                // Unfenced alternative: a genuine R9 feeding converts the
                // pet and exactly one of the two same-species stable animals.
                // It must not discard the other animal or orphan its extra.
                let mut feeding = direct.clone();
                work(&mut feeding, 0, Space::ClayPit, Detail::None);
                work(&mut feeding, 1, Space::Fishing, Detail::None);
                work(&mut feeding, 2, Space::ReedBank, Detail::None);
                work(&mut feeding, 0, Space::Hollow, Detail::None);
                work(&mut feeding, 1, Space::Grove, Detail::None);
                work(&mut feeding, 2, Space::DayLaborer, Detail::None);
                assert_eq!(feeding.public.round, 9);
                assert!(feeding.public.players[0].supply.clay >= 2);
                work(
                    &mut feeding,
                    0,
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                );
                work(&mut feeding, 1, Space::Fishing, Detail::None);
                work(&mut feeding, 2, Space::ClayPit, Detail::None);
                work(&mut feeding, 0, Space::Forest, Detail::None);
                work(&mut feeding, 1, Space::Grove, Detail::None);
                let food = feeding.public.players[0].supply.food;
                let acquired = feeding.public.players[0].sheep_gained_excluding_breeding;
                let mut plans = vec![crate::harvest::FeedingPlan::default(); 3];
                plans[0]
                    .priorities
                    .retain(|source| *source != crate::harvest::FeedSource::Sheep);
                plans[0]
                    .priorities
                    .insert(0, crate::harvest::FeedSource::Sheep);
                plans[0].preserve_pairs_first = false;
                feeding
                    .apply_with_plans(
                        Action {
                            space: Space::Hollow,
                            detail: Detail::None,
                        },
                        Some(plans),
                        None,
                        &crate::harvest::SimpleHarvestDetails,
                    )
                    .unwrap();
                assert_eq!(feeding.public.round, 10);
                let owner = &feeding.public.players[0];
                assert_eq!(owner.pet, None);
                assert_eq!(owner.farm[3].stable_animal, Some(Animal::Sheep));
                assert_eq!(owner.farm[3].stable_extra, 0);
                assert_eq!(owner.animal_count(Animal::Sheep), 1);
                assert_eq!(owner.supply.food, food);
                assert_eq!(owner.sheep_gained_excluding_breeding, acquired);
                assert!(owner.sheep_converted_to_food);
                assert_eq!(
                    Game::load_json(&feeding.save_json().unwrap())
                        .unwrap()
                        .public,
                    feeding.public
                );
            } else {
                assert!(direct
                    .apply(Action {
                        space: Space::SheepMarket,
                        detail: Detail::Animals(twice)
                    })
                    .is_err());
                assert_eq!(direct.save_json().unwrap(), before_direct);
            }
            let mut plan = AnimalPlan::discard_all(Animal::Sheep, sheep - 3);
            plan.pet = true;
            plan.to_stables = vec![3, 4];
            round(
                &mut g,
                (
                    Space::FarmExpansion,
                    Detail::Build {
                        rooms: vec![],
                        stables: vec![3, 4],
                    },
                ),
                (Space::SheepMarket, Detail::Animals(plan)),
            );
            assert_eq!(g.public.round, 6);
            let legal = FreeAction::RearrangeAnimals {
                pasture: vec![],
                stables: vec![(3, Animal::Sheep)],
                pet: Some(Animal::Sheep),
                stable_extras: vec![(3, 1)],
                cards: vec![],
            };
            let overflow = FreeAction::RearrangeAnimals {
                pasture: vec![],
                stables: vec![(3, Animal::Sheep)],
                pet: None,
                stable_extras: vec![(3, 2)],
                cards: vec![],
            };
            let duplicate = FreeAction::RearrangeAnimals {
                pasture: vec![],
                stables: vec![(3, Animal::Sheep)],
                pet: Some(Animal::Sheep),
                stable_extras: vec![(3, 1), (3, 1)],
                cards: vec![],
            };
            let missing = FreeAction::RearrangeAnimals {
                pasture: vec![],
                stables: vec![(3, Animal::Sheep)],
                pet: Some(Animal::Sheep),
                stable_extras: vec![(4, 1)],
                cards: vec![],
            };
            let before = g.save_json().unwrap();
            for invalid in [overflow, duplicate, missing] {
                assert!(g.apply_free(0, invalid).is_err());
                assert_eq!(g.save_json().unwrap(), before);
            }
            if !owns_e012 {
                assert!(g.apply_free(0, legal).is_err());
                assert_eq!(g.save_json().unwrap(), before);
                let owner = &g.public.players[0];
                let mut unchanged = owner.clone();
                let illegal_birth = crate::breeding::BreedingPlan {
                    births: vec![crate::breeding::BirthChoice {
                        species: Animal::Sheep,
                        destination: crate::breeding::BirthDestination::Stable(3),
                    }],
                    before_birth: None,
                    e090_plows: 0,
                };
                assert!(illegal_birth.apply(&mut unchanged).is_err());
                assert_eq!(&unchanged, owner);
                continue;
            }
            g.apply_free(0, legal).unwrap();
            let p = &g.public.players[0];
            assert_eq!(p.farm[3].stable_animal, Some(Animal::Sheep));
            assert_eq!(p.farm[3].stable_extra, 1);
            assert_eq!(p.farm[4].stable_animal, None);
            assert_eq!(p.animal_count(Animal::Sheep), 3);
            assert_eq!(g.public.active_player, 0);
            assert_eq!(
                Game::load_json(&g.save_json().unwrap()).unwrap().public,
                g.public
            );
            let mut forged = p.clone();
            forged.farm[3].stable_extra = 2;
            assert!(crate::model::validate_player_state(
                &g.public.work_quota,
                &g.public.workers_placed,
                0,
                &forged
            )
            .is_err());
        }
    }

    #[test]
    fn actual_e012_d167_nonharvest_birth_uses_existing_stable_slot() {
        let set = card_set_for_game(4, true);
        let featured = ["D167", "E012"];
        assert!(featured.iter().all(|id| set.definition(id).is_some()));
        let mut hands = vec![
            featured.map(str::to_owned).to_vec(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                [RoundCard::GrainUtilization, RoundCard::SheepMarket]
                    .into_iter()
                    .all(|card| {
                        g.public.revealed.contains(&card)
                            || g.hidden_round_deck.iter().rev().take(2).any(|c| *c == card)
                    })
                    .then_some(g)
            })
            .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            let round = g.public.round;
            g.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {round} seat {seat} {space:?}: {err}"));
        };
        let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
            work(g, 0, first.0, first.1);
            work(g, 1, Space::Fishing, Detail::None);
            work(g, 2, Space::ClayPit, Detail::None);
            work(g, 3, Space::Copse, Detail::None);
            work(g, 0, second.0, second.1);
            work(g, 1, Space::Grove, Detail::None);
            work(g, 2, Space::Hollow, Detail::None);
            work(g, 3, Space::ReedBank, Detail::None);
        };
        round(
            &mut game,
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D167".into(),
                },
            ),
            (Space::Farmland, Detail::Plow { cell: 2 }),
        );
        round(
            &mut game,
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
        );
        round(
            &mut game,
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![3],
                },
            ),
        );
        round(
            &mut game,
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E012".into(),
                },
            ),
            (Space::DayLaborer, Detail::None),
        );
        assert_eq!(game.public.round, 5);
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep >= 2);
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
        plan.pet = true;
        plan.to_stables = vec![3];
        round(
            &mut game,
            (Space::SheepMarket, Detail::Animals(plan)),
            (Space::DayLaborer, Detail::None),
        );
        assert_eq!(game.public.round, 6);
        let owner = &game.public.players[0];
        assert_eq!(owner.farm[3].stable_animal, Some(Animal::Sheep));
        assert_eq!(owner.farm[3].stable_extra, 1);
        assert_eq!(owner.pet, Some(Animal::Sheep));
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        // A further non-harvest round may not create another when full.
        round(
            &mut game,
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
        );
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }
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
