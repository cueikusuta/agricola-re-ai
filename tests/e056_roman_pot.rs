//! E056 ローマ土器 (Roman Pot) — normal-deal simulator verification.
//!
//! Confirmed rule semantics (`data/bga-card-specs/E056.json`,
//! `docs/rule-decisions.md` 2026-12-14):
//! - on play: place 4 food from the general supply onto this card, not into
//!   the owner's supply;
//! - at the start of each work phase, if the owner is last in turn order for
//!   that round and at least 1 food is on the card, move 1 food from the card
//!   to the owner's supply; an empty card moves nothing.
//!
//! Every test reaches the effect from a normal deal with the real
//! `card_set_for_game(players, true)` pool and plays the card through the
//! ordinary `Game::apply` action path (Major Improvement / Meeting Place),
//! without injecting resources or calling effect handlers directly.

use agricola_re_ai::card_events::{
    dispatch_start_round_with_accumulations, dispatch_work_phase_start_with_accumulations,
};
use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use std::collections::BTreeMap;

/// Simple accumulation spaces that accept `Detail::None` and never change the
/// start player or open a decision. Meeting Place and Major Improvement are
/// deliberately excluded: tests take them explicitly.
const IDLE_SPACES: &[Space] = &[
    Space::DayLaborer,
    Space::Fishing,
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::Copse,
    Space::Grove,
    Space::Hollow,
];

/// Non-food spaces used for the last placement of a round, so the food
/// snapshot taken just before that action changes only through harvest
/// feeding and the E056 work-phase-start move.
const NON_FOOD_IDLE_SPACES: &[Space] = &[
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::Copse,
    Space::Grove,
    Space::Hollow,
];

struct Dealt {
    game: Game,
    config: Config,
    set: CardSet,
    hands: Vec<Vec<String>>,
    start_player: usize,
}

struct RoundSnapshot {
    round_before: u8,
    before_card: u32,
    before_owner: u32,
    before_others: Vec<u32>,
}

fn hands_with_e056(set: &CardSet, players: usize) -> Vec<Vec<String>> {
    assert!(
        set.definition("E056").is_some(),
        "E056 must be in the real distribution pool"
    );
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "E056")
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= players * 7, "not enough occupations");
    assert!(
        minors.len() >= players * 7 - 1,
        "not enough minor improvements"
    );
    let mut hands = Vec::with_capacity(players);
    for seat in 0..players {
        let mut hand: Vec<String> = occupations.iter().skip(seat * 7).take(7).cloned().collect();
        if seat == 0 {
            hand.push("E056".to_owned());
            hand.extend(minors.iter().take(6).cloned());
        } else {
            let offset = 6 + (seat - 1) * 7;
            hand.extend(minors.iter().skip(offset).take(7).cloned());
        }
        hands.push(hand);
    }
    hands
}

/// A normally dealt game from the real pool: every seat has seven occupations
/// and seven minor improvements, E056 is in seat 0's hand, and the announced
/// start player is `start_player`.
fn dealt(players: usize, start_player: usize, seed: u64) -> Dealt {
    let pool = card_set_for_game(players, true);
    let hands = hands_with_e056(&pool, players);
    let config = Config {
        players,
        seed,
        additional_action_space_enabled: true,
    };
    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        pool,
        hands.clone(),
        start_player,
    )
    .expect("normal deal with E056 must initialize");
    assert_eq!(game.public.start_player, start_player);
    assert_eq!(game.public.round, 1);
    // Replay receives the exact card set the game was built with.
    let set = (*game.card_set).clone();
    Dealt {
        game,
        config,
        set,
        hands,
        start_player,
    }
}

