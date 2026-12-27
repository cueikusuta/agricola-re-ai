//! E167 酪農家 (Dairy Crier) scenario tests (Issue #2321).
//!
//! Printed text (ledger card_text): when this card is played, every
//! player including the owner chooses 2 sheep or 2 food; the owner
//! additionally gains 1 cattle.
//!
//! The choices are `decision_owner: affected_player` decisions: each
//! affected player decides for themselves, sequentially in turn order
//! starting from the acting player (the B6 V12 rule,
//! `docs/bga-card-effect-vocabulary.md`; the ordering rule itself is
//! reused unchanged from `player_targeting`). The owner's extra cattle
//! lands only after the last player's choice resolves. Cover:
//! - the turn-order queue (owner first, then clockwise, wrapping),
//! - each player's independent sheep/food pick (spec contract
//!   `E167-other-sheep` / `E167-other-food` / `E167-play`),
//! - the owner's extra cattle after the queue empties,
//! - refusal of a choice that was not offered (state preserved),
//! - the one-shot headless default (first offered option per player).

use crate::cards::{
    all_per_card_definitions, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Animal, Config, Game, Good, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};
use crate::player_targeting::{resolve_players, PlayerSelector, PlayerTargetContext};

const E167: &str = "E167";

fn e167() -> CardDefinition {
    all_per_card_definitions()
        .into_iter()
        .find(|card| card.id == E167)
        .expect("E167 must be defined in the per-card pool")
}

fn filler(kind: CardKind, index: usize) -> String {
    match kind {
        CardKind::Occupation => format!("E167_FILLER_OCC_{index}"),
        _ => format!("E167_FILLER_MIN_{index}"),
    }
}

fn game_set(players: usize) -> CardSet {
    let mut definitions = vec![e167()];
    for index in 0..(7 * players) {
        definitions.push(CardDefinition {
            use_limit: None,
            id: filler(CardKind::Occupation, index),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: filler(CardKind::MinorImprovement, index),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    set.validate(players)
        .expect("the E167 scenario set must be valid");
    set
}

fn game_hands(players: usize, owner: usize) -> Vec<Vec<String>> {
    (0..players)
        .map(|seat| {
            let mut hand = Vec::new();
            if seat == owner {
                hand.push(E167.to_string());
            }
            hand.extend(
                (seat * 7..seat * 7 + 7 - usize::from(seat == owner))
                    .map(|i| filler(CardKind::Occupation, i)),
            );
            hand.extend((seat * 7..seat * 7 + 7).map(|i| filler(CardKind::MinorImprovement, i)));
            hand
        })
        .collect()
}

/// A game where `owner` starts and holds E167, and every seat owns one
/// unfenced stable so two gained sheep (stable + pet slot) are housed
/// instead of discarded by the deterministic placement plan.
fn new_game(players: usize, owner: usize) -> Game {
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 11,
            additional_action_space_enabled: false,
        },
        game_set(players),
        game_hands(players, owner),
        owner,
    )
    .expect("the E167 scenario game must set up");
    for player in &mut game.public.players {
        // farm[0]/farm[5] start as the wooden house rooms, so the stable
        // must land on an Empty cell to house a gained animal.
        if let Some(cell) = player
            .farm
            .iter_mut()
            .find(|cell| matches!(cell.tile, Tile::Empty))
        {
            cell.stable = true;
        }
        player.supply.set(Good::Food, 0);
    }
    game
}

fn play_e167(game: &mut Game) -> Transition {
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: E167.to_string(),
        },
    })
    .expect("E167 must be playable at Lessons")
}

type GoodOffers = Vec<(Good, u32)>;
type AnimalOffer = Option<(Animal, u32)>;

/// The offers stamped into the pending decision: good options and the
/// optional animal option (`Good` has no animal variants, so the pick
/// cannot ride `PendingKind::ChooseGain`).
fn pending_offers(game: &Game) -> (GoodOffers, AnimalOffer) {
    match &game.pending().expect("a decision must be pending").kind {
        PendingKind::Custom {
            source_card,
            payload,
        } => {
            assert_eq!(source_card, E167);
            let good_options: Vec<(Good, u32)> = payload["good_options"]
                .as_array()
                .expect("good offers")
                .iter()
                .map(|item| {
                    (
                        serde_json::from_value(item["good"].clone()).expect("offered good"),
                        u32::try_from(item["amount"].as_u64().expect("offered amount"))
                            .expect("amount fits"),
                    )
                })
                .collect();
            let animal_option = payload
                .get("animal_option")
                .filter(|value| !value.is_null())
                .map(|item| {
                    (
                        serde_json::from_value(item["animal"].clone()).expect("offered animal"),
                        u32::try_from(item["amount"].as_u64().expect("offered amount"))
                            .expect("amount fits"),
                    )
                });
            (good_options, animal_option)
        }
        other => panic!("expected an E167 Custom decision, got {other:?}"),
    }
}

