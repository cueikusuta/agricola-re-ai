//! A128 岸辺の建築士 (Riparian Builder) engine-level canonical-path scenarios.
//!
//! The handler contracts live in
//! `src/other_player_interrupt_a128_scenario_tests.rs`. Those tests call the
//! implemented helper directly, so nothing there proves the owner can act on
//! the interrupt during a real game. This module closes that gap with real,
//! logged placements only:
//!
//! - the card is dealt into seat 0's hand by the existing test-only dealing
//!   mechanism (`Game::with_cards_and_hands_with_start_player`, the same
//!   controlled-deal precedent as `tests/a104_wood_harvester.rs` — no supply,
//!   state or pending injection),
//! - the occupation is played through the canonical `Detail::PlayOccupation`
//!   action at Lessons,
//! - seat 0 gathers the room cost through ordinary logged accumulation takes
//!   (Forest / Clay Pit / Hollow / Reed Bank / Western Quarry) and renovates
//!   through the ordinary House Redevelopment space, so every resource delta
//!   replays from the event log,
//! - another seat then uses the Reed Bank through its ordinary action path:
//!   the actor still receives the accumulated reed, the after-worker optional
//!   tail pauses with the A128 owner offer, and the owner resolves it by
//!   choosing one advertised legal cell (or declines with `cell: null`),
//! - save → load → logged-event replay reproduces the identical state hash.
//!
//! The card stays out of every dealt pool (`card_set_for_game` has no A128:
//! the registry live-dispatch allowlist deliberately excludes it); only this
//! test-only deal adds the definition. The printed text (ledger / BGA wiki
//! https://agricola.cloudfree.jp/?p=3297) makes the build optional —
//! 「1部屋建設できる」 with the clay/stone reductions — so the decline,
//! insufficient-resource and no-legal-site branches are pinned alongside the
//! wood / clay / stone payment branches.

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, House, Space, Tile};
use crate::other_player_interrupt_t3_ops::{a128_can_build_discounted_room, a128_valid_room_cells};
use crate::pending::{PendingDecision, PendingResolution, Transition};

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

/// Apply one ordinary logged action and require it to complete without
/// pausing (filler and accumulation takes never open a decision in these
/// scenarios: nobody else has a played card, and Reed Bank takes by the
/// owner are self-uses the printed trigger excludes).
fn apply_log(game: &mut Game, space: Space, detail: Detail, context: &str) {
    let (round, seat) = (game.public.round, game.public.active_player);
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("{context} R{round} seat {seat} {space:?}: {error}"));
    assert!(
        !game.has_pending(),
        "{context}: unexpected pending decision after {space:?}"
    );
}

/// One harmless filler placement for whoever is active: an accumulation take
/// (food/grain first, then building resources) or a plow. Reed Bank is a
/// filler only when it cannot fire A128 — the active seat is the owner
/// (self-use never triggers), A128 is not in play yet, or the owner could not
/// build anyway — so a filler never pauses with the very offer the scenario
/// is driving toward, nor drains the pile the scenario saves for the actor.
fn filler_turn(game: &mut Game) {
    let active = game.public.active_player;
    let legal = game.legal_spaces();
    let reed_bank_safe = active == 0
        || !game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A128")
        || !a128_can_build_discounted_room(&game.public.players[0], active, 0, Space::ReedBank);
    for space in [
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::TravelingPlayers,
        Space::Copse,
        Space::Grove,
        Space::Forest,
        Space::ClayPit,
    ] {
        if legal.contains(&space) {
            apply_log(game, space, Detail::None, "filler");
            return;
        }
    }
    if legal.contains(&Space::Farmland) {
        let cell = game
            .detail_hints(Space::Farmland)
            .plow_cells
            .first()
            .copied()
            .expect("a legal plow cell must exist for the active player");
        apply_log(game, Space::Farmland, Detail::Plow { cell }, "filler plow");
        return;
    }
    if reed_bank_safe && legal.contains(&Space::ReedBank) {
        apply_log(game, Space::ReedBank, Detail::None, "filler");
        return;
    }
    panic!(
        "no filler space is legal for seat {active} in round {}: {legal:?}",
        game.public.round
    );
}

/// Drive ordinary filler turns until `seat` is active and `space` is legal
/// for them, then stop without acting.
fn until_seat_can(game: &mut Game, seat: usize, space: Space) {
    for _ in 0..600 {
        if game.public.active_player == seat && game.legal_spaces().contains(&space) {
            return;
        }
        filler_turn(game);
    }
    panic!("seat {seat} could not reach {space:?}");
}

