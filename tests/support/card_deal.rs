//! Shared test helpers that decouple standard-deal contract checks from
//! card-effect scenario setup and round-deck order conditions (Issue #3408).
//!
//! Design goals:
//! 1. Standard-deal verification uses the real `card_set_for_game(players, true)`
//!    pool and `Game::with_cards`, scanning seeds cheaply via `CardState::deal`
//!    and constructing a full `Game` only once for the matched seed.
//! 2. Card-effect tests construct an O(1)-sized validated `CardSet` (7+7 cards
//!    per player) and use the official `Game::with_cards_and_hands_with_start_player`
//!    constructor (never mutating private hands directly).
//! 3. Round-card order predicates are resolved independently on cardless
//!    `Game::new` states because `Game::from_card_state` derives the round-deck
//!    shuffle stream solely from `config.seed`.

#![allow(dead_code)]

use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::model::{Config, Game};
use std::collections::BTreeSet;

/// Bounded upper limit for lightweight `CardState::deal` scans.
pub const STANDARD_DEAL_SEED_CAP: u64 = 4_096;

/// Bounded upper limit for cardless round-deck order scans.
pub const ROUND_ORDER_SEED_CAP: u64 = 256;

const HAND_PER_KIND: usize = 7;

/// Verify that `card_id` is present in `card_set_for_game(players, true)` and
/// can be dealt into a player's starting hand via `Game::with_cards`.
///
/// Returns `(game, seat_holding_card, scanned_seeds)` after constructing only
/// **one** full `Game`.
pub fn assert_normally_dealt_in_standard_pool(players: usize, card_id: &str) -> (Game, usize, u64) {
    let deck = card_set_for_game(players, true);
    assert_normally_dealt_in_pool(deck, players, card_id)
}

/// Same as [`assert_normally_dealt_in_standard_pool`] for an explicit pool
/// (useful for expanded-pool stability checks).
pub fn assert_normally_dealt_in_pool(
    deck: CardSet,
    players: usize,
    card_id: &str,
) -> (Game, usize, u64) {
    assert!(
        (2..=4).contains(&players),
        "players must be in 2..=4, got {players}"
    );
    let projected = deck
        .projected_for_players(players)
        .unwrap_or_else(|e| panic!("pool must project for {players}p: {e}"));
    projected
        .validate(players)
        .unwrap_or_else(|e| panic!("pool must validate for {players}p: {e}"));
    assert!(
        projected.definition(card_id).is_some(),
        "{card_id} must be present in the {players}p pool"
    );

    let (seed, seat) = (1..=STANDARD_DEAL_SEED_CAP)
        .find_map(|seed| {
            let state = CardState::deal(&projected, seed, players);
            state
                .hands
                .iter()
                .position(|hand| hand.iter().any(|id| id == card_id))
                .map(|seat| (seed, seat))
        })
        .unwrap_or_else(|| {
            panic!("{card_id} was not dealt within {STANDARD_DEAL_SEED_CAP} seeds for {players}p")
        });

    let game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        deck,
    )
    .unwrap_or_else(|e| panic!("Game::with_cards failed for seed {seed} ({players}p): {e}"));
    assert!(
        game.cards.hands[seat].iter().any(|id| id == card_id),
        "Game::with_cards(seed={seed}) must deal {card_id} to seat {seat}"
    );
    (game, seat, seed)
}

/// Find the smallest seed within [`ROUND_ORDER_SEED_CAP`] whose cardless
/// `Game::new` satisfies `predicate` (independent of card pool size).
pub fn find_round_order_seed(players: usize, predicate: impl Fn(&Game) -> bool) -> u64 {
    assert!(
        (2..=4).contains(&players),
        "players must be in 2..=4, got {players}"
    );
    (1..=ROUND_ORDER_SEED_CAP)
        .find(|&seed| {
            let game = Game::new(Config {
                players,
                seed,
                additional_action_space_enabled: false,
            });
            predicate(&game)
        })
        .unwrap_or_else(|| {
            panic!(
                "round-order predicate not satisfied within {ROUND_ORDER_SEED_CAP} seeds ({players}p)"
            )
        })
}

/// Extract a minimal validated `CardSet` (`players * 7` occupations and
/// `players * 7` minor improvements) from `pool` containing every card in
/// `required_ids`.
pub fn minimal_deck_from_pool(pool: &CardSet, players: usize, required_ids: &[&str]) -> CardSet {
    let projected = pool
        .projected_for_players(players)
        .unwrap_or_else(|e| panic!("pool must project for {players}p: {e}"));
    let need_per_kind = players * HAND_PER_KIND;
    let mut required_set = BTreeSet::new();
    let mut definitions = Vec::with_capacity(need_per_kind * 2);
    let mut occ_count = 0usize;
    let mut minor_count = 0usize;

    for &id in required_ids {
        assert!(
            required_set.insert(id),
            "duplicate required card id {id} in test setup"
        );
        let def = projected
            .definition(id)
            .unwrap_or_else(|| panic!("required card {id} not found in {players}p pool"))
            .clone();
        match def.kind {
            CardKind::Occupation => occ_count += 1,
            CardKind::MinorImprovement => minor_count += 1,
            other => panic!("required card {id} has non-dealable kind {other:?}"),
        }
        definitions.push(def);
    }
    assert!(
        occ_count <= need_per_kind && minor_count <= need_per_kind,
        "required cards exceed {need_per_kind} per kind for {players}p"
    );

    for def in &projected.definitions {
        if required_set.contains(def.id.as_str()) {
            continue;
        }
        match def.kind {
            CardKind::Occupation if occ_count < need_per_kind => {
                occ_count += 1;
                definitions.push(def.clone());
            }
            CardKind::MinorImprovement if minor_count < need_per_kind => {
                minor_count += 1;
                definitions.push(def.clone());
            }
            _ => {}
        }
        if occ_count == need_per_kind && minor_count == need_per_kind {
            break;
        }
    }
    assert_eq!(
        (occ_count, minor_count),
        (need_per_kind, need_per_kind),
        "pool lacks enough cards to build a {players}p minimal deck"
    );

    let deck = CardSet { definitions };
    deck.validate(players)
        .unwrap_or_else(|e| panic!("minimal deck failed validation: {e}"));
    deck
}

