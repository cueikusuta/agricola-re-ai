//! C112 脱穀者 (Thresher) — canonical Web Session verification.
//!
//! Spec: `data/bga-card-specs/C112.json`; contract cases `C112-normal`,
//! `C112-edge`. Card text (third-party BGA wiki,
//! https://agricola.cloudfree.jp/?p=2977): immediately before using
//! "Grain Utilization", "Farmland" or "Cultivation", the owner may buy 1 grain
//! for 1 food. No card-specific official ruling appears in the 2016 Lookout
//! rules or Appendix.
//!
//! The tests drive `Session::view` / `play` / `resolve_decision` /
//! `harvest` / `export_save` / `import_save` using the production C112
//! definition dealt through the existing test-only `CardSet` channel plus
//! inert filler definitions, so no unrelated card can mask a C112 defect.
//! `assert_session_replay` checks canonical save -> reload -> event replay
//! equality, including the state/integrity hashes.

use super::replay::assert_session_replay;
use super::*;
use crate::breeding::BreedingPlan;
use crate::engine::Plant;
use crate::harvest::FeedingPlan;
use crate::model::{Crop, RoundCard, Tile};

const CARD: &str = "C112";

fn c112_definition() -> crate::cards::CardDefinition {
    crate::cards::verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("C112 must use its production definition")
}

/// The same test-only controlled deal shape used by the browser E2E helper:
/// production C112 plus inert filler definitions, one 7-occupation +
/// 7-minor-improvement hand per seat.
fn c112_card_set(players: usize) -> crate::cards::CardSet {
    let mut definitions = vec![c112_definition()];
    for seat in 0..players {
        for index in 0..7 {
            definitions.push(crate::cards::CardDefinition {
                id: format!("C112_TEST_OCC_{seat}_{index}"),
                kind: crate::cards::CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: Default::default(),
                use_limit: None,
            });
            definitions.push(crate::cards::CardDefinition {
                id: format!("C112_TEST_MIN_{seat}_{index}"),
                kind: crate::cards::CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: Default::default(),
                use_limit: None,
            });
        }
    }
    crate::cards::CardSet { definitions }
}

fn c112_game(seed: u64, owner: usize) -> Game {
    let players = 2;
    let set = c112_card_set(players);
    let mut hands = vec![Vec::new(); players];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for index in 0..7 {
            hand.push(format!("C112_TEST_OCC_{seat}_{index}"));
            hand.push(format!("C112_TEST_MIN_{seat}_{index}"));
        }
        if seat == owner {
            // Replace one occupation slot (not a minor) with the printed card.
            hand[0] = CARD.to_owned();
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("controlled deal with C112 in the owner's hand")
}

fn c112_session(seed: u64, owner: usize) -> Session {
    let game = c112_game(seed, owner);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    // The deterministic default evaluation CPU always takes Grain Utilization
    // in round 1, so use the existing MCTS CPU option (ai="mcts", budget=1)
    // to obtain a legal deal where the opponent leaves that space free.
    session.mcts = true;
    session.budget = 1;
    session
}

/// Find a seed whose round 1 reveals `card` and whose CPU opponent leaves
/// `Space::GrainUtilization` free after the owner plays C112 on Lessons.
fn c112_seed_with_revealed(card: RoundCard) -> u64 {
    for seed in 1..400 {
        let mut session = c112_session(seed, 0);
        if !session.game.public.revealed.contains(&card) {
            continue;
        }
        session
            .play(&json!({
                "space": Space::Lessons,
                "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
            }))
            .unwrap();
        if session.view()["legal"]
            .as_array()
            .is_some_and(|legal| legal.contains(&json!(Space::GrainUtilization)))
        {
            return seed;
        }
    }
    panic!("no seed reveals {card:?} and leaves GrainUtilization available");
}

fn play_c112_from_hand(session: &mut Session) {
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
        }))
        .expect("Lessons must accept the dealt C112 occupation");
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
}

fn expect_c112_offer(session: &Session, cancellable: bool) -> u64 {
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c112_exchange");
    assert_eq!(decision["player"], 0);
    assert_eq!(decision["source_card"], CARD);
    assert_eq!(decision["give"], "food");
    assert_eq!(decision["give_amount"], 1);
    assert_eq!(decision["receive"], "grain");
    assert_eq!(decision["receive_amount"], 1);
    assert_eq!(decision["cancellable"], cancellable);
    decision["decision_id"]
        .as_u64()
        .expect("numeric decision id")
}

fn reject_bad_answers(session: &mut Session, id: u64) {
    let before = session.export_save().unwrap();
    for bad in [
        json!({"decision_id": id + 999, "confirmed": true}),
        json!({"decision_id": id, "confirmed": "yes"}),
        json!({"decision_id": id, "confirmed": true, "extra": 1}),
    ] {
        assert!(session.resolve_decision(&bad).is_err(), "must reject {bad}");
        assert_eq!(
            session.export_save().unwrap(),
            before,
            "rejected answer is atomic"
        );
    }
}

