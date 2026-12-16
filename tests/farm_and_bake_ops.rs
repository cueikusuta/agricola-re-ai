use agricola_re_ai::farm_and_bake_ops::{
    apply_baking_peel_on_play, apply_barley_mill_field_phase, apply_milking_parlor_on_play,
    apply_plow_maker_extra_plow, barley_mill_harvest_food, evaluate_baking_peel_after_occupation,
    evaluate_milking_parlor, milking_parlor_cattle_food, milking_parlor_sheep_food,
    plow_maker_can_trigger, BakingPeelBakeGrant, MilkingParlorPayout, PlowActionSpace,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn d090_plow_maker_pays_food_for_extra_field_on_farmland_or_cultivation() {
    let mut supply = Supply::default();
    assert!(!plow_maker_can_trigger(PlowActionSpace::Farmland, &supply));

    supply.set(Good::Food, 2);
    assert!(plow_maker_can_trigger(PlowActionSpace::Farmland, &supply));
    assert!(plow_maker_can_trigger(
        PlowActionSpace::Cultivation,
        &supply
    ));
    assert!(!plow_maker_can_trigger(PlowActionSpace::Other, &supply));

    assert_eq!(
        apply_plow_maker_extra_plow(PlowActionSpace::Farmland, &mut supply, false)
            .expect("declining optional plow should succeed"),
        0
    );
    assert_eq!(supply.get(Good::Food), 2);

    assert_eq!(
        apply_plow_maker_extra_plow(PlowActionSpace::Cultivation, &mut supply, true)
            .expect("extra plow should succeed"),
        1
    );
    assert_eq!(supply.get(Good::Food), 1);

    assert_eq!(
        apply_plow_maker_extra_plow(PlowActionSpace::Other, &mut supply, true)
            .expect("other action should ignore plow maker"),
        0
    );
    assert_eq!(supply.get(Good::Food), 1);

    supply.set(Good::Food, 0);
    assert!(apply_plow_maker_extra_plow(PlowActionSpace::Farmland, &mut supply, true).is_err());
}

#[test]
fn a057_milking_parlor_awards_tiered_food_for_sheep_and_cattle() {
    assert_eq!(milking_parlor_sheep_food(0), 0);
    assert_eq!(milking_parlor_sheep_food(1), 2);
    assert_eq!(milking_parlor_sheep_food(2), 2);
    assert_eq!(milking_parlor_sheep_food(3), 3);
    assert_eq!(milking_parlor_sheep_food(4), 4);
    assert_eq!(milking_parlor_sheep_food(6), 4);

    assert_eq!(milking_parlor_cattle_food(0), 0);
    assert_eq!(milking_parlor_cattle_food(1), 2);
    assert_eq!(milking_parlor_cattle_food(2), 3);
    assert_eq!(milking_parlor_cattle_food(3), 4);
    assert_eq!(milking_parlor_cattle_food(5), 4);

    assert_eq!(
        evaluate_milking_parlor(3, 2),
        MilkingParlorPayout {
            sheep_food: 3,
            cattle_food: 3,
            total_food: 6,
        }
    );

    let mut supply = Supply::default();
    let payout = apply_milking_parlor_on_play(&mut supply, 4, 1);
    assert_eq!(
        payout,
        MilkingParlorPayout {
            sheep_food: 4,
            cattle_food: 2,
            total_food: 6,
        }
    );
    assert_eq!(supply.get(Good::Food), 6);
}

#[test]
fn a064_barley_mill_grants_one_food_per_harvested_grain_field() {
    assert_eq!(barley_mill_harvest_food(0), 0);
    assert_eq!(barley_mill_harvest_food(3), 3);

    let mut supply = Supply::default();
    assert_eq!(apply_barley_mill_field_phase(&mut supply, 0), 0);
    assert_eq!(supply.get(Good::Food), 0);

    assert_eq!(apply_barley_mill_field_phase(&mut supply, 4), 4);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn b025_baking_peel_gives_immediate_food_and_bake_grant_after_occupation() {
    let mut supply = Supply::default();
    assert_eq!(apply_baking_peel_on_play(&mut supply), 1);
    assert_eq!(supply.get(Good::Food), 1);

    assert_eq!(
        evaluate_baking_peel_after_occupation(true, true),
        BakingPeelBakeGrant {
            can_bake_bread: true,
            bake_actions_granted: 1,
        }
    );
    assert_eq!(
        evaluate_baking_peel_after_occupation(true, false),
        BakingPeelBakeGrant {
            can_bake_bread: false,
            bake_actions_granted: 0,
        }
    );
    assert_eq!(
        evaluate_baking_peel_after_occupation(false, true),
        BakingPeelBakeGrant {
            can_bake_bread: false,
            bake_actions_granted: 0,
        }
    );
}
