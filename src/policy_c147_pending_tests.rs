//! C147 牛の飼育師 production-path pending tests (PR #384 review finding (a)).
//!
//! The engine pauses the post-work chain on
//! `PendingKind::ChooseAnimalPlacement`; until this fix no production AI loop
//! produced a resolution, so any episode where a C147 owner took
//! CattleMarket died with the engine's precise pause `Err`. These tests pin
//! the full production path end to end and the negative cases.
//!
//! They live in `src/policy.rs`'s test tree because they drive
//! `pub(crate)` API (`Game::apply_with_plans`, `resolve_pending_and_resume`,
//! `policy::apply_for_ai`) that integration tests cannot reach.

use super::*;
use crate::cards::CardSet;
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::{Animal, Config, Game, Observation, RoundCard, Space};
use crate::pending::{PendingKind, PendingResolution};
use rand_chacha::ChaCha8Rng;
use std::cell::Cell;

/// A two-player game whose card set is the verified basic pool plus C147,
/// with C147 guaranteed in seat 0's hand. Seats start with the deal()'s
/// 7+7 hands; C147 is moved into seat 0 so the one-location partition holds.
fn c147_game() -> Game {
    let mut definitions = crate::cards::verified_basic_card_set(2)
        .unwrap()
        .definitions;
    let c147 = crate::cards::verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C147")
        .expect("C147 in band C pool");
    definitions.push(c147);
    let set = CardSet { definitions };
    let proto = Game::with_cards(Config::default(), set.clone()).expect("valid set");
    let mut hands = proto.cards.hands.clone();
    if !hands[0].iter().any(|c| c == "C147") {
        let replace_idx = hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
            })
            .expect("seat 0 has an occupation to swap out for C147");
        let swapped = hands[0].swap_remove(replace_idx);
        if let Some(seat) = hands.iter().position(|h| h.iter().any(|c| c == "C147")) {
            hands[seat].retain(|c| c != "C147");
            hands[seat].push(swapped);
        }
        hands[0].push("C147".into());
    }
    // Draft bridge (7+7 per seat, start player fixed at seat 0).
    let mut game = Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0)
        .expect("game");
    game.public.start_player = 0;
    game.public.active_player = 0;
    game
}

/// Move CattleMarket to the top of the hidden deck and advance one round so
/// the market space becomes a legal worker placement now (round 2).
fn reveal_cattle_market(game: &mut Game) {
    let pos = game
        .hidden_round_deck
        .iter()
        .position(|c| *c == RoundCard::CattleMarket)
        .expect("CattleMarket in the round deck");
    let len = game.hidden_round_deck.len();
    game.hidden_round_deck.swap(pos, len - 1);
    game.start_round().expect("start_round");
    assert!(
        game.public.revealed.contains(&RoundCard::CattleMarket),
        "CattleMarket must be revealed after the forced draw"
    );
}

/// END-TO-END (production apply path): C147 owner places a worker on
/// CattleMarket → engine pauses on ChooseAnimalPlacement → the AI resolver
/// produces the plan → resume completes the action → the cattle is on the
/// player's farm and the space is used. This is the exact chain PR #384's
/// review asked for: "generation path exists and the animal lands".
#[test]
fn c147_production_pause_is_ai_resolved_and_cattle_lands() {
    let mut game = c147_game();
    reveal_cattle_market(&mut game);
    // Seat 0 "has played" C147 (the play itself is covered by the loop test;
    // this test isolates the pause/resume chain through production calls).
    game.cards.hands[0].retain(|c| c != "C147");
    game.public.players[0].played_cards.push("C147".into());
    game.public.active_player = 0;

    let obs = game.observation(0).expect("obs");
    let action = SimpleDetails
        .produce(&obs, Space::CattleMarket)
        .expect("cattle market detail");
    // Production AI apply: must not die on the pause.
    apply_for_ai(&mut game, action, &SimpleHarvestDetails)
        .expect("AI applies CattleMarket with C147 played");

    assert!(game.pending.is_none(), "pause fully consumed");
    assert!(
        game.public.used.contains(&Space::CattleMarket),
        "space used after resume"
    );
    assert_eq!(game.public.workers_placed[0], 1, "worker placement counted");
    let cattle = game.public.players[0].animal_count(crate::model::Animal::Cattle);
    // stage-14 accumulation plus C147's grant both land on the farm.
    assert!(
        cattle >= 1,
        "cattle must actually be placed, got {cattle} (pet={:?}, pastures={:?}, stables={})",
        game.public.players[0].pet,
        game.public.players[0]
            .pastures
            .iter()
            .map(|p| (p.animal, p.quantity))
            .collect::<Vec<_>>(),
        game.public.players[0]
            .farm
            .iter()
            .filter(|c| c.stable_animal.is_some())
            .count(),
    );
}

