use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn e028_r4_with_occupation(players: usize, seed: u64, additional: Option<&str>) -> Game {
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
    if let Some(id) = additional {
        hands[0].push(id.into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "E028"
                && card.id != "E139"
                && additional != Some(card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(
                        7 - usize::from(seat == 0)
                            - usize::from(
                                seat == 0 && additional.is_some() && kind == CardKind::Occupation,
                            ),
                    )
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
        let space = if additional == Some("D095")
            && game.public.active_player == 0
            && game.public.round == 2
        {
            if game.public.workers_placed[0] == 0 {
                Space::ClayPit
            } else {
                Space::GrainSeeds
            }
        } else if additional.is_some()
            && game.public.active_player == 0
            && game.public.workers_placed[0] == 0
        {
            if game.public.round == 2 || matches!(additional, Some("D095" | "A139")) {
                Space::ClayPit
            } else {
                Space::ReedBank
            }
        } else {
            [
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
            .unwrap()
        };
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
        let own = (game.public.active_player == 0).then(|| {
            if game.public.round == 1 {
                (Space::Farmland, Detail::Plow { cell: 2 })
            } else if legal.contains(&Space::GrainSeeds) {
                (Space::GrainSeeds, Detail::None)
            } else {
                (Space::Forest, Detail::None)
            }
        });
        let (space, detail) = own.unwrap_or_else(|| {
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
            (space, Detail::None)
        });
        game.apply(Action { space, detail }).unwrap();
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
    setup_maybe_reserve(players, seed, mixed, false)
}

fn setup_maybe_reserve(players: usize, seed: u64, mixed: bool, paired: bool) -> Game {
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
    if paired {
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
    }
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B096".into());
    hands[0].push("D003".into());
    if paired {
        hands[0].push("E028".into());
    }
    if mixed {
        for id in ["A064", "C044", "E018", "D100", "E107", "E117", "D109"] {
            let id = if paired {
                match id {
                    "D100" => "C106",
                    "E107" => "E116",
                    _ => id,
                }
            } else {
                id
            };
            hands[0].push(id.into());
        }
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|card| {
            (!paired || !["E028", "C106", "E116"].contains(&card.id.as_str()))
                && card.kind == kind
                && card.id != "B096"
                && card.id != "D003"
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
                                4 + usize::from(paired)
                            }
                        } else {
                            usize::from(seat == 0)
                        },
                    )
                    .map(|card| card.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn web_pause(board: &Game) -> agricola_re_ai::web::Session {
    let mut web = agricola_re_ai::web::Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    web
}

#[test]
fn e028_reopens_and_purchases_the_real_a139_fireplace() {
    use serde_json::json;
    let board = e028_r4_with_occupation(3, 23, Some("A139"));
    let mut ordinary = board.clone();
    ordinary
        .resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
    let Transition::Paused(choice) = ordinary
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A139".into(),
            },
        })
        .unwrap()
    else {
        panic!("the same board normally prompts for the A139 fireplace");
    };
    assert!(
        matches!(choice.kind, PendingKind::ImprovementAction { source_card, .. } if source_card == "A139")
    );
    let mut web = web_pause(&board);
    assert!(board.public.players[0].supply.clay >= 2);
    let offer = web.view()["decision"].clone();
    assert!(offer["cards"].as_array().unwrap().contains(&json!("A139")));
    web.resolve_decision(&json!({"decision_id":offer["decision_id"],"e028_card":"A139"}))
        .unwrap();
    let offer = web.view()["decision"].clone();
    assert_eq!(offer["type"], "hollow_warden_fireplace");
    let wait = web.export_save().unwrap();
    web.import_save(&wait).unwrap();
    assert_eq!(web.view()["decision"], offer);
    assert!(web
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"improvement_id":"StoneOven"}))
        .is_err());
    assert_eq!(web.export_save().unwrap(), wait);
    web.resolve_decision(
        &json!({"decision_id":offer["decision_id"],"improvement_id":"Fireplace2"}),
    )
    .unwrap();
    let saved = web.export_save().unwrap();
    let after = Game::load_json(&saved["game"].to_string()).unwrap();
    let owner = &after.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "A139"));
    assert!(owner
        .improvements
        .contains(&agricola_re_ai::model::Improvement::Fireplace2));
    assert_eq!(owner.supply.clay, board.public.players[0].supply.clay - 2);
    assert_eq!(owner.supply.food, board.public.players[0].supply.food);
    assert_eq!(after.public.workers_placed, board.public.workers_placed);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&after.save_json().unwrap()).unwrap(),
        saved["game"]
    );
}

