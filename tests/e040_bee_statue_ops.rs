//! Integration tests for E040 蜂の彫像 (Bee Statue) card-stack ops (Kanban `t_9af2c1b5`).

use agricola_re_ai::cards::{CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::e040_bee_statue_ops::{
    on_after_worker_space_e040, on_play_e040, peek_e040_top, remaining_e040_tokens,
};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn new_test_game() -> Game {
    Game::new(Config {
        players: 2,
        seed: 42,
        ..Config::default()
    })
}

#[test]
fn e040_pops_lifo_on_day_laborer_and_cleans_up_empty_stack() {
    let mut game = new_test_game();
    let placed = on_play_e040(&mut game, 0).expect("on_play_e040");
    assert_eq!(placed, 5);
    assert_eq!(remaining_e040_tokens(&game, 0), 5);
    assert_eq!(peek_e040_top(&game, 0), Some(Good::Grain));

    // Non-DayLaborer spaces must not pop or grant anything.
    assert_eq!(
        on_after_worker_space_e040(&mut game, 0, Space::Forest).expect("forest"),
        None
    );
    assert_eq!(
        on_after_worker_space_e040(&mut game, 0, Space::Fishing).expect("fishing"),
        None
    );
    assert_eq!(remaining_e040_tokens(&game, 0), 5);

    let expected_order = [
        Good::Grain,
        Good::Stone,
        Good::Grain,
        Good::Stone,
        Good::Vegetable,
    ];
    for (idx, expected) in expected_order.iter().copied().enumerate() {
        assert_eq!(peek_e040_top(&game, 0), Some(expected));
        let got = on_after_worker_space_e040(&mut game, 0, Space::DayLaborer).expect("day laborer");
        assert_eq!(got, Some(expected));
        assert_eq!(remaining_e040_tokens(&game, 0), 4 - idx);
    }

    let supply = &game.public.players[0].supply;
    assert_eq!(supply.grain, 2);
    assert_eq!(supply.stone, 2);
    assert_eq!(supply.vegetable, 1);
    assert_eq!(peek_e040_top(&game, 0), None);
    assert!(game.public.card_stacks.is_empty());

    // 6th Day Laborer call is a clean no-op.
    assert_eq!(
        on_after_worker_space_e040(&mut game, 0, Space::DayLaborer).expect("after empty"),
        None
    );
}

#[test]
fn e040_isolates_players_and_validates_bounds() {
    let mut game = new_test_game();
    on_play_e040(&mut game, 0).expect("on_play_e040");

    // Player 1 using Day Laborer does not affect player 0's stack.
    assert_eq!(
        on_after_worker_space_e040(&mut game, 1, Space::DayLaborer).expect("p1"),
        None
    );
    assert_eq!(remaining_e040_tokens(&game, 0), 5);

    // Out-of-bounds player fails closed.
    assert!(on_play_e040(&mut game, 2).is_err());
    assert!(on_after_worker_space_e040(&mut game, 2, Space::DayLaborer).is_err());
}

#[test]
fn e040_preserves_state_hash_and_updates_integrity_hash() {
    let mut game = new_test_game();
    std::sync::Arc::make_mut(&mut game.card_set)
        .definitions
        .push(CardDefinition {
            id: "E040".to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
    game.public.players[0].played_cards.push("E040".to_string());
    let v5_before = game.state_hash();
    let int_before = game.integrity_hash();

    on_play_e040(&mut game, 0).expect("on_play_e040");
    assert_eq!(game.state_hash(), v5_before);
    assert_ne!(game.integrity_hash(), int_before);
    game.validate().expect("game validate");
}
