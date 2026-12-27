//! Contract tests for C127 愛人 (Lover).
//!
//! Each test replays one case of `data/bga-card-tests/C127.json` through the
//! real occupation action (`Space::Lessons`, free for the first occupation):
//! playing the card pays one food per round that has not started yet
//! (`14 - round`) and grows the family without needing a spare room.
//!
//! The numbers are read from the contract file, so the file and the engine
//! cannot drift apart.
//!
//! The remaining tests cover the rest of the printed rule: the payment and the
//! growth are both mandatory, so the card is unplayable when either cannot
//! happen, and the growth is a Family Growth action that D160 助産師 reacts to.

use crate::cards::{card_set_for_game, verified_band_d_cards, CardKind};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Space};

const CARD: &str = "C127";
const MIDWIFE: &str = "D160";
const PLAYERS: usize = 3;

fn contract_case(id: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("bga-card-tests")
        .join("C127.json");
    let text = std::fs::read_to_string(path).expect("read the C127 contract");
    let contract: serde_json::Value = serde_json::from_str(&text).expect("valid contract JSON");
    contract["cases"]
        .as_array()
        .expect("contract cases")
        .iter()
        .find(|case| case["id"] == id)
        .unwrap_or_else(|| panic!("missing contract case {id}"))
        .clone()
}

fn number(value: &serde_json::Value) -> u32 {
    let number = value.as_u64().expect("contract number");
    u32::try_from(number).expect("contract number fits u32")
}

/// A game in `round` whose first seat holds C127.
fn game_in_round(players: usize, round: u32) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition(CARD).is_some(), "the set has C127");
    // D160 is not dealt in new games yet; add its real definition for tests.
    if set.definition(MIDWIFE).is_none() {
        let midwife = verified_band_d_cards()
            .into_iter()
            .find(|card| card.id == MIDWIFE)
            .expect("D160 is defined");
        set.definitions.push(midwife);
    }
    let mut hands = vec![Vec::new(); players];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut filler = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD && card.id != MIDWIFE);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let held = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(filler.by_ref().take(7 - held).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players,
        seed: 127,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("the C127 game builds");
    for _ in 1..round {
        let card = game.hidden_round_deck.remove(0);
        game.public.revealed.push(card);
    }
    game.public.round = u8::try_from(round).expect("round fits u8");
    game
}

/// Take `id` out of the deck and every hand. The caller gives it a new place,
/// because the engine rejects a position where a card is missing or duplicated.
fn take_from_deal(game: &mut Game, id: &str) {
    game.cards.undealt.retain(|card| card != id);
    for hand in &mut game.cards.hands {
        hand.retain(|card| card != id);
    }
}

fn play_lover(space: Space) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    }
}

/// C127 is neither offered nor accepted on `space`, and nothing changes.
fn assert_unplayable(game: &mut Game, space: Space, why: &str) {
    let offered = game.detail_hints(space).occupations;
    assert!(!offered.iter().any(|id| id == CARD), "{why}: not offered");
    let before = (game.public.clone(), game.cards.hands.clone());
    assert!(game.apply(play_lover(space)).is_err(), "{why}: rejected");
    assert_eq!(game.public, before.0, "{why}: public state is untouched");
    assert_eq!(game.cards.hands, before.1, "{why}: hands are untouched");
}

/// C127 is offered on `space`, spends all of the owner's food and grows once.
fn assert_playable_for_all_food(game: &mut Game, space: Space, why: &str) {
    let family = game.public.players[0].family;
    let offered = game.detail_hints(space).occupations;
    assert!(offered.iter().any(|id| id == CARD), "{why}: offered");
    game.apply(play_lover(space))
        .unwrap_or_else(|err| panic!("{why}: C127 must be playable: {err}"));
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == CARD), "{why}");
    assert_eq!(owner.supply.food, 0, "{why}: food left");
    assert_eq!(owner.family, family + 1, "{why}: family");
}

fn assert_contract_case(id: &str) {
    let case = contract_case(id);
    let round = number(&case["setup"]["round"]);
    let food = number(&case["setup"]["resources"]["food"]);
    let paid = number(&case["expected"]["resources_spent"]["food"]);
    let gained = number(&case["expected"]["family_members_gained"]);
    assert_eq!(case["action"]["play"], CARD);
    assert_eq!(case["expected"]["room_required"].as_bool(), Some(false));
    assert_eq!(paid, 14 - round, "{id}: one food per unstarted round");

    let mut game = game_in_round(PLAYERS, round);
    game.public.players[0].supply.food = food;
    let before = game.public.players[0].clone();
    assert_eq!(
        before.rooms(),
        usize::from(before.family),
        "{id}: every room is already occupied"
    );

    game.apply(play_lover(Space::Lessons))
        .unwrap_or_else(|err| panic!("{id}: C127 must be playable: {err}"));

    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|card| card == CARD));
    assert_eq!(owner.supply.food, food - paid, "{id}: food paid");
    assert_eq!(u32::from(owner.family - before.family), gained, "{id}");
    assert_eq!(u32::from(owner.newborns - before.newborns), gained, "{id}");
    assert_eq!(owner.rooms(), before.rooms(), "{id}: no room is built");
    // The growth comes from the card: one person was placed, on Lessons only.
    assert_eq!(game.public.workers_placed[0], 1, "{id}");
    assert!(!game.public.used.contains(&Space::FamilyGrowthNoRoom));
}

