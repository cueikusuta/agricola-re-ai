//! E125 遅れてきた旅人 (Delayed Wayfarer): on play gain 1 building resource
//! of choice; in the played round only, place 1 person from the personal
//! supply.
//!
//! The resource travels as `PlayOccupationChoice` action data (the B113/B141
//! occupation-choice precedent) and the extra person is the E093 mechanism:
//! one extra `work_quota` placement plus a `ReturnToSupply` entry in
//! `PublicState::temporary_workers`, returned by the round boundary. The
//! printed "after all placements" timing is approximated by granting the
//! quota at play time (usable from the owner's next turn of the same round);
//! see `docs/rule-decisions.md` 2026-12-25. Contract:
//! data/bga-card-tests/E125.json.

use agricola_re_ai::cards::{card_definition, CardKind, verified_basic_card_set};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, Tile};
use agricola_re_ai::worker_placement_ops::{
    seat_temporary_workers_remaining, TemporaryWorkerReturnPolicy,
};

const CARD: &str = "E125";

fn work(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("worker placement applies");
}

fn play_e125(game: &mut Game, option: usize) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationChoice {
            card_id: CARD.to_owned(),
            option,
        },
    })
    .expect("E125 play applies");
}

/// Two-player game at the opening of its first round, seat 0 to act and
/// holding E125 in hand. `Game::with_cards` opens round 1 itself, so the
/// card is moved into seat 0's hand before any action is logged.
fn e125_game(seed: u64) -> Game {
    let mut set = verified_basic_card_set(2).expect("verified 2-player set");
    set.definitions.push(
        card_definition(CARD).expect("E125 is registered through its per-card file"),
    );
    // Build explicit hands (7 occupations + 7 minors per seat) with E125 in
    // seat 0 hand, then pin seat 0 as start player. Game::with_cards draws
    // the start player from the seed-derived RNG, so seed 3601 opens with
    // seat 1 to act and the scenario assumptions break.
    let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool: Vec<String> = Vec::new();
        let mut filler: Vec<String> = Vec::new();
        for card in set.definitions.iter().filter(|card| card.kind == kind) {
            if card.id == CARD {
                pool.push(card.id.clone());
            } else {
                filler.push(card.id.clone());
            }
        }
        pool.extend(filler);
        for (hand, dealt) in hands.iter_mut().zip(pool.chunks(7)) {
            hand.extend_from_slice(dealt);
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("E125 scenario setup");
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert_eq!(game.public.active_player, 0, "seat 0 acts first");
    game
}

fn supply_of(game: &Game, seat: usize) -> (u32, u32, u32, u32) {
    let supply = &game.public.players[seat].supply;
    (supply.wood, supply.clay, supply.reed, supply.stone)
}

/// Contract E125-normal: whichever building resource is chosen, exactly that
/// one increases by 1 on play.
#[test]
fn e125_play_gains_the_chosen_building_resource() {
    for option in 0..4 {
        let mut game = e125_game(3596 + option as u64);
        let before = supply_of(&game, 0);
        play_e125(&mut game, option);
        let after = supply_of(&game, 0);
        let expected = [
            (before.0 + 1, before.1, before.2, before.3),
            (before.0, before.1 + 1, before.2, before.3),
            (before.0, before.1, before.2 + 1, before.3),
            (before.0, before.1, before.2, before.3 + 1),
        ][option];
        assert_eq!(
            after, expected,
            "option {option} gains exactly the chosen building resource"
        );
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "E125 entered the played area"
        );
    }
}

/// Contract E125-extra-person + E125-not-next-round: the played round gains
/// one extra placement for the owner; the person acts that round, returns at
/// the boundary, and no later round offers the grant again.
#[test]
fn e125_extra_person_acts_in_the_played_round_only() {
    let mut game = e125_game(3601);
    assert_eq!(game.public.work_quota, vec![2, 2]);
    play_e125(&mut game, 0);
    assert_eq!(
        game.public.work_quota,
        vec![3, 2],
        "seat 0 gains exactly one extra placement this round"
    );
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
    assert_eq!(
        game.public.temporary_workers.get(&0).map(|grants| grants[0].clone()),
        Some((CARD.to_owned(), TemporaryWorkerReturnPolicy::ReturnToSupply))
    );
    assert_eq!(
        game.public.players[0].family, 2,
        "the person from the supply never joins the family"
    );
    game.validate()
        .expect("a granted person is a structurally valid state");

    work(&mut game, Space::Forest);
    work(&mut game, Space::ClayPit);
    work(&mut game, Space::ReedBank);
    assert_eq!(
        game.public.workers_placed,
        vec![2, 2],
        "seat 0 still has the granted person to place"
    );
    assert_eq!(
        game.public.active_player, 0,
        "the round ends only after the granted placement"
    );

    work(&mut game, Space::Fishing);
    assert_eq!(
        game.public.work_quota,
        vec![2, 2],
        "the next round keeps the plain family quota: E125 does not fire again"
    );
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
    assert!(game.public.temporary_workers.is_empty());
    for player in &game.public.players {
        assert_eq!(player.family, 2, "the family never grows");
    }
    game.validate()
        .expect("the round after the return is a valid state");
}

/// The printed resource gain is mandatory, so the plain occupation detail
/// (which cannot carry the choice) is refused and nothing is played.
#[test]
fn e125_plain_occupation_play_is_refused() {
    let mut game = e125_game(3602);
    let before = supply_of(&game, 0);
    let result = game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    });
    assert!(result.is_err(), "plain play cannot express the resource choice");
    assert!(
        !game.public.players[0].played_cards.iter().any(|id| id == CARD),
        "E125 did not enter the played area"
    );
    assert!(
        game.cards.hands[0].iter().any(|id| id == CARD),
        "E125 is still in hand"
    );
    assert_eq!(supply_of(&game, 0), before, "no resource was gained");
    assert_eq!(
        game.public.work_quota,
        vec![2, 2],
        "no extra person was granted"
    );
}

/// An option index outside the four building resources is refused.
#[test]
fn e125_out_of_range_choice_is_refused() {
    let mut game = e125_game(3603);
    let result = game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationChoice {
            card_id: CARD.to_owned(),
            option: 4,
        },
    });
    assert!(result.is_err(), "option 4 is not a building resource choice");
    assert!(
        !game.public.players[0].played_cards.iter().any(|id| id == CARD),
        "E125 did not enter the played area"
    );
    assert!(
        game.cards.hands[0].iter().any(|id| id == CARD),
        "E125 is still in hand"
    );
    assert_eq!(game.public.work_quota, vec![2, 2]);
}

/// Contract E125-no-person-in-supply: with all five persons already in the
/// family, playing E125 still gains the resource but grants no extra person.
#[test]
fn e125_no_person_left_in_the_supply_grants_nothing() {
    let mut game = e125_game(3604);
    for player in &mut game.public.players {
        player.family = 5;
        for cell in player.farm.iter_mut().skip(1).take(3) {
            cell.tile = Tile::Room;
        }
    }
    game.public.start_player = 0;
    game.start_round().expect("round opens with the full families");
    assert_eq!(game.public.work_quota, vec![5, 5]);
    assert_eq!(game.public.active_player, 0);

    let before = supply_of(&game, 0);
    play_e125(&mut game, 3);
    assert_eq!(
        supply_of(&game, 0),
        (before.0, before.1, before.2, before.3 + 1),
        "the chosen stone is still gained"
    );
    assert_eq!(
        game.public.work_quota,
        vec![5, 5],
        "nothing is left in the personal supply to place"
    );
    assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
    assert!(game.public.temporary_workers.is_empty());
}
