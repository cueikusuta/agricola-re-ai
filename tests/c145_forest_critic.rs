//! C145 森林評論家 (Forest Reviewer): occupation, free, 0 points.
//! Whenever ANY player uses Grove or Forest while the OTHER of the pair is
//! already occupied in the current round, the card owner gains 1 reed.
//! (`other_of_pair_occupied` predicate; `any_player` actor scope.)
//!
//! Drives `dispatch_after_worker_with_previous` directly (C142/A068 harness style).

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{verified_band_c_cards, CardSet};
use agricola_re_ai::model::{Player, Space, RoundCard};
use std::collections::{BTreeMap, BTreeSet};

fn set_with(id: &str) -> CardSet {
    let definitions: Vec<_> = verified_band_c_cards()
        .into_iter()
        .filter(|card| card.id == id)
        .collect();
    assert!(
        !definitions.is_empty(),
        "{id} must be registered in verified_band_c_cards"
    );
    CardSet { definitions }
}

#[allow(clippy::too_many_arguments)]
fn dispatch(
    set: &CardSet,
    actor: usize,
    space: Space,
    round: u8,
    mut players: Vec<Player>,
    previous: Option<Player>,
    actor_workers_placed: Option<u8>,
    used: &BTreeSet<Space>,
) -> Vec<Player> {
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100u32;
    let mut uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let revealed: &[RoundCard] = &[];
    dispatch_after_worker_with_previous(
        set,
        actor,
        space,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        0, // start_player
        used,
        &accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        false,
        previous,
        actor_workers_placed,
        revealed,
        false, // last_person_of_round
    )
    .expect("dispatch_after_worker_with_previous must succeed");
    players
}

fn held(set: &CardSet, index: usize) -> Player {
    let mut player = Player::new(index, 0);
    for card in &set.definitions {
        player.played_cards.push(card.id.clone());
    }
    player
}

/// C145-pair-condition: grove occupied, another player uses Forest -> owner gains 1 reed.
#[test]
fn c145_pays_owner_reed_when_other_player_uses_forest_while_grove_occupied() {
    let set = set_with("C145");
    let mut used = BTreeSet::new();
    used.insert(Space::Grove);
    let previous = Some(held(&set, 1));
    let players = dispatch(
        &set,
        1, // actor: another player
        Space::Forest,
        3,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0), // actor's first worker of the round
        &used,
    );
    assert_eq!(
        players[0].supply.reed,
        1,
        "the card owner gains 1 reed when another player uses Forest while Grove is occupied"
    );
    assert_eq!(players[1].supply.reed, 0, "the actor gains nothing");
}

/// C145-other-unoccupied: grove NOT occupied, owner uses Forest -> no reed.
#[test]
fn c145_no_reed_when_other_of_pair_not_occupied() {
    let set = set_with("C145");
    let used = BTreeSet::new();
    let previous = Some(held(&set, 0));
    let players = dispatch(
        &set,
        0, // actor: the card owner
        Space::Forest,
        3,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0),
        &used,
    );
    assert_eq!(
        players[0].supply.reed,
        0,
        "no reed when Grove (the other of the pair) is not occupied"
    );
}

/// Non-pair spaces never trigger C145 even when Grove is occupied.
#[test]
fn c145_no_reed_for_non_pair_space() {
    let set = set_with("C145");
    let mut used = BTreeSet::new();
    used.insert(Space::Grove);
    for space in [Space::ClayPit, Space::ReedBank, Space::Fishing] {
        let previous = Some(held(&set, 1));
        let players = dispatch(
            &set,
            1,
            space,
            3,
            vec![held(&set, 0), Player::new(1, 0)],
            previous,
            Some(0),
            &used,
        );
        assert_eq!(
            players[0].supply.reed,
            0,
            "{space:?} is not Grove or Forest"
        );
    }
}
