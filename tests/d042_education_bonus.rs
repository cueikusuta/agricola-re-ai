//! D042 教育手当 (Education Bonus): after the owner plays their 1st/2nd/3rd/
//! 4th/5th/6th occupation OF THE GAME they immediately get 1 grain / 1 clay /
//! 1 reed / 1 stone / 1 vegetable / 1 field respectively, and occupations
//! played before the card entered play are never paid retroactively (BGA wiki
//! D042 = https://agricola.cloudfree.jp/?p=2879; the published English row
//! reads the same table and adds "(not retroactively)").
//!
//! The reward is keyed to the game-wide occupation ordinal, so the after-play
//! scan has to count the occupations already played as well as the one just
//! played. These dispatcher cases mirror `data/bga-card-tests/D042.json`
//! (D042-cost-prereq) and pin the ordinal table.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    can_play, verified_band_d_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Improvement, Player};
use std::collections::{BTreeMap, BTreeSet};

fn occupation(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn d042_set() -> CardSet {
    let mut definitions: Vec<CardDefinition> = verified_band_d_cards()
        .into_iter()
        .filter(|card| card.id == "D042")
        .collect();
    assert_eq!(definitions.len(), 1, "D042 must be defined in band D");
    for id in ["OCC1", "OCC2", "OCC3", "OCC4", "OCC5", "OCC6", "OCC7"] {
        definitions.push(occupation(id));
    }
    CardSet { definitions }
}

/// Play `new_card` while the seat already has `cards_before` in the played
/// area. The engine moves the card into the played area before the play
/// dispatcher scans, so `played_cards` already ends with `new_card`.
fn play_card(set: &CardSet, cards_before: &[&str], new_card: &str) -> Player {
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards = cards_before.iter().map(|id| (*id).to_owned()).collect();
    players[0].played_cards.push(new_card.to_owned());
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        new_card,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_play must succeed");
    players.remove(0)
}

#[test]
fn d042_second_occupation_pays_clay_including_pre_card_occupations() {
    // The ordinal is the game-wide count: the occupation already played
    // before D042 still makes the next one the 2nd, whose row pays 1 clay.
    let set = d042_set();
    let player = play_card(&set, &["D042", "OCC1"], "OCC2");
    assert_eq!(
        player.supply.clay, 1,
        "the 2nd occupation of the game pays 1 clay"
    );
    assert_eq!(
        player.supply.grain, 0,
        "the 1st-occupation row must not pay retroactively"
    );
}

#[test]
fn d042_fifth_occupation_pays_one_vegetable() {
    let set = d042_set();
    let player = play_card(&set, &["D042", "OCC1", "OCC2", "OCC3", "OCC4"], "OCC5");
    assert_eq!(player.supply.vegetable, 1);
    assert_eq!(player.supply.stone, 0, "only the matching row pays");
}

#[test]
fn d042_sixth_occupation_pays_one_field_not_a_vegetable() {
    // The published table's 6th row is 1 field (畑1), not the vegetable the
    // older 7-row version of the card granted.
    let set = d042_set();
    let before = ["D042", "OCC1", "OCC2", "OCC3", "OCC4", "OCC5"];
    let player = play_card(&set, &before, "OCC6");
    assert_eq!(player.fields(), 1, "the 6th occupation pays 1 field");
    assert_eq!(player.supply.vegetable, 0);
    assert_eq!(player.supply.stone, 0);
    assert_eq!(player.supply.clay, 0);
}

#[test]
fn d042_seventh_occupation_pays_nothing() {
    let set = d042_set();
    let before = ["D042", "OCC1", "OCC2", "OCC3", "OCC4", "OCC5", "OCC6"];
    let player = play_card(&set, &before, "OCC7");
    assert_eq!(player.fields(), 0, "the table stops at the 6th occupation");
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.clay, 0);
    assert_eq!(player.supply.reed, 0);
    assert_eq!(player.supply.stone, 0);
    assert_eq!(player.supply.vegetable, 0);
}

#[test]
fn d042_occupations_played_before_the_card_are_not_retroactive() {
    // D042 enters play only after three occupations: the 3rd row pays 1 reed
    // and neither of the already-played 1st/2nd rows pays anything.
    let set = d042_set();
    let player = play_card(&set, &["OCC1", "OCC2", "D042"], "OCC3");
    assert_eq!(player.supply.reed, 1);
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.clay, 0);
}

#[test]
fn d042_cost_and_prerequisite_match_the_printed_card() {
    let set = d042_set();
    let card = set
        .definition("D042")
        .expect("D042 must be in the set")
        .clone();
    assert_eq!(card.cost, vec![(Good::Food, 1)], "printed cost is 1 food");
    assert_eq!(card.points, 0);
    assert_eq!(card.kind, CardKind::MinorImprovement);

    // "進歩2": two improvements in front are required.
    let mut player = Player::new(0, 1);
    assert!(
        !can_play(&set, &card, &player, 0),
        "no improvement in front must block the play"
    );
    player.improvements = vec![Improvement::Fireplace2, Improvement::Well];
    assert!(
        can_play(&set, &card, &player, 0),
        "two improvements satisfy the printed prerequisite"
    );
    player.supply.food = 0;
    assert!(
        !can_play(&set, &card, &player, 0),
        "the 1-food cost is still required"
    );
}

#[test]
fn d042_is_reachable_through_the_default_registry() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry must build");
    assert!(
        registry.get_by_external("D042").is_some(),
        "D042 must be registered from verified_band_d_cards"
    );
}