fn resolve_good(game: &mut Game, good: Good, amount: u32) -> Transition {
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "good": good, "amount": amount }),
    })
    .expect("each offered E167 good choice must resolve")
}

fn resolve_animal(game: &mut Game, animal: Animal, amount: u32) -> Transition {
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "animal": animal, "amount": amount }),
    })
    .expect("each offered E167 animal choice must resolve")
}

#[test]
fn e167_each_player_chooses_in_turn_order_and_owner_gains_cattle() {
    // Owner is seat 1 of 3: the B6 affected-player turn order starting
    // from the acting player is [1, 2, 0] (the ordering rule is reused
    // unchanged from `player_targeting`).
    let mut game = new_game(3, 1);
    let expected_order = resolve_players(
        &game.public,
        &PlayerSelector::AffectedPlayersTurnOrder,
        &PlayerTargetContext {
            owner: 1,
            acting_player: Some(1),
            affected_players: vec![0, 1, 2],
        },
    );
    assert_eq!(expected_order, vec![1, 2, 0]);

    let transition = play_e167(&mut game);
    assert!(matches!(transition, Transition::Paused(_)));
    assert!(
        game.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == E167),
        "E167 itself is in play before the choices resolve"
    );
    assert_eq!(
        pending_offers(&game),
        (vec![(Good::Food, 2)], Some((Animal::Sheep, 2)))
    );

    // Owner (seat 1) chooses food first; nobody else has gained yet and
    // the owner's cattle has not landed while the queue is non-empty.
    assert_eq!(game.pending().expect("pending").player, 1);
    let transition = resolve_good(&mut game, Good::Food, 2);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(game.public.players[1].supply.get(Good::Food), 2);
    assert_eq!(game.public.players[2].supply.get(Good::Food), 0);
    assert_eq!(game.public.players[2].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[1].animal_count(Animal::Cattle), 0);

    // Seat 2 chooses sheep for themselves (E167-other-sheep).
    assert_eq!(game.pending().expect("pending").player, 2);
    let transition = resolve_animal(&mut game, Animal::Sheep, 2);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(game.public.players[2].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[2].supply.get(Good::Food), 0);
    assert_eq!(game.public.players[1].animal_count(Animal::Cattle), 0);

    // Seat 0 chooses food for themselves (E167-other-food); the queue
    // empties, the work action completes, and only then does the owner
    // gain the printed extra cattle (E167-play).
    assert_eq!(game.pending().expect("pending").player, 0);
    let transition = resolve_good(&mut game, Good::Food, 2);
    assert!(matches!(transition, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[1].supply.get(Good::Food), 2);
    assert_eq!(
        game.public.players[1].animal_count(Animal::Cattle),
        1,
        "the owner additionally gains 1 cattle"
    );
    assert_eq!(game.public.players[2].animal_count(Animal::Cattle), 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0);
}

#[test]
fn e167_two_player_game_queues_owner_then_other() {
    let mut game = new_game(2, 0);
    let transition = play_e167(&mut game);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(game.pending().expect("pending").player, 0);

    // Owner takes sheep; with the stable and pet slot housing them, the
    // extra cattle overflows and is discarded by the placement plan.
    let transition = resolve_animal(&mut game, Animal::Sheep, 2);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);

    assert_eq!(game.pending().expect("pending").player, 1);
    let transition = resolve_good(&mut game, Good::Food, 2);
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(game.public.players[1].supply.get(Good::Food), 2);
    assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 0);
}

#[test]
fn e167_refuses_a_choice_that_was_not_offered_and_preserves_the_decision() {
    let mut game = new_game(3, 1);
    play_e167(&mut game);
    let before = game.state_hash();
    let result = game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "good": Good::Wood, "amount": 1 }),
    });
    assert!(result.is_err(), "an unoffered good must be refused");
    assert_eq!(game.state_hash(), before, "refusal must not mutate state");
    assert_eq!(
        game.pending().expect("decision preserved").player,
        1,
        "the owner's decision survives the refused resolution"
    );
    assert_eq!(game.public.players[1].supply.get(Good::Wood), 0);
}

#[test]
fn e167_headless_play_takes_the_first_offered_option_for_every_player() {
    // The one-shot `apply` path cannot represent pauses: every queued
    // player deterministically takes the first offered option (2 sheep),
    // as with E144's mandatory gain choice, and the play completes.
    let mut game = new_game(3, 1);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: E167.to_string(),
        },
    })
    .expect("headless E167 play must complete");
    assert!(!game.has_pending());
    for (seat, player) in game.public.players.iter().enumerate() {
        assert_eq!(
            player.animal_count(Animal::Sheep),
            2,
            "seat {seat} took the first offered option (2 sheep)"
        );
        assert_eq!(player.supply.get(Good::Food), 0, "seat {seat} took no food");
    }
    // The owner's extra cattle overflows (stable + pet already hold the
    // sheep) and is discarded by the deterministic placement plan.
    assert_eq!(game.public.players[1].animal_count(Animal::Cattle), 0);
}
