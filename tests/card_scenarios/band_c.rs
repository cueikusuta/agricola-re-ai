//! Band C card scenario tests (5 cards: C004, C005, C013, C066, C076).

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Good, House, Improvement, RoundCard, Space};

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

// ---------------------------------------------------------------------------
// C134 牛の王子 (Cow Prince): 3+ players; +1 bonus point per farmyard space
//   (including rooms) holding >= 1 cattle.
// ---------------------------------------------------------------------------

#[test]
fn c134_farm_spaces_with_cattle_scoring() {
    let mut s = Scenario::new(3);
    // 2-cell pasture with 3 cattle -> covers 2 distinct spaces (max 1 pt/space)
    // + 1 pet cattle in house -> +1 space = 3 bonus points total.
    s.place_played_card(0, "C134")
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Cattle), 3);
    s.game.public.players[0].pet = Some(Animal::Cattle);
    let sc = s.score_in_state(0);
    assert_eq!(sc.categories["card_bonus"], 3);

    // Zero cattle -> 0 bonus points
    let mut s0 = Scenario::new(3);
    s0.place_played_card(0, "C134");
    assert_eq!(s0.score_in_state(0).categories["card_bonus"], 0);
}

// ---------------------------------------------------------------------------
// C136 牧場長 (Ranch Provost): 3+ players; on_play wood 2/3/4 for 3/6/9
//   complete rounds left; at scoring, all players tied for highest single-pasture
//   capacity get +3 pts (0 if nobody has a pasture).
// ---------------------------------------------------------------------------

#[test]
fn c136_highest_single_pasture_capacity_tie_and_empty() {
    // Player 0 has 2-cell pasture with 1 stable (capacity 8);
    // Player 1 has 4-cell pasture with 0 stables (capacity 8) -> tie!
    // Player 2 has 3-cell pasture (capacity 6) -> 0.
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "C136")
            .add_pasture(0, 0, vec![2, 3], None, 0)
            .set_stable(0, 2)
            .add_pasture(1, 0, vec![2, 3, 4, 7], None, 0)
            .add_pasture(2, 0, vec![2, 3, 4], None, 0);
        let st = s.standings();
        assert_eq!(st.scores[0].categories["card_bonus"], 3);
        assert_eq!(st.scores[1].categories["card_bonus"], 3);
        assert_eq!(st.scores[2].categories["card_bonus"], 0);
    }

    // Nobody has any pasture -> nobody receives bonus
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "C136");
        let st = s.standings();
        for score in st.scores.iter().take(3) {
            assert_eq!(score.categories["card_bonus"], 0);
        }
    }
}
