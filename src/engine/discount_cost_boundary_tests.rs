//! Boundary tests for the construction-time cost-discount vocabulary
//! (`discount_cost`, issue #2650). These pin the "discount applies / does not
//! apply" envelope for every construction-discount card that is wired into
//! the engine on main, at the shared cost-evaluation call sites:
//!
//! - `room_build_cost` / `build_stable` / `major_cost` (rooms, stables,
//!   improvements), and
//! - `can_renovate` / `renovation_target` (renovations, via the same
//!   `renovation_payment` path the engine charges in production).
//!
//! Card coverage and where the positive / negative case lives:
//! - A075 (Lumber Mill): positive + negative in `m6_passive_engine_tests`
//!   (`a075_*`), incl. exclusion of fences/occupations and other players.
//! - A088 (Hedge Keeper): positive fence coverage in `m6_passive_engine_tests`
//!   (`a088_fence_discount_per_action`); stable boundary pinned here.
//! - B013 / B126 (fixed room cost): `b013_b126_room_cost_replacement_tests`.
//! - B095 (Master Bricklayer): `b095_major_stone_discount_boundary_tests`.
//! - C013 (Wood Slide Hammer): pinned here (first-renovation only, 5+ wooden
//!   rooms, direct-to-stone only from a wooden house).
//! - C088 (Carpenter's Apprentice): wood-room and stable boundary here.
//! - C122 (Bricklayer): improvement / renovation / clay-room clay discount
//!   and its non-clay exclusion here.
//! - D081 (Roof Ladder): `renovation_followup_tests` (saturation at 0 reed,
//!   dormant on room addition).
//! - D082 (Hunting Trophy): `field_sow_occ_ops` unit tests (scope-limited to
//!   HouseRedevelopment/ImprovementCost and FarmRedevelopment/FenceBuilding;
//!   no discount on MajorImprovement) plus `tests/t_d9a0173b_cost_discounts.rs`.
//! - D121 (Clay Plasterer): clay renovation / clay room override here;
//!   non-clay targets excluded here.
//! - D015 (Clay Supports): optional clay-room substitute bundle here;
//!   wood-room and renovation exclusions and non-stacking with D121 here.
//! - D154 (Chimney Sweep): stone renovation discount here; clay renovation
//!   exclusion here; end-game scoring covered by `tests/t_d9a0173b`.
//!
//! The passive rules for C088/C122/D121/D154 are consulted at the cost
//! sites via `player.played_cards` (their registered handlers are no-ops),
//! so pushing the id into `played_cards` is the same read path production
//! uses. C013 has a stateful handler (`first_renovation_stone`) and is
//! therefore activated through the real `play()` path.

use super::*;
use crate::cards::{play, verified_passive_cards, CardSet};

/// Play C013 through the real card-play path so its passive handler
/// registers `first_renovation_stone` on the player.
fn activate_c013(p: &mut Player) {
    p.supply.wood = p.supply.wood.max(1); // C013 costs 1 wood
    let set = CardSet {
        definitions: verified_passive_cards(),
    };
    let mut hand = vec!["C013".to_string()];
    play(
        &set,
        &mut hand,
        p,
        "C013",
        crate::cards::CardKind::MinorImprovement,
        0,
        0,
    )
    .expect("C013 play");
}

/// Register a no-op passive directly on the played-cards list. The
/// cost-calculation sites read `played_cards` directly for these rules.
fn grant(p: &mut Player, id: &str) {
    p.played_cards.push(id.to_string());
}

fn set_built_rooms(p: &mut Player, built: &[usize]) {
    for &i in built {
        p.farm[i].tile = Tile::Room;
    }
}

// ---------- C013 Wood Slide Hammer ----------

#[test]
fn c013_first_renovation_from_wood_with_five_rooms_goes_direct_to_stone() {
    let mut p = Player::new(0, 0);
    set_built_rooms(&mut p, &[1, 6, 2]); // 2 initial + 3 built = 5 rooms
    activate_c013(&mut p);
    let (target, good, extra) = renovation_target(&p).expect("renovation available");
    assert_eq!(target, House::Stone);
    assert_eq!(good, Good::Stone);
    assert_eq!(extra, 2, "direct-to-stone renovation discounts 2 stone");
    // 5 stone due, minus 2 = 3; 3 stone + 1 reed must suffice.
    p.supply.stone = 3;
    p.supply.reed = 1;
    assert!(can_renovate(&p));
    p.supply.stone = 2;
    assert!(!can_renovate(&p), "2 stone must not suffice even with C013");
}

#[test]
fn c013_below_five_rooms_keeps_the_ordinary_clay_renovation() {
    let mut p = Player::new(0, 0);
    set_built_rooms(&mut p, &[1]); // 2 + 1 = 3 rooms < 5
    activate_c013(&mut p);
    let (target, good, extra) = renovation_target(&p).expect("renovation available");
    assert_eq!(target, House::Clay);
    assert_eq!(good, Good::Clay);
    assert_eq!(extra, 0, "no discount below 5 wooden rooms");
}