/// Seat 0 takes `space` with `detail` as soon as it is their turn.
fn take_as_owner(game: &mut Game, space: Space, detail: Detail) {
    until_seat_can(game, 0, space);
    assert_eq!(
        game.public.active_player, 0,
        "seat 0 must be active to take {space:?}"
    );
    apply_log(game, space, detail, "owner take");
}

/// Gather at least `target` of `good` for seat 0 by repeatedly taking the
/// given accumulation spaces through ordinary placements.
fn gather_until(game: &mut Game, good: Good, target: u32, spaces: &[Space]) {
    while game.public.players[0].supply.get(good) < target {
        for &space in spaces {
            if game.public.players[0].supply.get(good) >= target {
                break;
            }
            take_as_owner(game, space, Detail::None);
        }
    }
}

/// Play A128 through the canonical Lessons path. The first occupation played
/// in the game is fee-free, so this needs no resources and stays one logged
/// action.
fn play_a128(game: &mut Game) {
    take_as_owner(
        game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A128".to_owned(),
        },
    );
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

/// Renovate seat 0's house one step (wood → clay → stone) through the
/// ordinary House Redevelopment space as soon as it is revealed and legal.
fn renovate_as_owner(game: &mut Game) {
    until_seat_can(game, 0, Space::HouseRedevelopment);
    apply_log(
        game,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
        "owner renovation",
    );
}

/// Seat 0 in a wooden house holding at least the wood-room price (5 wood +
/// 2 reed), gathered through logged takes, with A128 in play.
fn wood_house_ready(game: &mut Game) {
    play_a128(game);
    gather_until(game, Good::Wood, 5, &[Space::Forest]);
    gather_until(game, Good::Reed, 2, &[Space::ReedBank]);
    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Wood);
    assert!(owner.supply.get(Good::Wood) >= 5);
    assert!(owner.supply.get(Good::Reed) >= 2);
    assert_eq!(room_count(game, 0), 2);
}

/// Seat 0 in a clay house holding at least the discounted clay-room price
/// (4 clay + 2 reed) after paying the wood → clay renovation (2 clay + 1 reed
/// for the two starting rooms).
fn clay_house_ready(game: &mut Game) {
    play_a128(game);
    gather_until(game, Good::Clay, 6, &[Space::ClayPit, Space::Hollow]);
    gather_until(game, Good::Reed, 3, &[Space::ReedBank]);
    renovate_as_owner(game);
    let owner = &game.public.players[0];
    assert_eq!(
        owner.house,
        House::Clay,
        "the renovation must reach a clay house"
    );
    assert!(
        owner.supply.get(Good::Clay) >= 4,
        "clay after renovation: {:?}",
        owner.supply
    );
    assert!(
        owner.supply.get(Good::Reed) >= 2,
        "reed after renovation: {:?}",
        owner.supply
    );
}

/// Seat 0 in a stone house holding at least the discounted stone-room price
/// (3 stone + 2 reed) after paying both renovations (2 clay + 1 reed, then
/// 2 stone + 1 reed).
fn stone_house_ready(game: &mut Game) {
    play_a128(game);
    gather_until(game, Good::Clay, 6, &[Space::ClayPit, Space::Hollow]);
    gather_until(game, Good::Reed, 4, &[Space::ReedBank]);
    renovate_as_owner(game);
    assert_eq!(game.public.players[0].house, House::Clay);
    gather_until(game, Good::Stone, 5, &[Space::WesternQuarry]);
    renovate_as_owner(game);
    let owner = &game.public.players[0];
    assert_eq!(
        owner.house,
        House::Stone,
        "the second renovation must reach a stone house"
    );
    assert!(
        owner.supply.get(Good::Stone) >= 3,
        "stone after renovations: {:?}",
        owner.supply
    );
    assert!(
        owner.supply.get(Good::Reed) >= 2,
        "reed after renovations: {:?}",
        owner.supply
    );
}

