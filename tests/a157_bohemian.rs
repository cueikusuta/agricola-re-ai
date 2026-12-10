//! Tests for A157 ボヘミアン (Bohemian) through the real engine
//! `start_round` path.
//!
//! Printed effect: at the start of each round, 1 food if the Lessons
//! space holds at least one occupant (previous round's usage). The
//! production path previously cleared `public.used` before the round-start
//! dispatch, so the card was dormant; `Game::start_round` now snapshots the
//! previous round's used set and hands the snapshot to the dispatch. These
//! tests pin that behaviour (positive: Lessons used last round -> food 1;
//! negative: only other spaces used -> no food).

use agricola_re_ai::cards::{verified_round_and_harvest_cards, CardSet};
use agricola_re_ai::model::{Config, Game, Space};
use std::collections::BTreeSet;

/// Verified two-player preset plus the A157 definition appended.
fn set_with_a157() -> CardSet {
    let mut set = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    let a157 = verified_round_and_harvest_cards()
        .into_iter()
        .find(|c| c.id == "A157")
        .expect("A157 must be defined in verified_round_and_harvest_cards");
    set.definitions.push(a157);
    set
}

/// Move A157 into player 0's played area, keeping the "every implemented
/// card occupies exactly one zone" partition valid.
fn relocate_a157(game: &mut Game) {
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "A157");
    }
    game.cards.undealt.retain(|id| id != "A157");
    game.public.players[0].played_cards.push("A157".to_owned());
}

fn a157_fixture(used: BTreeSet<Space>) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_a157();
    let mut game = Game::with_cards(config, set).unwrap();
    relocate_a157(&mut game);
    game.public.players[0].supply.food = 0;
    // Simulate the previous round's usage: `used` is what the previous
    // round left behind before `start_round` clears it for the new round.
    game.public.used = used;
    game
}

#[test]
fn a157_gains_food_at_round_start_when_lessons_used_last_round() {
    let mut game = a157_fixture(BTreeSet::from([Space::Lessons]));
    game.start_round().unwrap();
    assert_eq!(
        game.public.players[0].supply.food, 1,
        "A157 must grant 1 food at round start when Lessons was used last round"
    );
}

#[test]
fn a157_no_food_when_lessons_not_used_last_round() {
    let mut game = a157_fixture(BTreeSet::from([Space::Forest]));
    game.start_round().unwrap();
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "A157 must not grant food when Lessons was not used last round"
    );
}
