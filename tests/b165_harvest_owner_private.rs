use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::game_provider_harvest::{Choice, GrainField};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn before_r4_last(owner_last: bool) -> (Game, Action) {
    fixture(0, usize::from(owner_last), owner_last, None)
}

fn fixture(holder: usize, start: usize, human_last: bool, cutter: Option<usize>) -> (Game, Action) {
    for seed in 20..28 {
        let deck = card_set_for_game(4, true);
        assert!(deck.definition("B165").is_some());
        let mut hands = vec![vec![]; 4];
        hands[holder].push("B165".into());
        if let Some(seat) = cutter {
            assert!(deck.definition("C098").is_some());
            hands[seat].push("C098".into());
        }

        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = deck.definitions.iter().filter(|c| {
                c.id != "B165" && (cutter.is_none() || c.id != "C098") && c.kind == kind
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    pool.by_ref()
                        .take(
                            7 - if kind == CardKind::Occupation {
                                usize::from(seat == holder) + usize::from(Some(seat) == cutter)
                            } else {
                                0
                            },
                        )
                        .map(|c| c.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed,
                ..Config::default()
            },
            deck,
            hands,
            start,
        )
        .unwrap();
        let mut planted = false;
        loop {
            let legal = game.legal_spaces();
            let owner = game.public.active_player == holder;
            let active = game.public.active_player;
            let first = game.public.workers_placed[active] == 0;
            let (space, detail) = match (game.public.round, owner, first) {
                (3, _, false) if cutter == Some(active) => (Space::Forest, Detail::None),
                (3, _, true) if cutter == Some(active) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "C098".into(),
                    },
                ),
                (1, true, true) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B165".into(),
                    },
                ),
                (1, true, false) => (Space::Farmland, Detail::Plow { cell: 2 }),
                (2, true, true) => (Space::GrainSeeds, Detail::None),
                (2..=4, true, _)
                    if !planted
                        && game.public.players[holder].supply.grain > 0
                        && legal.contains(&Space::GrainUtilization) =>
                {
                    planted = true;
                    (
                        Space::GrainUtilization,
                        Detail::Sow {
                            plantings: vec![Plant {
                                cell: 2,
                                crop: Crop::Grain,
                                extra: false,
                            }],
                            bake: 0,
                        },
                    )
                }
                _ => {
                    let space = [
                        Space::DayLaborer,
                        Space::Fishing,
                        Space::Forest,
                        Space::ClayPit,
                        Space::ReedBank,
                        Space::Grove,
                        Space::Copse,
                        Space::TravelingPlayers,
                        Space::Hollow,
                        Space::MeetingPlace,
                    ]
                    .into_iter()
                    .find(|s| {
                        legal.contains(s)
                            && !(cutter.is_some() && game.public.round == 3 && *s == Space::Forest)
                    })
                    .unwrap();
                    (space, Detail::None)
                }
            };
            let action = Action { space, detail };
            if game.public.round == 4 && game.public.workers_placed.iter().sum::<u8>() == 7 {
                if !planted {
                    break;
                }
                if human_last {
                    assert_eq!(game.public.active_player, 0);
                }
                return (game, action);
            }
            game.apply(action).unwrap();
        }
    }
    panic!("no R4 fixture with revealed Grain Utilization");
}

#[test]
fn ordinary_final_worker_pauses_for_real_owner_before_r4_fields() {
    let (mut open, last) = before_r4_last(false);
    let Transition::Paused(p) = open.apply_with_decisions(last).unwrap() else {
        panic!("missing pre-harvest owner decision")
    };
    assert_eq!(p.player, 0);
    assert_eq!(
        p.kind,
        PendingKind::GameProvider {
            fields: vec![GrainField::Farm(2)]
        }
    );
    let bytes = open.save_json().unwrap();
    let restored = Game::load_json(&bytes).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    for accept in [false, true] {
        let mut game = restored.clone();
        let mut receipt = AnimalPlan::discard_all(Animal::Boar, 1);
        receipt.pet = true;
        receipt.discard = 0;
        let aborted = game.resolve_pending_and_resume(PendingResolution::GameProvider {
            refresh_plans: false,
            choice: Some(Choice {
                payment: vec![GrainField::Farm(7)],
                boars: receipt.clone(),
            }),
        });
        assert!(aborted.is_err());
        assert_eq!(game.save_json().unwrap(), bytes);
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::GameProvider {
                refresh_plans: false,
                choice: accept.then_some(Choice {
                    payment: vec![GrainField::Farm(2)],
                    boars: receipt
                })
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].pet, accept.then_some(Animal::Boar));
        let final_bytes = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&final_bytes).unwrap().save_json().unwrap(),
            final_bytes
        );
    }
}

