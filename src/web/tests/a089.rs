use super::*;

#[test]
fn a089_web_lessons_and_round_start_stable_keep_choices_on_save_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    // A089 joined the default pool via per_card/a089.rs (Issue #3374);
    // cluster_two_cards() now re-exports that same single definition.
    assert!(set.definition("A089").is_some());
    let mut hands = vec![vec!["A089".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A089");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut session = Session::new(config.clone()).unwrap();
    session.game =
        Game::with_cards_and_hands_with_start_player(config, set.clone(), hands.clone(), 1)
            .unwrap();
    session
        .game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(session.game.public.active_player, 0);
    assert_eq!(session.view()["a089_free_stables"], 4);
    let opening = session.export_save().unwrap();
    let lesson = |rounds| {
        json!({"space":Space::Lessons,"detail":
        Detail::PlayOccupationWithRoundSpaces {card_id:"A089".into(),rounds}})
    };
    for illegal in [vec![4, 4], vec![4, 6], vec![4, 15]] {
        assert!(session.play(&lesson(illegal)).is_err());
        assert_eq!(session.export_save().unwrap(), opening);
    }
    let mut skip = session.clone();
    skip.play(&lesson(vec![])).unwrap();
    assert!(skip.game.public.players[0]
        .round_space_deliveries
        .is_empty());
    session.play(&lesson(vec![4, 10])).unwrap();
    assert_eq!(session.game.public.players[0].stables_committed(), 2);
    assert_eq!(session.view()["a089_free_stables"], 2);

    // Start player is seat 1; complete real ordinary rounds, then use
    // Session for the placement that must preserve R4's human offer.
    let legal_work = |game: &Game| {
        [
            Space::ReedBank,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::DayLaborer,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| game.legal_spaces().contains(space))
        .unwrap()
    };
    while session.game.public.round < 3 {
        let space = legal_work(&session.game);
        session
            .game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert_eq!(session.game.public.active_player, 1);
    for _ in 0..3 {
        let space = legal_work(&session.game);
        session
            .game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert_eq!(session.game.public.active_player, 0);
    let space = legal_work(&session.game);
    session
        .play(&json!({"space":space,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(session.game.public.round, 4);
    assert_eq!(offer["type"], "d091_stable");
    assert_eq!(offer["stables"][0]["card_id"], "A089");
    let id = offer["decision_id"].as_u64().unwrap();
    let entry = offer["stables"][0]["entry"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let cell = offer["stables"][0]["cells"][0].as_u64().unwrap() as usize;
    let answer = |id, cell: Option<usize>| {
        json!({
            "decision_id":id,"d091_stable_entry":entry,"d091_stable_cell":cell
        })
    };
    for invalid in [answer(id + 1, Some(cell)), answer(id, Some(99))] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.export_save().unwrap(), saved);
    }
    for accept in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(branch.view()["decision"], offer);
        let wood = branch.game.public.players[0].supply.wood;
        branch
            .resolve_decision(&answer(id, accept.then_some(cell)))
            .unwrap();
        let player = &branch.game.public.players[0];
        assert_eq!(player.farm[cell].stable, accept);
        assert_eq!(player.supply.wood, wood);
        assert!(!player.round_space_deliveries.contains_key(&4));
        assert_eq!(player.round_space_deliveries[&10][0].card_id, "A089");
        assert_eq!(player.stables_committed(), 1 + usize::from(accept));
        assert!(branch
            .game
            .public
            .used_by_player
            .first()
            .is_none_or(|spaces| spaces.is_empty()));
        let state = branch.game.public.clone();
        let result = branch.export_save().unwrap();
        branch.import_save(&result).unwrap();
        assert_eq!(branch.game.public, state);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(1),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, state);
    }
}
