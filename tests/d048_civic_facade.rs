//! D048 Civic Facade through the ordinary game path (Issue #3692).
//!
//! Ledger card_text (data/bga-card-base-ledger.csv row D048):
//! "Before the start of each round, if you have more occupations than
//! improvements in hand, gain 1 food."
//!
//! These integration tests drive D048 only via Game::apply (legal room
//! build, legal minor play at the MeetingPlace, legal placements across
//! round boundaries). They complement, and intentionally overlap the
//! happy path of, the unit test in src/cards/per_card/d048.rs
//! (d048_legal_build_play_round_income_save_and_replay); the distinct
//! value here is the false-condition and not-yet-played branches observed
//! at a real round boundary, plus equality (occupations == improvements).

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

const CARD: &str = "D048";

fn hands() -> Vec<Vec<String>> {
    let set = card_set_for_game(2, true);
    let mut seat0 = vec![CARD.to_owned()];
    let mut seat1: Vec<String> = Vec::new();
    // Starting hands must be exactly 7 occupations + 7 minor improvements
    // per seat (card_set validation). Seat 0's minors are D048 plus six
    // fillers, so after playing D048 it holds 7 occupations vs 6 minors.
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
    let set = &game.card_set;
    let player = &game.public.players[seat];
    game.cards.hands[seat]
        .iter()
        .filter_map(|id| set.definition(id).map(|def| (id.clone(), def)))
        .filter(|(_, def)| {
            def.kind == CardKind::Occupation
                && def.cost.is_empty()
                && agricola_re_ai::cards::can_play(set, def, player, game.public.round, 0)
        })
        .map(|(id, _)| id)
        .next()
        .expect("seat 0 must hold a cost-free playable occupation for Lessons")
}
fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail }).unwrap();
}

/// Plays rounds 1-4 legally, optionally playing D048 on round 4, then
/// crosses the round-5 boundary and returns seat 0's food afterwards.
/// Feeding at the round-5 boundary costs seat 0 four food (2 people x 2).
fn food_after_round5_boundary(mut play_occupations: usize, play_card: bool, expect_gain: bool) -> u32 {
    let set = card_set_for_game(2, true);
    let config = Config {
        players: 2,
        seed: 3070,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, set, hands(), 0)
            .unwrap();
    // Rounds 1-2: wood/reed, then clay, while D048 is still only in hand.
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
    // Round 3: build the third room, then take clay for the printed cost.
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
    // Round 4: play D048 legally, or keep it in hand and take wood instead.
    if play_card {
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
        assert_eq!(game.public.players[0].supply.food, 2, "no on-play gain");
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
    } else {
        work(&mut game, 0, Space::Forest, Detail::None);
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(!game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
    }
    // Seat 0's remaining round-4 turns: optionally play occupations at
    // Lessons to lower the occupation count, then Fishing placements
    // (each legal once per round) to reach 4 food before the boundary.
    // The 2nd-occupation Lessons fee costs 1 food (paid from the 2 held
    // food plus Fishing gains made earlier in the round).
    let mut seat0_plays_left = 2usize;
    let mut seat1_moves = 0usize;
    while seat0_plays_left > 0 {
        if play_occupations > 0 && seat0_plays_left == 2 {
            // Play one occupation per remaining seat-0 turn until done.
        }
        if play_occupations > 0 {
            let occupation = first_playable_occupation(&game, 0);
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: occupation,
                },
            );
            play_occupations -= 1;
            seat0_plays_left -= 1;
            work(&mut game, 1, if seat1_moves.is_multiple_of(2) { Space::Forest } else { Space::ReedBank }, Detail::None);
            seat1_moves += 1;
            continue;
        }
        // No (more) occupations to play: take Fishing food.
        work(&mut game, 0, Space::Fishing, Detail::None);
        seat0_plays_left -= 1;
        work(&mut game, 1, if seat1_moves.is_multiple_of(2) { Space::Forest } else { Space::ReedBank }, Detail::None);
        seat1_moves += 1;
    }
    assert_eq!(game.public.round, 5);
    let food = game.public.players[0].supply.food;
    assert_eq!(
        food,
        if expect_gain { 1 } else { 0 },
        "boundary: pre-boundary food minus 4 feeding, plus D048 only when favourable"
    );
    food
}

#[test]
fn d048_grants_one_food_at_round_start_when_occupations_exceed_minors() {
    // After playing D048 seat 0 holds 7 occupations vs 6 minors:
    // 4 food - 4 feeding + 1 D048 = 1.
    assert_eq!(food_after_round5_boundary(0, true, true), 1);
}

#[test]
fn d048_grants_nothing_when_minors_exceed_occupations() {
    // Playing 2 occupations at Lessons leaves 5 occupations vs 6 minors.
    assert_eq!(food_after_round5_boundary(2, true, false), 0);
}

#[test]
fn d048_grants_nothing_on_equality() {
    // Playing 1 occupation leaves 6 occupations vs 6 minors: not "more".
    assert_eq!(food_after_round5_boundary(1, true, false), 0);
}

#[test]
fn d048_grants_nothing_until_actually_played() {
    // Same favourable hand, but D048 stays in hand (Forest taken instead
    // of the MeetingPlace play) and no occupation is played: no grant.
    assert_eq!(food_after_round5_boundary(0, false, false), 0);
}