#[test]
fn web_b165_reestimates_feeding_and_breeding_after_the_owners_choice() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let (board, last) = before_r4_last(true);
    let mut original = Session::new(board.config.clone()).unwrap();
    let mut wrapper = original.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    original.import_save(&wrapper).unwrap();
    original.play(&json!(last)).unwrap();
    let offered = original.view()["decision"].clone();
    assert_eq!(offered["type"], "game_provider");
    assert_eq!(original.view()["harvest"], Value::Null);
    let mut result = Vec::new();
    for accept in [false, true] {
        let mut web = original.clone();
        assert!(web.resolve_decision(&json!({"decision_id":offered["decision_id"],"game_provider":[{"kind":"farm","field":99}]})).is_err());
        assert_eq!(web.view()["decision"], offered);
        web.resolve_decision(&json!({"decision_id":offered["decision_id"],"game_provider":if accept {offered["fields"].clone()} else {Value::Null}})).unwrap();
        let feeding = web.view()["harvest"].clone();
        assert_eq!(feeding["phase"], "feeding");
        assert_ne!(feeding["decision_id"], offered["decision_id"]);
        let owner = &feeding["preview"]["players"][0];
        assert_eq!(
            owner["pet"],
            if accept { json!("boar") } else { Value::Null }
        );
        result.push(owner["supply"]["grain"].as_u64().unwrap());
        let preview: agricola_re_ai::model::PublicState =
            serde_json::from_value(feeding["preview"].clone()).unwrap();
        assert_eq!(
            preview.players[0].farm[2].tile,
            agricola_re_ai::model::Tile::Field {
                crop: Some(Crop::Grain),
                remaining: if accept { 1 } else { 2 }
            }
        );
        web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
        let breeding = web.view()["harvest"].clone();
        assert_eq!(breeding["phase"], "breeding");
        web.harvest(&json!({"decision_id":breeding["decision_id"],"cube_cutter":true,"breeding":BreedingPlan { births: vec![], before_birth: None }})).unwrap();
        let saved = web.export_save().unwrap();
        let actual = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(actual.public.round, 5);
        assert_eq!(
            serde_json::from_str::<Value>(&actual.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
    assert_eq!(
        result[0], result[1],
        "payment removes one token from the stack but does not itself place grain in hand"
    );
}

#[test]
#[ignore = "generate the private browser save fixture"]
fn export_b165_owner_browser_fixture() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let (board, last) = before_r4_last(true);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    println!(
        "B165_PRIVATE_FIXTURE={}",
        json!({"save_text":web.export_save().unwrap().to_string(),"space":last.space})
    );
}

#[test]
fn web_r7_last_cpu_worker_still_offers_b165_to_its_human_owner() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan, web::Session};
    use serde_json::json;
    let (mut board, r4_last) = before_r4_last(false);
    let paused = board.apply_with_decisions(r4_last).unwrap();
    assert!(matches!(paused, Transition::Paused(_)));
    board
        .resolve_pending_and_resume(PendingResolution::GameProvider {
            choice: None,
            refresh_plans: false,
        })
        .unwrap();
    while board.public.round < 7 || board.public.workers_placed.iter().sum::<u8>() < 7 {
        let legal = board.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Grove,
            Space::Copse,
            Space::TravelingPlayers,
            Space::Hollow,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .unwrap();
        board
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert_ne!(board.public.active_player, 0);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    web.advance_cpu().unwrap();
    let offer = web.view()["decision"].clone();
    assert_eq!(
        (offer["type"].as_str(), offer["player"].as_u64()),
        (Some("game_provider"), Some(0))
    );
    assert_eq!(offer["fields"], json!([{"kind":"farm","field":2}]));
    web.resolve_decision(
        &json!({"game_provider":offer["fields"],"decision_id":offer["decision_id"]}),
    )
    .unwrap();
    let feeding = web.view()["harvest"].clone();
    assert_eq!(feeding["phase"], "feeding");
    assert_eq!(feeding["preview"]["players"][0]["pet"], "boar");
    web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
    let breeding = web.view()["harvest"].clone();
    assert_eq!(breeding["phase"], "breeding");
    web.harvest(&json!({"decision_id":breeding["decision_id"],"cube_cutter":true,"breeding":BreedingPlan{births:vec![],before_birth:None}})).unwrap();
    let saved = web.export_save().unwrap();
    let replay = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(replay.public.round, 8);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&replay.save_json().unwrap()).unwrap(),
        saved["game"]
    );
}

