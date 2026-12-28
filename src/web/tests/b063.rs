use super::*;

#[test]
fn b063_preoccupation_exchange_web_accepts_declines_and_replays() {
    use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_b063_lessons;

    for final_worker in [false, true] {
        let mut initial = Session::new(Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        })
        .unwrap();
        initial.game = game_ready_for_a168_b063_lessons(final_worker);
        initial
            .play(&json!({
                "space":Space::Lessons,
                "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
            }))
            .unwrap();
        let pre_cost = initial.view()["decision"].clone();
        assert_eq!(pre_cost["type"], "a168_b063_exchange");
        assert_eq!(pre_cost["source_card"], "B063");

        for take_exchange in [false, true] {
            let mut trial = initial.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":pre_cost["decision_id"],
                    "confirmed":take_exchange,
                }))
                .unwrap();
            let animal = trial.view()["decision"].clone();
            assert_eq!(animal["type"], "a168_animal_purchase");
            assert_eq!(animal["source_card"], "A168");
            let sheep = animal["options"]
                .as_array()
                .unwrap()
                .iter()
                .position(|option| option["animal"] == "sheep")
                .unwrap();
            trial
                .resolve_decision(&json!({
                    "decision_id":animal["decision_id"],
                    "option":sheep,
                }))
                .unwrap();

            let settled = if final_worker {
                let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                    panic!("card choices must lead to feeding");
                };
                work.preview(&trial.game, None).unwrap()
            } else {
                trial.game.public.clone()
            };
            let owner = &settled.players[0];
            assert_eq!(owner.supply.grain, u32::from(!take_exchange));
            assert_eq!(owner.animal_count(Animal::Sheep), 1);
            if final_worker {
                // The queued cattle sequence replays the sheep purchase
                // from a staged snapshot that no save file represents, so
                // the export stays refused until the harvest completes.
                assert!(trial.export_save().is_err());
                trial
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap();
                let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                    panic!("feeding must lead to breeding");
                };
                let after_feeding = work.preview(&trial.game, Some(feeding)).unwrap();
                let breeding = BreedingPlan::simple(&after_feeding.players[0]);
                trial.harvest(&json!({"breeding":breeding})).unwrap();
                assert_eq!(trial.game.public.round, 5);
            }
            let mut restored = initial.clone();
            restored.import_save(&trial.export_save().unwrap()).unwrap();
            assert_eq!(restored.game.state_hash(), trial.game.state_hash());
        }
    }
}
