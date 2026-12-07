//! Scenario tests for E-band cards that lacked Rust scenario coverage:
//! E007, E008, E034, E035, E107, E111, E113, E117, E118.
//!
//! Expectations follow `data/bga-card-tests/<ID>.json` and the rule text in
//! `data/bga-card-base-ledger.csv`. E111 follows the implemented engine
//! behaviour; its spec is `needs_resolution` (see PR body).

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Crop, Good, Improvement, RoundCard, Space, Tile};
use harness::Scenario;

/// Runs `setup`, optionally places `card`, then plays `rounds` (each finished
/// with the owner's default placements). Returns the owner's final amount of
/// `good`. Callers compare with/without the card to cancel out side effects.
fn owner_good_over_rounds(
    card: Option<&str>,
    rounds: &[u8],
    good: Good,
    setup: impl Fn(&mut Scenario),
) -> u32 {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Food, 30);
    setup(&mut s);
    if let Some(id) = card {
        s.place_played_card(0, id);
    }
    for r in rounds {
        s.set_round(*r);
        s.finish_round();
    }
    s.good(0, good)
}

fn count_fields(s: &mut Scenario, n: usize) {
    for cell in [1usize, 2, 3, 4, 6, 7, 8].iter().take(n) {
        s.set_field(0, *cell, None);
    }
}

// ---------------------------------------------------------------------------
// E007 ライ麦パン (Rye Bread): cost 1 grain, immediately gain 4 food, then pass
// the card to the left neighbour.
// ---------------------------------------------------------------------------

#[test]
fn e007_normal_gains_four_food_and_passes_left() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Grain, 1)
        .set_good(0, Good::Food, 0)
        .give_hand_card(0, "E007")
        .add_major(0, Improvement::Fireplace2);

    s.must_apply(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "E007".into(),
        },
    );

    assert_eq!(s.good(0, Good::Food), 4);
    assert_eq!(s.good(0, Good::Grain), 0);
    assert!(!s.player(0).played_cards.iter().any(|c| c == "E007"));
    assert!(s.hand(3).iter().any(|c| c == "E007"));
}

#[test]
fn e007_precondition_failure_without_grain() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Grain, 0)
        .give_hand_card(0, "E007")
        .add_major(0, Improvement::Fireplace2);
    let res = s.apply_with_decisions(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "E007".into(),
        },
    );
    assert!(res.is_err());
    assert!(s.hand(0).iter().any(|c| c == "E007"));
}

// ---------------------------------------------------------------------------
// E008 農産物直売所 (Farm Produce Market): cost 2 food, immediately gain 1
// vegetable, then pass the card to the left neighbour.
// ---------------------------------------------------------------------------

#[test]
fn e008_normal_gains_one_vegetable_and_passes_left() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Food, 2)
        .set_good(0, Good::Vegetable, 0)
        .give_hand_card(0, "E008")
        .add_major(0, Improvement::Fireplace2);

    s.must_apply(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "E008".into(),
        },
    );

    assert_eq!(s.good(0, Good::Vegetable), 1);
    assert_eq!(s.good(0, Good::Food), 0);
    assert!(!s.player(0).played_cards.iter().any(|c| c == "E008"));
    assert!(s.hand(3).iter().any(|c| c == "E008"));
}

#[test]
fn e008_precondition_failure_with_one_food() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Food, 1)
        .give_hand_card(0, "E008")
        .add_major(0, Improvement::Fireplace2);
    let res = s.apply_with_decisions(
        Space::MajorImprovement,
        Detail::PlayMinor {
            card_id: "E008".into(),
        },
    );
    assert!(res.is_err());
    assert!(s.hand(0).iter().any(|c| c == "E008"));
}

// ---------------------------------------------------------------------------
// E034 Land Register: 2 points if every farmyard space is used.
// ---------------------------------------------------------------------------

#[test]
fn e034_normal_two_points_when_all_farmyard_spaces_used() {
    let mut s = Scenario::with_full_catalog(4);
    let empty: Vec<usize> = (0..s.player(0).farm.len())
        .filter(|&i| matches!(s.player(0).farm[i].tile, Tile::Empty))
        .collect();
    for i in empty {
        s.set_field(0, i, None);
    }
    s.place_played_card(0, "E034");
    assert_eq!(s.score(0).categories["card_bonus"], 2);
}

