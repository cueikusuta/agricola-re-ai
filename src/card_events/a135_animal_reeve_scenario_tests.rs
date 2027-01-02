//! A135 家畜官 (Animal Reeve) scenario checks for exact trigger boundaries,
//! the printed free play cost, and the separation between on-play effects and
//! end-game scoring. The existing integration suite in `tests/a135_animal_reeve.rs`
//! covers the printed table and score thresholds; these cases close the
//! remaining resource-payment and timing/boundary gaps without changing it.

use crate::card_events::dispatch_play;
use crate::cards::{all_player_end_game_bonuses, verified_band_a_cards, CardSet};
use crate::model::{Animal, Good, Pasture, Player};
use std::collections::{BTreeMap, BTreeSet};

fn a135_set() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A135")
            .collect(),
    }
}

fn player_with_animals(sheep: u32, boar: u32, cattle: u32) -> Player {
    let mut player = Player::new(0, 0);
    for (id, animal, quantity) in [
        (0, Animal::Sheep, sheep),
        (1, Animal::Boar, boar),
        (2, Animal::Cattle, cattle),
    ] {
        if quantity > 0 {
            player.pastures.push(Pasture {
                id,
                cells: vec![usize::from(id) * 2, usize::from(id) * 2 + 1],
                animal: Some(animal),
                quantity,
            });
        }
    }
    player
}

fn play_a135(mut player: Player, round: u8) -> Player {
    let set = a135_set();
    let card = set.definition("A135").expect("A135 definition");
    // Use the same cost-payment shape as card play. A135's printed cost is
    // empty, so the player's existing supply must remain untouched.
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .expect("pay printed A135 cost");
    }

    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["A135".to_owned()], vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player, Player::new(1, 0), Player::new(2, 0)];
    // The engine moves the card into the played area before dispatching its
    // on-play effects.
    players[0].played_cards.push("A135".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A135",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("dispatch A135 play");
    assert!(pending.is_none(), "A135 must not defer its play effect");
    players.remove(0)
}

#[test]
fn a135_nonmatching_round_boundaries_grant_no_wood() {
    // The printed table is exact, not a range. Check every other valid round
    // around and between its four matching values (remaining rounds 1/3/6/9).
    for round in [1, 2, 3, 4, 5, 7, 8, 10, 11, 13] {
        let player = play_a135(Player::new(0, 0), round);
        assert_eq!(
            player.supply.get(Good::Wood),
            0,
            "round {round} is not one of A135's printed trigger rounds"
        );
    }
}

#[test]
fn a135_free_play_keeps_other_goods_and_scores_only_at_end_game() {
    let mut player = player_with_animals(1, 1, 1);
    for (good, amount) in [
        (Good::Wood, 2),
        (Good::Clay, 3),
        (Good::Reed, 1),
        (Good::Stone, 2),
        (Good::Food, 4),
        (Good::Grain, 2),
        (Good::Vegetable, 1),
    ] {
        player.supply.set(good, amount);
    }

    // Round 9 has six rounds remaining: the on-play table grants three wood.
    player = play_a135(player, 9);
    assert_eq!(player.supply.get(Good::Wood), 5);
    for (good, amount) in [
        (Good::Clay, 3),
        (Good::Reed, 1),
        (Good::Stone, 2),
        (Good::Food, 4),
        (Good::Grain, 2),
        (Good::Vegetable, 1),
    ] {
        assert_eq!(
            player.supply.get(good),
            amount,
            "unexpected payment of {good:?}"
        );
    }
    assert_eq!(player.card_points, 0, "on-play timing must not award score");
    assert_eq!(
        all_player_end_game_bonuses(&a135_set(), std::slice::from_ref(&player))[0],
        0
    );

    // Scoring uses the animal counts present when end scoring is evaluated.
    player.pastures[0].quantity = 3;
    player.pastures[1].quantity = 3;
    player.pastures[2].quantity = 3;
    assert_eq!(
        all_player_end_game_bonuses(&a135_set(), std::slice::from_ref(&player))[0],
        3
    );
    assert_eq!(
        player.card_points, 0,
        "the end-game bonus remains a scoring result"
    );
}
