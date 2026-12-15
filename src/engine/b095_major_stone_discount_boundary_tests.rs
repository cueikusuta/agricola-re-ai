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
        0,
        0,
    )
    .unwrap();
}

fn build_rooms(p: &mut Player, cells: &[usize]) {
    for &i in cells {
        p.farm[i].tile = Tile::Room;
    }
}

#[test]
fn b095_built_room_boundaries_0_1_3() {
    // 0 built rooms: only the initial house -> no discount.
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    assert_eq!(p.rooms(), 2, "the initial wooden house has two rooms");
    assert_eq!(
        major_cost(&p, Improvement::Well),
        vec![(Good::Wood, 1), (Good::Stone, 3)],
        "0 built rooms must leave the stone cost unchanged"
    );
    // 1 built room -> stone 3 - 1 = 2.
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    build_rooms(&mut p, &[1]);
    assert_eq!(p.rooms(), 3);
    assert_eq!(
        major_cost(&p, Improvement::Well),
        vec![(Good::Wood, 1), (Good::Stone, 2)],
        "1 built room must discount the stone cost by exactly 1"
    );
    // 3 built rooms -> stone 3 - 3 = 0 (saturating at zero).
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    build_rooms(&mut p, &[1, 6, 2]);
    assert_eq!(p.rooms(), 5);
    assert_eq!(
        major_cost(&p, Improvement::Well),
        vec![(Good::Wood, 1), (Good::Stone, 0)],
        "3 built rooms must discount the stone cost by exactly 3"
    );
    // Control: without B095 the built rooms discount nothing.
    let mut p = Player::new(0, 0);
    build_rooms(&mut p, &[1, 6, 2]);
    assert_eq!(
        major_cost(&p, Improvement::Well),
        vec![(Good::Wood, 1), (Good::Stone, 3)],
        "without B095 no room-based stone discount may apply"
    );
}

#[test]
fn b095_purchase_pays_discounted_stone_from_owner_supply() {
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    build_rooms(&mut p, &[1]); // 1 built room
    p.supply.wood = 1;
    p.supply.stone = 2;
    let mut market = vec![Improvement::Well];
    let mut delayed_well = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();
    buy_improvement(
        &mut p,
        &mut market,
        &mut delayed_well,
        &mut well_food_schedule,
        1,
        Improvement::Well,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode: PurchaseMode::Pay,
            substitution_plan: None,
            card_defs: &[],
            via_minor: false,
        },
    )
    .expect("purchase must succeed");
    // Payer: the owner's own supply pays stone 3 - 1 built room = 2.
    assert_eq!(
        p.supply.stone, 0,
        "the owner's own supply pays the discounted stone"
    );
    assert_eq!(
        p.supply.wood, 0,
        "the wood part of the cost is paid unchanged"
    );
    assert!(
        !market.contains(&Improvement::Well),
        "the well must leave the market"
    );
    assert!(
        p.improvements.contains(&Improvement::Well),
        "the well must land in the owner's improvements (destination)"
    );
}

#[test]
fn b095_room_discount_does_not_apply_to_renovation() {
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    build_rooms(&mut p, &[1, 6, 2]); // rooms = 5
    p.house = House::Clay;
    let (target, good, extra) = renovation_target(&p).expect("clay house can renovate");
    assert_eq!(target, House::Stone);
    assert_eq!(good, Good::Stone);
    assert_eq!(extra, 0);
    // The renovation stone cost is the room count (5), untouched by B095:
    // with 4 stone the renovation is unaffordable, with 5 it is possible.
    p.supply.stone = 4;
    p.supply.reed = 1;
    assert!(
        !can_renovate(&p),
        "5 stone are due: the B095 discount must not leak into renovations"
    );
    p.supply.stone = 5;
    assert!(can_renovate(&p));
}
