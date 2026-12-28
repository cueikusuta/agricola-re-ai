use super::*;

#[test]
fn a168_web_lesson_purchase_and_decline_replay() {
    let mut session = Session::new(Config {
        players: 4,
        seed: 168,
        additional_action_space_enabled: false,
    })
    .unwrap();
    session.game = crate::card_events::a168_animal_teacher_scenario_tests::new_game();
    let occupation = |card_id: &str| Detail::PlayOccupation {
        card_id: card_id.to_owned(),
    };
    session
        .stage_human_work(&json!({"space":Space::Lessons,"detail":occupation("A168")}))
        .unwrap();
    assert!(session.view()["decision"].is_null());
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        session
            .game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    let before = session.game.public.players[0].supply.food;
    session
        .play(&json!({"space":Space::ExtraLessons,"detail":occupation("A168_SCEN_OCC_0")}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a168_animal_purchase");
    let id = decision["decision_id"].as_u64().unwrap();
    let options = decision["options"].as_array().unwrap();
    let sheep = options
        .iter()
        .position(|option| option["animal"] == "sheep" && option["plan"]["pet"] == true)
        .unwrap();
    assert_eq!(options[sheep]["cost"], 0);
    let original_hash = session.game.state_hash();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"option":options.len()}))
        .is_err());
    assert_eq!(session.game.state_hash(), original_hash);
    assert_eq!(session.view()["decision"], decision);

    for buy in [true, false] {
        let mut trial = session.clone();
        let choice = if buy { json!(sheep) } else { Value::Null };
        trial
            .resolve_decision(&json!({"decision_id":id,"option":choice}))
            .unwrap();
        assert_eq!(
            trial.game.public.players[0].animal_count(Animal::Sheep),
            u32::from(buy)
        );
        assert_eq!(trial.game.public.players[0].supply.food, before - 1);
        let mut restored = session.clone();
        restored.import_save(&trial.export_save().unwrap()).unwrap();
        assert_eq!(restored.game.state_hash(), trial.game.state_hash());
        assert_eq!(
            restored.game.public.players[0].animal_count(Animal::Sheep),
            u32::from(buy)
        );
    }
}

#[test]
fn a168_and_d092_web_resume_both_lessons_orders() {
    use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_d092_lessons;
    let mut session = Session::new(Config {
        players: 4,
        seed: 168,
        additional_action_space_enabled: false,
    })
    .unwrap();
    session.game = game_ready_for_a168_d092_lessons();
    session
        .play(&json!({
            "space":Space::Lessons,
            "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    let cards = order["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 2);
    for first in ["A168", "D092"] {
        let i = cards.iter().position(|id| id == first).unwrap();
        for accept in [true, false] {
            let mut trial = session.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":order["decision_id"],"order":[i,1-i],
                }))
                .unwrap();
            for card in [first, if first == "A168" { "D092" } else { "A168" }] {
                let decision = trial.view()["decision"].clone();
                assert_eq!(decision["source_card"], card);
                let id = decision["decision_id"].clone();
                let answer = if card == "D092" {
                    assert_eq!(decision["type"], "a168_d092_growth");
                    assert_eq!(decision["bonus_point_delta"], -2);
                    json!({"decision_id":id,"confirmed":accept})
                } else {
                    let sheep = decision["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .position(|opt| opt["animal"] == "sheep")
                        .unwrap();
                    json!({"decision_id":id,"option":accept.then_some(sheep)})
                };
                trial.resolve_decision(&answer).unwrap();
            }
            let owner = &trial.game.public.players[0];
            assert_eq!(trial.game.public.round, 5);
            assert_eq!(owner.family, 2 + u8::from(accept));
            assert_eq!(owner.newborns, u8::from(accept));
            assert_eq!(owner.bonus_points, if accept { -2 } else { 0 });
            assert_eq!(owner.animal_count(Animal::Sheep), u32::from(accept));
            let newborns = |game: &Game| {
                game.public
                    .returning_home
                    .placements
                    .iter()
                    .filter(|record| record.owner == 0 && record.is_newborn)
                    .map(|record| record.space)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                newborns(&trial.game),
                if accept { vec![Space::Lessons] } else { vec![] }
            );
            let mut restored = session.clone();
            restored.import_save(&trial.export_save().unwrap()).unwrap();
            assert_eq!(restored.game.state_hash(), trial.game.state_hash());
            assert_eq!(restored.game.public.players[0].newborns, u8::from(accept));
            assert_eq!(newborns(&restored.game), newborns(&trial.game));

            // Run the same feeding function as harvest on the saved birth
            // state with enough food to measure the required payment.
            let mut fed = restored.game.clone();
            let feeding = vec![FeedingPlan::default(); fed.public.players.len()];
            fed.public.players[0].supply.food = 6;
            fed.feed_after_fields(&feeding).unwrap();
            assert_eq!(
                fed.public.players[0].supply.food,
                if accept { 1 } else { 2 }
            );
        }
    }
}
