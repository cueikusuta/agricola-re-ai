//! A125 聖職者 (Priest) scenario tests for the gaps left by the existing
//! suites (`tests/` is a protected path in this change).
//!
//! The printed text (`data/bga-card-base-ledger.csv` A125 row: play the
//! occupation while living in a house of exactly 2 clay rooms and gain
//! clay 3 / reed 2 / stone 2 immediately) is already pinned in three places:
//! `tests/card_scenarios/band_a.rs` drives the real engine and asserts the
//! gain in a 2-room clay house, no gain in a 3-room clay house and no gain
//! in a 2-room wooden house; `src/cards/presets.rs` pins the legacy `play`
//! path (clay house grants, wooden house grants nothing); and
//! `src/engine/audit_p2_1_exhaustive_tests.rs` pins the definition-level
//! gain. What was missing is the other side of each boundary (stone house,
//! 1 room), the owner-only scope, the "pays nothing" cost contract of the
//! free occupation, and the play-time-only timing (no delayed, repeated or
//! retroactive grant). Those are asserted here through the real game engine.

use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, House, Space, Supply, Tile};

const CARD: &str = "A125";
const SPEC: &str = include_str!("../../data/bga-card-specs/A125.json");

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_occupation(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

/// A real 2-player game with A125 in seat 0's hand (first occupation at
/// Lessons is free, exactly like the A103 scenario suite).
fn game_with_a125_in_seat0_hand() -> Game {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition(CARD).is_some(),
        "A125 must be in the two-player pool"
    );

    let mut hands = vec![Vec::new(); 2];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }

    let game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 125,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("the A125 scenario game must be constructible");
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    game
}

/// Rebuild `seat`'s farm with `rooms` room tiles at cells `0..rooms` (one
/// connected component, the same layout the `tests/card_scenarios` harness
/// builds) and set the house material. The engine never shrinks rooms below
/// the starting two, so the 1-room case is a synthetic lower boundary for
/// the printed "exactly 2 rooms" condition.
fn set_house_and_rooms(game: &mut Game, seat: usize, house: House, rooms: usize) {
    let player = &mut game.public.players[seat];
    player.house = house;
    for cell in &mut player.farm {
        cell.tile = Tile::Empty;
    }
    for cell in player.farm.iter_mut().take(rooms) {
        cell.tile = Tile::Room;
    }
    assert_eq!(
        player.rooms(),
        rooms,
        "the helper must build exactly N rooms"
    );
}

/// The three printed goods of seat `seat`.
fn goods(game: &Game, seat: usize) -> (u32, u32, u32) {
    let supply = &game.public.players[seat].supply;
    (supply.clay, supply.reed, supply.stone)
}

/// Definition, specification JSON and printed text must agree: a free
/// 0-point occupation whose on-play effect grants clay 3, reed 2 and stone 2
/// only while the owner lives in a house of exactly 2 clay rooms.
#[test]
fn a125_definition_matches_the_printed_card_and_spec() {
    let set = card_set_for_game(2, true);
    let card = set.definition(CARD).expect("A125 definition");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::OnPlayGainIfHouse {
                house: House::Clay,
                rooms: 2,
                good: Good::Clay,
                amount: 3,
            },
            CardEffect::OnPlayGainIfHouse {
                house: House::Clay,
                rooms: 2,
                good: Good::Reed,
                amount: 2,
            },
            CardEffect::OnPlayGainIfHouse {
                house: House::Clay,
                rooms: 2,
                good: Good::Stone,
                amount: 2,
            },
        ],
        "exactly the printed gain: clay 3 / reed 2 / stone 2 from a 2-room clay house",
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A125 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "聖職者");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");

    let effect = &spec["effects"][0];
    assert_eq!(effect["trigger"], "on_play");
    assert_eq!(effect["conditions"][0]["predicate"], "house_is");
    assert_eq!(effect["conditions"][0]["params"]["house"], "clay");
    assert_eq!(effect["conditions"][1]["predicate"], "room_count");
    assert_eq!(effect["conditions"][1]["params"]["n"], 2);
    let steps = effect["steps"].as_array().expect("effect steps");
    assert_eq!(steps.len(), 3);
    for (step, (good, amount)) in steps.iter().zip([("clay", 3), ("reed", 2), ("stone", 2)]) {
        assert_eq!(step["operation"], "gain_resource");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["good"], good);
        assert_eq!(step["params"]["amount"], amount);
    }
    assert_eq!(effect["frequency"], "once_per_play");
    assert_eq!(effect["duration"], "instant");
    assert_eq!(effect["snapshot"], "after_event");
    assert_eq!(effect["decision_owner"], "none");
    assert_eq!(effect["optional"], serde_json::json!(false));
}

/// Trigger met: in a 2-room clay house the three goods arrive during the
/// play action itself (no pending decision, card leaves the hand), and a
/// later action neither repeats nor delays the grant.
#[test]
fn a125_grants_the_three_goods_immediately_in_a_two_room_clay_house() {
    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Clay, 2);
    game.public.players[0].supply = Supply::default();
    assert_eq!(goods(&game, 0), (0, 0, 0));

    game.apply(play_occupation(CARD))
        .expect("A125 must be playable at Lessons");
    assert!(game.pending.is_none(), "the gain raises no decision");
    assert_eq!(
        goods(&game, 0),
        (3, 2, 2),
        "the printed gain is applied during the play action"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));
    assert!(!game.cards.hands[0].iter().any(|card| card == CARD));

    // The opponent's next placement must not grant the goods a second time
    // nor defer them to a later point in the round.
    game.apply(work(Space::Forest))
        .expect("the opponent can place at Forest");
    assert_eq!(
        goods(&game, 0),
        (3, 2, 2),
        "no delayed or repeated grant after the play"
    );
}

