use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_basic_card_set, CardKind,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Improvement, Pasture, RoundCard, Space};

fn setup_game(target_id: &str, extra_defs: Vec<agricola_re_ai::cards::CardDefinition>) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.extend(extra_defs);
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != target_id);
        for hand in &mut hands {
            hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    if let Some(target_def) = set.definitions.iter().find(|c| c.id == target_id) {
        if target_def.kind == CardKind::Occupation {
            hands[0][0] = target_id.to_string();
        } else {
            hands[0][7] = target_id.to_string();
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn c052_requires_cooking_improvement_and_grants_food_per_new_boar() {
    let c052 = verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C052")
        .unwrap();
    assert_eq!(c052.cost, vec![(Good::Reed, 1)]);
    assert_eq!(c052.points, 1);

    let mut game = setup_game("C052", vec![c052]);
    game.public.players[0].supply.reed = 1;

    // Without a cooking improvement, C052 cannot be played.
    let err = game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C052".into(),
        },
    });
    assert!(err.is_err(), "C052 must require a cooking improvement");

    // Grant Fireplace2 and a pasture holding up to 2 boars.
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: Some(Animal::Boar),
        quantity: 0,
    });

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C052".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Put 2 boars on PigMarket and take them into the pasture -> +2 food.
    if !game.public.revealed.contains(&RoundCard::PigMarket) {
        game.public.revealed.push(RoundCard::PigMarket);
    }
    game.public.animal_accumulations.insert(Space::PigMarket, 2);
    let food_before = game.public.players[0].supply.food;
    let mut plan = AnimalPlan::discard_all(Animal::Boar, 0);
    plan.to_pastures.push((0, 2));
    game.apply(Action {
        space: Space::PigMarket,
        detail: Detail::Animals(plan),
    })
    .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 2);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
}

#[test]
fn c052_grants_zero_food_when_all_boars_discarded() {
    let c052 = verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C052")
        .unwrap();
    let mut game = setup_game("C052", vec![c052]);
    game.public.players[0].supply.reed = 1;
    game.public.players[0]
        .improvements
        .push(Improvement::Hearth4);

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C052".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    if !game.public.revealed.contains(&RoundCard::PigMarket) {
        game.public.revealed.push(RoundCard::PigMarket);
    }
    game.public.animal_accumulations.insert(Space::PigMarket, 2);
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::PigMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Boar, 2)),
    })
    .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
    assert_eq!(game.public.players[0].supply.food, food_before);
}

#[test]
fn d110_fish_farmer_exclusive_fishing_thresholds() {
    let d110 = verified_band_d_cards()
        .into_iter()
        .find(|c| c.id == "D110")
        .unwrap();
    let mut game = setup_game("D110", vec![d110]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D110".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Fishing == 1 -> ReedBank grants +2 food, ClayPit grants 0.
    game.public.accumulations.insert(Space::Fishing, 1);
    let f0 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f0 + 2);

    game.public.workers_placed[0] = 0;
    game.public.active_player = 0;
    game.public.used.clear();
    let f1 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f1);

    // Fishing == 2 -> ClayPit grants +2 food, ReedBank and Forest grant 0.
    game.public.accumulations.insert(Space::Fishing, 2);
    game.public.workers_placed[0] = 0;
    game.public.active_player = 0;
    game.public.used.clear();
    let f2 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f2 + 2);

    game.public.workers_placed[0] = 0;
    game.public.active_player = 0;
    game.public.used.clear();
    let f3 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f3);

    // Fishing == 3 -> Forest grants +2 food, ReedBank grants 0.
    game.public.accumulations.insert(Space::Fishing, 3);
    game.public.workers_placed[0] = 0;
    game.public.active_player = 0;
    game.public.used.clear();
    let f4 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f4 + 2);

    game.public.workers_placed[0] = 0;
    game.public.active_player = 0;
    game.public.used.clear();
    let f5 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, f5);
}
