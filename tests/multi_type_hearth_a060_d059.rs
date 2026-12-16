use agricola_re_ai::model::{Animal, Good, Supply};
use agricola_re_ai::multi_type_hearth_ops::{
    apply_multi_type_hearth_bake_bread, can_return_for_earth_oven,
    can_return_for_oriental_fireplace, earth_oven_anytime_rate,
    multi_type_improvement_contribution, oriental_fireplace_anytime_rate, HearthConvertible,
    MultiTypeCountChoice, ReturnableHearth, EARTH_OVEN_VP, ORIENTAL_FIREPLACE_VP,
};

#[test]
fn a060_oriental_fireplace_return_rules_boar_exclusion_and_bake_bread() {
    assert_eq!(ORIENTAL_FIREPLACE_VP, 1);
    assert!(can_return_for_oriental_fireplace(
        ReturnableHearth::Fireplace2
    ));
    assert!(can_return_for_oriental_fireplace(
        ReturnableHearth::Fireplace3
    ));
    assert!(can_return_for_oriental_fireplace(
        ReturnableHearth::CookingHearth4
    ));
    assert!(can_return_for_oriental_fireplace(
        ReturnableHearth::CookingHearth5
    ));

    assert_eq!(
        oriental_fireplace_anytime_rate(HearthConvertible::Vegetable),
        Some(4)
    );
    assert_eq!(
        oriental_fireplace_anytime_rate(HearthConvertible::Animal(Animal::Sheep)),
        Some(3)
    );
    assert_eq!(
        oriental_fireplace_anytime_rate(HearthConvertible::Animal(Animal::Boar)),
        None
    );
    assert_eq!(
        oriental_fireplace_anytime_rate(HearthConvertible::Animal(Animal::Cattle)),
        Some(5)
    );

    let mut supply = Supply::default();
    supply.set(Good::Grain, 2);
    let food = apply_multi_type_hearth_bake_bread(&mut supply, 2).expect("bake 2 grain");
    assert_eq!(food, 4);
    assert_eq!(supply.get(Good::Grain), 0);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn d059_earth_oven_fireplace_only_return_rates_and_multi_type_count() {
    assert_eq!(EARTH_OVEN_VP, 3);
    assert!(can_return_for_earth_oven(ReturnableHearth::Fireplace2));
    assert!(can_return_for_earth_oven(ReturnableHearth::Fireplace3));
    assert!(!can_return_for_earth_oven(ReturnableHearth::CookingHearth4));
    assert!(!can_return_for_earth_oven(ReturnableHearth::CookingHearth5));

    assert_eq!(earth_oven_anytime_rate(HearthConvertible::Vegetable), 3);
    assert_eq!(
        earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Sheep)),
        2
    );
    assert_eq!(
        earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Boar)),
        3
    );
    assert_eq!(
        earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Cattle)),
        3
    );

    assert_eq!(
        multi_type_improvement_contribution(MultiTypeCountChoice::AsMinorImprovement),
        (1, 0)
    );
    assert_eq!(
        multi_type_improvement_contribution(MultiTypeCountChoice::AsMajorImprovement),
        (0, 1)
    );

    let mut supply = Supply::default();
    supply.set(Good::Grain, 1);
    let food = apply_multi_type_hearth_bake_bread(&mut supply, 1).expect("bake 1 grain");
    assert_eq!(food, 2);
    assert_eq!(supply.get(Good::Food), 2);
}