#[test]
fn e034_not_triggered_with_one_unused_space() {
    let mut s = Scenario::with_full_catalog(4);
    let empty: Vec<usize> = (0..s.player(0).farm.len())
        .filter(|&i| matches!(s.player(0).farm[i].tile, Tile::Empty))
        .collect();
    // Use every empty space except the last one.
    for i in empty.iter().take(empty.len().saturating_sub(1)) {
        s.set_field(0, *i, None);
    }
    assert!(!empty.is_empty());
    s.place_played_card(0, "E034");
    assert_eq!(s.score(0).categories["card_bonus"], 0);
}

// ---------------------------------------------------------------------------
// E035 人間不信 (Misanthropy): 2 / 3 / 5 points for exactly 4 / 3 / 2 family members.
// ---------------------------------------------------------------------------

#[test]
fn e035_four_family_members_gives_two_points() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_family(0, 4);
    s.place_played_card(0, "E035");
    assert_eq!(s.score(0).categories["card_bonus"], 2);
}

#[test]
fn e035_two_family_members_gives_five_points() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_family(0, 2);
    s.place_played_card(0, "E035");
    assert_eq!(s.score(0).categories["card_bonus"], 5);
}

#[test]
fn e035_five_family_members_gives_no_points() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_family(0, 5);
    s.place_played_card(0, "E035");
    assert_eq!(s.score(0).categories["card_bonus"], 0);
}

// ---------------------------------------------------------------------------
// E107 土地調査士 (Land Surveyor): at each harvest field phase, food by field
// count: 2 fields -> 1, 4 -> 2, 6 -> 3, 7+ -> 4 (below 2 fields: none).
// ---------------------------------------------------------------------------

/// Food at the end of a harvest with `fields` empty fields, controlled by the
/// same setup without the card.
fn food_delta_from_e107(fields: usize) -> u32 {
    let run = |card: bool| {
        let mut s = Scenario::with_full_catalog(4);
        s.set_good(0, Good::Food, 10);
        s.set_round(4);
        count_fields(&mut s, fields);
        if card {
            s.place_played_card(0, "E107");
        }
        s.finish_round();
        s.good(0, Good::Food)
    };
    run(true) - run(false)
}

#[test]
fn e107_two_fields_gives_one_food() {
    assert_eq!(food_delta_from_e107(2), 1);
}

#[test]
fn e107_four_fields_gives_two_food() {
    assert_eq!(food_delta_from_e107(4), 2);
}

#[test]
fn e107_seven_fields_gives_four_food() {
    assert_eq!(food_delta_from_e107(7), 4);
}

#[test]
fn e107_one_field_gives_no_food() {
    assert_eq!(food_delta_from_e107(1), 0);
}

// ---------------------------------------------------------------------------
// E111 世捨て人 (Hermit): gain 1 food at round start and 1 wood at the start of
// the harvest, while no minor improvement is in front of you.
// ---------------------------------------------------------------------------

#[test]
fn e111_food_at_round_start_without_minor_improvement() {
    // Round 1 finished -> round 2 starts; E111 grants food at round start.
    let with_card = owner_good_over_rounds(Some("E111"), &[1], Good::Food, |_: &mut Scenario| {});
    let without = owner_good_over_rounds(None, &[1], Good::Food, |_: &mut Scenario| {});
    assert_eq!(with_card - without, 1);
}

#[test]
fn e111_wood_at_harvest_start_without_minor_improvement() {
    let with_card = owner_good_over_rounds(Some("E111"), &[4], Good::Wood, |_: &mut Scenario| {});
    let without = owner_good_over_rounds(None, &[4], Good::Wood, |_: &mut Scenario| {});
    assert_eq!(with_card - without, 1);
}

#[test]
fn e111_no_trigger_with_minor_improvement_in_front() {
    // Spec E111-no-trigger-with-minor-improvement: a minor in front blocks both.
    let setup = |s: &mut Scenario| {
        s.add_played_minors(0, 1, &[]);
    };
    let food_with = owner_good_over_rounds(Some("E111"), &[1], Good::Food, |s| {
        s.add_played_minors(0, 1, &[]);
    });
    let food_without = owner_good_over_rounds(None, &[1], Good::Food, setup);
    assert_eq!(food_with, food_without);
}

