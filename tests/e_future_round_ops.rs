use agricola_re_ai::e_future_round_ops::{
    apply_town_hall_feeding, barn_cat_food_rounds, blackberry_farmer_food_rounds,
    fodder_beets_odd_rounds, waterway_placements, TownHallHouseType, WaterwayEntry, WaterwayReward,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn e042_waterway_schedules_cattle_grain_cattle_on_next_three_rounds() {
    assert_eq!(
        waterway_placements(5),
        vec![
            WaterwayEntry {
                round: 6,
                reward: WaterwayReward::Cattle,
            },
            WaterwayEntry {
                round: 7,
                reward: WaterwayReward::Grain,
            },
            WaterwayEntry {
                round: 8,
                reward: WaterwayReward::Cattle,
            },
        ]
    );
    assert_eq!(
        waterway_placements(12),
        vec![
            WaterwayEntry {
                round: 13,
                reward: WaterwayReward::Cattle,
            },
            WaterwayEntry {
                round: 14,
                reward: WaterwayReward::Grain,
            },
        ]
    );
}

#[test]
fn e043_barn_cat_scales_future_food_rounds_with_stables() {
    assert!(barn_cat_food_rounds(3, 0).is_empty());
    assert_eq!(barn_cat_food_rounds(3, 1), vec![4, 5]);
    assert_eq!(barn_cat_food_rounds(3, 2), vec![4, 5, 6]);
    assert_eq!(barn_cat_food_rounds(3, 3), vec![4, 5, 6, 7]);
    assert_eq!(barn_cat_food_rounds(3, 4), vec![4, 5, 6, 7, 8]);
    assert_eq!(barn_cat_food_rounds(11, 4), vec![12, 13, 14]);
}

#[test]
fn e044_fodder_beets_targets_all_unplayed_odd_rounds() {
    assert_eq!(fodder_beets_odd_rounds(0), vec![1, 3, 5, 7, 9, 11, 13]);
    assert_eq!(fodder_beets_odd_rounds(5), vec![7, 9, 11, 13]);
    assert_eq!(fodder_beets_odd_rounds(12), vec![13]);
    assert!(fodder_beets_odd_rounds(13).is_empty());
}

#[test]
fn e048_town_hall_grants_one_food_for_clay_and_two_for_stone() {
    let mut supply = Supply::default();
    assert_eq!(
        apply_town_hall_feeding(&mut supply, TownHallHouseType::Wood),
        0
    );
    assert_eq!(
        apply_town_hall_feeding(&mut supply, TownHallHouseType::Clay),
        1
    );
    assert_eq!(
        apply_town_hall_feeding(&mut supply, TownHallHouseType::Stone),
        2
    );
    assert_eq!(supply.get(Good::Food), 3);
}

#[test]
fn e108_blackberry_farmer_schedules_food_up_to_fences_built_and_remaining_rounds() {
    assert!(blackberry_farmer_food_rounds(4, 0).is_empty());
    assert_eq!(blackberry_farmer_food_rounds(4, 4), vec![5, 6, 7, 8]);
    assert_eq!(blackberry_farmer_food_rounds(11, 8), vec![12, 13, 14]);
    assert!(blackberry_farmer_food_rounds(14, 5).is_empty());
}
