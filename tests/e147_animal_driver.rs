//! E147 家畜追い立て人 (Animal Driver): at the start of every harvest,
//! the highest fenced-stable threshold grants one matching animal:
//! 1 -> sheep, 2 -> wild boar, 3+ -> cattle. The thresholds are not cumulative.
//!
//! Scenarios call the production `dispatch_harvest_field` dispatcher, with
//! live farm/pasture state, and pin zero, each exact threshold, the 3+ boundary,
//! and the exclusion of unfenced stables.

use agricola_re_ai::card_events::dispatch_harvest_field;
use agricola_re_ai::cards::{verified_band_e_cards, CardEffect, CardSet, CardState};
use agricola_re_ai::model::{Animal, Pasture, Player, Space, Tile};
use std::collections::{BTreeMap, BTreeSet};

fn e147_set() -> CardSet {
    let definition = verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E147")
        .expect("E147 must be defined in the E-deck card catalog");
    CardSet {
        definitions: vec![definition],
    }
}

fn dispatch(fenced_stables: usize, unfenced_stables: usize) -> Player {
    let set = e147_set();
    let mut player = Player::new(0, 0);
    player.played_cards.push("E147".to_owned());

    // All fenced stables are on the same genuine pasture. The pasture cells
    // avoid the starting wooden-room cells (0 and 5), and the pasture has
    // enough capacity for any one-animal award even at the tested 3+ tier.
    let pasture_cells = vec![6, 7, 8, 9];
    for &cell in &pasture_cells {
        player.farm[cell].tile = Tile::Pasture { id: 0 };
    }
    for &cell in pasture_cells.iter().take(fenced_stables) {
        player.farm[cell].stable = true;
    }
    player.pastures.push(Pasture {
        id: 0,
        cells: pasture_cells,
        animal: None,
        quantity: 0,
    });

    // These stables are deliberately outside a pasture and must not affect
    // E147's printed fenced-stable count.
    for cell in player.farm.iter_mut().skip(10).take(unfenced_stables) {
        cell.stable = true;
    }

    let mut players = vec![player, Player::new(1, 0)];
    let mut cards = CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::<Space>::new();
    dispatch_harvest_field(
        &set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        4,
        &used,
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .expect("the harvest-start dispatch must resolve");
    assert!(pending.is_none(), "E147 does not ask for a choice");
    players.remove(0)
}

fn assert_animal(player: &Player, expected: Option<Animal>) {
    for animal in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
        assert_eq!(
            player.animal_count(animal),
            if expected == Some(animal) { 1 } else { 0 },
            "unexpected {animal:?} count"
        );
    }
}

#[test]
fn e147_is_a_free_occupation_in_the_played_area() {
    let set = e147_set();
    let card = set.definition("E147").unwrap();
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::HarvestStartGainAnimalByFencedStables)));
    assert_eq!(
        card.post_play,
        agricola_re_ai::cards::PostPlayDestination::PlayedArea
    );
}

#[test]
fn e147_zero_fenced_stables_grants_nothing() {
    assert_animal(&dispatch(0, 0), None);
}

#[test]
fn e147_one_fenced_stable_grants_one_sheep() {
    assert_animal(&dispatch(1, 0), Some(Animal::Sheep));
}

#[test]
fn e147_two_fenced_stables_grant_one_boar_not_a_sheep() {
    assert_animal(&dispatch(2, 0), Some(Animal::Boar));
}

#[test]
fn e147_three_or_more_fenced_stables_grant_exactly_one_cattle() {
    assert_animal(&dispatch(3, 0), Some(Animal::Cattle));
    assert_animal(&dispatch(4, 0), Some(Animal::Cattle));
}

#[test]
fn e147_unfenced_stables_do_not_advance_the_threshold() {
    // Two fenced plus one unfenced stable still use the two-stable tier.
    assert_animal(&dispatch(2, 1), Some(Animal::Boar));
    // Three unfenced stables alone do not activate the card.
    assert_animal(&dispatch(0, 3), None);
}
