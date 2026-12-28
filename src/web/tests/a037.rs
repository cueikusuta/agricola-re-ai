use super::replay::assert_session_replay;
use super::*;

fn e013_web_ordinary_renovation_fixture(extra_minor: &str) -> (Game, FreeAction) {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundCard};

    let cards = card_set_for_game(4, true);

    let ids = ["D081", "B016", "E013", "D111", extra_minor];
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
                (0 | 1, CardKind::Occupation) => 6,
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
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: extra_minor.into(),
        },
    );
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(&mut game, 0, Space::Forest, Detail::None);
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    (game, free)
}

#[test]
fn a037_web_e013_granted_renovation_preserves_pending_save_and_worker() {
    let (game, free) = e013_web_ordinary_renovation_fixture("A037");
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session.free(&json!({"action":free})).unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let mut indices = (0..order["cards"].as_array().unwrap().len()).collect::<Vec<_>>();
    let first = indices
        .iter()
        .position(|&i| order["cards"][i] == "A037")
        .unwrap();
    indices.swap(0, first);
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"], "order":indices,
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    let paused = session.export_save().unwrap();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], exchange);
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"], "confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"], "stable_cell":null,
            }))
            .unwrap();
        let after = &branch.game.public;
        assert_eq!(after.workers_placed, before.workers_placed);
        assert_eq!(after.used, before.used);
        assert_eq!(after.players[0].house, crate::model::House::Stone);
        assert_eq!(
            after.players[0].supply.wood,
            before.players[0].supply.wood - u32::from(confirmed)
        );
        assert_eq!(
            after.players[0].supply.grain,
            before.players[0].supply.grain + u32::from(confirmed)
        );
        assert_eq!(
            after.players[0].bonus_points,
            before.players[0].bonus_points + i32::from(confirmed)
        );
        assert_session_replay(&mut branch);
    }
}

#[test]
fn a037_web_terminal_non_harvest_renovation_preserves_ale_benches() {
    let mut game = crate::engine::renovation_followup_tests::a037_before_normal_renovation(true);
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in [5, 6, 7] {
        assert_eq!(game.public.round, round);
        let (first, detail) = if round == 6 {
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A029".into(),
                },
            )
        } else {
            (Space::DayLaborer, Detail::None)
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        let (second, detail) = if round == 5 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A104".into(),
                },
            )
        } else {
            (Space::ReedBank, Detail::None)
        };
        work(&mut game, 0, second, detail);
        work(
            &mut game,
            1,
            if round == 7 {
                Space::MeetingPlace
            } else {
                Space::Forest
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 8);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::GrainSeeds, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert!(!game.will_harvest_after_work());
    let before = game.public.players[0].clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space":Space::HouseRedevelopment,
            "detail":Detail::Renovate {bonus_improvement:None,instant_bake:0,pastures:vec![]},
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let index = |id: &str| cards.iter().position(|card| card == id).unwrap();
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"],"order":[index("A037"),index("B016"),index("D081")],
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"],"confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":null,
            }))
            .unwrap();
        let home = branch.view()["decision"].clone();
        assert_eq!(home["type"], "ale_benches");
        let paused = branch.export_save().unwrap();
        for pay in [false, true] {
            let mut finished = branch.clone();
            finished.import_save(&paused).unwrap();
            assert_eq!(finished.view()["decision"], home);
            finished
                .resolve_decision(&json!({
                    "decision_id":home["decision_id"],"ale_benches":pay,
                }))
                .unwrap();
            assert_eq!(finished.game.public.round, 9);
            let owner = &finished.game.public.players[0];
            assert_eq!(
                owner.supply.grain,
                before.supply.grain + u32::from(confirmed) - u32::from(pay)
            );
            assert_eq!(
                owner.bonus_points,
                before.bonus_points + i32::from(confirmed) + i32::from(pay)
            );
            assert_session_replay(&mut finished);
        }
    }
}

#[test]
fn a037_web_terminal_renovation_returns_to_manual_r7_harvest() {
    let mut game = crate::engine::renovation_followup_tests::a037_before_normal_renovation(false);
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    for round in [5, 6] {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::ClayPit);
        work(&mut game, 1, Space::Fishing);
        work(&mut game, 0, Space::ReedBank);
        work(
            &mut game,
            1,
            if round == 5 {
                Space::Forest
            } else {
                Space::MeetingPlace
            },
        );
    }
    assert_eq!(game.public.round, 7);
    work(&mut game, 1, Space::Forest);
    work(&mut game, 0, Space::DayLaborer);
    work(&mut game, 1, Space::Fishing);
    let before = game.public.players[0].clone();
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space":Space::HouseRedevelopment,
            "detail":Detail::Renovate {bonus_improvement:None,instant_bake:0,pastures:vec![]},
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let index = |id: &str| cards.iter().position(|card| card == id).unwrap();
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"],"order":[index("A037"),index("B016"),index("D081")],
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"],"confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":null,
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow terminal A037");
        };
        let projected = work.final_work_projection(&branch.game).unwrap();
        assert_eq!(
            projected.public.players[0].supply.grain,
            before.supply.grain + u32::from(confirmed)
        );
        assert_eq!(
            projected.public.players[0].supply.wood,
            before.supply.wood - u32::from(confirmed)
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding must follow");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&fed.players[0]);
        branch.harvest(&json!({"breeding":breeding})).unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            before.bonus_points + i32::from(confirmed)
        );
        assert_session_replay(&mut branch);
    }
}
