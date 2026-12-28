use super::*;

fn a073_web_before_real_r4_fence(final_worker: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A073".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.id != "A073" && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let keep = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(pool.by_ref().take(7 - keep).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && (!final_worker || opening.contains(&RoundCard::MajorImprovement)))
            .then_some(game)
        })
        .expect("Fencing available by R2");
    let work = |game: &mut Game, player: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, player);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Forest,
                Detail::None,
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
                if final_worker {
                    Space::MajorImprovement
                } else {
                    Space::MeetingPlace
                },
                Detail::PlayMinor {
                    card_id: "A073".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 && final_worker {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    if final_worker {
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    } else {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.will_harvest_after_work(), final_worker);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Fencing,"detail":
        Detail::Fence { pastures: vec![vec![6], vec![7, 8]] }}))
        .unwrap();
    session
}

#[test]
fn a073_web_ratifies_a_real_fence_then_replays_sow_or_decline() {
    use crate::model::{Crop, Tile};
    let session = a073_web_before_real_r4_fence(false);
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a073_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    let live = session.export_save().unwrap();
    let mut restored = session.clone();
    restored.import_save(&live).unwrap();
    assert_eq!(restored.view()["decision"], offer);
    assert!(restored
        .resolve_decision(&json!({"decision_id":id + 1,"plantings":null}))
        .is_err());
    let planting = json!({"cell":2,"crop":"grain"});
    assert!(restored
        .resolve_decision(&json!({
            "decision_id":id,"plantings":[planting.clone(), planting.clone()]
        }))
        .is_err());
    assert_eq!(restored.view()["decision"], offer);
    assert_eq!(restored.game.public, session.game.public);
    for accepted in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":
                if accepted { json!([planting.clone()]) } else { Value::Null }
            }))
            .unwrap();
        assert!(branch
            .game
            .log
            .events
            .iter()
            .any(|e| e.kind == "pending_resolution" && e.player == Some(0)));
        if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
            branch
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let preview = work.preview(&branch.game, Some(feeding)).unwrap();
            let breeding = BreedingPlan::simple(&preview.players[0]);
            branch.harvest(&json!({"breeding": breeding})).unwrap();
        }
        let p = &branch.game.public.players[0];
        // CPU may complete R4; compare sowing itself, not the crop stack
        // before/after its next harvest.
        assert_eq!(
            matches!(
                p.farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            accepted
        );
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

#[test]
fn a073_human_final_worker_can_sow_before_manual_feeding_and_breeding() {
    use crate::model::{Crop, Tile};
    let session = a073_web_before_real_r4_fence(true);
    let view = session.view();
    assert_eq!(view["decision"]["type"], "a073_sow");
    assert!(view["harvest"].is_null());
    assert!(session.export_save().is_err(), "the work is staged");
    let id = view["decision"]["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let mut declined = session.clone();
    assert!(
        declined
            .resolve_decision(&json!({
                "decision_id":id,"plantings":[{"cell":6,"crop":"grain"}],
            }))
            .is_err(),
        "a pasture is not a field"
    );
    assert_eq!(declined.game.public, before);
    assert_eq!(declined.view()["decision"], view["decision"]);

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
            panic!("A073 must continue to manual feeding");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        let expected = if accepted {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            }
        } else {
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        };
        assert_eq!(preview.players[0].farm[2].tile, expected);
        assert_eq!(
            branch.game.public, before,
            "feeding preview must not commit work"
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
        assert_eq!(branch.game.public.players[0].farm[2].tile, expected);
        let score_state = branch.game.public.clone();
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, score_state);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, score_state);
    }
}
