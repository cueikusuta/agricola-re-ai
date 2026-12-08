//! D089 厩番 (Stablehand): "Whenever you build at least 1 fence, you also
//! receive 1 stable which you must build immediately. (This may be built
//! inside or outside the fenced area.) (You do not need to pay any Wood for
//! the stable.)" — BGA wiki D089 = https://agricola.cloudfree.jp/?p=2832.
//!
//! The trigger is a fence BUILD, not a Fencing-space use: Fencing, Farm
//! Redevelopment and a card-driven pasture build all count, once per action.
//! The stable is free, mandatory, and the farm's usual stable limits apply
//! (at most 4 stables, an empty farmyard cell or a pasture cell). These cases
//! mirror `data/bga-card-tests/D089.json` (D089-fence-build).

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{verified_band_d_cards, CardKind, CardSet};
use agricola_re_ai::model::{Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn d089_set() -> CardSet {
    let definitions = verified_band_d_cards()
        .into_iter()
        .filter(|card| card.id == "D089")
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "D089 must be defined in band D");
    CardSet { definitions }
}

fn player_with_fences(fences: u8) -> Player {
    let mut player = Player::new(0, 0);
    player.fences.extend((0..fences).map(|i| (i, 0u8)));
    player
}

fn dispatch(set: &CardSet, space: Space, players: Vec<Player>, previous: Option<Player>) -> Player {
    let mut cards = Default::default();
    let mut players = players;
    players[0].played_cards.push("D089".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    dispatch_after_worker_with_previous(
        set,
        0,
        space,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        false,
        previous,
    )
    .expect("dispatch_after_worker_with_previous must succeed");
    players.remove(0)
}

#[test]
fn d089_fencing_grants_one_free_stable() {
    let set = d089_set();
    let players = vec![player_with_fences(4), Player::new(1, 0)];
    let previous = Some(player_with_fences(0));
    let owner = dispatch(&set, Space::Fencing, players, previous);
    assert_eq!(
        owner.occupied_stables(),
        1,
        "building fences must grant exactly 1 free stable"
    );
    assert_eq!(
        owner.supply.wood, 0,
        "the granted stable costs no wood even from an empty supply"
    );
}

#[test]
fn d089_fires_on_farm_redevelopment_fences() {
    // The card is not tied to the Fencing space: Farm Redevelopment builds
    // fences too, so it must fire there as well.
    let set = d089_set();
    let players = vec![player_with_fences(4), Player::new(1, 0)];
    let previous = Some(player_with_fences(0));
    let owner = dispatch(&set, Space::FarmRedevelopment, players, previous);
    assert_eq!(owner.occupied_stables(), 1);
}

#[test]
fn d089_does_not_fire_without_a_fence_build() {
    // A worker action that adds no fence (here: the same fence set before and
    // after) must not hand out a stable.
    let set = d089_set();
    let players = vec![player_with_fences(2), Player::new(1, 0)];
    let previous = Some(player_with_fences(2));
    let owner = dispatch(&set, Space::DayLaborer, players, previous);
    assert_eq!(
        owner.occupied_stables(),
        0,
        "no fence built in this action -> no stable"
    );
}

#[test]
fn d089_fires_once_even_for_a_long_fence_run() {
    // Once per fence-building action, not once per fence segment.
    let set = d089_set();
    let players = vec![player_with_fences(8), Player::new(1, 0)];
    let previous = Some(player_with_fences(0));
    let owner = dispatch(&set, Space::Fencing, players, previous);
    assert_eq!(owner.occupied_stables(), 1);
}

#[test]
fn d089_respects_the_four_stable_limit() {
    let set = d089_set();
    let mut player = player_with_fences(4);
    for cell in [1, 2, 3, 4] {
        player.farm[cell].stable = true;
    }
    let players = vec![player, Player::new(1, 0)];
    let previous = Some(player_with_fences(0));
    let owner = dispatch(&set, Space::Fencing, players, previous);
    assert_eq!(
        owner.occupied_stables(),
        4,
        "the farm may never hold a 5th stable"
    );
}

#[test]
fn d089_is_reachable_through_the_default_registry() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry must build");
    let card = registry
        .get_by_external("D089")
        .expect("D089 must be registered from verified_band_d_cards");
    assert_eq!(card.kind, CardKind::Occupation);
}
