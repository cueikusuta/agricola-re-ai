use super::*;
use crate::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::json;

fn d161_decision(player: usize) -> PendingDecision {
    PendingDecision::new(
        9,
        player,
        PendingKind::Custom {
            source_card: "D161".into(),
            payload: json!({
                "type": "d161_cabbage_buyer",
                "actor_seat": 2,
                "from_house": "wood",
                "to_house": "clay",
                "improvement_size": "None",
                "improvement_receipt": {"kind": "none"},
                "price": 3
            }),
        },
        "hash".into(),
        json!({}),
    )
}

#[test]
fn d161_web_answer_validates_owner_decision_id_and_shape() {
    let pending = d161_decision(0);
    let id = pending.id;
    let view = d161_offer(&pending, id).expect("the owner sees the offer");
    assert_eq!(view["price"], json!(3));
    assert_eq!(view["vegetable"], json!(1));
    assert_eq!(view["from_house"], json!("wood"));
    assert_eq!(view["to_house"], json!("clay"));
    assert_eq!(view["improvement_receipt"], json!({"kind": "none"}));

    let bought = d161_answer(&json!({"decision_id": id, "accept": true}), &pending, id)
        .expect("the owner can buy");
    assert_eq!(
        bought,
        PendingResolution::Custom {
            payload: json!({"accept": true}),
        }
    );
    let declined = d161_answer(&json!({"decision_id": id, "accept": false}), &pending, id)
        .expect("the owner can decline");
    assert_eq!(
        declined,
        PendingResolution::Custom {
            payload: json!({"accept": false}),
        }
    );
    assert!(d161_answer(
        &json!({"decision_id": id + 1, "accept": true}),
        &pending,
        id
    )
    .is_err());
    assert!(d161_answer(
        &json!({"decision_id": id, "accept": true, "extra": 1}),
        &pending,
        id
    )
    .is_err());
    assert!(d161_answer(&json!({"decision_id": id, "confirmed": true}), &pending, id).is_err());

    // Another seat never sees or answers the owner's purchase.
    let other = d161_decision(1);
    assert!(d161_offer(&other, other.id).is_none());
    assert!(d161_answer(
        &json!({"decision_id": other.id, "accept": true}),
        &other,
        other.id
    )
    .is_err());
}

fn d161_compound_final_worker_ready() -> Game {
    use crate::cards::{card_definition, card_set_for_game, CardKind};
    use crate::model::{Good, Improvement, RoundCard};

    let mut set = card_set_for_game(4, true);
    assert!(set.definition("C153").is_none(), "ordinary deal hold");
    assert!(set.definition("D161").is_none(), "ordinary deal hold");
    set.definitions.push(card_definition("C153").unwrap());
    set.definitions.push(card_definition("D161").unwrap());
    let mut hands = vec![
        vec!["D161".to_owned()],
        vec!["A037".to_owned()],
        vec!["C146".to_owned()],
        vec!["C153".to_owned()],
    ];
    let reserved = ["D161", "A037", "C146", "C153"];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(&card.id.as_str()));
        for hand in &mut hands {
            let count = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - count).map(|card| card.id.clone()));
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
    // R1: actor buys A037 legally; S2 gathers clay for Fireplace2; S3 plays C153; S0 plays D161.
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::ClayPit);
    a129_use_space(
        &mut game,
        3,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C153".into(),
        },
    );
    a129_use_space(
        &mut game,
        0,
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "D161".into(),
        },
    );
    a129_use_space(
        &mut game,
        1,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A037".into(),
        },
    );
    take(&mut game, 2, Space::Hollow);
    take(&mut game, 3, Space::Fishing);
    take(&mut game, 0, Space::DayLaborer);

    // R2: S2 buys Fireplace2; S1 gathers reed & clay; S3 gathers wood; S0 gathers food.
    take(&mut game, 1, Space::ReedBank);
    a129_use_space(
        &mut game,
        2,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    take(&mut game, 3, Space::Forest);
    take(&mut game, 0, Space::TravelingPlayers);
    take(&mut game, 1, Space::ClayPit);
    take(&mut game, 2, Space::Grove);
    take(&mut game, 3, Space::GrainSeeds);
    take(&mut game, 0, Space::DayLaborer);

    // R3: S2 plays C146 and places one genuine (Wood, Clay) pair.
    take(&mut game, 1, Space::Hollow);
    assert_eq!(game.public.active_player, 2);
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
    assert_eq!(offer.player, 2);
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
            pairs: vec![(Good::Wood, Good::Clay)],
        })
        .unwrap(),
        Transition::Completed
    );
    take(&mut game, 3, Space::TravelingPlayers);
    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::DayLaborer);
    take(&mut game, 2, Space::Fishing);
    take(&mut game, 3, Space::Copse);
    take(&mut game, 0, Space::GrainSeeds);

    // R4..R7: advance cleanly through harvest; S2 takes MeetingPlace in R6 so
    // S1's second worker in R7 is the true final placement before harvest.
    for (seat, space) in [
        (1, Space::Forest),
        (2, Space::ClayPit),
        (3, Space::Grove),
        (0, Space::Copse),
        (1, Space::GrainSeeds),
        (2, Space::ReedBank),
        (3, Space::Hollow),
        (0, Space::DayLaborer),
        (1, Space::DayLaborer),
        (2, Space::TravelingPlayers),
        (3, Space::ClayPit),
        (0, Space::Fishing),
        (1, Space::Hollow),
        (2, Space::Grove),
        (3, Space::ReedBank),
        (0, Space::Forest),
        (1, Space::DayLaborer),
        (2, Space::MeetingPlace),
        (3, Space::TravelingPlayers),
        (0, Space::ClayPit),
        (1, Space::Forest),
        (2, Space::Fishing),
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
    assert_eq!(game.public.active_player, 1);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D161"));
    assert!(game.public.players[2]
        .played_cards
        .iter()
        .any(|id| id == "C146"));
    assert!(game.public.players[3]
        .played_cards
        .iter()
        .any(|id| id == "C153"));
    assert!(game.public.players[0].supply.food >= 3);
    assert!(game.public.players[1].supply.clay >= 2);
    assert!(game.public.players[1].supply.reed >= 1);
    assert!(game.public.players[3].supply.wood >= 2);
    game
}

