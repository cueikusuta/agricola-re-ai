use agricola_re_ai::future_round_goods_ops::FutureRoundGoodsSchedule;
use agricola_re_ai::model::{Good, Supply};

#[test]
fn e119_land_heir_places_wood_and_clay_on_round_9_only_when_played_by_round_4() {
    let mut sched = FutureRoundGoodsSchedule::new();

    // Round 5 -> too late, no placement.
    assert!(!sched.apply_e119_land_heir_on_play(5));
    assert!(sched.scheduled_for(9).is_empty());

    // Round 4 -> places 4 wood and 4 clay on round 9.
    assert!(sched.apply_e119_land_heir_on_play(4));
    assert_eq!(sched.scheduled_for(9), &[(Good::Wood, 4), (Good::Clay, 4)]);

    let mut supply = Supply::default();
    let collected = sched.collect_at_round_start(9, &mut supply);
    assert_eq!(collected, vec![(Good::Wood, 4), (Good::Clay, 4)]);
    assert_eq!(supply.get(Good::Wood), 4);
    assert_eq!(supply.get(Good::Clay), 4);
}

#[test]
fn e120_scrap_collector_alternates_wood_and_clay_for_six_rounds_capped_at_14() {
    let mut sched = FutureRoundGoodsSchedule::new();
    let placed = sched.apply_e120_scrap_collector_on_play(10);
    // Rounds 11 (Wood), 12 (Clay), 13 (Wood), 14 (Clay) -> 4 rounds.
    assert_eq!(placed, 4);
    assert_eq!(sched.scheduled_for(11), &[(Good::Wood, 1)]);
    assert_eq!(sched.scheduled_for(12), &[(Good::Clay, 1)]);
    assert_eq!(sched.scheduled_for(13), &[(Good::Wood, 1)]);
    assert_eq!(sched.scheduled_for(14), &[(Good::Clay, 1)]);

    let mut supply = Supply::default();
    for r in 11..=14 {
        sched.collect_at_round_start(r, &mut supply);
    }
    assert_eq!(supply.get(Good::Wood), 2);
    assert_eq!(supply.get(Good::Clay), 2);
}

#[test]
fn b119_lumberjack_grants_immediate_wood_and_places_one_per_built_fence() {
    let mut sched = FutureRoundGoodsSchedule::new();
    let mut supply = Supply::default();

    let placed = sched.apply_b119_lumberjack_on_play(11, 5, &mut supply);
    // Immediate 1 wood + future rounds 12, 13, 14 (capped at 14 -> 3 rounds).
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(placed, 3);

    for r in 12..=14 {
        sched.collect_at_round_start(r, &mut supply);
    }
    assert_eq!(supply.get(Good::Wood), 4);
}

#[test]
fn e047_sap_collector_places_food_on_next_round_when_wood_gained() {
    let mut sched = FutureRoundGoodsSchedule::new();
    let mut supply = Supply::default();

    // 0 wood gained -> no placement.
    assert!(!sched.apply_e047_sap_collector_on_wood_action(5, 0));
    // Round 14 -> no next round.
    assert!(!sched.apply_e047_sap_collector_on_wood_action(14, 3));

    // Round 6 wood action -> 1 food on round 7.
    assert!(sched.apply_e047_sap_collector_on_wood_action(6, 3));
    assert_eq!(sched.scheduled_for(7), &[(Good::Food, 1)]);

    sched.collect_at_round_start(7, &mut supply);
    assert_eq!(supply.get(Good::Food), 1);
}
