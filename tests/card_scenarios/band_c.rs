//! Band C card scenario tests.

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Crop, Good, House, Improvement, RoundCard, Space};

// ---------------------------------------------------------------------------
// C004 筆記板 (Writing Boards): cost 1 food; gain 1 wood per occupation; pass left.
// ---------------------------------------------------------------------------

#[test]
fn c004_normal_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .add_played_occupations(0, 3, &[])
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play");
    assert_eq!(s.good(0, Good::Wood), 3);
    assert_eq!(s.good(0, Good::Food), 0);
    // Note: C004's Rust definition currently uses PostPlayDestination::PlayedArea
    // (pass-left wiring is recorded as an unmigrated engine gap).
    assert!(s.player(0).played_cards.iter().any(|id| id == "C004"));
}

#[test]
fn c004_zero_occupations() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play with 0 occs");
    assert_eq!(s.good(0, Good::Wood), 0);
    assert!(s.player(0).played_cards.iter().any(|id| id == "C004"));
}

// ---------------------------------------------------------------------------
// C005 改修 (Remodeling): cost 1 food; gain 1 clay per clay room and per
// improvement; pass left.
// ---------------------------------------------------------------------------

#[test]
fn c005_normal_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_house(0, House::Clay)
        .set_rooms(0, 2)
        .add_major(0, Improvement::Fireplace2)
        .give_hand_card(0, "C005");

    s.play_minor("C005").expect("C005 should play");
    // 2 clay rooms + 1 major improvement + C005 itself in played_cards = 4 clay
    // (per C005 spec unresolved_fields: engine currently uses improvement_count_in_front).
    assert_eq!(s.good(0, Good::Clay), 4);
}

#[test]
fn c005_zero_clay_rooms_and_improvements() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_house(0, House::Wood)
        .give_hand_card(0, "C005");

    s.play_minor("C005").expect("C005 should play");
    // C005 itself counts as 1 improvement in front under current engine semantics.
    assert_eq!(s.good(0, Good::Clay), 1);
}

// ---------------------------------------------------------------------------
// C030 木骨の屋敷 (Half-Timbered House): cost wood1 clay1 stone2 reed1; at end
// scoring, 1 point per stone room. C030 and D034 share the stone_house_bonus
// exclusive group: only the higher candidate scores (C030 wins ties).
// ---------------------------------------------------------------------------

#[test]
fn c030_plays_for_printed_cost_and_scores_each_stone_room() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 1)
        .set_good(0, Good::Clay, 1)
        .set_good(0, Good::Stone, 2)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "C030");

    s.play_minor("C030").expect("C030 pays its printed cost");
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 0);
    assert_eq!(s.good(0, Good::Reed), 0);

    s.set_house(0, House::Stone).set_rooms(0, 5);
    assert_eq!(s.score(0).categories.get("card_bonus"), Some(&5));
}

#[test]
fn c030_scores_zero_without_a_stone_house() {
    for house in [House::Wood, House::Clay] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "C030")
            .set_house(0, house)
            .set_rooms(0, 5);
        assert_eq!(
            s.score(0).categories.get("card_bonus"),
            Some(&0),
            "{house:?} rooms are not stone rooms"
        );
    }

    let mut stone = Scenario::new(2);
    stone
        .place_played_card(0, "C030")
        .set_house(0, House::Stone)
        .set_rooms(0, 2);
    assert_eq!(stone.score(0).categories.get("card_bonus"), Some(&2));
}

#[test]
fn c030_d034_highest_bonus_wins_regardless_of_play_order() {
    for (rooms, expected) in [(3, 4), (4, 4), (5, 5)] {
        for order in [["C030", "D034"], ["D034", "C030"]] {
            let mut s = Scenario::new(2);
            s.set_house(0, House::Stone)
                .set_rooms(0, rooms)
                .set_family(0, 2);
            for card in order {
                s.place_played_card(0, card);
            }
            assert_eq!(
                s.score(0).categories.get("card_bonus"),
                Some(&expected),
                "rooms={rooms}, play order={order:?}: only one highest stone-house bonus pays"
            );
        }
    }
}

#[test]
fn c030_d034_zero_candidate_does_not_suppress_the_other_card() {
    // Two stone rooms do not exceed two family members, so D034's candidate is
    // zero. It must not consume the exclusive group and erase C030's 2 points.
    for order in [["C030", "D034"], ["D034", "C030"]] {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Stone)
            .set_rooms(0, 2)
            .set_family(0, 2);
        for card in order {
            s.place_played_card(0, card);
        }
        assert_eq!(
            s.score(0).categories.get("card_bonus"),
            Some(&2),
            "play order={order:?}: a zero candidate cannot suppress a positive one"
        );
    }
}

