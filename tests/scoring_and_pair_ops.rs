use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::scoring_and_pair_ops::{
    apply_b141_field_caretaker_on_play, apply_c133_soldier_scoring,
    apply_e132_vegetable_lover_harvest, apply_e132_vegetable_lover_scoring,
    score_c134_cattle_prince, FieldCaretakerTier,
};

#[test]
fn b141_field_caretaker_tiered_exchange_and_card_field_flag() {
    let mut supply = Supply::default();

    // 0 clay -> 1 grain, grants card field.
    let out0 =
        apply_b141_field_caretaker_on_play(Some(FieldCaretakerTier::Clay0ForGrain1), &mut supply)
            .unwrap();
    assert_eq!(out0.clay_paid, 0);
    assert_eq!(out0.grain_gained, 1);
    assert!(out0.grants_card_field);
    assert_eq!(supply.get(Good::Grain), 1);

    // 3 clay -> 3 grain fails when lacking clay, succeeds with 3 clay.
    assert!(apply_b141_field_caretaker_on_play(
        Some(FieldCaretakerTier::Clay3ForGrain3),
        &mut supply
    )
    .is_err());
    supply.set(Good::Clay, 3);
    let out3 =
        apply_b141_field_caretaker_on_play(Some(FieldCaretakerTier::Clay3ForGrain3), &mut supply)
            .unwrap();
    assert_eq!(out3.clay_paid, 3);
    assert_eq!(out3.grain_gained, 3);
    assert!(out3.grants_card_field);
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Grain), 4);
}

#[test]
fn e132_vegetable_lover_harvest_food_and_capped_end_scoring_pairs() {
    let mut supply = Supply::default();
    supply.set(Good::Grain, 4);
    supply.set(Good::Vegetable, 4);

    // Harvest: 1 grain + 1 veg -> 6 food.
    assert_eq!(
        apply_e132_vegetable_lover_harvest(true, &mut supply).unwrap(),
        6
    );
    assert_eq!(supply.get(Good::Food), 6);
    assert_eq!(supply.get(Good::Grain), 3);
    assert_eq!(supply.get(Good::Vegetable), 3);

    // End scoring: max 3 pairs -> 6 bonus points; 4 pairs rejected.
    assert!(apply_e132_vegetable_lover_scoring(4, &mut supply).is_err());
    assert_eq!(
        apply_e132_vegetable_lover_scoring(3, &mut supply).unwrap(),
        6
    );
    assert_eq!(supply.get(Good::Grain), 0);
    assert_eq!(supply.get(Good::Vegetable), 0);
}

#[test]
fn c133_soldier_scores_stone_wood_pairs_and_deducts_to_prevent_double_counting() {
    let mut scoring_pool = Supply::default();
    scoring_pool.set(Good::Stone, 3);
    scoring_pool.set(Good::Wood, 5);

    let out = apply_c133_soldier_scoring(None, &mut scoring_pool).unwrap();
    assert_eq!(out.pairs_scored, 3);
    assert_eq!(out.bonus_points, 3);
    assert_eq!(out.remaining_stone_for_other_scoring, 0);
    assert_eq!(out.remaining_wood_for_other_scoring, 2);

    // Second scoring pass on the same pool yields 0 pairs (no double-counting).
    let second = apply_c133_soldier_scoring(None, &mut scoring_pool).unwrap();
    assert_eq!(second.pairs_scored, 0);
    assert_eq!(second.bonus_points, 0);
}

#[test]
fn c134_cattle_prince_counts_every_farm_space_with_at_least_one_cattle() {
    // Example: 15 farm spaces including a house room holding 1 pet cattle and 3 pasture spaces.
    let spaces = [1, 0, 0, 2, 0, 0, 3, 0, 1, 0, 0, 0, 0, 0, 0];
    assert_eq!(score_c134_cattle_prince(&spaces), 4);
    assert_eq!(score_c134_cattle_prince(&[0, 0, 0]), 0);
}
