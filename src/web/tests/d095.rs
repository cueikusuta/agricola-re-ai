use super::*;

#[test]
fn last_human_site_manager_registered_oven_keeps_purchase_and_grant_separate() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_major_oven_with_registered_minor_game_for(false, Some("D095"));
    let before = game.public.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,
            "detail":Detail::PlayOccupation {card_id:"D095".into()}
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "site_manager_purchase");
    let Some(PendingHarvest::PostWorkSequence { game, .. }) = &session.pending else {
        panic!("expected D095 staged purchase");
    };
    let PendingKind::SiteManagerPurchase { options } = &game.pending().unwrap().kind else {
        panic!("expected true D095 purchase options");
    };
    let option = options
        .iter()
        .position(|option| {
            option.improvement == Improvement::ClayOven
                && option.plan.is_empty()
                && option.mode == crate::engine::PurchaseMode::Pay
        })
        .unwrap();
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"option":option,"baking":[]}))
        .unwrap();
    let grant = session.view()["decision"].clone();
    assert_eq!(grant["type"], "registered_bake_grant");
    assert_eq!(grant["source_card"], "D095");
    let child_id = grant["decision_id"].as_u64().unwrap();
    assert_ne!(id, child_id);
    let Some(PendingHarvest::PostWorkSequence { game, .. }) = &session.pending else {
        panic!("typed D095 child must retain the staged original work");
    };
    let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(loaded.pending(), game.pending());
    let mut forged = (**game).clone();
    forged.pending.as_mut().unwrap().context["site_manager_oven_purchase"] =
        json!(Improvement::StoneOven);
    assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
    for accepted in [false, true] {
        let mut branch = session.clone();
        let baking = accepted.then(|| {
            vec![BakingSourceAllocation {
                source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                grain: 1,
            }]
        });
        branch
            .resolve_decision(&json!({"decision_id":child_id,"baking_sources":baking}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("D095 must precede feeding")
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert!(projected.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(
            projected.players[0].supply.clay,
            before.players[0].supply.clay - 3
        );
        assert_eq!(
            projected.players[0].supply.stone,
            before.players[0].supply.stone - 1
        );
        assert_eq!(projected.players[0].supply.grain, 1 - u32::from(accepted));
        assert_eq!(projected.workers_placed, vec![2, 2]);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("missing breeding")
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
