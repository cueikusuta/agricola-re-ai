use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, FreeAction};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn with_whale_oil() -> Game {
    let cards = card_set_for_game(2, true);
    let mut hands = vec![
        vec!["E051".to_owned(), "B121".to_owned(), "B107".to_owned()],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "E051" | "B121" | "B107"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat != 0 {
                        7
                    } else if kind == CardKind::MinorImprovement {
                        6
                    } else {
                        5
                    })
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 51,
            additional_action_space_enabled: true,
        },
        cards,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn whale_oil_has_the_printed_wood_cost() {
    let set = card_set_for_game(2, true);
    assert_eq!(set.definition("E051").unwrap().cost, vec![(Good::Wood, 1)]);
}

#[test]
fn whale_oil_pays_exactly_one_wood_on_purchase() {
    let mut g = with_whale_oil();
    let buy = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E051".to_owned(),
        },
    };
    let before = g.save_json().unwrap();
    assert!(g.apply(buy.clone()).is_err());
    assert_eq!(g.save_json().unwrap(), before);
    g.apply(take(Space::Forest)).unwrap();
    g.apply(take(Space::ClayPit)).unwrap();
    let wood = g.public.players[0].supply.wood;
    g.apply(buy).unwrap();
    assert_eq!(g.public.players[0].supply.wood, wood - 1);
    let bought = g.save_json().unwrap();
    assert_eq!(
        Game::load_json(&bought).unwrap().save_json().unwrap(),
        bought
    );
}

#[test]
fn fishing_food_is_copied_before_each_occupation_payment() {
    let mut game = with_whale_oil();
    game.apply(take(Space::Forest)).unwrap();
    game.apply(take(Space::ClayPit)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E051".into(),
        },
    })
    .unwrap();
    game.apply(take(Space::ReedBank)).unwrap();

    game.apply(take(Space::Fishing)).unwrap();
    game.apply(take(Space::Forest)).unwrap();
    let first_food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B121".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, first_food + 1);
    assert_eq!(game.public.card_accumulations[&0]["E051"][&Good::Food], 1);
    assert!(!game.public.card_accumulations.contains_key(&1));

    game.apply(take(Space::ReedBank)).unwrap();
    let quantity = game.public.players[0].supply.food;
    game.apply_free(
        0,
        FreeAction::DiscardGood {
            good: Good::Food,
            quantity,
        },
    )
    .unwrap();
    assert_ne!(quantity, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert!(game.available_spaces().contains(&Space::Lessons));
    assert!(game
        .detail_hints(Space::Lessons)
        .occupations
        .iter()
        .any(|c| c == "B107"));
    {
        use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy};
        let obs = game.observation(0).unwrap();
        assert!(matches!(
            CardChoiceDetails.produce(&obs, Space::Lessons),
            Some(Action {
                detail: Detail::PlayOccupation { .. },
                ..
            })
        ));
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B107".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "the copied food pays the 1-food fee"
    );
    assert_eq!(game.public.card_accumulations[&0]["E051"][&Good::Food], 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn whale_oil_saved_counter_must_match_the_logged_fishing_receipt() {
    let mut game = with_whale_oil();
    game.apply(take(Space::Forest)).unwrap();
    game.apply(take(Space::ClayPit)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E051".into(),
        },
    })
    .unwrap();
    game.apply(take(Space::ReedBank)).unwrap();
    game.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_accumulations[&0]["E051"][&Good::Food], 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
    for (good, quantity) in [
        (Good::Food, Some(5)),
        (Good::Food, None),
        (Good::Wood, Some(1)),
    ] {
        let mut forged = game.clone();
        let reserve = forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut("E051")
            .unwrap();
        if let Some(amount) = quantity {
            reserve.insert(good, amount);
        } else {
            reserve.remove(&good);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E051 food reserve"), "{error}");
    }

    game = Game::load_json(&saved).unwrap();
    game.apply(take(Space::Forest)).unwrap();
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B121".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food_before + 1);
    assert_eq!(game.public.card_accumulations[&0]["E051"][&Good::Food], 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}
