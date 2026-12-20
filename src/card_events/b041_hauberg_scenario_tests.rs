//! B041 ハウベルグ (Hauberg) scenario tests through real `Game` actions.
//!
//! Printed text is the source of truth: `data/bga-card-specs/B041.json` and
//! the B041 row of `data/bga-card-base-ledger.csv` (「この先4ラウンドスペースに
//! 木材2と猪1を交互に置く。どちらから先に置くかはあなたが決めてよい。各
//! ラウンドのはじめにそれらの品物を得る。」). The card costs food 3, requires
//! three played occupations, prints 0 points and, on play, lets the owner
//! choose whether wood 2 or wild boar 1 starts the alternating sequence
//! scheduled on the next four round spaces; the goods arrive when each of
//! those rounds starts.
//!
//! `tests/b041_hauberg.rs` (a protected path in this change) already pins the
//! definition metadata, the `can_play` predicate boundaries, both start goods
//! at round 5, the round-13/14 truncation and invalid-choice atomicity. The
//! scenarios added here drive the real play path for the remaining gaps: the
//! prerequisite and the cost rejection through `Game::apply`, the exact
//! three-food payment, the four-round window at rounds 10 and 11, and the
//! round-start-only timing (no instant grant, once-only collection,
//! owner-only scope).

use crate::cards::{
    verified_band_b_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Animal, Config, Game, Good, RoundSpacePayload, Space};

const CARD: &str = "B041";
const SPEC: &str = include_str!("../../data/bga-card-specs/B041.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/B041.json");
const LEDGER: &str = include_str!("../../data/bga-card-base-ledger.csv");

fn b041() -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("B041 must be present in the B band")
}

fn set_and_hands() -> (CardSet, Vec<Vec<String>>) {
    let mut set = verified_basic_card_set(2).expect("base 2-player card set");
    set.definitions.push(b041());

    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let b041_index = minors.iter().position(|id| id == CARD).unwrap();
    let mut seat0_minors = vec![CARD.to_owned()];
    seat0_minors.extend(
        minors
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != b041_index)
            .take(6)
            .map(|(_, id)| id.clone()),
    );
    let mut seat0 = occupations[..7].to_vec();
    seat0.extend(seat0_minors);
    let mut seat1 = occupations[7..14].to_vec();
    seat1.extend(
        minors
            .iter()
            .filter(|id| !seat0.contains(id))
            .take(7)
            .cloned(),
    );
    (set, vec![seat0, seat1])
}

/// A real two-player game parked at `round`: the first `count` occupations
/// of seat 0's hand are moved into play and `food` lands in the supply, so
/// the printed prerequisite and cost can be exercised through the public
/// state of a normal game.
fn game_at(round: u8, count: usize, food: u32) -> Game {
    let (set, hands) = set_and_hands();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 41041,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("B041 scenario game setup");
    while game.public.round < round {
        game.start_round().expect("advance to the requested round");
    }
    game.public.players[0].supply.food = food;
    // Keep a scheduled wild boar storable so the round-start gain can be
    // observed as an actual animal acquisition rather than overflow loss.
    game.public.players[0].farm[1].stable = true;

    let occupations: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .take(count)
        .cloned()
        .collect();
    assert_eq!(occupations.len(), count, "seat 0 holds enough occupations");
    for id in occupations {
        game.cards.hands[0].retain(|held| held != &id);
        let card = game.card_set.definition(&id).unwrap();
        game.public.players[0].card_points += card.points;
        game.public.players[0].played_cards.push(id);
    }
    game
}

fn schedule(game: &mut Game, first_payload: RoundSpacePayload) -> Result<(), String> {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorRoundSpaceOrder {
            card_id: CARD.to_owned(),
            first_payload,
        },
    })
    .map(|_| ())
}

fn wood(amount: u32) -> RoundSpacePayload {
    RoundSpacePayload::Good {
        good: Good::Wood,
        amount,
    }
}

fn boar(amount: u32) -> RoundSpacePayload {
    RoundSpacePayload::Animal {
        animal: Animal::Boar,
        amount,
    }
}

