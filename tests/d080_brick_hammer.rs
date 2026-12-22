//! D080 レンガハンマー (Brick Hammer), Issue #2189.
//!
//! Printed cost: 1 wood OR 1 food, recorded as a `PlayCost` choice (there is no
//! separate base cost). Effect: every time the OWNER plays a minor improvement
//! or builds a major improvement whose PRINTED cost contains at least 2 clay,
//! the owner gains 1 stone afterwards. Contract:
//! `data/bga-card-tests/D080.json`.
//!
//! The judgment is printed-cost only (Issue #2583), never what was paid
//! (Issue #2584): a choice-cost minor whose clay branch is 2 counts even when
//! the wood branch is paid, and a major counts at its printed cost.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, PlayCostAtom, PlayCostExpr, PostPlayDestination,
};
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Improvement, RoundCard, Space};
use harness::Scenario;

/// Minor improvement with a fixed printed cost and no effect of its own.
fn plain_minor(id: &str, cost: Vec<(Good, u32)>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::MinorImprovement,
        cost,
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Minor improvement whose printed cost is a choice of wood or clay: the same
/// shape as A064's 「木材1とレンガ4、または石材2」.
fn choice_minor(id: &str, wood: u32, clay: u32) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlayCost {
            expr: PlayCostExpr::OneOf {
                options: vec![
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Wood,
                            amount: wood,
                        },
                    },
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Clay,
                            amount: clay,
                        },
                    },
                ],
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

const CLAY_TWO: &str = "T080_CLAY_TWO";
const CLAY_ONE: &str = "T080_CLAY_ONE";
const CLAY_TWO_OTHER: &str = "T080_CLAY_TWO_OTHER";
const WOOD_OR_CLAY_TWO: &str = "T080_WOOD_OR_CLAY_TWO";

fn minor(card: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card.into(),
    }
}

#[test]
fn d080_play_cost_is_one_wood_or_one_food() {
    // Wood branch: 1 wood is charged.
    let mut s = Scenario::new(2);
    s.set_round(1).give_hand_card(0, "D080");
    s.set_good(0, Good::Wood, 1).set_good(0, Good::Food, 0);
    let stone_before = s.good(0, Good::Stone);
    s.must_apply(Space::MeetingPlace, minor("D080"));
    assert!(s.player(0).played_cards.iter().any(|id| id == "D080"));
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.good(0, Good::Food), 0);
    // Playing D080 is itself an improvement play, but its printed cost is wood
    // or food, never clay, so it never feeds its own stone gain.
    assert_eq!(s.good(0, Good::Stone), stone_before);

    // Food branch: with no wood, the second printed option pays 1 food.
    let mut s = Scenario::new(2);
    s.set_round(1).give_hand_card(0, "D080");
    s.set_good(0, Good::Wood, 0).set_good(0, Good::Food, 2);
    s.must_apply(Space::MeetingPlace, minor("D080"));
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.good(0, Good::Food), 1);

    // Neither branch affordable: the play is rejected and nothing changes.
    let mut s = Scenario::new(2);
    s.set_round(1).give_hand_card(0, "D080");
    s.set_good(0, Good::Wood, 0).set_good(0, Good::Food, 0);
    let before = s.game.save_json().expect("serialize");
    assert!(
        s.play_minor("D080").is_err(),
        "an unpayable choice cost must reject the play"
    );
    assert_eq!(s.game.save_json().expect("serialize"), before);
}

#[test]
fn d080_minor_with_two_printed_clay_grants_one_stone() {
    let mut s = Scenario::with_extra_cards(2, vec![plain_minor(CLAY_TWO, vec![(Good::Clay, 2)])]);
    s.set_round(1).place_played_card(0, "D080");
    s.give_hand_card(0, CLAY_TWO);
    s.set_good(0, Good::Clay, 2);
    let stone_before = s.good(0, Good::Stone);
    s.must_apply(Space::MeetingPlace, minor(CLAY_TWO));
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), stone_before + 1);

    // The granted stone survives a save/load round trip.
    let bytes = s.game.save_json().expect("serialize");
    let restored = agricola_re_ai::model::Game::load_json(&bytes).expect("load");
    assert_eq!(restored.save_json().expect("serialize"), bytes);
}

#[test]
fn d080_minor_with_one_printed_clay_grants_nothing() {
    let mut s = Scenario::with_extra_cards(2, vec![plain_minor(CLAY_ONE, vec![(Good::Clay, 1)])]);
    s.set_round(1).place_played_card(0, "D080");
    s.give_hand_card(0, CLAY_ONE);
    s.set_good(0, Good::Clay, 1);
    let stone_before = s.good(0, Good::Stone);
    s.must_apply(Space::MeetingPlace, minor(CLAY_ONE));
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), stone_before);
}

#[test]
fn d080_choice_cost_minor_counts_its_printed_clay_branch() {
    let mut s = Scenario::with_extra_cards(2, vec![choice_minor(WOOD_OR_CLAY_TWO, 2, 2)]);
    s.set_round(1).place_played_card(0, "D080");
    s.give_hand_card(0, WOOD_OR_CLAY_TWO);
    // Pay the WOOD branch: the printed clay branch (2 clay) still counts.
    s.set_good(0, Good::Wood, 2).set_good(0, Good::Clay, 0);
    let stone_before = s.good(0, Good::Stone);
    s.must_apply(Space::MeetingPlace, minor(WOOD_OR_CLAY_TWO));
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.good(0, Good::Stone), stone_before + 1);
}

#[test]
fn d080_major_improvement_uses_its_printed_clay() {
    // Fireplace (printed 2 clay) grants the stone ...
    let mut s = Scenario::new(2);
    s.set_round(4)
        .reveal_round_card(RoundCard::MajorImprovement);
    s.place_played_card(0, "D080");
    s.set_good(0, Good::Clay, 2);
    let stone_before = s.good(0, Good::Stone);
    s.must_apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    assert!(s.player(0).improvements.contains(&Improvement::Fireplace2));
    assert_eq!(s.good(0, Good::Stone), stone_before + 1);

    // ... while Stone Oven (printed 1 clay, 3 stone) does not.
    let mut s = Scenario::new(2);
    s.set_round(4)
        .reveal_round_card(RoundCard::MajorImprovement);
    s.place_played_card(0, "D080");
    s.set_good(0, Good::Clay, 1).set_good(0, Good::Stone, 3);
    s.must_apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::StoneOven,
            instant_bake: 0,
        },
    );
    assert!(s.player(0).improvements.contains(&Improvement::StoneOven));
    assert_eq!(s.good(0, Good::Stone), 0);
}

#[test]
fn d080_opponent_improvements_never_trigger_the_owner_gain() {
    let mut s =
        Scenario::with_extra_cards(2, vec![plain_minor(CLAY_TWO_OTHER, vec![(Good::Clay, 2)])]);
    s.set_round(1).place_played_card(0, "D080");
    s.give_hand_card(1, CLAY_TWO_OTHER);
    s.set_good(1, Good::Clay, 2);
    s.game.public.active_player = 1;
    let owner_stone = s.good(0, Good::Stone);
    s.must_apply(Space::MeetingPlace, minor(CLAY_TWO_OTHER));
    assert_eq!(s.good(1, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), owner_stone);
    assert_eq!(s.good(1, Good::Stone), 0);
}
