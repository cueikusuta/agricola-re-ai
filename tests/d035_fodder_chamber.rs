//! D035 飼料部屋 (Fodder Chamber): end-game 1 bonus point per threshold
//! number of own livestock (2p: 5 animals/point, 3p: 4, 4p: 3).
//!
//! The card carries the four printed player-count runs guarded by
//! Minimum/MaximumPlayers; `CardSet::projected_for_players` keeps exactly
//! one run per game, so each test projects the band-D set for its player
//! count before scoring.

use agricola_re_ai::cards::{end_game_bonus, verified_band_d_cards, CardSet};
use agricola_re_ai::model::{Animal, Pasture, Player};

fn d035_set(players: usize) -> CardSet {
    CardSet {
        definitions: verified_band_d_cards(),
    }
    .projected_for_players(players)
    .unwrap_or_else(|e| panic!("D035 must project for {players} players: {e}"))
}

/// A player with only D035 in the played area and the given livestock.
/// All species count toward the total (sheep, boar, cattle).
fn owner(sheep: u32, boar: u32, cattle: u32) -> Player {
    let mut p = Player::new(0, 0);
    p.played_cards.push("D035".to_string());
    let mut add = |kind: Animal, quantity: u32, id: u64| {
        if quantity > 0 {
            p.pastures.push(Pasture {
                id: id as u8,
                cells: vec![0, 1],
                animal: Some(kind),
                quantity,
            });
        }
    };
    add(Animal::Sheep, sheep, 0);
    add(Animal::Boar, boar, 1);
    add(Animal::Cattle, cattle, 2);
    p
}

fn bonus(set: &CardSet, sheep: u32, boar: u32, cattle: u32) -> i32 {
    end_game_bonus(
        set,
        agricola_re_ai::score::ScoringInput::new(&owner(sheep, boar, cattle), 0),
    )
}

#[test]
fn d035_two_player_threshold_is_five() {
    // Printed 1/2/3/4+ player table is 7/5/4/3 (not shifted to 2/3/4).
    let set = d035_set(2);
    assert_eq!(bonus(&set, 4, 0, 0), 0);
    assert_eq!(bonus(&set, 5, 0, 0), 1);
    assert_eq!(bonus(&set, 9, 0, 0), 1);
    assert_eq!(bonus(&set, 10, 0, 0), 2);
    assert_eq!(bonus(&set, 14, 0, 0), 2);
    assert_eq!(bonus(&set, 0, 0, 0), 0);
    assert_eq!(bonus(&set, 5, 5, 4), 2);
}

#[test]
fn d035_three_player_threshold_is_four() {
    let set = d035_set(3);
    assert_eq!(bonus(&set, 3, 0, 0), 0);
    assert_eq!(bonus(&set, 4, 0, 0), 1);
    assert_eq!(bonus(&set, 7, 0, 0), 1);
    assert_eq!(bonus(&set, 8, 0, 0), 2);
    assert_eq!(bonus(&set, 10, 0, 0), 2);
    assert_eq!(bonus(&set, 3, 4, 8), 3);
}

#[test]
fn d035_four_player_threshold_is_three() {
    let set = d035_set(4);
    assert_eq!(bonus(&set, 2, 0, 0), 0);
    assert_eq!(bonus(&set, 3, 0, 0), 1);
    assert_eq!(bonus(&set, 5, 0, 0), 1);
    assert_eq!(bonus(&set, 6, 0, 0), 2);
    assert_eq!(bonus(&set, 10, 0, 0), 3);
    assert_eq!(bonus(&set, 11, 0, 0), 3);
    assert_eq!(bonus(&set, 12, 0, 0), 4);
    assert_eq!(bonus(&set, 0, 7, 0), 2);
}
