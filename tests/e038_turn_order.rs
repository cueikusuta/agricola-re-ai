use agricola_re_ai::cards::{can_play, card_set_for_game, CardEffect, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use agricola_re_ai::pending::Transition;

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn rod_collection_scoring_does_not_pause_normal_work_or_use_its_budget() {
    let mut set = card_set_for_game(2, true);
    if let Some(def) = set.definitions.iter_mut().find(|c| c.id == "E038") {
        def.effects
            .retain(|e| !matches!(e, CardEffect::Prerequisite { .. }));
    }
    let mut hands = vec![vec!["E038".to_string()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E038");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 38,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E038".into(),
        },
    })
    .unwrap();
    game.apply(take(Space::Forest)).unwrap();

    let mut unrelated = game.clone();
    assert!(matches!(
        unrelated
            .apply_with_decisions(take(Space::ClayPit))
            .unwrap(),
        Transition::Completed
    ));
    assert!(!unrelated.public.card_uses.contains_key("E038:WorkerPlaced"));
    assert!(unrelated
        .public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get("E038"))
        .is_none());

    let mut headless = game.clone();
    assert!(matches!(
        game.apply_with_decisions(take(Space::Fishing)).unwrap(),
        Transition::Completed
    ));
    headless.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_uses.get("E038:WorkerPlaced"), Some(&1));
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 2);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(game.save_json().unwrap(), headless.save_json().unwrap());
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn rod_collection_saved_wood_must_match_actual_fishing_receipts() {
    let mut set = card_set_for_game(2, true);
    if let Some(def) = set.definitions.iter_mut().find(|c| c.id == "E038") {
        def.effects
            .retain(|e| !matches!(e, CardEffect::Prerequisite { .. }));
    }
    let mut hands = vec![vec!["E038".to_string()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E038");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 38,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E038".into(),
        },
    })
    .unwrap();
    game.apply(take(Space::Forest)).unwrap();
    game.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 2);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().public, game.public);
    for (good, quantity) in [
        (Good::Wood, Some(10)),
        (Good::Wood, Some(1)),
        (Good::Wood, None),
        (Good::Food, Some(1)),
    ] {
        let mut forged = game.clone();
        let reserve = forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut("E038")
            .unwrap();
        if let Some(amount) = quantity {
            reserve.insert(good, amount);
        } else {
            reserve.remove(&good);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E038 wood reserve"), "{error}");
    }
    game = Game::load_json(&save).unwrap();
    game.apply(take(Space::ClayPit)).unwrap();
    game.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 4);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn rod_collection_points_use_the_real_counter_in_game_and_observation() {
    use agricola_re_ai::score::{
        score_with_cards, scoring_input_for_game_player, scoring_input_for_observer,
        scoring_inputs_for_observation, standings_for_game, standings_with_cards,
    };

    let mut set = card_set_for_game(2, true);
    if let Some(def) = set.definitions.iter_mut().find(|c| c.id == "E038") {
        def.effects
            .retain(|e| !matches!(e, CardEffect::Prerequisite { .. }));
    }
    let mut hands = vec![vec!["E038".to_string()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E038");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 38,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E038".into(),
        },
    })
    .unwrap();
    let check = |game: &Game, expected| {
        let before = game.save_json().unwrap();
        let standings = standings_for_game(game).unwrap();
        assert_eq!(standings.scores[0].categories["card_bonus"], expected);
        assert_eq!(standings.scores[1].categories["card_bonus"], 0);
        let input = scoring_input_for_game_player(game, 0).unwrap();
        assert_eq!(score_with_cards(input, &game.card_set), standings.scores[0]);
        for seat in 0..2 {
            let obs = game.observation(seat).unwrap();
            let inputs = scoring_inputs_for_observation(&obs).unwrap();
            assert_eq!(
                standings_with_cards(&inputs, &game.card_set).unwrap(),
                standings
            );
            assert_eq!(
                score_with_cards(scoring_input_for_observer(&obs).unwrap(), &game.card_set),
                standings.scores[seat]
            );
        }
        assert_eq!(game.public.players[0].bonus_points, 0);
        let restored = Game::load_json(&before).unwrap();
        assert_eq!(standings_for_game(&restored).unwrap(), standings);
        assert_eq!(game.save_json().unwrap(), before);
    };
    check(&game, 0);
    game.apply(take(Space::Forest)).unwrap();
    game.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 2);
    check(&game, 1);
    game.apply(take(Space::ClayPit)).unwrap();
    // The advisory evaluator must preserve existing card points on unrelated
    // work, and project a genuine E038 receipt on Fishing exactly once.
    let obs = game.observation(0).unwrap();
    let before_value = agricola_re_ai::evaluation::evaluate_player(
        &game.public.players[0],
        game.public.round,
    )
    .total();
    for space in [Space::Forest, Space::Fishing] {
        let mut actual = game.clone();
        actual.apply(take(space)).unwrap();
        let after_value = agricola_re_ai::evaluation::evaluate_player(
            &actual.public.players[0],
            game.public.round,
        )
        .total();
        let points = standings_for_game(&actual).unwrap().scores[0].categories["card_bonus"];
        let projected = agricola_re_ai::evaluation::action_value(&obs, space).unwrap();
        let expected = after_value - before_value + 3.0 * f64::from(points - 1);
        assert!((projected - expected).abs() < 1e-9, "{space:?}");
    }
    game.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 4);
    check(&game, 2);
    // Continue ordinary rounds through the third, fourth and fifth receipts
    // so every printed excluded ordinal (1, 4, 7, 10) is observed.
    for (wood, points) in [(6, 4), (8, 5), (10, 6)] {
        game.apply(take(Space::Forest)).unwrap();
        game.apply(take(Space::ClayPit)).unwrap();
        game.apply(take(Space::DayLaborer)).unwrap();
        game.apply(take(Space::Fishing)).unwrap();
        assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], wood);
        check(&game, points);
    }
}


#[test]
fn e038_requires_three_occupations() {
    let set = card_set_for_game(2, true);
    let card = set.definition("E038").expect("E038 in the 2p card set");
    let mut player = Player::new(0, 0);
    assert!(!can_play(&set, card, &player, 1, 0));
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .take(3)
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(occupations.len(), 3);
    player.played_cards.push(occupations[0].clone());
    player.played_cards.push(occupations[1].clone());
    assert!(!can_play(&set, card, &player, 1, 0));
    player.played_cards.push(occupations[2].clone());
    assert!(can_play(&set, card, &player, 1, 0));
}
