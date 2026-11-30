//! Tests for A135 家畜官 (Animal Reeve): on-play remaining-rounds wood table
//! and end-scoring all-animal-thresholds bonus.
//!
//! A135 costs nothing and prints 0 VP. On play, the owner gains wood by the
//! printed cumulative tier table for the rounds that have NOT started yet:
//! at least 1 -> 1, at least 3 -> 2, at least 6 -> 3, at least 9 -> 4 wood.
//! The count is the shared `cards::remaining_rounds` (14 - round). The Japanese
//! compendium's B136 entry, which prints the same table, maps rounds 12-13 to
//! 1 wood, 9-11 to 2, 6-8 to 3 and rounds before 6 to 4 — i.e. the tiers are
//! "at least", not exact matches, and the current round does not count.
//!
//! At end scoring, if the owner has at least 2 of EACH animal type (sheep,
//! boar, cattle), gain 1 point; at least 3 of each, gain 3 points; at least 4
//! of each, gain 5 points (only the lowest reached threshold scores, not
//! cumulative). Only available at 3+ players (MinimumPlayers(3) guard).
//!
//! The table is modelled as one `CardEffect::OnPlayGainByRemainingRounds`
//! effect, so one play grants exactly one tier amount.
//!
//! Covers registry reachability, vocabulary shape, prerequisite/cost gating,
//! and the dispatcher route (`card_events::dispatch_play`). The A135-normal,
//! A135-score, and A135-not-triggered spec contracts are exercised through the
//! real paths, together with the 0/1/9 boundaries and the no-stacking rule.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination, ScoreBonusRule,
};
use agricola_re_ai::model::{Animal, Good, Player};
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Food,
    Good::Grain,
    Good::Vegetable,
];

fn occ_def(id: &str) -> CardDefinition {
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

fn a135_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A135")
        .expect("A135 must be defined in verified_band_a_cards")
}

fn a135_set() -> CardSet {
    CardSet {
        definitions: vec![
            a135_card(),
            occ_def("occ1"),
            occ_def("occ2"),
            occ_def("occ3"),
        ],
    }
}

fn player_with_animals(sheep: u32, wild_boar: u32, cattle: u32) -> Player {
    let mut player = Player::new(0, 0);
    // Add animals to pastures. We use simple pastures on farm cells.
    // For testing purposes, we directly manipulate the animal counts.
    // The Player model tracks animals in pastures, so we add pastures.
    if sheep > 0 {
        player.pastures.push(agricola_re_ai::model::Pasture {
            id: 0,
            cells: vec![0, 1],
            animal: Some(Animal::Sheep),
            quantity: sheep,
        });
    }
    if wild_boar > 0 {
        player.pastures.push(agricola_re_ai::model::Pasture {
            id: 1,
            cells: vec![2, 3],
            animal: Some(Animal::Boar),
            quantity: wild_boar,
        });
    }
    if cattle > 0 {
        player.pastures.push(agricola_re_ai::model::Pasture {
            id: 2,
            cells: vec![4, 5],
            animal: Some(Animal::Cattle),
            quantity: cattle,
        });
    }
    player
}

fn assert_only_wood(player: &Player, amount: u32) {
    for candidate in ALL_GOODS {
        let expected = if candidate == Good::Wood { amount } else { 0 };
        assert_eq!(
            player.supply.get(candidate),
            expected,
            "expected only wood x{amount}, wrong amount for {candidate:?}"
        );
    }
}

fn dispatch_a135(set: &CardSet, player: &mut Player, round: u8) {
    let card = set.definition("A135").expect("A135 missing from test set");
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|error| panic!("pay A135 cost: {error}"));
    }

    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["A135".to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("A135".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "A135",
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
        true,
    )
    .unwrap_or_else(|error| panic!("dispatch_play A135: {error}"));
    assert!(pending.is_none(), "A135 must not create a pending decision");
    *player = players[0].clone();
}

#[test]
fn a135_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A135").expect("A135 must have a CardId");
    let card = registry.get(card_id).expect("A135 must be retrievable");
    assert_eq!(card.external_id, "A135");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::OnPlayGainByRemainingRounds { .. })));
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::EndGameBonus { .. })));
}

#[test]
fn a135_band_definition_matches_printed_table() {
    let card = a135_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);

    // Check MinimumPlayers(3) prerequisite
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        })
    ));

    // Check the single remaining-rounds tier table row set
    let tables: Vec<(Good, Vec<(u8, u32)>)> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
                assert_eq!(effect.public_tag(), "on_play_gain_by_remaining_rounds");
                Some((*good, rows.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        tables,
        vec![(Good::Wood, vec![(1, 1), (3, 2), (6, 3), (9, 4)])]
    );

    // Check end-scoring AllAnimalThresholds
    let bonus_rules: Vec<ScoreBonusRule> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::EndGameBonus { rule } => Some(*rule),
            _ => None,
        })
        .collect();
    assert_eq!(bonus_rules.len(), 1);
    assert!(matches!(
        bonus_rules[0],
        ScoreBonusRule::AllAnimalThresholds
    ));
}

