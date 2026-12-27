use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{GainOption, PendingKind, PendingResolution, Transition};

fn with_converter(actor: usize, starting_player: usize, converter: &str) -> Game {
    with_converter_and_owners(actor, starting_player, converter, 0, None)
}

fn with_converter_and_owners(
    actor: usize,
    starting_player: usize,
    converter: &str,
    salesman: usize,
    extra_occupation: Option<(usize, &str)>,
) -> Game {
    let set = card_set_for_game(3, true);
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation
                && card.id != "E144"
                && !extra_occupation.is_some_and(|(_, id)| card.id == id)
        })
        .map(|card| card.id.clone());
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != converter)
        .map(|card| card.id.clone());
    let hands = (0..3)
        .map(|seat| {
            let mut hand = Vec::new();
            if seat == salesman {
                hand.push("E144".to_owned());
            }
            if let Some((_, id)) = extra_occupation.filter(|(owner, _)| *owner == seat) {
                hand.push(id.to_owned());
            }
            hand.extend(occupations.by_ref().take(7 - hand.len()));
            if seat == actor {
                hand.push(converter.to_owned());
            }
            hand.extend(minors.by_ref().take(14 - hand.len()));
            hand
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 2465,
            players: 3,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        starting_player,
    )
    .unwrap()
}

fn before_b053(actor: usize) -> Game {
    let mut game = with_converter(actor, 0, "B053");
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E144".into(),
            },
        ),
        (
            if actor == 0 {
                Space::DayLaborer
            } else {
                Space::GrainSeeds
            },
            Detail::None,
        ),
        (Space::ClayPit, Detail::None),
        (
            if actor == 0 {
                Space::GrainSeeds
            } else {
                Space::DayLaborer
            },
            Detail::None,
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 2);
    if actor == 1 {
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, actor);
    game
}

#[test]
fn e144_converter_choice_belongs_to_the_holder_and_replays() {
    for actor in [0, 1] {
        for selected in [Good::Wood, Good::Stone] {
            let mut game = before_b053(actor);
            let original = game.public.players[0].supply.clone();
            let action = Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B053".into(),
                },
            };
            let Transition::Paused(decision) = game.apply_with_decisions(action).unwrap() else {
                panic!("B053 must pause for E144");
            };
            assert_eq!(decision.player, 0);
            let PendingKind::ChooseGain {
                source_card,
                options,
            } = &decision.kind
            else {
                panic!("missing E144 choice");
            };
            assert_eq!(source_card, "E144");
            assert_eq!(
                options.iter().map(|option| option.good).collect::<Vec<_>>(),
                [Good::Wood, Good::Stone]
            );
            for good in [Good::Wood, Good::Stone, Good::Reed] {
                assert_eq!(game.public.players[0].supply.get(good), original.get(good));
            }
            let paused = game.save_json().unwrap();
            let mut game = Game::load_json(&paused).unwrap();
            assert!(game
                .resolve_pending_and_resume(PendingResolution::ChooseGain {
                    chosen: GainOption {
                        good: Good::Clay,
                        amount: 1
                    }
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), paused);
            assert!(matches!(
                game.resolve_pending_and_resume(PendingResolution::ChooseGain {
                    chosen: GainOption {
                        good: selected,
                        amount: 1
                    }
                })
                .unwrap(),
                Transition::Completed
            ));
            for good in [Good::Wood, Good::Stone, Good::Reed] {
                assert_eq!(
                    game.public.players[0].supply.get(good),
                    original.get(good) + u32::from(good == selected || good == Good::Reed)
                );
            }
            assert_eq!(game.public.active_player, (actor + 1) % 3);
            assert!(game.public.players[actor]
                .played_cards
                .iter()
                .any(|id| id == "B053"));
            let final_save = game.save_json().unwrap();
            assert_eq!(
                Game::load_json(&final_save).unwrap().save_json().unwrap(),
                final_save
            );
        }
    }
}

fn web_session_for(game: &Game) -> agricola_re_ai::web::Session {
    let save = serde_json::json!({
        "format": "agricola-web-save",
        "schema_version": 1,
        "game": serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap()
    });
    let mut session = agricola_re_ai::web::Session::new(game.config.clone()).unwrap();
    session.import_save(&save).unwrap();
    session
}