/// NEGATIVE (非所有者): a seat WITHOUT C147 taking CattleMarket never pauses
/// and grants no C147 cattle.
#[test]
fn c147_non_owner_cattle_market_does_not_pause_or_grant() {
    let mut game = c147_game();
    game.cards.hands[0].retain(|c| c != "C147");
    game.cards.hands[1].retain(|c| c != "C147");
    reveal_cattle_market(&mut game);
    game.public.active_player = 1;

    let obs = game.observation(1).expect("obs");
    let action = SimpleDetails
        .produce(&obs, Space::CattleMarket)
        .expect("cattle market detail");
    apply_for_ai(&mut game, action, &SimpleHarvestDetails)
        .expect("non-owner CattleMarket applies cleanly");
    assert!(game.pending.is_none(), "no pause for a non-owner");
    assert!(
        game.public.players[1]
            .played_cards
            .iter()
            .all(|c| c != "C147"),
        "sanity: seat 1 never played C147"
    );
    // The space's own accumulation may have granted cattle; C147's extra
    // grant is what must NOT exist. Without the occupation the pause chain
    // never ran, so workers_placed advanced without any pending.
    assert_eq!(game.public.workers_placed[1], 1);
}

/// NEGATIVE (別スペース): the C147 owner on a non-CattleMarket space neither
/// pauses nor grants.
#[test]
fn c147_owner_other_space_does_not_pause_or_grant() {
    let mut game = c147_game();
    game.cards.hands[0].retain(|c| c != "C147");
    game.public.players[0].played_cards.push("C147".into());
    game.public.active_player = 0;

    let obs = game.observation(0).expect("obs");
    let action = SimpleDetails
        .produce(&obs, Space::Forest)
        .expect("forest detail");
    let cattle_before = game.public.players[0].animal_count(crate::model::Animal::Cattle);
    apply_for_ai(&mut game, action, &SimpleHarvestDetails).expect("forest applies");
    assert!(game.pending.is_none(), "no pause on Forest");
    assert_eq!(
        game.public.players[0].animal_count(crate::model::Animal::Cattle),
        cattle_before,
        "no cattle granted outside CattleMarket"
    );
}

/// UNIT (resolver): `auto_pending_resolution` maps a ChooseAnimalPlacement
/// pause to the auto plan and refuses unknown kinds.
#[test]
fn auto_pending_resolution_maps_only_animal_placement() {
    let game = c147_game();
    let pending = crate::pending::PendingDecision {
        id: Default::default(),
        player: 0,
        kind: PendingKind::ChooseAnimalPlacement {
            source_card: "C147".into(),
            animal: crate::model::Animal::Cattle,
            amount: 1,
        },
        state_hash_before: game.state_hash(),
        context: serde_json::Value::Null,
        continuation: Default::default(),
    };
    let resolution = auto_pending_resolution(&game, &pending).expect("resolves placement");
    match resolution {
        PendingResolution::ChooseAnimalPlacement { plan } => {
            assert_eq!(plan.animal, crate::model::Animal::Cattle);
            // Empty farm: the pet slot takes the animal.
            assert!(plan.pet, "empty farm routes the cattle to the pet slot");
            assert_eq!(plan.discard, 0);
        }
        other => panic!("wrong resolution variant: {other:?}"),
    }

    let unknown = crate::pending::PendingDecision {
        id: Default::default(),
        player: 0,
        kind: PendingKind::Custom {
            source_card: "X000".into(),
            payload: serde_json::Value::Null,
        },
        state_hash_before: game.state_hash(),
        context: serde_json::Value::Null,
        continuation: Default::default(),
    };
    assert!(
        auto_pending_resolution(&game, &unknown).is_none(),
        "unknown kinds are not auto-resolved"
    );
}