fn card_food(game: &Game, owner: usize) -> u32 {
    game.public
        .card_accumulations
        .get(&owner)
        .and_then(|cards| cards.get("E056"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or(0)
}

fn owner_food(game: &Game, owner: usize) -> u32 {
    game.public.players[owner].supply.food
}

fn idle_space(game: &Game) -> Space {
    let legal = game.legal_spaces();
    IDLE_SPACES
        .iter()
        .copied()
        .find(|space| legal.contains(space))
        .unwrap_or_else(|| panic!("no idle space in legal set: {legal:?}"))
}

fn non_food_idle_space(game: &Game) -> Space {
    let legal = game.legal_spaces();
    NON_FOOD_IDLE_SPACES
        .iter()
        .copied()
        .find(|space| legal.contains(space))
        .unwrap_or_else(|| panic!("no non-food idle space in legal set: {legal:?}"))
}

fn idle_step(game: &mut Game) {
    let space = idle_space(game);
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|err| panic!("idle action {space:?} failed: {err}"));
}

fn remaining_placements(game: &Game) -> u32 {
    let players = game.public.players.len();
    (0..players)
        .map(|seat| {
            u32::from(game.public.work_quota[seat])
                .saturating_sub(u32::from(game.public.workers_placed[seat]))
        })
        .sum()
}

fn round_is_harvest(round: u8) -> bool {
    matches!(round, 4 | 7 | 9 | 11 | 13 | 14)
}

/// Advance turns with idle placements until seat 0 can play a minor
/// improvement on Major Improvement (revealed by round 4 at the latest).
fn wait_for_owner_major_improvement(game: &mut Game) {
    for _ in 0..400 {
        assert!(
            !game.public.finished,
            "game finished before Major Improvement became available"
        );
        let legal = game.legal_spaces();
        if game.public.active_player == 0
            && legal.contains(&Space::MajorImprovement)
            && remaining_placements(game) > 1
        {
            return;
        }
        idle_step(game);
    }
    panic!("E056 owner never got a turn with Major Improvement available");
}

fn play_e056_on_major_improvement(game: &mut Game) {
    wait_for_owner_major_improvement(game);
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "E056".to_owned(),
        },
    })
    .expect("playing E056 on Major Improvement must succeed");
}

/// Advance turns with idle placements until seat 0 can take Meeting Place.
fn wait_for_owner_meeting_place(game: &mut Game) {
    for _ in 0..400 {
        assert!(
            !game.public.finished,
            "game finished before Meeting Place became available"
        );
        let legal = game.legal_spaces();
        if game.public.active_player == 0 && legal.contains(&Space::MeetingPlace) {
            return;
        }
        idle_step(game);
    }
    panic!("E056 owner never got a turn with Meeting Place available");
}

/// Advance idle turns until `player` can take Meeting Place (with
/// `Detail::None`, i.e. without playing a card), then take it.
fn take_meeting_place(game: &mut Game, player: usize) {
    for _ in 0..80 {
        let legal = game.legal_spaces();
        if game.public.active_player == player && legal.contains(&Space::MeetingPlace) {
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("player {player} could not take Meeting Place: {err}"));
            assert_eq!(game.public.start_player, player);
            return;
        }
        idle_step(game);
    }
    panic!("player {player} never got a turn to take Meeting Place");
}

/// Finish the current round: idle until the last placement, take a non-food
/// space with it, and return the food snapshot taken immediately before that
/// last action. The action itself does not change food, so the delta across
/// this call is exactly harvest feeding plus the E056 work-phase-start move.
fn finish_round(game: &mut Game) -> RoundSnapshot {
    let round = game.public.round;
    let mut steps = 0;
    while remaining_placements(game) > 1 {
        steps += 1;
        assert!(
            steps <= 120,
            "round {round} did not reach its last placement after {steps} idle steps"
        );
        assert!(
            !game.public.finished,
            "game finished before round {round} completed"
        );
        idle_step(game);
        assert_eq!(
            game.public.round, round,
            "round advanced before the last placement"
        );
    }
    assert_eq!(
        remaining_placements(game),
        1,
        "round {round} must have exactly one placement left"
    );
    let before_card = card_food(game, 0);
    let before_owner = owner_food(game, 0);
    let before_others: Vec<u32> = (1..game.public.players.len())
        .map(|seat| owner_food(game, seat))
        .collect();
    let space = non_food_idle_space(game);
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|err| panic!("final idle action {space:?} failed: {err}"));
    assert_eq!(
        game.public.round,
        round + 1,
        "the last placement of round {round} must open the next round"
    );
    RoundSnapshot {
        round_before: round,
        before_card,
        before_owner,
        before_others,
    }
}

