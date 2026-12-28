use super::*;

#[test]
fn last_human_b025_bakes_with_owned_minor_oven_before_manual_harvest() {
    use crate::baking_capability::tests::final_b025_minor_oven_game;
    let game = final_b025_minor_oven_game(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::Lessons,
        "detail": Detail::PlayOccupation { card_id:"A104".into() }}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "farmland_bake");
    assert_eq!(decision["source_card"], "B025");
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id.wrapping_add(1),"confirmed":true}))
        .is_err());
    let mut food = Vec::new();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("B025 choice must precede feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.game.public, before);
        assert_eq!(projected.workers_placed, vec![2, 2]);
        assert_eq!(projected.players[0].supply.grain, 1 - u32::from(confirmed));
        assert!(!projected.used_by_player[0].contains(&Space::GrainUtilization));
        food.push(projected.players[0].supply.food);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("B025 choice must preserve breeding");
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
    assert_eq!(food[1], food[0] + 3);
}

#[test]
fn last_cpu_b025_uses_existing_max_bake_default_before_manual_harvest() {
    let game = crate::baking_capability::tests::final_b025_minor_oven_game(1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A104".into(),
            },
        })
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU B025 last choice must preserve manual feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[1].supply.grain, 0);
    assert_eq!(projected.workers_placed, vec![2, 2]);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("CPU B025 last choice must preserve manual breeding");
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