#[test]
fn b096_reopens_real_d003_sowing_then_passes_left() {
    use serde_json::json;
    let board = b096_r3(3, 23);
    let own = &board.public.players[0];
    assert!(own.supply.grain >= 1);
    assert!(matches!(
        own.farm[2].tile,
        agricola_re_ai::model::Tile::Field { crop: None, .. }
    ));
    let mut ordinary = board.clone();
    ordinary
        .resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
    let Transition::Paused(choice) = ordinary
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D003".into(),
            },
        })
        .unwrap()
    else {
        panic!("the same board normally prompts for the D003 sowing");
    };
    assert!(matches!(choice.kind, PendingKind::FurrowsSow { .. }));
    let mut web = web_pause(&board);
    let offer = web.view()["decision"].clone();
    assert!(offer["cards"].as_array().unwrap().contains(&json!("D003")));
    web.resolve_decision(&json!({"decision_id":offer["decision_id"],"b096_card":"D003"}))
        .unwrap();
    let offer = web.view()["decision"].clone();
    assert_eq!(offer["type"], "furrows_sow");
    let planting = json!({"cell":2,"crop":"grain","extra":false});
    assert!(offer["options"].as_array().unwrap().contains(&planting));
    let waiting = web.export_save().unwrap();
    let staged = Game::load_json(&waiting["game"].to_string()).unwrap();
    assert!(!staged.cards.hands[1].iter().any(|id| id == "D003"));
    web.import_save(&waiting).unwrap();
    assert_eq!(web.view()["decision"], offer);
    assert!(web.resolve_decision(&json!({"decision_id":offer["decision_id"],"planting":{"cell":99,"crop":"grain","extra":false}})).is_err());
    assert_eq!(web.export_save().unwrap(), waiting);
    for take in [false, true] {
        let mut branch = web.clone();
        branch.resolve_decision(&json!({"decision_id":offer["decision_id"],"planting":if take {planting.clone()}else{serde_json::Value::Null}})).unwrap();
        let saved = branch.export_save().unwrap();
        let after = Game::load_json(&saved["game"].to_string()).unwrap();
        assert!(!after.has_pending());
        let owner = &after.public.players[0];
        assert_eq!(owner.supply.grain, own.supply.grain - u32::from(take));
        assert_eq!(owner.supply.wood, own.supply.wood + 1);
        assert_eq!(
            matches!(
                owner.farm[2].tile,
                agricola_re_ai::model::Tile::Field {
                    crop: Some(agricola_re_ai::model::Crop::Grain),
                    ..
                }
            ),
            take
        );
        assert!(after.cards.hands[1].iter().any(|id| id == "D003"));
        assert_eq!(after.public.workers_placed, board.public.workers_placed);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&after.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
}

fn b096_d003_e018_board() -> Game {
    b096_d003_e018_board_with_mixed(false)
}

fn b096_d003_e018_board_with_mixed(mixed_round: bool) -> Game {
    let mut game = setup_maybe_reserve(3, 23, true, mixed_round);
    loop {
        let round = game.public.round;
        let owner = game.public.active_player == 0;
        let first = game.public.workers_placed[0] == 0;
        let (space, detail) = if owner {
            let occupation = match round {
                1 if mixed_round => "C106",
                2 if mixed_round => "E116",
                1 => "D100",
                2 => "E107",
                3 => "E117",
                4 | 5 => "D109",
                _ => "B096",
            };
            match (round, first) {
                (1, false) if mixed_round => (Space::ReedBank, Detail::None),
                (3, false) if mixed_round => (Space::Forest, Detail::None),
                (4, true) if mixed_round => (Space::Fishing, Detail::None),
                (4, false) if mixed_round => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "E028".into(),
                    },
                ),
                (5, true) if mixed_round => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: occupation.into(),
                    },
                ),
                (1..=4, true) | (6, true) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: occupation.into(),
                    },
                ),
                (1, false) | (3, false) => (Space::DayLaborer, Detail::None),
                (5, true) => (Space::Fishing, Detail::None),
                (6, false) => (Space::GrainSeeds, Detail::None),
                (2, false) => (Space::Farmland, Detail::Plow { cell: 2 }),
                (4, false) => (Space::ReedBank, Detail::None),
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
                Space::Forest,
                Space::Grove,
                Space::Copse,
                Space::TravelingPlayers,
                Space::GrainSeeds,
                Space::Hollow,
                Space::ClayPit,
                Space::DayLaborer,
                Space::ReedBank,
            ]
            .into_iter()
            .find(|space| {
                game.legal_spaces().contains(space)
                    && !(*space == Space::GrainSeeds
                        && round == 6
                        && game.public.workers_placed[0] < 2)
                    && !(mixed_round
                        && ((*space == Space::ReedBank && round == 1)
                            || (*space == Space::Forest && round == 3)))
                    && !(*space == Space::DayLaborer && (round == 1 || round == 3 || round == 6))
            })
            .unwrap();
            (space, Detail::None)
        };
        if round == 6 && game.public.workers_placed.iter().sum::<u8>() == 5 {
            let transition = game.apply_with_decisions(Action { space, detail }).unwrap();
            assert!(matches!(transition, Transition::Paused(_)));
            return game;
        }
        game.apply(Action { space, detail })
            .unwrap_or_else(|e| panic!("r{round} p{} {space:?} {e}", game.public.active_player));
    }
}