const QUIET_NO_GRAIN: [Space; 5] = [
    Space::DayLaborer,
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::Fishing,
];

fn finish_harvest(session: &mut Session) {
    for _ in 0..12 {
        let view = session.view();
        let Some(harvest) = view.get("harvest") else {
            return;
        };
        match harvest["phase"].as_str() {
            Some("feeding") => session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .expect("feeding plan must be accepted"),
            Some("breeding") => session
                .harvest(&json!({"breeding": BreedingPlan {
                    births: vec![],
                    before_birth: None,
                    e090_plows: 0,
                }}))
                .expect("breeding plan must be accepted"),
            other => panic!("unexpected harvest phase: {other:?}"),
        }
    }
    panic!("harvest did not converge");
}

/// Advance with legal no-detail worker placements that never grant grain and
/// never trigger C112, keeping event replay intact. Stops at the first
/// human turn in `target_round` (or later) whose placement is the round's
/// final worker (`Some`) or any turn (`None`).
fn advance_quietly(session: &mut Session, target_round: u8, final_worker: bool) {
    for _ in 0..200 {
        finish_harvest(session);
        if session.game.public.round >= target_round
            && session.game.public.active_player == 0
            && (!final_worker || session.game.will_harvest_after_work())
            && session.game.pending().is_none()
            && session.view()["harvest"].is_null()
        {
            return;
        }
        let legal = session.view()["legal"].clone();
        let space = QUIET_NO_GRAIN
            .into_iter()
            .find(|candidate| {
                legal
                    .as_array()
                    .is_some_and(|list| list.contains(&json!(candidate)))
            })
            .expect("a quiet legal space exists");
        session
            .play(&json!({"space": space, "detail": Detail::None}))
            .unwrap_or_else(|e| panic!("{space:?} must be legal: {e}"));
        assert!(
            session.view()["decision"].is_null(),
            "quiet spaces must not offer C112"
        );
        finish_harvest(session);
    }
    panic!("did not reach round {target_round}");
}