#[test]
fn c013_does_not_discount_a_clay_to_stone_renovation() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    set_built_rooms(&mut p, &[1, 6, 2]); // 5 rooms
    activate_c013(&mut p);
    let (target, good, extra) = renovation_target(&p).expect("renovation available");
    assert_eq!(target, House::Stone);
    assert_eq!(good, Good::Stone);
    assert_eq!(extra, 0, "C013 only fires from a wooden house");
}

// ---------- C088 Carpenter's Apprentice ----------

#[test]
fn c088_wood_room_costs_two_less_wood_floor_zero() {
    let mut p = Player::new(0, 0);
    assert_eq!(room_build_cost(&p), 5);
    grant(&mut p, "C088");
    assert_eq!(room_build_cost(&p), 3);
    // Clamp at a lowered base cost: base 1 -> 0, never negative.
    p.room_material_cost = Some(1);
    assert_eq!(room_build_cost(&p), 0);
}

#[test]
fn c088_does_not_discount_clay_rooms() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "C088");
    assert_eq!(room_build_cost(&p), 5, "C088 only discounts wood rooms");
}

#[test]
fn c088_stable_discount_requires_two_existing_stables() {
    let mut p = Player::new(0, 0);
    grant(&mut p, "C088");
    p.supply.wood = 10;
    // Cells 0 and 5 hold the initial rooms; stables go to empty cells 1-3.
    // No stables yet: first stable costs the printed 2 wood.
    build_stable(&mut p, 1).expect("stable 1");
    assert_eq!(p.supply.wood, 8);
    // Second stable: still only 1 stable on the farm, so no discount.
    build_stable(&mut p, 2).expect("stable 2");
    assert_eq!(p.supply.wood, 6);
    // Third stable with two stables present: 1 wood.
    build_stable(&mut p, 3).expect("stable 3");
    assert_eq!(p.supply.wood, 5);
    // Fence/other scopes are not covered here; see m6_passive_engine_tests.
}

// ---------- C122 Bricklayer ----------

#[test]
fn c122_improvement_clay_discount_and_non_clay_exclusion() {
    let mut p = Player::new(0, 0);
    let base = major_cost(&p, Improvement::Fireplace2);
    assert_eq!(base, vec![(Good::Clay, 2)]);
    grant(&mut p, "C122");
    let discounted = major_cost(&p, Improvement::Fireplace2);
    assert_eq!(
        discounted,
        vec![(Good::Clay, 1)],
        "clay improvement -1 clay"
    );
    // Non-clay improvement (Joinery: 2 wood + 2 stone) is untouched.
    let joinery = major_cost(&p, Improvement::Joinery);
    assert_eq!(
        joinery,
        vec![(Good::Wood, 2), (Good::Stone, 2)],
        "C122 must not touch non-clay costs"
    );
}

#[test]
fn c122_clay_renovation_discount_boundary() {
    let mut p = Player::new(0, 0);
    // Wood house, 2 rooms -> clay renovation base 2 clay + 1 reed.
    p.supply.reed = 1;
    p.supply.clay = 1;
    assert!(!can_renovate(&p), "2 clay required without C122");
    grant(&mut p, "C122");
    assert!(can_renovate(&p), "C122 reduces the clay renovation by 1");
}

#[test]
fn c122_clay_room_discount_and_stacking_with_d121() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "C122");
    assert_eq!(room_build_cost(&p), 3, "5 - 2 from C122");
    // D121 sets the clay-room base at 3; C122 then discounts a further 2.
    grant(&mut p, "D121");
    assert_eq!(room_build_cost(&p), 1);
    // Wood rooms are outside C122's room scope even when discounted by C088.
    let mut q = Player::new(1, 0);
    grant(&mut q, "C122");
    assert_eq!(room_build_cost(&q), 5, "C122 does not discount wood rooms");
}

// ---------- D121 Clay Plasterer ----------

#[test]
fn d121_clay_renovation_fixed_cost() {
    let mut p = Player::new(0, 0);
    set_built_rooms(&mut p, &[1, 6, 2, 7]); // 6 rooms
    grant(&mut p, "D121");
    p.supply.clay = 1;
    p.supply.reed = 1;
    assert!(
        can_renovate(&p),
        "clay renovation costs exactly 1 clay + 1 reed regardless of room count"
    );
    let mut q = Player::new(1, 0);
    set_built_rooms(&mut q, &[1, 6, 2, 7]);
    q.supply.clay = 1;
    q.supply.reed = 1;
    assert!(
        !can_renovate(&q),
        "without D121 the clay renovation needs 6 clay"
    );
}

#[test]
fn d121_does_not_discount_stone_renovation() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    set_built_rooms(&mut p, &[1, 6]); // 4 rooms
    grant(&mut p, "D121");
    p.supply.stone = 3; // one short of the 4 stone due
    p.supply.reed = 1;
    assert!(
        !can_renovate(&p),
        "D121 applies to clay renovations only, never to stone renovations"
    );
    p.supply.stone = 4;
    assert!(can_renovate(&p));
}

