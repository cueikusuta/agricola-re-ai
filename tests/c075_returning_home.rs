//! C075 薪 (Firewood): at every round's Return Home phase, place 1 wood on
//! this card from the supply.
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::model::{Config, Good, Game};

fn wood_on_card(game: &Game) -> u32 {
    game.public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get("C075"))
        .and_then(|goods| goods.get(&Good::Wood))
        .copied()
        .unwrap_or(0)
}

#[test]
fn c075_places_wood_on_card_each_returning_home_phase() {
    let set = card_set_for_game(2, true);
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 75,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|card| card != "C075");
    }
    game.cards.undealt.retain(|card| card != "C075");
    game.public.players[0].played_cards.push("C075".into());

    game.dispatch_round_end().expect("round 1 end");
    assert_eq!(wood_on_card(&game), 1);
    game.public.round = 2;
    game.dispatch_round_end().expect("round 2 end");
    assert_eq!(wood_on_card(&game), 2);
}