#[test]
fn web_r4_cpu_owner_declines_without_exposing_or_spending_its_grain() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan, web::Session};
    use serde_json::{json, Value};
    let (board, last) = fixture(1, 1, true, None);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    web.play(&json!(last)).unwrap();
    let view = web.view();
    assert_eq!(view["decision"], Value::Null);
    assert_eq!(view["harvest"]["phase"], "feeding");
    let expected = board.public.players[1].supply.grain + 1;
    assert_eq!(
        view["harvest"]["preview"]["players"][1]["supply"]["grain"],
        expected
    );
    web.harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    assert_eq!(web.view()["harvest"]["phase"], "breeding");
    web.harvest(&json!({"breeding":BreedingPlan{births:vec![],before_birth:None}}))
        .unwrap();
    let result = web.export_save().unwrap();
    let replay = Game::load_json(&result["game"].to_string()).unwrap();
    assert_eq!(replay.public.round, 5);
    assert_eq!(replay.public.players[1].pet, None);
    assert!(matches!(
        replay.public.players[1].farm[2].tile,
        agricola_re_ai::model::Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    ));
    assert_eq!(
        serde_json::from_str::<Value>(&replay.save_json().unwrap()).unwrap(),
        result["game"]
    );
}

#[test]
fn b165_before_fields_preserves_c098_after_fields_and_replans_once() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan, web::Session};
    use serde_json::{json, Value};
    let (board, last) = fixture(0, 1, true, Some(0));
    assert!(board.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C098"));
    let mut original = Session::new(board.config.clone()).unwrap();
    let mut w = original.export_save().unwrap();
    w["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    original.import_save(&w).unwrap();
    original.play(&json!(last)).unwrap();
    let b165 = original.view()["decision"].clone();
    assert_eq!(b165["type"], "game_provider");
    for buy_boar in [false, true] {
        let mut branch = original.clone();
        branch.resolve_decision(&json!({"decision_id":b165["decision_id"],"game_provider":if buy_boar {b165["fields"].clone()} else {Value::Null}})).unwrap();
        let c098 = branch.view()["decision"].clone();
        assert_eq!(c098["type"], "cube_cutter");
        assert_ne!(b165["decision_id"], c098["decision_id"]);
        for cut in [false, true] {
            let mut web = branch.clone();
            web.resolve_decision(
                &json!({"decision_id":c098["decision_id"],"cube_cutter":true,"confirmed":cut}),
            )
            .unwrap();
            let feeding = web.view()["harvest"].clone();
            assert_eq!(feeding["phase"], "feeding");
            let preview = &feeding["preview"]["players"][0];
            assert_eq!(
                preview["pet"],
                if buy_boar { json!("boar") } else { Value::Null }
            );
            assert_eq!(
                preview["bonus_points"].as_i64().unwrap_or(0),
                i64::from(cut)
            );
            web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
            let breeding = web.view()["harvest"].clone();
            assert_eq!(breeding["phase"], "breeding");
            web.harvest(&json!({"decision_id":breeding["decision_id"],"cube_cutter":true,"breeding":BreedingPlan{births:vec![],before_birth:None}})).unwrap();
            let saved = web.export_save().unwrap();
            let replay = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(replay.public.round, 5);
            assert_eq!(
                serde_json::from_str::<Value>(&replay.save_json().unwrap()).unwrap(),
                saved["game"]
            );
        }
    }
}

#[test]
fn spending_last_card_grain_only_offers_rotation_when_real_seed_is_available() {
    use agricola_re_ai::card_field::{
        register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec,
    };
    use std::sync::Arc;
    for (remaining, seed) in [(1, 0), (2, 1), (1, 1)] {
        // The regular R4 worker sequence provides the real harvest boundary.
        // E070 itself is unregistered, so place a precisely described test
        // field at this boundary; don't treat the synthetic setup as a replay.
        let (mut board, last) = before_r4_last(false);
        Arc::make_mut(&mut board.card_set)
            .definitions
            .push(CardDefinition {
                id: "E070".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
                effects: vec![],
            });
        let player = &mut board.public.players[0];
        player.played_cards.push("E070".into());
        player.supply.vegetable = seed;
        register_card_field(player, CardFieldSpec::standard("E070")).unwrap();
        player.card_fields[0].slots[0] = Some(CardFieldPlanting {
            crop: CardFieldCrop::Grain,
            remaining,
        });
        let Transition::Paused(p) = board.apply_with_decisions(last).unwrap() else {
            panic!("B165 should offer before fields");
        };
        assert!(matches!(p.kind, PendingKind::GameProvider { .. }));
        let mut boars = AnimalPlan::discard_all(Animal::Boar, 1);
        boars.pet = true;
        boars.discard = 0;
        let step = board
            .resolve_pending_and_resume(PendingResolution::GameProvider {
                choice: Some(Choice {
                    payment: vec![GrainField::Card {
                        id: "E070".into(),
                        slot: 0,
                    }],
                    boars,
                }),
                refresh_plans: false,
            })
            .unwrap();
        if remaining == 1 && seed == 1 {
            let Transition::Paused(child) = step else {
                panic!("last grain with the other seed requires a choice");
            };
            let PendingKind::GameProviderCropRotation { event } = &child.kind else {
                panic!("wrong follow-up");
            };
            assert_eq!(
                (child.player, event.slot_index, event.removed_last_good),
                (0, 0, true)
            );
            assert_eq!(board.public.round, 4);
            assert_eq!(board.public.players[0].card_fields[0].slots[0], None);
            assert_eq!(board.public.players[0].supply.vegetable, 1);
            for sow in [false, true] {
                let mut branch = board.clone();
                assert!(matches!(
                    branch
                        .resolve_pending_and_resume(PendingResolution::GameProviderCropRotation {
                            sow_vegetable: sow
                        })
                        .unwrap(),
                    Transition::Completed
                ));
                assert_eq!(branch.public.round, 5);
                assert_eq!(
                    branch.public.players[0].card_fields[0].slots[0],
                    sow.then_some(CardFieldPlanting {
                        crop: CardFieldCrop::Vegetable,
                        remaining: 1
                    })
                );
                assert_eq!(
                    branch.public.players[0].supply.vegetable, 1,
                    "a paid seed followed by one ordinary harvested vegetable"
                );
            }
        } else {
            assert!(matches!(step, Transition::Completed));
            assert_eq!(board.public.round, 5);
            assert_eq!(board.public.players[0].card_fields[0].slots[0], None);
            assert_eq!(board.public.players[0].supply.vegetable, seed);
        }
    }
}

#[test]
fn same_pre_field_window_keeps_its_next_offer_before_refreshing_feeding() {
    use agricola_re_ai::harvest_window_and_adjacency::{
        HarvestDecisionChoice, HarvestDecisionOffer, HarvestSubStage, QueuedHarvestOffer,
    };
    let (mut board, last) = before_r4_last(false);
    board.enqueue_harvest_offer(QueuedHarvestOffer {
        offer: HarvestDecisionOffer {
            offer_id: "fixture-other-seat-pre-field".into(),
            card_id: "fixture-other-seat".into(),
            player: 1,
            stage: HarvestSubStage::FieldPhase,
            discard_down_to: vec![],
            follow_up: None,
            optional: true,
        },
        follow_up_choices: vec![],
    });
    let Transition::Paused(b165) = board.apply_with_decisions(last).unwrap() else {
        panic!("B165 first");
    };
    assert_eq!(b165.player, 0);
    assert!(matches!(b165.kind, PendingKind::GameProvider { .. }));
    let Transition::Paused(other) = board
        .resolve_pending_and_resume(PendingResolution::GameProvider {
            choice: None,
            refresh_plans: true,
        })
        .unwrap()
    else {
        panic!("same phase offer must remain before feeding");
    };
    assert_eq!(other.player, 1);
    assert!(other.id > b165.id);
    assert!(matches!(other.kind, PendingKind::HarvestDecisionWindow(_)));
    let Transition::Paused(feed) = board
        .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Decline,
            chosen_follow_up: None,
            sites: vec![],
        })
        .unwrap()
    else {
        panic!("B165 feeding refresh must survive");
    };
    assert_eq!(feed.player, 0);
    assert!(matches!(feed.kind, PendingKind::HarvestFeedingPlans));
    assert!(feed.id > other.id);
}

