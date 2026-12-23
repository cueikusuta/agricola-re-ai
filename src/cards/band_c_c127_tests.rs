//! Contract tests for C127 愛人 (Lover).
//!
//! Each test replays one case of `data/bga-card-tests/C127.json` through the
//! real occupation action (`Space::Lessons`, free for the first occupation):
//! playing the card pays one food per round that has not started yet
//! (`14 - round`) and grows the family without needing a spare room.
//!
//! The numbers are read from the contract file, so the file and the engine
//! cannot drift apart. Only the affordable contract cases are covered here.

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Space};

const CARD: &str = "C127";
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

/// A three-player game in `round` whose first seat holds C127.
fn game_in_round(round: u32) -> Game {
    let set = card_set_for_game(PLAYERS, true);
    assert!(set.definition(CARD).is_some(), "3-player set has C127");
    let mut hands = vec![Vec::new(); PLAYERS];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut filler = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let held = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(filler.by_ref().take(7 - held).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: PLAYERS,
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

fn assert_contract_case(id: &str) {
    let case = contract_case(id);
    let round = number(&case["setup"]["round"]);
    let food = number(&case["setup"]["resources"]["food"]);
    let paid = number(&case["expected"]["resources_spent"]["food"]);
    let gained = number(&case["expected"]["family_members_gained"]);
    assert_eq!(case["action"]["play"], CARD);
    assert_eq!(case["expected"]["room_required"].as_bool(), Some(false));
    assert_eq!(paid, 14 - round, "{id}: one food per unstarted round");

    let mut game = game_in_round(round);
    game.public.players[0].supply.food = food;
    let before = game.public.players[0].clone();
    assert_eq!(
        before.rooms(),
        usize::from(before.family),
        "{id}: every room is already occupied"
    );

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    })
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
