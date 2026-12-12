use super::*;
use crate::cards::{play, verified_passive_cards, CardSet};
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
        1,
        0,
    )
    .unwrap();
}
#[test]
fn a012_capacity_with_stable() {
    let mut p = Player::new(0, 0);
    p.supply.clay = 1;
    activate("A012", &mut p);
    p.farm[2].stable = true;
    let pasture = Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
        sown_as_field: false,
        sown_crop: None,
    };
    assert_eq!(p.pasture_capacity(&pasture), 10);
}
#[test]
fn a075_discount_wood_in_major_cost() {
    let mut p = Player::new(0, 0);
    p.supply.stone = 2;
    activate("A075", &mut p);
    assert!(major_cost(&p, Improvement::Well).contains(&(Good::Wood, 0)));
}
#[test]
fn b013_wooden_rooms_only() {
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    p.supply.wood = 20;
    p.supply.reed = 4;
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2);
    let old = p.supply.wood;
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, old - 2);
    p.house = House::Clay;
    assert_eq!(room_build_cost(&p), 5);
}
#[test]
fn a088_fence_discount_per_action() {
    let mut p = Player::new(0, 0);
    activate("A088", &mut p);
    p.supply.wood = 1;
    assert!(single_cell_pasture(&p).is_some());
    build_pastures(&mut p, &[vec![14]], None, 0).unwrap();
    assert_eq!(p.supply.wood, 0);
}
#[test]
fn b095_stone_cost_tracks_new_rooms() {
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    p.farm[1].tile = Tile::Room;
    p.farm[6].tile = Tile::Room;
    assert!(major_cost(&p, Improvement::Well).contains(&(Good::Stone, 1)));
}
#[test]
fn b126_clay_room_cost_three() {
    let mut p = Player::new(0, 0);
    activate("B126", &mut p);
    p.house = House::Clay;
    p.supply.clay = 5;
    p.supply.reed = 2;
    assert_eq!(room_build_cost(&p), 3);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.clay, 2);
}