// ---------------------------------------------------------------------------
// E113 教母 (Godmother): on a family-growth action, gain 1 vegetable.
// ---------------------------------------------------------------------------

#[test]
fn e113_vegetable_on_family_growth() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_rooms(0, 5)
        .set_good(0, Good::Vegetable, 0)
        .reveal_round_card(RoundCard::FamilyGrowthWithRoom)
        .place_played_card(0, "E113");
    s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
    assert_eq!(s.good(0, Good::Vegetable), 1);
}

#[test]
fn e113_vegetable_on_each_family_growth_action() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_rooms(0, 5)
        .set_good(0, Good::Vegetable, 0)
        .reveal_round_card(RoundCard::FamilyGrowthWithRoom)
        .place_played_card(0, "E113");
    s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
    s.finish_round();
    // Round 2 starts from another seat; hand the turn back to the owner (as in b049_scales.rs).
    s.game.public.active_player = 0;
    s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
    assert_eq!(s.good(0, Good::Vegetable), 2);
}

#[test]
fn e113_not_triggered_on_other_spaces() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Vegetable, 0)
        .place_played_card(0, "E113");
    s.must_apply(Space::DayLaborer, Detail::None);
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// E117 パイプ喫煙家 (Pipe Smoker): at the start of each harvest, gain 2 wood if
// you have at least one grain field.
// ---------------------------------------------------------------------------

#[test]
fn e117_wood_at_harvest_with_grain_field() {
    let with_card = owner_good_over_rounds(Some("E117"), &[4], Good::Wood, |s| {
        s.set_field(0, 1, Some((Crop::Grain, 3)));
    });
    let without = owner_good_over_rounds(None, &[4], Good::Wood, |s| {
        s.set_field(0, 1, Some((Crop::Grain, 3)));
    });
    assert_eq!(with_card - without, 2);
}

#[test]
fn e117_no_wood_without_grain_field() {
    let with_card = owner_good_over_rounds(Some("E117"), &[4], Good::Wood, |s| {
        s.set_field(0, 1, Some((Crop::Vegetable, 2)));
    });
    let without = owner_good_over_rounds(None, &[4], Good::Wood, |s| {
        s.set_field(0, 1, Some((Crop::Vegetable, 2)));
    });
    assert_eq!(with_card - without, 0);
}

#[test]
fn e117_wood_each_harvest() {
    // Three harvests (rounds 4, 7, 9) each with a grain field -> 3 x 2 wood.
    let setup = |s: &mut Scenario| {
        s.set_field(0, 1, Some((Crop::Grain, 3)));
    };
    let with_card = owner_good_over_rounds(Some("E117"), &[4, 7, 9], Good::Wood, setup);
    let without = owner_good_over_rounds(None, &[4, 7, 9], Good::Wood, setup);
    assert_eq!(with_card - without, 6);
}

// ---------------------------------------------------------------------------
// E118 薪切り (Wood Cutting): gain 1 extra wood whenever you use an action space
// that gives food (Day Laborer, Fishing, Traveling Players, Resource Market in
// the spec's enumerated list). Spaces that do not give food grant no bonus.
// ---------------------------------------------------------------------------

#[test]
fn e118_wood_from_day_laborer() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Food, 0)
        .place_played_card(0, "E118");
    s.must_apply(Space::DayLaborer, Detail::None);
    // Day Laborer gives 2 food; E118 adds 1 wood.
    assert_eq!(s.good(0, Good::Food), 2);
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn e118_wood_from_fishing() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Food, 0)
        .place_played_card(0, "E118");
    let food = *s.game.public.accumulations.get(&Space::Fishing).unwrap();
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.good(0, Good::Food), food);
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn e118_wood_from_resource_market() {
    // Resource Market is a 3p/4p space, so this scenario uses four players.
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Wood, 0).place_played_card(0, "E118");
    s.must_apply(Space::ResourceMarket, Detail::None);
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn e118_no_extra_wood_from_non_food_space() {
    let mut s = Scenario::with_full_catalog(4);
    s.set_good(0, Good::Wood, 0).place_played_card(0, "E118");
    let wood = *s.game.public.accumulations.get(&Space::Forest).unwrap();
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(0, Good::Wood), wood);
}
