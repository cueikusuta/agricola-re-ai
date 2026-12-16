use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::threshold_and_cache_ops::{
    apply_a048_shaving_horse_after_wood_deposit, apply_b113_seedbed_caretaker_on_play,
    apply_e039_paintbrush_harvest, PaintbrushChoice, SeedbedCaretakerChoice, ShavingHorseOutcome,
    StorageTriggerAccumSpace, TemporaryStorageCard,
};

#[test]
fn a048_shaving_horse_optional_at_5_to_6_and_mandatory_at_7_plus() {
    let mut supply = Supply::default();
    supply.set(Good::Wood, 4);
    assert_eq!(
        apply_a048_shaving_horse_after_wood_deposit(1, true, &mut supply).unwrap(),
        ShavingHorseOutcome::NotTriggered
    );

    // At 5 wood: optional can be declined.
    supply.set(Good::Wood, 5);
    assert_eq!(
        apply_a048_shaving_horse_after_wood_deposit(1, false, &mut supply).unwrap(),
        ShavingHorseOutcome::SkippedOptional
    );
    assert_eq!(supply.get(Good::Wood), 5);

    // At 6 wood: optional accepted -> -1 wood, +3 food.
    supply.set(Good::Wood, 6);
    assert_eq!(
        apply_a048_shaving_horse_after_wood_deposit(1, true, &mut supply).unwrap(),
        ShavingHorseOutcome::Converted { mandatory: false }
    );
    assert_eq!(supply.get(Good::Wood), 5);
    assert_eq!(supply.get(Good::Food), 3);

    // At 7 wood: mandatory even when accept_optional is false.
    supply.set(Good::Wood, 7);
    assert_eq!(
        apply_a048_shaving_horse_after_wood_deposit(2, false, &mut supply).unwrap(),
        ShavingHorseOutcome::Converted { mandatory: true }
    );
    assert_eq!(supply.get(Good::Wood), 6);
    assert_eq!(supply.get(Good::Food), 6);
}

#[test]
fn a081_temporary_storage_caches_goods_and_releases_on_rounds_7_11_14() {
    let mut card = TemporaryStorageCard::new();
    let mut supply = Supply::default();

    assert_eq!(
        card.on_use_accum_space(StorageTriggerAccumSpace::Clay),
        Good::Wood
    );
    assert_eq!(
        card.on_use_accum_space(StorageTriggerAccumSpace::Reed),
        Good::Clay
    );
    assert_eq!(
        card.on_use_accum_space(StorageTriggerAccumSpace::Stone),
        Good::Reed
    );

    // Non-release round does not move goods.
    assert!(card.collect_at_round_start(6, &mut supply).is_empty());
    assert_eq!(supply.get(Good::Wood), 0);

    // Round 7 releases all cached goods.
    let moved = card.collect_at_round_start(7, &mut supply);
    assert_eq!(
        moved,
        vec![(Good::Wood, 1), (Good::Clay, 1), (Good::Reed, 1)]
    );
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 1);
    assert_eq!(supply.get(Good::Reed), 1);
    assert_eq!(card.wood + card.clay + card.reed, 0);
}

#[test]
fn b113_seedbed_caretaker_buys_crop_and_grants_card_field() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 3);

    let out = apply_b113_seedbed_caretaker_on_play(
        SeedbedCaretakerChoice::BuyVegetableFor3Food,
        &mut supply,
    )
    .unwrap();
    assert_eq!(out.purchased, Some((Good::Vegetable, 1)));
    assert!(out.grants_card_field);
    assert_eq!(supply.get(Good::Food), 0);
    assert_eq!(supply.get(Good::Vegetable), 1);
}

#[test]
fn e039_paintbrush_converts_exact_1_clay_to_food_or_bonus_point() {
    let mut supply = Supply::default();
    supply.set(Good::Clay, 2);

    let food = apply_e039_paintbrush_harvest(PaintbrushChoice::Clay1ForFood2, &mut supply).unwrap();
    assert_eq!(food.clay_paid, 1);
    assert_eq!(food.food_gained, 2);
    assert_eq!(food.bonus_points_gained, 0);

    let pt = apply_e039_paintbrush_harvest(PaintbrushChoice::Clay1ForBonus1, &mut supply).unwrap();
    assert_eq!(pt.clay_paid, 1);
    assert_eq!(pt.food_gained, 0);
    assert_eq!(pt.bonus_points_gained, 1);
    assert_eq!(supply.get(Good::Clay), 0);

    // 0 clay left -> fails.
    assert!(apply_e039_paintbrush_harvest(PaintbrushChoice::Clay1ForFood2, &mut supply).is_err());
}
