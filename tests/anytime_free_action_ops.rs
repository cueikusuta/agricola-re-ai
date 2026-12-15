use agricola_re_ai::anytime_free_action_ops::{
    apply_crudite_field_discard, apply_crudite_on_play_buy, apply_kettle_conversion,
    apply_large_pottery_conversion, apply_large_pottery_endgame_scoring, apply_stable_yard_on_play,
    apply_stall_holder_trade, apply_stone_house_reconstruction, apply_trowel_renovation,
    apply_whisky_distiller_action, kettle_tier_spec, large_pottery_endgame_bonus_vp,
    stall_holder_food_for_unfenced_stables, KettleOutcome, KettleTier, RenovationError,
    RenovationHouseMaterial, StableYardError, StallHolderError, StallHolderOutcome,
    WhiskyDistillerOutcome,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn b032_kettle_discrete_tiers() {
    assert_eq!(kettle_tier_spec(KettleTier::OneGrain), (1, 3, 0));
    assert_eq!(kettle_tier_spec(KettleTier::ThreeGrain), (3, 4, 1));
    assert_eq!(kettle_tier_spec(KettleTier::FiveGrain), (5, 5, 2));

    let mut supply = Supply::default();
    supply.set(Good::Grain, 4);
    assert!(apply_kettle_conversion(&mut supply, KettleTier::FiveGrain).is_err());
    assert_eq!(supply.get(Good::Grain), 4);

    let out = apply_kettle_conversion(&mut supply, KettleTier::ThreeGrain).expect("tier 3");
    assert_eq!(
        out,
        KettleOutcome {
            grain_paid: 3,
            food_gained: 4,
            bonus_points: 1,
        }
    );
    assert_eq!(supply.get(Good::Grain), 1);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn c050_stable_yard_prereq_and_unstarted_rounds() {
    let mut supply = Supply::default();
    assert_eq!(
        apply_stable_yard_on_play(&mut supply, 10, 2, 3),
        Err(StableYardError::PrerequisiteNotMet {
            stables: 2,
            pastures: 3,
        })
    );
    assert_eq!(
        apply_stable_yard_on_play(&mut supply, 15, 3, 3),
        Err(StableYardError::InvalidRound { round: 15 })
    );

    let gained = apply_stable_yard_on_play(&mut supply, 10, 3, 3).expect("valid");
    assert_eq!(gained, 4);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn c057_crudite_on_play_buy_and_field_stack_discard() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 3);
    apply_crudite_on_play_buy(&mut supply).expect("buy veg");
    assert_eq!(supply.get(Good::Food), 0);
    assert_eq!(supply.get(Good::Vegetable), 1);

    let mut single_stack = 1;
    assert!(apply_crudite_field_discard(&mut supply, &mut single_stack).is_err());
    assert_eq!(single_stack, 1);

    let mut double_stack = 2;
    let food = apply_crudite_field_discard(&mut supply, &mut double_stack).expect("discard top");
    assert_eq!(food, 4);
    assert_eq!(double_stack, 1);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn c101_stall_holder_once_per_round_by_unfenced_stables() {
    assert_eq!(stall_holder_food_for_unfenced_stables(0), 1);
    assert_eq!(stall_holder_food_for_unfenced_stables(2), 3);
    assert_eq!(stall_holder_food_for_unfenced_stables(4), 5);
    assert_eq!(stall_holder_food_for_unfenced_stables(6), 5);

    let mut supply = Supply::default();
    supply.set(Good::Grain, 2);
    assert_eq!(
        apply_stall_holder_trade(&mut supply, 3, true),
        Err(StallHolderError::AlreadyUsedThisRound)
    );

    let out = apply_stall_holder_trade(&mut supply, 3, false).expect("trade");
    assert_eq!(
        out,
        StallHolderOutcome {
            grain_paid: 2,
            food_gained: 4,
            bonus_points: 1,
        }
    );
    assert_eq!(supply.get(Good::Grain), 0);
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn d013_trowel_direct_wood_and_clay_to_stone_renovation() {
    let mut wood_supply = Supply::default();
    wood_supply.set(Good::Stone, 3);
    wood_supply.set(Good::Reed, 2);
    wood_supply.set(Good::Food, 3);
    // Needs 3 reed (1 per room) from Wood; fails atomically without spending stone.
    assert_eq!(
        apply_trowel_renovation(&mut wood_supply, RenovationHouseMaterial::Wood, 3),
        Err(RenovationError::InsufficientResource {
            good: Good::Reed,
            required: 3,
            available: 2,
        })
    );
    assert_eq!(wood_supply.get(Good::Stone), 3);

    wood_supply.set(Good::Reed, 3);
    assert_eq!(
        apply_trowel_renovation(&mut wood_supply, RenovationHouseMaterial::Wood, 3),
        Ok(RenovationHouseMaterial::Stone)
    );
    assert_eq!(wood_supply.get(Good::Stone), 0);
    assert_eq!(wood_supply.get(Good::Reed), 0);
    assert_eq!(wood_supply.get(Good::Food), 0);

    // From Clay: only rooms stone, 0 reed required.
    let mut clay_supply = Supply::default();
    clay_supply.set(Good::Stone, 4);
    assert_eq!(
        apply_trowel_renovation(&mut clay_supply, RenovationHouseMaterial::Clay, 4),
        Ok(RenovationHouseMaterial::Stone)
    );
    assert_eq!(clay_supply.get(Good::Stone), 0);
}

#[test]
fn d060_large_pottery_anytime_conversion_and_endgame_scoring() {
    assert_eq!(large_pottery_endgame_bonus_vp(2), None);
    assert_eq!(large_pottery_endgame_bonus_vp(3), Some(1));
    assert_eq!(large_pottery_endgame_bonus_vp(5), Some(2));
    assert_eq!(large_pottery_endgame_bonus_vp(6), Some(3));
    assert_eq!(large_pottery_endgame_bonus_vp(7), Some(4));

    let mut supply = Supply::default();
    supply.set(Good::Clay, 8);
    let food = apply_large_pottery_conversion(&mut supply, 2).expect("2 clay -> 4 food");
    assert_eq!(food, 4);
    assert_eq!(supply.get(Good::Clay), 6);
    assert_eq!(supply.get(Good::Food), 4);

    let vp = apply_large_pottery_endgame_scoring(&mut supply, 6).expect("6 clay -> 3 vp");
    assert_eq!(vp, 3);
    assert_eq!(supply.get(Good::Clay), 0);
}

#[test]
fn d106_whisky_distiller_places_food_two_rounds_ahead_or_discards() {
    let mut supply = Supply::default();
    supply.set(Good::Grain, 2);

    let r10 = apply_whisky_distiller_action(&mut supply, 10).expect("round 10 -> 12");
    assert_eq!(
        r10,
        WhiskyDistillerOutcome {
            target_round: Some(12),
            food_placed: 4,
        }
    );

    let r13 = apply_whisky_distiller_action(&mut supply, 13).expect("round 13 -> discarded");
    assert_eq!(
        r13,
        WhiskyDistillerOutcome {
            target_round: None,
            food_placed: 0,
        }
    );
    assert_eq!(supply.get(Good::Grain), 0);
}

#[test]
fn e013_stone_house_reconstruction_requires_clay_house_and_normal_cost() {
    let mut supply = Supply::default();
    supply.set(Good::Stone, 3);
    supply.set(Good::Reed, 1);

    assert_eq!(
        apply_stone_house_reconstruction(&mut supply, RenovationHouseMaterial::Wood, 3),
        Err(RenovationError::InvalidSourceMaterial(
            RenovationHouseMaterial::Wood
        ))
    );
    assert_eq!(
        apply_stone_house_reconstruction(&mut supply, RenovationHouseMaterial::Clay, 3),
        Ok(RenovationHouseMaterial::Stone)
    );
    assert_eq!(supply.get(Good::Stone), 0);
    assert_eq!(supply.get(Good::Reed), 0);
}
