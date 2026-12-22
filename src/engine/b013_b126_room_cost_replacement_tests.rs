use super::*;
use crate::cards::{play, verified_multiplayer_passive_cards, verified_passive_cards, CardSet};

fn activate(id: &str, p: &mut Player) {
    let set = CardSet {
        definitions: verified_passive_cards(),
    };
    let mut hand = vec![id.into()];
    play(
        &set,
        &mut hand,
        p,
        id,
        set.definition(id).unwrap().kind,
        0,
        0,
    )
    .unwrap();
}

fn activate_multiplayer(id: &str, p: &mut Player) {
    let set = CardSet {
        definitions: verified_multiplayer_passive_cards(3),
    };
    let mut hand = vec![id.into()];
    play(
        &set,
        &mut hand,
        p,
        id,
        set.definition(id).unwrap().kind,
        0,
        0,
    )
    .unwrap();
}

#[test]
fn b013_wooden_room_is_fixed_replacement_at_base_two_wood() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 10;
    p.supply.reed = 10;
    // Printed B013 cost (1 stone + 1 wood); no reed involved.
    p.supply.stone = 1;
    // Base room cost lowered to 2 wood: the replacement must still pay
    // exactly 2 wood + 2 reeds (a discount formula could not go lower
    // here, so this boundary pins the payment value directly).
    p.room_material_cost = Some(2);
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2);
    let (wood_before, reed_before) = (p.supply.wood, p.supply.reed);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, wood_before - 2);
    assert_eq!(p.supply.reed, reed_before - 2);
    assert!(matches!(p.farm[1].tile, Tile::Room));
}

#[test]
fn b013_wooden_room_is_fixed_replacement_at_base_three_wood() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 10;
    p.supply.reed = 10;
    p.supply.stone = 1;
    p.room_material_cost = Some(3);
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2);
    let (wood_before, reed_before) = (p.supply.wood, p.supply.reed);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, wood_before - 2);
    assert_eq!(p.supply.reed, reed_before - 2);
    assert!(matches!(p.farm[1].tile, Tile::Room));
}

#[test]
fn b013_clay_rooms_are_out_of_scope() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    p.supply.clay = 10;
    p.supply.reed = 10;
    p.supply.stone = 1;
    p.supply.wood = 1;
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 5);
    let (clay_before, reed_before) = (p.supply.clay, p.supply.reed);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.clay, clay_before - 5);
    assert_eq!(p.supply.reed, reed_before - 2);
    assert!(matches!(p.farm[1].tile, Tile::Room));
}

#[test]
fn b013_fires_from_play_onward_and_persists() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 10;
    p.supply.reed = 10;
    p.supply.stone = 1;
    assert_eq!(room_build_cost(&p), 5); // before the card fires: base 5
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2); // after playing: fixed 2
    assert!(p.played_cards.contains(&"B013".to_string()));
    build_room(&mut p, 1).unwrap();
    assert_eq!(room_build_cost(&p), 2); // passive persists for later rooms
    build_room(&mut p, 2).unwrap();
    assert_eq!(p.supply.reed, 10 - 4); // exactly 2 reeds per room; B013's printed cost has no reed
}

#[test]
fn b013_unplayed_card_does_not_change_wooden_room_cost() {
    let p = Player::new(0, 0);
    assert_eq!(room_build_cost(&p), 5);
    assert_eq!(p.supply.wood, 0);
}

#[test]
fn b013_wooden_room_payment_is_exact_and_does_not_touch_other_materials() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 8;
    p.supply.reed = 6;
    p.supply.clay = 4;
    p.supply.stone = 1;
    activate("B013", &mut p);
    let before = (p.supply.wood, p.supply.reed, p.supply.clay, p.supply.stone);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, before.0 - 2);
    assert_eq!(p.supply.reed, before.1 - 2);
    assert_eq!((p.supply.clay, p.supply.stone), (before.2, before.3));
}

#[test]
fn b013_wooden_room_is_not_discounted_before_play_but_is_after_play() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 10;
    p.supply.reed = 10;
    p.supply.stone = 1;
    assert_eq!(room_build_cost(&p), 5);
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2);
    let wood = p.supply.wood;
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, wood - 2);
}

#[test]
fn b126_room_is_fixed_three_material_and_two_reed_per_house_type() {
    for house in [House::Wood, House::Clay, House::Stone] {
        let mut p = Player::new(0, 0);
        p.house = house;
        p.supply.wood = 10;
        p.supply.clay = 10;
        p.supply.stone = 10;
        p.supply.reed = 10;
        assert_eq!(room_build_cost(&p), 5); // before the card fires: base 5
        activate("B126", &mut p);
        assert_eq!(room_build_cost(&p), 3);
        let material = room_material(&p);
        let (material_before, reed_before) = (p.supply.get(material), p.supply.reed);
        build_room(&mut p, 1).unwrap();
        assert_eq!(p.supply.get(material), material_before - 3);
        assert_eq!(p.supply.reed, reed_before - 2);
        assert!(matches!(p.farm[1].tile, Tile::Room));
        assert!(p.played_cards.contains(&"B126".to_string()));
    }
}

#[test]
fn b126_stone_discount_composes_after_the_replacement() {
    // A143 石切り (docs/impl-source-check.md 一致: improvements, rooms
    // built and renovation pay 1 less stone) applies on top of B126's
    // fixed replacement: 3 stone, then 1 less stone -> 2.
    let mut p = Player::new(0, 0);
    p.house = House::Stone;
    p.supply.stone = 10;
    p.supply.reed = 10;
    activate("B126", &mut p);
    activate_multiplayer("A143", &mut p);
    assert_eq!(p.stone_cost_discount, 1);
    assert_eq!(room_build_cost(&p), 2);
    let (stone_before, reed_before) = (p.supply.stone, p.supply.reed);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.stone, stone_before - 2);
    assert_eq!(p.supply.reed, reed_before - 2);
    assert!(matches!(p.farm[1].tile, Tile::Room));
}