/// Finish the round and assert the E056 card-stock change. When `check_food`
/// is true, also assert the exact food delta for the owner and every other
/// seat: the last action is non-food; on a harvest round each seat feeds two
/// adults from stored food (no fields, animals or cooking improvements, so
/// exactly `min(4, stored)` is consumed); and E056 moves 1 to the owner only.
fn assert_round_boundary(game: &mut Game, expect_move: bool, check_food: bool) -> u8 {
    let snapshot = finish_round(game);
    let players = game.public.players.len();
    let new_round = snapshot.round_before + 1;
    let moved = u32::from(expect_move && snapshot.before_card > 0);
    assert_eq!(
        card_food(game, 0),
        snapshot.before_card - moved,
        "E056 stock at start of round {new_round} (owner last={expect_move})"
    );
    if check_food {
        // Two adults, no fields/animals/cooking improvements: harvest feeding
        // pays 4 food from stored food and begs for any shortfall.
        let feeding = |stored: u32| -> u32 {
            if round_is_harvest(snapshot.round_before) {
                stored.min(4)
            } else {
                0
            }
        };
        let expected_owner = snapshot.before_owner - feeding(snapshot.before_owner) + moved;
        assert_eq!(
            owner_food(game, 0),
            expected_owner,
            "owner food at start of round {new_round} (owner last={expect_move}, round_before={})",
            snapshot.round_before
        );
        for (index, seat) in (1..players).enumerate() {
            let before = snapshot.before_others[index];
            assert_eq!(
                owner_food(game, seat),
                before - feeding(before),
                "seat {seat} must not gain E056 food at start of round {new_round}"
            );
        }
    }
    new_round
}

#[test]
fn e056_on_play_stores_four_food_on_card_and_last_player_moves_one_each_round() {
    let Dealt { mut game, .. } = dealt(2, 1, 0xE056_0001);

    // 2 players with start_player = 1: turn order is seat 1 then seat 0, so
    // the E056 owner (seat 0) is last in turn order.
    wait_for_owner_major_improvement(&mut game);
    let before_owner_food = owner_food(&game, 0);
    let before_opponent_food = owner_food(&game, 1);
    assert_eq!(card_food(&game, 0), 0);

    play_e056_on_major_improvement(&mut game);

    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E056"));
    assert_eq!(
        card_food(&game, 0),
        4,
        "on play places exactly 4 food on the card"
    );
    assert_eq!(
        owner_food(&game, 0),
        before_owner_food,
        "on-play food goes to the card, not directly to the owner's supply"
    );
    assert_eq!(owner_food(&game, 1), before_opponent_food);
    assert_eq!(card_food(&game, 1), 0, "other seats hold no E056 stock");

    // Owner stays last every round (no one takes Meeting Place), so each
    // work-phase start moves one food: 4 -> 3 -> 2 -> 1 -> 0.
    for expected_before in [4u32, 3, 2, 1] {
        assert_eq!(card_food(&game, 0), expected_before);
        let _ = assert_round_boundary(&mut game, true, true);
        assert_eq!(game.public.start_player, 1);
        assert_eq!(card_food(&game, 0), expected_before - 1);
    }
    assert_eq!(card_food(&game, 0), 0);

    // Empty card: the owner is still last, but nothing moves and the card
    // never goes negative.
    let _ = assert_round_boundary(&mut game, true, true);
    assert_eq!(game.public.start_player, 1);
    assert_eq!(card_food(&game, 0), 0, "an empty card stays at 0");
}

