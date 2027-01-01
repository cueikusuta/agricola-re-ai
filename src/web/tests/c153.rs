use super::*;
use crate::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::json;

fn c153_decision(player: usize) -> PendingDecision {
    PendingDecision::new(
        7,
        player,
        PendingKind::Custom {
            source_card: "C153".into(),
            payload: json!({
                "type": "c153_pattern_maker_exchange",
                "actor_seat": 2,
                "from_house": "wood",
                "to_house": "clay"
            }),
        },
        "hash".into(),
        json!({}),
    )
}

#[test]
fn c153_web_answer_validates_owner_and_decision_id() {
    let pending = c153_decision(0);
    let id = pending.id;
    let accepted = c153_answer(&json!({"decision_id": id, "confirmed": true}), &pending, id)
        .expect("the owner can accept");
    assert_eq!(
        accepted,
        PendingResolution::Custom {
            payload: json!({"confirmed": true}),
        }
    );
    let declined = c153_answer(
        &json!({"decision_id": id, "confirmed": false}),
        &pending,
        id,
    )
    .expect("the owner can decline");
    assert_eq!(
        declined,
        PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        }
    );
    assert!(c153_answer(
        &json!({"decision_id": id + 1, "confirmed": true}),
        &pending,
        id,
    )
    .is_err());
    assert!(c153_answer(
        &json!({"decision_id": id, "confirmed": true, "extra": 1}),
        &pending,
        id,
    )
    .is_err());

    let cpu = c153_decision(1);
    assert!(c153_offer(&cpu, cpu.id).is_none());
    assert!(c153_answer(
        &json!({"decision_id": cpu.id, "confirmed": true}),
        &cpu,
        cpu.id,
    )
    .is_err());
}

fn c153_compound_renovation_ready(last: bool) -> Game {
    use crate::cards::{card_definition, card_set_for_game, CardKind};
    use crate::model::{Good, Improvement, RoundCard};

    let mut set = card_set_for_game(4, true);
    assert!(set.definition("C153").is_none(), "ordinary deal hold");
    set.definitions.push(card_definition("C153").unwrap());
    let mut hands = vec![
        vec!["C146".to_owned(), "C153".to_owned()],
        vec!["A037".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !["C146", "C153", "A037"].contains(&card.id.as_str())
        });
        for hand in &mut hands {
            let reserved = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..512)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                1,
            )
            .unwrap();
            (game.public.revealed[0] == RoundCard::MajorImprovement
                && game.hidden_round_deck.iter().rev().nth(3)
                    == Some(&RoundCard::HouseRedevelopment))
            .then_some(game)
        })
        .expect("real R1 major improvement / R5 renovation opening");
    let take = |game: &mut Game, seat, space| {
        a129_use_space(game, seat, space, Detail::None);
    };
    // R1: actor buys A037 legally, owner accumulates clay for C146's
    // required major improvement.
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::ClayPit);
    take(&mut game, 3, Space::Fishing);
    take(&mut game, 0, Space::Hollow);
    a129_use_space(
        &mut game,
        1,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A037".into(),
        },
    );
    take(&mut game, 2, Space::TravelingPlayers);
    take(&mut game, 3, Space::ReedBank);
    take(&mut game, 0, Space::DayLaborer);

    // R2: C146 entered from the dealt hand, one genuine placed pair.
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::Forest);
    take(&mut game, 3, Space::GrainSeeds);
    a129_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    take(&mut game, 1, Space::ClayPit);
    take(&mut game, 2, Space::Grove);
    take(&mut game, 3, Space::Fishing);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C146".into(),
            },
        })
        .unwrap()
    else {
        panic!("C146 must open its real pair-placement choice");
    };
    assert_eq!(offer.player, 0);
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
            pairs: vec![(Good::Wood, Good::Clay)],
        })
        .unwrap(),
        Transition::Completed
    );

    // R3: play C153 and collect its payment through normal Forest.
    take(&mut game, 1, Space::ClayPit);
    take(&mut game, 2, Space::Grove);
    take(&mut game, 3, Space::Fishing);
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C153".into(),
        },
    );
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::Copse);
    take(&mut game, 3, Space::TravelingPlayers);
    take(&mut game, 0, Space::Forest);

    for (seat, space) in [
        (1, Space::Forest),
        (2, Space::ClayPit),
        (3, Space::Fishing),
        (0, Space::TravelingPlayers),
        (1, Space::DayLaborer),
        (2, Space::Grove),
        (3, Space::ReedBank),
        (0, Space::Copse),
    ] {
        take(&mut game, seat, space);
    }
    assert_eq!(game.public.round, 5);
    if last {
        for (seat, space) in [
            (1, Space::Fishing),
            (2, Space::TravelingPlayers),
            (3, Space::ClayPit),
            (0, Space::DayLaborer),
            (1, Space::Hollow),
            (2, Space::Grove),
            (3, Space::ReedBank),
            (0, Space::Forest),
            (1, Space::Fishing),
            (2, Space::MeetingPlace),
            (3, Space::DayLaborer),
            (0, Space::ClayPit),
            (1, Space::Forest),
            (2, Space::TravelingPlayers),
            (3, Space::Grove),
            (0, Space::GrainSeeds),
            (2, Space::Forest),
            (3, Space::DayLaborer),
            (0, Space::ClayPit),
            (1, Space::Grove),
            (2, Space::ReedBank),
            (3, Space::GrainSeeds),
            (0, Space::Fishing),
        ] {
            take(&mut game, seat, space);
        }
        assert_eq!(game.public.round, 7);
    }
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.will_harvest_after_work(), last);
    assert!(game.public.players[0].supply.wood >= 2);
    assert!(game.public.players[1].supply.wood >= 1);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C153"));
    game
}