#[test]
fn d161_web_after_a037_and_cpu_c146_c153_final_worker_preserves_owner_choice_and_replays() {
    use super::replay::assert_session_replay;
    use crate::model::House;

    let game = d161_compound_final_worker_ready();
    let before = game.public.clone();
    let c146_pairs_before = game
        .public
        .card_storage(2, "C146")
        .map(|s| s.pairs.clone())
        .unwrap_or_default();
    assert!(!c146_pairs_before.is_empty());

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
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d161_cabbage_buyer");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["actor_seat"], 1);
    assert_eq!(offer["from_house"], "wood");
    assert_eq!(offer["to_house"], "clay");
    assert_eq!(offer["improvement_size"], "None");
    assert_eq!(offer["improvement_receipt"], json!({"kind": "none"}));
    assert_eq!(offer["price"], 3);

    for accept in [false, true] {
        let mut trial = session.clone();
        // D161 オファーは PostWorkSequence（収穫前の保留状態）のため export_save は不可。
        // ビュー上のオファーが同一であることを確認するのみとする（保存再演は
        // 回答後の e132_finish_web_harvest / assert_session_replay でカバー）。
        assert_eq!(trial.view()["decision"], offer);

        trial
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"],
                "accept": accept,
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
            panic!("manual feeding must follow D161");
        };
        let preview = work.final_work_projection(&trial.game).unwrap().public;
        let owner = &preview.players[0];
        let actor = &preview.players[1];
        let c146_owner = &preview.players[2];
        let c153_owner = &preview.players[3];
        assert_eq!(actor.house, House::Clay);
        assert_eq!(actor.supply.clay, before.players[1].supply.clay - 2);
        assert_eq!(actor.supply.reed, before.players[1].supply.reed - 1);
        assert_eq!(actor.bonus_points, before.players[1].bonus_points);
        assert_eq!(c146_owner.supply, before.players[2].supply);
        assert_eq!(c153_owner.supply, before.players[3].supply);
        assert_eq!(c153_owner.bonus_points, before.players[3].bonus_points);
        assert_eq!(
            preview
                .card_storage(2, "C146")
                .map(|s| s.pairs.clone())
                .unwrap_or_default(),
            c146_pairs_before
        );
        assert_eq!(
            owner.supply.food,
            before.players[0].supply.food - 3 * u32::from(accept)
        );
        assert_eq!(
            owner.supply.vegetable,
            before.players[0].supply.vegetable + u32::from(accept)
        );

        e132_finish_web_harvest(&mut trial, false);
        assert_eq!(trial.game.public.round, 8);
        let order = trial
            .game
            .log
            .events
            .iter()
            .filter_map(|event| {
                if event.kind != "pending_resolution" {
                    return None;
                }
                match serde_json::from_value::<crate::engine::RecordedAction>(event.payload.clone())
                    .ok()?
                {
                    crate::engine::RecordedAction::PendingResolution {
                        player, resolution, ..
                    } => match resolution {
                        PendingResolution::RenovationExchange { .. } => Some((player, "A037")),
                        PendingResolution::ClaimPlacedResourcePair { .. } => Some((player, "C146")),
                        PendingResolution::Custom { payload }
                            if payload.get("confirmed").is_some() =>
                        {
                            Some((player, "C153"))
                        }
                        PendingResolution::Custom { payload }
                            if payload.get("accept") == Some(&json!(accept)) =>
                        {
                            Some((player, "D161"))
                        }
                        _ => None,
                    },
                    _ => None,
                }
            })
            .collect::<Vec<_>>();
        assert!(
            order.ends_with(&[(1, "A037"), (2, "C146"), (3, "C153"), (0, "D161")]),
            "{order:?}"
        );
        assert_session_replay(&mut trial);
    }
}

