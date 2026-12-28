use super::*;

fn c042_web_session(seed: u64) -> Session {
    use crate::cards::verified_basic_card_set;
    use crate::model::RoundCard;
    let mut set = verified_basic_card_set(2).unwrap();
    if set.definition("C042").is_none() {
        set.definitions
            .push(crate::cards::per_card_generated::c042::card_definition());
    }
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), set).expect("C042 web game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C042");
    }
    game.cards.undealt.retain(|id| id != "C042");
    game.public.players[0].played_cards.push("C042".into());
    if !game.public.revealed.contains(&RoundCard::VegetableSeeds) {
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::VegetableSeeds)
        {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::VegetableSeeds;
            game.hidden_round_deck[pos] = displaced;
        }
    }
    game.public.active_player = 0;
    game.public.work_quota[0] = 2;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.pending = None;
    session
}

#[test]
fn c042_web_offer_places_extra_person_on_chosen_accumulation_space() {
    use crate::model::Good;
    let mut session = c042_web_session(4201);
    let forest_before = session
        .game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    session
        .play(&json!({"space":Space::VegetableSeeds,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c042_extra_accumulation");
    assert_eq!(offer["source_card"], "C042");
    let spaces = offer["spaces"].as_array().unwrap();
    assert!(spaces.contains(&json!(Space::Forest)));
    assert!(!spaces.contains(&json!(Space::VegetableSeeds)));
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"space":Space::VegetableSeeds}))
        .is_err());
    assert_eq!(session.view()["decision"], offer);
    session
        .resolve_decision(&json!({"decision_id":id,"space":Space::Forest}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Vegetable), 1);
    assert_eq!(
        player.supply.get(Good::Wood),
        forest_before + 1,
        "the whole Forest pile plus the printed additional wood"
    );
    assert!(!session.game.has_pending());
}

#[test]
fn c042_web_offer_can_be_declined() {
    use crate::model::Good;
    let mut session = c042_web_session(4204);
    session
        .play(&json!({"space":Space::VegetableSeeds,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c042_extra_accumulation");
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":false}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Vegetable), 1);
    assert_eq!(player.supply.get(Good::Wood), 0);
    assert!(!session.game.has_pending());
}

#[test]
fn c042_web_final_worker_offer_stages_before_manual_harvest() {
    let mut session = c042_web_session(4208);
    session.game.public.round = 4;
    session.game.public.work_quota = vec![1, 1];
    session.game.public.workers_placed = vec![0, 1];
    session.game.public.active_player = 0;
    assert!(session.game.will_harvest_after_work());
    session
        .play(&json!({"space":Space::VegetableSeeds,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c042_extra_accumulation");
    assert!(session.view()["harvest"].is_null());
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"confirmed":false}))
        .unwrap();
    assert!(matches!(&session.pending, Some(PendingHarvest::Feeding(_))));
}