#[test]
fn c153_web_after_a037_and_c146_normal_and_final_worker() {
    use super::replay::assert_session_replay;
    use crate::cards::per_card_generated::c146::tests::stored_pairs;
    use crate::model::House;

    for last in [false, true] {
        let game = c153_compound_renovation_ready(last);
        let before = game.public.clone();
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        };
        assert!(session.try_cpu_candidate(&action));
        let claim = session.view()["decision"].clone();
        assert_eq!(claim["type"], "c146_claim_pair");
        assert_eq!(claim["player"], 0);
        for collect in [false, true] {
            let mut claimed = session.clone();
            claimed
                .resolve_decision(&json!({
                    "decision_id": claim["decision_id"],
                    "pair": collect.then(|| json!(["wood", "clay"])),
                }))
                .unwrap();
            let offer = claimed.view()["decision"].clone();
            assert_eq!(offer["type"], "c153_pattern_maker_exchange");
            assert_eq!(offer["player"], 0);
            assert_eq!(offer["actor_seat"], 1);
            if !last {
                let saved = claimed.export_save().unwrap();
                claimed.import_save(&saved).unwrap();
                assert_eq!(claimed.view()["decision"], offer);
                assert_eq!(claimed.export_save().unwrap(), saved);
            }
            for confirmed in [false, true] {
                let mut trial = claimed.clone();
                trial
                    .resolve_decision(&json!({
                        "decision_id": offer["decision_id"],
                        "confirmed": confirmed,
                    }))
                    .unwrap();
                let preview = if last {
                    let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                        panic!("manual feeding must follow C153");
                    };
                    work.final_work_projection(&trial.game).unwrap().public
                } else {
                    trial.game.public.clone()
                };
                let owner = &preview.players[0];
                let actor = &preview.players[1];
                assert_eq!(actor.house, House::Clay);
                assert_eq!(actor.supply.clay, before.players[1].supply.clay - 2);
                assert_eq!(actor.supply.reed, before.players[1].supply.reed - 1);
                // The CPU A037 prefix uses its recorded decline policy.
                assert_eq!(actor.bonus_points, before.players[1].bonus_points);
                assert_eq!(
                    owner.supply.wood,
                    before.players[0].supply.wood + u32::from(collect) - 2 * u32::from(confirmed)
                );
                assert_eq!(
                    owner.supply.clay,
                    before.players[0].supply.clay + u32::from(collect)
                );
                assert_eq!(
                    owner.supply.grain,
                    before.players[0].supply.grain + u32::from(confirmed)
                );
                assert_eq!(
                    owner.supply.food,
                    before.players[0].supply.food + u32::from(confirmed)
                );
                assert_eq!(
                    owner.bonus_points,
                    before.players[0].bonus_points + i32::from(confirmed)
                );
                if last {
                    e132_finish_web_harvest(&mut trial, false);
                    assert_eq!(trial.game.public.round, 8);
                }
                assert_eq!(stored_pairs(&trial.game).is_empty(), collect);
                let order = trial
                    .game
                    .log
                    .events
                    .iter()
                    .filter_map(|event| {
                        if event.kind != "pending_resolution" {
                            return None;
                        }
                        match serde_json::from_value::<crate::engine::RecordedAction>(
                            event.payload.clone(),
                        )
                        .ok()?
                        {
                            crate::engine::RecordedAction::PendingResolution {
                                player,
                                resolution,
                                ..
                            } => match resolution {
                                PendingResolution::RenovationExchange { .. } => {
                                    Some((player, "A037"))
                                }
                                PendingResolution::ClaimPlacedResourcePair { .. } => {
                                    Some((player, "C146"))
                                }
                                PendingResolution::Custom { payload }
                                    if payload["confirmed"] == confirmed =>
                                {
                                    Some((player, "C153"))
                                }
                                _ => None,
                            },
                            _ => None,
                        }
                    })
                    .collect::<Vec<_>>();
                assert!(
                    order.ends_with(&[(1, "A037"), (0, "C146"), (0, "C153")]),
                    "{order:?}"
                );
                assert_session_replay(&mut trial);
            }
        }
    }
}