/// `actor` uses the Reed Bank through its ordinary action path. Returns the
/// paused A128 offer plus the reed pile the actor collected (the actor is
/// paid by the core action before the optional tail opens).
fn trigger_reed_bank(game: &mut Game, actor: usize) -> (PendingDecision, u32, u32) {
    until_seat_can(game, actor, Space::ReedBank);
    assert_eq!(game.public.active_player, actor, "the actor must be active");
    let pile = game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .expect("the Reed Bank pile is tracked");
    let actor_reed_before = game.public.players[actor].supply.get(Good::Reed);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("seat {actor} Reed Bank use: {error}"));
    let Transition::Paused(decision) = transition else {
        panic!("seat {actor}'s Reed Bank use must pause with the A128 offer, got {transition:?}");
    };
    assert_eq!(
        decision.player, 0,
        "the A128 owner decides, not the acting seat"
    );
    assert!(
        decision.a128_riparian_builder_offer().is_some(),
        "the pause must be the A128 owner offer: {:?}",
        decision.kind
    );
    assert_eq!(
        game.public.players[actor].supply.get(Good::Reed),
        actor_reed_before + pile,
        "the acting seat receives the whole Reed Bank pile before the interrupt"
    );
    (*decision, pile, actor_reed_before)
}

fn offered_cells(decision: &PendingDecision) -> Vec<usize> {
    let (_, offer) = decision
        .a128_riparian_builder_offer()
        .expect("the paused decision is the A128 offer");
    offer["valid_cells"]
        .as_array()
        .expect("the offer advertises the legal cells")
        .iter()
        .map(|cell| cell.as_u64().expect("cell index") as usize)
        .collect()
}

fn resolve_cell(game: &mut Game, cell: Option<usize>) {
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"cell": cell}),
    })
    .unwrap_or_else(|error| panic!("resolving the A128 offer with cell {cell:?}: {error}"));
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

/// Wood house: a full-price room (no printed discount names wood). The owner
/// picks the last advertised cell — not the engine's first scan hit — after
/// an unoffered cell is refused without spending anything.
#[test]
fn a128_engine_wood_house_owner_chooses_cell_and_replays() {
    let mut game = game_with_a128_in_seat0(3, 42);
    wood_house_ready(&mut game);

    let (decision, _pile, _actor_before) = trigger_reed_bank(&mut game, 1);
    // Snapshot at the open offer: the trigger drive itself may have moved
    // building resources (filler takes), which are not part of the payment.
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let round_at_offer = game.public.round;

    let cells = offered_cells(&decision);
    assert_eq!(
        cells,
        a128_valid_room_cells(&game.public.players[0]),
        "the offer advertises exactly the currently legal cells"
    );
    assert!(
        cells.len() >= 2,
        "the owner must have a real choice: {cells:?}"
    );
    let (_, offer) = decision.a128_riparian_builder_offer().expect("A128 offer");
    assert_eq!(
        offer["cost"],
        serde_json::json!([["wood", 5], ["reed", 2]]),
        "a wood room keeps the full printed price"
    );

    // An unoffered cell (cell 0 already holds a starting room) is refused
    // atomically: nothing is paid and the offer stays open.
    let refused = game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"cell": 0}),
    });
    assert!(refused.is_err(), "an unoffered cell must be rejected");
    assert!(game.has_pending(), "the offer survives a refused answer");
    assert_eq!(
        game.public.players[0].supply, owner_before,
        "a refusal pays nothing"
    );

    let chosen = *cells.last().expect("a legal cell is offered");
    resolve_cell(&mut game, Some(chosen));

    assert!(!game.has_pending(), "resolving the offer returns the turn");
    assert!(
        game.public.round > round_at_offer || game.public.active_player != 1,
        "play continues with another seat after the interrupt"
    );
    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[chosen].tile,
        Tile::Room,
        "the room stands on the chosen cell"
    );
    assert_eq!(
        room_count(&game, 0),
        rooms_before + 1,
        "exactly one room was built"
    );
    assert_eq!(
        owner.supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 5,
        "the wood room pays the full 5 wood"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        owner_before.get(Good::Reed) - 2,
        "and the full 2 reed"
    );

    assert_save_load_and_replay(&game);
}

/// Clay house: 4 clay + 2 reed (the printed 1-clay reduction), built after
/// another seat's Reed Bank use and chosen by the owner.
#[test]
fn a128_engine_clay_house_discounted_room_and_replays() {
    let mut game = game_with_a128_in_seat0(3, 7);
    clay_house_ready(&mut game);

    let (decision, _pile, _actor_before) = trigger_reed_bank(&mut game, 2);
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let (_, offer) = decision.a128_riparian_builder_offer().expect("A128 offer");
    assert_eq!(
        offer["cost"],
        serde_json::json!([["clay", 4], ["reed", 2]]),
        "the clay room is 1 clay cheaper than the printed 5"
    );
    let cells = offered_cells(&decision);
    let chosen = *cells.first().expect("a legal cell is offered");
    resolve_cell(&mut game, Some(chosen));

    assert!(!game.has_pending());
    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[chosen].tile,
        Tile::Room,
        "the room stands on the chosen cell"
    );
    assert_eq!(room_count(&game, 0), rooms_before + 1);
    assert_eq!(
        owner.supply.get(Good::Clay),
        owner_before.get(Good::Clay) - 4,
        "the clay house pays the discounted 4 clay"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        owner_before.get(Good::Reed) - 2,
        "and the full 2 reed"
    );

    assert_save_load_and_replay(&game);
}