/// MCTS PLAYOUT SURVIVAL (seeded): with the fix, a rollout from a C147+
/// CattleMarket state reaches the end of the game instead of dying on the
/// pause. This exercises the production `rollout` apply swap.
#[test]
fn c147_pending_does_not_stop_mcts_rollout() {
    let mut game = c147_game();
    reveal_cattle_market(&mut game);
    game.cards.hands[0].retain(|c| c != "C147");
    game.public.players[0].played_cards.push("C147".into());
    game.public.active_player = 0;
    let mut rng = ChaCha8Rng::seed_from_u64(0xC147_C147_C147_C147);
    let finished = crate::mcts::rollout(&mut game, &mut rng, None)
        .expect("rollout survives the C147 pause chain");
    assert!(finished, "rollout must reach the end of the game");
}

/// LOOP (production play loop): scripted policies play C147, then later
/// take CattleMarket; the episode must finish with cattle on the farm.
/// This is the RED→GREEN test from the probe, made permanent.
#[test]
fn c147_production_loop_completes_and_places_cattle() {
    struct C147Script;
    impl SpacePolicy for C147Script {
        fn select(
            &self,
            obs: &Observation,
            legal: &[Space],
            _rng: &mut ChaCha8Rng,
        ) -> Option<Space> {
            let me = &obs.public.players[obs.player_id];
            let owns_c147 = me.played_cards.iter().any(|c| c == "C147");
            if owns_c147 {
                if legal.contains(&Space::CattleMarket) {
                    return Some(Space::CattleMarket);
                }
            } else if legal.contains(&Space::Lessons) && obs.hand.iter().any(|c| c == "C147") {
                return Some(Space::Lessons);
            }
            legal
                .iter()
                .copied()
                .find(|s| *s != Space::CattleMarket && *s != Space::Lessons)
                .or_else(|| legal.first().copied())
        }
    }
    struct C147Details;
    impl DetailPolicy for C147Details {
        fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
            if space == Space::Lessons
                && !obs
                    .public
                    .players
                    .get(obs.player_id)?
                    .played_cards
                    .iter()
                    .any(|c| c == "C147")
                && obs.hand.iter().any(|c| c == "C147")
            {
                return Some(Action {
                    space,
                    detail: Detail::PlayOccupation {
                        card_id: "C147".into(),
                    },
                });
            }
            SimpleDetails.produce(obs, space)
        }
    }

    let mut definitions = crate::cards::verified_basic_card_set(2)
        .unwrap()
        .definitions;
    let c147 = crate::cards::verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C147")
        .expect("C147 in band C pool");
    definitions.push(c147);
    let set = CardSet { definitions };
    let proto = Game::with_cards(Config::default(), set.clone()).unwrap();
    let mut hands = proto.cards.hands.clone();
    if !hands[0].iter().any(|c| c == "C147") {
        let replace_idx = hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
            })
            .expect("seat 0 has an occupation to swap out for C147");
        let swapped = hands[0].swap_remove(replace_idx);
        if let Some(seat) = hands.iter().position(|h| h.iter().any(|c| c == "C147")) {
            hands[seat].retain(|c| c != "C147");
            hands[seat].push(swapped);
        }
        hands[0].push("C147".into());
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0).unwrap();

    play_to_end_with_harvest_policy(&mut game, &C147Script, &C147Details, &SimpleHarvestDetails)
        .expect("production loop must complete the C147 episode");
    assert!(game.public.finished);
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "C147"),
        "C147 must have been played by the scripted policy"
    );
    let count = game.public.players[0].animal_count(crate::model::Animal::Cattle);
    assert!(
        count >= 1,
        "C147 owner must hold at least one cattle, got {count}"
    );
}

// ---------------------------------------------------------------------------
// Harvest boundary (PR #391 static review P1/P2/P3)
//
// The board isolates C147's grant: the CattleMarket's own accumulated cattle
// are fixed at 0, so every cattle delta below is exactly C147's +1 head.
// ---------------------------------------------------------------------------

