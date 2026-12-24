//! A019 手押し鋤 (Handplow) round-start plow choice (Issue #2723).
//!
//! Since #2723 the on-play field-tile reservation carries the D091-shaped
//! `RoundSpaceAction::Plow { food_cost: 0 }`, so the marked round queues a
//! `PendingKind::RoundSpace` owner choice instead of the action-less
//! auto-placement. These tests pin the completion contract: the owner can
//! choose the cell or decline, and with no legal cells, after a decline and
//! after a placement the reservation is consumed exactly once and never
//! re-triggers. The one-shot headless `apply` path keeps the engine's
//! deterministic auto-placement policy through the context-stored default.

use super::*;
use crate::cards::CardKind;
use crate::model::Config;
use crate::pending::{PendingKind, PendingResolution};

/// Seat 0 holds A019; the filler hands take the remaining minors/occupations
/// of the full implemented pool (the `d091_reserved_plow.rs` harness shape).
fn a019_game(seed: u64) -> Game {
    let set = crate::cards::card_set_for_game(2, true);
    assert!(set.definition("A019").is_some());
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A019")
        .map(|card| card.id.clone())
        .collect();
    minors.sort();
    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    occupations.sort();
    let mut hands = vec![Vec::new(); 2];
    hands[0].push("A019".to_owned());
    hands[0].extend(minors.iter().take(6).cloned());
    hands[0].extend(occupations.iter().take(7).cloned());
    hands[1].extend(minors.iter().skip(6).take(7).cloned());
    hands[1].extend(occupations.iter().skip(7).take(7).cloned());
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

/// One neutral worker placement (the `d091_reserved_plow.rs` filler list).
fn fill_one(g: &mut Game) {
    let legal = g.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("filler space");
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("filler placement is legal");
}

/// Round 1 takes the Forest wood that funds A019's printed 1-wood cost and
/// plays the card, so every state change stays inside the replayable log; the
/// rest of round 1 is filled neutrally. The tile is scheduled for round 6.
fn a019_game_with_reservation(seed: u64) -> Game {
    let mut game = a019_game(seed);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest is legal for seat 0");
    while game.public.active_player != 0 {
        fill_one(&mut game);
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A019".into(),
        },
    })
    .expect("playing A019 succeeds");
    while game.public.round == 1 {
        fill_one(&mut game);
    }
    game
}

/// Fill with neutral placements; `interactive` uses `apply_with_decisions` on
/// the move that closes the round before `target`, so the round boundary
/// pauses instead of draining through the headless defaults.
fn advance(g: &mut Game, target: u8, interactive: bool) {
    let mut moves = 0;
    while g.public.round < target {
        moves += 1;
        assert!(moves < 240, "filler loop did not converge");
        let quota: u8 = g.public.work_quota.iter().sum();
        let edge = interactive
            && g.public.round + 1 == target
            && g.public.workers_placed.iter().sum::<u8>() + 1 == quota;
        if edge {
            let legal = g.legal_spaces();
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Copse,
                Space::Grove,
                Space::TravelingPlayers,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("edge filler space");
            g.apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .expect("edge filler succeeds");
        } else {
            fill_one(g);
        }
    }
}

fn legal_plow_cells(game: &Game, owner: usize) -> Vec<usize> {
    let player = &game.public.players[owner];
    (0..FARM_CELLS)
        .filter(|&cell| plow_at(&mut player.clone(), cell, true).is_ok())
        .collect()
}

fn assert_a019_reservation(game: &Game) {
    let entry = game
        .public
        .players
        .iter()
        .flat_map(|player| player.round_space_deliveries.values().flatten())
        .find(|entry| entry.card_id == "A019")
        .expect("A019 reservation is scheduled");
    assert!(matches!(
        entry.payload,
        crate::model::RoundSpacePayload::FieldTile
    ));
    assert_eq!(
        entry.action,
        Some(crate::model::RoundSpaceAction::Plow { food_cost: 0 })
    );
}

/// The owner chooses the placement destination at the marked round start, and
/// the consumed reservation never re-triggers.
#[test]
fn a019_owner_chooses_the_plow_cell_at_the_marked_round() {
    let mut game = a019_game_with_reservation(41);
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [6],
        "the tile is scheduled for round 1 + 5"
    );
    assert_a019_reservation(&game);
    assert_eq!(game.public.players[0].fields(), 0);

    advance(&mut game, 6, true);
    let pending = game.pending().expect("the marked round pauses");
    assert_eq!(pending.player, 0);
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("expected a round-space reservation choice");
    };
    assert_eq!(*round, 6);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A019");

    // An empty farm leaves every cell legal, so the owner can pick a cell the
    // deterministic auto-placement (first legal cell) would not have chosen.
    let auto = place_auto_fields(&mut game.public.players[0].clone(), 1, true)
        .expect("auto planning never errors")
        .remove(0);
    let cell = legal_plow_cells(&game, 0)
        .into_iter()
        .find(|&candidate| candidate != auto)
        .expect("at least one non-auto legal cell");
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::Plow { cell }),
    })
    .expect("the chosen cell resolves");
    assert!(!game.has_pending(), "the reservation is consumed");
    let player = &game.public.players[0];
    assert_eq!(player.fields(), 1);
    assert!(matches!(player.farm[cell].tile, Tile::Field { .. }));
    assert!(
        player.round_space_deliveries.is_empty(),
        "the reservation is removed after the placement"
    );

    // No re-trigger: the following round boundary neither places nor pauses.
    advance(&mut game, 7, true);
    assert!(!game.has_pending(), "the following round does not pause");
    let player = &game.public.players[0];
    assert_eq!(game.public.round, 7);
    assert_eq!(player.fields(), 1, "the reservation does not re-trigger");
    assert!(
        player.round_space_deliveries.is_empty(),
        "no fresh reservation appears"
    );
}

