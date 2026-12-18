//! B139 森林科学者 (Forest Scientist): at each round's Return Home phase, if
//! no wood remains on the game board's accumulation spaces, gain 1 food —
//! from round 5 on, 2 food instead.
//!
//! Spec: data/bga-card-specs/B139.json (`needs_resolution` on the exact
//! "game board" scope; the implemented reading is the V03
//! `board_accumulation_total(Good(Wood)) == 0` wood-accumulation ledger).
//! Test contract: data/bga-card-tests/B139.json (round3 / round5 /
//! wood-remains cases; the historical `timing-pending` vocabulary gap is
//! closed by the V03 foundation and is pinned by the harvest-round case).
//!
//! 3+ players only (Consul Dirigens 127-147 rule) -> the tests run at three
//! players, and the 2-player pool exclusion is pinned separately.
use agricola_re_ai::cards::{card_set_for_game, verified_band_b_cards};
use agricola_re_ai::model::{Config, Game, Space};

/// A 3-player game whose set carries B139 (already part of the default
/// registry's band pool; the injection dedupes) with only B139 in front of
/// player 0, so the round-end food delta is attributable to it alone.
fn setup_game(seed: u64) -> Game {
    let mut set = card_set_for_game(3, true);
    assert!(
        set.definition("B139").is_some(),
        "B139 must join the default registry band pool"
    );
    let existing: std::collections::HashSet<String> =
        set.definitions.iter().map(|c| c.id.clone()).collect();
    set.definitions.extend(
        verified_band_b_cards()
            .into_iter()
            .filter(|c| c.id == "B139" && !existing.contains(&c.id)),
    );
    let mut game = Game::with_cards(
        Config {
            players: 3,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|c| c != "B139");
    }
    game.cards.undealt.retain(|c| c != "B139");
    game.public.players[0].played_cards.push("B139".to_string());
    game
}

/// Contract case B139-round3: round 3, no wood on the board -> 1 food.
#[test]
fn b139_round3_grants_one_food_when_board_wood_is_empty() {
    let mut game = setup_game(184503);
    game.public.round = 3;
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        game.public.accumulations.remove(&space);
    }
    // A fresh game deals 2 food to the start player and 3 food to the
    // others, so "only the owner is paid" means every non-owner seat keeps
    // its pre-round-end supply (not zero).
    let before: Vec<u32> = game
        .public
        .players
        .iter()
        .map(|player| player.supply.food)
        .collect();

    game.dispatch_round_end().expect("round end");

    assert_eq!(
        game.public.players[0].supply.food,
        before[0] + 1,
        "round 3 with an empty wood ledger grants 1 food"
    );
    // Only the owner is paid.
    for (index, player) in game.public.players.iter().enumerate().skip(1) {
        assert_eq!(player.supply.food, before[index], "non-owners gain nothing");
    }
}

/// Contract case B139-round5: round 5, no wood on the board -> 2 food.
#[test]
fn b139_round5_grants_two_food_when_board_wood_is_empty() {
    let mut game = setup_game(184505);
    game.public.round = 5;
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        game.public.accumulations.remove(&space);
    }
    let before = game.public.players[0].supply.food;

    game.dispatch_round_end().expect("round end");

    assert_eq!(
        game.public.players[0].supply.food,
        before + 2,
        "from round 5 on the gain upgrades to 2 food"
    );
}

/// Contract case B139-wood-remains: any wood standing on a wood accumulation
/// space blocks the gain (2 wood on Forest; 1 wood on Copse).
#[test]
fn b139_wood_on_board_blocks_the_gain() {
    for (seed, space, amount) in [(184511u64, Space::Forest, 2u32), (184512, Space::Copse, 1)] {
        let mut game = setup_game(seed);
        game.public.round = 3;
        game.public.accumulations.insert(space, amount);
        let before = game.public.players[0].supply.food;

        game.dispatch_round_end().expect("round end");

        assert_eq!(
            game.public.players[0].supply.food, before,
            "wood remaining on the board grants nothing"
        );
    }
}

/// The printed trigger is EVERY round's Return Home phase, harvest rounds
/// included — unlike the C084 ライ麦飼料 family which is non-harvest only.
#[test]
fn b139_fires_in_harvest_rounds_too() {
    let mut game = setup_game(184513);
    game.public.round = 4; // harvest round
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        game.public.accumulations.remove(&space);
    }
    let before = game.public.players[0].supply.food;

    game.dispatch_round_end().expect("round end");

    assert_eq!(
        game.public.players[0].supply.food,
        before + 1,
        "round 4's Return Home phase pays the rounds-1-4 tier"
    );
}

/// 3+ players only (127-147 rule): the 2-player deal pool excludes B139,
/// while the 3- and 4-player pools include it.
#[test]
fn b139_eligibility_follows_the_card_number_rule() {
    assert!(
        card_set_for_game(2, true).definition("B139").is_none(),
        "B139 must stay out of the 2-player pool"
    );
    assert!(
        card_set_for_game(3, true).definition("B139").is_some(),
        "B139 joins the 3-player pool"
    );
    assert!(
        card_set_for_game(4, true).definition("B139").is_some(),
        "B139 joins the 4-player pool"
    );
}