/// A round-11 (harvest round) game where the acting seat's NEXT placement is
/// the round's last one, CattleMarket is revealed with a fixed accumulation of
/// 0, C147 is played by the acting seat, and both seats hold enough stored
/// food that the staged harvest's feeding never depends on begging.
fn c147_round11_last_placement(active: usize) -> Game {
    let mut game = c147_game();
    reveal_cattle_market(&mut game);
    while game.public.round < 11 {
        game.start_round().expect("start_round walks to round 11");
    }
    // Isolate C147's grant from the market's own accumulation.
    game.public
        .animal_accumulations
        .insert(Space::CattleMarket, 0);
    for p in &mut game.public.players {
        p.supply.food = 8;
    }
    // C147 is played by the acting seat.
    game.cards.hands[active].retain(|c| c != "C147");
    game.public.players[active].played_cards.push("C147".into());
    // Exactly one placement left for the acting seat: every other seat has
    // placed its full family, so this placement finishes the harvest round.
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[active] -= 1;
    game.public.active_player = active;
    game
}

/// The SimpleDetails CattleMarket action for `seat` on a round-11 board.
fn c147_cattle_action(game: &Game, seat: usize) -> Action {
    let obs = game.observation(seat).expect("obs");
    SimpleDetails
        .produce(&obs, Space::CattleMarket)
        .expect("cattle market detail")
}

/// P1 (static review): the C147 owner's LAST placement before the harvest
/// pauses on ChooseAnimalPlacement, and `preview_harvest` used to refuse that
/// pause ("preview cannot handle paused decision"), which stopped the web CPU
/// seat before the harvest approval could even be queued. The preview must
/// resolve the placement exactly like the production AI path and stage the
/// harvest instead.
#[test]
fn c147_preview_harvest_resolves_placement_pause_instead_of_refusing() {
    let game = c147_round11_last_placement(0);
    let action = c147_cattle_action(&game, 0);
    let cattle_before = game.public.players[0].animal_count(Animal::Cattle);
    let hash_before = game.state_hash();

    // Feeding stage (no plans yet): the pause is resolved and the field phase
    // is staged — nothing more.
    let preview = game
        .preview_harvest(&action, None)
        .expect("preview resolves the C147 placement pause");
    assert_eq!(
        game.state_hash(),
        hash_before,
        "preview is read-only: the game must not change"
    );
    assert!(
        game.pending.is_none(),
        "preview must not leave a pending decision on the game"
    );
    assert_eq!(
        preview.players[0].animal_count(Animal::Cattle),
        cattle_before + 1,
        "C147's grant is exactly 1 cattle on the preview state (market accumulation fixed at 0)"
    );
    assert_eq!(
        preview.round, 11,
        "staged preview stops before feeding/breeding: the round must not advance"
    );

    // Post-feeding stage previews the same board too.
    let plans = vec![FeedingPlan::default(); game.public.players.len()];
    let fed = game
        .preview_harvest(&action, Some(&plans))
        .expect("post-feeding preview resolves the pause as well");
    assert_eq!(fed.round, 11, "still staged before breeding");
    assert_eq!(
        fed.players[0].animal_count(Animal::Cattle),
        cattle_before + 1
    );
}

/// Fidelity guard: the preview's resolved placement must equal what the
/// committed production path (apply_for_ai) actually places.
#[test]
fn c147_preview_placement_matches_the_committed_resolution() {
    let preview_game = c147_round11_last_placement(0);
    let action = c147_cattle_action(&preview_game, 0);
    let cattle_before = preview_game.public.players[0].animal_count(Animal::Cattle);
    let preview = preview_game
        .preview_harvest(&action, None)
        .expect("preview resolves the pause");
    let previewed_cattle = preview.players[0].animal_count(Animal::Cattle);

    let mut committed = c147_round11_last_placement(0);
    apply_for_ai(&mut committed, action, &SimpleHarvestDetails)
        .expect("production apply completes the pausing harvest-turn action");
    assert_eq!(
        committed.public.players[0].animal_count(Animal::Cattle),
        previewed_cattle,
        "preview and committed path place the same cattle (market accumulation fixed at 0)"
    );
    assert_eq!(previewed_cattle, cattle_before + 1, "exactly one head");
}