#[test]
fn d121_wood_room_cost_unchanged() {
    let mut p = Player::new(0, 0);
    grant(&mut p, "D121");
    assert_eq!(room_build_cost(&p), 5, "D121 only fixes the clay-room cost");
}

// ---------- D154 Chimney Sweep ----------

#[test]
fn d154_stone_renovation_discount_boundary() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    set_built_rooms(&mut p, &[1, 6]); // 4 rooms -> 4 stone due + 1 reed
    p.supply.reed = 1;
    grant(&mut p, "D154");
    p.supply.stone = 2; // 4 - 2 (D154) = 2
    assert!(can_renovate(&p), "D154 discounts the stone renovation by 2");
    let mut q = Player::new(1, 0);
    q.house = House::Clay;
    set_built_rooms(&mut q, &[1, 6]);
    q.supply.reed = 1;
    q.supply.stone = 2;
    assert!(
        !can_renovate(&q),
        "without D154 the 4-stone renovation is unaffordable"
    );
}

#[test]
fn d154_does_not_discount_clay_renovation() {
    let mut p = Player::new(0, 0);
    // Wood house renovates to clay; D154 discounts stone only.
    p.supply.clay = 1; // one short of the 2 clay due
    p.supply.reed = 1;
    p.supply.stone = 9;
    grant(&mut p, "D154");
    assert!(
        !can_renovate(&p),
        "D154's stone discount must not leak into a clay renovation"
    );
}

#[test]
fn d154_discount_floors_at_zero_stone() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay; // 2 initial rooms -> 2 stone due, D154 removes 2
    p.supply.reed = 1;
    p.supply.stone = 0;
    grant(&mut p, "D154");
    assert!(
        can_renovate(&p),
        "discount saturates at 0 stone, never negative"
    );
}

// ---------- D015 Clay Supports ----------

#[test]
fn d015_clay_room_substitute_cost_when_standard_unaffordable() {
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "D015");
    // Standard clay room: 5 clay + 2 reed. Substitute: 2 clay + 1 wood + 1 reed.
    p.supply.clay = 2;
    p.supply.wood = 1;
    p.supply.reed = 1;
    assert!(can_build_room_with_reed_discount(&p, 0));
    build_room_with_reed_discount(&mut p, 1, 0).expect("D015 substitute pays");
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);
    assert!(matches!(p.farm[1].tile, Tile::Room));
}

#[test]
fn d015_pays_standard_cost_when_affordable() {
    // Spec case D015-decline: the substitution is optional, so the automatic
    // charge pays the standard 5 clay + 2 reed when it is affordable.
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "D015");
    p.supply.clay = 5;
    p.supply.reed = 2;
    p.supply.wood = 1;
    build_room_with_reed_discount(&mut p, 1, 0).expect("standard clay room");
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.reed, 0);
    assert_eq!(p.supply.wood, 1, "no wood spent on the standard cost");
}

#[test]
fn d015_does_not_apply_to_wood_room() {
    let mut p = Player::new(0, 0);
    grant(&mut p, "D015");
    // Wood room standard cost 5 wood + 2 reed; the D015 bundle must not
    // substitute clay/wood/reed for a wooden room.
    p.supply.wood = 5;
    p.supply.clay = 2;
    p.supply.reed = 1;
    assert!(!can_build_room_with_reed_discount(&p, 0));
    assert!(build_room_with_reed_discount(&mut p, 1, 0).is_err());
    assert_eq!(p.supply.wood, 5);
    assert_eq!(p.supply.clay, 2);
}

#[test]
fn d015_does_not_apply_to_renovation() {
    let mut p = Player::new(0, 0);
    set_built_rooms(&mut p, &[1]); // 3 rooms -> clay renovation needs 3 clay + 1 reed
    grant(&mut p, "D015");
    p.supply.clay = 2;
    p.supply.wood = 1;
    p.supply.reed = 1;
    assert!(
        !can_renovate(&p),
        "D015 only replaces the clay-room building cost, never a renovation"
    );
}

#[test]
fn d015_does_not_stack_with_d121() {
    // D121 bundle (3 clay + 2 reed) when it is affordable.
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "D015");
    grant(&mut p, "D121");
    p.supply.clay = 3;
    p.supply.reed = 2;
    build_room_with_reed_discount(&mut p, 1, 0).expect("D121 clay room");
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.reed, 0);

    // D015 bundle (2 clay + 1 wood + 1 reed) only is never combined with
    // D121: the leftover reed proves exactly 1 reed was paid, not 2.
    let mut p = Player::new(0, 0);
    p.house = House::Clay;
    grant(&mut p, "D015");
    grant(&mut p, "D121");
    p.supply.clay = 2;
    p.supply.wood = 1;
    p.supply.reed = 2;
    build_room_with_reed_discount(&mut p, 1, 0).expect("D015 substitute clay room");
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 1, "D015 paid exactly 1 reed, once");
}
