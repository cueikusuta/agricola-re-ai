use super::*;

#[test]
fn d069_web_purchase_offers_accept_and_decline_without_freezing() {
    use crate::cards::card_set_for_game;
    use crate::model::{Good, RoundSpaceAction, RoundSpacePayload};

    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let mut hands = vec![Vec::<String>::new(); 2];
    for kind in [
        crate::cards::CardKind::Occupation,
        crate::cards::CardKind::MinorImprovement,
    ] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in hands.iter_mut() {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    game.public.players[0].supply.food = 1;
    game.public.players[0]
        .schedule_round_space_grant_action(
            1,
            2,
            "D069",
            RoundSpacePayload::Good {
                good: Good::Vegetable,
                amount: 1,
            },
            RoundSpaceAction::BuyPayload { food_cost: 1 },
        )
        .unwrap();
    game.start_round().unwrap();
    assert_eq!(game.pending().map(|p| p.player), Some(0));

    let mut session = Session::new(config).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "d069_purchase");
    assert_eq!(decision["cost"], 1);
    assert_eq!(decision["can_buy"], true);
    let id = decision["decision_id"].as_u64().unwrap();

    let mut accept = session.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "d069_buy": true}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.food, 0);
    assert_eq!(accept.game.public.players[0].supply.vegetable, 1);

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "d069_buy": false}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.food, 1);
    assert_eq!(decline.game.public.players[0].supply.vegetable, 0);
}
