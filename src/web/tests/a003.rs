use super::*;

#[test]
fn a003_web_owner_chooses_three_and_reloads_the_fixed_draw_before_play_or_decline() {
    use crate::cards::{card_set_for_game, CardEffect, CardKind};

    let cards = card_set_for_game(2, true);
    let trio: Vec<_> = cards
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation
                && card.cost.is_empty()
                && card.effects.iter().all(|effect| {
                    matches!(
                        effect,
                        CardEffect::OnPlayGain {
                            good: Good::Grain | Good::Clay | Good::Reed | Good::Stone,
                            ..
                        } | CardEffect::EndGameBonus { .. }
                    )
                })
        })
        .take(3)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(
        trio.len(),
        3,
        "three simple real occupations in the standard pool"
    );
    let mut hands = vec![trio.clone(), vec![]];
    hands[0].push("A003".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A003" && !trio.contains(&card.id));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::Occupation) => 4,
                (0, CardKind::MinorImprovement) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3,
            additional_action_space_enabled: false,
        },
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    for space in [Space::Forest, Space::ClayPit] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::MeetingPlace,
        "detail":Detail::PlayMinor{card_id:"A003".into()}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a003_select");
    assert_eq!(offer["count"], 3);
    assert_eq!(offer["eligible"].as_array().unwrap().len(), 7);
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.view()["decision"], offer);
    assert!(session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "paper_knife":{"answer":"select","cards":[trio[0],trio[0],trio[2]]}}))
        .is_err());
    assert_eq!(session.export_save().unwrap(), save);
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "paper_knife":{"answer":"select","cards":trio}}))
        .unwrap();
    let draw = session.view()["decision"].clone();
    assert_eq!(draw["type"], "a003_drawn");
    assert_eq!(draw["may_play"], true);
    let chosen = draw["card"].as_str().unwrap();
    assert!(trio.iter().any(|id| id == chosen));
    let drawn_save = session.export_save().unwrap();
    for play in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&drawn_save).unwrap();
        assert_eq!(branch.view()["decision"], draw);
        assert!(branch
            .resolve_decision(&json!({"decision_id":offer["decision_id"],
            "paper_knife":{"answer":"play","play":play}}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), drawn_save);
        branch
            .resolve_decision(&json!({"decision_id":draw["decision_id"],
            "paper_knife":{"answer":"play","play":play}}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.wood, before.players[0].supply.wood - 1);
        assert_eq!(owner.supply.food, before.players[0].supply.food);
        assert_eq!(owner.played_cards.iter().any(|id| id == chosen), play);
        assert_eq!(
            branch.game.cards.hands[0].iter().any(|id| id == chosen),
            !play
        );
        assert!(branch.game.cards.hands[1].iter().any(|id| id == "A003"));
        assert!(!branch.game.cards.hands[1].iter().any(|id| id == chosen));
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        assert_eq!(replay.cards.hands, branch.game.cards.hands);
    }
}

