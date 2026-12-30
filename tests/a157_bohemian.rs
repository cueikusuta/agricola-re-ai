//! A157 ボヘミアン (Bohemian): at the start of each returning-home phase, if
//! at least one Lessons action space is unoccupied, gain 1 food.
//!
//! Spec: data/bga-card-specs/A157.json (occupation, no cost, 0 points,
//! returning_home_phase trigger, condition lessons_unoccupied_at_least(n=1),
//! gain_resource(good=food, amount=1), optional: false, every_round,
//! permanent). Eligibility: 4 players only.
//!
//! Covers: both Lessons spaces occupied (no food); one Lessons space
//! unoccupied (+1 food); both unoccupied (+1 food); an unrelated occupied
//! space (+1 food); another seat's A157 grants only to its owner.

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::model::{Config, Game, Space};
use std::collections::BTreeMap;

fn game_with_a157(owner: usize) -> Game {
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed: 157,
            additional_action_space_enabled: false,
        },
        card_set_for_game(4, true),
    )
    .expect("4-player card game");
    game.public.players[owner].played_cards.push("A157".into());
    game
}

fn set_occupants(game: &mut Game, spaces: &[Space]) {
    game.public.space_occupants = BTreeMap::new();
    for space in spaces {
        *game.public.space_occupants.entry(*space).or_insert(0) += 1;
    }
}

fn run_returning_home(game: &mut Game) -> Vec<u32> {
    let before: Vec<u32> = game.public.players.iter().map(|p| p.supply.food).collect();
    game.run_pre_harvest_returning_home_stages()
        .expect("returning-home stages run");
    game.public
        .players
        .iter()
        .zip(before)
        .map(|(p, before)| p.supply.food - before)
        .collect()
}

#[test]
fn a157_no_food_when_both_lessons_spaces_are_occupied() {
    let mut game = game_with_a157(0);
    set_occupants(&mut game, &[Space::Lessons, Space::ExtraLessons]);
    let gained = run_returning_home(&mut game);
    assert_eq!(gained, vec![0, 0, 0, 0]);
}

#[test]
fn a157_gains_food_when_one_lessons_space_is_unoccupied() {
    let mut game = game_with_a157(0);
    set_occupants(&mut game, &[Space::Lessons]);
    let gained = run_returning_home(&mut game);
    assert_eq!(gained, vec![1, 0, 0, 0]);
}

#[test]
fn a157_gains_food_when_both_lessons_spaces_are_unoccupied() {
    let mut game = game_with_a157(0);
    set_occupants(&mut game, &[Space::Forest]);
    let gained = run_returning_home(&mut game);
    assert_eq!(gained, vec![1, 0, 0, 0]);
}

#[test]
fn a157_grants_only_to_its_owner() {
    let mut game = game_with_a157(2);
    set_occupants(&mut game, &[]);
    let gained = run_returning_home(&mut game);
    assert_eq!(gained, vec![0, 0, 1, 0]);
}
