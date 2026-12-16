use agricola_re_ai::c_harvest_and_round_ops::{
    apply_beer_stall_feeding, apply_farm_shop_exchange, apply_mandolin_round_action,
    chicken_coop_rounds, BuildingResource, FarmShopChoice, MandolinOutcome,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn c041_farm_shop_exchanges_one_food_for_two_distinct_resources_or_vegetable() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 2);

    // Duplicate building resource is rejected without spending food.
    assert!(apply_farm_shop_exchange(
        &mut supply,
        FarmShopChoice::TwoDistinctBuildingResources(
            BuildingResource::Wood,
            BuildingResource::Wood,
        ),
    )
    .is_err());
    assert_eq!(supply.get(Good::Food), 2);

    apply_farm_shop_exchange(
        &mut supply,
        FarmShopChoice::TwoDistinctBuildingResources(
            BuildingResource::Wood,
            BuildingResource::Stone,
        ),
    )
    .expect("two distinct resources exchange should succeed");
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Stone), 1);

    apply_farm_shop_exchange(&mut supply, FarmShopChoice::OneVegetable)
        .expect("vegetable exchange should succeed");
    assert_eq!(supply.get(Good::Food), 0);
    assert_eq!(supply.get(Good::Vegetable), 1);

    assert!(apply_farm_shop_exchange(&mut supply, FarmShopChoice::OneVegetable).is_err());
}

#[test]
fn c044_chicken_coop_schedules_next_eight_rounds_clamped_at_14() {
    assert_eq!(chicken_coop_rounds(3), vec![4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(chicken_coop_rounds(10), vec![11, 12, 13, 14]);
    assert!(chicken_coop_rounds(14).is_empty());
}

#[test]
fn c046_mandolin_trades_vegetable_once_per_round_for_bonus_and_two_food_rounds() {
    let mut supply = Supply::default();
    supply.set(Good::Vegetable, 2);

    assert!(apply_mandolin_round_action(&mut supply, 6, true).is_err());
    assert_eq!(supply.get(Good::Vegetable), 2);

    let outcome = apply_mandolin_round_action(&mut supply, 6, false).expect("mandolin use");
    assert_eq!(
        outcome,
        MandolinOutcome {
            bonus_points: 1,
            food_rounds: vec![7, 8],
        }
    );
    assert_eq!(supply.get(Good::Vegetable), 1);

    let late = apply_mandolin_round_action(&mut supply, 13, false).expect("late mandolin use");
    assert_eq!(
        late,
        MandolinOutcome {
            bonus_points: 1,
            food_rounds: vec![14],
        }
    );
    assert_eq!(supply.get(Good::Vegetable), 0);

    // Round 14 has no later round spaces, but the vegetable-for-point
    // exchange stays available and the food schedule clamps to empty
    // (same clamping as `chicken_coop_rounds(14)` for `C044`).
    supply.set(Good::Vegetable, 1);
    let last = apply_mandolin_round_action(&mut supply, 14, false)
        .expect("round 14 mandolin use should still grant the bonus point");
    assert_eq!(
        last,
        MandolinOutcome {
            bonus_points: 1,
            food_rounds: vec![],
        }
    );
    assert_eq!(supply.get(Good::Vegetable), 0);

    // Without a vegetable the once-per-round exchange is unavailable.
    assert!(apply_mandolin_round_action(&mut supply, 14, false).is_err());
}

#[test]
fn c049_beer_stall_converts_grain_up_to_unfenced_empty_stables() {
    let mut supply = Supply::default();
    supply.set(Good::Grain, 3);

    assert!(apply_beer_stall_feeding(&mut supply, 2, 3).is_err());
    assert_eq!(supply.get(Good::Grain), 3);

    assert_eq!(
        apply_beer_stall_feeding(&mut supply, 2, 0).expect("zero conversions"),
        0
    );
    assert_eq!(
        apply_beer_stall_feeding(&mut supply, 2, 2).expect("two conversions"),
        10
    );
    assert_eq!(supply.get(Good::Grain), 1);
    assert_eq!(supply.get(Good::Food), 10);

    assert!(apply_beer_stall_feeding(&mut supply, 2, 2).is_err());
}
