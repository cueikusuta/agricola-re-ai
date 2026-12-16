//! Tests for C136 牧場長 (Ranch Provost): the on-play remaining-rounds wood
//! table and the cross-player single-pasture capacity end bonus.
//!
//! C136 is a free occupation with 0 printed points, playable at 3+ players
//! only (Consul Dirigens number range, eligible_2 = no). On play, the printed
//! wood table is expressed as three `OnPlayGainIfRemainingRounds` rows
//! (3 -> 2, 6 -> 3, 9 -> 4 wood); the remaining-rounds count is `15 - round`,
//! and exactly one row can match, so a single play grants at most one wood
//! amount. At final scoring, every player tied for the highest
//! single-pasture livestock capacity (the capacity of ONE fenced pasture, not
//! the sum over pastures and not the animals standing in them) gains 3 bonus
//! points; that rule compares the whole player table, so it is resolved by
//! `cards::highest_capacity_cross_player_bonuses` and wired into
//! `score::standings_with_cards`.
//!
//! Covers registry reachability, vocabulary shape, prerequisite gating, the
//! dispatcher route (`card_events::dispatch_play`) for every printed row plus
//! off-table rows, and the four BGA test contracts
//! (`data/bga-card-tests/C136.json`): C136-normal / C136-early-play /
//! C136-late-play / C136-scoring-highest-capacity.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    end_game_bonus, verified_band_c_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
    CardSet, PostPlayDestination, ScoreBonusRule,
};
use agricola_re_ai::model::{Animal, Good, Player};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::standings_with_cards;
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

fn c136_card() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C136")
        .expect("C136 must be defined in verified_band_c_cards")
}

fn c136_set() -> CardSet {
    CardSet {
        definitions: vec![
            c136_card(),
            occ_def("occ1"),
            occ_def("occ2"),
            occ_def("occ3"),
        ],
    }
}

fn player() -> Player {
    Player::new(0, 0)
}

/// Build a player whose single pasture covers `cells` cells with `stables`
/// stables marked on its first cells.
fn player_with_pasture(index: usize, pasture_id: u8, cells: usize, stables: u32) -> Player {
    let mut p = Player::new(index, 0);
    let pasture = agricola_re_ai::model::Pasture {
        id: pasture_id,
        cells: (0..cells).collect(),
        animal: Some(Animal::Sheep),
        quantity: 0,
    };
    for cell in pasture.cells.iter().take(stables as usize) {
        p.farm[*cell].stable = true;
    }
    p.pastures.push(pasture);
    p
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

fn assert_no_goods(player: &Player) {
    for candidate in ALL_GOODS {
        assert_eq!(
            player.supply.get(candidate),
            0,
            "non-matching remaining rounds must not grant {candidate:?}"
        );
    }
}

fn dispatch_c136(set: &CardSet, player: &mut Player, round: u8) {
    let card = set.definition("C136").expect("C136 missing from test set");
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|error| panic!("pay C136 cost: {error}"));
    }

    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["C136".to_owned()], vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0), Player::new(2, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("C136".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "C136",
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
    .unwrap_or_else(|error| panic!("dispatch_play C136: {error}"));
    assert!(pending.is_none(), "C136 must not create a pending decision");
    *player = players[0].clone();
}

#[test]
fn c136_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C136").expect("C136 must have a CardId");
    let card = registry.get(card_id).expect("C136 must be retrievable");
    assert_eq!(card.external_id, "C136");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::OnPlayGainIfRemainingRounds { .. })));
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::EndGameBonus { .. })));
}

#[test]
fn c136_band_definition_matches_printed_table() {
    let card = c136_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);

    // 3+ players only (Consul Dirigens number range for C136).
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        })
    ));

    // On-play remaining-rounds table rows: 3 -> 2, 6 -> 3, 9 -> 4 wood.
    let rows: Vec<(u8, Good, u32)> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::OnPlayGainIfRemainingRounds {
                remaining_rounds,
                good,
                amount,
            } => {
                assert_eq!(effect.public_tag(), "on_play_gain_if_remaining_rounds");
                Some((*remaining_rounds, *good, *amount))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        vec![(3, Good::Wood, 2), (6, Good::Wood, 3), (9, Good::Wood, 4),]
    );

    // End-scoring rule: shared highest single-pasture capacity.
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
        ScoreBonusRule::HighestAnimalCapacity
    ));
}

/// C136-normal (`data/bga-card-tests/C136.json`): the 3-rounds-remaining row
/// grants 2 wood (round 12 -> 15 - 12 = 3 remaining).
#[test]
fn c136_normal_remaining_rounds_3_gains_2_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 12);
    assert_only_wood(&p, 2);
}

#[test]
fn c136_dispatcher_remaining_rounds_6_gains_3_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 9 -> remaining_rounds = 15 - 9 = 6
    dispatch_c136(&set, &mut p, 9);
    assert_only_wood(&p, 3);
}

/// C136-early-play: the 9-rounds-remaining row grants 4 wood (round 6 ->
/// 15 - 6 = 9 remaining).
#[test]
fn c136_early_play_remaining_rounds_9_gains_4_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 6);
    assert_only_wood(&p, 4);
}

