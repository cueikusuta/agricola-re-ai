//! E093 牽引役 (Motivator): on the owner's first work turn of each round, when
//! no farmyard space is unused, place one person from the general supply.
//!
//! Ruling (docs/rule-decisions.md 2026-12-24): the person is round-only — the
//! family never grows, the person is never fed and never scored, and it goes
//! back to the supply in the returning-home phase, so the next round can grant
//! again. Contract: data/bga-card-tests/E093.json.

use agricola_re_ai::cards::{card_definition, verified_basic_card_set};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, Space, Tile};
use agricola_re_ai::worker_placement_ops::seat_temporary_workers_remaining;

const CARD: &str = "E093";

fn work(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("worker placement applies");
}

/// Use every unused farmyard space without touching rooms, stables, fences or
/// the field-connectivity rule.
fn fill_farmyard(player: &mut Player) {
    for cell in player.farm.iter_mut() {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
}

/// Two-player game with a round-start trigger already run and seat 0 holding
/// E093 (when `with_card` is set) in the played area; with `full_farmyard`
/// every space of both farms is used. `Game::with_cards` opens round 1 itself,
/// so the helper opens the next round after moving the card into play — that
/// is what makes the printed "first turn of the round" see the card.
fn e093_game(seed: u64, full_farmyard: bool, with_card: bool) -> Game {
    let mut set = verified_basic_card_set(2).expect("verified 2-player set");
    set.definitions.push(
        card_definition(CARD).expect("E093 is registered through its per-card file"),
    );
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("E093 scenario setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != CARD);
    }
    game.cards.undealt.retain(|id| id != CARD);
    for player in &mut game.public.players {
        if full_farmyard {
            fill_farmyard(player);
        }
    }
    if with_card {
        game.public.players[0].played_cards.push(CARD.to_owned());
    }
    game.public.start_player = 0;
    game.start_round().expect("round 1 starts");
    game
}

/// Contract E093-normal + E093-multiple-rounds: the granted person is a real
/// third placement for seat 0, the round ends only after it is placed, and the
/// next round grants again because the person returned to the supply.
#[test]
fn e093_extra_person_acts_this_round_then_returns_to_the_supply() {
    let mut game = e093_game(3445, true, true);
    let opening_round = game.public.round;
    assert_eq!(game.public.work_quota, vec![3, 2]);
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
    game.validate().expect("granted person is a valid state");

    work(&mut game, Space::Forest);
    work(&mut game, Space::ClayPit);
    work(&mut game, Space::ReedBank);
    work(&mut game, Space::Fishing);
    assert_eq!(
        game.public.workers_placed,
        vec![2, 2],
        "the granted person is still to be placed"
    );
    assert_eq!(
        game.public.active_player, 0,
        "the round ends only after the granted placement"
    );

    work(&mut game, Space::DayLaborer);
    assert_eq!(game.public.round, opening_round + 1);
    for player in &game.public.players {
        assert_eq!(player.family, 2, "the family never grows");
    }
    assert_eq!(
        game.public.work_quota,
        vec![3, 2],
        "the next round grants the person again"
    );
    assert_eq!(game.public.workers_placed, vec![0, 0]);
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
}

/// Contract E093-spaces-available: while the farmyard still has an unused
/// space the card stays dormant — the round keeps the plain family quota and
/// no round-only person ever appears.
#[test]
fn e093_unused_farmyard_space_places_nothing() {
    let mut game = e093_game(3446, false, true);
    let opening_round = game.public.round;
    assert_eq!(game.public.work_quota, vec![2, 2]);
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);

    work(&mut game, Space::Forest);
    work(&mut game, Space::ClayPit);
    work(&mut game, Space::ReedBank);
    work(&mut game, Space::Fishing);
    assert_eq!(
        game.public.round,
        opening_round + 1,
        "four placements finish the round: two per seat, no granted person"
    );
    assert_eq!(game.public.work_quota, vec![2, 2]);
    assert!(game.public.temporary_workers.is_empty());
    game.validate().expect("dormant card leaves a valid state");
}