#[test]
fn e056_moves_only_after_start_player_alternation_makes_owner_last() {
    // 2 players with start_player = 0: seat 0 acts first, so the owner is not
    // last in turn order.
    let Dealt { mut game, .. } = dealt(2, 0, 0xE056_0002);

    wait_for_owner_meeting_place(&mut game);
    let before_owner_food = owner_food(&game, 0);
    let before_opponent_food = owner_food(&game, 1);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E056".to_owned(),
        },
    })
    .expect("playing E056 on Meeting Place must succeed");

    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E056"));
    assert_eq!(
        game.public.start_player, 0,
        "owner took the start-player token"
    );
    assert_eq!(card_food(&game, 0), 4);
    assert_eq!(owner_food(&game, 0), before_owner_food);
    assert_eq!(owner_food(&game, 1), before_opponent_food);
    let play_round = game.public.round;

    // Boundary 1: owner starts the next round, so the owner is not last.
    let new_round = assert_round_boundary(&mut game, false, true);
    assert_eq!(new_round, play_round + 1);
    assert_eq!(game.public.start_player, 0);
    assert_eq!(card_food(&game, 0), 4, "not last: no food moves");

    // In this round the opponent takes Meeting Place, so the opponent starts
    // the following round and the owner becomes last.
    take_meeting_place(&mut game, 1);
    let new_round = assert_round_boundary(&mut game, true, true);
    assert_eq!(game.public.start_player, 1);
    assert_eq!(card_food(&game, 0), 3, "last: one food moves");
    assert!(new_round >= 3);

    // In the next round the owner takes Meeting Place back, so the owner is
    // not last again and the following boundary moves nothing.
    take_meeting_place(&mut game, 0);
    let _ = assert_round_boundary(&mut game, false, true);
    assert_eq!(game.public.start_player, 0);
    assert_eq!(card_food(&game, 0), 3, "not last again: no food moves");
}

#[test]
fn e056_last_in_turn_order_holds_for_two_three_and_four_players() {
    // Owner seat 0 is last in turn order exactly when start_player == 1 for
    // 2, 3 and 4 players. Every other start player is a negative case.
    let cases: &[(usize, usize, bool)] = &[
        (2, 1, true),
        (2, 0, false),
        (3, 1, true),
        (3, 0, false),
        (3, 2, false),
        (4, 1, true),
        (4, 0, false),
        (4, 2, false),
        (4, 3, false),
    ];
    for (index, &(players, start_player, expect_move)) in cases.iter().enumerate() {
        let seed = 0xE056_1000 + index as u64;
        let Dealt { mut game, .. } = dealt(players, start_player, seed);
        wait_for_owner_major_improvement(&mut game);
        let before_owner = owner_food(&game, 0);
        let before_others: Vec<u32> = (1..players).map(|seat| owner_food(&game, seat)).collect();

        play_e056_on_major_improvement(&mut game);

        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E056"),
            "case {players}p start={start_player}"
        );
        assert_eq!(
            card_food(&game, 0),
            4,
            "case {players}p start={start_player}: on-play stock"
        );
        assert_eq!(
            owner_food(&game, 0),
            before_owner,
            "case {players}p start={start_player}: on-play must not add food to owner supply"
        );
        for (index, seat) in (1..players).enumerate() {
            assert_eq!(
                owner_food(&game, seat),
                before_others[index],
                "case {players}p start={start_player}: seat {seat} supply changed on play"
            );
            assert_eq!(
                card_food(&game, seat),
                0,
                "case {players}p start={start_player}: seat {seat} holds no E056 stock"
            );
        }
        assert_eq!(game.public.start_player, start_player);

        // One full round boundary (harvest-aware) checks both the card stock
        // and the exact food delta for every seat.
        assert_round_boundary(&mut game, expect_move, true);
        assert_eq!(
            game.public.start_player, start_player,
            "case {players}p start={start_player}: idle actions must not change the start player"
        );
    }
}

