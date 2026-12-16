use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::trigger_bonus_ops::{
    apply_b039_loom_field_phase, apply_d074_royal_wood_turn_end,
    apply_d096_furniture_procurer_on_play, apply_e057_cheese_fondue_on_bake,
    d096_improvement_grants_after_room_build, score_b039_loom_bonus,
};

#[test]
fn d074_royal_wood_rebates_half_wood_rounded_down_only_on_qualifying_turn() {
    let mut supply = Supply::default();

    // Non-qualifying turn -> 0 wood.
    assert_eq!(apply_d074_royal_wood_turn_end(false, 6, &mut supply), 0);
    assert_eq!(supply.get(Good::Wood), 0);

    // 5 wood spent on Farm Expansion -> floor(5 / 2) = 2 wood back.
    assert_eq!(apply_d074_royal_wood_turn_end(true, 5, &mut supply), 2);
    assert_eq!(supply.get(Good::Wood), 2);
}

#[test]
fn b039_loom_field_phase_tiers_and_end_game_sheep_scoring() {
    let mut supply = Supply::default();
    assert_eq!(apply_b039_loom_field_phase(0, &mut supply), 0);
    assert_eq!(apply_b039_loom_field_phase(1, &mut supply), 1);
    assert_eq!(apply_b039_loom_field_phase(4, &mut supply), 2);
    assert_eq!(apply_b039_loom_field_phase(7, &mut supply), 3);
    assert_eq!(supply.get(Good::Food), 6);

    assert_eq!(score_b039_loom_bonus(2), 0);
    assert_eq!(score_b039_loom_bonus(3), 1);
    assert_eq!(score_b039_loom_bonus(8), 2);
    assert_eq!(score_b039_loom_bonus(9), 3);
}

#[test]
fn d096_furniture_procurer_grants_2_wood_and_discounted_improvement_per_room() {
    let mut supply = Supply::default();
    assert_eq!(apply_d096_furniture_procurer_on_play(&mut supply), 2);
    assert_eq!(supply.get(Good::Wood), 2);

    let none = d096_improvement_grants_after_room_build(0);
    assert_eq!(none.improvement_plays_offered, 0);
    assert_eq!(none.wood_discount_per_improvement, 0);

    let two = d096_improvement_grants_after_room_build(2);
    assert_eq!(two.improvement_plays_offered, 2);
    assert_eq!(two.wood_discount_per_improvement, 1);
}

#[test]
fn e057_cheese_fondue_grants_bonus_food_for_sheep_and_cattle_on_bake() {
    let mut supply = Supply::default();

    // No grain baked -> 0 food.
    assert_eq!(apply_e057_cheese_fondue_on_bake(0, 2, 2, &mut supply), 0);
    // Only sheep -> +1 food.
    assert_eq!(apply_e057_cheese_fondue_on_bake(1, 1, 0, &mut supply), 1);
    // Only cattle -> +1 food.
    assert_eq!(apply_e057_cheese_fondue_on_bake(2, 0, 1, &mut supply), 1);
    // Both sheep and cattle -> +2 food.
    assert_eq!(apply_e057_cheese_fondue_on_bake(1, 3, 2, &mut supply), 2);
    assert_eq!(supply.get(Good::Food), 4);
}