#[test]
fn b165_web_owner_is_not_stalled_by_another_seats_optional_c098() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan, web::Session};
    use serde_json::{json, Value};
    let (board, last) = fixture(0, 1, true, Some(1));
    assert!(board.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == "C098"));
    assert!(board.public.players[1].supply.food >= 1 && board.public.players[1].supply.wood >= 1);
    let mut original = Session::new(board.config.clone()).unwrap();
    let mut w = original.export_save().unwrap();
    w["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    original.import_save(&w).unwrap();
    original.play(&json!(last)).unwrap();
    let b165 = original.view()["decision"].clone();
    assert_eq!(b165["type"], "game_provider");
    for accept in [false, true] {
        let mut web = original.clone();
        web.resolve_decision(&json!({"decision_id":b165["decision_id"],"game_provider":if accept{b165["fields"].clone()}else{Value::Null}})).unwrap();
        let view = web.view();
        assert_eq!(
            view["decision"],
            Value::Null,
            "the other seat's C098 is never shown to the human"
        );
        let feeding = &view["harvest"];
        assert_eq!(feeding["phase"], "feeding");
        assert_eq!(
            feeding["preview"]["players"][1]["supply"]["wood"],
            board.public.players[1].supply.wood
        );
        assert_eq!(
            feeding["preview"]["players"][1]["supply"]["food"],
            board.public.players[1].supply.food
        );
        assert_eq!(
            feeding["preview"]["players"][1]["bonus_points"]
                .as_i64()
                .unwrap_or(0),
            0
        );
        assert_eq!(
            feeding["preview"]["players"][0]["pet"],
            if accept { json!("boar") } else { Value::Null }
        );
        web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
        let breeding = web.view()["harvest"].clone();
        web.harvest(&json!({"decision_id":breeding["decision_id"],"cube_cutter":true,"breeding":BreedingPlan{births:vec![],before_birth:None}})).unwrap();
        let saved = web.export_save().unwrap();
        let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(loaded.public.round, 5);
        assert_eq!(
            serde_json::from_str::<Value>(&loaded.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
}

#[test]
fn b165_only_joins_real_four_player_deals_in_candidate() {
    let mut counts = [0; 4];
    for players in [2, 3, 4] {
        let set = card_set_for_game(players, true);
        assert_eq!(set.definition("B165").is_some(), players == 4);
        for seed in 0..512 {
            let game = Game::with_cards(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                set.clone(),
            )
            .unwrap();
            let mut total = 0;
            for (seat, hand) in game.cards.hands.iter().enumerate() {
                if hand.iter().any(|id| id == "B165") {
                    counts[seat] += 1;
                    total += 1;
                }
            }
            assert!(total <= usize::from(players == 4));
        }
        assert!(card_set_for_game(players, false).definitions.is_empty());
    }
    assert!(counts.into_iter().all(|count| count > 0), "{counts:?}");
    eprintln!("B165 sampled deals by seat: {counts:?}");
}

#[test]
fn web_b165_manual_assignment_keeps_unallocatable_or_wrong_species_answer_atomic() {
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let (board, last) = before_r4_last(true);
    let mut original = Session::new(board.config.clone()).unwrap();
    let mut wrapper = original.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    original.import_save(&wrapper).unwrap();
    original.play(&json!(last)).unwrap();
    let offer = original.view()["decision"].clone();
    for (animal, pet, cook, discard, ok) in [
        (Animal::Sheep, true, 0, 0, false),
        (Animal::Boar, false, 0, 0, false),
        (Animal::Boar, true, 0, 1, false),
        (Animal::Boar, false, 1, 0, false), // owner has no fireplace
        (Animal::Boar, false, 0, 1, true),
        (Animal::Boar, true, 0, 0, true),
    ] {
        let mut web = original.clone();
        let mut plan = AnimalPlan::discard_all(animal, discard);
        plan.pet = pet;
        plan.cook = cook;
        let reply = json!({"decision_id":offer["decision_id"], "game_provider":offer["fields"], "boars":plan});
        let answer = web.resolve_decision(&reply);
        assert_eq!(answer.is_ok(), ok, "{reply}: {answer:?}");
        if ok {
            let feeding = web.view()["harvest"].clone();
            assert_eq!(
                feeding["preview"]["players"][0]["pet"],
                if pet { json!("boar") } else { Value::Null }
            );
        } else {
            assert_eq!(web.view(), original.view());
        }
    }
}

fn before_r7_mixed_boars(mud_patch: bool) -> (Game, Action) {
    for seed in 0..128 {
        let deck = card_set_for_game(4, true);
        let mut hands = vec![vec!["B165".into()], vec![], vec![], vec![]];
        if mud_patch {
            hands[0].push("A011".into());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = deck
                .definitions
                .iter()
                .filter(|c| c.id != "B165" && (!mud_patch || c.id != "A011") && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    pool.by_ref()
                        .take(
                            7 - usize::from(
                                seat == 0 && (kind == CardKind::Occupation || mud_patch),
                            ),
                        )
                        .map(|c| c.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed,
                ..Config::default()
            },
            deck,
            hands,
            1,
        )
        .unwrap();
        while game.public.round <= 7 {
            let active = game.public.active_player;
            let first = game.public.workers_placed[active] == 0;
            let planned = if active == 0 {
                match (game.public.round, first) {
                    (1, true) => Some((
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "B165".into(),
                        },
                    )),
                    (1..=3, false) => Some((
                        Space::Farmland,
                        Detail::Plow {
                            cell: usize::from(game.public.round) + 1,
                        },
                    )),
                    (2 | 3, true) => Some((Space::GrainSeeds, Detail::None)),
                    (4, true) => Some((Space::GrainSeeds, Detail::None)),
                    (4, false) => Some((
                        Space::GrainUtilization,
                        Detail::Sow {
                            plantings: (2..=4)
                                .map(|cell| Plant {
                                    cell,
                                    crop: Crop::Grain,
                                    extra: false,
                                })
                                .collect(),
                            bake: 0,
                        },
                    )),
                    (5, true) => Some((Space::ClayPit, Detail::None)),
                    (5, false) => Some((
                        Space::MajorImprovement,
                        Detail::Buy {
                            improvement: agricola_re_ai::model::Improvement::Fireplace2,
                            instant_bake: 0,
                        },
                    )),
                    (6, true) => Some((Space::Forest, Detail::None)),
                    (7, true) if mud_patch => Some((
                        Space::MeetingPlace,
                        Detail::PlayMinor {
                            card_id: "A011".into(),
                        },
                    )),
                    (6, false) => Some((
                        Space::FarmExpansion,
                        Detail::Build {
                            rooms: vec![],
                            stables: vec![10],
                        },
                    )),
                    _ => None,
                }
            } else {
                None
            };
            let action = if let Some((space, detail)) = planned {
                Action { space, detail }
            } else {
                let space = [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::ReedBank,
                    Space::Grove,
                    Space::Copse,
                    Space::TravelingPlayers,
                    Space::Hollow,
                    Space::MeetingPlace,
                    Space::ResourceMarket,
                ]
                .into_iter()
                .find(|s| game.legal_spaces().contains(s))
                .unwrap();
                Action {
                    space,
                    detail: Detail::None,
                }
            };
            if game.public.round == 7 && game.public.workers_placed.iter().sum::<u8>() == 7 {
                assert_eq!(game.public.active_player, 0);
                return (game, action);
            }
            if mud_patch
                && game.public.round == 4
                && game.public.workers_placed.iter().sum::<u8>() == 7
            {
                let Ok(Transition::Paused(_)) = game.apply_with_decisions(action) else {
                    break;
                };
                game.resolve_pending_and_resume(PendingResolution::GameProvider {
                    choice: Some(Choice {
                        payment: vec![GrainField::Farm(2)],
                        boars: AnimalPlan::discard_all(Animal::Boar, 1),
                    }),
                    refresh_plans: false,
                })
                .unwrap();
            } else if game.apply(action).is_err() {
                break;
            }
        }
    }
    panic!("no R7 mixed-boar match");
}

#[test]
fn b165_web_mixed_boars_uses_real_stable_and_fireplace_then_replays() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan, web::Session};
    use serde_json::{json, Value};
    let (board, last) = before_r7_mixed_boars(false);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut wrapper = web.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&wrapper).unwrap();
    web.play(&json!(last)).unwrap();
    let offer = web.view()["decision"].clone();
    assert_eq!(offer["type"], "game_provider");
    assert_eq!(offer["fields"].as_array().unwrap().len(), 3);
    assert_eq!(offer["can_cook"], true);
    let old_food = board.public.players[0].supply.food;
    let mut plan = AnimalPlan::discard_all(Animal::Boar, 0);
    plan.to_stables.push(10);
    plan.cook = 1;
    web.resolve_decision(
        &json!({"decision_id":offer["decision_id"],"game_provider":offer["fields"],"boars":plan}),
    )
    .unwrap();
    let feeding = web.view()["harvest"].clone();
    assert_eq!(feeding["phase"], "feeding");
    let owner = &feeding["preview"]["players"][0];
    assert_eq!(owner["pet"], Value::Null);
    assert_eq!(owner["farm"][10]["stable_animal"], "boar");
    assert_eq!(owner["supply"]["food"], old_food + 2);
    web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
    let breed = web.view()["harvest"].clone();
    web.harvest(&json!({"decision_id":breed["decision_id"],"cube_cutter":true,"breeding":BreedingPlan{births:vec![],before_birth:None}})).unwrap();
    let saved = web.export_save().unwrap();
    let replay = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(replay.public.round, 8);
    assert_eq!(replay.public.players[0].animal_count(Animal::Boar), 1);
    assert_eq!(
        serde_json::from_str::<Value>(&replay.save_json().unwrap()).unwrap(),
        saved["game"]
    );
}

