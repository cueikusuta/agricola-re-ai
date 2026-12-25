//! B010 移動住宅 (Caravan) scenario tests through real two-player games.
//!
//! The printed text (ledger `card_text`, `data/bga-card-specs/B010.json`)
//! makes this card a home for one family member. The scenarios below pay the
//! printed cost (3 wood + 3 food) or prove the rejection is atomic, pin the
//! owner-only scope and the one-person capacity boundary, and check the
//! timing: the room check runs before the card play (2016 Lookout rules), so
//! only an already-played B010 supplies the extra housing.

use super::*;
use crate::cards::{card_set_for_game, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::{Config, Good, RoundCard, Space};

const CARD: &str = "B010";
const SPEC: &str = include_str!("../../data/bga-card-specs/B010.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/B010.json");

/// Deal B010 to `b010_seat` in the standard two-player pool, then play
/// complete rounds until Family Growth with a Room is actually revealed.
/// Both seats get seven occupations and seven minor improvements.
fn forced_game(b010_seat: usize) -> Game {
    let set = card_set_for_game(2, true);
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
    assert!(occs.len() >= 14, "seven occupations per seat");
    assert!(minors.len() >= 14, "seven minors per seat");
    assert!(minors.iter().any(|id| id == CARD), "B010 in the pool");
    let others: Vec<String> = minors.iter().filter(|id| *id != CARD).cloned().collect();
    assert!(others.len() >= 13, "six spare minors beside B010");
    let mut seat0_minor: Vec<String> = Vec::new();
    let mut seat1_minor: Vec<String> = Vec::new();
    if b010_seat == 0 {
        seat0_minor.push(CARD.to_string());
        seat0_minor.extend(others.iter().take(6).cloned());
        seat1_minor.extend(others.iter().skip(6).take(7).cloned());
    } else {
        seat0_minor.extend(others.iter().take(7).cloned());
        seat1_minor.push(CARD.to_string());
        seat1_minor.extend(others.iter().skip(7).take(6).cloned());
    }
    let mut seat0: Vec<String> = occs.iter().take(7).cloned().collect();
    seat0.extend(seat0_minor);
    let mut seat1: Vec<String> = occs.iter().skip(7).take(7).cloned().collect();
    seat1.extend(seat1_minor);
    assert_eq!(seat0.len(), 14, "seat 0 deals seven and seven");
    assert_eq!(seat1.len(), 14, "seat 1 deals seven and seven");
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 10,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1],
        0,
    )
    .expect("the forced hands must build a valid game");
    while !game
        .public
        .revealed
        .contains(&RoundCard::FamilyGrowthWithRoom)
    {
        assert!(game.public.round < 7, "family growth belongs to stage 2");
        for (seat, space) in [
            (0, Space::Forest),
            (1, Space::Fishing),
            (0, Space::DayLaborer),
            (1, Space::GrainSeeds),
        ] {
            take_action(&mut game, seat, filler(space));
        }
    }
    assert!((5..=7).contains(&game.public.round));
    assert_eq!(game.public.revealed.len(), usize::from(game.public.round));
    game.validate().expect("the staged game must remain valid");
    game
}

fn play_b010() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.into(),
        },
    }
}

fn grow_with_room() -> Action {
    Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    }
}

fn grow_with_minor() -> Action {
    Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: CARD.into(),
        },
    }
}

fn filler(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

/// Apply `action` for `seat`, failing loudly on turn-order drift or an
/// unexpected decision pause.
fn take_action(game: &mut Game, seat: usize, action: Action) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must act for {action:?}"
    );
    game.apply(action)
        .unwrap_or_else(|err| panic!("the placement must be legal: {err}"));
    assert!(!game.has_pending(), "no decision pause is expected");
}

/// Reject `action` for `seat` and prove the engine left no trace of it.
fn expect_rejected(game: &mut Game, seat: usize, action: Action, reason: &str) {
    assert_eq!(game.public.active_player, seat, "wrong actor");
    let before = (game.public.clone(), game.cards.clone());
    let err = game.apply(action).expect_err("the action must be rejected");
    assert!(err.contains(reason), "expected {reason:?} in {err:?}");
    assert!(!game.has_pending(), "no decision pause on rejection");
    assert_eq!(
        (game.public.clone(), game.cards.clone()),
        before,
        "a rejected action must leave the game unchanged"
    );
}

