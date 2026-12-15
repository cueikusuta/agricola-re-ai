//! Tests for B052 成育農場 (Growing Farm).
//! Printed: minor improvement, cost 2 clay + 1 reed, 2 points;
//! prerequisite: pasture count >= completed rounds (round - 1);
//! on play gain food equal to the current round number.
use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Pasture, Player};
use std::collections::{BTreeMap, BTreeSet};

fn b052_def() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B052".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2), (Good::Reed, 1)],
        points: 2,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::PastureCountAtLeastCompletedRounds,
            },
            CardEffect::OnPlayGainAmountEqualRound { good: Good::Food },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn dispatch_b052(set: &CardSet, pastures: usize, round: u8) -> Result<u32, String> {
    let mut owner = Player::new(0, 0);
    owner.supply.set(Good::Clay, 2);
    owner.supply.set(Good::Reed, 1);
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["B052".to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![owner, Player::new(1, 0)];
    for _ in 0..pastures {
        players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
    }
    players[0].played_cards.push("B052".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "B052",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true, // is_improvement_action
    )
    .map(|_| players[0].supply.food)
}

#[test]
fn b052_registered_in_band_b() {
    let set = agricola_re_ai::cards::verified_band_b_cards();
    let card = set
        .iter()
        .find(|c| c.id == "B052")
        .expect("B052 registered");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.points, 2);
    assert_eq!(card.cost, vec![(Good::Clay, 2), (Good::Reed, 1)]);
}

#[test]
fn b052_prereq_pasture_count_vs_completed_rounds() {
    let set = CardSet {
        definitions: vec![b052_def()],
    };
    // round 4 -> 3 completed rounds: 2 pastures insufficient, 3 sufficient
    assert!(dispatch_b052(&set, 2, 4).is_err());
    assert!(dispatch_b052(&set, 3, 4).is_ok());
    // round 1 -> 0 completed rounds: 0 pastures sufficient
    assert!(dispatch_b052(&set, 0, 1).is_ok());
}

#[test]
fn b052_gain_food_equal_current_round() {
    let set = CardSet {
        definitions: vec![b052_def()],
    };
    assert_eq!(dispatch_b052(&set, 3, 4).unwrap(), 4);
    assert_eq!(dispatch_b052(&set, 5, 1).unwrap(), 1);
    assert_eq!(dispatch_b052(&set, 6, 7).unwrap(), 7);
}