/// C136-late-play: 2 rounds remaining is not in the printed table, so no wood
/// is granted. (The stored contract's `notes` already state 0 wood; only its
/// `expected.wood` value contradicted that, resolved here in favour of the
/// printed table, per the card text 3/6/9 -> 2/3/4.)
#[test]
fn c136_late_play_remaining_rounds_2_gains_no_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 13 -> remaining_rounds = 15 - 13 = 2 (not in the table)
    dispatch_c136(&set, &mut p, 13);
    assert_no_goods(&p);
}

#[test]
fn c136_not_triggered_remaining_rounds_5_gains_nothing() {
    let set = c136_set();
    let mut p = player();
    // Round 10 -> remaining_rounds = 15 - 10 = 5 (not in the table)
    dispatch_c136(&set, &mut p, 10);
    assert_no_goods(&p);
}

#[test]
fn c136_not_triggered_remaining_rounds_14_gains_nothing() {
    let set = c136_set();
    let mut p = player();
    // Round 1 -> remaining_rounds = 15 - 1 = 14 (not in the table)
    dispatch_c136(&set, &mut p, 1);
    assert_no_goods(&p);
}

/// C136-scoring-highest-capacity: players 2 and 3 tie for the highest
/// single-pasture capacity (10), so each gets 3 bonus points while players 1
/// and 4 (8 and 5) get none.
#[test]
fn c136_scoring_highest_capacity_ties_share_three_points() {
    let set = c136_set();
    // Single-pasture capacities: 2 cells = 4, ..., 5 cells = 10.
    let mut players = vec![
        player_with_pasture(0, 0, 4, 0), // capacity 8
        player_with_pasture(1, 0, 5, 0), // capacity 10
        player_with_pasture(2, 0, 5, 0), // capacity 10 (tie)
        player_with_pasture(3, 0, 2, 0), // capacity 4
    ];
    for p in &mut players {
        p.played_cards.push("C136".to_owned());
    }
    let standings = {
        let _ps = &players;
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 3, 3, 0]);
}

/// Only card holders can score, and the maximum is taken over the whole table:
/// the capacity leader without the card gets nothing, and a holder that is not
/// the leader gets nothing either.
#[test]
fn c136_scoring_requires_the_card_and_the_lead() {
    let set = c136_set();
    let mut players = vec![
        player_with_pasture(0, 0, 5, 0), // capacity 10, no C136
        player_with_pasture(1, 0, 2, 0), // capacity 4, holds C136
    ];
    players[1].played_cards.push("C136".to_owned());
    let standings = {
        let _ps = &players;
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 0]);
}

/// The capacity of ONE fenced pasture is compared, not the sum over the
/// player's pastures: two pastures of capacity 4 each (sum 8) lose against a
/// single pasture of capacity 6.
#[test]
fn c136_scoring_counts_one_pasture_not_the_sum() {
    let set = c136_set();
    let mut split = Player::new(0, 0);
    split.pastures.push(agricola_re_ai::model::Pasture {
        id: 0,
        cells: vec![0, 1],
        animal: Some(Animal::Sheep),
        quantity: 0,
    });
    split.pastures.push(agricola_re_ai::model::Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 0,
    });
    split.played_cards.push("C136".to_owned());
    let mut single = player_with_pasture(1, 0, 3, 0); // capacity 6
    single.played_cards.push("C136".to_owned());
    let standings = {
        let _ps = &[split, single];
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 3]);
}

/// Stables double a pasture's capacity: 3 cells with one stable (12) beat
/// 5 cells without stables (10).
#[test]
fn c136_scoring_stables_multiply_the_capacity() {
    let set = c136_set();
    let mut stabled = player_with_pasture(0, 0, 3, 1); // 2*3*2 = 12
    stabled.played_cards.push("C136".to_owned());
    let mut plain = player_with_pasture(1, 0, 5, 0); // capacity 10
    plain.played_cards.push("C136".to_owned());
    let standings = {
        let _ps = &[stabled, plain];
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![3, 0]);
}

/// With no pasture anywhere, nobody is "the player with the most capacity in
/// one fenced pasture", so holders score nothing.
#[test]
fn c136_scoring_without_pastures_grants_nothing() {
    let set = c136_set();
    let mut players: Vec<Player> = (0..3).map(|index| Player::new(index, 0)).collect();
    for p in &mut players {
        p.played_cards.push("C136".to_owned());
    }
    let standings = {
        let _ps = &players;
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 0, 0]);
}

/// The single-player projection cannot compare tables, so it returns 0 for the
/// rule; the whole-player comparison in `standings_with_cards` is what awards
/// the 3 points (documents the split, not a scoring bug).
#[test]
fn c136_per_player_projection_returns_zero_for_cross_player_rule() {
    let set = c136_set();
    let mut holder = player_with_pasture(0, 0, 5, 0); // capacity 10
    holder.played_cards.push("C136".to_owned());
    let mut other = player_with_pasture(1, 0, 2, 0); // capacity 4
    other.played_cards.push("C136".to_owned());

    assert_eq!(
        end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&holder, 0)),
        0
    );

    let standings = {
        let _ps = &[holder, other];
        let _inputs: Vec<_> = _ps
            .iter()
            .map(|p| agricola_re_ai::score::ScoringInput::new(p, 0))
            .collect();
        standings_with_cards(&_inputs, &set).unwrap()
    };
    assert_eq!(
        *standings.scores[0]
            .categories
            .get("card_bonus")
            .unwrap_or(&0),
        3
    );
    assert_eq!(
        *standings.scores[1]
            .categories
            .get("card_bonus")
            .unwrap_or(&0),
        0
    );
}
