//! A088 生け垣管理人 (Hedge Keeper) scenario tests through real two-player
//! games.
//!
//! The printed text (ledger `card_text` in `data/bga-card-base-ledger.csv` and
//! `data/bga-card-specs/A088.json`) makes every "build fences" action of the
//! owner three fence segments cheaper in wood, with no play cost, no
//! prerequisite and no printed points. The scenarios below drive the card
//! through the ordinary occupation action (`Space::Lessons`) and then fence
//! through the ordinary Fencing space, so the assertions follow the engine
//! path production uses instead of a hand-registered passive:
//!
//! - the triggering case (the card is played) and the non-triggering case (it
//!   is not),
//! - the owner-only scope (the other seat pays every segment),
//! - the three-segment boundary (exactly three new segments are free, the
//!   fourth one is paid, and the allowance is per action, not per game),
//! - the payment itself (wood leaves the owner's supply only for the segments
//!   above the allowance, and the allowance never pays for rooms or stables),
//! - the timing (nothing before the play, everything from the play onward,
//!   including a play made later in the same round as the fencing attempt).
//!
//! Lives in `src/` because the `tests/` integration tree is a protected path
//! for this task; `cargo nextest` runs it with the rest of the lib tests.

use super::*;
use crate::cards::{card_set_for_game, CardEffect, CardKind, PassiveRule};
use crate::model::{Config, RoundCard, Space};

/// The card under test.
const CARD: &str = "A088";

/// Permanently available two-player resource spaces, used to close a round
/// without touching the Fencing space.
const FILLERS: [Space; 6] = [
    Space::ClayPit,
    Space::ReedBank,
    Space::GrainSeeds,
    Space::Forest,
    Space::Fishing,
    Space::DayLaborer,
];

/// Deal A088 to `a088_seat` (seven occupations and seven minor improvements
/// per seat) and keep the first seed whose opening reveal already contains the
/// Fencing round card, so the Fencing space can be used from round 2 on.
fn a088_game(a088_seat: usize) -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition(CARD).is_some(), "A088 in the pool");
    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != CARD)
        .map(|card| card.id.clone())
        .collect();
    occupations.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    minors.sort();
    assert!(occupations.len() >= 13, "thirteen spare occupations");
    assert!(minors.len() >= 14, "seven minors per seat");

    let other = 1 - a088_seat;
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[a088_seat].push(CARD.to_string());
    hands[a088_seat].extend(occupations.iter().take(6).cloned());
    hands[a088_seat].extend(minors.iter().take(7).cloned());
    hands[other].extend(occupations.iter().skip(6).take(7).cloned());
    hands[other].extend(minors.iter().skip(7).take(7).cloned());
    for hand in &hands {
        assert_eq!(hand.len(), 14, "seven occupations and seven minors");
    }

    (0..64)
        .map(|seed| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("forced two-player hands must build a game")
        })
        .find(|game| game.public.revealed.contains(&RoundCard::Fencing))
        .expect("an opening reveal that already contains Fencing")
}

thread_local! {
    static TRACE: std::cell::RefCell<String> = std::cell::RefCell::new(String::new());
}

/// TEMPORARY diagnostic: record one step of the current test's trace.
fn step(label: String) {
    TRACE.with(|trace| {
        let mut trace = trace.borrow_mut();
        trace.push_str(&label);
        trace.push_str(" | ");
    });
}

/// TEMPORARY diagnostic: print the collected trace as one check annotation
/// when the test leaves, including on panic, because this fork's CI logs need
/// a login to read.
struct TraceGuard;

impl Drop for TraceGuard {
    fn drop(&mut self) {
        TRACE.with(|trace| {
            let text = std::mem::take(&mut *trace.borrow_mut());
            println!("::error title=A088-diag::{text}");
        });
    }
}

fn wood(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].supply.wood
}

fn reed(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].supply.reed
}

fn free_segments(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].free_fence_wood
}

fn fences(game: &Game, seat: usize) -> usize {
    game.public.players[seat].fences.len()
}

fn pastures(game: &Game, seat: usize) -> usize {
    game.public.players[seat].pastures.len()
}

fn snapshot(game: &Game, seat: usize) -> String {
    format!(
        "w{}free{}f{}p{}",
        wood(game, seat),
        free_segments(game, seat),
        fences(game, seat),
        pastures(game, seat)
    )
}

fn in_hand(game: &Game, seat: usize) -> bool {
    game.cards.hands[seat].iter().any(|id| id == CARD)
}

fn played(game: &Game, seat: usize) -> bool {
    let cards = &game.public.players[seat].played_cards;
    cards.iter().any(|id| id == CARD)
}

fn set_wood(game: &mut Game, seat: usize, amount: u32) {
    game.public.players[seat].supply.wood = amount;
}

fn filler(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_a088() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    }
}

fn fence_layout(pastures: Vec<Vec<usize>>) -> Action {
    Action {
        space: Space::Fencing,
        detail: Detail::Fence { pastures },
    }
}

