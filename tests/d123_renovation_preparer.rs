//! D123 改築準備 (Renovation Preparer): "Each time you build rooms made of wood,
//! you get 2 clay for each room. Each time you build rooms made of clay, you
//! get 2 stone for each room." (BGA wiki D123 = https://agricola.cloudfree.jp/?p=2798;
//! occupation, no cost, no printed points.)
//!
//! The trigger is a ROOM BUILD, judged from the pre-action snapshot, so a
//! renovation-only action pays nothing; the material is read after the action,
//! so a Farm Redevelopment that renovates and then builds rooms pays for rooms
//! of the new material. Stone rooms are outside the printed card. These cases
//! mirror `data/bga-card-tests/D123.json` (D123-room-build).

use agricola_re_ai::card_events::dispatch_after_clay_construction;
use agricola_re_ai::cards::{verified_band_d_cards, CardKind, CardSet};
use agricola_re_ai::model::{House, Player, Tile};
use std::collections::{BTreeMap, BTreeSet};

fn d123_set() -> CardSet {
    let definitions = verified_band_d_cards()
        .into_iter()
        .filter(|card| card.id == "D123")
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "D123 must be defined in band D");
    CardSet { definitions }
}

/// `Player::new` starts with two rooms (cells 0 and 5); adding cell 1 raises the
/// room count to three, which is what "built 1 room" looks like after the
/// action.
fn player_with_rooms(house: House, extra_rooms: usize) -> Player {
    let mut player = Player::new(0, 0);
    player.house = house;
    for cell in [1, 2, 3][..extra_rooms].iter() {
        player.farm[*cell].tile = Tile::Room;
    }
    player
}

fn dispatch(previous: &Player, current: Player) -> Player {
    let set = d123_set();
    let mut players = vec![current, Player::new(1, 0)];
    players[0].played_cards.push("D123".to_owned());
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        5,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_after_clay_construction must succeed");
    players.remove(0)
}

#[test]
fn d123_one_wood_room_pays_two_clay() {
    let previous = player_with_rooms(House::Wood, 0);
    let current = player_with_rooms(House::Wood, 1);
    let owner = dispatch(&previous, current);
    assert_eq!(owner.supply.clay, 2, "1 wood room -> 2 clay");
    assert_eq!(owner.supply.stone, 0);
}

#[test]
fn d123_two_wood_rooms_pay_four_clay() {
    let previous = player_with_rooms(House::Wood, 0);
    let current = player_with_rooms(House::Wood, 2);
    let owner = dispatch(&previous, current);
    assert_eq!(owner.supply.clay, 4, "2 wood rooms -> 4 clay");
}

#[test]
fn d123_one_clay_room_pays_two_stone() {
    let previous = player_with_rooms(House::Clay, 0);
    let current = player_with_rooms(House::Clay, 1);
    let owner = dispatch(&previous, current);
    assert_eq!(owner.supply.stone, 2, "1 brick room -> 2 stone");
    assert_eq!(owner.supply.clay, 0);
}

#[test]
fn d123_renovation_only_pays_nothing() {
    // House material changed but no room was added: the printed trigger is a
    // room build, not a renovation.
    let previous = player_with_rooms(House::Wood, 0);
    let current = player_with_rooms(House::Clay, 0);
    let owner = dispatch(&previous, current);
    assert_eq!(owner.supply.clay, 0);
    assert_eq!(owner.supply.stone, 0);
}

#[test]
fn d123_stone_rooms_pay_nothing() {
    // Stone rooms are outside the printed card.
    let previous = player_with_rooms(House::Stone, 0);
    let current = player_with_rooms(House::Stone, 1);
    let owner = dispatch(&previous, current);
    assert_eq!(owner.supply.clay, 0);
    assert_eq!(owner.supply.stone, 0);
}

#[test]
fn d123_is_reachable_through_the_default_registry() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry must build");
    let card = registry
        .get_by_external("D123")
        .expect("D123 must be registered from verified_band_d_cards");
    assert_eq!(card.kind, CardKind::Occupation);
}
