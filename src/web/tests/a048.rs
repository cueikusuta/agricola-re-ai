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

#[test]
fn a048_real_web_exchange_resumes_other_seat_c081_after_scan_once() {
    use crate::card_stack::{get_stack, CardStackToken};
    use crate::model::Good;

    let set = card_set_for_game(2, true);
    assert!(set.definition("A048").is_some());
    assert!(set.definition("C081").is_some());
    let mut hands = vec![vec!["A048".to_owned()], vec!["C081".to_owned()]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !matches!(card.id.as_str(), "A048" | "C081"));
        for hand in &mut hands {
            let used = usize::from(kind == CardKind::MinorImprovement);
            hand.extend(deck.by_ref().take(7 - used).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 4802,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space| {
        a129_use_space(game, seat, space, Detail::None);
    };
    work(&mut game, 0, Space::Forest);
    work(&mut game, 1, Space::ClayPit);
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A048".into(),
        },
    );
    work(&mut game, 1, Space::ReedBank);
    assert_eq!(game.public.round, 2);
    a129_use_space(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![4],
        },
    );
    work(&mut game, 1, Space::Forest);
    work(&mut game, 0, Space::DayLaborer);
    work(&mut game, 1, Space::Fishing);
    assert_eq!(game.public.players[0].supply.wood, 0);
    // The second seat obtains real wood, clay, reed and stone for C081.
    // Until Quarry has been revealed, take Forest every round so its
    // next untaken pile is exactly 6, not a synthetic accumulation.
    while !game.legal_spaces().contains(&Space::WesternQuarry) {
        assert!(game.public.round < 8);
        work(&mut game, 0, Space::DayLaborer);
        work(&mut game, 1, Space::Forest);
        work(&mut game, 0, Space::ClayPit);
        work(&mut game, 1, Space::Fishing);
    }
    work(&mut game, 0, Space::DayLaborer);
    work(&mut game, 1, Space::WesternQuarry);
    work(&mut game, 0, Space::ClayPit);
    a129_use_space(
        &mut game,
        1,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C081".into(),
        },
    );
    assert_eq!(game.public.active_player, 1);
    work(&mut game, 1, Space::Fishing);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.accumulations[&Space::Forest], 6);
    let markers = |game: &Game| {
        get_stack(&game.public.card_stacks, 1, "C081")
            .map(|stack| stack.count(&CardStackToken::Good(Good::Wood)))
            .unwrap_or(0)
    };
    assert_eq!(markers(&game), 2);
    let owner_wood = game.public.players[1].supply.wood;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a048_wood_exchange");
    assert_eq!(offer["wood_deposited"], 6);
    assert_eq!(offer["optional"], true);
    // C081 belongs to a different seat, and its scan has not yet run
    // while the active player's After-phase choice is pending.
    assert_eq!(markers(&session.game), 2);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], offer);
    for exchange in [false, true] {
        let mut native = restored.game.clone();
        native
            .resolve_pending_and_resume(PendingResolution::AfterWoodDepositThresholdExchange {
                exchange,
            })
            .unwrap();
        assert_eq!(native.public.players[1].supply.wood, owner_wood + 1);
        assert_eq!(markers(&native), 1);
        assert_eq!(
            native.public.players[0].supply.wood,
            6 - u32::from(exchange)
        );
        assert_eq!(
            Game::load_json(&native.save_json().unwrap())
                .unwrap()
                .public,
            native.public
        );

        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"], "exchange": exchange
            }))
            .unwrap();
        assert_eq!(markers(&branch.game), 1);
        assert_eq!(
            branch.game.public.players[0].supply.wood,
            6 - u32::from(exchange)
        );
        assert_session_replay(&mut branch);
    }
}

// Deal both cards from the official pool and pay each printed cost on real
// actions. Leave Forest untouched in round 2, reaching six deposited wood.
fn a048_wood_companion_r3(companion: &str, players: usize, leave_forest: bool) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("A048").is_some());
    assert!(set.definition(companion).is_some());
    let mut hands = vec![Vec::new(); players];
    hands[0] = vec!["A048".to_owned(), companion.to_owned()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A048" && card.id != companion);
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 4802,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space| {
        a129_use_space(game, seat, space, Detail::None);
    };
    let first = [Space::ClayPit, Space::ReedBank, Space::Fishing];
    let second = [Space::DayLaborer, Space::Hollow, Space::TravelingPlayers];
    work(&mut game, 0, Space::Forest);
    for seat in 1..players {
        work(&mut game, seat, first[seat - 1]);
    }
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A048".into(),
        },
    );
    for seat in 1..players {
        work(&mut game, seat, second[seat - 1]);
    }
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: companion.into(),
        },
    );
    for seat in 1..players {
        let space = if seat == 1 && !leave_forest {
            Space::Forest
        } else {
            first[seat - 1]
        };
        work(&mut game, seat, space);
    }
    a129_use_space(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![4],
        },
    );
    for seat in 1..players {
        work(&mut game, seat, second[seat - 1]);
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(
        game.public.accumulations[&Space::Forest],
        if leave_forest { 6 } else { 3 }
    );
    game
}

