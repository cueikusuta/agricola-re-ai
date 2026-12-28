use super::*;

#[test]
fn held_minor_oven_web_has_real_source_hints_and_validated_work_commit() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = crate::baking_capability::tests::real_oven_game(4, false);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let hints = session.view()["baking_source_hints"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(hints.len(), 2);
    assert!(hints.contains(&json!({
        "source": {"minor":"iron_oven"}, "max_grain":1, "food_per_grain":6
    })));
    let baking = vec![BakingSourceAllocation {
        source: BakingSource::Minor(MinorBakingSlot::IronOven),
        grain: 1,
    }];
    let request = json!({
        "kind":"work","space":Space::GrainUtilization,
        "detail": Detail::BakeWithSources { baking }
    });
    let saved = session.game.save_json().unwrap();
    let food = session.game.public.players[0].supply.food;
    assert_eq!(
        session.preview_action(&request).unwrap(),
        json!({"legal":true})
    );
    let mut invalid = request.clone();
    invalid["detail"]["BakeWithSources"]["baking"][0]["grain"] = json!(2);
    assert_eq!(
        session.preview_action(&invalid).unwrap(),
        json!({"legal":false})
    );
    assert_eq!(session.game.save_json().unwrap(), saved);
    session.play(&request).unwrap();
    assert_eq!(session.game.public.players[0].supply.grain, 0);
    assert_eq!(session.game.public.players[0].supply.food, food + 6);
    assert_eq!(session.game.public.workers_placed[0], 1);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn held_minor_oven_detail_policy_produces_actual_typed_bake() {
    use crate::policy::DetailPolicy;
    let mut game = crate::baking_capability::tests::real_oven_game_for_owner(4, false, 1);
    let obs = game.observation(1).unwrap();
    let action = SimpleDetails
        .produce(&obs, Space::GrainUtilization)
        .unwrap();
    assert!(
        matches!(&action.detail, Detail::BakeWithSources { baking } if baking.len() == 1
        && baking[0].source == crate::baking_capability::BakingSource::Minor(
            crate::baking_capability::MinorBakingSlot::IronOven
        ))
    );
    let before = game.public.players[1].supply.food;
    game.apply(action).unwrap();
    assert_eq!(game.public.players[1].supply.food, before + 6);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}
