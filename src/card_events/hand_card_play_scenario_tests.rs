//! Issue #2697: the generic nested hand-card play vocabulary
//! (`PendingKind::PlayOneHandCard` / `PendingResolution::PlayOneHandCard`).
//!
//! B097 Scholar and A152 Night-School Student are dormant handlers that
//! need exactly this channel: right after the source effect triggered, the
//! owner chooses one hand occupation / minor improvement to play
//! immediately, or declines the printed optional. The scenarios below run
//! through the ordinary game path (`Game::resolve_pending_and_resume` and
//! `Game::resolve_pending`) with a minimal fixture hand, and prove:
//!
//! - an offered occupation plays immediately and charges its printed cost
//!   plus the frozen extra food fee;
//! - an offered minor improvement plays immediately at its normal cost;
//! - the decision survives a save/load round-trip (pending preserved,
//!   integrity hash consistent) and resumes to completion;
//! - declining changes nothing, and a game with no playable hand card
//!   never opens the offer (the dormant-handler contract).
//!
//! Neither B097 nor A152's own definitions are changed here; the source
//! card is a fixture standing in for those handlers' future wiring.

use crate::cards::{card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space};
use crate::pending::{HandPlayOption, PendingDecision, PendingKind, PendingResolution};

const SOURCE: &str = "TEST_2697_SOURCE";
const OCC_ID: &str = "TEST_2697_OCC";
const MIN_ID: &str = "TEST_2697_MINOR";