#[test]
fn reserved_d003_completes_before_paid_e018_in_both_branches() {
    use serde_json::json;
    let board = b096_d003_e018_board();
    let own = &board.public.players[0];
    let mut session = web_pause(&board);
    let offer = session.view()["decision"].clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"b096_card":"D003"}))
        .unwrap();
    let sow = session.view()["decision"].clone();
    assert_eq!(sow["type"], "furrows_sow");
    let pending_save = session.export_save().unwrap();
    assert!(!Game::load_json(&pending_save["game"].to_string())
        .unwrap()
        .cards
        .hands[1]
        .iter()
        .any(|id| id == "D003"));
    session.import_save(&pending_save).unwrap();
    for plant in [false, true] {
        let mut next = session.clone();
        next.resolve_decision(&json!({
            "decision_id":sow["decision_id"],"planting":if plant {sow["options"][0].clone()} else {serde_json::Value::Null}
        })).unwrap();
        let plow = next.view()["decision"].clone();
        assert_eq!(plow["source_card"], "E018");
        assert_eq!(plow["type"], "paid_plow");
        for pay in [false, true] {
            let mut branch = next.clone();
            branch.resolve_decision(&json!({
                "paid_plow":true,"decision_id":plow["decision_id"],"cell":if pay {plow["valid_sites"][0].clone()} else {serde_json::Value::Null}
            })).unwrap();
            let saved = branch.export_save().unwrap();
            let after = Game::load_json(&saved["game"].to_string()).unwrap();
            let actor = &after.public.players[0];
            assert!(!after.has_pending());
            assert!(after.cards.hands[1].iter().any(|id| id == "D003"));
            assert!(actor.round_space_deliveries.contains_key(&9));
            assert_eq!(actor.supply.grain, own.supply.grain - u32::from(plant));
            assert_eq!(actor.supply.food, own.supply.food - u32::from(pay));
            assert_eq!(actor.fields(), own.fields() + usize::from(pay));
            assert_eq!(after.public.workers_placed, board.public.workers_placed);
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&after.save_json().unwrap()).unwrap(),
                saved["game"]
            );
        }
    }
}

#[test]
#[ignore = "fixture generator; keep nested save JSON opaque"]
fn write_reserved_child_browser_fixture() {
    let session = web_pause(&b096_d003_e018_board());
    let save_text = session.export_save().unwrap().to_string();
    let mixed = web_pause(&b096_d003_e018_board_with_mixed(true))
        .export_save()
        .unwrap()
        .to_string();
    println!(
        "PRIVATE_BROWSER_FIXTURE={}",
        serde_json::json!({"save_text":save_text,"mixed_save_text":mixed})
    );
}

#[test]
fn same_round_e028_is_preserved_through_d003_and_e018() {
    use serde_json::json;
    let board = b096_d003_e018_board_with_mixed(true);
    let mut session = web_pause(&board);
    let mixed = session.view()["decision"].clone();
    assert_eq!(mixed["type"], "e028_b096_reservations");
    session
        .resolve_decision(&json!({"decision_id": mixed["decision_id"], "b096_card":"D003"}))
        .unwrap();
    let furrows = session.view()["decision"].clone();
    assert_eq!(furrows["type"], "furrows_sow");
    for plant in [false, true] {
        let mut after_sow = session.clone();
        after_sow.resolve_decision(&json!({"decision_id":furrows["decision_id"],"planting":if plant {furrows["options"][0].clone()} else {serde_json::Value::Null}})).unwrap();
        let field = after_sow.view()["decision"].clone();
        assert_eq!(field["source_card"], "E018");
        for pay in [false, true] {
            let mut branch = after_sow.clone();
            branch.resolve_decision(&json!({"decision_id":field["decision_id"],"paid_plow":true,"cell":if pay {field["valid_sites"][0].clone()} else {serde_json::Value::Null}})).unwrap();
            let saved = branch.export_save().unwrap();
            let reserved = branch.view()["decision"].clone();
            assert_eq!(reserved["type"], "e028_free_occupation");
            let game = Game::load_json(&saved["game"].to_string()).unwrap();
            assert!(game.cards.hands[1].iter().any(|card| card == "D003"));
            assert_eq!(
                game.public.players[0].supply.food,
                board.public.players[0].supply.food - u32::from(pay)
            );
            assert_eq!(
                game.public.players[0].supply.grain,
                board.public.players[0].supply.grain - u32::from(plant)
            );
            branch.import_save(&saved).unwrap();
            assert_eq!(branch.view()["decision"], reserved);
            assert!(branch
                .resolve_decision(&json!({"decision_id":mixed["decision_id"],"e028_card":null}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            let occupation = &reserved["cards"][0];
            assert!(
                occupation.is_string(),
                "a payable E028 occupation must remain"
            );
            branch
                .resolve_decision(
                    &json!({"decision_id":reserved["decision_id"],"e028_card":occupation}),
                )
                .unwrap();
            let final_save = branch.export_save().unwrap();
            let final_game = Game::load_json(&final_save["game"].to_string()).unwrap();
            assert!(final_game.public.players[0]
                .played_cards
                .iter()
                .any(|card| Some(card.as_str()) == occupation.as_str()));
            assert_eq!(
                final_game.public.workers_placed,
                board.public.workers_placed
            );
        }
    }
}
