//! A165 猪飼い (Pig Breeder): on play gain 1 pig (boar). At the end of round 12,
//! if the owner has at least 2 boars and legal housing capacity, 1 boar is born
//! (species-specific extra breeding). Once per game.
//!
//! Tests cover:
//! - 正系: card definition exists with OnPlayGainAnimal + RegisterRoundEndExtraBreed
//! - 正系: resolve_round_end_extra_breeds at round 12 breeds 1 boar (>= 2, housing)
//! - 不発: round 11 does not breed; below threshold (1 boar) does not breed
//! - 一度限り: once-per-game guard blocks a second breed at round 12

use agricola_re_ai::breeding::BirthDestination;
use agricola_re_ai::card_special_ops::{resolve_round_end_extra_breeds, RoundEndExtraBreedRule};
use agricola_re_ai::cards::{CardEffect, CardKind, PostPlayDestination};
use agricola_re_ai::model::Animal;
use std::collections::BTreeMap;

fn set_with_a165() -> agricola_re_ai::cards::CardSet {
    let card = a165_card_definition();
    agricola_re_ai::cards::CardSet {
        definitions: vec![card],
    }
}

fn a165_card_definition() -> agricola_re_ai::cards::CardDefinition {
    agricola_re_ai::cards::CardDefinition {
        use_limit: None,
        id: "A165".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainAnimal {
                animal: Animal::Boar,
                amount: 1,
            },
            CardEffect::RegisterRoundEndExtraBreed {
                card_id: "A165".to_string(),
                trigger_round: 12,
                species: Animal::Boar,
                min_animals: 2,
                once_per_game: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn a165_definition(set: &agricola_re_ai::cards::CardSet) -> &agricola_re_ai::cards::CardDefinition {
    set.definitions
        .iter()
        .find(|c| c.id == "A165")
        .expect("A165 definition must exist")
}

#[test]
fn a165_definition_is_occupation_with_pig_effects() {
    let set = set_with_a165();
    let card = a165_definition(&set);
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "A165 cost must be 0");
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    // Effect 1: on play gain 1 boar
    assert!(
        card.effects
            .iter()
            .any(|e| matches!(e, CardEffect::OnPlayGainAnimal { animal: Animal::Boar, amount: 1 })),
        "A165 must have OnPlayGainAnimal(Boar, 1)"
    );

    // Effect 2: register round-12 extra breed rule
    assert!(
        card.effects
            .iter()
            .any(|e| matches!(e, CardEffect::RegisterRoundEndExtraBreed { card_id, trigger_round: 12, species: Animal::Boar, min_animals: 2, once_per_game: true } if card_id == "A165")),
        "A165 must have RegisterRoundEndExtraBreed(card_id=A165, round=12, species=Boar, min=2, once_per_game=true)"
    );
}

#[test]
fn round_end_extra_breed_round_11_no_breed() {
    let mut p = test_player_with_boars(2);
    p.special_ops
        .round_end_extra_breeds
        .push(RoundEndExtraBreedRule::pig_breeder_a165());

    let outcomes = resolve_round_end_extra_breeds(&mut p, 11, false, &BTreeMap::new())
        .expect("round 11 resolution must succeed");

    // Rule only fires at round 12, so no outcomes at round 11.
    assert_eq!(outcomes.len(), 0);
    assert_eq!(p.animal_count(Animal::Boar), 2);
}

#[test]
fn round_end_extra_breed_round_12_breeds_boar() {
    let mut p = test_player_with_boars(2);
    p.special_ops
        .round_end_extra_breeds
        .push(RoundEndExtraBreedRule::pig_breeder_a165());

    let outcomes = resolve_round_end_extra_breeds(&mut p, 12, false, &BTreeMap::new())
        .expect("round 12 resolution must succeed");

    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].destination, Some(BirthDestination::Pasture(0)));
    assert_eq!(p.animal_count(Animal::Boar), 3);
}

#[test]
fn round_end_extra_breed_below_threshold_no_breed() {
    let mut p = test_player_with_boars(1);
    p.special_ops
        .round_end_extra_breeds
        .push(RoundEndExtraBreedRule::pig_breeder_a165());

    let outcomes = resolve_round_end_extra_breeds(&mut p, 12, false, &BTreeMap::new())
        .expect("round 12 resolution must succeed");

    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].destination, None);
    assert_eq!(p.animal_count(Animal::Boar), 1);
}

#[test]
fn round_end_extra_breed_once_per_game() {
    let mut p = test_player_with_boars(2); // pasture capacity 4, 2 boars leaves room for 2 more
    p.special_ops
        .round_end_extra_breeds
        .push(RoundEndExtraBreedRule::pig_breeder_a165());

    // First round 12: breeds 1 boar (2 -> 3)
    let outcomes1 = resolve_round_end_extra_breeds(&mut p, 12, false, &BTreeMap::new())
        .expect("first round 12 must succeed");
    assert_eq!(outcomes1[0].destination, Some(BirthDestination::Pasture(0)));
    assert_eq!(p.animal_count(Animal::Boar), 3);

    // Second round 12: once-per-game guard blocks re-breed (no outcome)
    let outcomes2 = resolve_round_end_extra_breeds(&mut p, 12, false, &BTreeMap::new())
        .expect("second round 12 must succeed");
    assert_eq!(outcomes2.len(), 0);
    assert_eq!(p.animal_count(Animal::Boar), 3);
}

// Helper: create a player with `num_boars` boars in pasture 0 (2-cell pasture, capacity 4).
fn test_player_with_boars(num_boars: u32) -> agricola_re_ai::model::Player {
    let mut p = agricola_re_ai::model::Player::new(0, 0);
    p.pastures = vec![agricola_re_ai::model::Pasture {
        id: 0,
        cells: vec![0, 1],
        animal: Some(Animal::Boar),
        quantity: num_boars,
    }];
    p
}
