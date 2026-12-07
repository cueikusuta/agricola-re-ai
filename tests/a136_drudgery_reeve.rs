//! Tests for A136 監督官 (Drudgery Reeve): on-play remaining-rounds wood table
//! and the end-scoring all-building-resources threshold bonus.
//!
//! A136 costs nothing and prints 0 VP. On play, the owner gains wood by the
//! printed cumulative tier table for the complete rounds that have NOT started
//! yet (`cards::remaining_rounds(round) = 14 - round`):
//! - 9+ left (rounds 1..=5)  -> 4 wood
//! - 6..=8   (rounds 6..=8)  -> 3 wood
//! - 3..=5   (rounds 9..=11) -> 2 wood
//! - 0..=2   (rounds 12..=14)-> 0 wood
//!
//! At end scoring, the printed bonus reaches EVERY player (not only the card
//! owner): each player with at least 1/2/3 of each building resource (wood,
//! clay, reed, stone) receives 1/3/5 bonus points (single tier, the highest
//! reached threshold scores). The rule reads the full player table, so it is
//! evaluated in `player_scoring` (`score_with_cards_in_players`), never by the
//! owner-only `end_game_bonus` path. Only available at 3+ players
//! (`MinimumPlayers(3)` guard).
//!
//! The table is modelled as one `CardEffect::OnPlayGainByRemainingRounds`
//! effect, so one play grants at most one tier amount (never stacked).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    remaining_rounds, remaining_rounds_gain, verified_band_a_cards, CardDefinition, CardEffect,
    CardKind, CardRequirement, CardSet, PostPlayDestination, ScoreBonusRule,
};
use agricola_re_ai::model::{Good, Player};
use agricola_re_ai::player_scoring::score_with_cards_in_players;
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::score_with_cards;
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

const BUILDING_GOODS: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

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

fn a136_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A136")
        .expect("A136 must be defined in verified_band_a_cards")
}

fn a136_set() -> CardSet {
    CardSet {
        definitions: vec![
            a136_card(),
            occ_def("occ1"),
            occ_def("occ2"),
            occ_def("occ3"),
        ],
    }
}

fn player_with_building_resources(
    id: usize,
    wood: u32,
    clay: u32,
    reed: u32,
    stone: u32,
) -> Player {
    let mut player = Player::new(id, 0);
    player.supply.set(Good::Wood, wood);
    player.supply.set(Good::Clay, clay);
    player.supply.set(Good::Reed, reed);
    player.supply.set(Good::Stone, stone);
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

fn dispatch_a136(set: &CardSet, player: &mut Player, round: u8) {
    let card = set.definition("A136").expect("A136 missing from test set");
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|error| panic!("pay A136 cost: {error}"));
    }

    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["A136".to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("A136".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "A136",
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
    .unwrap_or_else(|error| panic!("dispatch_play A136: {error}"));
    assert!(pending.is_none(), "A136 must not create a pending decision");
    *player = players[0].clone();
}

#[test]
fn a136_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A136").expect("A136 must have a CardId");
    let card = registry.get(card_id).expect("A136 must be retrievable");
    assert_eq!(card.external_id, "A136");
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
fn a136_band_definition_matches_printed_table() {
    let card = a136_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);

    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        })
    ));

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
        vec![(Good::Wood, vec![(3, 2), (6, 3), (9, 4)])],
        "A136 prints 3/6/9+ rounds left -> 2/3/4 wood (no 1-round tier)"
    );

    let bonus_rules: Vec<ScoreBonusRule> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::EndGameBonus { rule } => Some(*rule),
            _ => None,
        })
        .collect();
    assert_eq!(
        bonus_rules,
        vec![ScoreBonusRule::AllBuildingResourcesThresholds]
    );
}

#[test]
fn a136_dispatcher_all_rounds_1_through_14_and_boundaries() {
    let set = a136_set();
    // (round, wood): R1..=R5 (9+ left) -> 4, R6..=R8 (6..=8) -> 3,
    // R9..=R11 (3..=5) -> 2, R12..=R14 (0..=2) -> 0.
    let expected: [(u8, u32); 14] = [
        (1, 4),
        (2, 4),
        (3, 4),
        (4, 4),
        (5, 4),
        (6, 3),
        (7, 3),
        (8, 3),
        (9, 2),
        (10, 2),
        (11, 2),
        (12, 0),
        (13, 0),
        (14, 0),
    ];
    for (round, wood) in expected {
        let mut player = Player::new(0, 0);
        dispatch_a136(&set, &mut player, round);
        assert_only_wood(&player, wood);
    }
}

#[test]
fn a136_tier_rows_do_not_stack() {
    let set = a136_set();
    let mut player = Player::new(0, 0);
    // Round 11 -> 3 remaining rounds: only the 3+ tier pays 2 wood (not 2+3+4).
    dispatch_a136(&set, &mut player, 11);
    assert_only_wood(&player, 2);

    // Round 5 -> 9 remaining: only the top tier pays 4 wood.
    let mut player = Player::new(0, 0);
    dispatch_a136(&set, &mut player, 5);
    assert_only_wood(&player, 4);
}

#[test]
fn a136_requires_three_players() {
    // Card definition carries the MinimumPlayers(3) prerequisite, so the
    // experimental pool offers it at 3/4 players but never at 2.
    use agricola_re_ai::cards::card_set_for_game;
    let card = a136_card();
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )),
        "A136 must have MinimumPlayers(3) prerequisite"
    );
    assert!(card_set_for_game(2, true).definition("A136").is_none());
    assert!(card_set_for_game(3, true).definition("A136").is_some());
    assert!(card_set_for_game(4, true).definition("A136").is_some());
}

