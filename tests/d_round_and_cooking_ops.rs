use agricola_re_ai::d_round_and_cooking_ops::{
    apply_civic_effigy_round_start, apply_small_greenhouse_purchase, reaping_hook_grain_rounds,
    slaughterhouse_bonus_food, small_greenhouse_rounds, CookedAnimalKind,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn d048_civic_effigy_grants_food_only_when_occupations_exceed_improvements_in_hand() {
    let mut supply = Supply::default();
    assert_eq!(apply_civic_effigy_round_start(&mut supply, 3, 3), 0);
    assert_eq!(apply_civic_effigy_round_start(&mut supply, 2, 4), 0);
    assert_eq!(supply.get(Good::Food), 0);

    assert_eq!(apply_civic_effigy_round_start(&mut supply, 4, 3), 1);
    assert_eq!(supply.get(Good::Food), 1);
}

#[test]
fn d056_slaughterhouse_adds_one_food_per_cooked_sheep_or_boar_only() {
    assert_eq!(slaughterhouse_bonus_food(CookedAnimalKind::Sheep, 2), 2);
    assert_eq!(slaughterhouse_bonus_food(CookedAnimalKind::Boar, 3), 3);
    assert_eq!(slaughterhouse_bonus_food(CookedAnimalKind::Cattle, 2), 0);
}

#[test]
fn d067_reaping_hook_picks_next_three_upcoming_harvest_rounds() {
    assert_eq!(reaping_hook_grain_rounds(1), vec![4, 7, 9]);
    assert_eq!(reaping_hook_grain_rounds(4), vec![7, 9, 11]);
    assert_eq!(reaping_hook_grain_rounds(9), vec![11, 13, 14]);
    assert_eq!(reaping_hook_grain_rounds(11), vec![13, 14]);
    assert_eq!(reaping_hook_grain_rounds(13), vec![14]);
    assert!(reaping_hook_grain_rounds(14).is_empty());
}

#[test]
fn d069_small_greenhouse_schedules_plus_4_and_plus_7_and_allows_food_purchase() {
    assert_eq!(small_greenhouse_rounds(3), vec![7, 10]);
    assert_eq!(small_greenhouse_rounds(8), vec![12]);
    assert!(small_greenhouse_rounds(11).is_empty());

    let mut supply = Supply::default();
    assert_eq!(
        apply_small_greenhouse_purchase(&mut supply, false).expect("skip buy"),
        0
    );
    assert!(apply_small_greenhouse_purchase(&mut supply, true).is_err());

    supply.set(Good::Food, 2);
    assert_eq!(
        apply_small_greenhouse_purchase(&mut supply, true).expect("buy vegetable"),
        1
    );
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Vegetable), 1);
}
