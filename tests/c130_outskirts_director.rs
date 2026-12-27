#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Game, Good, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};
use card_deal::game_with_explicit_cards;
use serde_json::json;

fn c130_game(seed: u64) -> Game {
    let mut game = game_with_explicit_cards(3, seed, 0, &[&["C130"], &[], &[]]);
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C130");
    }
    game.cards.undealt.retain(|id| id != "C130");
    for discarded in game.cards.discarded.values_mut() {
        discarded.retain(|id| id != "C130");
    }
    game.public.players[0].played_cards.push("C130".into());
    game.public.active_player = 0;
    game
}

fn extra_reed(game: &Game, space: Space) -> u32 {
    game.public
        .space_extra_goods
        .get(&space)
        .and_then(|goods| goods.get(&Good::Reed))
        .copied()
        .unwrap_or(0)
}

fn use_space(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn expect_c130_offer(game: &mut Game, space: Space) {
    let transition = game
        .apply_with_decisions(use_space(space))
        .expect("the worker action pauses on C130");
    assert!(
        matches!(transition, Transition::Paused(_)),
        "C130 must ask the owner"
    );
    assert!(game.pending().is_some(), "C130 offer");
}

fn confirm(game: &mut Game) {
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accepting C130 resolves");
}

#[test]
fn c130_play_at_lessons_has_no_on_play_effect() {
    let mut game = game_with_explicit_cards(3, 129, 0, &[&["C130"], &[], &[]]);
    let reed_before = game.public.players[0].supply.reed;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C130".into(),
        },
    })
    .expect("C130 is playable with 3 players");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C130"));
    assert_eq!(game.public.players[0].supply.reed, reed_before);
}

#[test]
fn c130_copse_places_two_reed_on_hollow_from_general_supply_and_repeats_turn() {
    let mut game = c130_game(130);
    let reed_before = game.public.players[0].supply.reed;

    expect_c130_offer(&mut game, Space::Copse);
    confirm(&mut game);

    assert_eq!(extra_reed(&game, Space::Hollow), 2);
    assert_eq!(extra_reed(&game, Space::Copse), 0);
    assert_eq!(
        game.public.players[0].supply.reed, reed_before,
        "the reed comes from the general supply, not the owner's stock"
    );
    assert_eq!(
        game.public.active_player, 0,
        "the owner immediately places another person"
    );
    assert_eq!(game.immediate_extra_worker_player, None);
}

#[test]
fn c130_hollow_places_two_reed_on_copse_and_repeats_turn() {
    let mut game = c130_game(131);
    let reed_before = game.public.players[0].supply.reed;

    expect_c130_offer(&mut game, Space::Hollow);
    confirm(&mut game);

    assert_eq!(extra_reed(&game, Space::Copse), 2);
    assert_eq!(extra_reed(&game, Space::Hollow), 0);
    assert_eq!(game.public.players[0].supply.reed, reed_before);
    assert_eq!(game.public.active_player, 0);
}

#[test]
fn c130_decline_leaves_the_other_space_unchanged_and_passes_turn() {
    let mut game = c130_game(132);

    expect_c130_offer(&mut game, Space::Copse);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed": false}),
    })
    .expect("declining C130 resolves");

    assert_eq!(extra_reed(&game, Space::Hollow), 0);
    assert_eq!(extra_reed(&game, Space::Copse), 0);
    assert_ne!(game.public.active_player, 0);
}

#[test]
fn c130_still_places_the_reed_when_no_extra_person_remains() {
    let mut game = c130_game(133);
    game.public.work_quota[0] = 1;

    expect_c130_offer(&mut game, Space::Copse);
    confirm(&mut game);

    assert_eq!(extra_reed(&game, Space::Hollow), 2);
    assert_eq!(game.public.workers_placed[0], 1);
    assert_ne!(
        game.public.active_player, 0,
        "no extra worker turn is possible at the quota"
    );
    assert!(game.pending().is_none());
}

#[test]
fn c130_chains_hollow_to_copse_with_two_extra_placements() {
    let mut game = c130_game(134);
    game.public.players[0].family = 3;
    game.public.work_quota[0] = 3;
    let reed_before = game.public.players[0].supply.reed;

    expect_c130_offer(&mut game, Space::Hollow);
    confirm(&mut game);
    assert_eq!(extra_reed(&game, Space::Copse), 2);
    assert_eq!(game.public.active_player, 0);

    expect_c130_offer(&mut game, Space::Copse);
    assert_eq!(
        game.public.players[0].supply.reed,
        reed_before + 2,
        "the extra Copse placement collects the previously placed reed"
    );
    confirm(&mut game);
    assert_eq!(extra_reed(&game, Space::Copse), 0);
    assert_eq!(extra_reed(&game, Space::Hollow), 2);
    assert_eq!(game.public.active_player, 0);

    game.apply_with_decisions(use_space(Space::DayLaborer))
        .expect("use the second extra placement");
    assert_eq!(game.public.workers_placed[0], 3);
}

#[test]
fn c130_does_not_trigger_outside_copse_and_hollow() {
    let mut game = c130_game(135);
    let transition = game
        .apply_with_decisions(use_space(Space::Forest))
        .expect("use Forest");
    assert!(matches!(transition, Transition::Completed));
    assert!(!game.has_pending());
}