/// Declining consumes the reservation exactly once; nothing is placed and no
/// later round re-asks.
#[test]
fn a019_decline_consumes_the_reservation_once() {
    let mut game = a019_game_with_reservation(43);
    advance(&mut game, 6, true);
    assert!(game.pending().is_some(), "the marked round pauses");
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    })
    .expect("declining resolves");
    assert!(!game.has_pending());
    let player = &game.public.players[0];
    assert_eq!(player.fields(), 0, "a decline places nothing");
    assert!(player.round_space_deliveries.is_empty());

    advance(&mut game, 7, true);
    assert!(!game.has_pending(), "the following round does not pause");
    let player = &game.public.players[0];
    assert_eq!(game.public.round, 7);
    assert_eq!(
        player.fields(),
        0,
        "the decline is not re-offered or applied"
    );
    assert!(player.round_space_deliveries.is_empty());
}

/// Without a legal cell the reservation is still consumed exactly once: the
/// interactive pause offers no cells and a decline settles silently, and the
/// one-shot `apply` path consumes it without an error.
#[test]
fn a019_without_legal_cells_consumes_the_reservation_once() {
    for (seed, interactive) in [(47_u64, true), (53, false)] {
        let mut game = a019_game_with_reservation(seed);
        // Test-only full farm: every plowable cell already holds a field (the
        // initial two-room wooden house keeps its cells 0 and 5), so no legal
        // placement destination remains when the marked round opens.
        for cell in 0..FARM_CELLS {
            if !matches!(game.public.players[0].farm[cell].tile, Tile::Empty) {
                continue;
            }
            plow_at(&mut game.public.players[0], cell, false)
                .unwrap_or_else(|err| panic!("cell {cell} plows: {err}"));
        }
        let full_farm_fields = game.public.players[0].fields();
        assert_eq!(
            full_farm_fields,
            FARM_CELLS - 2,
            "the two-room house keeps cells 0 and 5"
        );

        advance(&mut game, 6, interactive);
        if interactive {
            let pending = game.pending().expect("the marked round still pauses");
            let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
                panic!("expected a round-space reservation choice");
            };
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].card_id, "A019");
            assert!(
                legal_plow_cells(&game, 0).is_empty(),
                "no legal destination remains"
            );
            game.resolve_pending_and_resume(PendingResolution::RoundSpace {
                entry: 0,
                detail: None,
            })
            .expect("the empty offer declines");
        }
        assert!(!game.has_pending());
        let player = &game.public.players[0];
        assert_eq!(player.fields(), full_farm_fields, "nothing is placed");
        assert!(player.round_space_deliveries.is_empty(), "consumed once");

        advance(&mut game, 7, false);
        let player = &game.public.players[0];
        assert_eq!(game.public.round, 7);
        assert_eq!(player.fields(), full_farm_fields, "no re-trigger");
        assert!(player.round_space_deliveries.is_empty());
    }
}

/// Auto-progression (one-shot `apply` / simulations): the headless default
/// accepts the free offer on the same first legal cell the pre-#2723
/// action-less delivery plowed, once.
#[test]
fn a019_headless_apply_keeps_the_deterministic_first_legal_cell() {
    let mut game = a019_game_with_reservation(59);
    assert_eq!(game.public.players[0].fields(), 0);
    let expected = {
        let mut preview = game.public.players[0].clone();
        place_auto_fields(&mut preview, 1, true)
            .expect("auto planning never errors")
            .remove(0)
    };

    // Plain apply crosses the marked boundary: the pause drains through the
    // context-stored default and lands on the deterministic cell.
    advance(&mut game, 6, false);
    assert_eq!(game.public.round, 6);
    assert!(
        !game.has_pending(),
        "the headless default resolved the offer"
    );
    let player = &game.public.players[0];
    assert_eq!(player.fields(), 1);
    assert!(
        matches!(player.farm[expected].tile, Tile::Field { .. }),
        "the default plows the first legal cell {expected}"
    );
    assert!(player.round_space_deliveries.is_empty());

    advance(&mut game, 7, false);
    assert_eq!(game.public.players[0].fields(), 1, "no re-trigger");
}

/// The choice survives save/load: a paused game restores byte-identically and
/// the stored decision still resolves onto the chosen cell.
#[test]
fn a019_choice_survives_save_restore() {
    let mut game = a019_game_with_reservation(61);
    advance(&mut game, 6, true);
    assert!(game.pending().is_some());
    let cell = legal_plow_cells(&game, 0)
        .into_iter()
        .nth(1)
        .expect("cell 1 is legal");

    let saved = game.save_json().expect("save while paused");
    let mut restored = Game::load_json(&saved).expect("load while paused");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.pending(), game.pending());
    restored
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Plow { cell }),
        })
        .expect("the restored decision resolves");
    let player = &restored.public.players[0];
    assert_eq!(player.fields(), 1);
    assert!(matches!(player.farm[cell].tile, Tile::Field { .. }));
    assert!(player.round_space_deliveries.is_empty());
    assert!(!restored.has_pending());
}