/// P2 (static review), transactional half: `apply_for_ai` returns the
/// engine's pause `Err` for a pending kind it cannot resolve (the test-only
/// PendingProbe stands in for every unresolvable kind, e.g. the engine's
/// `ChooseTriggerOrder`). The retry path used to COMMIT the paused mid-action
/// state before discovering the kind was unresolvable, leaving the caller
/// with a changed state and log behind an `Err`. The contract is the one-shot
/// path's R2-P0-2 no-commit rule: on `Err`, state and log are byte-identical.
#[test]
fn apply_for_ai_unresolvable_pause_leaves_state_and_log_untouched() {
    let mut game = probe_game();
    let before_hash = game.state_hash();
    let before_log = serde_json::to_string(&game.log).expect("log serializable");
    let before_pending = game.pending.clone();

    let action = Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "CHOICE_CARD".into(),
        },
    };
    let err = apply_for_ai(&mut game, action, &SimpleHarvestDetails)
        .expect_err("a ChooseGain pause has no AI resolution and must surface the pause Err");
    assert!(
        err.contains("action paused on a pending decision"),
        "the engine's precise pause error is surfaced, got: {err}"
    );
    assert_eq!(
        game.state_hash(),
        before_hash,
        "transactional apply_for_ai: the state must be unchanged on Err"
    );
    assert_eq!(
        serde_json::to_string(&game.log).expect("log serializable"),
        before_log,
        "transactional apply_for_ai: the log must be unchanged on Err"
    );
    assert_eq!(
        game.pending, before_pending,
        "no pending decision may be left behind on Err"
    );
}

/// P2 (static review), policy half: when a paused action's completion runs
/// the harvest, the feeding/breeding plans must come from the CALLER's
/// harvest policy — the resume used to hard-code `SimpleHarvestDetails`, so a
/// caller-specified policy was silently replaced.
#[test]
fn apply_for_ai_uses_the_caller_harvest_policy_for_the_resumed_harvest() {
    struct RecordingPolicy {
        asked_for_feeding: Cell<bool>,
    }
    impl HarvestDetailPolicy for RecordingPolicy {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            self.asked_for_feeding.set(true);
            FeedingPlan::default()
        }
    }

    let mut game = c147_round11_last_placement(0);
    let action = c147_cattle_action(&game, 0);
    let policy = RecordingPolicy {
        asked_for_feeding: Cell::new(false),
    };
    apply_for_ai(&mut game, action, &policy)
        .expect("pausing harvest-turn action completes through the caller's policy");
    assert!(
        policy.asked_for_feeding.get(),
        "the resumed harvest must consult the caller's harvest policy, not SimpleHarvestDetails"
    );
    // The action completed: cattle placed, harvest and round done.
    // Note: after harvest-round completion, start_round() clears `used` and resets
    // workers_placed, so we don't assert on them here.
    assert!(game.pending.is_none());
    assert_eq!(
        game.public.players[0].animal_count(Animal::Cattle),
        1,
        "exactly C147's grant lands (market accumulation fixed at 0, empty farm → pet slot)"
    );
    assert_eq!(game.public.round, 12, "the round-11 harvest completed");
}

/// A two-player game with the test-only PendingProbe occupation in seat 0's
/// hand (14 occupations + 14 minors as `CardState::deal` requires). Playing
/// it pauses the post-work chain on `PendingKind::ChooseGain`, which the AI
/// resolver refuses — the exact shape of an unresolvable pause.
fn probe_game() -> Game {
    let mut definitions = Vec::new();
    definitions.push(crate::cards::CardDefinition {
        use_limit: None,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        id: "CHOICE_CARD".into(),
        kind: crate::cards::CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![crate::cards::CardEffect::PendingProbe {
            options: vec![(crate::model::Good::Food, 2), (crate::model::Good::Wood, 1)],
        }],
    });
    for i in 1..=13 {
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            id: format!("OCC_{i}"),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
        });
    }
    for i in 1..=14 {
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            id: format!("MINOR_{i}"),
            kind: crate::cards::CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![],
        });
    }
    let set = CardSet { definitions };
    let occ_ids: Vec<String> = (1..=13).map(|i| format!("OCC_{i}")).collect();
    let minor_ids: Vec<String> = (1..=14).map(|i| format!("MINOR_{i}")).collect();
    let mut hands = vec![vec!["CHOICE_CARD".to_string()], vec![]];
    hands[0].extend(occ_ids.iter().take(6).cloned());
    hands[0].extend(minor_ids[0..7].iter().cloned());
    hands[1].extend(occ_ids[6..13].iter().cloned());
    hands[1].extend(minor_ids[7..14].iter().cloned());
    let mut game = Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0)
        .expect("game");
    game.public.start_player = 0;
    game.public.active_player = 0;
    game
}