#[test]
fn a048_real_web_wood_companions_keep_each_owner_choice() {
    // A164 is a four-player occupation; never inject it into a 2p deck.
    for (companion, companion_key, players) in
        [("A108", "a108_exchange", 2), ("A164", "a164_exchange", 4)]
    {
        let game = a048_wood_companion_r3(companion, players, true);
        let food_before = game.public.players[0].supply.food;
        let mut initial = Session::new(game.config.clone()).unwrap();
        initial.game = game;
        for order_first in [false, true] {
            for (a048_take, companion_take) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let mut trial = initial.clone();
                trial
                    .play(&json!({"space":Space::Forest,"detail":Detail::None}))
                    .unwrap();
                let (mut saw_a048, mut saw_companion) = (false, false);
                for _ in 0..4 {
                    let decision = trial.view()["decision"].clone();
                    if decision.is_null() {
                        break;
                    }
                    let mut answer = json!({"decision_id":decision["decision_id"]});
                    match decision["type"].as_str().unwrap() {
                        "a108_trigger_order" => {
                            let cards = decision["cards"].as_array().unwrap();
                            assert_eq!(cards.len(), 2);
                            assert!(cards.iter().any(|card| card == "A048"));
                            assert!(cards.iter().any(|card| card == companion));
                            let first = if order_first { 1 } else { 0 };
                            answer["order"] = json!([first, 1 - first]);
                        }
                        "a048_wood_exchange" => {
                            assert!(!saw_a048);
                            saw_a048 = true;
                            assert_eq!(decision["optional"], true);
                            answer["exchange"] = json!(a048_take);
                        }
                        kind if kind == companion_key => {
                            assert!(!saw_companion);
                            saw_companion = true;
                            answer[companion_key] = json!(companion_take);
                        }
                        kind => panic!("unexpected wood companion choice {kind}"),
                    }
                    trial.resolve_decision(&answer).unwrap();
                }
                assert!(
                    saw_a048 && saw_companion,
                    "neither owner choice may be defaulted"
                );
                assert!(trial.view()["decision"].is_null());
                let owner = &trial.game.public.players[0];
                assert_eq!(
                    owner.supply.wood,
                    6 - u32::from(a048_take) - u32::from(companion_take)
                );
                assert_eq!(
                    owner.supply.food,
                    food_before
                        + 3 * u32::from(a048_take)
                        + if companion == "A108" {
                            2 * u32::from(companion_take)
                        } else {
                            0
                        }
                );
                assert_eq!(
                    owner.animal_count(Animal::Sheep),
                    u32::from(companion == "A164" && companion_take)
                );
                assert_eq!(
                    trial
                        .game
                        .public
                        .accumulations
                        .get(&Space::Forest)
                        .copied()
                        .unwrap_or(0),
                    u32::from(companion_take)
                );
                assert_session_replay(&mut trial);
            }
        }
    }
}

#[test]
fn a048_real_web_a108_last_worker_keeps_both_choices_before_harvest() {
    let mut game = a048_wood_companion_r3("A108", 2, false);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::MeetingPlace, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 4);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.accumulations[&Space::Forest], 6);
    let food_before = game.public.players[0].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let (mut threshold, mut mushroom) = (false, false);
    for _ in 0..4 {
        let decision = session.view()["decision"].clone();
        if decision.is_null() {
            break;
        }
        let id = decision["decision_id"].as_u64().unwrap();
        match decision["type"].as_str().unwrap() {
            "a108_trigger_order" => session
                .resolve_decision(&json!({
                    "decision_id":id,"order":[1,0]
                }))
                .unwrap(),
            "a048_wood_exchange" => {
                assert!(!threshold);
                threshold = true;
                assert_eq!(decision["optional"], true);
                session
                    .resolve_decision(&json!({
                        "decision_id":id,"exchange":true
                    }))
                    .unwrap();
            }
            "a108_exchange" => {
                assert!(!mushroom);
                mushroom = true;
                session
                    .resolve_decision(&json!({
                        "decision_id":id,"a108_exchange":true
                    }))
                    .unwrap();
            }
            kind => panic!("unexpected final wood choice {kind}"),
        }
    }
    assert!(threshold && mushroom);
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("feeding must follow both timber choices");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[0].supply.wood, 4);
    assert_eq!(projected.players[0].supply.food, food_before + 5);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("breeding must follow feeding");
    };
    let projected = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_session_replay(&mut session);
}
