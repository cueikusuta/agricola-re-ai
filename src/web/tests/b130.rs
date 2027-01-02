use super::*;

fn final_b130_registered_sibling_game(owner: usize) -> (Game, usize) {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(3, true);
    if set.definition("E064").is_none() {
        set.definitions
            .push(crate::cards::card_definition("E064").unwrap());
    }
    let featured = ["B130", "E064"];
    set.definitions
        .sort_by_key(|card| !featured.contains(&card.id.as_str()));
    let mut hands = vec![Vec::new(); 3];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    hands.rotate_right(owner);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 3600,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B130".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::MajorImprovement,
            Detail::PlayMinor {
                card_id: "E064".into(),
            },
        ),
        (Space::ReedBank, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, owner);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.players[owner].supply.grain, 1);
    let cell = crate::engine::single_cell_pasture(&game.public.players[owner]).unwrap();
    (game, cell)
}

#[test]
fn last_human_b130_registered_sibling_keeps_one_worker_and_manual_harvest() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let (game, cell) = final_b130_registered_sibling_game(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::Fencing,
            "detail":Detail::Fence {pastures:vec![vec![cell]]}
        }))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "registered_bake_grant");
    assert_eq!(decision["source_card"], "B130");
    assert_eq!(decision["sibling"], true);
    let id = decision["decision_id"].as_u64().unwrap();
    let baking = vec![BakingSourceAllocation {
        source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
        grain: 1,
    }];
    assert!(session
        .resolve_decision(&json!({"decision_id":id.wrapping_add(1),
        "baking_sources":baking}))
        .is_err());
    assert_eq!(session.game.public, before);
    let mut food = Vec::new();
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,
                "baking_sources":if accepted {json!(baking)} else {Value::Null}
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("B130 answer must lead to manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.game.public, before);
        assert_eq!(projected.workers_placed, vec![2, 2, 2]);
        assert_eq!(
            projected.used_by_player[0].contains(&Space::GrainUtilization),
            accepted
        );
        assert_eq!(
            projected.used_by_player[0].contains(&Space::Fencing),
            !accepted
        );
        assert_eq!(projected.players[0].supply.grain, 1 - u32::from(accepted));
        food.push(projected.players[0].supply.food);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("B130 answer must preserve breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
    assert_eq!(food[1], food[0] + 2);
}

#[test]
fn last_cpu_b130_registered_sibling_preserves_default_decline_and_manual_harvest() {
    let (game, cell) = final_b130_registered_sibling_game(2);
    let before = game.public.players[2].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![cell]],
            },
        })
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU B130 decline must leave manual feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.workers_placed, vec![2, 2, 2]);
    assert_eq!(projected.players[2].supply.grain, before.grain);
    assert_eq!(projected.players[2].supply.food, before.food);
    assert!(projected.used_by_player[2].contains(&Space::Fencing));
    assert!(!projected.used_by_player[2].contains(&Space::GrainUtilization));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("CPU B130 decline must preserve breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn last_human_b130_after_registered_bake_can_move_the_same_worker_to_fencing() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let (game, cell) = final_b130_registered_sibling_game(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    let baking = vec![BakingSourceAllocation {
        source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
        grain: 1,
    }];
    session
        .play(&json!({"space":Space::GrainUtilization,
            "detail":Detail::BakeWithSources {baking}
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b130_fences");
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id.wrapping_add(1),"detail":null}))
        .is_err());
    assert_eq!(session.game.public, before);
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch.resolve_decision(&json!({"decision_id":id,
            "detail":if accepted {json!(Detail::Fence {pastures:vec![vec![cell]]})} else {Value::Null}
        })).unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("B130 reverse answer must precede feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(projected.workers_placed, vec![2, 2, 2]);
        assert_eq!(
            projected.used_by_player[0].contains(&Space::Fencing),
            accepted
        );
        assert_eq!(
            projected.used_by_player[0].contains(&Space::GrainUtilization),
            !accepted
        );
        assert_eq!(projected.players[0].supply.grain, 0);
        assert_eq!(
            projected.players[0].supply.food,
            before.players[0].supply.food + 3 - u32::from(accepted)
        );
        assert_eq!(
            projected.players[0].supply.wood,
            before.players[0].supply.wood - 4 * u32::from(accepted)
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("B130 reverse answer preserves breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn last_cpu_b130_after_registered_bake_declines_fencing_and_replays() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let (game, _) = final_b130_registered_sibling_game(2);
    let before = game.public.players[2].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                    grain: 1,
                }],
            },
        })
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU B130 decline must leave manual feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.workers_placed, vec![2, 2, 2]);
    assert!(projected.used_by_player[2].contains(&Space::GrainUtilization));
    assert!(!projected.used_by_player[2].contains(&Space::Fencing));
    assert_eq!(projected.players[2].supply.food, before.food + 3);
    assert_eq!(projected.players[2].supply.wood, before.wood);
}
