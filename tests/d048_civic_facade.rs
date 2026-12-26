//! D048 Civic Facade through the ordinary game path (Issue #3692).
//!
//! Ledger card_text (data/bga-card-base-ledger.csv row D048):
//! "Before the start of each round, if you have more occupations than
//! improvements in hand, gain 1 food."
//!
//! These integration tests drive D048 only via Game::apply (legal room
//! build, legal minor play at the MeetingPlace, legal occupation plays
//! at Lessons, legal placements across a round boundary). They overlap
//! the happy path of the unit test in src/cards/per_card/d048.rs
//! (d048_legal_build_play_round_income_save_and_replay), which already
//! proves the favourable grant at the round-5 boundary; the distinct
//! value here is measuring the grant as the exact food delta across the
//! round-6 boundary (no harvest feeding there) for the favourable,
//! minority, equality, and not-yet-played cases.
//!
//! Setup constraint: starting hands must be exactly 7 occupations + 7
//! minor improvements per seat (card_set validation), so seat 0 starts
//! with D048 plus six other minors. After playing D048 the hand is
//! 7 occupations vs 6 minors. Playing cost-free occupations
//! at Lessons (first in round 3, second in round 5 for the minority
//! case: Lessons cannot be reused within one round) lowers the count
//! (6 vs 6) or minority (5 vs 6) by the round-6 boundary.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

const CARD: &str = "D048";

fn hands() -> Vec<Vec<String>> {
    let set = card_set_for_game(2, true);
    let mut seat0 = vec![CARD.to_owned()];
    let mut seat1: Vec<String> = Vec::new();
    let mut pool = set
        .definitions
        .iter()
        .filter(|card| card.id != CARD && card.kind == CardKind::Occupation)
        .map(|card| card.id.clone());
    seat0.extend(pool.by_ref().take(7));
    seat1.extend(pool.by_ref().take(7));
    let mut pool = set
        .definitions
        .iter()
        .filter(|card| card.id != CARD && card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone());
    seat0.extend(pool.by_ref().take(6));
    seat1.extend(pool.by_ref().take(7));
    vec![seat0, seat1]
}

fn first_playable_occupation(game: &Game, seat: usize) -> String {
    // Use the engine's own playable hints for Lessons instead of
    // re-deriving playability: can_play(.., extra_food=0) ignores the
    // Lessons fee charged when the player already owns an occupation
    // (engine.rs: playable(CardKind::Occupation, u32::from(occupations > 0))),
    // so a helper based on can_play can select a card that Game::apply
    // rejects as "illegal space Lessons".
    assert_eq!(game.public.active_player, seat);
    game.detail_hints(Space::Lessons)
        .occupations
        .into_iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|def| def.kind == CardKind::Occupation && def.cost.is_empty())
        })
        .expect("seat 0 must hold a cost-free occupation playable at Lessons")
}

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail }).unwrap();
}

fn play_occupation(game: &mut Game) {
    let occupation = first_playable_occupation(game, 0);
    work(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: occupation,
        },
    );
}