/// Stone house: 3 stone + 2 reed (the printed 2-stone reduction), reached by
/// gathering stone from the Western Quarry and renovating twice in logged
/// play.
#[test]
fn a128_engine_stone_house_discounted_room_and_replays() {
    let mut game = game_with_a128_in_seat0(3, 11);
    stone_house_ready(&mut game);

    let (decision, _pile, _actor_before) = trigger_reed_bank(&mut game, 1);
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let (_, offer) = decision.a128_riparian_builder_offer().expect("A128 offer");
    assert_eq!(
        offer["cost"],
        serde_json::json!([["stone", 3], ["reed", 2]]),
        "the stone room is 2 stone cheaper than the printed 5"
    );
    let cells = offered_cells(&decision);
    let chosen = *cells.last().expect("a legal cell is offered");
    resolve_cell(&mut game, Some(chosen));

    assert!(!game.has_pending());
    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[chosen].tile,
        Tile::Room,
        "the room stands on the chosen cell"
    );
    assert_eq!(room_count(&game, 0), rooms_before + 1);
    assert_eq!(
        owner.supply.get(Good::Stone),
        owner_before.get(Good::Stone) - 3,
        "the stone house pays the discounted 3 stone"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        owner_before.get(Good::Reed) - 2,
        "and the full 2 reed"
    );

    assert_save_load_and_replay(&game);
}

/// Decline: the printed build is optional, so `{"cell": null}` (also the
/// headless default) builds nothing and pays nothing, while the acting seat
/// keeps the reed it collected.
#[test]
fn a128_engine_decline_leaves_everything_and_replays() {
    let mut game = game_with_a128_in_seat0(3, 42);
    wood_house_ready(&mut game);

    let (decision, pile, actor_before) = trigger_reed_bank(&mut game, 1);
    // Snapshot at the open offer (the trigger drive may itself move goods).
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let round_at_offer = game.public.round;
    assert_eq!(
        decision.headless_default_resolution(),
        Some(PendingResolution::Custom {
            payload: serde_json::json!({"cell": null}),
        }),
        "the one-shot headless path declines instead of spending without a decision"
    );

    resolve_cell(&mut game, None);

    assert!(!game.has_pending(), "declining returns the turn");
    assert!(
        game.public.round > round_at_offer || game.public.active_player != 1,
        "play continues with another seat"
    );
    assert_eq!(
        room_count(&game, 0),
        rooms_before,
        "a decline builds no room"
    );
    // The decline's contract is on the build itself: no room and no building
    // resources paid. (Resuming may legitimately close the round, where
    // food/crops can move at the boundary for unrelated reasons.)
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            game.public.players[0].supply.get(good),
            owner_before.get(good),
            "a decline pays no {good:?}"
        );
    }
    assert_eq!(
        game.public.players[1].supply.get(Good::Reed),
        actor_before + pile,
        "the acting seat keeps the reed it collected"
    );

    assert_save_load_and_replay(&game);
}

/// Insufficient resources: with A128 in play but nothing gathered, another
/// seat's Reed Bank use completes with no offer at all — the actor is paid,
/// the owner is untouched, and no decision is forced.
#[test]
fn a128_engine_insufficient_resources_never_opens_offer() {
    let mut game = game_with_a128_in_seat0(3, 42);
    play_a128(&mut game);

    until_seat_can(&mut game, 1, Space::ReedBank);
    // Snapshot after the drive: filler takes along the way are not the
    // trigger's doing.
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let pile = game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .expect("the Reed Bank pile is tracked");
    let actor_before = game.public.players[1].supply.get(Good::Reed);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("seat 1 uses Reed Bank");
    assert!(
        matches!(transition, Transition::Completed),
        "no A128 offer may open while the owner cannot pay: {transition:?}"
    );
    assert!(!game.has_pending());
    assert_eq!(
        game.public.players[1].supply.get(Good::Reed),
        actor_before + pile,
        "the acting seat still receives its reed"
    );
    assert_eq!(room_count(&game, 0), rooms_before);
    // No offer, no build, no building resources spent by the owner. (Food /
    // crops may still move if this placement closes the round.)
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            game.public.players[0].supply.get(good),
            owner_before.get(good),
            "an unopened offer spends no {good:?}"
        );
    }

    assert_save_load_and_replay(&game);
}