fn set_cost_resources(game: &mut Game, seat: usize, wood: u32, food: u32) {
    game.public.players[seat].supply.wood = wood;
    game.public.players[seat].supply.food = food;
}

fn housing(game: &Game, seat: usize) -> u8 {
    game.public.players[seat].extra_housing
}

fn family_size(game: &Game, seat: usize) -> u8 {
    game.public.players[seat].family
}

fn room_count(game: &Game, seat: usize) -> usize {
    game.public.players[seat].rooms()
}

fn wood(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].supply.wood
}

fn food(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].supply.food
}

fn in_hand(game: &Game, seat: usize) -> bool {
    let hand = &game.cards.hands[seat];
    hand.iter().any(|id| id == CARD)
}

fn in_played(game: &Game, seat: usize) -> bool {
    let played = &game.public.players[seat].played_cards;
    played.iter().any(|id| id == CARD)
}

#[test]
fn b010_definition_and_spec_match_the_printed_text() {
    let set = card_set_for_game(2, true);
    let card = set.definition(CARD).expect("B010 in the two-player pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 3), (Good::Food, 3)]);
    assert_eq!(card.points, 0, "no printed victory points");
    assert!(card.use_limit.is_none(), "the housing is permanent");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 1, "one printed passive effect");
    let expected = vec![CardEffect::Passive {
        rule: PassiveRule::HousingSpace(1),
    }];
    assert_eq!(card.effects, expected, "one housing space for the owner");
    assert!(
        card_set_for_game(3, true).definition(CARD).is_some(),
        "B010 is eligible for three players"
    );
    assert!(
        card_set_for_game(4, true).definition(CARD).is_some(),
        "B010 is eligible for four players"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B010 spec JSON");
    assert_eq!(spec["play"]["action"], "minor_improvement");
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    let cost = &spec["play"]["cost"];
    assert!(cost.as_array().is_some_and(|items| items.len() == 2));
    assert_eq!(cost[0]["good"], "wood");
    assert_eq!(cost[0]["amount"], 3);
    assert_eq!(cost[1]["good"], "food");
    assert_eq!(cost[1]["amount"], 3);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "passive");
    assert_eq!(spec["effects"][0]["frequency"], "always");
    assert_eq!(spec["effects"][0]["duration"], "permanent");
    let step = &spec["effects"][0]["steps"][0];
    assert_eq!(step["operation"], "modify_capacity");
    assert_eq!(step["target"], "owner");
    assert_eq!(step["params"]["capacity_type"], "housing");
    assert_eq!(step["params"]["amount"], 1);

    let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B010 test contract");
    let contract_ids: Vec<&str> = tests["cases"]
        .as_array()
        .expect("contract cases")
        .iter()
        .map(|case| case["id"].as_str().expect("case id"))
        .collect();
    let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
        .as_array()
        .expect("spec test_case_ids")
        .iter()
        .map(|id| id.as_str().expect("test case id"))
        .collect();
    assert_eq!(
        contract_ids, spec_ids,
        "spec test_case_ids must match the contract JSON"
    );
}

