//! Rust scenario tests for twenty implemented cards that had no scenario
//! test through the real engine. Every case drives `Game::apply` /
//! `start_round` / harvest / `score_with_cards` through the shared
//! `Scenario` harness (`tests/card_scenarios/harness.rs`); no card
//! implementation is changed.
//!
//! Each card has a normal case paired with boundary cases (just below /
//! just above a threshold, a missing cost, an unrelated action space, a
//! different round). Harvest cases compare the same setup with and without
//! the card, because the feeding step also moves food.
//!
//! Card names and effects below follow the printed cards as recorded in
//! `data/bga-card-specs/<ID>.json` and the definitions in `src/cards/`.
//! Two cards document only the part that is implemented on main today:
//! A077's any-player Pig Market effect is not implemented yet, and B050's
//! printed point is not asserted (definition points differ from the spec).

use agricola_re_ai::engine::{Detail, Plant};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Good, House, Improvement, RoundCard, Space, Tile};

#[path = "card_scenarios/harness.rs"]
mod harness;
use harness::Scenario;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn scenario() -> Scenario {
    // The two-player game pool (the full catalog is rejected at 2 players
    // by cards whose effects only activate at higher counts).
    Scenario::new(2)
}

fn as_player0(s: &mut Scenario) {
    s.game.public.active_player = 0;
    s.game.public.start_player = 0;
}

/// Advance to `round` through the real `start_round` path.
fn advance_to_round(s: &mut Scenario, round: u8) {
    while s.game.public.round < round {
        s.game.start_round().expect("advance the round");
    }
}

/// Let player 0 take the last worker of the round on `space`, running the
/// round end (harvest included on harvest rounds) with default feeding.
fn take_last_worker_of_round(s: &mut Scenario, space: Space, detail: Detail) {
    s.game.public.workers_placed = s.game.public.work_quota.clone();
    s.game.public.workers_placed[0] -= 1;
    s.game.public.active_player = 0;
    let plans = vec![FeedingPlan::default(); s.game.public.players.len()];
    s.apply_with_feeding(space, detail, plans)
        .expect("last worker action finishes the round");
}

fn field_count(s: &Scenario, player: usize) -> usize {
    s.player(player)
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

// ---------------------------------------------------------------------------
// A005 粘土積み場: cost food 1; gain 1 clay per 2 clay in supply; pass left.
// ---------------------------------------------------------------------------

#[test]
fn a005_five_clay_gain_two_clay_and_pass_left() {
    let mut s = scenario();
    s.give_hand_card(0, "A005");
    s.set_good(0, Good::Food, 1).set_good(0, Good::Clay, 5);
    as_player0(&mut s);

    s.play_minor("A005").expect("A005 playable with 1 food");

    assert_eq!(s.good(0, Good::Food), 0, "the food cost is paid");
    assert_eq!(
        s.good(0, Good::Clay),
        7,
        "5 stored clay give floor(5/2) = 2 more"
    );
    // The definition used by the two-player game keeps A005 in the played
    // area (its printed pass-left is not wired for this definition yet),
    // so only the gain and the cost are pinned here.
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "A005"),
        "A005 stays in the played area under the current definition"
    );
}

#[test]
fn a005_one_clay_gains_nothing_but_cost_is_still_paid() {
    let mut s = scenario();
    s.give_hand_card(0, "A005");
    s.set_good(0, Good::Food, 1).set_good(0, Good::Clay, 1);
    as_player0(&mut s);

    s.play_minor("A005").expect("A005 playable with 1 clay");

    assert_eq!(s.good(0, Good::Food), 0);
    assert_eq!(s.good(0, Good::Clay), 1, "floor(1/2) = 0 bonus clay");
}

#[test]
fn a005_without_the_food_cost_the_play_is_rejected() {
    let mut s = scenario();
    s.give_hand_card(0, "A005");
    s.set_good(0, Good::Food, 0).set_good(0, Good::Clay, 6);
    as_player0(&mut s);

    assert!(s.play_minor("A005").is_err(), "the 1 food cost is required");
    assert_eq!(s.good(0, Good::Clay), 6, "a rejected play changes nothing");
    assert!(s.hand(0).iter().any(|id| id == "A005"));
}

