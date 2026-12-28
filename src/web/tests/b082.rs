use super::*;

#[test]
fn b082_owner_choices_survive_ordinary_r4_web_breeding_and_replay() {
    use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

    let (game, last) = b082_before_r4_web_final_worker(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert_ne!(session.game.public.active_player, 0);
    assert!(session.try_cpu_candidate(&last));
    assert!(matches!(
        session.pending,
        Some(PendingHarvest::Feeding(HarvestWork::Ordinary(_)))
    ));
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("normal manual breeding must follow feeding");
    };
    assert!(matches!(action, HarvestWork::Ordinary(_)));
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    session.harvest(&json!({"breeding": breeding})).unwrap();

    let decision = &session.view()["decision"];
    assert_eq!(decision["type"], "asset_value_purchase");
    assert_eq!(decision["options"].as_array().unwrap().len(), 4);
    let id = decision["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let before = session.game.public.players[0].supply.clone();
    for (purchase, food) in [
        (Some(Good::Wood), 1),
        (Some(Good::Clay), 1),
        (Some(Good::Reed), 2),
        (Some(Good::Stone), 2),
        (None, 0),
    ] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(&branch.view()["decision"], decision);
        assert!(branch
            .resolve_decision(&json!({"decision_id": id, "purchase": "food"}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), saved);
        branch
            .resolve_decision(&json!({"decision_id": id, "purchase": purchase}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let mut expected = before.clone();
        expected.food -= food;
        match purchase {
            Some(Good::Wood) => expected.wood += 1,
            Some(Good::Clay) => expected.clay += 1,
            Some(Good::Reed) => expected.reed += 1,
            Some(Good::Stone) => expected.stone += 1,
            None => {}
            _ => unreachable!(),
        }
        assert_eq!(branch.game.public.players[0].supply, expected);
        let saved = branch.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}

#[test]
fn b082_cpu_owner_declines_after_the_human_r4_final_worker() {
    use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

    let (game, last) = b082_before_r4_web_final_worker(1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.human_turn());
    assert!(session.game.will_harvest_after_work());
    session
        .play(&json!({"space": last.space, "detail": last.detail}))
        .unwrap();
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("normal manual breeding must follow feeding");
    };
    assert!(matches!(action, HarvestWork::Ordinary(_)));
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    let start = session.game.log.events.len();
    session.harvest(&json!({"breeding": breeding})).unwrap();
    assert_eq!(session.game.public.round, 5);
    assert!(session.view()["decision"].is_null());
    assert!(session.game.log.events[start..].iter().any(|event| {
        event.player == Some(1)
            && event.kind == "pending_resolution"
            && event
                .payload
                .pointer("/PendingResolution/resolution/payload/purchase")
                == Some(&Value::Null)
    }));
    let saved = session.export_save().unwrap();
    let mut restored = session.clone();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.public, session.game.public);
}