/// The definition, the specification JSON and the ledger card text must
/// agree: a 0-point minor improvement costing food 3 behind three played
/// occupations that alternately schedules wood 2 and wild boar 1 on the next
/// four round spaces, start good chosen by the owner, collected at the start
/// of those rounds.
#[test]
fn b041_definition_matches_the_printed_spec_and_ledger_text() {
    let card = b041();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 3)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(3)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds: 4,
            first: RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 2
            },
            second: RoundSpacePayload::Animal {
                animal: Animal::Boar,
                amount: 1
            },
        }
    )));
    assert!(card
        .effects
        .contains(&CardEffect::StartRoundCollectOwnRoundSpace));
    assert!(
        !card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(_)
            }
        )),
        "B041 is eligible at every player count"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B041 specification JSON");
    assert_eq!(spec["card_id"], CARD, "spec names the card");
    assert_eq!(spec["identity"]["name_ja"], "ハウベルグ");
    assert_eq!(spec["identity"]["name_en"], "Hauberg");
    assert_eq!(spec["play"]["action"], "minor_improvement");
    let cost = spec["play"]["cost"].as_array().expect("play cost array");
    assert_eq!(cost.len(), 1, "the printed cost is a single payment");
    assert_eq!(cost[0]["good"], "food", "the printed cost good");
    assert_eq!(cost[0]["amount"], 3, "the printed cost amount");
    let prerequisites = spec["play"]["prerequisites"]
        .as_array()
        .expect("play prerequisites array");
    assert_eq!(prerequisites.len(), 1, "the printed prerequisite");
    assert_eq!(prerequisites[0]["predicate"], "occupation_count");
    assert_eq!(prerequisites[0]["params"]["n"], 3, "three occupations");
    assert_eq!(spec["play"]["printed_points"], 0, "0 printed points");
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "on_play");
    assert_eq!(spec["effects"][0]["frequency"], "once_per_play");
    let params = &spec["effects"][0]["steps"][0]["params"];
    assert_eq!(params["kind"], "place_on_round_spaces");
    assert_eq!(params["rounds"], 4, "the next four round spaces");
    let amounts = params["amounts"].as_array().expect("amounts array");
    assert_eq!(amounts.len(), 4, "one payload per scheduled space");
    let alternation = [("wood", 2), ("boar", 1), ("wood", 2), ("boar", 1)];
    for (index, (good, amount)) in alternation.into_iter().enumerate() {
        assert_eq!(amounts[index]["good"], good, "payload {index} good");
        assert_eq!(amounts[index]["amount"], amount, "payload {index} amount");
    }

    let contract: serde_json::Value = serde_json::from_str(TESTS).expect("B041 test contract");
    let contract_ids: Vec<&str> = contract["cases"]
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

    let row = LEDGER
        .lines()
        .find(|line| line.starts_with("B041,"))
        .expect("B041 ledger row");
    assert!(row.contains("food:3"), "printed cost: {row}");
    assert!(row.contains("職業3"), "printed prerequisite: {row}");
    assert!(
        row.contains("この先4ラウンドスペースに木材2と猪1を交互に置く"),
        "printed effect wording: {row}"
    );
    assert!(
        row.contains("どちらから先に置くかはあなたが決めてよい"),
        "printed choice wording: {row}"
    );
    assert!(
        row.contains("各ラウンドのはじめにそれらの品物を得る"),
        "printed timing wording: {row}"
    );
}

/// The condition is met (three occupations) and the cost is paid exactly:
/// food 3 → 0 at play time, nothing granted immediately, and the alternating
/// sequence lands on exactly the next four round spaces 6–9.
#[test]
fn b041_play_meets_the_condition_and_pays_exactly_three_food() {
    let mut game = game_at(5, 3, 3);
    let wood_at_play = game.public.players[0].supply.wood;
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));

    schedule(&mut game, wood(2))
        .expect("three occupations and three food are enough");

    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, 0, "the play pays exactly the food 3");
    assert_eq!(
        owner.supply.wood, wood_at_play,
        "the play grants nothing immediately"
    );
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(owner.played_cards.iter().any(|id| id == CARD));

    let deliveries = &owner.round_space_deliveries;
    let keys: Vec<u8> = deliveries.keys().copied().collect();
    assert_eq!(
        keys,
        vec![6, 7, 8, 9],
        "exactly the next four round spaces, no more"
    );
    assert_eq!(deliveries[&6][0].payload, wood(2));
    assert_eq!(deliveries[&7][0].payload, boar(1));
    assert_eq!(deliveries[&8][0].payload, wood(2));
    assert_eq!(deliveries[&9][0].payload, boar(1));
    assert!(
        game.public.players[1].round_space_deliveries.is_empty(),
        "only the owner receives the schedule"
    );
}

