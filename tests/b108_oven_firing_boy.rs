//! Exercise a test-only B108 definition; unified distribution is unchanged.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, RoundCard, Space};
use agricola_re_ai::web::Session;
use serde_json::json;

fn playable(seed_grain: bool, after_bake_gain: bool, pottery: bool, final_worker: bool) -> Game {
    playable_with_cart(seed_grain, after_bake_gain, pottery, final_worker, true)
}
fn playable_with_cart(
    seed_grain: bool,
    after_bake_gain: bool,
    pottery: bool,
    final_worker: bool,
    cart: bool,
) -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("B108").is_none());
    set.definitions.push(CardDefinition {
        id: "B108".to_owned(),
        kind: CardKind::Occupation,
        points: 0,
        cost: vec![],
        effects: vec![CardEffect::AfterWorkerSpaceBakeBread {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    if after_bake_gain {
        // Test-only addition to an already-played minor. This isolates the
        // normal A063-style after-bake effect from setup/seat availability.
        set.definitions
            .iter_mut()
            .find(|card| card.id == "B067")
            .unwrap()
            .effects
            .push(CardEffect::AfterHarvestBakeGain { amount: 3 });
    }
    let mut hands = vec![vec!["B108".to_owned()], Vec::new()];
    if cart {
        hands[0].push("B067".to_owned());
    }
    if pottery {
        hands[0].push("D066".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !["B108", "B067", "D066"].contains(&c.id.as_str()));
        let fixed_cards = match kind {
            CardKind::Occupation => 1,
            CardKind::MinorImprovement => usize::from(cart) + usize::from(pottery),
        };
        hands[0].extend(cards.by_ref().take(7 - fixed_cards).map(|c| c.id.clone()));
        hands[1].extend(cards.take(7).map(|c| c.id.clone()));
    }
    let mut game = (1..100)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed == vec![RoundCard::MajorImprovement]).then_some(game)
        })
        .unwrap();
    let mut turns = vec![
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        Action {
            space: Space::MeetingPlace,
            detail: if cart {
                Detail::PlayMinor {
                    card_id: "B067".into(),
                }
            } else {
                Detail::None
            },
        },
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B108".into(),
            },
        },
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        },
    ];
    if final_worker {
        assert!(pottery && !seed_grain);
        turns.insert(
            3,
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D066".into(),
                },
            },
        );
    } else {
        if pottery {
            turns.extend([
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "D066".into(),
                    },
                },
                Action {
                    space: Space::ClayPit,
                    detail: Detail::None,
                },
            ]);
        }
    }
    if seed_grain {
        turns.push(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        });
    }
    for (i, action) in turns.into_iter().enumerate() {
        assert_eq!(game.public.active_player, 0);
        game.apply(action).unwrap();
        while game.public.active_player != 0 {
            let legal = game.legal_spaces();
            let space = if final_worker && i == 5 && game.public.round == 3 {
                Space::MeetingPlace
            } else {
                [Space::DayLaborer, Space::ReedBank, Space::Fishing]
                    .into_iter()
                    .find(|space| legal.contains(space))
                    .unwrap()
            };
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    if after_bake_gain {
        assert_eq!(game.public.round, 4);
        for space in [
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 5); // Existing Bake dispatcher only pays after a harvest round.
    }
    if final_worker {
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0);
        assert!(game.will_harvest_after_work());
    }
    game
}

fn finish_queued_cpu_harvest(session: &mut Session) {
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":agricola_re_ai::harvest::FeedingPlan::default()}))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "breeding");
    session.harvest(&json!({"breeding":{"births":[]}})).unwrap();
}

