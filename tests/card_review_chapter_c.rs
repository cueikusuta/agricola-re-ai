//! Scenario tests for C-band cards that lacked Rust scenario coverage: C008.
//!
//! Expectations follow `data/bga-card-tests/<ID>.json` and the rule text in
//! `data/bga-card-base-ledger.csv`.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Crop, Improvement, Space, Tile};
use harness::Scenario;

fn field_is(tile: &Tile, crop: Option<Crop>, remaining: u8) -> bool {
    matches!(tile, Tile::Field { crop: c, remaining: r } if *c == crop && *r == remaining)
}

// ---------------------------------------------------------------------------
// C008 植物性肥料 (Vegetable Fertilizer): when played, add one good to each
// field that holds exactly one good; then pass the card to the left neighbour.
// ---------------------------------------------------------------------------

#[test]
fn c008_normal_adds_one_good_to_single_good_fields_and_passes_left() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_field(0, 1, Some((Crop::Grain, 1)))
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, None)
        .set_field(0, 4, Some((Crop::Grain, 2)))
        .give_hand_card(0, "C008")
        .add_major(0, Improvement::Fireplace2);

    s.must_apply(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "C008".into(),
        },
    );

    // Fields holding exactly one good each gain one more.
    assert!(field_is(&s.player(0).farm[1].tile, Some(Crop::Grain), 2));
    assert!(field_is(
        &s.player(0).farm[2].tile,
        Some(Crop::Vegetable),
        2
    ));
    // Empty field and field with two goods are untouched.
    assert!(field_is(&s.player(0).farm[3].tile, None, 0));
    assert!(field_is(&s.player(0).farm[4].tile, Some(Crop::Grain), 2));

    // Passed to the left neighbour (seat 3 in a 4-player game).
    assert!(!s.player(0).played_cards.iter().any(|c| c == "C008"));
    assert!(s.hand(3).iter().any(|c| c == "C008"));
}

#[test]
fn c008_zero_fields_with_single_good_changes_nothing() {
    // Spec C008-zero: no field holds exactly one good -> no change.
    let mut s = Scenario::with_full_catalog(4);
    s.set_field(0, 1, Some((Crop::Grain, 3)))
        .set_field(0, 2, None)
        .give_hand_card(0, "C008")
        .add_major(0, Improvement::Fireplace2);

    s.must_apply(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "C008".into(),
        },
    );

    assert!(field_is(&s.player(0).farm[1].tile, Some(Crop::Grain), 3));
    assert!(field_is(&s.player(0).farm[2].tile, None, 0));
    assert!(s.hand(3).iter().any(|c| c == "C008"));
}
