use super::*;
use crate::cards::per_card_generated::c146::tests::{
    c146_claim_game, c146_game, give_improvement, stock_renovation_supplies, stored_pairs,
};
use crate::model::{Good, Improvement};

#[test]
fn c146_lessons_requires_distinct_offered_pairs() {
    let mut game = c146_game(3);
    give_improvement(&mut game, Improvement::Fireplace2);
    give_improvement(&mut game, Improvement::Fireplace3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "C146".to_owned() }
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c146_place_pairs");
    assert_eq!(offer["count"], 2);
    assert_eq!(offer["candidate_pairs"].as_array().unwrap().len(), 6);
    let id = offer["decision_id"].as_u64().unwrap();
    let pair = json!(["wood", "reed"]);
    for pairs in [json!([pair]), json!([pair, pair])] {
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"pairs":pairs}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        assert!(stored_pairs(&session.game).is_empty());
    }
    session
        .resolve_decision(&json!({"decision_id":id,"pairs":[pair,["clay","stone"]]}))
        .unwrap();
    assert_eq!(
        stored_pairs(&session.game),
        vec![(Good::Wood, Good::Reed), (Good::Clay, Good::Stone)]
    );
}

#[test]
fn c146_cpu_renovation_waits_for_owner_before_resuming() {
    for harvesting in [false, true] {
        let mut game = c146_claim_game(vec![(Good::Wood, Good::Clay)]);
        let spaces = [
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::DayLaborer,
        ];
        // Seat 2 takes the third placement or the last one before harvest.
        let placements = if harvesting { 3 * spaces.len() + 5 } else { 2 };
        for space in spaces.into_iter().cycle().take(placements) {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        stock_renovation_supplies(&mut game, 2);
        assert_eq!(game.public.active_player, 2);
        assert_eq!(game.will_harvest_after_work(), harvesting);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        }));
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "c146_claim_pair");
        assert_eq!(offer["player"], 0);
        assert_eq!(offer["available_pairs"], json!([["wood", "clay"]]));
        let id = offer["decision_id"].as_u64().unwrap();
        for bad in [
            json!({"decision_id":id + 1,"pair":null}),
            json!({"decision_id":id,"pair":["wood","stone"]}),
            json!({"decision_id":id}),
            json!({"decision_id":id,"cancel":true}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.view()["decision"], offer);
        }
        for claim in [false, true] {
            let mut trial = session.clone();
            let pair = claim.then(|| json!(["wood", "clay"]));
            let wood = trial.game.public.players[0].supply.wood;
            let answer = json!({"decision_id":id,"pair":pair});
            trial.resolve_decision(&answer).unwrap();
            assert_ne!(trial.view()["decision"], offer);
            assert!(trial.resolve_decision(&answer).is_err());
            if harvesting {
                assert!(trial.pending.is_some());
            } else {
                assert_eq!(stored_pairs(&trial.game).is_empty(), claim);
                assert_eq!(
                    trial.game.public.players[0].supply.wood,
                    wood + u32::from(claim)
                );
                assert_eq!(trial.game.public.active_player, 0);
            }
        }
    }
}
