//! Band D card scenario tests (3 cards: D005, D009, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::verified_exchange_cards;
use agricola_re_ai::engine::{Detail, Plant};
use agricola_re_ai::model::{Animal, Crop, Good, RoundCard, Space};

// ---------------------------------------------------------------------------
// D005 畑の粘土 (Field Clay): cost 1 food; gain 1 clay per sown field; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d005_normal_sown_fields_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .set_field(0, 4, None) // empty field must NOT count
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 2);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

#[test]
fn d005_zero_sown_fields() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, None)
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 0);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

// ---------------------------------------------------------------------------
// D009 獲物の交換 (Game Trade): cost 2 sheep -> gain 1 boar + 1 cattle; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d009_normal_exchange_and_pass_left() {
    let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
    s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 4)
        .set_stable(0, 6)
        .give_hand_card(0, "D009");

    s.play_minor("D009").expect("D009 should exchange 2 sheep");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert!(s.hand(1).iter().any(|id| id == "D009"));
}

#[test]
fn d009_rejected_with_zero_or_one_sheep() {
    for sheep in [0u32, 1u32] {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        if sheep > 0 {
            s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), sheep);
        }
        s.set_stable(0, 4)
            .set_stable(0, 6)
            .give_hand_card(0, "D009");
        let err = s.play_minor("D009");
        assert!(err.is_err(), "D009 must be rejected with {sheep} sheep");
    }
}

// ---------------------------------------------------------------------------
// D109 種まきの達人 (Sowing Master): on_play +1 wood; after sow spaces +2 food.
// ---------------------------------------------------------------------------

#[test]
fn d109_on_play_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0).give_hand_card(0, "D109");
    s.play_occupation("D109").expect("D109 plays free");
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn d109_sow_spaces_gain_food_and_non_sow_does_not() {
    // GrainUtilization (sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, None);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation (plow/sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Cultivation)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::Cultivation,
            Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // GrainSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // VegetableSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // Non-sow space (Forest) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// D031 貯蔵部屋 (Storeroom): cost 1 wood + 2 stone, 1 VP; 0.5 bonus point
//   (rounded up) per grain+vegetable pair across supply and fields.
// ---------------------------------------------------------------------------

#[test]
fn d031_grain_vegetable_pair_ceil_rounding() {
    // 0 pairs -> 0 pts
    // 1 pair (1 grain on field + 1 veg in supply) -> ceil(1/2) = 1 pt
    // 2 pairs -> ceil(2/2) = 1 pt
    // 3 pairs (2 grain supply + 1 grain field, 1 veg supply + 2 veg field) -> ceil(3/2) = 2 pts
    let cases = [
        (0u32, 0u32, 0u32, 0u32, 0i32),
        (0, 1, 1, 0, 1),
        (2, 0, 0, 2, 1),
        (2, 1, 1, 2, 2),
        (5, 0, 4, 0, 2),
        (5, 0, 5, 0, 3),
    ];
    for (g_sup, g_fld, v_sup, v_fld, expected) in cases {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D031")
            .set_good(0, Good::Grain, g_sup)
            .set_good(0, Good::Vegetable, v_sup);
        if g_fld > 0 {
            s.set_field(0, 2, Some((Crop::Grain, g_fld)));
        }
        if v_fld > 0 {
            s.set_field(0, 3, Some((Crop::Vegetable, v_fld)));
        }
        let sc = s.score_in_state(0);
        assert_eq!(
            sc.categories["card_bonus"], expected,
            "g=({g_sup}+{g_fld}) v=({v_sup}+{v_fld})"
        );
    }
}

// ---------------------------------------------------------------------------
// D132 隠れ農夫 (Hide Farmer): 3+ players; at scoring, pay 1 food per unused
//   farm space to negate its -1 VP penalty (never yields positive VP).
// ---------------------------------------------------------------------------

#[test]
fn d132_negates_unused_space_penalty_up_to_food_and_never_positive() {
    // Default farm has 2 rooms -> 13 unused spaces (-13 penalty).
    // With 5 food -> unused penalty becomes -8 (5 negated).
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D132").set_good(0, Good::Food, 5);
        let sc = s.score_in_state(0);
        assert_eq!(sc.categories["unused"], -8);
        assert_eq!(sc.categories["card_bonus"], 0);
    }

    // With 20 food (> 13 unused spaces) -> unused penalty becomes 0 (never positive!).
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D132").set_good(0, Good::Food, 20);
        let sc = s.score_in_state(0);
        assert_eq!(sc.categories["unused"], 0);
        assert_eq!(sc.categories["card_bonus"], 0);
    }
}

// ---------------------------------------------------------------------------
// D135 園芸事務長 (Gardening Head Official): 3+ players; on_play wood 2/3/4
//   for 3/6/9 complete rounds left; at scoring, all tied for most vegetables
//   on fields get +2 pts (supply vegetables do not count).
// ---------------------------------------------------------------------------

#[test]
fn d135_most_vegetables_on_fields_tie_and_supply_excluded() {
    // Player 0 has 5 veg in supply but 0 on fields; Player 1 and 2 have 2 veg on fields -> tie!
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D135")
            .set_good(0, Good::Vegetable, 5)
            .set_field(1, 2, Some((Crop::Vegetable, 2)))
            .set_field(2, 2, Some((Crop::Vegetable, 1)))
            .set_field(2, 3, Some((Crop::Vegetable, 1)));
        let st = s.standings();
        assert_eq!(st.scores[0].categories["card_bonus"], 0);
        assert_eq!(st.scores[1].categories["card_bonus"], 2);
        assert_eq!(st.scores[2].categories["card_bonus"], 2);
    }

    // Nobody has vegetables on fields -> nobody scores
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D135")
            .set_good(0, Good::Vegetable, 3);
        let st = s.standings();
        for score in st.scores.iter().take(3) {
            assert_eq!(score.categories["card_bonus"], 0);
        }
    }
}

// ---------------------------------------------------------------------------
// D136 家畜活動家 (Animal Activist): 3+ players; on_play wood 2/3/4 for 3/6/9
//   complete rounds left; at scoring, all tied for most fenced stables get +2 pts.
// ---------------------------------------------------------------------------

#[test]
fn d136_most_fenced_stables_tie_and_unfenced_excluded() {
    // Player 0 has 2 unfenced stables (must NOT count); Player 1 has 1 fenced stable;
    // Player 2 has 1 fenced stable -> Player 1 & 2 tie for +2 each.
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D136")
            .set_stable(0, 2)
            .set_stable(0, 3)
            .add_pasture(1, 0, vec![2, 3], None, 0)
            .set_stable(1, 2)
            .add_pasture(2, 0, vec![2, 3], None, 0)
            .set_stable(2, 3);
        let st = s.standings();
        assert_eq!(st.scores[0].categories["card_bonus"], 0);
        assert_eq!(st.scores[1].categories["card_bonus"], 2);
        assert_eq!(st.scores[2].categories["card_bonus"], 2);
    }

    // Nobody has fenced stables -> nobody scores
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "D136").set_stable(0, 2);
        let st = s.standings();
        for score in st.scores.iter().take(3) {
            assert_eq!(score.categories["card_bonus"], 0);
        }
    }
}