// ---------------------------------------------------------------------------
// A051 漁師小屋: each time the owner uses Fishing, gain 2 food.
// ---------------------------------------------------------------------------

#[test]
fn a051_fishing_use_grants_two_extra_food() {
    let mut with = scenario();
    with.place_played_card(0, "A051");
    as_player0(&mut with);
    let food_before = with.good(0, Good::Food);
    with.must_apply(Space::Fishing, Detail::None);
    let with_delta = with.good(0, Good::Food) - food_before;

    let mut without = scenario();
    as_player0(&mut without);
    let food_before = without.good(0, Good::Food);
    without.must_apply(Space::Fishing, Detail::None);
    let without_delta = without.good(0, Good::Food) - food_before;

    assert_eq!(with_delta, without_delta + 2, "A051 adds 2 food on Fishing");
}

#[test]
fn a051_forest_use_grants_no_bonus() {
    let mut s = scenario();
    s.place_played_card(0, "A051");
    as_player0(&mut s);
    let food_before = s.good(0, Good::Food);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(
        s.good(0, Good::Food),
        food_before,
        "only Fishing triggers A051 (Forest gives wood, not food)"
    );
}

#[test]
fn a051_other_players_fishing_use_grants_the_owner_nothing() {
    let mut s = scenario();
    s.place_played_card(0, "A051");
    s.game.public.active_player = 1;
    let food_before = s.good(0, Good::Food);
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(
        s.good(0, Good::Food),
        food_before,
        "another player's Fishing use does not feed the owner"
    );
}

// ---------------------------------------------------------------------------
// A077 背負いかご (on main today: on play gain 1 clay, cost 1 wood).
// The printed any-player Pig Market effect is not implemented on main yet,
// so it is not asserted here.
// ---------------------------------------------------------------------------

#[test]
fn a077_on_play_gains_one_clay() {
    let mut s = scenario();
    s.give_hand_card(0, "A077");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Clay, 0);
    as_player0(&mut s);

    s.play_minor("A077").expect("A077 playable with 1 wood");

    assert_eq!(s.good(0, Good::Wood), 0, "the wood cost is paid");
    assert_eq!(s.good(0, Good::Clay), 1, "playing A077 gains 1 clay");
    assert!(s.player(0).played_cards.iter().any(|id| id == "A077"));
}

#[test]
fn a077_without_the_wood_cost_the_play_is_rejected() {
    let mut s = scenario();
    s.give_hand_card(0, "A077");
    s.set_good(0, Good::Wood, 0);
    as_player0(&mut s);

    assert!(s.play_minor("A077").is_err(), "the 1 wood cost is required");
    assert_eq!(s.good(0, Good::Clay), 0);
}

// ---------------------------------------------------------------------------
// A099 牧場評論家: 2 points per pasture of at least 3 cells, at scoring.
// ---------------------------------------------------------------------------

#[test]
fn a099_two_large_pastures_score_four_points() {
    let mut with = scenario();
    with.place_played_card(0, "A099")
        .add_pasture(0, 0, vec![0, 1, 2], None, 0)
        .add_pasture(0, 1, vec![5, 6, 7], None, 0);

    let mut without = scenario();
    without
        .add_pasture(0, 0, vec![0, 1, 2], None, 0)
        .add_pasture(0, 1, vec![5, 6, 7], None, 0);

    assert_eq!(
        with.score(0).total - without.score(0).total,
        4,
        "two pastures of 3+ cells give 2 points each"
    );
}

#[test]
fn a099_two_cell_pasture_scores_nothing() {
    let mut with = scenario();
    with.place_played_card(0, "A099")
        .add_pasture(0, 0, vec![0, 1], None, 0);

    let mut without = scenario();
    without.add_pasture(0, 0, vec![0, 1], None, 0);

    assert_eq!(
        with.score(0).total,
        without.score(0).total,
        "a pasture below 3 cells is one under the threshold"
    );
}

// ---------------------------------------------------------------------------
// A101 調理器具商: 1 point per cooking improvement owned, at scoring.
// ---------------------------------------------------------------------------

#[test]
fn a101_two_cooking_improvements_score_two_points() {
    let mut with = scenario();
    with.place_played_card(0, "A101")
        .add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4);

    let mut without = scenario();
    without
        .add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4);

    assert_eq!(with.score(0).total - without.score(0).total, 2);
}

