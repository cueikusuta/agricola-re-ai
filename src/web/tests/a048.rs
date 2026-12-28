use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_set_for_game, verified_basic_card_set, CardEffect, CardKind};
use std::collections::BTreeSet;

fn a048_real_web_r2(owner: usize) -> Game {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("A048").is_some(),
        "A048 must be in the canonical 2-player pool"
    );
    let basic = verified_basic_card_set(2).expect("verified basic 2-player set");
    let basic_ids: BTreeSet<&str> = basic.definitions.iter().map(|c| c.id.as_str()).collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[owner].push("A048".to_owned());

    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut candidates: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == kind
                    && card.id != "A048"
                    && basic_ids.contains(card.id.as_str())
                    && card.effects.iter().all(|effect| {
                        matches!(
                            effect,
                            CardEffect::OnPlayGain { .. }
                                | CardEffect::EndGameBonus { .. }
                                | CardEffect::AfterWorkerGain { .. }
                                | CardEffect::StartRoundGain { .. }
                                | CardEffect::Prerequisite { .. }
                        )
                    })
            })
            .map(|card| card.id.clone())
            .collect();
        for card in &set.definitions {
            if card.kind == kind
                && card.id != "A048"
                && basic_ids.contains(card.id.as_str())
                && !candidates.contains(&card.id)
            {
                candidates.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == kind && card.id != "A048" && !candidates.contains(&card.id) {
                candidates.push(card.id.clone());
            }
        }
        let mut iter = candidates.into_iter();
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(iter.by_ref().take(7 - have));
        }
    }

    let other = 1 - owner;
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 4802,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    a129_use_space(&mut game, owner, Space::Forest, Detail::None);
    a129_use_space(&mut game, other, Space::Fishing, Detail::None);
    a129_use_space(
        &mut game,
        owner,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A048".into(),
        },
    );
    a129_use_space(&mut game, other, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, owner);
    assert_eq!(game.public.players[owner].supply.wood, 2);
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "A048"));
    game
}

#[test]
fn a048_web_optional_exchange_nonfinal_and_final_harvest_with_replay() {
    for final_worker in [false, true] {
        let mut game = a048_real_web_r2(0);
        if final_worker {
            for round in 2..=3 {
                a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
                a129_use_space(&mut game, 1, Space::Forest, Detail::None);
                a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
                a129_use_space(
                    &mut game,
                    1,
                    if round == 3 {
                        Space::MeetingPlace
                    } else {
                        Space::Fishing
                    },
                    Detail::None,
                );
            }
            assert_eq!(game.public.round, 4);
            a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
            a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
            a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
        }
        assert_eq!(game.will_harvest_after_work(), final_worker);
        let before_public = game.public.clone();
        let before_food = game.public.players[0].supply.food;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space": Space::Forest, "detail": Detail::None}))
            .unwrap();
        let mut offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "a048_wood_exchange");
        assert_eq!(offer["player"], 0);
        assert_eq!(offer["source_card"], "A048");
        assert_eq!(offer["wood_deposited"], 3);
        assert_eq!(offer["wood_after"], 5);
        assert_eq!(offer["wood_cost"], 1);
        assert_eq!(offer["food"], 3);
        assert_eq!(offer["optional"], true);
        assert_eq!(offer["cancellable"], final_worker);

        if final_worker {
            assert!(session.export_save().is_err());
            let cancel_id = offer["decision_id"].as_u64().unwrap();
            session
                .resolve_decision(&json!({"decision_id": cancel_id, "cancel": true}))
                .unwrap();
            assert!(session.pending.is_none());
            assert!(session.view()["decision"].is_null());
            assert_eq!(session.game.public, before_public);
            session
                .play(&json!({"space": Space::Forest, "detail": Detail::None}))
                .unwrap();
            offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "a048_wood_exchange");
            assert_eq!(offer["cancellable"], true);
        } else {
            let saved = session.export_save().unwrap();
            let mut restored = Session::new(session.game.config.clone()).unwrap();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            session = restored;
        }

        let id = offer["decision_id"].as_u64().unwrap();
        let mut invalid_inputs = vec![
            json!({"decision_id": id + 1, "exchange": true}),
            json!({"decision_id": id, "exchange": true, "food": 100}),
            json!({"decision_id": id, "exchange": null}),
            json!({"decision_id": id}),
        ];
        if !final_worker {
            invalid_inputs.push(json!({"decision_id": id, "cancel": true}));
        }
        for invalid in invalid_inputs {
            assert!(session.resolve_decision(&invalid).is_err());
            assert_eq!(session.view()["decision"], offer);
        }

        for exchange in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id": id, "exchange": exchange}))
                .unwrap();
            assert!(branch.view()["decision"].is_null());
            if final_worker {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("manual feeding expected after A048 pre-harvest choice");
                };
                let projected = work.preview(&branch.game, None).unwrap();
                assert_eq!(projected.players[0].supply.wood, 5 - u32::from(exchange));
                assert_eq!(
                    projected.players[0].supply.food,
                    before_food + 3 * u32::from(exchange)
                );
                branch
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap();
                let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                    panic!("manual breeding expected after feeding");
                };
                let projected = work.preview(&branch.game, Some(feeding)).unwrap();
                branch
                    .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
                    .unwrap();
                assert_eq!(branch.game.public.round, 5);
                assert_eq!(
                    branch.game.public.players[0].supply.wood,
                    5 - u32::from(exchange)
                );
            } else {
                assert_eq!(
                    branch.game.public.players[0].supply.wood,
                    5 - u32::from(exchange)
                );
                assert_eq!(
                    branch.game.public.players[0].supply.food,
                    before_food + 3 * u32::from(exchange)
                );
            }
            assert_session_replay(&mut branch);
        }
    }
}

