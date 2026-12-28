use super::*;

#[test]
fn e090_real_web_harvest_can_accept_or_decline_optional_plow_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "E090");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3735,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E090".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10, 11],
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 5);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    placement.to_stables = vec![9, 10];
    work(&mut game, Space::SheepMarket, Detail::Animals(placement));
    for space in [Space::Forest, Space::DayLaborer, Space::ClayPit] {
        work(&mut game, space, Detail::None);
    }
    for _ in 6..=7 {
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
        ] {
            work(&mut game, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 8);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![12],
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    let mut session = None;
    let mut boars_acquired = false;
    for round in 9..=11 {
        assert_eq!(game.public.round, round);
        let count = game
            .public
            .animal_accumulations
            .get(&Space::PigMarket)
            .copied()
            .unwrap_or(0);
        let acquire_boars = !boars_acquired && count >= 2;
        if acquire_boars {
            let mut placement = AnimalPlan::discard_all(Animal::Boar, count - 2);
            placement.to_stables = vec![12];
            placement.pet = true;
            work(&mut game, Space::PigMarket, Detail::Animals(placement));
            boars_acquired = true;
        } else {
            work(&mut game, Space::DayLaborer, Detail::None);
        }
        work(&mut game, Space::Forest, Detail::None);
        work(
            &mut game,
            if acquire_boars {
                Space::DayLaborer
            } else {
                Space::Fishing
            },
            Detail::None,
        );
        let last = Action {
            space: Space::ClayPit,
            detail: Detail::None,
        };
        if boars_acquired && [9, 11].contains(&round) {
            let mut web = Session::new(game.config.clone()).unwrap();
            web.game = game;
            assert!(web.try_cpu_candidate(&last));
            session = Some(web);
            break;
        }
        if round == 9 {
            // If wild boar was revealed in round 9, reserve the real empty
            // fourth stable and pet for the two boar bought in round 10.
            let mut plans: Vec<_> = game
                .public
                .players
                .iter()
                .map(BreedingPlan::simple)
                .collect();
            for birth in &mut plans[0].births {
                birth.destination = crate::breeding::BirthDestination::Discard;
            }
            game.apply_with_plans(last, None, Some(plans), &SimpleHarvestDetails)
                .unwrap();
        } else {
            game.apply(last).unwrap();
        }
    }
    let mut session = session.expect("actual two-species harvest follows market acquisition");
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    assert_eq!(
        session.view()["breeding_hints"]["e090_plow_available"],
        true
    );
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("actual ordinary manual breeding");
    };
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let p = &preview.players[0];
    assert!(p.animal_count(Animal::Sheep) >= 2);
    assert!(p.animal_count(Animal::Boar) >= 2);
    let mut choice = BreedingPlan::simple(p);
    assert_eq!(choice.births.len(), 2);
    let mut poor = p.clone();
    poor.supply.set(Good::Food, 0);
    assert!(web_breeding_hints(&poor)["e090_plow_available"].is_null());
    let mut no_owner = p.clone();
    no_owner.played_cards.retain(|id| id != "E090");
    assert!(web_breeding_hints(&no_owner)["e090_plow_available"].is_null());

    let mut declined = session.clone();
    declined.harvest(&json!({"breeding": choice})).unwrap();
    let before = session.view();
    choice.e090_plows = 2;
    assert!(session.harvest(&json!({"breeding": choice})).is_err());
    assert_eq!(session.view(), before);
    choice.e090_plows = 1;
    session.harvest(&json!({"breeding": choice})).unwrap();
    let accepted = &session.game.public.players[0];
    let declined = &declined.game.public.players[0];
    assert_eq!(accepted.supply.food + 1, declined.supply.food);
    assert_eq!(
        accepted
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
            .count(),
        declined
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
            .count()
            + 1
    );
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.public, session.game.public);
}