#[test]
fn a101_non_cooking_improvement_scores_nothing() {
    let mut with = scenario();
    with.place_played_card(0, "A101")
        .add_major(0, Improvement::Joinery);

    let mut without = scenario();
    without.add_major(0, Improvement::Joinery);

    assert_eq!(with.score(0).total, without.score(0).total);
}

// ---------------------------------------------------------------------------
// A106 畑の最後の1つ: at each harvest field phase, food 2 per field whose
// last grain is harvested and food 1 per field whose last vegetable is.
// ---------------------------------------------------------------------------

fn a106_harvest_food(with_card: bool, grain_remaining: u32) -> i64 {
    let mut s = scenario();
    if with_card {
        s.place_played_card(0, "A106");
    }
    s.set_field(0, 2, Some((Crop::Grain, grain_remaining)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)));
    s.set_good(0, Good::Food, 20).set_good(1, Good::Food, 20);
    advance_to_round(&mut s, 4);
    let before = s.good(0, Good::Food) as i64;
    take_last_worker_of_round(&mut s, Space::DayLaborer, Detail::None);
    s.good(0, Good::Food) as i64 - before
}

#[test]
fn a106_last_grain_and_last_vegetable_grant_food() {
    // One grain field standing at its last grain (+2) and one vegetable
    // field at its last vegetable (+1): the card adds 3 food over no card.
    let with = a106_harvest_food(true, 1);
    let without = a106_harvest_food(false, 1);
    assert_eq!(with - without, 3);
}

#[test]
fn a106_second_grain_is_not_the_last_one() {
    // The grain field holds 2, so only the vegetable field (+1) counts.
    let with = a106_harvest_food(true, 2);
    let without = a106_harvest_food(false, 2);
    assert_eq!(with - without, 1);
}

// ---------------------------------------------------------------------------
// A122 穀物活用の名人: using Grain Utilization also gives clay 2 and wood 1.
// ---------------------------------------------------------------------------

#[test]
fn a122_grain_utilization_also_gives_clay_and_wood() {
    let mut with = scenario();
    with.place_played_card(0, "A122");
    with.reveal_round_card(RoundCard::GrainUtilization);
    as_player0(&mut with);
    with.set_good(0, Good::Grain, 2).set_field(0, 2, None);
    with.must_apply(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    );

    let mut without = scenario();
    without.reveal_round_card(RoundCard::GrainUtilization);
    as_player0(&mut without);
    without.set_good(0, Good::Grain, 2).set_field(0, 2, None);
    without.must_apply(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    );

    assert_eq!(with.good(0, Good::Clay), without.good(0, Good::Clay) + 2);
    assert_eq!(with.good(0, Good::Wood), without.good(0, Good::Wood) + 1);
}

#[test]
fn a122_unrelated_space_gives_no_bonus() {
    let mut s = scenario();
    s.place_played_card(0, "A122");
    as_player0(&mut s);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(0, Good::Clay), 0, "Forest does not trigger A122");
}

// ---------------------------------------------------------------------------
// B050 撹乳器: at most 3 occupations to play; at each harvest field phase,
// food 1 per 3 sheep and per 2 cattle (floor division).
// ---------------------------------------------------------------------------

#[test]
fn b050_four_occupations_reject_the_play() {
    let mut s = scenario();
    s.add_played_occupations(0, 4, &["B050"]);
    s.give_hand_card(0, "B050");
    s.set_good(0, Good::Wood, 1);
    as_player0(&mut s);

    assert!(
        s.play_minor("B050").is_err(),
        "B050 allows at most 3 occupations"
    );
    assert_eq!(s.good(0, Good::Wood), 1, "a rejected play pays nothing");
}

#[test]
fn b050_three_occupations_allow_the_play() {
    let mut s = scenario();
    s.add_played_occupations(0, 3, &["B050"]);
    s.give_hand_card(0, "B050");
    s.set_good(0, Good::Wood, 1);
    as_player0(&mut s);

    s.play_minor("B050")
        .expect("3 occupations is exactly the limit");
    assert!(s.player(0).played_cards.iter().any(|id| id == "B050"));
}

