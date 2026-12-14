//! Integration tests for D156 小売業者 (Retail Dealer) card-stack ops (Kanban `t_d3f1cbb7`).

use agricola_re_ai::cards::{CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::d156_retail_dealer_ops::{
    on_after_worker_space_d156, on_play_d156, remaining_d156_goods, D156Gain,
};
use agricola_re_ai::model::{Config, Game, Space};

fn new_4p_game() -> Game {
    Game::new(Config {
        players: 4,
        seed: 42,
        ..Config::default()
    })
}

#[test]
fn d156_grants_grain_and_food_three_times_on_resource_market_then_depletes() {
    let mut game = new_4p_game();
    let start_grain = game.public.players[0].supply.grain;
    let start_food = game.public.players[0].supply.food;

    let placed = on_play_d156(&mut game, 0).expect("on_play_d156");
    assert_eq!(placed, 6);
    assert_eq!(remaining_d156_goods(&game, 0), (3, 3));

    // Non-ResourceMarket spaces do not trigger D156.
    assert_eq!(
        on_after_worker_space_d156(&mut game, 0, Space::DayLaborer).expect("day laborer"),
        None
    );
    assert_eq!(
        on_after_worker_space_d156(&mut game, 0, Space::Forest).expect("forest"),
        None
    );
    assert_eq!(remaining_d156_goods(&game, 0), (3, 3));

    // 3 ResourceMarket uses take (1 grain, 1 food) each time.
    for step in 1..=3u32 {
        let gain = on_after_worker_space_d156(&mut game, 0, Space::ResourceMarket)
            .expect("resource market");
        assert_eq!(gain, Some(D156Gain { grain: 1, food: 1 }));
        assert_eq!(remaining_d156_goods(&game, 0), (3 - step, 3 - step));
    }

    assert_eq!(game.public.players[0].supply.grain, start_grain + 3);
    assert_eq!(game.public.players[0].supply.food, start_food + 3);
    assert!(game.public.card_stacks.is_empty());

    // 4th ResourceMarket use after depletion is a clean no-op.
    assert_eq!(
        on_after_worker_space_d156(&mut game, 0, Space::ResourceMarket).expect("after deplete"),
        None
    );
}

#[test]
fn d156_isolates_players_validates_bounds_and_preserves_state_hash() {
    let mut game = new_4p_game();
    std::sync::Arc::make_mut(&mut game.card_set)
        .definitions
        .push(CardDefinition {
            id: "D156".to_string(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
    game.public.players[0].played_cards.push("D156".to_string());
    let v5_before = game.state_hash();
    let int_before = game.integrity_hash();

    on_play_d156(&mut game, 0).expect("on_play_d156");
    assert_eq!(game.state_hash(), v5_before);
    assert_ne!(game.integrity_hash(), int_before);
    game.validate().expect("game validate");

    // Another player using ResourceMarket does not consume player 0's D156 stack.
    assert_eq!(
        on_after_worker_space_d156(&mut game, 1, Space::ResourceMarket).expect("p1"),
        None
    );
    assert_eq!(remaining_d156_goods(&game, 0), (3, 3));

    // Out-of-bounds player fails closed.
    assert!(on_play_d156(&mut game, 4).is_err());
    assert!(on_after_worker_space_d156(&mut game, 4, Space::ResourceMarket).is_err());
}