#[test]
fn e144_final_worker_in_web_stages_the_choice_before_manual_harvest() {
    check_e144_manual_harvest(false);
}

#[test]
fn e144_final_worker_exposes_c098_before_manual_feeding_and_breeding() {
    check_e144_manual_harvest(true);
}

fn check_e144_manual_harvest(with_c098: bool) {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan};
    use serde_json::json;

    let mut game = with_converter_and_owners(0, 1, "B053", 0, with_c098.then_some((0, "C098")));
    for round in 1..=4 {
        for (seat, space) in [
            (1, Space::Forest),
            (2, Space::ClayPit),
            (
                0,
                if round == 1 || (with_c098 && round == 2) {
                    Space::Lessons
                } else {
                    Space::ReedBank
                },
            ),
            (1, Space::DayLaborer),
            (2, Space::Fishing),
            (0, Space::GrainSeeds),
        ] {
            if round == 4 && seat == 0 && space == Space::GrainSeeds {
                break;
            }
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: if round == 1 && space == Space::Lessons {
                    Detail::PlayOccupation {
                        card_id: "E144".into(),
                    }
                } else if with_c098 && round == 2 && space == Space::Lessons {
                    play_occupation("C098")
                } else {
                    Detail::None
                },
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    let mut session = web_session_for(&game);
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "B053".into() }
        }))
        .unwrap();
    let before = session.view();
    assert_eq!(before["decision"]["type"], "wares_salesman");
    assert!(before["harvest"].is_null());
    let id = before["decision"]["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"wares_salesman_option":1}))
        .is_err());
    assert_eq!(session.view(), before);
    session
        .resolve_decision(&json!({"decision_id":id,"wares_salesman_option":1}))
        .unwrap();
    if with_c098 {
        let next = session.view();
        assert_eq!(next["decision"]["type"], "cube_cutter");
        let c098_id = next["decision"]["decision_id"]
            .as_u64()
            .expect("C098 shown with an ID");
        assert_ne!(c098_id, id);
        assert!(session
            .resolve_decision(&json!({
                "decision_id":id, "cube_cutter":true, "confirmed":true
            }))
            .is_err());
        assert_eq!(session.view(), next);
        session
            .resolve_decision(&json!({
                "decision_id":c098_id, "cube_cutter":true, "confirmed":true
            }))
            .unwrap();
    }
    let feeding = session.view();
    assert_eq!(feeding["harvest"]["phase"], "feeding");
    let mut input = json!({"feeding": FeedingPlan::default()});
    if with_c098 {
        input["cube_cutter"] = json!(true);
        input["decision_id"] = feeding["harvest"]["decision_id"].clone();
    }
    session.harvest(&input).unwrap();
    let breeding = session.view();
    assert_eq!(breeding["harvest"]["phase"], "breeding");
    let mut input = json!({"breeding": BreedingPlan::simple(&game.public.players[0])});
    if with_c098 {
        input["cube_cutter"] = json!(true);
        input["decision_id"] = breeding["harvest"]["decision_id"].clone();
    }
    session.harvest(&input).unwrap();
    let final_save = session.export_save().unwrap();
    let final_game = Game::load_json(&final_save["game"].to_string()).unwrap();
    assert_eq!(final_game.public.round, 5);
    assert_eq!(
        final_game.public.players[0].bonus_points,
        game.public.players[0].bonus_points + i32::from(with_c098)
    );
    assert!(final_game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B053"));
    assert_eq!(
        final_game.public.players[0].supply.stone,
        game.public.players[0].supply.stone + 1
    );
}

