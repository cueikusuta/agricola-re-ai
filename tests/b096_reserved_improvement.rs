use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn b096_r3(players: usize, seed: u64) -> Game {
    let mut game = setup(players, seed, false);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B096".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [3, 5]
    );
    while game.public.round < 2
        || game.public.workers_placed.iter().sum::<u8>() < 2 * players as u8 - 1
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
            Space::MeetingPlace,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("filler");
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
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 3);
    assert_eq!(entries[0].card_id, "B096");
    assert_eq!(entries.len(), 1);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

fn setup(players: usize, seed: u64, mixed: bool) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("B096").is_none());
    set.definitions.push(CardDefinition {
        id: "B096".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextOdd { count: 2 },
            payloads: vec![
                RoundSpacePayload::Good {
                    good: agricola_re_ai::model::Good::Wood,
                    amount: 1,
                },
                RoundSpacePayload::Good {
                    good: agricola_re_ai::model::Good::Wood,
                    amount: 1,
                },
            ],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![agricola_re_ai::model::RoundSpaceGrantedAction::MinorImprovement],
            }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B096".into());
    hands[0].push("B062".into());
    if mixed {
        for id in ["A064", "C044", "E018", "D100", "E107", "E117", "D109"] {
            hands[0].push(id.into());
        }
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "B096"
                && card.id != "B062"
                && (!mixed
                    || !["A064", "C044", "E018", "D100", "E107", "E117", "D109"]
                        .contains(&card.id.as_str()))
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(
                        7 - if seat == 0 && mixed {
                            if kind == CardKind::Occupation {
                                5
                            } else {
                                4
                            }
                        } else {
                            usize::from(seat == 0)
                        },
                    )
                    .map(|card| card.id.clone()),
            );
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(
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
    game
}

#[test]
fn owner_uses_reserved_wood_to_buy_or_declines_after_reopening() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = b096_r3(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b096_minor_improvement");
        assert!(offer["cards"].as_array().unwrap().contains(&json!("B062")));
        let id = offer["decision_id"].as_u64().unwrap();
        for card in [None, Some("B062")] {
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&wrapper).unwrap();
            let before = restored.export_save().unwrap();
            assert_eq!(restored.view()["decision"], offer);
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":"B096"}))
                .is_err());
            assert!(restored
                .resolve_decision(&json!({"decision_id":id+1,"b096_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), before);
            restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":card}))
                .unwrap();
            let saved = restored.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            let owner = &result.public.players[0];
            assert_eq!(
                owner.supply.wood,
                game.public.players[0].supply.wood + 1 - u32::from(card.is_some())
            );
            assert_eq!(
                owner.played_cards.iter().any(|id| id == "B062"),
                card.is_some()
            );
            assert!(!owner.round_space_deliveries.contains_key(&3));
            assert!(owner.round_space_deliveries.contains_key(&5));
            assert_eq!(result.public.workers_placed[0], 0);
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
        }
    }
}

#[test]
fn web_b096_can_pay_for_a064_then_answer_e018() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let mut game = setup(3, 23, true);
    loop {
        let round = game.public.round;
        let owner = game.public.active_player == 0;
        let first = game.public.workers_placed[0] == 0;
        if round == 6 && owner && !first {
            let wood = game.public.players[0].supply.wood;
            if wood > 0 {
                game.apply_free(
                    0,
                    agricola_re_ai::engine::FreeAction::DiscardGood {
                        good: agricola_re_ai::model::Good::Wood,
                        quantity: wood,
                    },
                )
                .unwrap();
            }
        }

        let (space, detail) = if owner {
            let occupation = match round {
                1 => "D100",
                2 => "E107",
                3 => "E117",
                4 => "D109",
                _ => "B096",
            };
            match (round, first) {
                (1..=4, true) | (6, true) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: occupation.into(),
                    },
                ),
                (1, false) | (3, false) | (5, true) | (6, false) => {
                    (Space::DayLaborer, Detail::None)
                }
                (2, false) => (Space::ReedBank, Detail::None),
                (4, false) => (Space::ClayPit, Detail::None),
                (5, false) => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "E018".into(),
                    },
                ),
                _ => panic!("unexpected owner work"),
            }
        } else {
            let space = [
                Space::Fishing,
                Space::Forest,
                Space::GrainSeeds,
                Space::Grove,
                Space::Copse,
                Space::TravelingPlayers,
                Space::ReedBank,
            ]
            .into_iter()
            .find(|space| game.legal_spaces().contains(space))
            .unwrap();
            (space, Detail::None)
        };
        if round == 6 && game.public.workers_placed.iter().sum::<u8>() == 5 {
            let transition = game.apply_with_decisions(Action { space, detail }).unwrap();
            assert!(matches!(transition, Transition::Paused(_)));
            break;
        }
        game.apply(Action { space, detail }).unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b096_minor_improvement");
    assert_eq!(offer["payments"]["A064"], json!([0]));
    assert_eq!(offer["payments"]["C044"], json!([1]));
    let mut coop = session.clone();
    coop.resolve_decision(&json!({
        "decision_id":offer["decision_id"], "b096_card":"C044", "b096_payment":1
    }))
    .unwrap();
    let coop_child = coop.view()["decision"].clone();
    assert_eq!(coop_child["source_card"], "E018");
    coop.resolve_decision(
        &json!({"decision_id":coop_child["decision_id"],"paid_plow":true,"cell":null}),
    )
    .unwrap();
    let coop_save = coop.export_save().unwrap();
    let coop_game = Game::load_json(&coop_save["game"].to_string()).unwrap();
    assert!(coop_game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C044"));
    assert_eq!(
        coop_game.public.players[0].supply.clay + 2,
        game.public.players[0].supply.clay
    );
    assert_eq!(
        coop_game.public.players[0].supply.reed + 1,
        game.public.players[0].supply.reed
    );
    let before = session.export_save().unwrap();
    assert!(session
        .resolve_decision(
            &json!({"decision_id":offer["decision_id"],"b096_card":"A064","b096_payment":1})
        )
        .is_err());
    assert_eq!(session.export_save().unwrap(), before);
    session
        .resolve_decision(
            &json!({"decision_id":offer["decision_id"],"b096_card":"A064","b096_payment":0}),
        )
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["source_card"], "E018");
    assert_eq!(child["food_cost"], 1);
    // Preserve the established E018 safeguard: the Web session does not
    // export an intermediate staged plow, only its final canonical answer.
    assert!(session.export_save().is_err());
    for pay in [false, true] {
        let mut branch = session.clone();
        let prompt = branch.view()["decision"].clone();
        assert_eq!(prompt["source_card"], "E018");
        let cell = if pay {
            prompt["valid_sites"][0].clone()
        } else {
            serde_json::Value::Null
        };
        branch
            .resolve_decision(&json!({
                "decision_id": prompt["decision_id"],
                "paid_plow": true,
                "cell": cell,
            }))
            .unwrap();
        let after = branch.export_save().unwrap();
        let replayed = Game::load_json(&after["game"].to_string()).unwrap();
        let owner = &replayed.public.players[0];
        assert_eq!(owner.supply.clay + 4, game.public.players[0].supply.clay);
        assert_eq!(owner.supply.wood, game.public.players[0].supply.wood); // delivered wood paid the price
        assert!(owner.played_cards.iter().any(|id| id == "A064"));
        assert_eq!(replayed.public.workers_placed, game.public.workers_placed);
        assert_eq!(
            owner.fields(),
            game.public.players[0].fields() + usize::from(pay)
        );
        assert_eq!(
            owner.supply.food + u32::from(pay),
            game.public.players[0].supply.food
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&replayed.save_json().unwrap()).unwrap(),
            after["game"]
        );
    }
}