#[test]
fn a135_round_8_has_6_rounds_not_started_and_gains_3_wood() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 8 -> rounds 9..14 not started = 6 -> 3 wood.
    dispatch_a135(&set, &mut player, 8);
    assert_only_wood(&player, 3);
}

#[test]
fn a135_mid_tier_round_11_gains_2_wood() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 11 -> 3 rounds not started -> 2 wood (not an exact 3/6/9 match:
    // the printed tiers are cumulative).
    dispatch_a135(&set, &mut player, 11);
    assert_only_wood(&player, 2);
}

#[test]
fn a135_round_12_gains_1_wood() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 12 -> 2 rounds not started -> 1 wood.
    dispatch_a135(&set, &mut player, 12);
    assert_only_wood(&player, 1);
}

#[test]
fn a135_round_1_gains_4_wood() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 1 -> 13 rounds not started -> 4 wood.
    dispatch_a135(&set, &mut player, 1);
    assert_only_wood(&player, 4);
}

#[test]
fn a135_round_5_first_4_wood_tier() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 5 -> 9 rounds not started (6..14) -> 4 wood.
    dispatch_a135(&set, &mut player, 5);
    assert_only_wood(&player, 4);
}

#[test]
fn a135_round_14_gains_nothing() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 14 -> no round left to start.
    dispatch_a135(&set, &mut player, 14);
    assert_only_wood(&player, 0);
}

#[test]
fn a135_scoring_all_animals_3_each_gains_3_points() {
    let set = a135_set();
    let mut player = player_with_animals(3, 3, 3);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 3, "3 of each animal should give 3 points");
}

#[test]
fn a135_scoring_all_animals_4_each_gains_5_points() {
    let set = a135_set();
    let mut player = player_with_animals(4, 4, 4);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 5, "4 of each animal should give 5 points");
}

#[test]
fn a135_scoring_all_animals_2_each_gains_1_point() {
    let set = a135_set();
    let mut player = player_with_animals(2, 2, 2);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 1, "2 of each animal should give 1 point");
}

#[test]
fn a135_not_triggered_sheep_2_boar_3_cattle_3_gains_1_point() {
    // Test case from spec: sheep=2, boar=3, cattle=3 -> min is 2 -> 1 point
    let set = a135_set();
    let mut player = player_with_animals(2, 3, 3);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 1, "min(2,3,3)=2 should give 1 point");
}

#[test]
fn a135_not_triggered_sheep_1_boar_3_cattle_3_gains_zero() {
    // If any animal < 2, score is 0
    let set = a135_set();
    let mut player = player_with_animals(1, 3, 3);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 0, "sheep=1 < 2 should give 0 points");
}

#[test]
fn a135_not_triggered_sheep_0_boar_0_cattle_0_gains_zero() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    player.played_cards.push("A135".to_owned());
    let points = agricola_re_ai::cards::end_game_bonus(&set, &player);
    assert_eq!(points, 0, "no animals should give 0 points");
}

#[test]
fn a135_requires_three_players() {
    let set = a135_set();
    let card = set.definition("A135").expect("A135 missing from test set");
    // can_play doesn't check MinimumPlayers (no player count context);
    // the 3+ player guard is enforced at the game setup/deal level.
    // Here we verify the prerequisite is present in the card definition.
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )),
        "A135 must have MinimumPlayers(3) prerequisite"
    );
}

#[test]
fn a135_tier_rows_do_not_stack() {
    // Round 11 -> 3 rounds not started: only the 3+ tier pays 2 wood; the
    // 1+ tier must not add another wood.
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    dispatch_a135(&set, &mut player, 11);
    assert_eq!(player.supply.get(Good::Wood), 2, "exactly one tier applies");
    assert_eq!(player.supply.get(Good::Clay), 0, "no other goods granted");
}

#[test]
fn a135_remaining_rounds_uses_the_shared_14_round_count() {
    // Guards the shared helper, not just A135: round 12 has two rounds left
    // (13 and 14), matching the BGA A033 note "12R -> 2 points".
    assert_eq!(agricola_re_ai::cards::remaining_rounds(12), 2);
    assert_eq!(agricola_re_ai::cards::remaining_rounds(1), 13);
    assert_eq!(agricola_re_ai::cards::remaining_rounds(14), 0);
}
