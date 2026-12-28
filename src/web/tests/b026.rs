use super::*;

/// B026 耕地の垣根: the Grain Utilization replacement offer is presented and
/// answered by the Web layer instead of falling through to `unsupported`
/// (Issue #3897). The offer reuses the fencing editor, so the Web answer is a
/// `Detail::Fence` / `FenceDetailed` (optionally cost-substituted) or
/// `detail: null` to decline the printed "may".
#[test]
fn b026_web_offer_accepts_fencing_and_declines() {
    use crate::cards::per_card_generated::b026::tests::web_pause_fixture;

    let paused = web_pause_fixture();
    let id = paused.pending().unwrap().id;

    // The post-work sequence presents the offer with the fencing hints.
    let offer = post_work_sequence_offer(&paused, id).expect("B026 must be presented");
    assert_eq!(offer["type"], "b026_fences");
    assert_eq!(offer["source_card"], "B026");
    assert_eq!(offer["decision_id"], id);
    assert!(offer["hints"]["remaining_segments"].is_number());

    // Only the current decision and a fencing detail are accepted.
    assert!(b026_answer(&json!({"decision_id": id + 1, "detail": null}), id).is_err());
    assert!(b026_answer(&json!({"decision_id": id, "detail": "None"}), id).is_err());

    // Declining keeps the printed "may": no fence, no wood.
    let declined = b026_answer(&json!({"decision_id": id, "detail": null}), id).unwrap();
    let mut game = paused.clone();
    game.resolve_pending_and_resume(declined).unwrap();
    let owner = &game.public.players[0];
    assert!(matches!(owner.farm[4].tile, crate::model::Tile::Empty));
    assert_eq!(owner.supply.wood, 4, "declining pays nothing");

    // Accepting builds the fences at their normal cost, like the native
    // Build Fences replacement.
    let accepted = b026_answer(
        &json!({"decision_id": id, "detail": {"Fence": {"pastures": [[4]]}}}),
        id,
    )
    .unwrap();
    let mut game = paused.clone();
    game.resolve_pending_and_resume(accepted).unwrap();
    let owner = &game.public.players[0];
    assert!(matches!(
        owner.farm[4].tile,
        crate::model::Tile::Pasture { .. }
    ));
    assert_eq!(owner.supply.wood, 0, "the fences cost their normal 4 wood");
}

#[test]
fn b026_web_replaces_one_grain_action_and_replays_the_same_worker() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::BakeAllocation;
    use crate::model::{Crop, Improvement, RoundCard, Tile};

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B026".to_owned(), "D088".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| !["B026", "D088"].contains(&card.id.as_str()) && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = usize::from(seat == 0);
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let setup = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let mut early = game.public.revealed.clone();
            early.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            early.contains(&RoundCard::MajorImprovement).then_some(game)
        })
        .expect("legal deal with major improvement by R3");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };

    for mode in 0..5 {
        let mut game = setup.clone();
        for round in 1..=3 {
            let (first, first_detail, second) = match (round, mode) {
                (1, _) => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B026".into(),
                    },
                    Space::ClayPit,
                ),
                (2, 3 | 4) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D088".into(),
                    },
                    Space::Forest,
                ),
                (3, 3 | 4) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::ReedBank),
                (2, _) => (Space::ClayPit, Detail::None, Space::Forest),
                (3, 0) => (Space::Forest, Detail::None, Space::ReedBank),
                (3, 1) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::GrainSeeds),
                (3, _) => (
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                    Space::GrainSeeds,
                ),
                _ => unreachable!(),
            };
            work(&mut game, 0, first, first_detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, second, Detail::None);
            let other_last = if round == 1 && mode == 4 {
                Space::Forest
            } else {
                Space::DayLaborer
            };
            work(&mut game, 1, other_last, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert_eq!(session.view()["b026_fence_only"], true);
        let before = session.game.public.players[0].clone();
        if mode >= 3 {
            use crate::model::{CostSubstitutionEntry, CostSubstitutionPlan, Good};
            let detail = Detail::AgrarianFences {
                pastures: vec![vec![6]],
                occupancy: None,
                plantings: vec![],
                baking: vec![],
                fence_first: true,
            };
            assert_eq!(before.supply.grain, 1);
            assert_eq!(before.supply.wood, if mode == 4 { 3 } else { 6 });
            let exact = |amount| Detail::WithCostSubstitution {
                detail: Box::new(detail.clone()),
                plan: CostSubstitutionPlan::new(if amount == 0 {
                    vec![]
                } else {
                    vec![CostSubstitutionEntry {
                        material_from: Good::Wood,
                        material_to: Good::Grain,
                        amount,
                    }]
                }),
            };
            let saved = session.export_save().unwrap();
            for (selection, payable, grain) in [
                (detail.clone(), true, u32::from(mode == 4)),
                (exact(0), mode == 3, 0),
                (exact(1), true, 1),
                (exact(2), false, 0),
            ] {
                let mut branch = session.clone();
                let response = branch.play(&json!({
                    "space": Space::GrainUtilization,
                    "detail": selection,
                }));
                assert_eq!(response.is_ok(), payable, "{response:?}");
                if !payable {
                    assert_eq!(branch.export_save().unwrap(), saved);
                    continue;
                }
                let player = &branch.game.public.players[0];
                assert_eq!(player.supply.grain, before.supply.grain - grain);
                assert_eq!(player.supply.wood, before.supply.wood - (4 - grain));
                assert_eq!(player.pastures.len(), 1);
                assert_eq!(branch.game.public.used_by_player[0].len(), 1);
                assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
                let replay = Game::replay_with_setup_and_start_player(
                    branch.game.config.clone(),
                    set.clone(),
                    Some(hands.clone()),
                    Some(0),
                    &branch.game.log.events,
                )
                .unwrap();
                let state = branch.game.public.clone();
                assert_eq!(replay.public, state);
                let save = branch.export_save().unwrap();
                branch.import_save(&save).unwrap();
                assert_eq!(branch.game.public, state);
            }
            continue;
        }
        assert!(before.supply.wood >= 4);
        assert_eq!(before.supply.grain, u32::from(mode != 0));
        let saved = session.export_save().unwrap();
        let plantings = if mode == 1 {
            vec![crate::engine::Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }]
        } else {
            vec![]
        };
        let baking = if mode == 2 {
            vec![BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 1,
            }]
        } else {
            vec![]
        };
        let action = |cell, fence_first| Detail::AgrarianFences {
            pastures: vec![vec![cell]],
            occupancy: None,
            plantings: plantings.clone(),
            baking: baking.clone(),
            fence_first,
        };
        for fence_first in [false, true] {
            let mut branch = session.clone();
            assert!(branch
                .play(&json!({"space":Space::GrainUtilization,"detail":action(0,fence_first)}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            branch
                .play(&json!({"space":Space::GrainUtilization,"detail":action(6,fence_first)}))
                .unwrap();
            let p = &branch.game.public.players[0];
            assert_eq!(p.supply.wood, before.supply.wood - 4);
            assert_eq!(p.supply.grain, 0);
            assert_eq!(
                p.supply.food,
                before.supply.food + if mode == 2 { 2 } else { 0 }
            );
            assert_eq!(p.pastures.len(), 1);
            assert_eq!(branch.game.public.used_by_player[0].len(), 1);
            assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
            assert!(!branch.game.public.used_by_player[0].contains(&Space::Fencing));
            assert_eq!(
                matches!(
                    p.farm[2].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        ..
                    }
                ),
                mode == 1
            );
            let result = branch.game.public.clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.game.public, result);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, result);
        }
        if mode != 0 {
            session
                .play(&json!({"space":Space::GrainUtilization,"detail":
                Detail::SowDetailed { plantings, baking }}))
                .unwrap();
            assert_eq!(
                session.game.public.players[0].supply.wood,
                before.supply.wood
            );
            assert!(session.game.public.players[0].pastures.is_empty());
        }
    }
}

