use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::post_action_purchase_ops::{
    apply_c138_animal_feeder_on_day_laborer, apply_d073_supply_boat_after_fishing,
    apply_d113_food_merchant_on_grain_harvest, apply_d137_trade_teacher_after_lesson,
    AnimalFeederChoice, AnimalKind, SupplyBoatChoice, TradeTeacherItem,
};

#[test]
fn d137_trade_teacher_allows_up_to_two_distinct_items_with_tier_pricing() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 5);

    // Duplicate item is rejected.
    assert!(apply_d137_trade_teacher_after_lesson(
        &[TradeTeacherItem::Grain, TradeTeacherItem::Grain],
        &mut supply,
    )
    .is_err());

    // 3 items rejected.
    assert!(apply_d137_trade_teacher_after_lesson(
        &[
            TradeTeacherItem::Grain,
            TradeTeacherItem::Stone,
            TradeTeacherItem::Sheep,
        ],
        &mut supply,
    )
    .is_err());

    // Buy 1 Stone (1 food) + 1 Cattle (2 food) = 3 food total.
    let out = apply_d137_trade_teacher_after_lesson(
        &[TradeTeacherItem::Stone, TradeTeacherItem::Cattle],
        &mut supply,
    )
    .unwrap();
    assert_eq!(out.food_paid, 3);
    assert_eq!(out.resources_gained, vec![(Good::Stone, 1)]);
    assert_eq!(out.animals_gained, vec![(AnimalKind::Cattle, 1)]);
    assert_eq!(supply.get(Good::Food), 2);
    assert_eq!(supply.get(Good::Stone), 1);

    // Insufficient food for Vegetable (2) + Boar (1) = 3 food when only 2 left.
    assert!(apply_d137_trade_teacher_after_lesson(
        &[TradeTeacherItem::Vegetable, TradeTeacherItem::Boar],
        &mut supply,
    )
    .is_err());
    assert_eq!(supply.get(Good::Food), 2);
}

#[test]
fn d073_supply_boat_buys_grain_or_vegetable_after_fishing() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 4);

    assert_eq!(
        apply_d073_supply_boat_after_fishing(SupplyBoatChoice::Skip, &mut supply).unwrap(),
        None
    );

    assert_eq!(
        apply_d073_supply_boat_after_fishing(SupplyBoatChoice::BuyGrainFor1Food, &mut supply)
            .unwrap(),
        Some((Good::Grain, 1))
    );
    assert_eq!(supply.get(Good::Food), 3);
    assert_eq!(supply.get(Good::Grain), 1);

    assert_eq!(
        apply_d073_supply_boat_after_fishing(SupplyBoatChoice::BuyVegetableFor3Food, &mut supply)
            .unwrap(),
        Some((Good::Vegetable, 1))
    );
    assert_eq!(supply.get(Good::Food), 0);
    assert_eq!(supply.get(Good::Vegetable), 1);

    assert!(
        apply_d073_supply_boat_after_fishing(SupplyBoatChoice::BuyGrainFor1Food, &mut supply)
            .is_err()
    );
}

#[test]
fn c138_animal_feeder_day_laborer_choices() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 3);

    let sheep = apply_c138_animal_feeder_on_day_laborer(AnimalFeederChoice::GainSheep, &mut supply)
        .unwrap();
    assert_eq!(sheep.food_paid, 0);
    assert_eq!(sheep.animal_gained, Some(AnimalKind::Sheep));

    let grain = apply_c138_animal_feeder_on_day_laborer(AnimalFeederChoice::GainGrain, &mut supply)
        .unwrap();
    assert_eq!(grain.food_paid, 0);
    assert_eq!(grain.grain_gained, 1);
    assert_eq!(supply.get(Good::Grain), 1);

    let boar =
        apply_c138_animal_feeder_on_day_laborer(AnimalFeederChoice::BuyBoarFor1Food, &mut supply)
            .unwrap();
    assert_eq!(boar.food_paid, 1);
    assert_eq!(boar.animal_gained, Some(AnimalKind::Boar));

    let cattle =
        apply_c138_animal_feeder_on_day_laborer(AnimalFeederChoice::BuyCattleFor2Food, &mut supply)
            .unwrap();
    assert_eq!(cattle.food_paid, 2);
    assert_eq!(cattle.animal_gained, Some(AnimalKind::Cattle));
    assert_eq!(supply.get(Good::Food), 0);

    // No food left -> buying boar fails.
    assert!(apply_c138_animal_feeder_on_day_laborer(
        AnimalFeederChoice::BuyBoarFor1Food,
        &mut supply
    )
    .is_err());
}

#[test]
fn d113_food_merchant_applies_last_grain_discount_before_regular_price() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 10);

    // Harvested 3 grain, 1 of which was the last grain on its field; buy 2 vegetables:
    // 1 discounted (2 food) + 1 regular (3 food) = 5 food.
    let out = apply_d113_food_merchant_on_grain_harvest(3, 1, 2, &mut supply).unwrap();
    assert_eq!(out.vegetables_bought, 2);
    assert_eq!(out.discounted_purchases, 1);
    assert_eq!(out.regular_purchases, 1);
    assert_eq!(out.food_paid, 5);
    assert_eq!(supply.get(Good::Food), 5);
    assert_eq!(supply.get(Good::Vegetable), 2);

    // Requesting more than harvested_grain_count is rejected.
    assert!(apply_d113_food_merchant_on_grain_harvest(2, 1, 3, &mut supply).is_err());

    // Invalid last_grain_from_field_count > harvested_grain_count is rejected.
    assert!(apply_d113_food_merchant_on_grain_harvest(1, 2, 1, &mut supply).is_err());
}
