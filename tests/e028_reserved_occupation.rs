use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn e028_r4(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("E028").is_none());
    set.definitions.push(CardDefinition {
        id: "E028".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(agricola_re_ai::model::Good::Wood, 1)],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![3]),
            payloads: vec![RoundSpacePayload::Marker],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![agricola_re_ai::model::RoundSpaceGrantedAction::FreeOccupation],
            }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("E028".into());
    hands[0].push("E139".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E028" && card.id != "E139");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    for _ in 1..players {
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|x| game.legal_spaces().contains(x))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E028".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [4]
    );
    while !(game.public.round == 3
        && game.public.workers_placed.iter().sum::<u8>() == 2 * players as u8 - 1)
    {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap();
    let Transition::Paused(p) = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("missing paid E028 reservation")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("wrong pending")
    };
    assert_eq!(*round, 4);
    assert_eq!(entries[0].card_id, "E028");
    game
}

#[test]
fn e028_owner_selects_a_free_occupation_or_declines_after_reopening() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = e028_r4(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut paused = session.export_save().unwrap();
        paused["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&paused).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e028_free_occupation");
        let id = offer["decision_id"].as_u64().unwrap();
        let options = offer["cards"].as_array().unwrap();
        assert!(!options.is_empty());
        assert!(options.iter().all(|value| {
            let id = value.as_str().unwrap();
            game.cards.hands[0].iter().any(|card| card == id)
                && game.card_set.definition(id).unwrap().kind == CardKind::Occupation
        }));
        let chosen = options[0].as_str().unwrap();
        for card in [None, Some(chosen)] {
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&paused).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            let before = restored.export_save().unwrap();
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"e028_card":"E028"}))
                .is_err());
            assert!(restored
                .resolve_decision(&json!({"decision_id":id+1,"e028_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), before);
            restored
                .resolve_decision(&json!({"decision_id":id,"e028_card":card}))
                .unwrap();
            let saved = restored.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(result.public.round, 4);
            assert_eq!(
                result.public.players[0].supply.food,
                game.public.players[0].supply.food
            );
            assert_eq!(
                result.public.players[0]
                    .played_cards
                    .iter()
                    .any(|entry| entry == chosen),
                card.is_some()
            );
            assert_eq!(result.public.workers_placed[0], 0);
            assert!(!result.public.players[0]
                .round_space_deliveries
                .contains_key(&4));
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"e028_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
        }
    }
}

#[test]
fn e028_lets_the_owner_choose_a_legal_e139_round_and_replay() {
    use agricola_re_ai::model::Good;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = e028_r4(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e028_free_occupation");
        assert!(!offer["cards"].as_array().unwrap().contains(&json!("E139")));
        let rounds: Vec<_> = offer["round_choices"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|choice| choice["card_id"] == "E139")
            .map(|choice| choice["rounds"][0].as_u64().unwrap())
            .collect();
        assert_eq!(rounds, (5..=14).collect::<Vec<_>>());
        let id = offer["decision_id"].clone();
        let before = session.export_save().unwrap();
        for bad in [
            json!({"decision_id":id,"e028_card":"E139"}),
            json!({"decision_id":id,"e028_card":"E139","e028_rounds":[4]}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.export_save().unwrap(), before);
        }
        session
            .resolve_decision(&json!({"decision_id":id,"e028_card":"E139","e028_rounds":[7]}))
            .unwrap();
        let save = session.export_save().unwrap();
        let result = Game::load_json(&save["game"].to_string()).unwrap();
        let owner = &result.public.players[0];
        assert_eq!(owner.supply.food, game.public.players[0].supply.food);
        assert!(owner.played_cards.iter().any(|card| card == "E139"));
        assert_eq!(
            owner.round_space_deliveries[&7][0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 3
            }
        );
    }
}
