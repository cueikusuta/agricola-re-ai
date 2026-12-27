use agricola_re_ai::model::Space;
use agricola_re_ai::space_use_extra_action_ops::{
    evaluate_b087_cottager, evaluate_c028_teachers_desk, evaluate_c131_private_teacher,
    evaluate_d028_writing_desk, B087CottagerAction,
};

#[test]
fn b087_cottager_offers_build_room_or_renovate_on_day_laborer() {
    assert!(evaluate_b087_cottager(Space::Forest).is_none());

    let offer = evaluate_b087_cottager(Space::DayLaborer).expect("DayLaborer triggers B087");
    assert!(offer.must_pay_cost);
    assert_eq!(offer.max_rooms, 1);
    assert_eq!(
        offer.options,
        [
            B087CottagerAction::BuildSingleRoom,
            B087CottagerAction::Renovate,
        ]
    );
}

#[test]
fn c028_teachers_desk_triggers_on_major_improvement_and_renovation() {
    let none = evaluate_c028_teachers_desk(Space::Forest, 3, true).unwrap();
    assert!(!none.triggered);
    assert_eq!(none.food_spent, 0);

    // The ledger card_text names only 「大きい進歩」 and 「家の建て直し」;
    // 農場の再開発 (FarmRedevelopment) is a different space.
    for space in [Space::MajorImprovement, Space::HouseRedevelopment] {
        let accepted = evaluate_c028_teachers_desk(space, 2, true).unwrap();
        assert!(accepted.triggered);
        assert_eq!(accepted.food_spent, 1);
        assert_eq!(accepted.remaining_food, 1);
        assert!(accepted.extra_occupation_granted);
        assert!(!accepted.trigger_played_occ_on_current_space);

        let declined = evaluate_c028_teachers_desk(space, 2, false).unwrap();
        assert!(declined.triggered);
        assert_eq!(declined.food_spent, 0);
        assert_eq!(declined.remaining_food, 2);
        assert!(!declined.extra_occupation_granted);
    }

    let farm = evaluate_c028_teachers_desk(Space::FarmRedevelopment, 2, true).unwrap();
    assert!(!farm.triggered);
    assert_eq!(farm.food_spent, 0);
    assert_eq!(farm.remaining_food, 2);

    assert!(evaluate_c028_teachers_desk(Space::MajorImprovement, 0, true).is_err());
}

#[test]
fn c131_private_teacher_requires_grain_seeds_and_occupied_lessons() {
    // Lessons unoccupied -> does not trigger
    let unocc =
        evaluate_c131_private_teacher(Space::GrainSeeds, &[Space::Forest], 2, true).unwrap();
    assert!(!unocc.triggered);

    // Lessons occupied -> triggers, costs 1 food, triggers played occ on current space
    let ok = evaluate_c131_private_teacher(Space::GrainSeeds, &[Space::Lessons], 2, true).unwrap();
    assert!(ok.triggered);
    assert_eq!(ok.food_spent, 1);
    assert_eq!(ok.remaining_food, 1);
    assert!(ok.extra_occupation_granted);
    assert!(ok.trigger_played_occ_on_current_space);

    // ExtraLessons also counts as occupied Lessons
    let ok_extra =
        evaluate_c131_private_teacher(Space::GrainSeeds, &[Space::ExtraLessons], 1, true).unwrap();
    assert!(ok_extra.extra_occupation_granted);

    // Declined -> 0 food spent
    let dec =
        evaluate_c131_private_teacher(Space::GrainSeeds, &[Space::Lessons], 2, false).unwrap();
    assert!(dec.triggered);
    assert_eq!(dec.food_spent, 0);
    assert!(!dec.extra_occupation_granted);

    // Insufficient food -> error
    assert!(evaluate_c131_private_teacher(Space::GrainSeeds, &[Space::Lessons], 0, true).is_err());
}

#[test]
fn d028_writing_desk_triggers_on_lessons_for_2_food() {
    // D028-normal
    let ok = evaluate_d028_writing_desk(Space::Lessons, 3, true).unwrap();
    assert!(ok.triggered);
    assert_eq!(ok.food_spent, 2);
    assert_eq!(ok.remaining_food, 1);
    assert!(ok.extra_occupation_granted);

    // D028-declined
    let dec = evaluate_d028_writing_desk(Space::ExtraLessons, 3, false).unwrap();
    assert!(dec.triggered);
    assert_eq!(dec.food_spent, 0);
    assert!(!dec.extra_occupation_granted);

    // Insufficient food
    assert!(evaluate_d028_writing_desk(Space::Lessons, 1, true).is_err());

    // Non-lessons space does not trigger
    let other = evaluate_d028_writing_desk(Space::DayLaborer, 5, true).unwrap();
    assert!(!other.triggered);
}