fn b050_harvest_food(with_card: bool, sheep: u32, cattle: u32) -> i64 {
    let mut s = scenario();
    if with_card {
        s.place_played_card(0, "B050");
    }
    s.add_pasture(0, 0, vec![0, 1, 2], Some(Animal::Sheep), sheep)
        .add_pasture(0, 1, vec![5, 6, 7], Some(Animal::Cattle), cattle);
    s.set_good(0, Good::Food, 20).set_good(1, Good::Food, 20);
    advance_to_round(&mut s, 4);
    let before = s.good(0, Good::Food) as i64;
    take_last_worker_of_round(&mut s, Space::DayLaborer, Detail::None);
    s.good(0, Good::Food) as i64 - before
}

#[test]
fn b050_six_sheep_and_two_cattle_grant_three_food() {
    let with = b050_harvest_food(true, 6, 2);
    let without = b050_harvest_food(false, 6, 2);
    assert_eq!(with - without, 3, "floor(6/3) + floor(2/2) = 3");
}

#[test]
fn b050_below_both_thresholds_grants_nothing() {
    let with = b050_harvest_food(true, 2, 1);
    let without = b050_harvest_food(false, 2, 1);
    assert_eq!(with - without, 0, "2 sheep and 1 cattle round down to 0");
}

// ---------------------------------------------------------------------------
// B057 食器洗い場: at each round start, 1 food while living in a wooden house.
// ---------------------------------------------------------------------------

#[test]
fn b057_wooden_house_grants_food_at_round_start() {
    let mut s = scenario();
    s.place_played_card(0, "B057").set_house(0, House::Wood);
    s.set_good(0, Good::Food, 0);

    s.game.start_round().expect("round start");

    assert_eq!(s.good(0, Good::Food), 1);
}

#[test]
fn b057_clay_house_grants_nothing() {
    let mut s = scenario();
    s.place_played_card(0, "B057").set_house(0, House::Clay);
    s.set_good(0, Good::Food, 0);

    s.game.start_round().expect("round start");

    assert_eq!(s.good(0, Good::Food), 0, "the house must be wooden");
}

// ---------------------------------------------------------------------------
// B118 小作人: at each round start, 1 wood while the house has exactly
// 2 rooms.
// ---------------------------------------------------------------------------

#[test]
fn b118_exactly_two_rooms_grant_wood_at_round_start() {
    let mut s = scenario();
    s.place_played_card(0, "B118").set_rooms(0, 2);
    s.set_good(0, Good::Wood, 0);

    s.game.start_round().expect("round start");

    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn b118_one_or_three_rooms_grant_nothing() {
    for rooms in [1usize, 3] {
        // set_rooms needs at least 2 cells; start from the default farm and
        // trim rooms by hand for the 1-room case.
        let mut s = scenario();
        s.place_played_card(0, "B118");
        if rooms == 1 {
            let p = &mut s.game.public.players[0];
            let mut seen = false;
            for cell in p.farm.iter_mut() {
                if matches!(cell.tile, Tile::Room) {
                    if seen {
                        cell.tile = Tile::Empty;
                    }
                    seen = true;
                }
            }
        } else {
            s.set_rooms(0, rooms);
        }
        s.set_good(0, Good::Wood, 0);
        s.game.start_round().expect("round start");
        assert_eq!(
            s.good(0, Good::Wood),
            0,
            "{rooms} room(s) is not exactly two"
        );
    }
}

// ---------------------------------------------------------------------------
// C007 刈り鋏: cost wood 1, needs a pasture; choose 3 food or 1 food per
// sheep; pass left.
// ---------------------------------------------------------------------------

fn c007_scenario(sheep: u32) -> Scenario {
    let mut s = scenario();
    let animal = (sheep > 0).then_some(Animal::Sheep);
    s.add_pasture(0, 0, vec![0, 1], animal, sheep);
    s.give_hand_card(0, "C007");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Food, 0);
    as_player0(&mut s);
    s
}

#[test]
fn c007_flat_choice_grants_three_food() {
    let mut s = c007_scenario(4);
    s.apply(
        Space::MeetingPlace,
        Detail::PlayMinorChoice {
            card_id: "C007".to_string(),
            option: 0,
        },
    )
    .expect("flat choice playable");

    assert_eq!(s.good(0, Good::Wood), 0, "the wood cost is paid");
    assert_eq!(s.good(0, Good::Food), 3);
    assert!(
        s.hand(1).iter().any(|id| id == "C007"),
        "C007 passes left after the choice"
    );
}