#[test]
fn b026_final_worker_fences_then_a073_sows_before_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard, Tile};

    let cards = card_set_for_game(2, true);
    let featured = ["B026", "A073"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 && kind == CardKind::MinorImprovement {
                2
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && opening.contains(&RoundCard::MajorImprovement))
            .then_some(game)
        })
        .expect("Fencing by round two and Major Improvement by round three");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(
            game.legal_spaces().contains(&space),
            "unavailable {space:?}"
        );
        game.apply(Action { space, detail }).unwrap();
    };
    let minor = |card_id: &str| Detail::PlayMinor {
        card_id: card_id.into(),
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::MeetingPlace,
                minor("B026"),
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![6]],
                },
            ),
            _ => (
                Space::MajorImprovement,
                minor("A073"),
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    let pastures = vec![vec![6], vec![7, 8]];
    let detail = Detail::AgrarianFences {
        pastures,
        occupancy: None,
        plantings: vec![],
        baking: vec![],
        fence_first: true,
    };
    session
        .play(&json!({"space":Space::GrainUtilization,"detail":detail}))
        .unwrap();
    let view = session.view();
    assert_eq!(
        view["decision"]["type"], "a073_sow",
        "actual fence result must trigger A073 once"
    );
    assert!(view["harvest"].is_null());
    let id = view["decision"]["decision_id"].as_u64().unwrap();
    for accepted in [false, true] {
        let mut branch = session.clone();
        let plantings = if accepted {
            json!([{"cell":2,"crop":"grain"}])
        } else {
            Value::Null
        };
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":plantings}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("A073 should continue to ordinary manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            branch.game.public, before,
            "quote must not pay or place a worker"
        );
        let owner = &projected.players[0];
        let placements = &projected.used_by_player[0];
        assert_eq!(placements.len(), 2);
        assert!(placements.contains(&Space::Forest));
        assert!(placements.contains(&Space::GrainUtilization));
        assert!(!placements.contains(&Space::Fencing));
        assert_eq!(owner.pastures.len(), 2);
        let new_fences = owner.fences.len() - before.players[0].fences.len();
        assert!(new_fences > 0);
        assert_eq!(
            owner.supply.wood,
            before.players[0].supply.wood - new_fences as u32
        );
        assert_eq!(
            owner.farm[2].tile,
            if accepted {
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2,
                }
            } else {
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            },
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding follows feeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}