/// Trigger not met: the condition is the conjunction of "clay house" and
/// "exactly 2 rooms". Both sides of the room boundary (1 and 3 rooms) and
/// both non-clay materials (wood, stone) must grant nothing; the qualifying
/// middle case is kept in the table as the reference.
#[test]
fn a125_trigger_boundaries_are_clay_house_with_exactly_two_rooms() {
    for (house, rooms, expect_gain) in [
        (House::Clay, 1, false),  // synthetic lower side of "exactly 2"
        (House::Clay, 2, true),   // the printed condition
        (House::Clay, 3, false),  // legal upper side: a third room was built
        (House::Wood, 2, false),  // starting house never qualifies
        (House::Stone, 2, false), // renovated stone house never qualifies
    ] {
        let mut game = game_with_a125_in_seat0_hand();
        set_house_and_rooms(&mut game, 0, house, rooms);
        game.public.players[0].supply = Supply::default();
        game.apply(play_occupation(CARD))
            .expect("the occupation itself is legal regardless of the house");
        assert_eq!(
            goods(&game, 0),
            if expect_gain { (3, 2, 2) } else { (0, 0, 0) },
            "{house:?} with {rooms} rooms: expect_gain={expect_gain}"
        );
    }
}

/// Scope: the goods go to the player who plays the card, even when the
/// neighbour also lives in a qualifying 2-room clay house.
#[test]
fn a125_only_the_player_who_plays_the_card_gains() {
    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Clay, 2);
    set_house_and_rooms(&mut game, 1, House::Clay, 2);
    game.public.players[0].supply = Supply::default();
    game.public.players[1].supply = Supply::default();

    game.apply(play_occupation(CARD))
        .expect("A125 must be playable at Lessons");

    assert_eq!(goods(&game, 0), (3, 2, 2), "the owner gains the goods");
    assert_eq!(
        game.public.players[1].supply,
        Supply::default(),
        "the qualifying neighbour gains nothing"
    );
}

/// Cost: the printed cost is none, so the play consumes nothing — a funded
/// purse keeps every good except the printed gains, and a completely empty
/// purse can still play the occupation (no cost, no prerequisite).
#[test]
fn a125_play_pays_no_cost_and_needs_no_purse() {
    let set = card_set_for_game(2, true);
    assert!(set
        .definition(CARD)
        .expect("A125 definition")
        .cost
        .is_empty());

    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Clay, 2);
    game.public.players[0].supply = Supply {
        wood: 1,
        clay: 5,
        reed: 1,
        stone: 0,
        food: 2,
        grain: 1,
        vegetable: 1,
        ..Supply::default()
    };
    game.apply(play_occupation(CARD))
        .expect("A125 must be playable at Lessons");
    assert_eq!(
        game.public.players[0].supply,
        Supply {
            wood: 1,
            clay: 8,
            reed: 3,
            stone: 2,
            food: 2,
            grain: 1,
            vegetable: 1,
            ..Supply::default()
        },
        "only +3 clay / +2 reed / +2 stone; the free occupation spends nothing"
    );

    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Clay, 2);
    game.public.players[0].supply = Supply::default();
    game.apply(play_occupation(CARD))
        .expect("an empty purse still plays the free occupation");
    assert_eq!(
        game.public.players[0].supply,
        Supply {
            wood: 0,
            clay: 3,
            reed: 2,
            stone: 2,
            food: 0,
            grain: 0,
            vegetable: 0,
            ..Supply::default()
        },
        "nothing is paid even from an empty purse"
    );
}

/// Timing: the house condition is evaluated once, at the moment the card is
/// played. Renovating to clay afterwards never grants the goods, and the
/// goods already granted are final — building a third room later does not
/// revoke them.
#[test]
fn a125_condition_is_evaluated_at_play_time_and_never_revisited() {
    // Play first, renovate afterwards: the wooden house never qualifies.
    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Wood, 2);
    game.public.players[0].supply = Supply::default();
    game.apply(play_occupation(CARD))
        .expect("A125 must be playable at Lessons");
    assert_eq!(
        goods(&game, 0),
        (0, 0, 0),
        "no gain while the house is wooden"
    );

    game.public.players[0].house = House::Clay; // renovation after the play
    game.apply(work(Space::Forest))
        .expect("the opponent can place at Forest");
    assert_eq!(
        goods(&game, 0),
        (0, 0, 0),
        "renovating after the play must not grant the goods retroactively"
    );

    // Conversely, an instant grant is final: later room building does not
    // revoke it and the card is not re-evaluated.
    let mut game = game_with_a125_in_seat0_hand();
    set_house_and_rooms(&mut game, 0, House::Clay, 2);
    game.public.players[0].supply = Supply::default();
    game.apply(play_occupation(CARD))
        .expect("A125 must be playable at Lessons");
    assert_eq!(goods(&game, 0), (3, 2, 2));
    game.public.players[0].farm[2].tile = Tile::Room;
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(
        goods(&game, 0),
        (3, 2, 2),
        "later room building must not revoke the instant gain"
    );
}