/// C127-normal: round 5, nine unstarted rounds.
#[test]
fn c127_normal_pays_nine_food_in_round_five() {
    assert_contract_case("C127-normal");
}

/// C127-early-game: round 1, thirteen unstarted rounds.
#[test]
fn c127_early_game_pays_thirteen_food_in_round_one() {
    assert_contract_case("C127-early-game");
}

/// C127-late-game: round 12, two unstarted rounds.
#[test]
fn c127_late_game_pays_two_food_in_round_twelve() {
    assert_contract_case("C127-late-game");
}

/// One food short of the nine unstarted rounds in round 5: no free card.
#[test]
fn c127_cannot_be_played_without_the_full_payment() {
    let mut game = game_in_round(PLAYERS, 5);
    game.public.players[0].supply.food = 8;
    assert_unplayable(&mut game, Space::Lessons, "eight food in round 5");

    game.public.players[0].supply.food = 9;
    assert_playable_for_all_food(&mut game, Space::Lessons, "nine food in round 5");
}

/// The occupation fee (two food on Extra Lessons in a three-player game) is
/// paid first, so the owner needs the fee plus the nine unstarted rounds.
#[test]
fn c127_payment_comes_on_top_of_the_lessons_fee() {
    let mut game = game_in_round(PLAYERS, 5);
    game.public.players[0].supply.food = 10;
    assert_unplayable(&mut game, Space::ExtraLessons, "ten food with a fee");

    game.public.players[0].supply.food = 11;
    assert_playable_for_all_food(&mut game, Space::ExtraLessons, "eleven food with a fee");
}

/// A family of five cannot grow, so the mandatory growth blocks the play.
#[test]
fn c127_cannot_be_played_with_a_full_family() {
    let mut game = game_in_round(PLAYERS, 5);
    game.public.players[0].supply.food = 9;
    game.public.players[0].family = 5;
    assert_unplayable(&mut game, Space::Lessons, "five people");

    game.public.players[0].family = 4;
    assert_playable_for_all_food(&mut game, Space::Lessons, "four people");
}

/// B003 密造酒 plays the drawn occupation for two food or passes it left. A
/// C127 its owner cannot pay for on top of that fee is passed.
#[test]
fn c127_drawn_by_moonshine_is_passed_unless_it_can_be_paid() {
    for (food, played) in [(10, false), (11, true)] {
        let mut game = game_in_round(PLAYERS, 5);
        // Seat 0 holds only B003 and C127, so the draw can only be C127.
        take_from_deal(&mut game, "B003");
        take_from_deal(&mut game, CARD);
        let rest = std::mem::take(&mut game.cards.hands[0]);
        game.cards.undealt.extend(rest);
        game.cards.hands[0] = vec!["B003".into(), CARD.into()];
        game.public.players[0].supply.food = food;
        let family = game.public.players[0].family;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B003".into(),
            },
        })
        .unwrap_or_else(|err| panic!("B003 with {food} food: {err}"));

        let owner = &game.public.players[0];
        let in_front = owner.played_cards.iter().any(|id| id == CARD);
        let passed = game.cards.hands[1].iter().any(|id| id == CARD);
        assert_eq!(in_front, played, "{food} food: played");
        assert_eq!(passed, !played, "{food} food: passed left");
        assert_eq!(owner.family, family + u8::from(played), "{food} food");
        assert_eq!(owner.supply.food, if played { 0 } else { food });
    }
}

/// Grain gained by the D160 owner in `midwife_seat` when seat 0 plays C127 in
/// round 5 of a four-player game, with its first or its second person.
fn midwife_grain(midwife_seat: usize, first_person: bool) -> u32 {
    let mut game = game_in_round(4, 5);
    take_from_deal(&mut game, MIDWIFE);
    game.public.players[midwife_seat]
        .played_cards
        .push(MIDWIFE.into());
    if !first_person {
        let spaces = [
            Space::DayLaborer,
            Space::ClayPit,
            Space::Forest,
            Space::Copse,
        ];
        for space in spaces {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("{space:?}: {err}"));
        }
    }
    assert_eq!(game.public.active_player, 0);
    // Nine unstarted rounds, plus one for the second-occupation fee when D160
    // is the lover's own card.
    game.public.players[0].supply.food = 9 + u32::from(midwife_seat == 0);
    let before = game.public.players[midwife_seat].supply.grain;
    assert_playable_for_all_food(&mut game, Space::Lessons, "C127 with D160 in play");
    game.public.players[midwife_seat].supply.grain - before
}

/// The growth from C127 is a Family Growth action, so D160 reacts to another
/// player's first person of the round, and to nothing else.
#[test]
fn c127_growth_notifies_midwife_for_the_first_person_only() {
    assert_eq!(midwife_grain(1, true), 1, "another player's first person");
    assert_eq!(midwife_grain(1, false), 0, "another player's second person");
    assert_eq!(midwife_grain(0, true), 0, "the D160 owner's own growth");
}
