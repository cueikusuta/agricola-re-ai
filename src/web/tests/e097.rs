use super::*;

#[test]
fn e097_web_quotes_live_minor_after_occupation_and_retains_manual_harvest() {
    for harvesting in [false, true] {
        let game = Game::e097_fixture_before_third(harvesting);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let action = json!({"space":Space::Lessons,
            "detail":Detail::PlayOccupation { card_id:"E097".to_owned() }});
        session.play(&action).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e097_beneficiary_play");
        let choices = offer["choices"].as_array().unwrap();
        let decline = choices
            .iter()
            .find(|row| row["occupation"].is_null())
            .unwrap();
        assert!(decline["minors"]
            .as_array()
            .unwrap()
            .contains(&json!("B056")));
        assert!(!decline["minors"]
            .as_array()
            .unwrap()
            .contains(&json!("E018")));
        let occupation = choices
            .iter()
            .find(|row| row["occupation"]["card_id"] == "A112")
            .unwrap()["occupation"]
            .clone();
        assert!(choices
            .iter()
            .find(|row| row["occupation"] == occupation)
            .unwrap()["minors"]
            .as_array()
            .unwrap()
            .contains(&json!("E018")));
        let id = offer["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,
            "occupation":occupation,"minor":"E018"}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,
            "occupation":null,"minor":"E018"}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        session
            .resolve_decision(&json!({"decision_id":id,
            "occupation":occupation,"minor":"E018"}))
            .unwrap();
        if harvesting {
            let Some(PendingHarvest::Feeding(work)) = &session.pending else {
                panic!("Beneficiary must reach manual feeding after final work");
            };
            let prepared = work.preview(&session.game, None).unwrap();
            assert!(prepared.players[0]
                .played_cards
                .contains(&"A112".to_owned()));
            assert!(prepared.players[0]
                .played_cards
                .contains(&"E018".to_owned()));
            session
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
                panic!("Beneficiary must reach breeding");
            };
            let fed = work.preview(&session.game, Some(feeding)).unwrap();
            session
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
        }
        assert!(session.game.public.players[0]
            .played_cards
            .contains(&"A112".to_owned()));
        assert!(session.game.public.players[0]
            .played_cards
            .contains(&"E018".to_owned()));
        let saved = session.game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&saved).unwrap().state_hash(),
            session.game.state_hash()
        );
    }
}

#[test]
fn last_human_e097_granted_paper_knife_completes_before_manual_harvest() {
    let game = Game::e097_paper_knife_fixture(true);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::Lessons,
            "detail":Detail::PlayOccupation {card_id:"E097".into()}
        }))
        .unwrap();
    let e097 = session.view()["decision"].clone();
    assert_eq!(e097["type"], "e097_beneficiary_play");
    session
        .resolve_decision(&json!({"decision_id":e097["decision_id"],
        "occupation":null,"minor":"A003"}))
        .unwrap();
    let knife = session.view()["decision"].clone();
    assert_eq!(knife["type"], "a003_select");
    assert_ne!(knife["decision_id"], e097["decision_id"]);
    assert_eq!(session.game.public, before);
    let cards = knife["eligible"]
        .as_array()
        .unwrap()
        .iter()
        .take(knife["count"].as_u64().unwrap() as usize)
        .cloned()
        .collect::<Vec<_>>();
    session
        .resolve_decision(&json!({"decision_id":knife["decision_id"],
        "paper_knife":{"answer":"select","cards":cards}}))
        .unwrap();
    let drawn = session.view()["decision"].clone();
    assert_eq!(drawn["type"], "a003_drawn");
    assert_ne!(drawn["decision_id"], knife["decision_id"]);
    session
        .resolve_decision(&json!({"decision_id":drawn["decision_id"],
        "paper_knife":{"answer":"play","play":false}}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("both actual Paper Knife children must finish before feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.workers_placed, vec![2, 2]);
    assert_eq!(
        projected.players[0].supply.wood,
        before.players[0].supply.wood - 1
    );
    assert!(!projected.players[0]
        .played_cards
        .contains(&"A003".to_owned()));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("Paper Knife must preserve manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert!(session.game.cards.hands[1].contains(&"A003".to_owned()));
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}
