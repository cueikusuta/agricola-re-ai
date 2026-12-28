use super::*;

#[test]
fn d016_web_stable_offer_builds_and_declines_before_sheep_market() {
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Good, RoundCard, Space};

    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut set = crate::cards::verified_basic_card_set(2).unwrap();
    set.definitions
        .push(crate::cards::per_card_generated::d016::card_definition());
    let mut game = Game::with_cards(config.clone(), set).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "D016");
    }
    game.cards.undealt.retain(|id| id != "D016");
    game.public.players[0].played_cards.push("D016".to_owned());
    game.public.players[0].supply.set(Good::Wood, 1);
    game.public.active_player = 0;
    game.public.revealed[0] = RoundCard::SheepMarket;
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
        })
        .unwrap();
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));

    let mut session = Session::new(config).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "build_stable_before_space");
    let id = decision["decision_id"].as_u64().unwrap();
    let site = decision["valid_sites"][0].as_u64().unwrap();

    let mut accept = session.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "build_stable_site": site}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.wood, 0);
    assert_eq!(accept.game.public.players[0].occupied_stables(), 1);

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "build_stable_site": null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.wood, 1);
    assert_eq!(decline.game.public.players[0].occupied_stables(), 0);
}