fn c153_free_renovation_ready() -> (Game, FreeAction) {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundCard};

    let mut cards = card_set_for_game(4, true);
    assert!(cards.definition("C153").is_none());
    cards
        .definitions
        .push(crate::cards::card_definition("C153").unwrap());
    let extra_minor = "A037";

    let ids = ["D081", "B016", "E013", "D111", extra_minor];
    let mut hands = vec![
        ids.map(str::to_owned).to_vec(),
        vec!["C153".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "C153"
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
                        card_id: "C153".into(),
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
fn c153_free_renovation_after_a037_and_stable_decline_replays() {
    use crate::model::House;

    let (game, free) = c153_free_renovation_ready();
    let before = game.public.clone();
    assert!(before.players[1].supply.wood >= 2);
    for confirmed in [false, true] {
        let mut trial = game.clone();
        let Transition::Paused(order) = trial.apply_free_with_transition(0, free.clone()).unwrap()
        else {
            panic!("free renovation must offer actor order");
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &order.kind else {
            panic!("expected the real A037/B016 order");
        };
        let mut chosen_order: Vec<_> = (0..triggers.len()).collect();
        let first = triggers.iter().position(|(id, _, _)| id == "A037").unwrap();
        chosen_order.swap(0, first);
        let step = trial
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        let exchange = trial.pending().unwrap();
        assert!(matches!(
            &exchange.kind,
            PendingKind::RenovationExchange { .. }
        ));
        let step = trial
            .resolve_pending_and_resume(PendingResolution::RenovationExchange { confirmed: true })
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        let stable = trial.pending().unwrap();
        assert!(matches!(
            &stable.kind,
            PendingKind::AfterRenovationBuildStable { .. }
        ));
        let decline = stable
            .headless_default_resolution()
            .expect("stable decline");
        let step = trial.resolve_pending_and_resume(decline).unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        let offer = trial.pending().unwrap();
        assert_eq!(offer.player, 1);
        assert!(offer.c153_pattern_maker_offer().is_some());
        let paused = trial.save_json().unwrap();
        trial = Game::load_json(&paused).unwrap();
        assert_eq!(trial.save_json().unwrap(), paused);
        let step = trial
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed": confirmed}),
            })
            .unwrap();
        assert_eq!(step, Transition::Completed);
        assert!(trial.pending().is_none());
        let after = &trial.public;
        assert_eq!(after.workers_placed, before.workers_placed);
        assert_eq!(after.used, before.used);
        assert_eq!(after.players[0].house, House::Stone);
        assert_eq!(
            after.players[0].supply.wood,
            before.players[0].supply.wood - 1
        );
        assert_eq!(
            after.players[0].supply.grain,
            before.players[0].supply.grain + 1
        );
        assert_eq!(
            after.players[0].bonus_points,
            before.players[0].bonus_points + 1
        );
        let owner = &after.players[1];
        assert_eq!(
            owner.supply.wood,
            before.players[1].supply.wood - 2 * u32::from(confirmed)
        );
        assert_eq!(
            owner.supply.grain,
            before.players[1].supply.grain + u32::from(confirmed)
        );
        assert_eq!(
            owner.supply.food,
            before.players[1].supply.food + u32::from(confirmed)
        );
        assert_eq!(
            owner.bonus_points,
            before.players[1].bonus_points + i32::from(confirmed)
        );
        let saved = trial.save_json().unwrap();
        let replayed = Game::load_json(&saved).unwrap();
        assert_eq!(replayed.public, trial.public);
        assert_eq!(replayed.save_json().unwrap(), saved);
    }
}