#[test]
fn c112_web_three_spaces_purchase_precedes_sow_decline_zero_food_and_replay() {
    let seed = c112_seed_with_revealed(RoundCard::GrainUtilization);
    let mut session = c112_session(seed, 0);
    assert_eq!(session.game.public.players[0].supply.food, 2);
    assert_eq!(session.game.public.players[0].supply.grain, 0);
    play_c112_from_hand(&mut session);

    // GrainUtilization: with 0 grain and 1 food, buying the grain must happen
    // BEFORE the same action's sow consumes it.
    session
        .play(&json!({
            "space": Space::GrainUtilization,
            "detail": Detail::Sow {
                plantings: vec![Plant { cell: 1, crop: Crop::Grain, extra: false }],
                bake: 0,
            },
        }))
        .expect("GrainUtilization sow is legal with C112 and 1 food");
    let id = expect_c112_offer(&session, false);
    assert_eq!(
        session.game.public.workers_placed[0], 0,
        "the offer precedes the worker and the action"
    );
    reject_bad_answers(&mut session, id);
    // A decline cannot complete a sow that needs the purchased grain.
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accept must fund the sow");
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.food, 1, "1 food paid");
    assert_eq!(owner.supply.grain, 0, "purchased grain sown by this action");
    assert_eq!(
        owner.farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_eq!(session.game.public.workers_placed[0], 1);
    assert_session_replay(&mut session);

    // Farmland with the last food: purchase succeeds, leaving food 0.
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 2 }}))
        .expect("Farmland is legal");
    let id = expect_c112_offer(&session, false);
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accept must pay the last food");
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.food, 0);
    assert_eq!(owner.supply.grain, 1);
    assert_eq!(
        owner.farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_eq!(session.game.public.round, 2);
    assert_session_replay(&mut session);

    // Food 0: no pause on the same qualifying space.
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 3 }}))
        .expect("Farmland is legal with 0 food");
    assert!(session.view()["decision"].is_null(), "food 0 never offers");
    assert_eq!(session.game.public.players[0].supply.food, 0);
    assert_eq!(session.game.public.players[0].supply.grain, 1);
    assert_eq!(
        session.game.public.players[0].farm[3].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_session_replay(&mut session);

    // Similar grain space is outside the printed three.
    let mut similar = c112_session(seed, 0);
    play_c112_from_hand(&mut similar);
    similar
        .play(&json!({"space": Space::GrainSeeds, "detail": Detail::None}))
        .expect("Grain Seeds is legal");
    assert!(
        similar.view()["decision"].is_null(),
        "Grain Seeds must not offer C112"
    );
    assert_eq!(similar.game.public.players[0].supply.food, 2);
    assert_eq!(similar.game.public.players[0].supply.grain, 1);
    assert_session_replay(&mut similar);

    // Cultivation (stage 5, so rounds 12-13): decline a plow-only action, then
    // accept a purchase whose grain is immediately sown by the same action.
    // Round 13 guarantees both stage-5 cards are revealed, so the scenario does
    // not depend on which of the two the shuffled deck places in round 12.
    let mut cultivation = c112_session(seed, 0);
    play_c112_from_hand(&mut cultivation);
    advance_quietly(&mut cultivation, 13, false);
    assert!(cultivation
        .game
        .public
        .revealed
        .contains(&RoundCard::Cultivation));
    assert_eq!(cultivation.game.public.players[0].supply.grain, 0);
    cultivation
        .play(&json!({
            "space": Space::Cultivation,
            "detail": Detail::Cultivate { plow: Some(1), plantings: vec![] },
        }))
        .expect("Cultivation plow is legal");
    let id = expect_c112_offer(&cultivation, false);
    let food_before = cultivation.game.public.players[0].supply.food;
    cultivation
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .expect("declining an action that does not need the grain is legal");
    assert_eq!(cultivation.game.public.players[0].supply.food, food_before);
    assert_eq!(cultivation.game.public.players[0].supply.grain, 0);
    assert_eq!(
        cultivation.game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_session_replay(&mut cultivation);

    cultivation
        .play(&json!({
            "space": Space::Cultivation,
            "detail": Detail::Cultivate {
                plow: Some(4),
                plantings: vec![Plant { cell: 4, crop: Crop::Grain, extra: false }],
            },
        }))
        .expect("Cultivation plow + sow is legal with C112");
    let id = expect_c112_offer(&cultivation, false);
    let food_before = cultivation.game.public.players[0].supply.food;
    cultivation
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accepting funds the Cultivation sow");
    let owner = &cultivation.game.public.players[0];
    assert_eq!(owner.supply.food, food_before - 1);
    assert_eq!(owner.supply.grain, 0, "purchased grain sown by Cultivation");
    assert_eq!(
        owner.farm[4].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_session_replay(&mut cultivation);
}

#[test]
fn c112_web_other_seat_effect_is_owner_only_and_cpu_default_never_becomes_human_choice() {
    let seed = c112_seed_with_revealed(RoundCard::GrainUtilization);
    let mut game = c112_game(seed, 1);
    // Seat 0 takes Meeting Place first, then seat 1 legally plays C112 from hand.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::None,
    })
    .expect("seat 0 Meeting Place");
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    })
    .expect("seat 1 plays C112");
    assert!(game.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(game.public.active_player, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;

    let before_food = session.game.public.players[0].supply.food;
    let before_grain = session.game.public.players[0].supply.grain;
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }}))
        .expect("seat 0 Farmland");
    assert!(
        session.view()["decision"].is_null(),
        "seat 1's C112 must never offer a choice on seat 0's action"
    );
    assert_eq!(session.game.public.players[0].supply.food, before_food);
    assert_eq!(session.game.public.players[0].supply.grain, before_grain);
    assert_session_replay(&mut session);

    // Further quiet turns include CPU seat 1's own actions; any seat-1 C112
    // offer is resolved by its own headless default, never shown to seat 0.
    for _ in 0..6 {
        let legal = session.view()["legal"].clone();
        let Some(space) = QUIET_NO_GRAIN.into_iter().find(|candidate| {
            legal
                .as_array()
                .is_some_and(|list| list.contains(&json!(candidate)))
        }) else {
            break;
        };
        session
            .play(&json!({"space": space, "detail": Detail::None}))
            .expect("quiet human action");
        let decision = session.view()["decision"].clone();
        assert!(
            decision.is_null() || decision["player"] == 0,
            "a seat-1 C112 offer must not surface as a human decision"
        );
        finish_harvest(&mut session);
    }
    assert_session_replay(&mut session);
}

#[test]
fn c112_web_final_worker_offer_precedes_harvest_and_replays() {
    let seed = c112_seed_with_revealed(RoundCard::GrainUtilization);
    let mut session = c112_session(seed, 0);
    play_c112_from_hand(&mut session);
    // Advance to a harvest round where seat 0's next placement is the last.
    let harvest_round = 4;
    advance_quietly(&mut session, harvest_round, true);
    assert!(session.game.will_harvest_after_work());
    assert!(session.game.public.round >= harvest_round);
    let round_before = session.game.public.round;
    let food_at_offer = session.game.public.players[0].supply.food;

    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }}))
        .expect("final-worker Farmland");
    let id = expect_c112_offer(&session, true);
    assert!(
        session.view()["harvest"].is_object(),
        "the final-worker C112 offer is staged before feeding"
    );
    reject_bad_answers(&mut session, id);
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accept must settle before harvest");
    assert_eq!(
        session.game.public.players[0].supply.food,
        food_at_offer - 1
    );
    assert_eq!(session.game.public.players[0].supply.grain, 1);
    assert!(
        session.view()["harvest"].is_object(),
        "harvest follows the exchange"
    );
    finish_harvest(&mut session);
    assert_eq!(session.game.public.round, round_before + 1);
    assert!(session.view()["decision"].is_null());
    assert_session_replay(&mut session);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_eq!(
        restored.game.integrity_hash(),
        session.game.integrity_hash()
    );
}