/// Build valid 7-occupation + 7-minor-improvement hands for all `players`
/// without duplicates, placing `required_hands[seat]` into each seat's hand.
pub fn explicit_hands_from_deck(
    deck: &CardSet,
    players: usize,
    required_hands: &[&[&str]],
) -> Vec<Vec<String>> {
    assert_eq!(
        required_hands.len(),
        players,
        "required_hands length must match player count"
    );
    let mut used = BTreeSet::new();
    let mut hands: Vec<Vec<String>> = vec![Vec::with_capacity(HAND_PER_KIND * 2); players];
    let mut seat_counts = vec![[0usize; 2]; players];

    for (seat, req) in required_hands.iter().enumerate() {
        for &id in *req {
            assert!(
                used.insert(id),
                "duplicate card {id} requested across explicit hands"
            );
            let def = deck
                .definition(id)
                .unwrap_or_else(|| panic!("card {id} missing from deck"));
            match def.kind {
                CardKind::Occupation => seat_counts[seat][0] += 1,
                CardKind::MinorImprovement => seat_counts[seat][1] += 1,
                other => panic!("card {id} has non-dealable kind {other:?}"),
            }
            hands[seat].push(id.to_owned());
        }
        assert!(
            seat_counts[seat][0] <= HAND_PER_KIND && seat_counts[seat][1] <= HAND_PER_KIND,
            "seat {seat} requested more than {HAND_PER_KIND} cards of one kind"
        );
    }

    let mut remaining_occ = deck
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && !used.contains(c.id.as_str()))
        .map(|c| c.id.clone());
    let mut remaining_minor = deck
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && !used.contains(c.id.as_str()))
        .map(|c| c.id.clone());

    for seat in 0..players {
        let need_occ = HAND_PER_KIND - seat_counts[seat][0];
        let need_minor = HAND_PER_KIND - seat_counts[seat][1];
        hands[seat].extend(remaining_occ.by_ref().take(need_occ));
        hands[seat].extend(remaining_minor.by_ref().take(need_minor));
        assert_eq!(
            hands[seat].len(),
            HAND_PER_KIND * 2,
            "seat {seat} hand must contain 7 occupations + 7 minor improvements"
        );
    }
    hands
}

/// Construct a deterministic game from an arbitrary pool using an O(1)-sized
/// minimal validated deck and explicit hands via
/// `Game::with_cards_and_hands_with_start_player`.
pub fn game_with_explicit_cards_from_pool(
    pool: &CardSet,
    players: usize,
    seed: u64,
    start_player: usize,
    required_hands: &[&[&str]],
) -> Game {
    let required_ids: Vec<&str> = required_hands
        .iter()
        .flat_map(|hand| hand.iter().copied())
        .collect();
    let deck = minimal_deck_from_pool(pool, players, &required_ids);
    let hands = explicit_hands_from_deck(&deck, players, required_hands);
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        deck,
        hands,
        start_player,
    )
    .unwrap_or_else(|e| panic!("explicit-hand game setup failed: {e}"))
}

/// Construct a deterministic game from `card_set_for_game(players, true)` with
/// `required_hands` guaranteed in each seat's starting hand and `start_player`
/// active first.
pub fn game_with_explicit_cards(
    players: usize,
    seed: u64,
    start_player: usize,
    required_hands: &[&[&str]],
) -> Game {
    let pool = card_set_for_game(players, true);
    game_with_explicit_cards_from_pool(&pool, players, seed, start_player, required_hands)
}

/// Expand a pool with synthetic no-op cards up to `target_per_kind` occupations
/// and `target_per_kind` minor improvements (e.g., 420+420 = 840 total) to test
/// stability under future pool growth.
pub fn expanded_pool(mut pool: CardSet, target_per_kind: usize) -> CardSet {
    let mut existing_ids: BTreeSet<String> =
        pool.definitions.iter().map(|c| c.id.clone()).collect();
    let mut occ_count = pool
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count();
    let mut minor_count = pool
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count();

    let mut synth_idx = 0usize;
    while occ_count < target_per_kind {
        synth_idx += 1;
        let id = format!("SYN_OCC_{synth_idx:04}");
        if !existing_ids.insert(id.clone()) {
            continue;
        }
        pool.definitions.push(CardDefinition {
            id,
            kind: CardKind::Occupation,
            cost: Vec::new(),
            points: 0,
            effects: Vec::new(),
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
        occ_count += 1;
    }
    while minor_count < target_per_kind {
        synth_idx += 1;
        let id = format!("SYN_MIN_{synth_idx:04}");
        if !existing_ids.insert(id.clone()) {
            continue;
        }
        pool.definitions.push(CardDefinition {
            id,
            kind: CardKind::MinorImprovement,
            cost: Vec::new(),
            points: 0,
            effects: Vec::new(),
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
        minor_count += 1;
    }
    pool
}