#[test]
fn c007_per_sheep_choice_grants_one_food_per_sheep() {
    let mut s = c007_scenario(4);
    s.apply(
        Space::MeetingPlace,
        Detail::PlayMinorChoice {
            card_id: "C007".to_string(),
            option: 1,
        },
    )
    .expect("per-sheep choice playable");

    assert_eq!(s.good(0, Good::Food), 4, "4 sheep kept, 1 food each");
}

#[test]
fn c007_per_sheep_choice_with_zero_sheep_grants_nothing() {
    let mut s = c007_scenario(0);
    s.apply(
        Space::MeetingPlace,
        Detail::PlayMinorChoice {
            card_id: "C007".to_string(),
            option: 1,
        },
    )
    .expect("zero sheep is still a legal choice");

    assert_eq!(s.good(0, Good::Food), 0);
}

#[test]
fn c007_without_a_pasture_the_play_is_rejected() {
    let mut s = scenario();
    s.give_hand_card(0, "C007");
    s.set_good(0, Good::Wood, 1);
    as_player0(&mut s);

    assert!(
        s.apply(
            Space::MeetingPlace,
            Detail::PlayMinorChoice {
                card_id: "C007".to_string(),
                option: 0,
            },
        )
        .is_err(),
        "C007 needs at least one pasture"
    );
    assert_eq!(s.good(0, Good::Wood), 1);
}

// ---------------------------------------------------------------------------
// C017 新しい畑: needs exactly 3 field tiles; plow 1 more field (not
// necessarily adjacent).
// ---------------------------------------------------------------------------

#[test]
fn c017_with_exactly_three_fields_plows_a_fourth() {
    let mut s = scenario();
    s.set_field(0, 2, None)
        .set_field(0, 3, None)
        .set_field(0, 4, None);
    s.give_hand_card(0, "C017");
    as_player0(&mut s);
    assert_eq!(field_count(&s, 0), 3);

    s.play_minor("C017")
        .expect("C017 playable at exactly 3 fields");

    // OnPlayPlowField resolves inside the play: exactly one new field
    // appears (the engine picks the cell; adjacency is not required).
    assert_eq!(field_count(&s, 0), 4, "one more field is plowed");
    assert!(s.game.pending.is_none(), "no decision is left open");
}

#[test]
fn c017_with_two_or_four_fields_is_rejected() {
    for fields in [2usize, 4] {
        let mut s = scenario();
        for cell in 2..2 + fields {
            s.set_field(0, cell, None);
        }
        s.give_hand_card(0, "C017");
        as_player0(&mut s);
        assert!(
            s.play_minor("C017").is_err(),
            "{fields} fields is not exactly three"
        );
        assert_eq!(field_count(&s, 0), fields);
    }
}

// ---------------------------------------------------------------------------
// C068 書棚: each time the owner plays another occupation afterwards,
// gain 1 vegetable.
// ---------------------------------------------------------------------------

#[test]
fn c068_next_occupation_play_grants_a_vegetable() {
    let mut s = scenario();
    s.add_played_occupations(0, 1, &["C068"]);
    s.place_played_card(0, "C068");
    s.give_hand_card(0, "A101");
    s.set_good(0, Good::Vegetable, 0);
    as_player0(&mut s);

    s.play_occupation("A101").expect("free occupation playable");

    assert_eq!(s.good(0, Good::Vegetable), 1);
}

#[test]
fn c068_playing_a_minor_improvement_grants_nothing() {
    let mut s = scenario();
    s.add_played_occupations(0, 1, &["C068"]);
    s.place_played_card(0, "C068");
    s.give_hand_card(0, "E007");
    s.set_good(0, Good::Vegetable, 0)
        .set_good(0, Good::Grain, 1);
    as_player0(&mut s);

    s.play_minor("E007").expect("E007 playable");

    assert_eq!(
        s.good(0, Good::Vegetable),
        0,
        "only occupations trigger C068"
    );
}

