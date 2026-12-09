//! A031 担保 (Debt Security) scenario tests.
//!
//! Spec: `data/bga-card-specs/A031.json` (bga_checked; end_scoring;
//! eligibility 2/3/4 = yes).
//! Contract: `data/bga-card-tests/A031.json` (A031-normal / A031-capped).
//! Source page: https://agricola.cloudfree.jp/?p=3394
//!
//! Printed effect (own words, verified against the source page): at end-game
//! scoring, the owner gains 1 bonus point for each major improvement they own,
//! but the bonus is capped at the number of unused farmyard spaces on their
//! board. Cost 2 food, no prerequisite, 0 printed points, minor improvement.
//!
//! Coverage (boundary-focused):
//! - normal: major improvements are fewer than unused farmyard spaces -> bonus
//!   equals the major improvement count (not capped)
//! - capped: major improvements exceed unused farmyard spaces -> bonus is
//!   capped at the unused farmyard space count
//! - equal boundary: major improvements == unused farmyard spaces -> bonus
//!   equals that shared count
//! - zero major improvements -> 0 bonus even when unused spaces exist
//! - zero unused farmyard spaces (fully used board) -> 0 bonus even when
//!   major improvements exist
//! - minor improvements in the played area do not count as major improvements
//! - unused-space definition: only empty cells with no stable count as unused;
//!   rooms, fields, fenced pastures, and an unfenced stable are all used spaces
//! - end-to-end play: paying the 2-food cost through a real engine action
//!   places the card and the end-game score includes the capped bonus
//! - cost boundary: 1 food is not enough to pay the 2-food cost

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Improvement, Space, Tile};

/// Starter farm has rooms at indices 0 and 5 (13 empty cells total).
/// Fill empty cells (other than the first `keep_unused` empty cells) with
/// fields so that exactly `keep_unused` empty, stable-free spaces remain.
fn set_unused_spaces(s: &mut Scenario, player: usize, keep_unused: usize) {
    let farm_len = s.game.public.players[player].farm.len();
    let mut empty_seen = 0usize;
    for i in 0..farm_len {
        let cell = &s.game.public.players[player].farm[i];
        let is_empty = matches!(cell.tile, Tile::Empty) && !cell.stable;
        if !is_empty {
            continue;
        }
        if empty_seen < keep_unused {
            empty_seen += 1;
        } else {
            s.game.public.players[player].farm[i].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    let actual = s.game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Empty) && !cell.stable)
        .count();
    assert_eq!(
        actual, keep_unused,
        "setup must leave exactly {keep_unused} unused farmyard spaces"
    );
}

/// A031-normal / A031-capped / equal boundary: bonus is per major improvement,
/// capped by unused farmyard spaces (min(major improvements, unused spaces)).
#[test]
fn a031_bonus_per_major_improvement_capped_by_unused_spaces() {
    // Normal: 3 major improvements, 5 unused spaces -> bonus 3 (not capped).
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::ClayOven);
    s.add_major(0, Improvement::Well);
    set_unused_spaces(&mut s, 0, 5);
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&3));

    // Capped: 5 major improvements, 2 unused spaces -> bonus 2.
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::Hearth4);
    s.add_major(0, Improvement::ClayOven);
    s.add_major(0, Improvement::StoneOven);
    s.add_major(0, Improvement::Well);
    set_unused_spaces(&mut s, 0, 2);
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&2));

    // Equal boundary: 3 major improvements, 3 unused spaces -> bonus 3.
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::ClayOven);
    s.add_major(0, Improvement::Well);
    set_unused_spaces(&mut s, 0, 3);
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&3));
}

/// Boundary: with no major improvements the bonus is 0 (unused spaces do not
/// score by themselves). With no unused farmyard spaces the bonus is 0 even if
/// major improvements are owned. Minor improvements in the played area are not
/// major improvements and do not count toward this bonus.
#[test]
fn a031_zero_major_improvements_or_zero_unused_spaces_scores_zero() {
    // No major improvements, plenty of unused spaces -> 0.
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    set_unused_spaces(&mut s, 0, 13); // all default empty cells remain unused
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&0));

    // Major improvements present, but no unused farmyard spaces -> 0.
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::Well);
    set_unused_spaces(&mut s, 0, 0);
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&0));

    // Minor improvements in the played area are not major improvements and do
    // not count toward this bonus.
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.place_played_card(0, "A062"); // another minor improvement, not a major
    set_unused_spaces(&mut s, 0, 10);
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&0));
}

/// Boundary definition of "unused farmyard space": only empty cells with no
/// stable count. Rooms, fields, fenced pastures, and unfenced stables all make
/// a farmyard space used, so they reduce the cap.
#[test]
fn a031_unused_spaces_exclude_rooms_fields_pastures_and_stables() {
    let mut s = Scenario::with_full_catalog(2);
    s.place_played_card(0, "A031");
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::Hearth4);
    s.add_major(0, Improvement::Well);

    // Start from default: rooms at 0,5 (used), rest empty (13 unused).
    // Make cell 1 a field (used).
    s.set_field(0, 1, None);
    // Make cells 2,7 a fenced pasture (used).
    s.add_pasture(0, 1, vec![2, 7], None, 0);
    // Make cell 3 an unfenced stable on an empty cell (used by the stable).
    s.set_stable(0, 3);
    // Leave cell 4 and cell 6 as empty with no stable (unused).
    // Turn all other empty-no-stable cells into fields so only 4 and 6 remain.
    let farm_len = s.game.public.players[0].farm.len();
    for i in 0..farm_len {
        let cell = &s.game.public.players[0].farm[i];
        let is_empty_no_stable = matches!(cell.tile, Tile::Empty) && !cell.stable;
        if is_empty_no_stable && i != 4 && i != 6 {
            s.game.public.players[0].farm[i].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    let unused = s.game.public.players[0]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Empty) && !cell.stable)
        .count();
    assert_eq!(unused, 2, "only cells 4 and 6 should remain unused");

    // 3 major improvements but only 2 unused spaces -> capped to 2.
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&2));
}

/// End-to-end: playing A031 through a real Major Improvement action pays the
/// 2-food cost, places the card in the played area, and the end-game score
/// includes the bonus (major improvements capped by unused farmyard spaces).
#[test]
fn a031_play_via_engine_action_costs_food_and_scores_bonus() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_good(0, Good::Food, 2);
    s.add_major(0, Improvement::Fireplace2);
    s.add_major(0, Improvement::Well);
    s.give_hand_card(0, "A031");

    s.must_apply(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "A031".into(),
        },
    );

    let p = s.player(0);
    assert_eq!(p.supply.food, 0, "2 food cost must be paid");
    assert_eq!(p.card_points, 0, "A031 has no printed points");
    assert!(
        p.played_cards.iter().any(|id| id == "A031"),
        "A031 must be in the played area after play"
    );

    // 2 major improvements, 13 unused farmyard spaces (default farm) -> bonus 2.
    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&2));
}

/// Cost boundary: A031 costs 2 food, so 1 food is not enough and the card is
/// not played.
#[test]
fn a031_requires_two_food_cost() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_good(0, Good::Food, 1);
    s.give_hand_card(0, "A031");

    let err = s
        .apply(
            Space::MajorImprovement,
            Detail::PlayMinor {
                card_id: "A031".into(),
            },
        )
        .expect_err("1 food must not be enough to pay the 2-food cost");
    let _ = err;
    assert!(
        !s.player(0).played_cards.iter().any(|id| id == "A031"),
        "card must not be played when cost cannot be paid"
    );
    assert_eq!(
        s.good(0, Good::Food),
        1,
        "food must not be spent on failed play"
    );
}