#[test]
fn a048_web_below_threshold_and_mandatory_seven_plus_without_extra_choice() {
    // Below 5 wood after deposit: no offer, no exchange.
    {
        let mut game = a048_real_web_r2(0);
        a129_use_space(
            &mut game,
            0,
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![4],
            },
        );
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.wood, 0);
        let before_food = game.public.players[0].supply.food;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space": Space::Forest, "detail": Detail::None}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        assert_eq!(session.game.public.players[0].supply.wood, 3);
        assert_eq!(session.game.public.players[0].supply.food, before_food);
        assert_session_replay(&mut session);
    }

    // 7+ wood after deposit: mandatory 1 wood -> 3 food without pausing.
    {
        let mut game = a048_real_web_r2(0);
        a129_use_space(&mut game, 0, Space::Forest, Detail::None);
        a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.wood, 5);
        let before_food = game.public.players[0].supply.food;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space": Space::Forest, "detail": Detail::None}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        assert_eq!(session.game.public.players[0].supply.wood, 7);
        assert_eq!(session.game.public.players[0].supply.food, before_food + 3);
        assert_session_replay(&mut session);
    }
}

#[test]
fn a048_web_cpu_owner_nonfinal_and_pre_harvest() {
    // Non-final CPU turn: advance_cpu resolves CPU's optional A048 with decline default.
    {
        let mut game = a048_real_web_r2(1);
        let food_before = game.public.players[1].supply.food;
        let step = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(
            step,
            Transition::Paused(ref pending)
                if pending.player == 1
                    && matches!(
                        pending.kind,
                        PendingKind::AfterWoodDepositThresholdExchange {
                            wood_deposited: 3,
                            wood_after: 5,
                            ..
                        }
                    )
        ));
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.view()["decision"].is_null());
        session.advance_cpu().unwrap();
        assert!(!session.game.has_pending());
        assert_eq!(session.game.public.active_player, 0);
        assert_eq!(session.game.public.players[1].supply.wood, 5);
        assert_eq!(session.game.public.players[1].supply.food, food_before);
        assert_session_replay(&mut session);
    }

    // Final-worker CPU turn before harvest: queue_or_apply stages PostWorkSequence and hands harvest to seat 0.
    {
        let mut game = a048_real_web_r2(1);
        for round in 2..=3 {
            a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
            a129_use_space(&mut game, 0, Space::Forest, Detail::None);
            a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
            a129_use_space(
                &mut game,
                0,
                if round == 3 {
                    Space::MeetingPlace
                } else {
                    Space::Fishing
                },
                Detail::None,
            );
        }
        assert_eq!(game.public.round, 4);
        a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 0, Space::Fishing, Detail::None);
        assert_eq!(game.public.active_player, 1);
        assert!(game.will_harvest_after_work());
        let food_before = game.public.players[1].supply.food;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .queue_or_apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("manual feeding expected after CPU A048 pre-harvest action");
        };
        let HarvestWork::PostWorkSequence { answers, .. } = work else {
            panic!("expected CPU A048 PostWorkSequence");
        };
        assert_eq!(
            answers.as_slice(),
            &[PendingResolution::AfterWoodDepositThresholdExchange { exchange: false }]
        );
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(projected.players[1].supply.wood, 5);
        assert_eq!(projected.players[1].supply.food, food_before);
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding expected after feeding");
        };
        let projected = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert_eq!(session.game.public.players[1].supply.wood, 5);
        assert_session_replay(&mut session);
    }
}
