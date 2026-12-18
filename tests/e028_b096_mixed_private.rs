use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn web_crosses_mixed_boundary(owner: usize, fixture: Option<&std::path::Path>) -> Game {
    let mut set = card_set_for_game(3, true);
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

    let preferred = ["E028", "B096", "D095", "A069"];
    let mut hands = vec![Vec::new(); 3];
    hands[owner] = preferred.iter().map(|id| id.to_string()).collect();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|d| d.kind == kind && !preferred.contains(&d.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == owner { 5 } else { 7 };
            hand.extend(remaining.by_ref().take(count).map(|d| d.id.clone()));
        }
    }
    let mut board = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    while board.public.round < 5 {
        let round = board.public.round;
        let seat = board.public.active_player;
        let n = board.public.workers_placed[seat];
        let preferred = match (round, seat, n) {
            (3, 1, 0) | (4, 0, 0) => Some((Space::MeetingPlace, Detail::None)),
            (1, seat, 0) if seat == owner => Some((Space::Forest, Detail::None)),
            (3, 0, 0) => Some((Space::Forest, Detail::None)),
            (2, seat, 0) if seat == owner => Some((
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "B096".into(),
                },
            )),
            (2, seat, 1) if seat == owner => Some((
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E028".into(),
                },
            )),
            _ => None,
        };
        let legal = board.legal_spaces();
        let (space, detail) = preferred.unwrap_or_else(|| {
            let candidates = [
                Space::DayLaborer,
                Space::Fishing,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Copse,
                Space::Grove,
                Space::TravelingPlayers,
            ];
            (
                candidates
                    .into_iter()
                    .find(|space| legal.contains(space))
                    .unwrap(),
                Detail::None,
            )
        });
        let action = Action { space, detail };
        if round == 4 && board.will_harvest_after_work() {
            assert_eq!(seat, 0);
            use agricola_re_ai::harvest::FeedingPlan;
            use agricola_re_ai::web::Session;
            use serde_json::json;
            let mut live = Session::new(board.config.clone()).unwrap();
            let mut wrapper = live.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
            if let Some(path) = fixture {
                let checkpoint =
                    json!({"space":space,"save_text":serde_json::to_string(&wrapper).unwrap()});
                std::fs::write(
                    path.join(format!("mixed-{owner}.json")),
                    checkpoint.to_string(),
                )
                .unwrap();
            }
            live.import_save(&wrapper).unwrap();
            live.play(&json!({"space":space,"detail":"None"})).unwrap();
            assert_eq!(live.view()["harvest"]["phase"], "feeding");
            live.harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            assert_eq!(live.view()["harvest"]["phase"], "breeding");
            live.harvest(&json!({"breeding":{"births":[]}})).unwrap();
            if owner == 0 {
                assert_eq!(live.view()["decision"]["type"], "e028_b096_reservations");
            } else {
                assert!(live.view()["decision"].is_null());
            }
            let after = live.export_save().unwrap();
            board = Game::load_json(&after["game"].to_string()).unwrap();
            break;
        }
        if let Transition::Paused(_) = board.apply_with_decisions(action).unwrap() {
            if board.public.round == 5 {
                break;
            }
            assert_eq!(board.public.round, 3);
            board
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry: 0,
                    detail: None,
                })
                .unwrap();
        }
    }
    board
}

#[test]
fn web_cpu_mixed_reservations_return_to_the_human_after_harvest() {
    let board = web_crosses_mixed_boundary(1, None);
    assert_eq!(board.public.round, 5);
    assert_eq!(board.public.active_player, 0);
    assert!(!board.has_pending());
    assert_eq!(board.public.workers_placed, vec![0, 0, 0]);
    let events: Vec<_> = board
        .log
        .events
        .iter()
        .filter(|event| {
            event.player == Some(1)
                && event.payload["PendingResolution"]["round_space"]["round"] == 5
        })
        .collect();
    assert_eq!(events.len(), 2);
    for card in ["B096", "E028"] {
        assert!(events
            .iter()
            .any(
                |event| event.payload["PendingResolution"]["round_space"]["delivery"]["card_id"]
                    == card
            ));
    }
    assert!(!board.public.players[1]
        .round_space_deliveries
        .contains_key(&5));
}