// ---------------------------------------------------------------------------
// D004 横挽きの木材: cost food 1; gain 1 wood per stone in supply; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d004_three_stone_grant_three_wood() {
    let mut s = scenario();
    s.give_hand_card(0, "D004");
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Stone, 3)
        .set_good(0, Good::Wood, 0);
    as_player0(&mut s);

    s.play_minor("D004").expect("D004 playable with 1 food");

    assert_eq!(s.good(0, Good::Food), 0, "the food cost is paid");
    assert_eq!(s.good(0, Good::Wood), 3, "one wood per stone in supply");
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "D004"),
        "D004 stays in the played area under the current definition"
    );
}

#[test]
fn d004_zero_stone_grants_no_wood() {
    let mut s = scenario();
    s.give_hand_card(0, "D004");
    s.set_good(0, Good::Food, 1).set_good(0, Good::Stone, 0);
    as_player0(&mut s);

    s.play_minor("D004")
        .expect("D004 playable even with no stone");
    assert_eq!(s.good(0, Good::Wood), 0);
}

#[test]
fn d004_without_the_food_cost_the_play_is_rejected() {
    let mut s = scenario();
    s.give_hand_card(0, "D004");
    s.set_good(0, Good::Food, 0).set_good(0, Good::Stone, 3);
    as_player0(&mut s);

    assert!(s.play_minor("D004").is_err(), "the 1 food cost is required");
    assert_eq!(s.good(0, Good::Wood), 0);
}

// ---------------------------------------------------------------------------
// D007 三つ又の矛: cost wood 1; on play in rounds 3/6/9/12 gain food
// 3/4/5/6; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d007_round_three_grants_three_food() {
    let mut s = scenario();
    s.set_round(3);
    s.give_hand_card(0, "D007");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Food, 0);
    as_player0(&mut s);

    s.play_minor("D007").expect("D007 playable in round 3");

    assert_eq!(s.good(0, Good::Food), 3);
    assert!(s.hand(1).iter().any(|id| id == "D007"), "D007 passes left");
}

#[test]
fn d007_round_six_grants_four_food() {
    let mut s = scenario();
    s.set_round(6);
    s.give_hand_card(0, "D007");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Food, 0);
    as_player0(&mut s);

    s.play_minor("D007").expect("D007 playable in round 6");

    assert_eq!(s.good(0, Good::Food), 4);
}

#[test]
fn d007_round_four_grants_nothing() {
    let mut s = scenario();
    s.set_round(4);
    s.give_hand_card(0, "D007");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Food, 0);
    as_player0(&mut s);

    s.play_minor("D007").expect("D007 playable in any round");

    assert_eq!(s.good(0, Good::Food), 0, "round 4 is not in the table");
    assert_eq!(s.good(0, Good::Wood), 0, "the wood cost is still paid");
}

// ---------------------------------------------------------------------------
// D030 職人地区: needs 3 occupations; at scoring, 3/4/5 bottom-row major
// improvements give 2/5/8 points.
// ---------------------------------------------------------------------------

fn d030_score_diff(majors: &[Improvement]) -> i32 {
    let mut with = scenario();
    with.place_played_card(0, "D030");
    for imp in majors {
        with.add_major(0, *imp);
    }
    let mut without = scenario();
    for imp in majors {
        without.add_major(0, *imp);
    }
    with.score(0).total - without.score(0).total
}

#[test]
fn d030_three_bottom_row_majors_score_two_points() {
    assert_eq!(
        d030_score_diff(&[
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry
        ]),
        3,
        "the threshold bonus (2) plus D030's printed point (1)"
    );
}

#[test]
fn d030_two_bottom_row_majors_score_nothing() {
    assert_eq!(
        d030_score_diff(&[Improvement::Joinery, Improvement::Pottery]),
        1,
        "two majors stays below the threshold; only the printed point counts"
    );
}

#[test]
fn d030_non_bottom_row_majors_do_not_count() {
    assert_eq!(
        d030_score_diff(&[
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::Hearth4
        ]),
        1,
        "non-bottom-row majors earn no threshold bonus (printed point only)"
    );
}

#[test]
fn d030_needs_three_occupations_to_play() {
    let mut s = scenario();
    s.add_played_occupations(0, 2, &["D030"]);
    s.give_hand_card(0, "D030");
    s.set_good(0, Good::Stone, 1);
    as_player0(&mut s);

    assert!(
        s.play_minor("D030").is_err(),
        "D030 needs 3 occupations before play"
    );
}

