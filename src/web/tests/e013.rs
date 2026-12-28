use super::*;

#[test]
fn e013_web_renovation_order_and_optional_b016_survive_ordinary_save_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundCard};

    let cards = card_set_for_game(4, true);
    let ids = ["D081", "B016", "E013", "D111", "B055", "C106"];
    let mut hands = vec![
        ids.map(str::to_owned).to_vec(),
        vec!["D163".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "D163"
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 3,
                (0, CardKind::Occupation) => 5,
                (1, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                .then_some(game)
        })
        .unwrap();
    let other_spaces = [
        Space::ClayPit,
        Space::Fishing,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
        Space::DayLaborer,
    ];
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        let (first, detail) = match round {
            1 => (Space::Forest, Detail::None),
            2 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D111".into(),
                },
            ),
            _ => (Space::ResourceMarket, Detail::None),
        };
        work(&mut game, 0, first, detail);
        for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
            if round == 1 && seat == 0 {
                work(
                    &mut game,
                    1,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D163".into(),
                    },
                );
            } else {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        if round == 4 {
            work(&mut game, 0, Space::Hollow, Detail::None);
        } else {
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: ids[usize::from(round) - 1].into(),
                },
            );
        }
        for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.clay, 8);
    assert_eq!(game.public.players[0].supply.stone, 1);
    let free = FreeAction::CardAnytime {
        card_id: "E013".into(),
        effect_index: 0,
        payload: crate::engine::AnytimePayload::Simple,
    };
    assert!(!game.legal_anytime_actions(0).contains(&free));
    assert!(game.validate_free(0, &free).is_err());
    work(&mut game, 0, Space::ResourceMarket, Detail::None);
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.stone, 3,
        "D081 rewarded the ordinary first renovation"
    );
    // Spend the food from round 5's Resource Market on a second occupation.
    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C106".into(),
        },
    );
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B055".into(),
        },
    );
    let stock = |game: &Game| game.public.card_accumulations[&0]["B055"][&crate::model::Good::Food];
    assert_eq!(stock(&game), 3);
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 7);
    work(&mut game, 0, Space::Forest, Detail::None);
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        stock(&game),
        2,
        "Forest consumes one of the three B055 food"
    );
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    assert_eq!(before.players[0].supply.stone, 3, "B055 costs no stone");
    assert_eq!(
        before.players[1].supply.stone, 2,
        "D163 did not react to the first clay renovation"
    );
    assert_eq!(
        session.view()["free_action_hints"]["e013_renovation"],
        json!(free)
    );
    session.free(&json!({"action":free})).unwrap();
    let choice = session.view()["decision"].clone();
    assert_eq!(choice["type"], "e013_trigger_order");
    assert_eq!(
        session.game.public.players[1].supply.stone, 3,
        "D163 gets exactly one before the owner's prompt"
    );
    assert_eq!(session.game.public.players[0].house, House::Stone);
    assert_eq!(
        session.game.public.players[0].supply.stone,
        before.players[0].supply.stone - 2
    );
    assert_eq!(
        session.game.public.players[0].supply.reed,
        before.players[0].supply.reed
    );
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.used, before.used);
    let saved = session.export_save().unwrap();
    let order_id = choice["decision_id"].as_u64().unwrap();
    let options = choice["cards"].as_array().unwrap();
    assert_eq!(options.len(), 4);
    let b016 = options.iter().position(|id| id == "B016").unwrap();
    let d081 = options.iter().position(|id| id == "D081").unwrap();
    let d111 = options.iter().position(|id| id == "D111").unwrap();
    let b055 = options.iter().position(|id| id == "B055").unwrap();
    let deliveries = |game: &Game, round| {
        game.public.players[0]
            .round_space_deliveries
            .get(&round)
            .map_or(0, |items| {
                items.iter().filter(|item| item.card_id == "D111").count()
            })
    };
    for target in 8..=11 {
        assert_eq!(
            deliveries(&session.game, target),
            1,
            "first renovation's delivery"
        );
    }
    assert_eq!(deliveries(&session.game, 13), 0);
    for (order, place) in [
        (vec![b016, d081, d111, b055], true),
        (vec![b055, d111, d081, b016], false),
    ] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(branch.view()["decision"], choice);
        assert!(branch
            .resolve_decision(&json!({"decision_id":order_id,"order":[b016,b016,d111,b055]}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), saved);
        let stable_first = order[0] == b016;
        branch
            .resolve_decision(&json!({"decision_id":order_id,"order":order}))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before.players[0].supply.stone - 2 + u32::from(!stable_first)
        );
        assert_eq!(
            deliveries(&branch.game, 8),
            if stable_first { 1 } else { 2 }
        );
        assert_eq!(
            deliveries(&branch.game, 13),
            if stable_first { 0 } else { 1 }
        );
        assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
        let cell = stable["cells"][0].as_u64().unwrap();
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], stable);
        assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
        assert_eq!(branch.game.public.players[1].supply.stone, 3);
        assert_eq!(
            deliveries(&branch.game, 8),
            if stable_first { 1 } else { 2 }
        );
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":place.then_some(cell),
            }))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].farm[cell as usize].stable,
            place
        );
        assert_eq!(
            branch.game.public.players[0].supply.wood,
            before.players[0].supply.wood
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before.players[0].supply.stone - 1
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[1].supply.stone, 3,
            "resume cannot reward D163 again"
        );
        for target in 8..=11 {
            assert_eq!(
                deliveries(&branch.game, target),
                2,
                "one delivery per renovation"
            );
        }
        assert_eq!(deliveries(&branch.game, 12), 1);
        assert_eq!(deliveries(&branch.game, 13), 1);
        assert_eq!(stock(&branch.game), 3, "B055 restocks in either order");
        assert!(!branch.game.legal_anytime_actions(0).contains(&free));
        let settled = branch.export_save().unwrap();
        branch.import_save(&settled).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}
