use agricola_re_ai::e_action_and_build_ops::{
    apply_fence_master_round_start, apply_saddler_after_major_build, apply_stone_axe_on_wood_accum,
    apply_vegetable_vendor, FenceMasterChoice, VegetableVendorOutcome, VegetableVendorSpace,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn e075_stone_axe_trades_one_stone_for_three_wood_on_wood_accum() {
    let mut supply = Supply::default();
    supply.set(Good::Stone, 1);

    assert_eq!(
        apply_stone_axe_on_wood_accum(&mut supply, false, true).expect("not wood accum"),
        0
    );
    assert_eq!(
        apply_stone_axe_on_wood_accum(&mut supply, true, false).expect("skip trade"),
        0
    );
    assert_eq!(supply.get(Good::Stone), 1);

    assert_eq!(
        apply_stone_axe_on_wood_accum(&mut supply, true, true).expect("trade stone for wood"),
        3
    );
    assert_eq!(supply.get(Good::Stone), 0);
    assert_eq!(supply.get(Good::Wood), 3);

    assert!(apply_stone_axe_on_wood_accum(&mut supply, true, true).is_err());
}

#[test]
fn e088_fence_master_builds_three_or_four_fences_only_in_stone_house() {
    let mut supply = Supply::default();
    supply.set(Good::Wood, 5);

    assert_eq!(
        apply_fence_master_round_start(
            &mut supply,
            false,
            Some(FenceMasterChoice::Pay2WoodBuild3Fences),
        )
        .expect("non-stone house ignored"),
        0
    );
    assert_eq!(supply.get(Good::Wood), 5);

    assert_eq!(
        apply_fence_master_round_start(
            &mut supply,
            true,
            Some(FenceMasterChoice::Pay2WoodBuild3Fences),
        )
        .expect("build 3 fences"),
        3
    );
    assert_eq!(supply.get(Good::Wood), 3);

    assert_eq!(
        apply_fence_master_round_start(
            &mut supply,
            true,
            Some(FenceMasterChoice::Pay3WoodBuild4Fences),
        )
        .expect("build 4 fences"),
        4
    );
    assert_eq!(supply.get(Good::Wood), 0);

    assert!(apply_fence_master_round_start(
        &mut supply,
        true,
        Some(FenceMasterChoice::Pay2WoodBuild3Fences),
    )
    .is_err());
}

#[test]
fn e128_saddler_pays_one_food_to_plow_one_field_after_major_build() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 1);

    assert_eq!(
        apply_saddler_after_major_build(&mut supply, false, true).expect("no major built"),
        0
    );
    assert_eq!(
        apply_saddler_after_major_build(&mut supply, true, false).expect("skip plow"),
        0
    );
    assert_eq!(
        apply_saddler_after_major_build(&mut supply, true, true).expect("plow field"),
        1
    );
    assert_eq!(supply.get(Good::Food), 0);

    assert!(apply_saddler_after_major_build(&mut supply, true, true).is_err());
}

#[test]
fn e141_vegetable_vendor_triggers_on_major_improvement_and_vegetable_seeds() {
    let mut supply = Supply::default();

    assert_eq!(
        apply_vegetable_vendor(&mut supply, VegetableVendorSpace::MajorImprovement, false),
        VegetableVendorOutcome {
            vegetable_gained: 1,
            improvement_action_granted: false,
        }
    );
    assert_eq!(supply.get(Good::Vegetable), 1);

    assert_eq!(
        apply_vegetable_vendor(&mut supply, VegetableVendorSpace::VegetableSeeds, true),
        VegetableVendorOutcome {
            vegetable_gained: 0,
            improvement_action_granted: true,
        }
    );

    assert_eq!(
        apply_vegetable_vendor(&mut supply, VegetableVendorSpace::Other, false),
        VegetableVendorOutcome::default()
    );
}

#[test]
fn e141_vegetable_vendor_owner_may_decline_the_vegetable_seeds_grant() {
    let mut supply = Supply::default();

    assert_eq!(
        apply_vegetable_vendor(&mut supply, VegetableVendorSpace::VegetableSeeds, false),
        VegetableVendorOutcome {
            vegetable_gained: 0,
            improvement_action_granted: false,
        }
    );
    assert_eq!(supply.get(Good::Vegetable), 0);
}
