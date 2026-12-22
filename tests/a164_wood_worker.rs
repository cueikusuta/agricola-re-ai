//! A164 柴刈り (Wood Worker): optional wood→sheep exchange on wood
//! accumulation spaces, with the exchanged wood left on the space.
//!
//! The spec contract (`data/bga-card-tests/A164.json`) pins two cases:
//! A164-normal (use Forest, exchange → wood_delta 0, sheep_delta 1,
//! space_wood_delta 1) and A164-declined (use Forest, decline → wood_delta 1,
//! sheep_delta 0). The dispatcher tests below check the pause payload and the
//! affordability gate; the engine tests drive the real game from explicit
//! hands (the `hands_with_*_in_seat0` pattern of `src/card_events/tests.rs`)
//! so the paused+resolved game also replays byte-identically.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Config, Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn a164_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A164")
        .expect("A164 is in the implemented A-deck band")
}

fn a164_set() -> CardSet {
    CardSet {
        definitions: vec![a164_card()],
    }
}

/// Dispatch one after-worker event for an owner with `owner_wood` wood.
/// Returns the players plus the pending decision (if any).
fn dispatch(
    use_space: Space,
    owner_wood: u32,
    owner: usize,
    actor: usize,
) -> (
    Vec<Player>,
    Option<agricola_re_ai::pending::PendingDecision>,
) {
    let set = a164_set();
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut players = (0..4).map(|id| Player::new(id, 0)).collect::<Vec<_>>();
    players[owner].played_cards.push("A164".to_owned());
    players[owner].supply.set(Good::Wood, owner_wood);
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    accumulations.insert(use_space, 2);
    let animals = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();

    dispatch_after_worker(
        &set,
        actor,
        use_space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut accumulations,
        &animals,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut BTreeMap::new(),
    )
    .expect("A164 dispatcher succeeds");
    (players, pending)
}

#[test]
fn a164_definition_matches_cost_points_and_player_eligibility() {
    let card = a164_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "no printed cost");
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4),
        }
    )));
    let exchange_rows = card
        .effects
        .iter()
        .filter(|effect| matches!(effect, CardEffect::AfterWorkerSpendAnimalExchange { .. }))
        .count();
    assert_eq!(
        exchange_rows, 3,
        "one row per wood accumulation space (forest, copse, grove)"
    );

    // The 2016 Consul Dirigens eligibility rule makes A164 a 4-player card.
    assert!(card_set_for_game(2, true).definition("A164").is_none());
    assert!(card_set_for_game(3, true).definition("A164").is_none());
    assert!(card_set_for_game(4, true).definition("A164").is_some());
}

#[test]
fn a164_affordable_owner_pauses_with_the_exchange_decision() {
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let (players, pending) = dispatch(space, 1, 0, 0);
        assert_eq!(players[0].supply.get(Good::Wood), 1, "nothing paid yet");
        let decision = pending.expect("an affordable owner must get the choice");
        match &decision.kind {
            agricola_re_ai::pending::PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, "A164");
                assert_eq!(
                    payload.get("type").and_then(|v| v.as_str()),
                    Some("after_worker_optional_animal_exchange")
                );
                assert_eq!(
                    payload.get("cost_good").map(|v| v.to_string()),
                    Some("\"wood\"".to_string())
                );
                assert_eq!(payload.get("cost_amount").and_then(|v| v.as_u64()), Some(1));
                assert_eq!(
                    payload.get("animal").map(|v| v.to_string()),
                    Some("\"sheep\"".to_string())
                );
                assert_eq!(
                    payload.get("animal_amount").and_then(|v| v.as_u64()),
                    Some(1)
                );
                assert_eq!(
                    payload.get("space_return_amount").and_then(|v| v.as_u64()),
                    Some(1),
                    "the exchanged wood stays on the accumulation space"
                );
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }
}

#[test]
fn a164_unpayable_cost_and_other_spaces_do_not_pause() {
    // Wood 0: the exchange is unavailable, exactly like a decline.
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let (players, pending) = dispatch(space, 0, 0, 0);
        assert_eq!(players[0].supply.get(Good::Wood), 0);
        assert!(pending.is_none(), "no affordable cost, no decision");
    }
    // Non-wood spaces never trigger, even with wood in supply.
    for space in [Space::ClayPit, Space::ReedBank, Space::DayLaborer] {
        let (_, pending) = dispatch(space, 5, 0, 0);
        assert!(
            pending.is_none(),
            "{space:?} is not a wood accumulation space"
        );
    }
}

#[test]
fn a164_only_its_owners_wood_use_pauses() {
    // The owner is not the actor: seat 1's Forest use never offers seat 0's
    // exchange.
    let (_, pending) = dispatch(Space::Forest, 5, 0, 1);
    assert!(pending.is_none(), "non-owner use must not pause");
}