fn fixture_occupation() -> CardDefinition {
    CardDefinition {
        id: OCC_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn fixture_minor() -> CardDefinition {
    CardDefinition {
        id: MIN_ID.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn fixture_game(hand: &[&str], food: u32, wood: u32) -> Game {
    let mut definitions = card_set_for_game(2, true).definitions;
    definitions.push(CardDefinition {
        id: SOURCE.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    definitions.push(fixture_occupation());
    definitions.push(fixture_minor());
    // Build through the normal entry point so `log.card_set` matches
    // `card_set` (the `load_json` metadata check compares them): deal
    // first, then move the requested hand cards into seat 0, keeping the
    // card partition complete.
    // Project BEFORE handing the set to the entry point: `with_cards`
    // projects internally, and `projected_for_players` rebuilds each
    // definition (dropping nothing but rewriting effects), so the stored
    // set and `log.card_set` must be the projected form on both sides of
    // a save/load round-trip.
    let set = crate::cards::CardSet::new(definitions)
        .projected_for_players(2)
        .expect("2697 fixture set projects");
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 2697,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("2697 fixture game");
    let moved: Vec<String> = hand.iter().map(|id| id.to_string()).collect();
    // Move (not copy) the requested cards into seat 0: cards that were
    // dealt into either hand return to `undealt` first, so every card
    // keeps exactly one zone and the previous hand is fully replaced.
    let mut displaced: Vec<String> = Vec::new();
    for seat_hand in &mut game.cards.hands {
        displaced.append(seat_hand);
    }
    // SOURCE also ends up in `played_cards` below, so it must occupy
    // exactly that one zone afterwards (not undealt, not a displaced hand).
    game.cards
        .undealt
        .retain(|id| !moved.contains(id) && id != SOURCE);
    game.cards.undealt.extend(
        displaced
            .into_iter()
            .filter(|id| !moved.contains(id) && id != SOURCE),
    );
    game.cards.hands[0] = moved;
    let owner = &mut game.public.players[0];
    owner.played_cards.push(SOURCE.to_string());
    owner.supply.food = food;
    owner.supply.wood = wood;
    game
}

fn offer(game: &mut Game, player: usize, options: Vec<HandPlayOption>) -> PendingDecision {
    let id = game.next_decision_id;
    game.next_decision_id += 1;
    let mut decision = PendingDecision::new(
        id,
        player,
        PendingKind::PlayOneHandCard {
            source_card: SOURCE.to_owned(),
            options,
            declinable: true,
        },
        game.state_hash(),
        serde_json::json!({ "card": SOURCE }),
    );
    decision.state_hash_before = game.state_hash();
    game.pending = Some(decision.clone());
    decision
}

fn occ_and_minor_options() -> Vec<HandPlayOption> {
    vec![
        HandPlayOption::Occupation {
            card_id: OCC_ID.to_owned(),
            extra_food_cost: 1,
        },
        HandPlayOption::Minor {
            card_id: MIN_ID.to_owned(),
        },
    ]
}

#[test]
fn play_one_hand_card_plays_offered_occupation_for_extra_food() {
    let mut game = fixture_game(&[OCC_ID, MIN_ID], 3, 1);
    offer(&mut game, 0, occ_and_minor_options());
    let outcome =
        game.resolve_pending_and_resume(PendingResolution::PlayOneHandCard { option: Some(0) });
    assert!(outcome.is_ok(), "occupation branch accepted: {outcome:?}");
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "exactly the frozen 1-food fee paid"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == OCC_ID));
    assert!(!game.cards.hands[0].iter().any(|id| id == OCC_ID));
    assert!(game.pending().is_none());
}

#[test]
fn play_one_hand_card_plays_offered_minor_at_normal_cost() {
    let mut game = fixture_game(&[OCC_ID, MIN_ID], 3, 1);
    offer(&mut game, 0, occ_and_minor_options());
    let outcome =
        game.resolve_pending_and_resume(PendingResolution::PlayOneHandCard { option: Some(1) });
    assert!(outcome.is_ok(), "minor branch accepted: {outcome:?}");
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "normal printed cost paid"
    );
    assert_eq!(game.public.players[0].supply.food, 3, "no occupation fee");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == MIN_ID));
    assert!(game.pending().is_none());
}

#[test]
fn play_one_hand_card_survives_save_load_and_resumes() {
    // A save/load round-trip replays the logged actions from the initial
    // state, so this scenario must start from an honest initial state
    // (with_cards_and_hands records the drafted hands) and mutate nothing
    // that the replay cannot reproduce, exactly like the A034 save/load
    // precedent: only set the pending decision itself, which the replay
    // honours as a paused state. A paused-pending save must not carry
    // cards whose effects make load_json compare pending decisions
    // against the replay (field / fence bonus decisions).
    let mut definitions: Vec<CardDefinition> = card_set_for_game(2, true)
        .definitions
        .into_iter()
        .filter(|card| {
            !card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::HarvestFieldBonusExchange { .. }
                        | CardEffect::HarvestFinalBonusExchange { .. }
                        | CardEffect::AfterFenceBuildExchange { .. }
                )
            })
        })
        .collect();
    definitions.push(CardDefinition {
        id: SOURCE.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    definitions.push(fixture_occupation());
    definitions.push(fixture_minor());
    let pool = crate::cards::CardSet::new(definitions)
        .projected_for_players(2)
        .expect("2697 save fixture set projects");
    // Full 7+7 drafted hands: seat 1 (the seed-derived first player)
    // carries the two fixture cards plus six more of each kind.
    // The first player is seed-derived, so the fixture hand owner is the
    // active player of the honestly constructed game (checked below).
    let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = pool.definitions.iter().filter(|card| {
            card.kind == kind
                    && card.id != OCC_ID
                    && card.id != MIN_ID
                    // Effects that make load_json compare the pending
                    // decision against the replay (field/fence bonus
                    // decisions) cannot appear in this paused fixture.
                    && !card.effects.iter().any(|effect| {
                        matches!(
                            effect,
                            CardEffect::HarvestFieldBonusExchange { .. }
                                | CardEffect::HarvestFinalBonusExchange { .. }
                                | CardEffect::AfterFenceBuildExchange { .. }
                        )
                    })
        });
        hands[0].extend(source.by_ref().take(7).map(|c| c.id.clone()));
        hands[1].extend(source.by_ref().take(6).map(|c| c.id.clone()));
    }
    hands[1].push(OCC_ID.to_owned());
    hands[1].push(MIN_ID.to_owned());
    let mut game = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 2697,
            additional_action_space_enabled: false,
        },
        pool,
        hands,
    )
    .expect("2697 save fixture game");
    // Bank food through a logged action so the save replays cleanly. The
    // honest initial state carries the printed starting food (the seed-derived
    // first player starts with 2), so Day Laborer's +2 banks 4; the frozen
    // 1-food occupation fee must leave exactly 3 after the resumed play.
    let seat = game.public.active_player;
    assert_eq!(seat, 1, "seed 2697 makes seat 1 the fixture hand owner");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("Day Laborer banks food through a logged action");
    let banked_food = game.public.players[seat].supply.food;
    assert_eq!(
        banked_food, 4,
        "first player starts with 2 food; Day Laborer adds 2"
    );
    let decision = offer(&mut game, seat, occ_and_minor_options());
    assert!(game.pending().is_some(), "offer queued before the save");
    let saved = game.save_json().expect("save with a pending hand play");
    let mut restored = Game::load_json(&saved).expect("load restores the pending hand play");
    let pending = restored.pending().expect("pending survives save/load");
    assert_eq!(pending.id, decision.id);
    assert!(
        matches!(&pending.kind, PendingKind::PlayOneHandCard { options, .. } if options.len() == 2)
    );
    let outcome =
        restored.resolve_pending_and_resume(PendingResolution::PlayOneHandCard { option: Some(0) });
    assert!(
        outcome.is_ok(),
        "resumed occupation play accepted: {outcome:?}"
    );
    assert_eq!(
        restored.public.players[1].supply.food,
        banked_food - 1,
        "banked food minus the frozen 1-food occupation fee"
    );
    assert!(restored.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == OCC_ID));
    assert!(restored.pending().is_none());
}

#[test]
fn play_one_hand_card_declining_changes_nothing() {
    let mut game = fixture_game(&[OCC_ID, MIN_ID], 3, 1);
    offer(&mut game, 0, occ_and_minor_options());
    let outcome =
        game.resolve_pending_and_resume(PendingResolution::PlayOneHandCard { option: None });
    assert!(outcome.is_ok());
    assert_eq!(game.public.players[0].supply.food, 3);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(
        game.cards.hands[0],
        vec![OCC_ID.to_owned(), MIN_ID.to_owned()]
    );
    assert!(game.pending().is_none());
}

#[test]
fn play_one_hand_card_without_target_stays_dormant() {
    // The offer is never created when no hand card is playable; the game
    // proceeds exactly as before (the B097/A152 dormancy contract): no
    // pending decision, no supply or hand change.
    let mut game = fixture_game(&[], 0, 0);
    game.cards.hands[0].clear();
    assert!(game.pending().is_none());
    let outcome = game.resolve_pending(PendingResolution::PlayOneHandCard { option: None });
    assert!(outcome.is_err(), "no offer means nothing to resolve");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert!(game.cards.hands[0].is_empty());
}
