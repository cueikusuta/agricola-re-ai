//! Tests for C038 キリスト教 (Christianity).
//! Printed: minor improvement, free, 2 points;
//! prerequisite: exactly 1 sheep;
//! on play, each player except the owner gains 1 food.
use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    can_play, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Good, Pasture, Player};
use std::collections::{BTreeMap, BTreeSet};

fn c038_def() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C038".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 2,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Sheep,
                    number: 1,
                },
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::AnimalCountLess {
                    animal: Animal::Sheep,
                    number: 2,
                },
            },
            CardEffect::OnPlayGainEachOtherPlayer {
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn with_sheep(count: u32) -> Player {
    let mut p = Player::new(0, 0);
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![],
        animal: Some(Animal::Sheep),
        quantity: count,
    });
    p
}

fn dispatch_c038(set: &CardSet, sheep: u32, players: usize) -> Vec<u32> {
    let owner = with_sheep(sheep);
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["C038".to_owned()]],
        ..Default::default()
    };
    let mut table: Vec<Player> = (0..players).map(|i| Player::new(i, 0)).collect();
    table[0] = owner;
    table[0].played_cards.push("C038".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "C038",
        0,
        &mut cards,
        &mut table,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true, // is_improvement_action
    )
    .unwrap_or_else(|e| panic!("dispatch_play C038: {e}"));
    table.iter().map(|p| p.supply.food).collect()
}

#[test]
fn c038_registered_in_band_c() {
    let set = agricola_re_ai::cards::verified_band_c_cards();
    let card = set
        .iter()
        .find(|c| c.id == "C038")
        .expect("C038 registered");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.points, 2);
    assert_eq!(card.cost, vec![]);
}

#[test]
fn c038_prereq_exactly_one_sheep() {
    let set = CardSet {
        definitions: vec![c038_def()],
    };
    let card = set.definition("C038").unwrap();
    // 0 sheep: exactly-1 not satisfied
    assert!(!can_play(&set, card, &with_sheep(0), 1, 0));
    // 1 sheep: playable (free)
    assert!(can_play(&set, card, &with_sheep(1), 1, 0));
    // 2 sheep: not exactly 1
    assert!(!can_play(&set, card, &with_sheep(2), 1, 0));
}

#[test]
fn c038_on_play_each_other_player_gains_food() {
    let set = CardSet {
        definitions: vec![c038_def()],
    };
    // 3 players, owner has 1 sheep: both others gain 1 food, owner gains none
    let foods = dispatch_c038(&set, 1, 3);
    assert_eq!(foods, vec![0, 1, 1]);
    // 2 players: the single other player gains 1 food
    let foods = dispatch_c038(&set, 1, 2);
    assert_eq!(foods, vec![0, 1]);
}

#[test]
fn c038_printed_points() {
    let set = CardSet {
        definitions: vec![c038_def()],
    };
    let card = set.definition("C038").unwrap();
    assert_eq!(card.points, 2);
}
