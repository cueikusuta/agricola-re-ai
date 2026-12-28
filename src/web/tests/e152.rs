use super::*;

#[test]
fn e152_web_accepts_only_the_current_owners_offer() {
    let game = crate::cards::per_card_generated::e152::tests::opening(0, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let offer = &session.view()["decision"];
    assert_eq!(offer["type"], "e152_minor");
    assert_eq!(offer["options"], json!(["D067", "A014"]));
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id + 1, "e152_minor":1}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id":id, "e152_minor":1}))
        .unwrap();
    assert_eq!(session.game.cards.hands[0], ["D067"]);
    assert_eq!(session.game.public.players[0].supply.food, 0);
}

#[test]
fn e152_web_c016_quotes_the_owner_even_when_another_player_starts() {
    let mut game = crate::cards::per_card_generated::e152::tests::setup(0, 3);
    game.public.start_player = 1;
    game.cards.undealt.retain(|id| id != "C016");
    game.cards.hands[0].push("C016".into());
    game.public.players[0].supply.wood = 3;
    game.public.players[0].farm[12].tile = crate::model::Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.start_round().unwrap();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let offer = &session.view()["decision"];
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|card| card == "C016")
        .unwrap();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"], "e152_minor":index}))
        .unwrap();
    let fences = &session.view()["decision"];
    assert_eq!(fences["type"], "c016_fences");
    assert_eq!(fences["hints"]["available_wood"], 3);
    assert_eq!(session.game.public.active_player, 1);
}