#[test]
fn a136_scoring_all_players_at_thresholds() {
    // (min of each building resource, expected bonus): 0/1/2/3+ -> 0/1/3/5.
    let cases = [(0u32, 0i32), (1, 1), (2, 3), (3, 5), (4, 5), (7, 5)];
    for (each, expected_bonus) in cases {
        let cards = a136_set();
        let mut owner = player_with_building_resources(0, each, each, each, each);
        owner.played_cards.push("A136".to_owned());
        let other = player_with_building_resources(1, each, each, each, each);
        let players = vec![owner, other];
        for id in [0, 1] {
            assert_eq!(
                score_with_cards_in_players(&players, id, &cards).categories["card_bonus"],
                expected_bonus,
                "all {each} of every building resource should score {expected_bonus}"
            );
        }
    }
}

#[test]
fn a136_scoring_mixed_resources_take_the_minimum() {
    let cards = a136_set();
    // p0 holds A136; p1 has 3/3/3/2 (min 2 -> 3 pts), p2 has 2/2/2/0 (min 0).
    let mut p0 = player_with_building_resources(0, 1, 1, 1, 1);
    p0.played_cards.push("A136".to_owned());
    let p1 = player_with_building_resources(1, 3, 3, 3, 2);
    let p2 = player_with_building_resources(2, 2, 2, 2, 0);
    let players = vec![p0, p1, p2];
    assert_eq!(
        score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
        1
    );
    assert_eq!(
        score_with_cards_in_players(&players, 1, &cards).categories["card_bonus"],
        3
    );
    assert_eq!(
        score_with_cards_in_players(&players, 2, &cards).categories["card_bonus"],
        0
    );
}

#[test]
fn a136_scoring_reaches_players_without_the_card() {
    // The printed bonus applies to all players: p1 holds A136, p0 (a
    // non-holder) still collects its threshold points.
    let cards = a136_set();
    let p0 = player_with_building_resources(0, 2, 2, 2, 2);
    let mut p1 = player_with_building_resources(1, 0, 0, 0, 0);
    p1.played_cards.push("A136".to_owned());
    let players = vec![p0, p1];
    assert_eq!(
        score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
        3
    );
    assert_eq!(
        score_with_cards_in_players(&players, 1, &cards).categories["card_bonus"],
        0
    );
}

#[test]
fn a136_scoring_without_any_holder_is_zero() {
    let cards = a136_set();
    let players = vec![
        player_with_building_resources(0, 4, 4, 4, 4),
        player_with_building_resources(1, 3, 3, 3, 3),
    ];
    for id in [0, 1] {
        assert_eq!(
            score_with_cards_in_players(&players, id, &cards).categories["card_bonus"],
            0
        );
    }
}

#[test]
fn a136_owner_only_path_stays_zero() {
    // `end_game_bonus` stays owner-only for every rule: the cross-player rule
    // contributes nothing there, so the single-player path cannot double count.
    let cards = a136_set();
    let mut owner = player_with_building_resources(0, 3, 3, 3, 3);
    owner.played_cards.push("A136".to_owned());
    assert_eq!(
        agricola_re_ai::cards::end_game_bonus(&cards, &owner),
        0,
        "the owner-only end_game_bonus path must not award the cross-player rule"
    );
}

#[test]
fn a136_every_building_resource_column_is_required() {
    let cards = a136_set();
    for missing in BUILDING_GOODS {
        let mut owner = player_with_building_resources(0, 2, 2, 2, 2);
        owner.played_cards.push("A136".to_owned());
        owner.supply.set(missing, 0);
        let players = vec![owner];
        assert_eq!(
            score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
            0,
            "an empty {missing:?} column blocks the bonus"
        );
    }
}

#[test]
fn a136_single_player_score_with_cards_path_matches() {
    // The single-player convenience API delegates to the cross-player path
    // with a one-player table, so an owner-only call keeps working.
    let cards = a136_set();
    let mut owner = player_with_building_resources(0, 2, 2, 2, 2);
    owner.played_cards.push("A136".to_owned());
    let scored = score_with_cards(&owner, &cards);
    assert_eq!(scored.categories["card_bonus"], 3);
    assert_eq!(scored.total, agricola_re_ai::score::score(&owner).total + 3);

    let non_holder = player_with_building_resources(1, 4, 4, 4, 4);
    let scored = score_with_cards(&non_holder, &cards);
    assert_eq!(scored.categories["card_bonus"], 0);
}

#[test]
fn a136_shared_remaining_rounds_helpers_and_validation() {
    assert_eq!(remaining_rounds(1), 13);
    assert_eq!(remaining_rounds(5), 9);
    assert_eq!(remaining_rounds(8), 6);
    assert_eq!(remaining_rounds(11), 3);
    assert_eq!(remaining_rounds(12), 2);
    assert_eq!(remaining_rounds(14), 0);
    assert_eq!(remaining_rounds(15), 0);

    // The printed A136 table: out-of-order rows still pick the highest
    // reached threshold and grant nothing below the 3-round tier.
    let rows = [(9, 4), (3, 2), (6, 3)];
    assert_eq!(remaining_rounds_gain(&rows, 0), 0);
    assert_eq!(remaining_rounds_gain(&rows, 1), 0);
    assert_eq!(remaining_rounds_gain(&rows, 2), 0);
    assert_eq!(remaining_rounds_gain(&rows, 3), 2);
    assert_eq!(remaining_rounds_gain(&rows, 5), 2);
    assert_eq!(remaining_rounds_gain(&rows, 6), 3);
    assert_eq!(remaining_rounds_gain(&rows, 8), 3);
    assert_eq!(remaining_rounds_gain(&rows, 9), 4);
    assert_eq!(remaining_rounds_gain(&rows, 13), 4);
}