/// The condition is not met (two occupations): the real play path rejects
/// the action and leaves the game byte-for-byte unchanged — no cost paid,
/// no card played, nothing scheduled.
#[test]
fn b041_play_fails_the_occupation_condition_without_touching_state() {
    let mut game = game_at(5, 2, 10);
    let before = game.state_hash();

    assert!(
        schedule(&mut game, wood(2)).is_err(),
        "two played occupations do not meet the printed prerequisite"
    );
    assert_eq!(
        game.state_hash(),
        before,
        "a rejected play must not mutate state"
    );
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(game.public.players[0].supply.food, 10, "no cost is paid");
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

/// The cost boundary: three occupations are in play but food 2 cannot pay
/// the printed food 3, so the real play path rejects the action and leaves
/// the game unchanged.
#[test]
fn b041_play_fails_the_food_cost_without_touching_state() {
    let mut game = game_at(5, 3, 2);
    let before = game.state_hash();

    assert!(
        schedule(&mut game, wood(2)).is_err(),
        "two food cannot pay the printed food 3"
    );
    assert_eq!(
        game.state_hash(),
        before,
        "a rejected play must not mutate state"
    );
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(game.public.players[0].supply.food, 2, "the food stays");
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

/// The scope boundary of the four-round window: a round-10 play still
/// reaches all four spaces (11–14) with the chosen alternation, while a
/// round-11 play is clamped to 12–14 and never reaches back into the
/// already-passed rounds. (Round 13 → only 14 and round 14 → nothing are
/// pinned by `tests/b041_hauberg.rs`.)
#[test]
fn b041_round_window_covers_exactly_four_spaces_and_clamps_at_14() {
    let mut full = game_at(10, 3, 20);
    schedule(&mut full, wood(2))
        .expect("round 10 play is legal");
    let deliveries = &full.public.players[0].round_space_deliveries;
    let keys: Vec<u8> = deliveries.keys().copied().collect();
    assert_eq!(
        keys,
        vec![11, 12, 13, 14],
        "round 10 reaches all four spaces"
    );
    assert_eq!(deliveries[&11][0].payload, wood(2));
    assert_eq!(deliveries[&14][0].payload, boar(1));
    assert!(
        !deliveries.contains_key(&10),
        "no delivery on the round that is already running"
    );

    let mut truncated = game_at(11, 3, 20);
    schedule(&mut truncated, boar(1))
        .expect("round 11 play is legal");
    let deliveries = &truncated.public.players[0].round_space_deliveries;
    let keys: Vec<u8> = deliveries.keys().copied().collect();
    assert_eq!(
        keys,
        vec![12, 13, 14],
        "rounds beyond 14 are dropped from the window"
    );
    assert_eq!(deliveries[&12][0].payload, boar(1));
    assert_eq!(deliveries[&13][0].payload, wood(2));
    assert_eq!(deliveries[&14][0].payload, boar(1));
    assert!(!deliveries.contains_key(&11), "no retroactive delivery");
}

/// The timing before/after: playing B041 grants nothing at play time, the
/// scheduled goods arrive only when each round starts, each delivery is
/// consumed exactly once, and only the owner ever receives them.
#[test]
fn b041_goods_arrive_only_at_round_start_and_only_for_the_owner() {
    let mut game = game_at(5, 3, 20);
    schedule(&mut game, wood(2))
        .expect("wood-first play is legal");
    let owner_wood_at_play = game.public.players[0].supply.wood;
    assert_eq!(
        game.public.players[0].animal_count(Animal::Boar),
        0,
        "no boar arrives at play time"
    );
    let other_wood = game.public.players[1].supply.wood;
    let other_boar = game.public.players[1].animal_count(Animal::Boar);

    game.start_round().expect("round 6 starts");
    assert_eq!(game.public.round, 6);
    let owner = &game.public.players[0];
    assert_eq!(
        owner.supply.wood,
        owner_wood_at_play + 2,
        "the wood arrives when round 6 starts"
    );
    assert_eq!(
        owner.animal_count(Animal::Boar),
        0,
        "round 6 carries no boar in the wood-first order"
    );
    assert!(
        !owner.round_space_deliveries.contains_key(&6),
        "the round-6 delivery is consumed exactly once"
    );
    assert_eq!(
        game.public.players[1].supply.wood,
        other_wood,
        "the neighbour gains no wood"
    );
    assert_eq!(
        game.public.players[1].animal_count(Animal::Boar),
        other_boar,
        "the neighbour gains no boar"
    );
    assert!(game.public.players[1].round_space_deliveries.is_empty());

    let wood_after_round_6 = game.public.players[0].supply.wood;
    game.start_round().expect("round 7 starts");
    assert_eq!(game.public.round, 7);
    let owner = &game.public.players[0];
    assert_eq!(
        owner.animal_count(Animal::Boar),
        1,
        "the boar arrives when round 7 starts"
    );
    assert_eq!(
        owner.supply.wood, wood_after_round_6,
        "round 7 delivers no wood in the wood-first order"
    );
    assert!(
        !owner.round_space_deliveries.contains_key(&7),
        "the round-7 delivery is consumed exactly once"
    );
}
