use super::*;

fn d119_web_session() -> Session {
    let config = Config {
        players: 2,
        seed: 119,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), crate::cards::card_set_for_game(2, true))
        .expect("D119 web game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "D119");
    }
    game.cards.undealt.retain(|id| id != "D119");
    for discarded in game.cards.discarded.values_mut() {
        discarded.retain(|id| id != "D119");
    }
    for player in &mut game.public.players {
        player.played_cards.retain(|id| id != "D119");
    }
    game.public.active_player = 0;
    game.public.start_player = 0;
    game.public.players[0].played_cards.push("D119".to_owned());
    game.public.players[0].supply.wood = 6;
    if !game
        .public
        .revealed
        .contains(&crate::model::RoundCard::Fencing)
    {
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == crate::model::RoundCard::Fencing)
        {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = crate::model::RoundCard::Fencing;
            game.hidden_round_deck[pos] = displaced;
        }
    }
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.pending = None;
    session
}

#[test]
fn d119_web_offer_accepts_gain_exchange_and_decline() {
    let mut initial = d119_web_session();
    initial
        .play(&json!({
            "space": Space::Fencing,
            "detail": Detail::Fence { pastures: vec![vec![4]] }
        }))
        .unwrap();
    assert!(
        initial.game.has_pending(),
        "D119 pending should remain after play"
    );
    let offer = initial.view()["decision"].clone();
    assert_eq!(offer["type"], "before_worker_gain_or_exchange");
    assert_eq!(offer["source_card"], "D119");
    let id = offer["decision_id"].as_u64().unwrap();

    for (input, expected_reed) in [
        (json!({"decision_id": id, "choice": "gain"}), 0u32),
        (
            json!({"decision_id": id, "choice": "exchange", "count": 2}),
            2u32,
        ),
        (json!({"decision_id": id, "choice": "decline"}), 0u32),
    ] {
        let mut trial = initial.clone();
        trial.resolve_decision(&input).unwrap();
        assert!(trial.pending.is_none());
        assert_eq!(trial.game.public.players[0].supply.reed, expected_reed);
    }
}
