//! Tests for A135 家畜官 (Animal Reeve): on-play remaining-rounds wood table
//! and end-scoring all-animal-thresholds bonus.
//!
//! A135 costs nothing and prints 0 VP. On play, the owner gains wood by the
//! printed cumulative tier table for the complete rounds that have NOT started
//! yet (`cards::remaining_rounds(round) = 14 - round`):
//! - 9+ left (rounds 1..=5)  -> 4 wood
//! - 6..=8   (rounds 6..=8)  -> 3 wood
//! - 3..=5   (rounds 9..=11) -> 2 wood
//! - 1..=2   (rounds 12..=13)-> 1 wood
//! - 0 left  (round 14)      -> 0 wood
//!
//! At end scoring, at least 2 of EACH animal type (sheep, boar, cattle) gives
//! 1 point; at least 3 gives 3 points; at least 4 gives 5 points (only the
//! highest reached threshold scores, not cumulative). Note: printed text awards
//! every qualifying player ("each player"); `AllAnimalThresholds` currently
//! scores the owner only pending cross-player scoring support (PR #726 /
//! Issue #576). Only available at 3+ players (`MinimumPlayers(3)` guard).
//!
//! The table is modelled as one `CardEffect::OnPlayGainByRemainingRounds`
//! effect, so one play grants at most one tier amount (never stacked).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    remaining_rounds, remaining_rounds_gain, verified_band_a_cards, CardDefinition, CardEffect,
    CardKind, CardRequirement, CardSet, PostPlayDestination, ScoreBonusRule,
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
        vec![(Good::Wood, vec![(1, 1), (3, 2), (6, 3), (9, 4)])]
    );

    let bonus_rules: Vec<ScoreBonusRule> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::EndGameBonus { rule } => Some(*rule),
            _ => None,
        })
        .collect();
    assert_eq!(bonus_rules, vec![ScoreBonusRule::AllAnimalThresholds]);
}

#[test]
fn a135_dispatcher_all_rounds_1_through_14_and_boundaries() {
    let set = a135_set();
    let expected: [(u8, u32); 14] = [
        (1, 4),
        (2, 4),
        (3, 4),
        (4, 4),
        (5, 4), // 9 left -> 4 wood
        (6, 3), // 8 left -> 3 wood
        (7, 3), // 7 left -> 3 wood
        (8, 3), // 6 left -> 3 wood (A135-normal)
        (9, 2), // 5 left -> 2 wood
        (10, 2), // 4 left -> 2 wood
        (11, 2), // 3 left -> 2 wood
        (12, 1), // 2 left -> 1 wood
        (13, 1), // 1 left -> 1 wood
        (14, 0), // 0 left -> 0 wood
    ];
    for (round, wood) in expected {
        let mut player = player_with_animals(0, 0, 0);
        dispatch_a135(&set, &mut player, round);
        assert_only_wood(&player, wood);
    }
}

#[test]
fn a135_scoring_all_animals_3_each_gains_3_points() {
    let set = a135_set();
    let mut player = player_with_animals(3, 3, 3);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 3);
}

#[test]
fn a135_scoring_all_animals_4_each_gains_5_points() {
    let set = a135_set();
    let mut player = player_with_animals(4, 4, 4);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 5);
}

#[test]
fn a135_scoring_all_animals_2_each_gains_1_point() {
    let set = a135_set();
    let mut player = player_with_animals(2, 2, 2);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 1);
}

#[test]
fn a135_not_triggered_sheep_2_boar_3_cattle_3_gains_1_point() {
    let set = a135_set();
    let mut player = player_with_animals(2, 3, 3);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 1);
}

#[test]
fn a135_not_triggered_sheep_1_boar_3_cattle_3_gains_zero() {
    let set = a135_set();
    let mut player = player_with_animals(1, 3, 3);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 0);
}

#[test]
fn a135_not_triggered_sheep_0_boar_0_cattle_0_gains_zero() {
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    player.played_cards.push("A135".to_owned());
    assert_eq!(agricola_re_ai::cards::end_game_bonus(&set, &player), 0);
}

#[test]
fn a135_requires_three_players() {
    let set = a135_set();
    let card = set.definition("A135").expect("A135 missing from test set");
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
    let set = a135_set();
    let mut player = player_with_animals(0, 0, 0);
    // Round 11 -> 3 remaining rounds: only the 3+ tier pays 2 wood (not 1+2).
    dispatch_a135(&set, &mut player, 11);
    assert_only_wood(&player, 2);
}

#[test]
fn a135_shared_remaining_rounds_helpers_and_validation() {
    assert_eq!(remaining_rounds(1), 13);
    assert_eq!(remaining_rounds(5), 9);
    assert_eq!(remaining_rounds(8), 6);
    assert_eq!(remaining_rounds(11), 3);
    assert_eq!(remaining_rounds(12), 2);
    assert_eq!(remaining_rounds(13), 1);
    assert_eq!(remaining_rounds(14), 0);
    assert_eq!(remaining_rounds(15), 0);

    // Out-of-order rows still pick the highest reached threshold.
    let rows = [(9, 4), (1, 1), (6, 3), (3, 2)];
    assert_eq!(remaining_rounds_gain(&rows, 0), 0);
    assert_eq!(remaining_rounds_gain(&rows, 1), 1);
    assert_eq!(remaining_rounds_gain(&rows, 2), 1);
    assert_eq!(remaining_rounds_gain(&rows, 3), 2);
    assert_eq!(remaining_rounds_gain(&rows, 5), 2);
    assert_eq!(remaining_rounds_gain(&rows, 6), 3);
    assert_eq!(remaining_rounds_gain(&rows, 8), 3);
    assert_eq!(remaining_rounds_gain(&rows, 9), 4);
    assert_eq!(remaining_rounds_gain(&rows, 13), 4);

    // Sibling 3/6/9 -> 2/3/4 table (A136/C136/D135/D136) returns 0 for 1..=2.
    let sibling_rows = [(3, 2), (6, 3), (9, 4)];
    assert_eq!(remaining_rounds_gain(&sibling_rows, 2), 0);
    assert_eq!(remaining_rounds_gain(&sibling_rows, 3), 2);

    // Empty, zero-amount, and out-of-range tables are rejected by CardSet::validate.
    let bad_empty = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "BAD1".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainByRemainingRounds {
                good: Good::Wood,
                rows: vec![],
            }],
            post_play: PostPlayDestination::PlayedArea,
        }],
    };
    assert_eq!(
        bad_empty.validate(2).unwrap_err(),
        "unsupported card cost, points, or effect"
    );

    let bad_zero = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "BAD2".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainByRemainingRounds {
                good: Good::Wood,
                rows: vec![(1, 0), (3, 2)],
            }],
            post_play: PostPlayDestination::PlayedArea,
        }],
    };
    assert_eq!(
        bad_zero.validate(2).unwrap_err(),
        "unsupported card cost, points, or effect"
    );

    let bad_over = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "BAD3".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainByRemainingRounds {
                good: Good::Wood,
                rows: vec![(1, 1), (9, 31)],
            }],
            post_play: PostPlayDestination::PlayedArea,
        }],
    };
    assert_eq!(
        bad_over.validate(2).unwrap_err(),
        "unsupported card cost, points, or effect"
    );
}
