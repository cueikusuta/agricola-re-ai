//! A128 岸辺の建築士 (Riparian Builder) engine-level canonical-path scenarios.
//!
//! The unit-level handler contracts live in
//! `src/other_player_interrupt_a128_scenario_tests.rs`. Those tests call the
//! implemented helper `a128_build_discounted_room` directly, so nothing there
//! proves the card is *playable* through the ordinary engine path. This module
//! closes that gap with real, logged placements only:
//!
//! - the card is dealt into seat 0's hand by the existing test-only dealing
//!   mechanism (`Game::with_cards_and_hands_with_start_player`, the same
//!   controlled-deal precedent as tests/a104_wood_harvester.rs — no supply,
//!   state or pending injection),
//! - the occupation is played through the canonical `Detail::PlayOccupation`
//!   action,
//! - another seat uses the Reed Bank accumulation space through its ordinary
//!   action path and still receives its reed,
//! - the card's presence does not perturb the canonical Reed Bank resolution
//!   while the interrupt stays pool-held (the registry classifies
//!   `A128ShoreArchitect` as not called from live event dispatch, so the
//!   expected behaviour of a played A128 today is *no* interrupt at all —
//!   this is pinned honestly as non-interference, not claimed as effect
//!   success),
//! - a full drive reaches the round-4 harvest with A128 in play, and
//! - save → load → logged-event replay reproduces the identical state hash.
//!
//! These regressions document what is proven for the pool-held card on
//! `main`; they deliberately do not release the pool hold (AGENTS §19 and the
//! ledger note keep `A128` out of every deal pool).

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Space, Tile};
use std::collections::BTreeSet;

/// Build a `players`-player game whose card set is the implemented deal set
/// plus the A128 definition, with A128 dealt into seat 0's occupation hand.
/// Every other hand slot is filled by ordinary pool definitions, so the
/// dealing stays inside the existing test-only dealing mechanism.
fn game_with_a128_in_seat0(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(
        set.definition("A128").is_none(),
        "A128 must stay outside the implemented deal pool; the test-only deal \
         is the one place the definition is added"
    );
    set.definitions.push(
        crate::cards::verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A128")
            .expect("A128 must be defined in verified_band_a_cards"),
    );

    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "A128")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(
        occupations.len() + 1 >= 7 * players,
        "need 7 occupations per seat"
    );
    assert!(
        minors.len() >= 7 * players,
        "need 7 minor improvements per seat"
    );
    occupations.insert(0, "A128".to_owned());

    let mut hands = vec![Vec::new(); players];
    let mut occ_cursor = 0;
    for hand in &mut hands {
        hand.extend_from_slice(&occupations[occ_cursor..occ_cursor + 7]);
        occ_cursor += 7;
    }
    let mut minor_cursor = 0;
    for hand in &mut hands {
        hand.extend_from_slice(&minors[minor_cursor..minor_cursor + 7]);
        minor_cursor += 7;
    }
    assert!(hands[0].iter().any(|id| id == "A128"), "seat 0 holds A128");

    let config = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("game setup with A128 in seat 0's hand")
}

fn room_count(game: &Game, seat: usize) -> usize {
    game.public.players[seat]
        .farm
        .iter()
        .filter(|cell| cell.tile == Tile::Room)
        .count()
}

/// A legal plow cell for the currently active player, taken from the engine's
/// own detail hints so the filler never guesses an adjacency-invalid cell.
fn plow_cell(game: &Game) -> usize {
    game.detail_hints(Space::Farmland)
        .plow_cells
        .first()
        .copied()
        .expect("a legal plow cell must exist for the active player")
}

fn play_a128_at_lessons(game: &mut Game) {
    let (round, seat) = (game.public.round, game.public.active_player);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A128".to_owned(),
        },
    })
    .unwrap_or_else(|error| panic!("R{round} seat {seat} play A128 at Lessons: {error}"));
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A128"),
        "A128 must be in the played area through the canonical path"
    );
    assert_eq!(
        room_count(game, 0),
        2,
        "playing A128 never builds anything by itself"
    );
}

/// Save → load, and a full logged-event replay through the canonical replay
/// entry point. Both must reproduce the identical state hash and public state.
fn assert_save_load_and_replay(game: &Game) {
    let final_hash = game.state_hash();
    let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
    assert_eq!(
        loaded.state_hash(),
        final_hash,
        "save → load must reproduce the state hash"
    );
    assert_eq!(
        loaded.log.events, game.log.events,
        "load keeps the event log"
    );
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(
        replayed.state_hash(),
        final_hash,
        "the canonical replay must reproduce the state hash"
    );
    assert_eq!(
        replayed.public, loaded.public,
        "the canonical replay must reproduce the public state"
    );
}