#[test]
fn b010_play_pays_the_printed_cost_or_is_rejected_unchanged() {
    // One wood short: the play is rejected atomically — nothing is paid,
    // the card stays in hand, and no housing is granted.
    let mut game = forced_game(0);
    set_cost_resources(&mut game, 0, 2, 3);
    expect_rejected(&mut game, 0, play_b010(), "insufficient");
    assert_eq!(wood(&game, 0), 2, "no wood was paid");
    assert_eq!(food(&game, 0), 3, "no food was paid");
    assert_eq!(housing(&game, 0), 0, "a rejected play grants nothing");
    assert!(in_hand(&game, 0), "B010 stays in hand");
    assert!(!in_played(&game, 0), "B010 never reaches the area");

    // One food short: the same atomic rejection.
    let mut game = forced_game(0);
    set_cost_resources(&mut game, 0, 3, 2);
    expect_rejected(&mut game, 0, play_b010(), "insufficient");
    assert_eq!(wood(&game, 0), 3, "no wood was paid");
    assert_eq!(food(&game, 0), 2, "no food was paid");
    assert_eq!(housing(&game, 0), 0, "a rejected play grants nothing");

    // The exact printed cost is deducted and the card moves to the area.
    let mut game = forced_game(0);
    set_cost_resources(&mut game, 0, 3, 3);
    take_action(&mut game, 0, play_b010());
    assert_eq!(wood(&game, 0), 0, "three wood paid");
    assert_eq!(food(&game, 0), 0, "three food paid");
    assert_eq!(housing(&game, 0), 1, "one housing granted");
    assert_eq!(room_count(&game, 0), 2, "no room tile added");
    assert!(in_played(&game, 0), "B010 reached the area");
    assert!(!in_hand(&game, 0), "B010 left the hand");
    assert_eq!(game.public.active_player, 1, "the play ends seat 0's turn");
}

#[test]
fn b010_housing_grants_the_owner_exactly_one_person_and_nobody_else() {
    // The owner's paid play widens only the owner's housing...
    let mut game = forced_game(0);
    set_cost_resources(&mut game, 0, 3, 3);
    take_action(&mut game, 0, play_b010());
    take_action(&mut game, 1, filler(Space::DayLaborer));
    assert_eq!(housing(&game, 0), 1, "the owner gains the housing");
    assert_eq!(housing(&game, 1), 0, "nobody else gains housing");
    take_action(&mut game, 0, grow_with_room());
    assert_eq!(family_size(&game, 0), 3, "two rooms plus one caravan");
    assert_eq!(room_count(&game, 0), 2, "no physical room was added");

    // ...and it is exactly ONE person: the third family member fills the
    // caravan, so the next growth still needs a real room.
    let round = game.public.round;
    let growth = grow(&mut game.public.players[0], true, round);
    assert!(growth.is_err(), "capacity 3 equals family 3: {growth:?}");

    // An opponent's Caravan never widens the observer's housing: seat 1
    // pays for its own extra space while seat 0 stays at capacity 2.
    let mut other = forced_game(1);
    set_cost_resources(&mut other, 1, 3, 3);
    take_action(&mut other, 0, filler(Space::DayLaborer));
    take_action(&mut other, 1, play_b010());
    assert_eq!(housing(&other, 1), 1, "the opponent's own housing");
    assert_eq!(housing(&other, 0), 0, "no housing for the observer");
    expect_rejected(
        &mut other,
        0,
        grow_with_room(),
        "family growth not permitted",
    );
    assert_eq!(family_size(&other, 0), 2, "the observer cannot grow");
}

#[test]
fn b010_growth_is_rejected_before_play_and_allowed_after_in_the_same_game() {
    let mut game = forced_game(0);
    set_cost_resources(&mut game, 0, 3, 3);

    // 2016 order: the growth room check runs BEFORE the minor improvement
    // is paid for and applied, so the not-yet-played B010 in hand cannot
    // supply the room for its own GrowWithMinor action...
    expect_rejected(
        &mut game,
        0,
        grow_with_minor(),
        "family growth not permitted",
    );
    assert!(in_hand(&game, 0), "the rejected order keeps B010 in hand");
    assert_eq!(housing(&game, 0), 0, "the card never reached the area");

    // ...and a plain growth attempt before the play is rejected too.
    expect_rejected(
        &mut game,
        0,
        grow_with_room(),
        "family growth not permitted",
    );

    // After the paid play the same space accepts the growth later in the
    // same game: the housing is live as soon as the card reaches the area.
    take_action(&mut game, 0, play_b010());
    assert_eq!(wood(&game, 0), 0, "three wood paid");
    assert_eq!(food(&game, 0), 0, "three food paid");
    take_action(&mut game, 1, filler(Space::DayLaborer));
    take_action(&mut game, 0, grow_with_room());
    assert_eq!(
        family_size(&game, 0),
        3,
        "the previously played caravan houses the third member"
    );
    assert_eq!(room_count(&game, 0), 2, "still only two room tiles");
}
