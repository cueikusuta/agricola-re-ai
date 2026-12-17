use agricola_re_ai::future_round_place_ops::{
    schedule_chick_coop, schedule_civic_hall, schedule_restaurant, schedule_stable_tree,
    FutureRoundPlacement, FutureRoundSchedule, SeedActionSpace,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn a074_stable_tree_places_wood_on_next_three_rounds_and_clamps_at_14() {
    let mut schedule = FutureRoundSchedule::default();
    assert_eq!(schedule_stable_tree(&mut schedule, 5, 0), 0);
    assert!(schedule.pending().is_empty());

    assert_eq!(schedule_stable_tree(&mut schedule, 5, 2), 3);
    assert_eq!(
        schedule.pending(),
        &[
            FutureRoundPlacement {
                round: 6,
                good: Good::Wood,
                amount: 1,
            },
            FutureRoundPlacement {
                round: 7,
                good: Good::Wood,
                amount: 1,
            },
            FutureRoundPlacement {
                round: 8,
                good: Good::Wood,
                amount: 1,
            },
        ]
    );

    let mut supply = Supply::default();
    assert_eq!(
        schedule.collect_for_round(6, &mut supply),
        vec![(Good::Wood, 1)]
    );
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(schedule.pending().len(), 2);

    let mut late = FutureRoundSchedule::default();
    assert_eq!(schedule_stable_tree(&mut late, 12, 1), 2);
    assert_eq!(late.pending().len(), 2);
    assert_eq!(late.pending()[0].round, 13);
    assert_eq!(late.pending()[1].round, 14);
}

#[test]
fn b043_restaurant_schedules_three_for_grain_and_two_for_vegetable() {
    let mut schedule = FutureRoundSchedule::default();
    assert_eq!(
        schedule_restaurant(&mut schedule, 4, SeedActionSpace::Other),
        0
    );
    assert_eq!(
        schedule_restaurant(&mut schedule, 4, SeedActionSpace::GrainSeeds),
        3
    );
    assert_eq!(
        schedule_restaurant(&mut schedule, 10, SeedActionSpace::VegetableSeeds),
        2
    );

    let mut supply = Supply::default();
    assert_eq!(
        schedule.collect_for_round(5, &mut supply),
        vec![(Good::Food, 1)]
    );
    assert_eq!(
        schedule.collect_for_round(11, &mut supply),
        vec![(Good::Food, 1)]
    );
    assert_eq!(
        schedule.collect_for_round(12, &mut supply),
        vec![(Good::Food, 1)]
    );
    assert_eq!(supply.get(Good::Food), 3);
}

#[test]
fn b044_chick_coop_places_two_food_on_plus_three_and_plus_four() {
    let mut schedule = FutureRoundSchedule::default();
    assert_eq!(schedule_chick_coop(&mut schedule, 6), 2);
    assert_eq!(
        schedule.pending(),
        &[
            FutureRoundPlacement {
                round: 9,
                good: Good::Food,
                amount: 2,
            },
            FutureRoundPlacement {
                round: 10,
                good: Good::Food,
                amount: 2,
            },
        ]
    );

    let mut supply = Supply::default();
    assert_eq!(
        schedule.collect_for_round(9, &mut supply),
        vec![(Good::Food, 2)]
    );
    assert_eq!(
        schedule.collect_for_round(10, &mut supply),
        vec![(Good::Food, 2)]
    );
    assert_eq!(supply.get(Good::Food), 4);

    let mut late = FutureRoundSchedule::default();
    assert_eq!(schedule_chick_coop(&mut late, 11), 1);
    assert_eq!(late.pending()[0].round, 14);
}

#[test]
fn b046_civic_hall_places_four_food_then_one_stone() {
    let mut schedule = FutureRoundSchedule::default();
    assert_eq!(schedule_civic_hall(&mut schedule, 7), 5);

    let mut supply = Supply::default();
    for round in 8..=11 {
        assert_eq!(
            schedule.collect_for_round(round, &mut supply),
            vec![(Good::Food, 1)]
        );
    }
    assert_eq!(
        schedule.collect_for_round(12, &mut supply),
        vec![(Good::Stone, 1)]
    );
    assert_eq!(supply.get(Good::Food), 4);
    assert_eq!(supply.get(Good::Stone), 1);
    assert!(schedule.pending().is_empty());

    let mut late = FutureRoundSchedule::default();
    assert_eq!(schedule_civic_hall(&mut late, 10), 4);
    assert!(late.pending().iter().all(|p| p.good == Good::Food));
}
