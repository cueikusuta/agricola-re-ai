use super::*;

#[test]
fn last_human_oven_and_e115_grants_preserve_manual_harvest_and_replay() {
    use crate::baking_capability::tests::final_oven_choice_game;
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    for (occupation, grain_grant) in [("E115", false), ("E115", true), ("E122", false)] {
        let game = final_oven_choice_game(0, occupation, grain_grant);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let before = session.game.public.clone();
        let action = if grain_grant {
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }
        } else {
            Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: "E063".into(),
                },
            }
        };
        session
            .play(&json!({"space": action.space, "detail":action.detail}))
            .unwrap();
        if occupation == "E122" {
            let d = session.view()["decision"].clone();
            assert_eq!(d["type"], "oven_cottar");
            session
                .resolve_decision(&json!({"decision_id":d["decision_id"],"gain_index":0}))
                .unwrap();
        }
        let d = session.view()["decision"].clone();
        assert_eq!(d["type"], "registered_bake_grant");
        assert_eq!(d["source_card"], if grain_grant { "E115" } else { "E063" });
        assert_eq!(d["can_accept"], true);
        assert!(session.view()["harvest"].is_null());
        let id = d["decision_id"].as_u64().unwrap();
        let baking = vec![BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::IronOven),
            grain: 1,
        }];
        assert!(session
            .resolve_decision(&json!({"decision_id":id.wrapping_add(1),"baking_sources":baking}))
            .is_err());
        assert_eq!(session.game.public, before);
        let mut preview_food = Vec::new();
        for accepted in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,
                    "baking_sources":if accepted {json!(baking)} else {Value::Null}
                }))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("grant must lead to manual feeding");
            };
            let projected = work.preview(&branch.game, None).unwrap();
            assert_eq!(branch.game.public, before);
            assert_eq!(projected.workers_placed, vec![2, 2]);
            assert!(!projected.used_by_player[0].contains(&Space::GrainUtilization));
            assert_eq!(
                projected.players[0].supply.grain,
                before.players[0].supply.grain + u32::from(grain_grant) - u32::from(accepted)
            );
            preview_food.push(projected.players[0].supply.food);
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
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
        assert_eq!(preview_food[1], preview_food[0] + 6);
    }
}

#[test]
fn last_cpu_oven_and_e115_grants_decline_through_manual_harvest_projection() {
    use crate::baking_capability::tests::final_oven_choice_game;
    for grain_grant in [false, true] {
        let game = final_oven_choice_game(1, "E115", grain_grant);
        let grain = game.public.players[1].supply.grain;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let action = if grain_grant {
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }
        } else {
            Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: "E063".into(),
                },
            }
        };
        session.queue_or_apply(action).unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("CPU last grant should leave manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(
            projected.players[1].supply.grain,
            grain + u32::from(grain_grant)
        );
        assert_eq!(projected.workers_placed, vec![2, 2]);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding follows feeding");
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
}
