use super::*;

#[test]
fn a156_web_offer_accepts_and_declines() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut set = crate::cards::verified_basic_card_set(2).unwrap();
    set.definitions
        .push(crate::cards::card_definition("A156").unwrap());
    let mut game = Game::with_cards(config.clone(), set).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A156");
    }
    game.cards.undealt.retain(|id| id != "A156");
    game.public.players[0].played_cards.push("A156".to_owned());
    game.public.players[0].supply.set(Good::Food, 1);
    game.public.players[1].supply.set(Good::Food, 0);
    game.public.active_player = 1;
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));

    let mut session = Session::new(config).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a156_buyer");
    let id = decision["decision_id"].as_u64().unwrap();

    let mut accept = session.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "a156_accept": true}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.food, 0);
    assert_eq!(accept.game.public.players[0].supply.reed, 1);
    assert_eq!(accept.game.public.players[1].supply.food, 1);

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "a156_accept": false}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.food, 1);
    assert_eq!(decline.game.public.players[0].supply.reed, 0);
}
