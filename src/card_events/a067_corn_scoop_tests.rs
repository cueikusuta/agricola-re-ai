//! A067 穀物スコップ (Corn Scoop) scenario tests driven through the real
//! engine placement path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/A067.json`): 「小麦の種」のアクションスペースを使うたびに、
//! 追加で小麦1を得る。 Cost: wood 1. Prerequisite: none. Printed points: 0.
//!
//! The older tests inject the card with `place_played_card`. The tests here
//! instead play A067 from the hand with `Detail::PlayMinor`, so the wood
//! payment, the rejection without wood, and the first use after play all go
//! through the same path a real game uses.

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::Transition;

const CARD: &str = "A067";

fn forced_hands(
    set: &CardSet,
    players: usize,
    seat0_occ_first: Option<&str>,
    seat0_minor_first: Option<&str>,
) -> Vec<Vec<String>> {
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..players {
        let first_occ = if seat == 0 { seat0_occ_first } else { None };
        let first_minor = if seat == 0 { seat0_minor_first } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, first_minor);
        hands.push([occ, minor].concat());
    }
    hands
}

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut std::collections::BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_string());
        used.insert(id.to_string());
        if let Some(pos) = pool.iter().position(|c| c == id) {
            pool.remove(pos);
        }
    }
    let mut index = 0;
    while out.len() < 7 {
        assert!(index < pool.len(), "card pool ran out of cards");
        let id = pool[index].clone();
        index += 1;
        if used.contains(&id) {
            continue;
        }
        out.push(id.clone());
        used.insert(id);
    }
    *pool = pool[index..].to_vec();
    out
}

/// Two-player game where seat 0 holds A067 in hand.
fn game_with_a067_in_seat0_hand() -> Game {
    let set = verified_basic_card_set(2).expect("verified card set");
    let hands = forced_hands(&set, 2, None, Some(CARD));
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

fn act(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn place(game: &mut Game, player: usize, action: Action, why: &str) {
    game.public.active_player = player;
    assert_eq!(
        game.apply_with_plans(action, None, None, &SimpleHarvestDetails),
        Ok(Transition::Completed),
        "{why}"
    );
}

fn grain(game: &Game, player: usize) -> u32 {
    game.public.players[player].supply.grain
}

fn play_a067_from_hand(game: &mut Game, player: usize) {
    place(
        game,
        player,
        act(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.into(),
            },
        ),
        "playing A067 from hand at the Minor Improvement space must complete",
    );
}

#[test]
fn a067_play_pays_exactly_one_wood_and_moves_card_to_played_area() {
    let mut game = game_with_a067_in_seat0_hand();
    game.public.players[0].supply.wood = 2;
    play_a067_from_hand(&mut game, 0);

    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "the printed cost is exactly 1 wood"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&CARD.to_string()),
        "A067 must sit in the owner's played area"
    );
    assert!(
        !game.cards.hands[0].contains(&CARD.to_string()),
        "A067 must leave the hand"
    );
    assert_eq!(
        grain(&game, 0),
        0,
        "playing the card is not a use of Grain Seeds, so nothing is gained"
    );
}

#[test]
fn a067_play_without_wood_is_rejected_and_keeps_card_in_hand() {
    let mut game = game_with_a067_in_seat0_hand();
    game.public.players[0].supply.wood = 0;
    game.public.active_player = 0;
    let result = game.apply_with_plans(
        act(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.into(),
            },
        ),
        None,
        None,
        &SimpleHarvestDetails,
    );
    assert!(result.is_err(), "the 1 wood cost cannot be paid");
    assert!(
        game.cards.hands[0].contains(&CARD.to_string()),
        "a rejected play leaves A067 in hand"
    );
    assert!(
        !game.public.players[0]
            .played_cards
            .contains(&CARD.to_string()),
        "a rejected play must not place A067"
    );
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn a067_card_played_from_hand_adds_one_grain_on_next_grain_seeds_use() {
    let mut game = game_with_a067_in_seat0_hand();
    let mut control = game_with_a067_in_seat0_hand();
    game.public.players[0].supply.wood = 1;
    control.public.players[0].supply.wood = 1;

    play_a067_from_hand(&mut game, 0);
    place(
        &mut game,
        1,
        act(Space::DayLaborer, Detail::None),
        "P1 filler action must complete",
    );
    place(
        &mut game,
        0,
        act(Space::GrainSeeds, Detail::None),
        "the owner's Grain Seeds use must complete",
    );

    place(
        &mut control,
        1,
        act(Space::DayLaborer, Detail::None),
        "control P1 filler action must complete",
    );
    place(
        &mut control,
        0,
        act(Space::GrainSeeds, Detail::None),
        "control Grain Seeds use must complete",
    );

    assert_eq!(
        grain(&game, 0),
        grain(&control, 0) + 1,
        "the owner gets exactly one extra grain on top of the space gain"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&CARD.to_string()),
        "the effect does not consume or remove the card"
    );
}

#[test]
fn a067_other_players_grain_seeds_use_does_not_pay_the_owner() {
    let mut game = game_with_a067_in_seat0_hand();
    game.public.players[0].supply.wood = 1;
    play_a067_from_hand(&mut game, 0);
    place(
        &mut game,
        1,
        act(Space::GrainSeeds, Detail::None),
        "P1's Grain Seeds use must complete",
    );
    assert_eq!(
        grain(&game, 0),
        0,
        "only the card owner's use of Grain Seeds pays A067"
    );
}

#[test]
fn a067_owner_using_a_non_grain_seeds_space_gains_nothing() {
    let mut game = game_with_a067_in_seat0_hand();
    game.public.players[0].supply.wood = 1;
    play_a067_from_hand(&mut game, 0);
    place(
        &mut game,
        1,
        act(Space::DayLaborer, Detail::None),
        "P1 filler action must complete",
    );
    place(
        &mut game,
        0,
        act(Space::Forest, Detail::None),
        "the owner's Forest use must complete",
    );
    assert_eq!(
        grain(&game, 0),
        0,
        "Forest is outside the A067 target space"
    );
}
