use agricola_re_ai::housing_family_exceptions_ops::{
    can_play_e030_childs_toy, d085_reader_residence_slots, e030_extra_newborn_food,
    e030_newborn_food_requirement, E030PaymentChoice, E092FieldDoctorState, E030_PRINTED_POINTS,
};

#[test]
fn d085_reader_residence_slot_thresholds() {
    // D085-5-occupations-no-slot
    assert_eq!(d085_reader_residence_slots(5, false), 0);
    // D085-6-occupations-grant-slot
    assert_eq!(d085_reader_residence_slots(6, false), 1);
    // D085-draft-variant-6-occupations-no-slot
    assert_eq!(d085_reader_residence_slots(6, true), 0);
    // D085-draft-variant-7-occupations-grant-slot
    assert_eq!(d085_reader_residence_slots(7, true), 1);
    // No stacking: occupations past the threshold never grant a second
    // slot in either mode.
    assert_eq!(d085_reader_residence_slots(7, false), 1);
    assert_eq!(d085_reader_residence_slots(8, false), 1);
    assert_eq!(d085_reader_residence_slots(8, true), 1);
    assert_eq!(d085_reader_residence_slots(10, true), 1);
}

#[test]
fn e030_childs_toy_prereq_cost_points_and_newborn_feeding() {
    // E030-points
    assert_eq!(E030_PRINTED_POINTS, 2);

    // E030-prereq-two-adults-with-newborn (newborns do not count as adults)
    assert_eq!(
        can_play_e030_childs_toy(2, 1, 0, E030PaymentChoice::Wood),
        Ok((0, 0))
    );
    assert_eq!(
        can_play_e030_childs_toy(2, 0, 1, E030PaymentChoice::Clay),
        Ok((0, 0))
    );

    // E030-prereq-three-adults-rejected
    assert!(can_play_e030_childs_toy(3, 0, 1, E030PaymentChoice::Clay).is_err());

    // E030-newborn & E030-no-newborn
    assert_eq!(e030_newborn_food_requirement(1), 2);
    assert_eq!(e030_extra_newborn_food(1), 1);
    assert_eq!(e030_newborn_food_requirement(0), 0);
    assert_eq!(e030_extra_newborn_food(0), 0);
}

#[test]
fn e092_field_doctor_once_per_game_and_house_conditions() {
    // E092-wrong-house
    let mut state = E092FieldDoctorState::new();
    assert!(state.try_use_family_growth_without_room(3, true).is_err());
    assert!(!state.used);

    // Missing 4 surrounding fields
    assert!(state.try_use_family_growth_without_room(2, false).is_err());
    assert!(!state.used);

    // E092-normal
    assert_eq!(state.try_use_family_growth_without_room(2, true), Ok(()));
    assert!(state.used);

    // E092-used-once
    assert!(state.try_use_family_growth_without_room(2, true).is_err());
}