fn d161_free_renovation_ready() -> (Game, crate::engine::FreeAction) {
    use crate::cards::{card_definition, card_set_for_game, CardKind};
    use crate::engine::FreeAction;
    use crate::model::{House, RoundCard};

    let mut cards = card_set_for_game(4, true);
    assert!(cards.definition("D161").is_none(), "ordinary deal hold");
    cards.definitions.push(card_definition("D161").unwrap());
    let extra_minor = "A037";
    let ids = ["D081", "B016", "E013", "D111", extra_minor];
    let mut hands = vec![
        ids.map(str::to_owned).to_vec(),
        vec!["D161".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "D161"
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
                        card_id: "D161".into(),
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
            let space = if round >= 2 {
                match seat + 1 {
                    1 => Space::DayLaborer,
                    3 => Space::Copse,
                    _ => space,
                }
            } else {
                space
            };
            work(&mut game, seat + 1, space, Detail::None);
        }
    }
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
        let space = match seat + 1 {
            1 => Space::DayLaborer,
            3 => Space::Copse,
            _ => space,
        };
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.players[0].house, House::Clay);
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
        let space = match seat + 1 {
            1 => Space::DayLaborer,
            3 => Space::Copse,
            _ => space,
        };
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[1].supply.food >= 3);
    let free = FreeAction::CardAnytime {
        card_id: "E013".into(),
        effect_index: 0,
        payload: crate::engine::AnytimePayload::Simple,
    };
    (game, free)
}

#[test]
fn d161_free_renovation_after_a037_and_stable_decline_replays() {
    use crate::model::House;

    let (game, free) = d161_free_renovation_ready();
    let before = game.public.clone();
    for accept in [false, true] {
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
        assert!(matches!(
            trial
                .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
                .unwrap(),
            Transition::Paused(_)
        ));
        let exchange = trial.pending().unwrap();
        assert!(matches!(
            &exchange.kind,
            PendingKind::RenovationExchange { .. }
        ));
        assert!(matches!(
            trial
                .resolve_pending_and_resume(PendingResolution::RenovationExchange {
                    confirmed: true
                })
                .unwrap(),
            Transition::Paused(_)
        ));
        let stable = trial.pending().unwrap();
        assert!(matches!(
            &stable.kind,
            PendingKind::AfterRenovationBuildStable { .. }
        ));
        let decline = stable
            .headless_default_resolution()
            .expect("stable decline");
        assert!(matches!(
            trial.resolve_pending_and_resume(decline).unwrap(),
            Transition::Paused(_)
        ));
        let offer = trial.pending().unwrap();
        assert_eq!(offer.player, 1);
        let (_, payload) = offer
            .d161_cabbage_buyer_offer()
            .expect("free renovation must open D161 owner choice");
        assert_eq!(payload["actor_seat"], json!(0));
        assert_eq!(payload["from_house"], json!("clay"));
        assert_eq!(payload["to_house"], json!("stone"));
        assert_eq!(payload["improvement_size"], json!("None"));
        assert_eq!(payload["improvement_receipt"], json!({"kind": "none"}));
        assert_eq!(payload["price"], json!(3));

        let paused = trial.save_json().unwrap();
        trial = Game::load_json(&paused).unwrap();
        assert_eq!(trial.save_json().unwrap(), paused);

        let step = trial
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"accept": accept}),
            })
            .unwrap();
        assert_eq!(step, Transition::Completed);
        assert!(trial.pending().is_none());
        let after = &trial.public;
        assert_eq!(after.workers_placed, before.workers_placed);
        assert_eq!(after.used, before.used);
        assert_eq!(after.players[0].house, House::Stone);
        assert_eq!(
            after.players[1].supply.food,
            before.players[1].supply.food - 3 * u32::from(accept)
        );
        assert_eq!(
            after.players[1].supply.vegetable,
            before.players[1].supply.vegetable + u32::from(accept)
        );
        let saved = trial.save_json().unwrap();
        let replayed = Game::load_json(&saved).unwrap();
        assert_eq!(replayed.save_json().unwrap(), saved);
    }
}
