use super::*;

#[test]
fn a131_real_web_free_occupation_choice_and_decline() {
    use crate::cards::{can_play_in_context, card_set_for_game, CardKind, CardPlayContext};
    let set = card_set_for_game(3, true);
    let mut hand0: Vec<String> = vec!["A131".to_owned()];
    for card in &set.definitions {
        if card.kind == CardKind::MinorImprovement && hand0.len() < 8 && card.id != "A131" {
            hand0.push(card.id.clone());
        }
    }
    for card in &set.definitions {
        if card.kind == CardKind::Occupation && hand0.len() < 14 && card.id != "A131" {
            hand0.push(card.id.clone());
        }
    }
    let mut hand1: Vec<String> = Vec::new();
    for card in &set.definitions {
        if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
            hand1.push(card.id.clone());
        }
    }
    for card in &set.definitions {
        if card.kind == CardKind::MinorImprovement && hand1.len() < 14 && !hand0.contains(&card.id)
        {
            hand1.push(card.id.clone());
        }
    }
    let mut hand2: Vec<String> = Vec::new();
    for card in &set.definitions {
        if card.kind == CardKind::Occupation
            && hand2.len() < 7
            && !hand0.contains(&card.id)
            && !hand1.contains(&card.id)
        {
            hand2.push(card.id.clone());
        }
    }
    for card in &set.definitions {
        if card.kind == CardKind::MinorImprovement
            && hand2.len() < 14
            && !hand0.contains(&card.id)
            && !hand1.contains(&card.id)
        {
            hand2.push(card.id.clone());
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1, hand2],
        0,
    )
    .expect("A131 web game setup");
    game.public.players[0]
        .supply
        .set(crate::model::Good::Wood, 4);
    game.public.players[0]
        .supply
        .set(crate::model::Good::Stone, 4);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,"detail":{"PlayOccupation":{"card_id":"A131"}}}))
        .unwrap();
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A131"));
    assert_eq!(
        session.game.public.active_player, 0,
        "turn returns to the owner after CPU seats move"
    );
    let food_before = session.game.public.players[0].supply.food;
    session.play(&json!({"space":Space::MajorImprovement,"detail":{"Buy":{"improvement":crate::model::Improvement::Joinery,"instant_bake":0}}})).unwrap();
    assert!(session.game.public.players[0]
        .improvements
        .contains(&crate::model::Improvement::Joinery));
    assert_eq!(session.game.pending().unwrap().player, 0);
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "a131_free_occupation");
    assert_eq!(view["plays_remaining"], 2);
    let options = view["options"].as_array().unwrap();
    assert!(
        !options.is_empty(),
        "at least one playable occupation is offered"
    );
    for opt in options {
        let cid = opt["card_id"].as_str().unwrap();
        let card = session.game.card_set.definition(cid).unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(
            can_play_in_context(
                &session.game.card_set,
                card,
                &session.game.public.players[0],
                CardPlayContext::with_worker_spaces(
                    session.game.public.round,
                    Some(&session.game.public.used)
                ),
                0
            ) || crate::cards::can_play_in_context(
                &session.game.card_set,
                card,
                &session.game.public.players[0],
                CardPlayContext::with_worker_spaces(
                    session.game.public.round,
                    Some(&session.game.public.used)
                ),
                0
            )
        );
    }
    let first_card = options[0]["card_id"].as_str().unwrap().to_owned();
    let id = view["decision_id"].as_u64().unwrap();
    let played_before = session.game.public.players[0].played_cards.len();
    let hand_before = session.game.cards.hands[0].len();
    for invalid in [
        json!({"decision_id":id+1,"choice_index":0}),
        json!({"decision_id":id,"choice_index":999}),
        json!({"decision_id":id,"choice_index":0,"card_id":first_card}),
        json!({"decision_id":id,"cancel":true}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(
            session.game.public.players[0].played_cards.len(),
            played_before
        );
        assert_eq!(session.game.cards.hands[0].len(), hand_before);
    }
    session
        .resolve_decision(&json!({"decision_id":id,"choice_index":0}))
        .unwrap();
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|x| x == &first_card));
    assert_eq!(
        session.game.public.players[0].supply.food, food_before,
        "free play pays no occupation cost"
    );
    assert_eq!(session.game.cards.hands[0].len(), hand_before - 1);
    let view2 = session.view()["decision"].clone();
    assert_eq!(view2["type"], "a131_free_occupation");
    assert_eq!(view2["plays_remaining"], 1);
    assert_eq!(
        session.game.pending().unwrap().player,
        0,
        "second offer belongs to the owner seat"
    );
    let id2 = view2["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id2,"choice_index":null}))
        .unwrap();
    assert!(session.game.pending().is_none(), "decline closes the grant");
}

#[test]
fn a131_real_paid_joinery_last_r4_worker_keeps_choices_before_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(4, true);
    let mut hands = vec![
        vec!["A131".to_owned(), "C138".to_owned(), "C152".to_owned()],
        vec![],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let reserved = ["A131", "C138", "C152"];
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                4
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 131,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [Space::ClayPit, Space::ReedBank, Space::Fishing]
            .into_iter()
            .enumerate()
        {
            super::a129_use_space(&mut game, seat + 1, space, Detail::None);
        }
        let (space, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A131".into(),
                },
            ),
            2 | 3 => (Space::ResourceMarket, Detail::None),
            _ => (Space::DayLaborer, Detail::None),
        };
        super::a129_use_space(&mut game, 0, space, detail);
        for (seat, space) in [Space::Hollow, Space::GrainSeeds, Space::TravelingPlayers]
            .into_iter()
            .enumerate()
        {
            super::a129_use_space(&mut game, seat + 1, space, Detail::None);
        }
        if round < 4 {
            super::a129_use_space(
                &mut game,
                0,
                if round == 1 {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            );
        }
    }
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    assert!(before.wood >= 2 && before.stone >= 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.play(&json!({"space":Space::MajorImprovement,"detail":{"Buy":{"improvement":crate::model::Improvement::Joinery,"instant_bake":0}}})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a131_free_occupation");
    assert_eq!(offer["plays_remaining"], 2);
    let id = offer["decision_id"].as_u64().unwrap();
    let selected = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|o| o["card_id"] == "C138")
        .unwrap();
    let initial_save = session.game.save_json().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"choice_index":999}))
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), initial_save);
    assert_eq!(session.view()["decision"], offer);
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice_index":accept.then_some(selected)}))
            .unwrap();
        if accept {
            let second = branch.view()["decision"].clone();
            assert_eq!(second["type"], "a131_free_occupation");
            assert_eq!(second["plays_remaining"], 1);
            branch
                .resolve_decision(&json!({"decision_id":second["decision_id"],"choice_index":null}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding after A131");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        let owner = &preview.players[0];
        assert_eq!(owner.supply.food, before.food);
        assert_eq!(owner.supply.wood, before.wood - 2);
        assert_eq!(owner.supply.stone, before.stone - 2);
        assert!(owner
            .improvements
            .contains(&crate::model::Improvement::Joinery));
        assert_eq!(owner.played_cards.iter().any(|card| card == "C138"), accept);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let projected = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}