#[test]
fn a164_engine_path_confirms_exchange_and_replays() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Game;
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    // Explicit 7+7 hands with A164 seeded into seat 0's occupation pool
    // (drawn from the 4-player pool, which doubles as the registry / pool
    // acceptance check for A164 at this player count).
    fn hands_with_a164_in_seat0() -> Vec<Vec<String>> {
        let set = card_set_for_game(4, true);
        assert!(set.definition("A164").is_some(), "A164 in the 4p pool");
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            minors.len() >= 28,
            "pool needs 28 minors, has {}",
            minors.len()
        );
        assert!(
            occupations.len() >= 28,
            "pool needs 28 occupations, has {}",
            occupations.len()
        );
        // A164 first in the occupation pool so seat 0's first occupation is
        // A164.
        occupations.retain(|id| id != "A164");
        let mut occupation_pool = vec!["A164".to_string()];
        occupation_pool.extend(occupations);
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        for hand in hands.iter_mut() {
            for _ in 0..7 {
                hand.push(minors.remove(0));
            }
        }
        let mut cursor = 0usize;
        for hand in hands.iter_mut() {
            for _ in 0..7 {
                hand.push(occupation_pool[cursor].clone());
                cursor += 1;
            }
        }
        hands
    }

    fn fresh_game() -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 0xA164,
                additional_action_space_enabled: false,
            },
            card_set_for_game(4, true),
            hands_with_a164_in_seat0(),
            0,
        )
        .expect("game setup with A164 in seat 0's hand")
    }

    // Round 1: seat 0 gathers the Forest wood, then plays A164 from hand at
    // Lessons (the first occupation is free at this player count). The active
    // seat rotates once per placement, so seats 1-3 take their first workers
    // BEFORE seat 0's second worker reaches Lessons. Seats 1-3 then fill
    // their remaining quotas, and round 2 opens with Forest refilled. Rounds
    // 1-3 carry no harvest, so no feeding/breeding plans are involved.
    fn drive_to_round_two_with_a164_played(game: &mut Game) {
        assert_eq!(game.public.active_player, 0, "seat 0 starts");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("round 1 Forest gathers wood before A164 is in play");
        assert!(
            game.pending().is_none(),
            "A164 is not in play yet, so no exchange is offered"
        );
        // Seats 1-3 place their first workers with three DISTINCT simple
        // spaces (each action space takes one worker per round).
        let first_fillers = [Space::GrainSeeds, Space::DayLaborer, Space::ClayPit];
        for space in first_fillers {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("filler placement keeps the rotation moving");
        }
        assert_eq!(game.public.active_player, 0, "seat 0's second worker");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A164".to_string(),
            },
        })
        .expect("A164 played from hand through the engine route");
        assert!(
            game.pending().is_none(),
            "playing A164 on Lessons never triggers its wood-space effect"
        );
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A164"),
            "A164 must reach the played area"
        );
        // Seats 1-3 fill their remaining quota with three more DISTINCT
        // simple spaces.
        let second_fillers = [Space::ReedBank, Space::Fishing, Space::TravelingPlayers];
        for space in second_fillers {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("filler placement closes the round");
        }
        assert_eq!(game.public.round, 2, "round 2 opened");
        assert_eq!(game.public.active_player, 0, "seat 0 starts round 2");
    }

    let confirm = serde_json::json!({ "confirmed": true });
    let decline = serde_json::json!({ "confirmed": false });

    // --- confirmed: wood paid, one sheep gained, wood stays on the space ---
    let mut game = fresh_game();
    drive_to_round_two_with_a164_played(&mut game);
    let transition = game.apply_with_decisions(Action {
        space: Space::Forest,
        detail: Detail::None,
    });
    assert!(
        matches!(transition, Ok(Transition::Paused(_))),
        "an affordable A164 owner must get the choice, got: {transition:?}"
    );
    let decision = game.pending().expect("the pause is recorded");
    match &decision.kind {
        PendingKind::Custom { source_card, .. } => {
            assert_eq!(source_card, "A164");
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
    // The core action already ran (Forest takes the accumulated wood), so
    // compare against the committed mid-action state, not the setup.
    let wood_at_pause = game.public.players[0].supply.get(Good::Wood);
    assert!(
        wood_at_pause >= 1,
        "the effect was offered: wood is payable"
    );
    let sheep_at_pause = game.public.players[0].animal_count(agricola_re_ai::model::Animal::Sheep);
    let forest_acc_at_pause = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let outcome = game
        .resolve_pending_and_resume(PendingResolution::Custom { payload: confirm })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    assert!(!game.has_pending(), "no pending after resume");
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        wood_at_pause - 1,
        "one wood is paid"
    );
    assert_eq!(
        game.public.players[0].animal_count(agricola_re_ai::model::Animal::Sheep),
        sheep_at_pause + 1,
        "one sheep is gained"
    );
    assert_eq!(
        game.public.accumulations.get(&Space::Forest).copied(),
        Some(forest_acc_at_pause + 1),
        "the exchanged wood stays on the accumulation space"
    );
    assert!(game.public.used.contains(&Space::Forest), "space used");

    // --- the paused+resolved game replays byte-identically ---
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.integrity_hash(), game.integrity_hash());

    // --- declined: nothing is paid, gained or returned ---
    let mut game = fresh_game();
    drive_to_round_two_with_a164_played(&mut game);
    let transition = game.apply_with_decisions(Action {
        space: Space::Forest,
        detail: Detail::None,
    });
    assert!(
        matches!(transition, Ok(Transition::Paused(_))),
        "an affordable A164 owner must get the choice, got: {transition:?}"
    );
    let wood_at_pause = game.public.players[0].supply.get(Good::Wood);
    assert!(
        wood_at_pause >= 1,
        "the effect was offered: wood is payable"
    );
    let sheep_at_pause = game.public.players[0].animal_count(agricola_re_ai::model::Animal::Sheep);
    let forest_acc_at_pause = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let outcome = game
        .resolve_pending_and_resume(PendingResolution::Custom { payload: decline })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        wood_at_pause,
        "a decline pays nothing"
    );
    assert_eq!(
        game.public.players[0].animal_count(agricola_re_ai::model::Animal::Sheep),
        sheep_at_pause,
        "a decline gains no sheep"
    );
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        forest_acc_at_pause,
        "a decline returns no wood to the space"
    );
}
