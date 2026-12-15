use agricola_re_ai::d_harvest_and_fence_ops::{
    apply_beer_stall_operator_feeding, apply_ebony_carver_harvest, cattle_skull_bonus_points,
    leftovers_extra_boar, wealthy_man_harvest_bonus,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn d083_leftovers_grants_extra_boar_only_on_build_fences_space() {
    assert_eq!(leftovers_extra_boar(false), 0);
    assert_eq!(leftovers_extra_boar(true), 1);
}

#[test]
fn d133_beer_stall_operator_exchanges_wood_and_grain_for_point_and_food() {
    let mut supply = Supply::default();
    supply.set(Good::Wood, 1);

    assert_eq!(
        apply_beer_stall_operator_feeding(&mut supply, false).expect("skip"),
        0
    );
    assert!(apply_beer_stall_operator_feeding(&mut supply, true).is_err());
    assert_eq!(supply.get(Good::Wood), 1);

    supply.set(Good::Grain, 1);
    assert_eq!(
        apply_beer_stall_operator_feeding(&mut supply, true).expect("exchange"),
        1
    );
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Grain), 0);
    assert_eq!(supply.get(Good::Food), 2);
}

#[test]
fn d153_wealthy_man_checks_grain_fields_against_harvest_number() {
    assert_eq!(wealthy_man_harvest_bonus(0, 5), 0);
    assert_eq!(wealthy_man_harvest_bonus(1, 1), 1);
    assert_eq!(wealthy_man_harvest_bonus(3, 2), 0);
    assert_eq!(wealthy_man_harvest_bonus(3, 3), 1);
    assert_eq!(wealthy_man_harvest_bonus(6, 6), 1);
    assert_eq!(wealthy_man_harvest_bonus(7, 10), 0);
}

#[test]
fn d155_ebony_carver_trades_one_wood_for_food_and_grain() {
    let mut supply = Supply::default();
    assert!(!apply_ebony_carver_harvest(&mut supply, false).expect("skip"));
    assert!(apply_ebony_carver_harvest(&mut supply, true).is_err());

    supply.set(Good::Wood, 2);
    assert!(apply_ebony_carver_harvest(&mut supply, true).expect("exchange"));
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Grain), 1);
}

#[test]
fn e037_cattle_skull_awards_three_points_when_owning_zero_cattle() {
    assert_eq!(cattle_skull_bonus_points(0), 3);
    assert_eq!(cattle_skull_bonus_points(1), 0);
    assert_eq!(cattle_skull_bonus_points(4), 0);
}