#[test]
fn b165_web_last_grain_payment_opens_a011_housing_but_does_not_allow_overfill() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let (board, last) = before_r7_mixed_boars(true);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    web.play(&json!(last)).unwrap();
    let offer = web.view()["decision"].clone();
    let mud = offer["housing"]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["id"] == "A011")
        .unwrap();
    assert_eq!(mud["capacity"], 0);
    assert_eq!(mud["released_fields"], json!([2]));
    let plan = |quantity, cook| {
        json!({
            "animal":"boar","to_pastures":[],"to_stables":[],"to_cards":[{"card_id":"A011","quantity":quantity}],
            "pet":false,"cook":cook,"discard":0
        })
    };
    assert!(web.resolve_decision(&json!({"decision_id":offer["decision_id"],"game_provider":offer["fields"],"boars":plan(2,0)})).is_err());
    assert_eq!(web.view()["decision"], offer);
    web.resolve_decision(&json!({"decision_id":offer["decision_id"],"game_provider":offer["fields"],"boars":plan(1,1)})).unwrap();
    let view = web.view();
    assert_eq!(view["harvest"]["phase"], "feeding");
    let holdings = view["harvest"]["preview"]["players"][0]["card_animal_holdings"]
        .as_array()
        .unwrap();
    assert_eq!(
        holdings.iter().find(|h| h["card_id"] == "A011").unwrap()["animals"],
        json!(["boar"])
    );
}