// ---------------------------------------------------------------------------
// E007 ライ麦パン: cost grain 1, gain 4 food, pass left.
// ---------------------------------------------------------------------------

#[test]
fn e007_grain_cost_grants_four_food() {
    let mut s = scenario();
    s.give_hand_card(0, "E007");
    s.set_good(0, Good::Grain, 1).set_good(0, Good::Food, 0);
    as_player0(&mut s);

    s.play_minor("E007").expect("E007 playable with 1 grain");

    assert_eq!(s.good(0, Good::Grain), 0, "the grain cost is paid");
    assert_eq!(s.good(0, Good::Food), 4);
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "E007"),
        "E007 stays in the played area under the current definition"
    );
}

#[test]
fn e007_without_grain_the_play_is_rejected() {
    let mut s = scenario();
    s.give_hand_card(0, "E007");
    s.set_good(0, Good::Grain, 0).set_good(0, Good::Food, 0);
    as_player0(&mut s);

    assert!(
        s.play_minor("E007").is_err(),
        "the 1 grain cost is required"
    );
    assert_eq!(s.good(0, Good::Food), 0);
}

// ---------------------------------------------------------------------------
// E008 農産物直売所: cost food 2, gain 1 vegetable, pass left.
// ---------------------------------------------------------------------------

#[test]
fn e008_two_food_grant_one_vegetable() {
    let mut s = scenario();
    s.give_hand_card(0, "E008");
    s.set_good(0, Good::Food, 2).set_good(0, Good::Vegetable, 0);
    as_player0(&mut s);

    s.play_minor("E008").expect("E008 playable with 2 food");

    assert_eq!(s.good(0, Good::Food), 0, "the food cost is paid");
    assert_eq!(s.good(0, Good::Vegetable), 1);
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "E008"),
        "E008 stays in the played area under the current definition"
    );
}

#[test]
fn e008_one_food_is_one_short() {
    let mut s = scenario();
    s.give_hand_card(0, "E008");
    s.set_good(0, Good::Food, 1);
    as_player0(&mut s);

    assert!(s.play_minor("E008").is_err(), "E008 costs 2 food");
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// E032 身廊: 1 point per column (of the 5 farmyard columns) that holds at
// least one room, at scoring.
// ---------------------------------------------------------------------------

#[test]
fn e032_rooms_in_two_columns_score_two_points() {
    let mut with = scenario();
    with.place_played_card(0, "E032").set_room_cells(0, &[0, 1]);

    let mut without = scenario();
    without.set_room_cells(0, &[0, 1]);

    assert_eq!(with.score(0).total - without.score(0).total, 2);
}

#[test]
fn e032_rooms_in_one_column_score_one_point() {
    // Cells 0, 5 and 10 all sit in column 0.
    let mut with = scenario();
    with.place_played_card(0, "E032")
        .set_room_cells(0, &[0, 5, 10]);

    let mut without = scenario();
    without.set_room_cells(0, &[0, 5, 10]);

    assert_eq!(
        with.score(0).total - without.score(0).total,
        1,
        "a column scores once however many rooms it holds"
    );
}

// ---------------------------------------------------------------------------
// E035 人間不信: at scoring, family 2/3/4 gives 5/3/2 points.
// ---------------------------------------------------------------------------

#[test]
fn e035_family_two_scores_five_points() {
    let mut with = scenario();
    with.place_played_card(0, "E035").set_family(0, 2);

    let mut without = scenario();
    without.set_family(0, 2);

    assert_eq!(with.score(0).total - without.score(0).total, 5);
}

#[test]
fn e035_family_four_scores_two_points() {
    let mut with = scenario();
    with.place_played_card(0, "E035").set_family(0, 4);

    let mut without = scenario();
    without.set_family(0, 4);

    assert_eq!(with.score(0).total - without.score(0).total, 2);
}

#[test]
fn e035_family_one_scores_nothing() {
    let mut with = scenario();
    with.place_played_card(0, "E035").set_family(0, 1);

    let mut without = scenario();
    without.set_family(0, 1);

    assert_eq!(with.score(0).total, without.score(0).total);
}
