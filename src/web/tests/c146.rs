use super::replay::assert_session_replay;
use super::*;
use crate::cards::per_card_generated::c146::tests::{
    c146_claim_game, c146_game, c146_legal_four_player_lessons_ready, give_improvement,
    stock_renovation_supplies, stored_pairs,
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
    for bad in [
        json!({"decision_id": id + 1, "pairs": [pair, ["clay", "stone"]]}),
        json!({"decision_id": id}),
        json!({"decision_id": id, "pairs": [pair]}),
        json!({"decision_id": id, "pairs": [pair, pair]}),
        json!({"decision_id": id, "pairs": [["reed", "wood"], pair]}),
        json!({"decision_id": id, "pairs": [["wood", "food"], ["clay", "stone"]]}),
    ] {
        assert!(session.resolve_decision(&bad).is_err(), "must reject {bad}");
        assert_eq!(session.view()["decision"], offer);
        assert!(stored_pairs(&session.game).is_empty());
    }
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.view()["decision"], offer);
    session
        .resolve_decision(&json!({"decision_id":id,"pairs":[pair,["clay","stone"]]}))
        .unwrap();
    assert_eq!(
        stored_pairs(&session.game),
        vec![(Good::Wood, Good::Reed), (Good::Clay, Good::Stone)]
    );
    assert_session_replay(&mut session);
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
                let harvest_view = trial.view();
                assert_eq!(harvest_view["harvest"]["phase"], "feeding");
                trial
                    .harvest(&json!({
                        "feeding": {
                            "priorities": [
                                "stored_food", "joinery", "pottery", "basketry",
                                "vegetables", "grain", "sheep", "boar", "cattle"
                            ],
                            "preserve_pairs_first": true
                        }
                    }))
                    .unwrap();
                if trial.view()["harvest"]["phase"] == "breeding" {
                    trial
                        .harvest(&json!({
                            "breeding": { "births": [], "before_birth": null }
                        }))
                        .unwrap();
                }
                assert!(trial.pending.is_none());
                assert_eq!(stored_pairs(&trial.game).is_empty(), claim);
                assert_eq!(
                    trial.game.public.players[0].supply.wood,
                    wood + u32::from(claim)
                );
                assert_eq!(trial.game.public.round, 5);
            } else {
                assert_eq!(stored_pairs(&trial.game).is_empty(), claim);
                assert_eq!(
                    trial.game.public.players[0].supply.wood,
                    wood + u32::from(claim)
                );
                assert_eq!(trial.game.public.active_player, 0);
                assert_session_replay(&mut trial);
            }
        }
    }
}

#[test]
fn c146_web_b109_c146_a168_legal_flow() {
    for (b109_accept, a168_accept) in [(false, true), (true, true), (true, false)] {
        let game = c146_legal_four_player_lessons_ready(true);
        let before = game.public.players[0].supply.clone();
        let workers_before = game.public.workers_placed[0];
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;

        session
            .play(&json!({
                "space": Space::Lessons,
                "detail": Detail::PlayOccupation { card_id: "C146".to_owned() }
            }))
            .unwrap();
        let b109_offer = session.view()["decision"].clone();
        assert_eq!(b109_offer["type"], "after_worker_optional");
        assert_eq!(b109_offer["source_card"], "B109");
        session
            .resolve_decision(&json!({
                "decision_id": b109_offer["decision_id"],
                "confirmed": b109_accept
            }))
            .unwrap();

        let c146_offer = session.view()["decision"].clone();
        assert_eq!(c146_offer["type"], "c146_place_pairs");
        assert_eq!(c146_offer["count"], 1);
        session
            .resolve_decision(&json!({
                "decision_id": c146_offer["decision_id"],
                "pairs": [["wood", "stone"]]
            }))
            .unwrap();

        let a168_offer = session.view()["decision"].clone();
        assert_eq!(a168_offer["type"], "a168_animal_purchase");
        assert_eq!(a168_offer["source_card"], "A168");
        let sheep_index = a168_offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|opt| opt["animal"] == "sheep" && opt["cost"] == 0)
            .expect("sheep at 0 food must be offered");
        let option = a168_accept
            .then_some(json!(sheep_index))
            .unwrap_or(Value::Null);
        session
            .resolve_decision(&json!({
                "decision_id": a168_offer["decision_id"],
                "option": option
            }))
            .unwrap();

        assert!(session.view()["decision"].is_null());
        assert_eq!(session.game.public.workers_placed[0], workers_before + 1);
        assert_eq!(stored_pairs(&session.game), vec![(Good::Wood, Good::Stone)]);
        let owner = &session.game.public.players[0];
        assert_eq!(owner.supply.wood, before.wood - u32::from(b109_accept));
        assert_eq!(
            owner.supply.food,
            before.food - 1 + 2 * u32::from(b109_accept)
        );
        assert_eq!(
            owner.pet,
            a168_accept.then_some(crate::model::Animal::Sheep)
        );
        assert_session_replay(&mut session);
    }
}
