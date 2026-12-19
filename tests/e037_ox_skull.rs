//! E037 牛の頭骨 (Ox Skull) — single-card chapter tests.
//!
//! Printed text (Compendium v4.1, cross-checked against the BGA wiki):
//! minor improvement, no cost, prerequisite 1 cattle, 0 printed points.
//! When played, gain 1 food. At final scoring, if the owner has no cattle,
//! gain 3 bonus points. Spec: `data/bga-card-specs/E037.json`
//! (`bga_checked` 2026-11-09); spec cases `E037-on-play-food`,
//! `E037-normal`, `E037-not-triggered`.
use agricola_re_ai::cards::{
    can_play, card_set_for_game, end_game_bonus, play as play_card, verified_band_e_cards,
    CardKind, CardSet,
};
use agricola_re_ai::model::{Animal, Good, Pasture, Player};

const E037: &str = "E037";

/// A card set carrying E037's real definition and nothing else that scores,
/// so `end_game_bonus` reflects only E037.
fn e037_set() -> CardSet {
    CardSet {
        definitions: verified_band_e_cards()
            .into_iter()
            .filter(|card| card.id == E037)
            .collect(),
    }
}

fn cattle_pasture(id: u8, quantity: u32) -> Pasture {
    Pasture {
        id,
        cells: vec![id as usize * 2, id as usize * 2 + 1],
        animal: Some(Animal::Cattle),
        quantity,
    }
}

fn player_with_cattle(cattle: u32) -> Player {
    let mut player = Player::new(0, 0);
    if cattle > 0 {
        player.pastures.push(cattle_pasture(0, cattle));
    }
    player
}

#[test]
fn e037_is_registered_in_the_default_card_sets() {
    for players in [2usize, 3, 4] {
        let set = card_set_for_game(players, true);
        let card = set.definition(E037).expect("E037 must be in the pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
    }
}

#[test]
fn e037_on_play_food_spec_case() {
    // Spec case E037-on-play-food: with 1 cattle, playing the card gains 1 food.
    let set = e037_set();
    let mut player = player_with_cattle(1);
    let mut hand = vec![E037.to_owned()];
    let food_before = player.supply.get(Good::Food);
    play_card(
        &set,
        &mut hand,
        &mut player,
        E037,
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("E037 must be playable with 1 cattle");
    assert_eq!(player.supply.get(Good::Food), food_before + 1);
    assert_eq!(hand, Vec::<String>::new(), "card moved to played");
    assert_eq!(player.played_cards, vec![E037.to_owned()]);
    assert_eq!(player.card_points, 0, "printed points stay 0");
}

#[test]
fn e037_requires_one_cattle_to_play() {
    let set = e037_set();
    let card = set.definition(E037).expect("E037 definition").clone();
    let without = player_with_cattle(0);
    let with = player_with_cattle(1);
    assert!(!can_play(&set, &card, &without, 1, 0));
    assert!(can_play(&set, &card, &with, 1, 0));

    let mut player = player_with_cattle(0);
    let mut hand = vec![E037.to_owned()];
    assert!(play_card(
        &set,
        &mut hand,
        &mut player,
        E037,
        CardKind::MinorImprovement,
        1,
        0
    )
    .is_err());
}

#[test]
fn e037_normal_spec_case_scores_three_without_cattle() {
    // Spec case E037-normal: at final scoring, 0 cattle -> +3 bonus points.
    let set = e037_set();
    let mut player = player_with_cattle(0);
    player.played_cards.push(E037.to_owned());
    assert_eq!(end_game_bonus(&set, &player), 3);
}

#[test]
fn e037_not_triggered_spec_case_scores_nothing_with_cattle() {
    // Spec case E037-not-triggered: at final scoring, 1+ cattle -> no bonus.
    let set = e037_set();
    for cattle in [1, 4] {
        let mut player = player_with_cattle(cattle);
        player.played_cards.push(E037.to_owned());
        assert_eq!(end_game_bonus(&set, &player), 0, "cattle = {cattle}");
    }
}
