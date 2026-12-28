use super::*;

#[test]
fn d132_normal_web_final_harvest_keeps_owner_choice_and_d099() {
    use crate::card_events::d132_unused_space_exemption_scenario_tests::d132_web_final_worker;

    for (owner, d099, accept) in [
        (0, false, true),
        (0, true, true),
        (0, true, false),
        (2, false, false),
    ] {
        let (game, last) = d132_web_final_worker(owner, d099);
        let mut session = Session::new(game.config.clone()).unwrap();
        if owner != 0 {
            let mut probe = game.clone();
            assert!(matches!(
                probe.apply_with_decisions(last.clone()).unwrap(),
                Transition::Paused(_)
            ));
            let pending = probe.pending().unwrap();
            assert_eq!(pending.player, owner);
            assert!(pending.is_d132_exemption_offer());
        }
        session.game = game;
        assert!(session.game.will_harvest_after_work());
        assert!(session.try_cpu_candidate(&last));
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
            panic!("normal manual breeding must follow feeding");
        };
        let preview = action.preview(&session.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&preview.players[0]);
        session.harvest(&json!({"breeding": breeding})).unwrap();

        if d099 {
            assert!(session.game.public.players[owner].supply.clay > 0);
        }
        let mut saw_d132 = false;
        let mut saw_d099 = false;
        for _ in 0..2 {
            let decision = session.view()["decision"].clone();
            if session.game.public.finished {
                break;
            }
            let id = decision["decision_id"].as_u64().unwrap();
            match decision["type"].as_str().unwrap() {
                "d132_exemption" => {
                    saw_d132 = true;
                    let saved = session.export_save().unwrap();
                    session.import_save(&saved).unwrap();
                    assert_eq!(session.view()["decision"], decision);
                    let site = decision["sites"][0].as_u64().unwrap();
                    let food = session.game.public.players[0].supply.food;
                    assert!(session
                        .resolve_decision(&json!({"decision_id": id, "sites": [site, site]}))
                        .is_err());
                    assert_eq!(session.export_save().unwrap(), saved);
                    let sites = if accept { vec![site] } else { vec![] };
                    session
                        .resolve_decision(&json!({"decision_id": id, "sites": sites}))
                        .unwrap();
                    assert_eq!(
                        session.game.public.players[0].supply.food,
                        food - u32::from(accept)
                    );
                }
                "final_harvest_bonus" => {
                    saw_d099 = true;
                    let clay = session.game.public.players[owner].supply.clay;
                    let saved = session.export_save().unwrap();
                    session.import_save(&saved).unwrap();
                    assert_eq!(session.view()["decision"], decision);
                    session
                        .resolve_decision(&json!({"decision_id": id, "count": 1}))
                        .unwrap();
                    assert_eq!(session.game.public.players[owner].supply.clay, clay - 1);
                }
                _ => panic!("unexpected final harvest decision: {decision}"),
            }
            if session.game.public.finished {
                break;
            }
        }
        assert_eq!(saw_d132, owner == 0);
        assert_eq!(saw_d099, d099);
        assert!(session.game.public.finished);
        assert_eq!(
            session.game.public.players[owner].unused_space_food_exemptions,
            u32::from(accept)
        );
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert_eq!(
            session.game.public.players[owner].unused_space_food_exemptions,
            u32::from(accept)
        );
        if !accept {
            continue;
        }
        let mut tampered = saved.clone();
        tampered["game"]["public"]["players"][0]["unused_space_food_exemptions"] = json!(0);
        assert!(session.import_save(&tampered).is_err());
        assert_eq!(session.export_save().unwrap(), saved);
    }
}