/// No legal site: the owner has the full price but every cell adjacent to a
/// room was plowed (a logged Farmland placement), so another seat's Reed Bank
/// use opens no offer and spends nothing.
#[test]
fn a128_engine_no_legal_site_never_opens_offer() {
    let mut game = game_with_a128_in_seat0(3, 42);
    play_a128(&mut game);
    gather_until(&mut game, Good::Wood, 5, &[Space::Forest]);
    gather_until(&mut game, Good::Reed, 2, &[Space::ReedBank]);

    // Plow every orthogonally adjacent empty cell of the two starting rooms
    // (cells 1, 6 and 10) through ordinary logged Farmland placements.
    // Fields must touch existing fields, so pick each cell from the legal
    // plow hints at the owner's turn: a target cell when one is plowable,
    // otherwise a legal bridge cell next to a target, otherwise any legal
    // plow (the field network grows until a bridge opens).
    fn orthogonally_adjacent(a: usize, b: usize) -> bool {
        let (row_a, col_a) = (a / 5, a % 5);
        let (row_b, col_b) = (b / 5, b % 5);
        (row_a == row_b && col_a.abs_diff(col_b) == 1)
            || (col_a == col_b && row_a.abs_diff(row_b) == 1)
    }
    for _ in 0..40 {
        let targets = a128_valid_room_cells(&game.public.players[0]);
        if targets.is_empty() {
            break;
        }
        until_seat_can(&mut game, 0, Space::Farmland);
        let legal_plows = game.detail_hints(Space::Farmland).plow_cells.clone();
        let cell = legal_plows
            .iter()
            .copied()
            .find(|cell| targets.contains(cell))
            .or_else(|| {
                legal_plows.iter().copied().find(|cell| {
                    targets
                        .iter()
                        .any(|target| orthogonally_adjacent(*cell, *target))
                })
            })
            .or_else(|| legal_plows.first().copied())
            .expect("a legal Farmland placement must offer a plow cell");
        apply_log(
            &mut game,
            Space::Farmland,
            Detail::Plow { cell },
            "owner plow-out",
        );
    }
    assert!(
        a128_valid_room_cells(&game.public.players[0]).is_empty(),
        "no legal room cell may remain"
    );

    until_seat_can(&mut game, 1, Space::ReedBank);
    // Snapshot after the drive: filler takes along the way are not the
    // trigger's doing.
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let pile = game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .expect("the Reed Bank pile is tracked");
    let actor_before = game.public.players[1].supply.get(Good::Reed);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("seat 1 uses Reed Bank");
    assert!(
        matches!(transition, Transition::Completed),
        "no A128 offer may open without a legal site: {transition:?}"
    );
    assert!(!game.has_pending());
    assert_eq!(
        game.public.players[1].supply.get(Good::Reed),
        actor_before + pile,
        "the acting seat still receives its reed"
    );
    assert_eq!(room_count(&game, 0), rooms_before);
    // No offer, no build, no building resources spent by the owner. (Food /
    // crops may still move if this placement closes the round.)
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            game.public.players[0].supply.get(good),
            owner_before.get(good),
            "an unopened offer spends no {good:?}"
        );
    }

    assert_save_load_and_replay(&game);
}

/// Four players: the same owner choice fires for the fourth seat's Reed Bank
/// use, at the full wood price, with save/replay intact.
#[test]
fn a128_engine_four_player_wood_house_choice_and_replays() {
    let mut game = game_with_a128_in_seat0(4, 42);
    wood_house_ready(&mut game);

    let (decision, _pile, _actor_before) = trigger_reed_bank(&mut game, 3);
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = room_count(&game, 0);
    let cells = offered_cells(&decision);
    let chosen = *cells.first().expect("a legal cell is offered");
    resolve_cell(&mut game, Some(chosen));

    assert!(!game.has_pending(), "resolving the offer returns the turn");
    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[chosen].tile,
        Tile::Room,
        "the room stands on the chosen cell"
    );
    assert_eq!(room_count(&game, 0), rooms_before + 1);
    assert_eq!(
        owner.supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 5
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        owner_before.get(Good::Reed) - 2
    );

    assert_save_load_and_replay(&game);
}
