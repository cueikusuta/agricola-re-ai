use agricola_re_ai::d_well_and_truffle_ops::{
    apply_pellet_press_round_action, apply_truffle_slicer_purchase, forest_well_food_rounds,
    sheep_well_food_rounds, truffle_slicer_can_buy,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn d039_truffle_slicer_buys_bonus_point_on_wood_accum_when_owning_boar() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 2);

    assert!(!truffle_slicer_can_buy(false, 1, &supply));
    assert!(!truffle_slicer_can_buy(true, 0, &supply));
    assert!(truffle_slicer_can_buy(true, 1, &supply));

    assert_eq!(
        apply_truffle_slicer_purchase(true, 1, &mut supply, false).expect("skip buy"),
        0
    );
    assert_eq!(supply.get(Good::Food), 2);

    assert_eq!(
        apply_truffle_slicer_purchase(true, 2, &mut supply, true).expect("buy bonus point"),
        1
    );
    assert_eq!(supply.get(Good::Food), 1);

    supply.set(Good::Food, 0);
    assert!(apply_truffle_slicer_purchase(true, 1, &mut supply, true).is_err());
}

#[test]
fn d044_forest_well_places_food_up_to_wood_supply_and_clamps_at_14() {
    assert!(forest_well_food_rounds(5, 0).is_empty());
    assert_eq!(forest_well_food_rounds(5, 3), vec![6, 7, 8]);
    assert_eq!(forest_well_food_rounds(12, 10), vec![13, 14]);
    assert!(forest_well_food_rounds(14, 5).is_empty());
}

#[test]
fn d045_sheep_well_places_food_up_to_sheep_count_and_clamps_at_14() {
    assert!(sheep_well_food_rounds(4, 0).is_empty());
    assert_eq!(sheep_well_food_rounds(4, 4), vec![5, 6, 7, 8]);
    assert_eq!(sheep_well_food_rounds(11, 6), vec![12, 13, 14]);
}

#[test]
fn d046_pellet_press_pays_one_reed_once_per_round_for_next_four_rounds() {
    let mut supply = Supply::default();
    supply.set(Good::Reed, 2);

    assert!(apply_pellet_press_round_action(&mut supply, 5, true).is_err());
    assert_eq!(supply.get(Good::Reed), 2);

    assert_eq!(
        apply_pellet_press_round_action(&mut supply, 5, false).expect("pellet press use"),
        vec![6, 7, 8, 9]
    );
    assert_eq!(supply.get(Good::Reed), 1);

    assert_eq!(
        apply_pellet_press_round_action(&mut supply, 12, false).expect("late pellet press use"),
        vec![13, 14]
    );
    assert_eq!(supply.get(Good::Reed), 0);

    assert!(apply_pellet_press_round_action(&mut supply, 13, false).is_err());
}
