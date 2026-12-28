use super::*;

fn d151_web_session(seed: u64) -> Session {
    use crate::cards::card_set_for_game;
    let config = Config {
        players: 4,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards(config.clone(), card_set_for_game(4, true)).expect("D151 web game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "D151");
    }
    game.cards.undealt.retain(|id| id != "D151");
    game.public.players[0].played_cards.push("D151".into());
    game.public.players[0].family = 3;
    game.public.work_quota[0] = 3;
    game.public.active_player = 0;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.pending = None;
    session
}

#[test]
fn d151_web_offer_places_second_person_on_occupied_space() {
    let mut session = d151_web_session(1511);
    session.game.commit_worker_placement(1, Space::DayLaborer);
    session
        .play(&json!({"space":Space::TravelingPlayers,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d151_extra_placement");
    assert_eq!(offer["source_card"], "D151");
    let spaces = offer["spaces"].as_array().unwrap();
    assert!(spaces.contains(&json!(Space::DayLaborer)));
    assert!(spaces.contains(&json!(Space::Forest)));
    assert!(!spaces.contains(&json!(Space::TravelingPlayers)));
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(
            &json!({"decision_id":id,"confirmed":true,"space":Space::TravelingPlayers})
        )
        .is_err());
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":true,"space":Space::DayLaborer}))
        .unwrap();
    assert_eq!(
        session
            .game
            .public
            .space_occupants
            .get(&Space::DayLaborer)
            .copied(),
        Some(2)
    );
    assert_eq!(session.game.public.workers_placed[0], 2);
}

#[test]
fn d151_web_offer_can_be_declined() {
    let mut session = d151_web_session(1512);
    session
        .play(&json!({"space":Space::TravelingPlayers,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d151_extra_placement");
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":false}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed[0], 1);
    assert!(!session.game.has_pending());
}
