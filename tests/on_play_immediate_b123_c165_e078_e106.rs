use agricola_re_ai::model::{Animal, Good, Supply};
use agricola_re_ai::on_play_immediate_ops::{
    apply_emergency_seller_exchange, apply_game_catcher_on_play, apply_roof_ballaster_exchange,
    apply_sleight_of_hand_exchange, can_use_roof_ballaster, emergency_seller_food_rate,
    evaluate_game_catcher_cost, is_building_resource, remaining_harvests_from_round,
    BuildingResourceExchangeError, GameCatcherPlayError, GameCatcherResolution,
};

#[test]
fn b123_roof_ballaster_pays_one_food_for_one_stone_per_room() {
    let mut supply = Supply::default();
    assert!(!can_use_roof_ballaster(&supply));
    assert!(apply_roof_ballaster_exchange(&mut supply, 3).is_err());
    assert_eq!(supply.get(Good::Stone), 0);

    supply.set(Good::Food, 2);
    supply.set(Good::Stone, 1);
    assert!(can_use_roof_ballaster(&supply));
    let gained = apply_roof_ballaster_exchange(&mut supply, 4).expect("exchange succeeds");
    assert_eq!(gained, 4);
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Stone), 5);
}

#[test]
fn c165_game_catcher_harvest_counts_and_mandatory_cost_gate() {
    assert_eq!(remaining_harvests_from_round(1), 6);
    assert_eq!(remaining_harvests_from_round(4), 6);
    assert_eq!(remaining_harvests_from_round(5), 5);
    assert_eq!(remaining_harvests_from_round(7), 5);
    assert_eq!(remaining_harvests_from_round(8), 4);
    assert_eq!(remaining_harvests_from_round(10), 3);
    assert_eq!(remaining_harvests_from_round(12), 2);
    assert_eq!(remaining_harvests_from_round(14), 1);
    assert_eq!(remaining_harvests_from_round(0), 0);
    assert_eq!(remaining_harvests_from_round(15), 0);

    assert_eq!(
        evaluate_game_catcher_cost(0, 0),
        Err(GameCatcherPlayError::InvalidRound { round: 0 })
    );
    assert_eq!(evaluate_game_catcher_cost(12, 1), Ok((2, 3)));

    // Round 12 with 1 occupation cost requires 3 food total (2 remaining harvests + 1 occ cost).
    let mut short_supply = Supply::default();
    short_supply.set(Good::Food, 2);
    assert_eq!(
        apply_game_catcher_on_play(&mut short_supply, 12, 1),
        Err(GameCatcherPlayError::InsufficientFood {
            required: 3,
            available: 2,
        })
    );
    assert_eq!(short_supply.get(Good::Food), 2);

    let mut ok_supply = Supply::default();
    ok_supply.set(Good::Food, 3);
    let res = apply_game_catcher_on_play(&mut ok_supply, 12, 1).expect("playable");
    assert_eq!(
        res,
        GameCatcherResolution {
            remaining_harvests: 2,
            total_food_paid: 3,
            gained_animals: [(Animal::Cattle, 1), (Animal::Boar, 1)],
        }
    );
    assert_eq!(ok_supply.get(Good::Food), 0);
}

#[test]
fn e078_sleight_of_hand_exchanges_up_to_four_building_resources_atomically() {
    assert!(is_building_resource(Good::Wood));
    assert!(is_building_resource(Good::Clay));
    assert!(is_building_resource(Good::Reed));
    assert!(is_building_resource(Good::Stone));
    assert!(!is_building_resource(Good::Food));
    assert!(!is_building_resource(Good::Grain));

    let mut supply = Supply::default();
    supply.set(Good::Wood, 3);
    supply.set(Good::Clay, 2);

    // Prerequisite check (< 3 occupations).
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 2, &[(Good::Wood, 2)], &[(Good::Stone, 2)],),
        Err(BuildingResourceExchangeError::PrerequisiteNotMet {
            required_occupations: 3,
            actual_occupations: 2,
        })
    );

    // Non-building resource rejected.
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Food, 1)], &[(Good::Stone, 1)],),
        Err(BuildingResourceExchangeError::NonBuildingResource(
            Good::Food
        ))
    );

    // Mismatched totals rejected.
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Wood, 2)], &[(Good::Stone, 1)],),
        Err(BuildingResourceExchangeError::MismatchedTotals {
            given: 2,
            received: 1,
        })
    );

    // Exceeds 4 rejected.
    assert_eq!(
        apply_sleight_of_hand_exchange(
            &mut supply,
            3,
            &[(Good::Wood, 3), (Good::Clay, 2)],
            &[(Good::Stone, 5)],
        ),
        Err(BuildingResourceExchangeError::ExceedsLimit {
            requested: 5,
            max: 4,
        })
    );

    // Insufficient supply across duplicate entries fails atomically without mutation.
    assert_eq!(
        apply_sleight_of_hand_exchange(
            &mut supply,
            3,
            &[(Good::Wood, 2), (Good::Wood, 2)],
            &[(Good::Reed, 4)],
        ),
        Err(BuildingResourceExchangeError::InsufficientSupply {
            good: Good::Wood,
            required: 4,
            available: 3,
        })
    );
    assert_eq!(supply.get(Good::Wood), 3);

    // Valid exchange of 4 building resources: 2 wood + 2 clay -> 3 stone + 1 reed.
    let exchanged = apply_sleight_of_hand_exchange(
        &mut supply,
        3,
        &[(Good::Wood, 2), (Good::Clay, 2)],
        &[(Good::Stone, 3), (Good::Reed, 1)],
    )
    .expect("valid exchange");
    assert_eq!(exchanged, 4);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Stone), 3);
    assert_eq!(supply.get(Good::Reed), 1);
}

#[test]
fn e106_emergency_seller_converts_up_to_person_count_building_resources() {
    assert_eq!(emergency_seller_food_rate(Good::Wood), Some(2));
    assert_eq!(emergency_seller_food_rate(Good::Clay), Some(2));
    assert_eq!(emergency_seller_food_rate(Good::Reed), Some(3));
    assert_eq!(emergency_seller_food_rate(Good::Stone), Some(3));
    assert_eq!(emergency_seller_food_rate(Good::Grain), None);

    let mut supply = Supply::default();
    supply.set(Good::Wood, 2);
    supply.set(Good::Clay, 1);
    supply.set(Good::Reed, 1);
    supply.set(Good::Stone, 2);
    supply.set(Good::Food, 1);

    // Exceeds person count (3 people, trying to sell 4 resources).
    assert_eq!(
        apply_emergency_seller_exchange(&mut supply, 3, &[(Good::Wood, 2), (Good::Stone, 2)],),
        Err(BuildingResourceExchangeError::ExceedsLimit {
            requested: 4,
            max: 3,
        })
    );
    assert_eq!(supply.get(Good::Food), 1);

    // Valid sale for 3 people: 1 wood (2) + 1 reed (3) + 1 stone (3) = 8 food.
    let food = apply_emergency_seller_exchange(
        &mut supply,
        3,
        &[(Good::Wood, 1), (Good::Reed, 1), (Good::Stone, 1)],
    )
    .expect("valid emergency sale");
    assert_eq!(food, 8);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 1);
    assert_eq!(supply.get(Good::Reed), 0);
    assert_eq!(supply.get(Good::Stone), 1);
    assert_eq!(supply.get(Good::Food), 9);
}
