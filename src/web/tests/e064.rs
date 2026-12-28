use super::*;

fn final_major_oven_with_registered_minor_game(renovation: bool) -> Game {
    final_major_oven_with_registered_minor_game_for(renovation, None)
}

#[test]
fn last_human_major_oven_purchase_offers_registered_sources_once() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_major_oven_with_registered_minor_game(false);
    let before = game.public.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::MajorImprovement,
            "detail":Detail::BuyDetailed { improvement:Improvement::ClayOven,instant_baking:vec![] }
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "registered_bake_grant");
    assert_eq!(offer["source_card"], "ClayOven");
    assert_eq!(offer["major_oven"], true);
    let id = offer["decision_id"].as_u64().unwrap();
    let choices = [
        None,
        Some(BakingSource::Minor(MinorBakingSlot::SimpleOven)),
        Some(BakingSource::Major(Improvement::ClayOven)),
    ];
    for source in choices {
        let mut branch = session.clone();
        let baking = source.map(|source| vec![BakingSourceAllocation { source, grain: 1 }]);
        branch
            .resolve_decision(&json!({"decision_id":id,"baking_sources":baking}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("on-build registered bake must precede manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert!(projected.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(
            projected.players[0].supply.grain,
            1 - u32::from(source.is_some())
        );
        assert_eq!(projected.workers_placed, vec![2, 2]);
        let reward = source
            .and_then(|source| source.profile())
            .map_or(0, |profile| profile.food_per_grain);
        assert_eq!(
            projected.players[0].supply.food,
            before.players[0].supply.food + reward
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("on-build bake preserves breeding");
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
    let mut legacy = Session::new(session.game.config.clone()).unwrap();
    legacy.game = final_major_oven_with_registered_minor_game(false);
    legacy
        .play(&json!({"space":Space::MajorImprovement,
        "detail":Detail::Buy {improvement:Improvement::ClayOven,instant_bake:1}}))
        .unwrap();
    assert!(
        matches!(legacy.pending, Some(PendingHarvest::Feeding(_))),
        "explicit legacy instant bake must not offer another bake"
    );
}

#[test]
fn last_human_renovation_oven_purchase_offers_registered_sources_once() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_major_oven_with_registered_minor_game(true);
    let before = game.public.clone();
    assert_eq!(before.players[0].house, crate::model::House::Wood);
    assert!(before.players[0].supply.clay >= 5);
    assert!(before.players[0].supply.reed >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::HouseRedevelopment,
            "detail": Detail::RenovateDetailed {
                bonus_improvement: Some(Improvement::ClayOven),
                instant_baking: vec![],
                purchase_mode: crate::engine::PurchaseMode::Auto,
                pastures: vec![],
                occupancy: None,
            }
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "registered_bake_grant");
    assert_eq!(offer["source_card"], "ClayOven");
    assert_eq!(offer["major_oven"], true);
    let id = offer["decision_id"].as_u64().unwrap();
    for source in [
        None,
        Some(BakingSource::Minor(MinorBakingSlot::SimpleOven)),
        Some(BakingSource::Major(Improvement::ClayOven)),
    ] {
        let mut branch = session.clone();
        let baking = source.map(|source| vec![BakingSourceAllocation { source, grain: 1 }]);
        branch
            .resolve_decision(&json!({"decision_id":id, "baking_sources":baking}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("renovation oven grant preserves the manual harvest");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(projected.players[0].house, crate::model::House::Clay);
        assert!(projected.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(
            projected.players[0].supply.clay,
            before.players[0].supply.clay - 5
        );
        assert_eq!(
            projected.players[0].supply.reed,
            before.players[0].supply.reed - 1
        );
        assert_eq!(
            projected.players[0].supply.stone,
            before.players[0].supply.stone - 1
        );
        assert_eq!(
            projected.players[0].supply.grain,
            1 - u32::from(source.is_some())
        );
        assert_eq!(projected.workers_placed, vec![2, 2]);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("renovation oven grant preserves breeding");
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
    let mut legacy = Session::new(session.game.config.clone()).unwrap();
    legacy.game = final_major_oven_with_registered_minor_game(true);
    legacy.play(&json!({"space":Space::HouseRedevelopment,
        "detail":Detail::Renovate {bonus_improvement:Some(Improvement::ClayOven), instant_bake:1, pastures:vec![]}
    })).unwrap();
    assert!(matches!(legacy.pending, Some(PendingHarvest::Feeding(_))));
}

#[test]
fn last_human_renovation_with_minor_oven_offers_its_registered_source() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_oven_purchase_game_for(true, None, false);
    let before = game.public.clone();
    assert!(game.cards.hands[0].iter().any(|id| id == "E064"));
    assert_eq!(before.players[0].house, crate::model::House::Wood);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::HouseRedevelopment,
            "detail":Detail::RenovateAndPlayMinor {card_id:"E064".into(),pastures:vec![]}
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "registered_bake_grant");
    assert_eq!(offer["source_card"], "E064");
    let id = offer["decision_id"].as_u64().unwrap();
    for accept in [false, true] {
        let mut branch = session.clone();
        let baking = accept.then_some(vec![BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
            grain: 1,
        }]);
        branch
            .resolve_decision(&json!({"decision_id":id,"baking_sources":baking}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("minor oven after renovation preserves harvest")
        };
        let projected = work.preview(&branch.game, None).unwrap();
        let player = &projected.players[0];
        assert_eq!(player.house, crate::model::House::Clay);
        assert!(player.played_cards.iter().any(|id| id == "E064"));
        assert_eq!(player.supply.clay, before.players[0].supply.clay - 4);
        assert_eq!(player.supply.reed, before.players[0].supply.reed - 1);
        assert_eq!(player.supply.grain, 1 - u32::from(accept));
        assert_eq!(projected.workers_placed, vec![2, 2]);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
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