#[test]
fn e144_c055_offers_all_three_resources_to_the_other_seat() {
    let mut game = with_converter(1, 0, "C055");
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E144".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C055".into(),
            },
        })
        .unwrap()
    else {
        panic!("C055 must pause for E144")
    };
    assert_eq!(offer.player, 0);
    let PendingKind::ChooseGain { options, .. } = &offer.kind else {
        panic!("expected a resource choice")
    };
    assert_eq!(
        options.iter().map(|option| option.good).collect::<Vec<_>>(),
        [Good::Wood, Good::Clay, Good::Stone]
    );
    let before = game.public.players[0].supply.clone();
    game.resolve_pending_and_resume(PendingResolution::ChooseGain {
        chosen: GainOption {
            good: Good::Clay,
            amount: 1,
        },
    })
    .unwrap();
    let after = &game.public.players[0].supply;
    assert_eq!(after.clay, before.clay + 1);
    assert_eq!(after.reed, before.reed + 1);
    assert_eq!(after.wood, before.wood);
    assert_eq!(after.stone, before.stone);
}

fn play_occupation(id: &str) -> Detail {
    Detail::PlayOccupation {
        card_id: id.to_owned(),
    }
}

fn play_b053() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B053".to_owned(),
        },
    }
}

#[test]
fn e144_keeps_the_recipient_separate_after_an_earlier_other_seat_choice() {
    let mut game = with_converter_and_owners(1, 0, "B053", 0, Some((1, "E122")));
    for (space, detail) in [
        (Space::Lessons, play_occupation("E144")),
        (Space::ExtraLessons, play_occupation("E122")),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    let before = game.public.players[0].supply.clone();
    let Transition::Paused(first) = game.apply_with_decisions(play_b053()).unwrap() else {
        panic!("E122 must be the first decision");
    };
    assert_eq!(first.player, 1);
    assert!(
        matches!(&first.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
    );
    let Transition::Paused(second) = game
        .resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Wood,
                amount: 1,
            },
        })
        .unwrap()
    else {
        panic!("E144 must remain to be answered")
    };
    assert_eq!(second.player, 0);
    assert!(
        matches!(&second.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E144")
    );
    assert!(matches!(
        &second.continuation,
        agricola_re_ai::pending::Continuation::PostWork { player: 1, .. }
    ));
    let saved = game.save_json().unwrap();
    let mut game = Game::load_json(&saved).unwrap();
    let actor = game.public.players[1].supply.clone();
    let worker_count = game.public.workers_placed[1];
    game.resolve_pending_and_resume(PendingResolution::ChooseGain {
        chosen: GainOption {
            good: Good::Stone,
            amount: 1,
        },
    })
    .unwrap();
    assert_eq!(game.public.workers_placed[1], worker_count);
    assert_eq!(game.public.active_player, 2);
    assert_eq!(game.public.players[0].supply.stone, before.stone + 1);
    assert_eq!(game.public.players[0].supply.reed, before.reed + 1);
    assert_eq!(game.public.players[1].supply, actor);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn e144_cpu_recipient_has_a_replayable_deterministic_default() {
    let mut game = with_converter_and_owners(0, 0, "B053", 1, None);
    for (space, detail) in [
        (Space::GrainSeeds, Detail::None),
        (Space::Lessons, play_occupation("E144")),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    let before = game.public.players[1].supply.clone();
    let mut session = web_session_for(&game);
    session
        .play(&serde_json::json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "B053".into() }
        }))
        .unwrap();
    assert_ne!(session.view()["decision"]["type"], "wares_salesman");
    let web_save = session.export_save().unwrap();
    assert!(web_save["game"]["log"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|event| {
            let answer = &event["payload"]["PendingResolution"]["resolution"];
            event["player"] == 1
                && answer["kind"] == "choose_gain"
                && answer["chosen"]["good"] == "wood"
        }));
    Game::load_json(&web_save["game"].to_string()).unwrap();

    game.apply(play_b053()).unwrap();
    assert!(!game.has_pending());
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.players[1].supply.wood, before.wood + 1);
    assert_eq!(game.public.players[1].supply.reed, before.reed + 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn e144_non_harvest_web_choice_survives_save_and_replay() {
    use serde_json::json;
    let game = before_b053(0);
    let mut session = web_session_for(&game);
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "B053".into() },
        }))
        .unwrap();
    let offered = session.view();
    assert_eq!(offered["decision"]["type"], "wares_salesman");
    assert!(offered["harvest"].is_null());
    let id = offered["decision"]["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let events = saved["game"]["log"]["events"].as_array().unwrap();
    let work = &events.last().unwrap()["payload"]["Work"];
    assert_eq!(work["web_wares_salesman"], true);
    assert!(work.get("headless_post_work").is_none());
    let restored = Game::load_json(&saved["game"].to_string()).unwrap();
    let mut session = web_session_for(&restored);
    assert_eq!(session.view()["decision"], offered["decision"]);
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"wares_salesman_option":9}))
        .is_err());
    assert_eq!(session.export_save().unwrap(), saved);
    session
        .resolve_decision(&json!({"decision_id":id,"wares_salesman_option":1}))
        .unwrap();
    let saved = session.export_save().unwrap();
    let resolved = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(
        resolved.public.players[0].supply.stone,
        game.public.players[0].supply.stone + 1
    );
    assert_eq!(
        resolved.public.players[0].supply.reed,
        game.public.players[0].supply.reed + 1
    );
}