#[test]
fn e056_fires_at_work_phase_start_dispatch_not_round_start_dispatch() {
    let Dealt { mut game, .. } = dealt(2, 1, 0xE056_0004);
    play_e056_on_major_improvement(&mut game);
    assert_eq!(card_food(&game, 0), 4);
    let before_owner_food = owner_food(&game, 0);
    let before_other_food = owner_food(&game, 1);
    let round = game.public.round;
    let start_player = game.public.start_player;
    assert_eq!(start_player, 1, "owner seat 0 is last in 2p");

    // Round-start dispatch alone: E056's printed timing is the start of the
    // work phase, so nothing may move here.
    let mut round_start = game.clone();
    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let mut pending = None;
    let used = std::collections::BTreeSet::new();
    dispatch_start_round_with_accumulations(
        &round_start.card_set,
        &mut round_start.public.players,
        &mut round_start.public.card_accumulations,
        &mut round_start.cards,
        &mut round_start.public.improvement_market,
        &mut round_start.delayed_well,
        round,
        start_player,
        &used,
        &mut round_start.public.accumulations,
        &mut budget,
        &mut round_start.public.card_uses,
        &mut round_start.public.card_uses_game,
        &round_start.card_use_limits,
        &mut pending,
        &round_start.public.revealed,
    )
    .expect("round-start dispatch must succeed");
    assert_eq!(
        card_food(&round_start, 0),
        4,
        "E056 must stay dormant during EventKind::RoundStart"
    );
    assert_eq!(
        owner_food(&round_start, 0),
        before_owner_food,
        "E056 must not move food at EventKind::RoundStart"
    );

    // Work-phase-start dispatch with the real start player: the owner is last,
    // so exactly one food moves from the card to the owner.
    let mut work_phase_start = game.clone();
    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let mut pending = None;
    dispatch_work_phase_start_with_accumulations(
        &work_phase_start.card_set,
        &mut work_phase_start.public.players,
        &mut work_phase_start.public.card_accumulations,
        &mut work_phase_start.cards,
        &mut work_phase_start.public.improvement_market,
        &mut work_phase_start.delayed_well,
        round,
        start_player,
        &used,
        &mut work_phase_start.public.accumulations,
        &mut work_phase_start.public.space_extra_goods,
        &mut budget,
        &mut work_phase_start.public.card_uses,
        &mut work_phase_start.public.card_uses_game,
        &work_phase_start.card_use_limits,
        &mut pending,
        &work_phase_start.public.revealed,
    )
    .expect("work-phase-start dispatch must succeed");
    assert_eq!(
        card_food(&work_phase_start, 0),
        3,
        "E056 must move 1 food during EventKind::WorkPhaseStart"
    );
    assert_eq!(
        owner_food(&work_phase_start, 0),
        before_owner_food + 1,
        "E056 owner gains the moved food at EventKind::WorkPhaseStart"
    );
    assert_eq!(owner_food(&work_phase_start, 1), before_other_food);
}

#[test]
fn e056_save_load_and_replay_preserve_state_and_effect() {
    let Dealt {
        mut game,
        config,
        set,
        hands,
        start_player,
    } = dealt(2, 1, 0xE056_0005);
    play_e056_on_major_improvement(&mut game);
    assert_eq!(card_food(&game, 0), 4);

    // Cross one boundary so the effect has fired and the card holds 3.
    assert_round_boundary(&mut game, true, true);
    assert_eq!(card_food(&game, 0), 3);

    let saved = game.save_json().expect("save_json must succeed");
    let mut restored = Game::load_json(&saved).expect("load_json must succeed");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(card_food(&restored, 0), 3);
    assert_eq!(owner_food(&restored, 0), owner_food(&game, 0));
    assert_eq!(
        restored.public.players[0].played_cards,
        game.public.players[0].played_cards
    );

    // Continue the original and the restored game with the same idle actions
    // through two more round boundaries: both stay identical and E056 keeps
    // moving one food per round while the owner remains last.
    for _ in 0..2 {
        let target_round = game.public.round + 1;
        while game.public.round < target_round {
            let space = idle_space(&game);
            let action = Action {
                space,
                detail: Detail::None,
            };
            game.apply(action.clone()).expect("original idle action");
            restored
                .apply(action)
                .expect("restored idle action must match original");
            assert_eq!(restored.public.round, game.public.round);
            assert_eq!(card_food(&restored, 0), card_food(&game, 0));
            assert_eq!(owner_food(&restored, 0), owner_food(&game, 0));
        }
    }
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(card_food(&game, 0), 1);
    assert_eq!(card_food(&restored, 0), 1);

    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(start_player),
        &game.log.events,
    )
    .expect("replay must succeed");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(card_food(&replay, 0), card_food(&game, 0));
    assert_eq!(owner_food(&replay, 0), owner_food(&game, 0));
}