#[test]
fn owner_can_partially_bake_new_grain_or_decline_and_replay() {
    for (raw_grain, after_bake_gain) in [(false, false), (true, false), (true, true)] {
        let game = playable(raw_grain, after_bake_gain, false, false);
        let stock = u32::from(raw_grain);
        assert_eq!(game.public.players[0].supply.grain, stock);
        let food = game.public.players[0].supply.food;
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut save = session.export_save().unwrap();
        save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&save).unwrap();
        session
            .play(&json!({"space":"forest","detail":"None"}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b108_baking");
        assert_eq!(offer["grain"], stock + 1);
        let paused = session.export_save().unwrap();
        for confirm in [false, true] {
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&paused).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            assert!(restored.resolve_decision(&json!({"decision_id":offer["decision_id"], "b108_baking":[{"improvement":Improvement::Fireplace2,"grain":99}]})).is_err());
            assert_eq!(restored.export_save().unwrap(), paused);
            let allocation = if confirm {
                json!([{"improvement":Improvement::Fireplace2,"grain":1}])
            } else {
                json!([])
            };
            restored
                .resolve_decision(
                    &json!({"decision_id":offer["decision_id"], "b108_baking":allocation}),
                )
                .unwrap();
            let saved = restored.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(
                result.public.players[0].supply.food,
                food + if confirm {
                    2 + if after_bake_gain { 3 } else { 0 }
                } else {
                    0
                }
            );
            assert_eq!(result.public.players[0].supply.grain, stock);
            assert!(restored
                .resolve_decision(&json!({"decision_id":offer["decision_id"], "b108_baking":[]}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
        }
    }
}

#[test]
fn d066_is_an_explicit_single_choice_on_b108_and_round_trips() {
    let game = playable(false, false, true, false);
    let stock = &game.public.players[0].supply;
    assert!(stock.clay >= 1);
    assert_eq!(stock.grain, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
        .play(&json!({"space":"forest", "detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["before_exchange"]["card"], "D066");
    assert_eq!(offer["grain"], 2);
    assert_eq!(offer["grain_with_exchange"], 3);
    let paused = session.export_save().unwrap();
    for confirmed in [false, true] {
        let mut branch = Session::new(game.config.clone()).unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], offer);
        let baking =
            json!([{"improvement":Improvement::Fireplace2, "grain":2+u32::from(confirmed)}]);
        branch
            .resolve_decision(&json!({"decision_id":offer["decision_id"],
            "b108_baking":baking, "before_exchange":confirmed}))
            .unwrap();
        let preview = branch.view()["harvest"]["preview"]["players"][0]["supply"].clone();
        assert_eq!(preview["clay"], stock.clay - u32::from(confirmed));
        assert_eq!(preview["food"], stock.food + 4 + 2 * u32::from(confirmed));
        assert_eq!(preview["grain"], 0);
        finish_queued_cpu_harvest(&mut branch);
        let final_save = branch.export_save().unwrap();
        let loaded = Game::load_json(&final_save["game"].to_string()).unwrap();
        let got = &loaded.public.players[0].supply;
        assert_eq!(got.clay, stock.clay - u32::from(confirmed));
        assert_eq!(got.grain, 0);
        assert_eq!(got.food, stock.food + 2 * u32::from(confirmed));
    }
}

#[test]
fn last_worker_bakes_then_the_human_confirms_feeding_and_breeding() {
    let game = playable(false, false, true, true);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
        .play(&json!({"space":"forest", "detail":"None"}))
        .unwrap();
    let offer = session.view();
    assert_eq!(offer["decision"]["before_exchange"]["card"], "D066");
    assert_eq!(offer["decision"]["grain"], 2);
    assert_eq!(offer["decision"]["grain_with_exchange"], 3);
    session
        .resolve_decision(&json!({"decision_id":offer["decision"]["decision_id"],
        "b108_baking":[{"improvement":Improvement::Fireplace2,"grain":3}],"before_exchange":true}))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":agricola_re_ai::harvest::FeedingPlan::default()}))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "breeding");
    session.harvest(&json!({"breeding":{"births":[]}})).unwrap();
    let saved = session.export_save().unwrap();
    let replay = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(replay.public.round, 5);
    let supply = &replay.public.players[0].supply;
    assert_eq!(supply.clay, game.public.players[0].supply.clay - 1);
    assert_eq!(supply.food, game.public.players[0].supply.food + 2);
    assert_eq!(supply.grain, 0);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&replay.save_json().unwrap()).unwrap(),
        saved["game"]
    );
}

#[test]
fn d066_alone_can_provide_the_first_grain_and_declining_spends_nothing() {
    let game = playable_with_cart(false, false, true, false, false);
    let stock = &game.public.players[0].supply;
    assert_eq!(stock.grain, 0);
    assert!(stock.clay >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
        .play(&json!({"space":"forest","detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b108_baking");
    assert_eq!(offer["grain"], 0);
    assert_eq!(offer["grain_with_exchange"], 1);
    let paused = session.export_save().unwrap();
    for confirm in [false, true] {
        let mut branch = Session::new(game.config.clone()).unwrap();
        branch.import_save(&paused).unwrap();
        let payload = if confirm {
            json!({"decision_id":offer["decision_id"],"before_exchange":true,
            "b108_baking":[{"improvement":Improvement::Fireplace2,"grain":1}]})
        } else {
            json!({"decision_id":offer["decision_id"],"b108_baking":[]})
        };
        branch.resolve_decision(&payload).unwrap();
        let preview = branch.view()["harvest"]["preview"]["players"][0]["supply"].clone();
        assert_eq!(preview["clay"], stock.clay - u32::from(confirm));
        assert_eq!(preview["food"], stock.food + 2 * u32::from(confirm));
        assert_eq!(preview["grain"], 0);
        finish_queued_cpu_harvest(&mut branch);
        let result = Game::load_json(&branch.export_save().unwrap()["game"].to_string()).unwrap();
        let got = &result.public.players[0].supply;
        assert_eq!(got.clay, stock.clay - u32::from(confirm));
        assert_eq!(
            got.food,
            (stock.food + 2 * u32::from(confirm)).saturating_sub(4)
        );
        assert_eq!(got.grain, 0);
    }
}
