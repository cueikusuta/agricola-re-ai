#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Game, Good, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};
use card_deal::game_with_explicit_cards;
use serde_json::json;

fn c093_game(seed: u64) -> Game {
    let mut game = game_with_explicit_cards(2, seed, 0, &[&["C093"], &[]]);
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C093");
    }
    game.cards.undealt.retain(|id| id != "C093");
    game.public.players[0].played_cards.push("C093".into());
    game.public.active_player = 0;
    game
}

fn game_with_c093_in_play(seed: u64) -> Game {
    let mut game = game_with_explicit_cards(2, seed, 0, &[&["C093"], &[]]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C093".into(),
        },
    })
    .expect("C093 is playable at Lessons");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C093"));
    game.public.active_player = 0;
    game
}

fn extra_stone(game: &Game, space: Space) -> u32 {
    game.public
        .space_extra_goods
        .get(&space)
        .and_then(|goods| goods.get(&Good::Stone))
        .copied()
        .unwrap_or(0)
}

fn use_space(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn expect_c093_offer(game: &mut Game, space: Space) {
    let transition = game
        .apply_with_decisions(use_space(space))
        .expect("the worker action pauses on C093");
    assert!(
        matches!(transition, Transition::Paused(_)),
        "C093 must ask the owner"
    );
    assert!(game.pending().is_some(), "C093 offer");
}

#[test]
fn c093_forest_places_stone_on_clay_pit_from_general_supply() {
    let mut game = c093_game(93);
    let stone_before = game.public.players[0].supply.stone;
    expect_c093_offer(&mut game, Space::Forest);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accepting C093 resolves");

    assert_eq!(extra_stone(&game, Space::ClayPit), 1);
    assert_eq!(extra_stone(&game, Space::Forest), 0);
    assert_eq!(
        game.public.players[0].supply.stone, stone_before,
        "the stone comes from the general supply, not the owner's stock"
    );
}

#[test]
fn c093_clay_pit_places_stone_on_forest_and_chains_a_second_activation() {
    let mut game = c093_game(94);
    let stone_before = game.public.players[0].supply.stone;

    expect_c093_offer(&mut game, Space::Forest);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accepting C093 resolves");
    assert_eq!(game.public.active_player, 0, "the extra person must move now");
    assert_eq!(extra_stone(&game, Space::ClayPit), 1);

    expect_c093_offer(&mut game, Space::ClayPit);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accepting the second C093 offer resolves");

    assert_eq!(extra_stone(&game, Space::Forest), 1);
    assert_eq!(extra_stone(&game, Space::ClayPit), 0);
    assert_eq!(
        game.public.players[0].supply.stone,
        stone_before + 1,
        "the Clay Pit worker collected the previously placed stone"
    );
}

#[test]
fn c093_decline_leaves_the_other_space_unchanged() {
    let mut game = c093_game(95);
    expect_c093_offer(&mut game, Space::Forest);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": false}),
    })
    .expect("declining C093 resolves");

    assert_eq!(extra_stone(&game, Space::ClayPit), 0);
    assert_eq!(extra_stone(&game, Space::Forest), 0);
}

#[test]
fn c093_still_places_the_stone_when_no_person_remains() {
    let mut game = game_with_c093_in_play(96);
    expect_c093_offer(&mut game, Space::Forest);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accepting C093 resolves");

    assert_eq!(extra_stone(&game, Space::ClayPit), 1);
    assert_eq!(game.public.workers_placed[0], 2);
    assert_ne!(
        game.public.active_player, 0,
        "no extra worker turn is possible at the quota"
    );
    assert!(game.pending().is_none());
}