/// Scenario A: A128 is played as an ordinary occupation, and afterwards
/// another seat's Reed Bank use resolves through its ordinary action path.
/// The actor still receives their reed (the A128 owner's presence does not
/// consume or divert it), and the owner's farm and supply are untouched —
/// the pool-held interrupt must not fire, misfire, or half-resolve.
#[test]
fn a128_engine_play_keeps_the_other_reed_bank_use_intact_and_replays() {
    let mut game = game_with_a128_in_seat0(3, 42);
    assert!(game.cards.hands[0].iter().any(|id| id == "A128"));

    // Round 1, seat 0: the first occupation at Lessons is fee-free, so the
    // play needs no resources and stays a plain logged action.
    assert_eq!(game.public.active_player, 0);
    play_a128_at_lessons(&mut game);

    // Seat 1 uses Reed Bank through the ordinary action path.
    let reed_before = game.public.players[1].supply.reed;
    let bank_before = game.public.accumulations.get(&Space::ReedBank).copied();
    let owner_rooms_before = room_count(&game, 0);
    let owner_supply_before = game.public.players[0].supply.clone();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap_or_else(|error| panic!("seat 1 Reed Bank use: {error}"));

    assert!(
        game.public.players[1].supply.reed > reed_before,
        "the acting seat still receives its reed while A128 is in play"
    );
    assert_ne!(
        game.public.accumulations.get(&Space::ReedBank).copied(),
        bank_before,
        "the Reed Bank accumulation was actually consumed by the use"
    );
    assert_eq!(
        room_count(&game, 0),
        owner_rooms_before,
        "the pool-held interrupt must not build a room (no live dispatch)"
    );
    assert_eq!(
        game.public.players[0].supply, owner_supply_before,
        "the pool-held interrupt must not pay or grant anything for the owner"
    );

    assert_save_load_and_replay(&game);
}

/// Scenario B: A128 stays in play through a full drive into the round-4
/// harvest (the first harvest round). Every placement is an ordinary logged
/// action from the shared filler pool; the harvest resolves on the production
/// dispatcher path, and the save → load → replay invariants hold with the
/// card in the played area.
#[test]
fn a128_in_play_reaches_the_round4_harvest_and_replays_identically() {
    let mut game = game_with_a128_in_seat0(3, 42);
    assert!(game.cards.hands[0].iter().any(|id| id == "A128"));

    // Filler pool: six distinct round-1 BASE spaces, exactly covering the six
    // placements of a 3-player round (two workers per seat). Farmland plows a
    // fresh cell each time via the engine's own detail hints.
    let pool: Vec<Space> = vec![
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::ReedBank,
        Space::ClayPit,
        Space::Farmland,
    ];
    let mut cursor = 0usize;

    for round in 1..=4u8 {
        let mut used_this_round: BTreeSet<Space> = BTreeSet::new();
        for seat in 0..3usize {
            for slot in 0..2usize {
                let is_final = round == 4 && seat == 2 && slot == 1;
                if round == 1 && seat == 0 && slot == 0 {
                    used_this_round.insert(Space::Lessons);
                    play_a128_at_lessons(&mut game);
                    continue;
                }
                let space = loop {
                    let candidate = pool[cursor % pool.len()];
                    cursor += 1;
                    if used_this_round.contains(&candidate) {
                        continue;
                    }
                    break candidate;
                };
                used_this_round.insert(space);
                let detail = if space == Space::Farmland {
                    Detail::Plow {
                        cell: plow_cell(&game),
                    }
                } else {
                    Detail::None
                };
                let placement_round = game.public.round;
                let placement_seat = game.public.active_player;
                game.apply(Action { space, detail })
                    .unwrap_or_else(|error| {
                        panic!("R{placement_round} seat {placement_seat} filler {space:?}: {error}")
                    });
                if is_final {
                    assert_eq!(
                        game.public.round, 5,
                        "round 4 is the first harvest round; the harvest must have \
                         resolved through the production path after the final placement"
                    );
                }
            }
        }
    }

    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A128"),
        "A128 stays in the played area across the harvest"
    );
    assert_eq!(
        room_count(&game, 0),
        2,
        "no pool-held A128 misfire built rooms during the drive or the harvest"
    );

    assert_save_load_and_replay(&game);
}