#[test]
fn mixed_reservations_reprice_after_the_occupation() {
    let mut board = web_crosses_mixed_boundary(0, None);
    let entry = |game: &Game, id: &str| {
        let PendingKind::RoundSpace { entries, .. } = &game.pending().unwrap().kind else {
            panic!("not a reservation")
        };
        entries.iter().position(|d| d.card_id == id).unwrap()
    };
    let attempt_minor = |game: &mut Game| {
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: entry(game, "B096"),
            detail: Some(Detail::PlayMinor {
                card_id: "A069".into(),
            }),
        })
    };
    let initial = board.save_json().unwrap();
    assert!(attempt_minor(&mut board).is_err());
    assert_eq!(board.save_json().unwrap(), initial);
    for reverse in [false, true] {
        let mut game = Game::load_json(&initial).unwrap();
        if reverse {
            let index = entry(&game, "B096");
            game.resolve_pending_and_resume(PendingResolution::RoundSpace {
                entry: index,
                detail: None,
            })
            .unwrap();
        }
        let e028 = entry(&game, "E028");
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: e028,
            detail: Some(Detail::PlayOccupation {
                card_id: "A085".into(),
            }),
        })
        .unwrap();
        if !reverse {
            attempt_minor(&mut game).unwrap();
        }
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed, board.public.workers_placed);
        assert_eq!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A069"),
            !reverse
        );
        assert_eq!(
            Game::load_json(&game.save_json().unwrap())
                .unwrap()
                .save_json()
                .unwrap(),
            game.save_json().unwrap()
        );
    }
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let mut session = Session::new(board.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&initial).unwrap();
    session.import_save(&wrapper).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e028_b096_reservations");
    let id = &offer["decision_id"];
    assert!(!offer["b096"]["cards"]
        .as_array()
        .unwrap()
        .contains(&json!("A069")));
    assert!(offer["e028"]["cards"]
        .as_array()
        .unwrap()
        .contains(&json!("A085")));
    for wrong in [
        json!({"decision_id":id,"b096_card":"A069"}),
        json!({"decision_id":id,"b096_card":null,"e028_card":null}),
        json!({"decision_id":id,"b096_card":null,"e028_rounds":[7]}),
        json!({"decision_id":id,"e028_card":null,"b096_payment":0}),
    ] {
        assert!(session.resolve_decision(&wrong).is_err());
        assert_eq!(session.export_save().unwrap(), wrapper);
    }
    for reverse in [false, true] {
        let mut session = session.clone();
        let first = if reverse {
            json!({"decision_id":id,"b096_card":null})
        } else {
            json!({"decision_id":id,"e028_card":"A085"})
        };
        session.resolve_decision(&first).unwrap();
        let pending_save = session.export_save().unwrap();
        session.import_save(&pending_save).unwrap();
        let second_offer = session.view()["decision"].clone();
        let next_id = &second_offer["decision_id"];
        assert_ne!(next_id, id);
        let second = if reverse {
            assert_eq!(second_offer["type"], "e028_free_occupation");
            json!({"decision_id":next_id,"e028_card":"A085"})
        } else {
            assert_eq!(second_offer["type"], "b096_minor_improvement");
            assert!(second_offer["cards"]
                .as_array()
                .unwrap()
                .contains(&json!("A069")));
            json!({"decision_id":next_id,"b096_card":"A069"})
        };
        assert!(session.resolve_decision(&first).is_err());
        assert_eq!(session.export_save().unwrap(), pending_save);
        session.resolve_decision(&second).unwrap();
        let saved = session.export_save().unwrap();
        let game = Game::load_json(&saved["game"].to_string()).unwrap();
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed, board.public.workers_placed);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A085"));
        assert_eq!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A069"),
            !reverse
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
}

#[test]
#[ignore = "Run explicitly to regenerate the Chromium fixtures"]
fn export_mixed_round_web_fixtures() {
    let destination = std::env::var_os("AGRI_MIXED_FIXTURE_DIR").unwrap();
    let destination = std::path::Path::new(&destination);
    for owner in [0, 1] {
        web_crosses_mixed_boundary(owner, Some(destination));
    }
}
