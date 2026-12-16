use agricola_re_ai::pass_left_extra_ops::{
    apply_c008_plant_fertilizer, evaluate_c009_automatic_water_trough,
    evaluate_d006_petrified_wood, C009AnimalChoice, FieldCropKind,
};

#[test]
fn c008_plant_fertilizer_adds_one_to_single_good_fields_only() {
    // C008-normal: two fields with 1 good get +1 each; 2-good and empty fields unchanged
    let mut fields = vec![
        Some((FieldCropKind::Grain, 1)),
        Some((FieldCropKind::Vegetable, 1)),
        Some((FieldCropKind::Grain, 2)),
        None,
    ];
    assert_eq!(apply_c008_plant_fertilizer(&mut fields), 2);
    assert_eq!(fields[0], Some((FieldCropKind::Grain, 2)));
    assert_eq!(fields[1], Some((FieldCropKind::Vegetable, 2)));
    assert_eq!(fields[2], Some((FieldCropKind::Grain, 2)));
    assert_eq!(fields[3], None);

    // C008-zero
    let mut no_single = vec![Some((FieldCropKind::Grain, 3)), None];
    assert_eq!(apply_c008_plant_fertilizer(&mut no_single), 0);
}

#[test]
fn c009_automatic_water_trough_animal_costs_and_capacity() {
    // C009-buy-sheep: 0 food
    let sheep =
        evaluate_c009_automatic_water_trough(Some(C009AnimalChoice::Sheep), true, 0).unwrap();
    assert_eq!(sheep.bought, Some(C009AnimalChoice::Sheep));
    assert_eq!(sheep.food_spent, 0);
    assert_eq!(sheep.remaining_food, 0);

    // C009-buy-boar: 1 food
    let boar = evaluate_c009_automatic_water_trough(Some(C009AnimalChoice::Boar), true, 1).unwrap();
    assert_eq!(boar.bought, Some(C009AnimalChoice::Boar));
    assert_eq!(boar.food_spent, 1);
    assert_eq!(boar.remaining_food, 0);

    // Cattle: 2 food
    let cattle =
        evaluate_c009_automatic_water_trough(Some(C009AnimalChoice::Cattle), true, 3).unwrap();
    assert_eq!(cattle.bought, Some(C009AnimalChoice::Cattle));
    assert_eq!(cattle.food_spent, 2);
    assert_eq!(cattle.remaining_food, 1);

    // C009-no-capacity
    assert!(evaluate_c009_automatic_water_trough(Some(C009AnimalChoice::Sheep), false, 5).is_err());

    // C009-no-food-boar
    assert!(evaluate_c009_automatic_water_trough(Some(C009AnimalChoice::Boar), true, 0).is_err());
}

#[test]
fn d006_petrified_wood_exchanges_up_to_three_wood_for_stone() {
    // D006-normal
    assert_eq!(evaluate_d006_petrified_wood(3, 3), Ok((0, 3)));
    assert_eq!(evaluate_d006_petrified_wood(2, 2), Ok((0, 2)));
    assert_eq!(evaluate_d006_petrified_wood(3, 1), Ok((2, 1)));
    // D006-zero
    assert_eq!(evaluate_d006_petrified_wood(0, 0), Ok((0, 0)));
    // Over limit or insufficient wood rejected
    assert!(evaluate_d006_petrified_wood(5, 4).is_err());
    assert!(evaluate_d006_petrified_wood(1, 2).is_err());
}
