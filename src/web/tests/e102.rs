use super::*;

#[test]
fn e102_web_accepts_goods_or_decline_and_rejects_stale_answers() {
    let mut session = Session {
        game: Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .unwrap(),
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
        clock: crate::game_clock::GameClock::from_preset(
            2,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    };
    session.game.public.start_player = 0;
    let owner = &mut session.game.public.players[0];
    owner.played_cards.push("E102".into());
    owner.supply.food = 2;
    session.game.start_round().unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "acquirer_purchase");
    let id = decision["decision_id"].as_u64().unwrap();
    assert_eq!(decision["cost"], 2);
    assert!(decision["options"]
        .as_array()
        .unwrap()
        .contains(&json!("cattle")));
    let original = session.game.state_hash();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"purchase":"reed"}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"purchase":"food"}))
        .is_err());
    assert_eq!(session.game.state_hash(), original);
    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id":id,"purchase":null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.food, 2);
    assert!(!decline.game.has_pending());
    session
        .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.food, 0);
    assert_eq!(session.game.public.players[0].supply.reed, 1);
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
        .is_err());
}
