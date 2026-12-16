use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::multiplayer_and_pass_ops::{
    apply_marine_carpenter_trade, evaluate_craft_instructor, left_neighbor,
    marine_carpenter_can_trigger, resolve_gardening_knife, CraftInstructorGrant,
    CraftMajorImprovement, DisputeHandlerClaim, DisputeHandlerPool, GardeningKnifeOutcome,
    MarineAccumSpace,
};

#[test]
fn a007_gardening_knife_grants_field_rewards_and_passes_left() {
    assert_eq!(left_neighbor(0, 4), 1);
    assert_eq!(left_neighbor(3, 4), 0);

    let mut supply = Supply::default();
    let outcome = resolve_gardening_knife(&mut supply, 2, 4, 3, 2);
    assert_eq!(
        outcome,
        GardeningKnifeOutcome {
            food_gained: 3,
            grain_gained: 2,
            passed_to_player: 3,
        }
    );
    assert_eq!(supply.get(Good::Food), 3);
    assert_eq!(supply.get(Good::Grain), 2);
}

#[test]
fn a131_craft_instructor_grants_up_to_two_free_occupations_on_workshops() {
    assert_eq!(
        evaluate_craft_instructor(CraftMajorImprovement::Joinery, 5),
        CraftInstructorGrant {
            free_occupations_allowed: 2,
        }
    );
    assert_eq!(
        evaluate_craft_instructor(CraftMajorImprovement::Pottery, 1),
        CraftInstructorGrant {
            free_occupations_allowed: 1,
        }
    );
    assert_eq!(
        evaluate_craft_instructor(CraftMajorImprovement::BasketmakersWorkshop, 0),
        CraftInstructorGrant {
            free_occupations_allowed: 0,
        }
    );
    assert_eq!(
        evaluate_craft_instructor(CraftMajorImprovement::Other, 4),
        CraftInstructorGrant {
            free_occupations_allowed: 0,
        }
    );
}

#[test]
fn a144_dispute_handler_is_non_retroactive_and_claims_once_per_milestone() {
    let mut pool = DisputeHandlerPool::new();
    let mut p0 = Supply::default();
    let mut p1 = Supply::default();

    // Already at 3 pastures / 5 fields before card effect -> non-retroactive, no claim.
    assert_eq!(
        pool.check_and_claim(&mut p0, 3, 4, 5, 6),
        DisputeHandlerClaim {
            reed_claimed: 0,
            clay_claimed: 0,
        }
    );
    assert_eq!(pool.reed_remaining, 3);
    assert_eq!(pool.clay_remaining, 4);

    // Crossing 2 -> 3 pastures claims 3 reed once.
    assert_eq!(
        pool.check_and_claim(&mut p0, 2, 3, 2, 3),
        DisputeHandlerClaim {
            reed_claimed: 3,
            clay_claimed: 0,
        }
    );
    assert_eq!(p0.get(Good::Reed), 3);
    assert_eq!(pool.reed_remaining, 0);

    // Second player crossing 2 -> 3 pastures gets nothing, but crossing 4 -> 5 fields claims 4 clay.
    assert_eq!(
        pool.check_and_claim(&mut p1, 2, 3, 4, 5),
        DisputeHandlerClaim {
            reed_claimed: 0,
            clay_claimed: 4,
        }
    );
    assert_eq!(p1.get(Good::Reed), 0);
    assert_eq!(p1.get(Good::Clay), 4);
    assert_eq!(pool.clay_remaining, 0);
}

#[test]
fn a159_marine_carpenter_trades_wood_to_other_player_for_food() {
    let mut owner = Supply::default();
    let mut other = Supply::default();
    owner.set(Good::Wood, 2);

    assert!(!marine_carpenter_can_trigger(
        0,
        0,
        MarineAccumSpace::Fishing,
        &owner
    ));
    assert!(marine_carpenter_can_trigger(
        0,
        1,
        MarineAccumSpace::Fishing,
        &owner
    ));
    assert!(marine_carpenter_can_trigger(
        0,
        2,
        MarineAccumSpace::ReedBank,
        &owner
    ));
    assert!(!marine_carpenter_can_trigger(
        0,
        1,
        MarineAccumSpace::Other,
        &owner
    ));

    assert_eq!(
        apply_marine_carpenter_trade(
            0,
            1,
            MarineAccumSpace::Fishing,
            &mut owner,
            &mut other,
            true
        )
        .expect("fishing trade should succeed"),
        2
    );
    assert_eq!(owner.get(Good::Wood), 1);
    assert_eq!(owner.get(Good::Food), 2);
    assert_eq!(other.get(Good::Wood), 1);

    assert_eq!(
        apply_marine_carpenter_trade(
            0,
            1,
            MarineAccumSpace::ReedBank,
            &mut owner,
            &mut other,
            true
        )
        .expect("reed bank trade should succeed"),
        3
    );
    assert_eq!(owner.get(Good::Wood), 0);
    assert_eq!(owner.get(Good::Food), 5);
    assert_eq!(other.get(Good::Wood), 2);

    assert!(apply_marine_carpenter_trade(
        0,
        1,
        MarineAccumSpace::Fishing,
        &mut owner,
        &mut other,
        true
    )
    .is_err());
}