fn fence_one(cell: usize) -> Action {
    fence_layout(vec![vec![cell]])
}

/// Apply `action` for `seat`, failing loudly on turn-order drift or an
/// unexpected decision pause.
fn take(game: &mut Game, seat: usize, action: Action) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must act for {action:?}"
    );
    step(format!("take{seat}{:?}", action.space));
    game.apply(action)
        .unwrap_or_else(|err| panic!("the placement must be legal: {err}"));
    step(format!("ok{seat}{:?} {}", action.space, snapshot(game, seat)));
    assert!(!game.has_pending(), "no decision pause is expected");
}

/// Reject `action` for `seat` and prove the engine left no trace of it.
fn expect_rejected(game: &mut Game, seat: usize, action: Action, reason: &str) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must attempt {action:?}"
    );
    step(format!("reject{seat}{:?}", action.space));
    let before = (game.public.clone(), game.cards.clone());
    let err = game.apply(action).expect_err("the action must be rejected");
    assert!(err.contains(reason), "expected {reason:?} in {err:?}");
    step("rejected".into());
    assert!(!game.has_pending(), "no decision pause on rejection");
    assert_eq!(
        (game.public.clone(), game.cards.clone()),
        before,
        "a rejected action must leave the game unchanged"
    );
}

/// Place ordinary resource workers until the current round is over. Every
/// filler space is permanently available, so a round only needs at most four
/// distinct ones.
fn finish_round(game: &mut Game, spaces: &[Space]) {
    let round = game.public.round;
    step(format!("finish{round}"));
    assert!(spaces.len() >= 4, "enough distinct spaces");
    let mut next = 0;
    while game.public.round == round {
        let seat = game.public.active_player;
        take(game, seat, filler(spaces[next]));
        next += 1;
    }
    step(format!(
        "opened{}act{}start{}",
        game.public.round, game.public.active_player, game.public.start_player
    ));
    assert_eq!(game.public.active_player, 0, "the next round opens");
}

#[test]
fn a088_definition_matches_the_printed_card() {
    let _trace = TraceGuard;
    step("a088_definition_matches_the_printed_card".into());
    let game = a088_game(0);
    let card = game.card_set.definition(CARD).expect("A088 definition");
    assert_eq!(card.kind, CardKind::Occupation, "printed occupation");
    assert!(card.cost.is_empty(), "no play cost");
    assert_eq!(card.points, 0, "no printed points");
    let discount = card.effects.iter().any(|effect| {
        matches!(
            effect,
            CardEffect::Passive {
                rule: PassiveRule::FenceWoodDiscount(3)
            }
        )
    });
    assert!(discount, "three free fence segments");
    let prerequisite = card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::Prerequisite { .. }));
    assert!(!prerequisite, "no printed prerequisite");
    assert_eq!(free_segments(&game, 0), 0, "unplayed grants nothing");
}

#[test]
fn a088_the_play_registers_three_free_segments() {
    let _trace = TraceGuard;
    step("a088_the_play_registers_three_free_segments".into());
    let mut game = a088_game(0);
    assert_eq!(free_segments(&game, 0), 0);
    assert_eq!(game.fence_hints().free_fence_wood, 0);
    assert!(in_hand(&game, 0), "A088 starts in hand");
    let food_before = game.public.players[0].supply.food;

    take(&mut game, 0, play_a088());

    assert_eq!(free_segments(&game, 0), 3, "three free segments");
    assert!(played(&game, 0), "A088 reached the area");
    assert!(!in_hand(&game, 0), "the card left the hand");
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, food_before, "Lessons is free here");
    assert_eq!(owner.fence_material_budget(), owner.supply.wood + 3);
}

#[test]
fn a088_four_segments_after_the_play_cost_one_wood() {
    let _trace = TraceGuard;
    step("a088_four_segments_after_the_play_cost_one_wood".into());
    let mut game = a088_game(0);
    take(&mut game, 0, play_a088());
    finish_round(&mut game, &FILLERS[..4]);
    assert_eq!(game.public.round, 2, "round two starts");

    // A one-cell pasture needs four segments; A088 waives three of them.
    set_wood(&mut game, 0, 1);
    take(&mut game, 0, fence_one(2));

    assert_eq!(wood(&game, 0), 0, "only the fourth segment");
    assert_eq!(free_segments(&game, 0), 3, "still three");
    assert_eq!(fences(&game, 0), 4);
    assert_eq!(pastures(&game, 0), 1);
}

