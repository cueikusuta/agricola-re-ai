use agricola_re_ai::end_scoring_c031_c033_ops::{
    greening_plan_bonus_points, pay_greening_plan_cost, pay_writing_chamber_cost,
    writing_chamber_bonus_points, WRITING_CHAMBER_MAX_BONUS,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn c031_writing_chamber_cost_and_negative_points_cap() {
    let mut supply = Supply::default();
    supply.set(Good::Wood, 1);
    assert!(pay_writing_chamber_cost(&mut supply).is_err());
    assert_eq!(supply.get(Good::Wood), 1);

    supply.set(Good::Wood, 2);
    pay_writing_chamber_cost(&mut supply).expect("pay 2 wood");
    assert_eq!(supply.get(Good::Wood), 0);

    assert_eq!(WRITING_CHAMBER_MAX_BONUS, 7);
    assert_eq!(writing_chamber_bonus_points(0), 0);
    assert_eq!(writing_chamber_bonus_points(3), 3);
    assert_eq!(writing_chamber_bonus_points(7), 7);
    assert_eq!(writing_chamber_bonus_points(12), 7);
}

#[test]
fn c033_greening_plan_cost_and_empty_fields_tiered_bonus() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 2);
    assert!(pay_greening_plan_cost(&mut supply).is_err());

    supply.set(Good::Food, 3);
    pay_greening_plan_cost(&mut supply).expect("pay 3 food");
    assert_eq!(supply.get(Good::Food), 0);

    assert_eq!(greening_plan_bonus_points(0), 0);
    assert_eq!(greening_plan_bonus_points(1), 0);
    assert_eq!(greening_plan_bonus_points(2), 1);
    assert_eq!(greening_plan_bonus_points(3), 1);
    assert_eq!(greening_plan_bonus_points(4), 2);
    assert_eq!(greening_plan_bonus_points(5), 3);
    assert_eq!(greening_plan_bonus_points(6), 5);
    assert_eq!(greening_plan_bonus_points(9), 5);
}