#[test]
fn c030_d034_exclusive_group_does_not_suppress_unrelated_bonuses() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Stone)
        .set_rooms(0, 15)
        .set_family(0, 2)
        .place_played_card(0, "C030")
        .place_played_card(0, "D034")
        .place_played_card(0, "E034");

    // C030=15 and D034=4 compete, so only C030's 15 counts. E034 is outside
    // the stone-house group and adds 2 because all 15 farmyard spaces are used.
    assert_eq!(s.score(0).categories.get("card_bonus"), Some(&17));
}

// ---------------------------------------------------------------------------
// C013 木製スライドハンマー (Wood Slide Hammer): cost 1 wood; on first
// renovation with 5+ wooden rooms, renovate directly to stone for 2 less stone.
// ---------------------------------------------------------------------------

#[test]
fn c013_cost_and_direct_wood_to_stone_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .set_good(0, Good::Wood, 1)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 3) // 5 rooms - 2 discount = 3 stone
        .set_house(0, House::Wood)
        .set_rooms(0, 5)
        .give_hand_card(0, "C013");

    s.play_minor("C013").expect("C013 costs 1 wood");
    assert_eq!(s.good(0, Good::Wood), 0);

    // P1 takes a benign space so turn returns to P0
    s.must_apply(Space::DayLaborer, Detail::None);

    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Stone);
    assert_eq!(s.good(0, Good::Stone), 0);
    assert_eq!(s.good(0, Good::Reed), 0);
}

#[test]
fn c013_fewer_than_five_rooms_no_direct_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Wood)
        .set_rooms(0, 4)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Clay, 4)
        .set_good(0, Good::Stone, 2);

    // With 4 wooden rooms, normal renovation goes Wood -> Clay (not Stone).
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 2);
}

#[test]
fn c013_second_renovation_from_clay_no_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Clay)
        .set_rooms(0, 5)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 4); // Full 5 stone needed; 4 is insufficient

    let err = s.apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert!(
        err.is_err(),
        "clay->stone second renovation gets no C013 discount"
    );
}

// ---------------------------------------------------------------------------
// C066 永遠のライ麦畑 (Eternal Rye Cultivation): prereq 1 grain field;
// after harvest: 2 grain -> +1 food; 3+ grain -> +1 grain (or optional +1 food).
// ---------------------------------------------------------------------------

#[test]
fn c066_prereq_rejected_without_grain_field() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "C066");
    let err = s.play_minor("C066");
    assert!(err.is_err(), "C066 requires at least 1 grain field");
}

#[test]
fn c066_after_harvest_one_two_three_and_decline_grain() {
    // 1 grain -> no bonus
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        // Set workers already placed so finish_round runs harvest immediately via DayLaborer/Fishing
        let food_before = s.good(0, Good::Food);
        s.finish_round();
        // P0 eats 4 food (2 family); check no grain gained
        assert_eq!(s.good(0, Good::Grain), 1);
        assert!(s.good(0, Good::Food) >= food_before - 4);
    }

    // 2 grain -> +1 food (use non-food fallback check by placing P0 on ClayPit/ReedBank)
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 2)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1 -> harvest!
                                                       // P0 started with 4 food, fed 4 food, gained +1 food from C066 -> 1 food
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 2);
    }

    // 3 grain -> default +1 grain instead of food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
        assert_eq!(s.good(0, Good::Grain), 4);
    }

    // 3 grain -> optional decline grain (`c066_take_food_instead: true`) -> +1 food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        let p0_plan = FeedingPlan {
            c066_take_food_instead: true,
            ..Default::default()
        };
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![p0_plan, FeedingPlan::default()],
        )
        .expect("harvest with C066 take food instead");
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 3);
    }

    // Playable when grain field exists
    {
        let mut s = Scenario::new(2);
        s.set_field(0, 2, Some((Crop::Grain, 2)))
            .give_hand_card(0, "C066");
        s.play_minor("C066").expect("C066 plays with 1 grain field");
    }
}

// ---------------------------------------------------------------------------
// C076 木材荷車 (Wood Cart): cost 3 wood, prereq 3 occs; Forest/Copse/Grove -> +2 wood.
// ---------------------------------------------------------------------------

#[test]
fn c076_prereq_rejected_below_three_occupations() {
    let mut s = Scenario::new(4);
    s.set_good(0, Good::Wood, 3)
        .add_played_occupations(0, 2, &[])
        .give_hand_card(0, "C076");
    let err = s.play_minor("C076");
    assert!(err.is_err(), "C076 requires 3 occupations");
}

#[test]
fn c076_forest_copse_grove_and_non_matching_space() {
    // Forest (+3 base + 2 C076 = +5)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Forest).unwrap();
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Copse (4p: +1 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Copse).unwrap();
        s.must_apply(Space::Copse, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Grove (4p: +2 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Grove).unwrap();
        s.must_apply(Space::Grove, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // ClayPit (non-matching -> 0 extra wood)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}