#[test]
fn a003_final_worker_draw_restores_real_special_occupations_and_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    let cards = card_set_for_game(2, true);
    let named = ["A111", "E145", "E139", "C120", "E157", "A117", "E104"];
    let mut hands = vec![named.map(str::to_owned).to_vec(), vec![]];
    hands[0].push("A003".into());
    hands[1].push("A121".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "A003"
                && card.id != "A121"
                && !named.contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::Occupation) => 7 - named.len(),
                (1, CardKind::Occupation) => 6,
                (0, CardKind::MinorImprovement) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    let mut staged_by_seed: std::collections::HashMap<u64, Session> = Default::default();
    for desired in named {
        let trio: Vec<_> = std::iter::once(desired)
            .chain(named.into_iter().filter(|id| *id != desired))
            .take(3)
            .map(str::to_owned)
            .collect();
        let matching_seed = (1..=64)
            .find(|&seed| {
                let base = staged_by_seed.entry(seed).or_insert_with(|| {
                    let mut game = Game::with_cards_and_hands_with_start_player(
                        Config {
                            players: 2,
                            seed,
                            additional_action_space_enabled: false,
                        },
                        cards.clone(),
                        hands.clone(),
                        0,
                    )
                    .unwrap();
                    for round in 1..=3 {
                        assert_eq!(game.public.round, round);
                        work(&mut game, 0, Space::Forest);
                        if round == 1 {
                            assert_eq!(game.public.active_player, 1);
                            game.apply(Action {
                                space: Space::Lessons,
                                detail: Detail::PlayOccupation {
                                    card_id: "A121".into(),
                                },
                            })
                            .unwrap();
                        } else {
                            work(&mut game, 1, Space::ClayPit);
                        }
                        work(
                            &mut game,
                            0,
                            if round == 2 {
                                Space::ReedBank
                            } else {
                                Space::DayLaborer
                            },
                        );
                        work(
                            &mut game,
                            1,
                            if round == 3 {
                                Space::MeetingPlace
                            } else {
                                Space::Fishing
                            },
                        );
                    }
                    assert_eq!(game.public.round, 4);
                    work(&mut game, 1, Space::ClayPit);
                    work(&mut game, 0, Space::Forest);
                    work(&mut game, 1, Space::Fishing);
                    assert!(game.will_harvest_after_work());
                    let mut session = Session::new(game.config.clone()).unwrap();
                    session.game = game;
                    session
                        .play(&json!({"space":Space::MeetingPlace,
                    "detail":Detail::PlayMinor{card_id:"A003".into()}}))
                        .unwrap();
                    session
                });
                let mut probe = base.clone();
                let first = probe.view()["decision"].clone();
                assert_eq!(first["type"], "a003_select");
                probe
                    .resolve_decision(&json!({"decision_id":first["decision_id"],
                "paper_knife":{"answer":"select","cards":trio}}))
                    .unwrap();
                probe.view()["decision"]["card"] == desired
            })
            .expect("a seed whose genuine draw picks the requested card");
        let mut session = staged_by_seed[&matching_seed].clone();
        let first = session.view()["decision"].clone();
        assert_eq!(first["type"], "a003_select");
        let saved_select = session.export_save().unwrap();
        session.import_save(&saved_select).unwrap();
        let current = session.view()["decision"].clone();
        assert_eq!(current["eligible"], first["eligible"]);
        session
            .resolve_decision(&json!({"decision_id":current["decision_id"],
        "paper_knife":{"answer":"select","cards":trio}}))
            .unwrap();
        let drawn = session.view()["decision"].clone();
        assert_eq!(drawn["card"], desired);
        let saved = session.export_save().unwrap();
        assert_eq!(drawn["may_play"], true);
        let mut corrupt = saved.clone();
        corrupt["paper_knife"]["decision"]["id"] = json!(0);
        assert!(session.import_save(&corrupt).is_err());
        session.import_save(&saved).unwrap();
        let resumed = session.view()["decision"].clone();
        assert_eq!(resumed["card"], desired);
        assert_eq!(resumed["options"], drawn["options"]);
        let pick = |option: &Value| match desired {
            "E145" => option["good"] == "reed",
            "E139" => option["round"] == 9,
            _ => option["kind"] == "plain",
        };
        let index = resumed["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(pick)
            .unwrap();
        let before = session.game.public.players[0].clone();
        let Some(PendingHarvest::PostWorkSequence { game: paid, .. }) = &session.pending else {
            panic!("the suspended Paper Knife purchase must remain staged");
        };
        let wood_after_paying_for_knife = paid.public.players[0].supply.wood;
        assert_eq!(wood_after_paying_for_knife + 1, before.supply.wood);
        session.resolve_decision(&json!({
            "decision_id":resumed["decision_id"],"paper_knife":{"answer":"play","play":true,"option":index},
        })).unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("Paper Knife must lead to the usual manual feeding");
        };
        let preview = work.preview(&session.game, None).unwrap();
        let owner = &preview.players[0];
        assert!(owner.played_cards.iter().any(|id| id == desired));
        match desired {
            "E145" => assert_eq!(owner.supply.reed, before.supply.reed * 2),
            "E139" => assert!(owner.round_space_deliveries[&9].iter().any(|delivery| {
                delivery.card_id == "E139"
                    && delivery.payload
                        == (crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 5,
                        })
            })),
            "E157" => assert_eq!(owner.supply.food, before.supply.food + 1),
            "A117" => {
                assert_eq!(owner.supply.wood, wood_after_paying_for_knife + 1);
                assert!(!owner.played_cards.iter().any(|id| id == "A003"));
            }
            "E104" => {
                let deliveries = &owner.round_space_deliveries[&11];
                assert_eq!(deliveries.len(), 1);
                assert_eq!(deliveries[0].card_id, "E104");
                assert_eq!(
                    deliveries[0].payload,
                    crate::model::RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 3,
                    }
                );
            }
            "C120" => {
                assert_eq!(owner.supply.food, before.supply.food - 1);
                assert_eq!(preview.card_accumulations[&0]["C120"][&Good::Clay], 8);
            }
            _ => {}
        }
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding must follow feeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
        assert!(!session.game.cards.hands[1].iter().any(|id| id == desired));
        if desired == "A111" {
            assert_eq!(session.game.public.active_player, 0);
            session
                .play(&json!({"space":Space::FarmExpansion,
                "detail":Detail::Build{rooms:vec![1],stables:vec![]}}))
                .unwrap();
            let decision_id = session.view()["decision"]["decision_id"]
                .as_u64()
                .expect("A111 must present its optional placement decision");
            session
                .resolve_decision(&json!({
                    "decision_id": decision_id,
                    "a111_place_food": true,
                }))
                .unwrap();
            for round in 6..=9 {
                assert!(
                    session.game.public.players[0].round_space_deliveries[&round]
                        .iter()
                        .any(|delivery| delivery.card_id == "A111")
                );
            }
        }
        let text = session.export_save().unwrap();
        session.import_save(&text).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            session.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
        assert_eq!(replay.cards.hands, session.game.cards.hands);
    }
}