/// Plays rounds 1-5 legally following the explicit turn order of the
/// unit test in src/cards/per_card/d048.rs, optionally playing that many
/// occupations at Lessons (minority: first in round 3, second in round 5) and optionally playing D048 in
/// round 5, then returns seat 0's food delta across the round-6 boundary
/// (no harvest feeding at that boundary, so the delta is exactly the
/// D048 round-start grant, if any).
fn food_delta_at_round6_boundary(play_occupations: usize, play_card: bool) -> u32 {
    let set = card_set_for_game(2, true);
    let config = Config {
        players: 2,
        seed: 3070,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands(), 0).unwrap();
    // Rounds 1-2: wood 6 and reed 2 for the third room (a room costs
    // 5 wood + 2 reed; same placements as the unit test), plus Fishing.
    for round in 1..=2 {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        let space = if round == 1 {
            Space::ClayPit
        } else {
            Space::Fishing
        };
        work(&mut game, 1, space, Detail::None);
        assert_eq!(
            game.public.players[0].supply.food, 2,
            "D048 in hand (not played) grants nothing at round boundaries"
        );
    }
    // Round 3: build the third room, then take the printed clay cost.
    work(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );
    work(&mut game, 1, Space::DayLaborer, Detail::None);
    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].rooms(), 3);
    // Round 4: seat 0's two free turns. Occupations are played at Lessons;
    // remaining turns take Fishing / DayLaborer food. Seat 1 takes Forest
    // and ReedBank. (The second occupation costs the 1-food Lessons fee;
    // seat 0 holds 2 food, and Fishing/DayLaborer turns cover it.)
    match play_occupations {
        0 => {
            work(&mut game, 0, Space::Fishing, Detail::None);
            work(&mut game, 1, Space::Forest, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::ReedBank, Detail::None);
        }
        1 => {
            play_occupation(&mut game);
            work(&mut game, 1, Space::Forest, Detail::None);
            work(&mut game, 0, Space::Fishing, Detail::None);
            work(&mut game, 1, Space::ReedBank, Detail::None);
        }
        _ => {
            // Minority line: play the first occupation at Lessons (free),
            // then D048 at the MeetingPlace (paying the 1 clay taken in
            // round 3). Food stays at the 2 held from rounds 1-2.
            play_occupation(&mut game);
            work(&mut game, 1, Space::Forest, Detail::None);
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            );
            work(&mut game, 1, Space::ReedBank, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    let mut boundary_delta: Option<u32> = None;
    // Round 5. In the minority case D048 was already played in round 4
    // (see above), so seat 0's round-5 turns are Fishing then Lessons
    // (the second occupation, 1-food fee funded by Fishing). Otherwise
    // D048 is played at the MeetingPlace as seat 0's first round-5 turn.
    if play_occupations >= 2 {
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        play_occupation(&mut game);
        let before = game.public.players[0].supply.food;
        work(&mut game, 1, Space::Forest, Detail::None);
        boundary_delta = Some(game.public.players[0].supply.food - before);
    } else if play_card {
        let clay_before = game.public.players[0].supply.clay;
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        );
        assert_eq!(game.public.players[0].supply.clay, clay_before - 1);
        let food_after_play = game.public.players[0].supply.food;
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Fishing, Detail::None);
        assert!(game.public.players[0].supply.food > food_after_play);
        let before = game.public.players[0].supply.food;
        work(&mut game, 1, Space::Forest, Detail::None);
        boundary_delta = Some(game.public.players[0].supply.food - before);
    } else {
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(!game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        let before = game.public.players[0].supply.food;
        work(&mut game, 1, Space::ClayPit, Detail::None);
        boundary_delta = Some(game.public.players[0].supply.food - before);
    }
    // The round-6 boundary has been crossed inside the branch above;
    // each branch recorded seat 0 food immediately before and after
    // that crossing in boundary_delta.
    assert_eq!(game.public.round, 6);
    boundary_delta.expect("every round-5 branch records the boundary delta")
}

#[test]
fn d048_grants_one_food_at_round_start_when_occupations_exceed_minors() {
    // 7 occupations vs 6 minors in hand after playing D048.
    assert_eq!(food_delta_at_round6_boundary(0, true), 1);
}

#[test]
fn d048_grants_nothing_when_minors_exceed_occupations() {
    // Playing 2 occupations at Lessons leaves 5 occupations vs 6 minors.
    assert_eq!(food_delta_at_round6_boundary(2, true), 0);
}

#[test]
fn d048_grants_nothing_on_equality() {
    // Playing 1 occupation leaves 6 occupations vs 6 minors: not "more".
    assert_eq!(food_delta_at_round6_boundary(1, true), 0);
}

#[test]
fn d048_grants_nothing_until_actually_played() {
    // Same favourable hand, but D048 stays in hand: no grant.
    assert_eq!(food_delta_at_round6_boundary(0, false), 0);
}
