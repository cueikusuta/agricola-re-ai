//! Scenario tests for B-band cards that lacked Rust scenario coverage: B064.
//!
//! Expectations follow `data/bga-card-tests/<ID>.json` and the rule text in
//! `data/bga-card-base-ledger.csv`.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Improvement, RoundCard, Space};
use harness::Scenario;

/// Owner bakes one grain on a Fireplace during Grain Utilization. Returns the
/// owner's food afterwards.
fn food_after_grain_utilization_bake(card: bool, fishing_occupied: bool) -> u32 {
    let mut s = Scenario::with_full_catalog(4);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .add_major(0, Improvement::Fireplace2)
        .set_good(0, Good::Grain, 1)
        .set_good(0, Good::Food, 0);
    if card {
        s.place_played_card(0, "B064");
    }
    if fishing_occupied {
        s.game.public.used.insert(Space::Fishing);
    }
    s.must_apply(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    );
    s.good(0, Good::Food)
}

// ---------------------------------------------------------------------------
// B064 水車の輪 (Water Wheel Wheel): when the owner uses Grain Utilization while
// Fishing is occupied, gain 2 food.
// ---------------------------------------------------------------------------

#[test]
fn b064_normal_gains_two_food_when_fishing_occupied() {
    // Spec B064-normal: baseline bake is the same with or without the card.
    let baseline = food_after_grain_utilization_bake(false, true);
    let with_card = food_after_grain_utilization_bake(true, true);
    assert_eq!(with_card - baseline, 2);
}

#[test]
fn b064_no_bonus_when_fishing_is_free() {
    // Spec B064-fishing-free: Fishing unoccupied -> no bonus.
    let baseline = food_after_grain_utilization_bake(false, false);
    let with_card = food_after_grain_utilization_bake(true, false);
    assert_eq!(with_card, baseline);
}

#[test]
fn b064_not_triggered_by_other_spaces() {
    // Spec B064-not-triggered: Grain Seeds with Fishing occupied gives no food.
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Food, 0).set_good(0, Good::Grain, 0);
    s.place_played_card(0, "B064");
    s.game.public.used.insert(Space::Fishing);
    s.must_apply(Space::GrainSeeds, Detail::None);
    assert_eq!(s.good(0, Good::Food), 0);
    assert_eq!(s.good(0, Good::Grain), 1);
}
