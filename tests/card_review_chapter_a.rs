//! Scenario tests for A-band cards that lacked Rust scenario coverage:
//! A005, A041, A051, A099, A101, A106, A117, A122.
//!
//! Expectations follow `data/bga-card-tests/<ID>.json` and the rule text in
//! `data/bga-card-base-ledger.csv`. Known spec/implementation gaps are recorded
//! as `#[ignore]` tests with the reason, not silently asserted away.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Crop, Good, Improvement, RoundCard, Space};
use harness::Scenario;

fn owner_food_after_harvest(card: Option<&str>, setup: impl Fn(&mut Scenario)) -> u32 {
    let mut s = Scenario::with_full_catalog(4);
    s.set_round(4).set_good(0, Good::Food, 10);
    setup(&mut s);
    if let Some(id) = card {
        s.place_played_card(0, id);
    }
    s.finish_round();
    s.good(0, Good::Food)
}

// ---------------------------------------------------------------------------
// A005 粘土積み場 (Clay Pit): on play gain floor(clay/2) clay; then pass left.
// ---------------------------------------------------------------------------

#[test]
fn a005_on_play_gains_half_of_clay_rounded_down() {
    // Spec A005-basic-6-clay: 6 clay -> 3 more.
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Clay, 6).give_hand_card(0, "A005");
    s.play_minor("A005").expect("A005 should play");
    assert_eq!(s.good(0, Good::Clay), 9);

    // Boundary: 1 clay -> floor(1/2) = 0.
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Clay, 1).give_hand_card(0, "A005");
    s.play_minor("A005").expect("A005 should play");
    assert_eq!(s.good(0, Good::Clay), 1);
}

// Implementation gap (not fixed here): spec and ledger say A005 is passed to the
// left neighbour's hand, but `src/cards/presets.rs` uses `PostPlayDestination::PlayedArea`.
#[test]
#[ignore = "A005 engine keeps the card in PlayedArea; spec/ledger say pass to left neighbour. See PR body."]
fn a005_passes_to_left_neighbour_after_play() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Clay, 6).give_hand_card(0, "A005");
    s.play_minor("A005").expect("A005 should play");
    assert!(!s.player(0).played_cards.iter().any(|id| id == "A005"));
    assert!(s.hand(1).iter().any(|id| id == "A005"));
}

// ---------------------------------------------------------------------------
// A041 キッチンスライサー (Kitchen Slicer): upgrading a fireplace to a cooking hearth
// gives wood 2 + vegetable 1 (every use, not retroactive).
// ---------------------------------------------------------------------------

#[test]
fn a041_upgrading_fireplace_to_hearth_gives_wood_and_vegetable() {
    // Spec A041-normal.
    let mut s = Scenario::with_full_catalog(4);
    s.reveal_round_card(RoundCard::MajorImprovement)
        .add_major(0, Improvement::Fireplace2)
        .place_played_card(0, "A041");
    let wood = s.good(0, Good::Wood);
    let veg = s.good(0, Good::Vegetable);
    s.must_apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Hearth4,
            instant_bake: 0,
        },
    );
    assert_eq!(s.good(0, Good::Wood), wood + 2);
    assert_eq!(s.good(0, Good::Vegetable), veg + 1);
}

#[test]
fn a041_buying_hearth_without_fireplace_does_not_trigger() {
    // Spec A041-not-triggered: no upgrade, so no bonus.
    let mut s = Scenario::with_full_catalog(4);
    s.reveal_round_card(RoundCard::MajorImprovement)
        .set_good(0, Good::Clay, 4)
        .place_played_card(0, "A041");
    let wood = s.good(0, Good::Wood);
    let veg = s.good(0, Good::Vegetable);
    s.must_apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Hearth4,
            instant_bake: 0,
        },
    );
    assert_eq!(s.good(0, Good::Wood), wood);
    assert_eq!(s.good(0, Good::Vegetable), veg);
}

// ---------------------------------------------------------------------------
// A051 流し網船 (Drift Net Boat): owner's use of Fishing gives 2 extra food.
// ---------------------------------------------------------------------------

#[test]
fn a051_fishing_grants_two_extra_food() {
    // Spec A051-normal.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A051").set_good(0, Good::Food, 0);
    let accum = *s.game.public.accumulations.get(&Space::Fishing).unwrap();
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.good(0, Good::Food), accum + 2);
}

#[test]
fn a051_forest_does_not_trigger() {
    // Spec A051-not-triggered.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A051").set_good(0, Good::Food, 0);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(0, Good::Food), 0);
}

// ---------------------------------------------------------------------------
// A099 放牧人 (Herdsman): 2 bonus points per pasture of at least 3 farmyard spaces.
// ---------------------------------------------------------------------------

#[test]
fn a099_two_points_per_pasture_with_three_or_more_cells() {
    // Spec A099-normal, using two large pastures (4 and 3 cells) -> 4 points.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A099");
    s.add_pasture(0, 0, vec![0, 1, 5, 6], None, 0)
        .add_pasture(0, 1, vec![10, 11, 12], None, 0);
    assert_eq!(s.score(0).categories["card_bonus"], 4);
}

#[test]
fn a099_small_pasture_scores_nothing() {
    // Spec A099-not-triggered: one 2-cell pasture.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A099");
    s.add_pasture(0, 0, vec![0, 5], None, 0);
    assert_eq!(s.score(0).categories["card_bonus"], 0);
}

