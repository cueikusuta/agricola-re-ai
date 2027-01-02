//! E052 小部屋 (Cubbyhole): cost 1 reed + (1 wood OR 1 clay), 1 printed point.
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn game_with_e052() -> Game {
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed: 52,
            additional_action_space_enabled: false,
        },
        card_set_for_game(4, true),
    )
    .unwrap();
    game.public.active_player = 0;
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E052");
    }
    game.cards.undealt.retain(|id| id != "E052");
    game.cards.hands[0].push("E052".into());
    game
}

#[test]
fn e052_pays_one_reed_and_chosen_wood_or_clay() {
    for (option, good) in [(0usize, Good::Wood), (1usize, Good::Clay)] {
        let mut game = game_with_e052();
        let p = &mut game.public.players[0];
        p.supply.reed = 1;
        p.supply.set(good, 1);
        let other = if good == Good::Wood { Good::Clay } else { Good::Wood };
        p.supply.set(other, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "E052".into(),
                option,
            },
        })
        .unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Reed), 0);
        assert_eq!(p.supply.get(good), 0);
        assert_eq!(p.supply.get(other), 0);
        assert_eq!(p.card_points, 1);
        assert!(p.played_cards.contains(&"E052".to_string()));
    }
}