#[test]
fn a095_granted_b053_keeps_one_immediate_wares_salesman_reward() {
    use agricola_re_ai::pending::MajorOrMinorOption;

    let mut game = with_converter_and_owners(1, 0, "B053", 0, Some((1, "A095")));
    for (space, detail) in [
        (Space::Lessons, play_occupation("E144")),
        (Space::ExtraLessons, play_occupation("A095")),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let before = game.public.players[0].supply.clone();
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("A095 must offer an improvement")
    };
    let PendingKind::MajorOrMinorImprovementAction { options, .. } = &offer.kind else {
        panic!("expected A095's improvement choices");
    };
    let option = options.iter().position(|option| {
        matches!(option, MajorOrMinorOption::Minor { card_id, .. } if card_id == "B053")
    }).expect("B053 is affordable using previously acquired grain");
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(option)
        })
        .unwrap(),
        Transition::Completed
    ));
    assert!(!game.has_pending());
    assert_eq!(game.public.active_player, 2);
    assert!(game.public.players[1]
        .played_cards
        .iter()
        .any(|card| card == "B053"));
    let after = &game.public.players[0].supply;
    assert_eq!(after.wood, before.wood + 1);
    assert_eq!(after.reed, before.reed + 1);
    assert_eq!(after.stone, before.stone);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn e144_explicit_cost_substitution_uses_the_same_direct_purchase_choice() {
    use agricola_re_ai::model::CostSubstitutionPlan;
    let base = before_b053(0);
    let direct = play_b053();
    let wrapped = Action {
        space: direct.space,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(direct.detail.clone()),
            plan: CostSubstitutionPlan::default(),
        },
    };
    let mut outcomes = Vec::new();
    for action in [direct, wrapped] {
        let mut game = base.clone();
        let Transition::Paused(offer) = game.apply_with_decisions(action).unwrap() else {
            panic!("both payment forms must offer E144");
        };
        assert_eq!(offer.player, 0);
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &offer.kind
        else {
            panic!("expected the E144 resource selection");
        };
        assert_eq!(source_card, "E144");
        assert_eq!(
            options.iter().map(|option| option.good).collect::<Vec<_>>(),
            [Good::Wood, Good::Stone]
        );
        assert_eq!(
            game.public.players[0].supply.reed,
            base.public.players[0].supply.reed
        );
        game.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Stone,
                amount: 1,
            },
        })
        .unwrap();
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.stone,
            base.public.players[0].supply.stone + 1
        );
        assert_eq!(
            game.public.players[0].supply.reed,
            base.public.players[0].supply.reed + 1
        );
        let saved = game.save_json().unwrap();
        let replay = Game::load_json(&saved).unwrap();
        assert_eq!(replay.save_json().unwrap(), saved);
        outcomes.push(game.public);
    }
    assert_eq!(
        outcomes[0], outcomes[1],
        "normal and wrapped purchases settle identically"
    );
}

#[test]
#[ignore = "generates an ephemeral Playwright fixture only when given an output path"]
fn generate_e144_browser_fixture() {
    let path = std::env::var_os("AGRICOLA_E144_FIXTURE").expect("fixture output path");
    let game = before_b053(0);
    let save = serde_json::json!({
        "format": "agricola-web-save",
        "schema_version": 1,
        "game": serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap(),
    });
    std::fs::write(path, save.to_string()).unwrap();
}