#[test]
fn a099_three_cell_pasture_is_boundary_for_two_points() {
    // Spec A099-boundary.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A099");
    s.add_pasture(0, 0, vec![0, 5, 10], None, 0);
    assert_eq!(s.score(0).categories["card_bonus"], 2);
}

#[test]
fn a099_mixed_four_and_two_cell_pastures_score_only_the_large_one() {
    // Rule text: only pastures with >= 3 spaces count. The spec's A099-normal
    // case lists pastures covering [4, 2] and expects 4, which the rule text does
    // not support (only one pasture qualifies -> 2). Asserting the rule text here;
    // the spec expectation mismatch is recorded in the PR body.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A099");
    s.add_pasture(0, 0, vec![0, 1, 5, 6], None, 0)
        .add_pasture(0, 1, vec![10, 11], None, 0);
    assert_eq!(s.score(0).categories["card_bonus"], 2);
}

// ---------------------------------------------------------------------------
// A101 調理器具商 (Cookery Outfitter): 1 bonus point per cooking improvement
// (Fireplace / Cooking Hearth). Ovens do not count.
// ---------------------------------------------------------------------------

#[test]
fn a101_one_point_per_cooking_improvement_only() {
    // Spec A101-normal: 1 cooking + 1 oven -> 1.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A101")
        .add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::ClayOven);
    assert_eq!(s.score(0).categories["card_bonus"], 1);
}

#[test]
fn a101_ovens_only_score_nothing() {
    // Spec A101-not-triggered: 0 cooking + 2 ovens -> 0.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A101")
        .add_major(0, Improvement::ClayOven)
        .add_major(0, Improvement::StoneOven);
    assert_eq!(s.score(0).categories["card_bonus"], 0);
}

#[test]
fn a101_two_cooking_improvements_score_two() {
    // Spec A101-boundary: 2 cooking -> 2.
    let mut s = Scenario::with_full_catalog(4);
    s.place_played_card(0, "A101")
        .add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4);
    assert_eq!(s.score(0).categories["card_bonus"], 2);
}

// ---------------------------------------------------------------------------
// A106 液肥散布人 (Liquid Manure Spreader): in the harvest field phase, gain food
// for the last grain (2) or vegetable (1) taken from a field.
// ---------------------------------------------------------------------------

#[test]
fn a106_last_grain_gives_two_food() {
    // Spec A106-normal.
    let setup = |s: &mut Scenario| {
        s.set_field(0, 2, Some((Crop::Grain, 1)));
    };
    let with = owner_food_after_harvest(Some("A106"), setup);
    let without = owner_food_after_harvest(None, setup);
    assert_eq!(with - without, 2);
}

#[test]
fn a106_last_vegetable_gives_one_food() {
    // Spec A106-vegetable.
    let setup = |s: &mut Scenario| {
        s.set_field(0, 2, Some((Crop::Vegetable, 1)));
    };
    let with = owner_food_after_harvest(Some("A106"), setup);
    let without = owner_food_after_harvest(None, setup);
    assert_eq!(with - without, 1);
}

#[test]
fn a106_grain_not_yet_last_gives_nothing() {
    // Spec A106-not-triggered: 2 grain, one left after the harvest.
    let setup = |s: &mut Scenario| {
        s.set_field(0, 2, Some((Crop::Grain, 2)));
    };
    let with = owner_food_after_harvest(Some("A106"), setup);
    let without = owner_food_after_harvest(None, setup);
    assert_eq!(with - without, 0);
}

// ---------------------------------------------------------------------------
// A117 木材調達人 (Wood Procurer): on play, 1 wood per improvement in front of you.
// ---------------------------------------------------------------------------

#[test]
fn a117_on_play_wood_per_improvement() {
    // Spec A117-normal: 3 improvements -> 3 wood.
    let mut s = Scenario::with_full_catalog(4);
    s.add_major(0, Improvement::Well)
        .add_major(0, Improvement::Joinery)
        .add_played_minors(0, 1, &[])
        .give_hand_card(0, "A117");
    let wood = s.good(0, Good::Wood);
    s.play_occupation("A117").expect("A117 should play");
    assert_eq!(s.good(0, Good::Wood), wood + 3);
}

#[test]
fn a117_zero_improvements_gives_no_wood() {
    // Spec A117-zero.
    let mut s = Scenario::with_full_catalog(4);
    s.give_hand_card(0, "A117");
    let wood = s.good(0, Good::Wood);
    s.play_occupation("A117").expect("A117 should play");
    assert_eq!(s.good(0, Good::Wood), wood);
}

// ---------------------------------------------------------------------------
// A122 鍋パン作り (Pot Baker): owner's use of Grain Utilization gives clay 2 + wood 1.
// ---------------------------------------------------------------------------

#[test]
fn a122_grain_utilization_gives_clay_and_wood() {
    // Spec A122-normal.
    let mut s = Scenario::with_full_catalog(4);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .add_major(0, Improvement::Fireplace2)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "A122");
    let clay = s.good(0, Good::Clay);
    let wood = s.good(0, Good::Wood);
    s.must_apply(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    );
    assert_eq!(s.good(0, Good::Clay), clay + 2);
    assert_eq!(s.good(0, Good::Wood), wood + 1);
}

#[test]
fn a122_other_space_does_not_trigger() {
    // Spec A122-not-triggered: Forest.
    let mut s = Scenario::with_full_catalog(4);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .place_played_card(0, "A122");
    let clay = s.good(0, Good::Clay);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(0, Good::Clay), clay);
}
