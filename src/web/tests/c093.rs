use super::*;

fn c093_web_session(seed: u64) -> Session {
    use crate::cards::verified_basic_card_set;
    let mut set = verified_basic_card_set(2).unwrap();
    if set.definition("C093").is_none() {
        let definition = crate::cards::verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C093")
            .expect("C093 definition");
        set.definitions.push(definition);
    }
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), set).expect("C093 web game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C093");
    }
    game.cards.undealt.retain(|id| id != "C093");
    game.public.players[0].played_cards.push("C093".into());
    game.public.active_player = 0;
    game.public.work_quota[0] = 2;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.pending = None;
    session
}

#[test]
fn c093_web_offer_places_stone_from_general_supply_and_grants_extra_turn() {
    use crate::model::Good;
    let mut session = c093_web_session(9301);
    let stone_before = session.game.public.players[0].supply.get(Good::Stone);
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "place_on_other_and_extra_worker");
    assert_eq!(offer["source_card"], "C093");
    assert_eq!(offer["other_space"], json!(Space::ClayPit));
    assert_eq!(offer["good"], json!(Good::Stone));
    assert_eq!(offer["amount"], 1);
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":true}))
        .unwrap();
    assert_eq!(
        session
            .game
            .public
            .space_extra_goods
            .get(&Space::ClayPit)
            .and_then(|goods| goods.get(&Good::Stone))
            .copied(),
        Some(1)
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Stone),
        stone_before
    );
    assert_eq!(session.game.public.active_player, 0);
}

#[test]
fn c093_web_offer_can_be_declined() {
    let mut session = c093_web_session(9302);
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "place_on_other_and_extra_worker");
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":false}))
        .unwrap();
    assert!(session.game.public.space_extra_goods.is_empty());
}

#[test]
fn c093_web_final_worker_offer_stages_before_manual_harvest() {
    let mut session = c093_web_session(9303);
    session.game.public.round = 4;
    session.game.public.work_quota = vec![1, 1];
    session.game.public.workers_placed = vec![0, 1];
    session.game.public.active_player = 0;
    assert!(session.game.will_harvest_after_work());
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "place_on_other_and_extra_worker");
    assert!(session.view()["harvest"].is_null());
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":true}))
        .unwrap();
    assert!(matches!(&session.pending, Some(PendingHarvest::Feeding(_))));
}