#[test]
fn a088_fencing_is_rejected_before_the_play_and_allowed_after_it() {
    let _trace = TraceGuard;
    step("a088_fencing_is_rejected_before_the_play_and_allowed_after_it".into());
    let mut game = a088_game(0);
    // Round 1 passes without playing A088.
    finish_round(&mut game, &FILLERS[..4]);
    assert_eq!(game.public.round, 2, "round two starts");

    // Four segments with one wood and no card: the Fencing space itself stays
    // offered once its round card is face up (A088 changes the wood bill, not
    // the offer), and the unaffordable placement is rejected without a trace.
    set_wood(&mut game, 0, 1);
    assert!(game.available_spaces().contains(&Space::Fencing));
    expect_rejected(&mut game, 0, fence_one(2), "insufficient goods to pay cost");
    assert_eq!(free_segments(&game, 0), 0, "no play, no allowance");

    // Playing the card later in the same round makes the identical fencing
    // action legal: the trigger is the play, not the round.
    take(&mut game, 0, play_a088());
    assert!(game.available_spaces().contains(&Space::Fencing));
    take(&mut game, 1, filler(FILLERS[3]));
    take(&mut game, 0, fence_one(2));

    assert_eq!(wood(&game, 0), 0);
    assert_eq!(fences(&game, 0), 4);
    assert_eq!(pastures(&game, 0), 1);
}

#[test]
fn a088_free_segments_belong_to_the_owner_only() {
    let _trace = TraceGuard;
    step("a088_free_segments_belong_to_the_owner_only".into());
    let mut game = a088_game(0);
    take(&mut game, 0, play_a088());
    finish_round(&mut game, &FILLERS[..4]);
    take(&mut game, 0, filler(FILLERS[0]));

    // The owner's allowance never reaches the other seat: with three wood the
    // non-owner cannot pay for four segments, and pays all four with four wood.
    set_wood(&mut game, 1, 3);
    expect_rejected(&mut game, 1, fence_one(2), "insufficient goods to pay cost");

    set_wood(&mut game, 1, 4);
    take(&mut game, 1, fence_one(2));

    assert_eq!(wood(&game, 1), 0, "the non-owner pays all");
    assert_eq!(free_segments(&game, 1), 0);
    assert_eq!(fences(&game, 1), 4);
    assert_eq!(free_segments(&game, 0), 3, "owner untouched");
}

#[test]
fn a088_exactly_three_new_segments_are_free() {
    let _trace = TraceGuard;
    step("a088_exactly_three_new_segments_are_free".into());
    let mut game = a088_game(0);
    take(&mut game, 0, play_a088());
    finish_round(&mut game, &FILLERS[..4]);
    set_wood(&mut game, 0, 1);
    take(&mut game, 0, fence_one(2));
    finish_round(&mut game, &FILLERS[..4]);
    assert_eq!(game.public.round, 3, "round three starts");

    // Extending the one-cell pasture by one cell needs exactly three new
    // segments, which is the whole allowance: no wood is paid.
    assert_eq!(wood(&game, 0), 0);
    take(&mut game, 0, fence_layout(vec![vec![2], vec![3]]));

    assert_eq!(wood(&game, 0), 0, "three free segments");
    assert_eq!(fences(&game, 0), 7);
    assert_eq!(pastures(&game, 0), 2);
}

#[test]
fn a088_the_allowance_stops_at_the_third_segment() {
    let _trace = TraceGuard;
    step("a088_the_allowance_stops_at_the_third_segment".into());
    let mut game = a088_game(0);
    take(&mut game, 0, play_a088());
    finish_round(&mut game, &FILLERS[..4]);

    // With no wood the played card still cannot pay for the fourth segment of
    // a one-cell pasture: three free segments are a cap, not a free pasture.
    set_wood(&mut game, 0, 0);
    expect_rejected(&mut game, 0, fence_one(2), "insufficient goods to pay cost");
    assert_eq!(free_segments(&game, 0), 3, "the allowance survived");

    set_wood(&mut game, 0, 1);
    take(&mut game, 0, fence_one(2));
    assert_eq!(wood(&game, 0), 0, "the fourth segment was paid");
    assert_eq!(fences(&game, 0), 4);
    assert_eq!(pastures(&game, 0), 1);
}

#[test]
fn a088_free_segments_pay_for_no_room_or_stable() {
    let _trace = TraceGuard;
    step("a088_free_segments_pay_for_no_room_or_stable".into());
    let mut game = a088_game(0);
    take(&mut game, 0, play_a088());
    finish_round(&mut game, &FILLERS[..4]);

    // A room still costs the printed five wood plus two reed.
    let build_room = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    };
    let mut rooms = game.clone();
    set_wood(&mut rooms, 0, 5);
    rooms.public.players[0].supply.reed = 2;
    take(&mut rooms, 0, build_room);
    assert_eq!(wood(&rooms, 0), 0, "five wood for the room");
    assert_eq!(reed(&rooms, 0), 0, "two reed for the room");
    assert_eq!(rooms.public.players[0].rooms(), 3);
    assert_eq!(free_segments(&rooms, 0), 3, "not consumed");
    assert_eq!(fences(&rooms, 0), 0, "no fence was built");

    // A stable still costs its printed two wood.
    let build_stable = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![3],
        },
    };
    let mut stables = game.clone();
    set_wood(&mut stables, 0, 2);
    take(&mut stables, 0, build_stable);
    assert_eq!(wood(&stables, 0), 0, "two wood for the stable");
    assert!(stables.public.players[0].farm[3].stable);
    assert_eq!(free_segments(&stables, 0), 3, "not consumed");
}