#[test]
#[ignore = "generate private chromium fixtures for both R7 housing modes"]
fn export_b165_mixed_browser_fixtures() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for mud_patch in [false, true] {
        let (board, last) = before_r7_mixed_boars(mud_patch);
        let mut web = Session::new(board.config.clone()).unwrap();
        let mut save = web.export_save().unwrap();
        save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
        web.import_save(&save).unwrap();
        println!(
            "B165_MIXED_FIXTURE={}",
            json!({"save_text":web.export_save().unwrap().to_string(), "space":last.space, "mud_patch":mud_patch})
        );
    }
}

#[test]
fn b165_four_player_cpu_passes_pending_harvest_and_finishes_round_fourteen() {
    use agricola_re_ai::engine::RecordedAction;
    use agricola_re_ai::policy::{play_to_end, CardChoiceDetails, GreedyPolicy, RandomPolicy};
    let (ready, last) = before_r7_mixed_boars(false);
    for policy in [
        &GreedyPolicy as &dyn agricola_re_ai::policy::SpacePolicy,
        &RandomPolicy,
    ] {
        let mut board = ready.clone();
        let start_events = board.log.events.len();
        board.apply(last.clone()).unwrap();
        assert_eq!(board.public.round, 8);
        assert!(board.log.events[start_events..]
            .iter()
            .any(|event| matches!(
                serde_json::from_value::<RecordedAction>(event.payload.clone()),
                Ok(RecordedAction::PendingResolution {
                    resolution: PendingResolution::GameProvider { choice: None, .. },
                    ..
                })
            )));
        play_to_end(&mut board, policy, &CardChoiceDetails).unwrap();
        assert_eq!(board.public.round, 14);
        assert!(board.public.finished);
        let save = board.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}
