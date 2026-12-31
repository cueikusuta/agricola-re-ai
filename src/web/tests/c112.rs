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
//!
//! Engine facts the scenarios build on (verified against `src/engine.rs`):
//! a fresh farmyard has no fields, so `can_sow` — and with it Grain
//! Utilization — is illegal until the owner plows one on Farmland; the C112
//! grant (`round_space_payers`) supplies exactly the missing grain seed at
//! legality time. A worker placement that would end a harvest round is staged
//! as a `PostWorkSequence` (offer `cancellable: true`, saves refused), while
//! any other placement pauses live (`cancellable: false`, saves allowed).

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

fn legal_contains(session: &Session, space: Space) -> bool {
    session.view()["legal"]
        .as_array()
        .is_some_and(|legal| legal.contains(&json!(space)))
}

fn c112_offer_id(session: &Session) -> Option<u64> {
    let decision = session.view()["decision"].clone();
    if decision.get("type").and_then(|kind| kind.as_str()) != Some("c112_exchange") {
        return None;
    }
    decision["decision_id"].as_u64()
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

fn quiet_space(session: &Session) -> Option<Space> {
    QUIET_NO_GRAIN
        .into_iter()
        .find(|candidate| legal_contains(session, *candidate))
}

/// Advance with legal no-detail worker placements that never grant grain and
/// never trigger C112, keeping event replay intact. Stops at the first human
/// turn in `target_round` (or later) whose placement is the round's final
/// worker exactly when `final_worker` is set, where `space` is legal and —
/// when `require_food` is set — the owner still has food for the exchange.
/// Returns `false` when the game ends first (seed-dependent CPU occupancy).
fn advance_to_placement(
    session: &mut Session,
    target_round: u8,
    final_worker: bool,
    space: Space,
    require_food: bool,
) -> bool {
    for _ in 0..200 {
        finish_harvest(session);
        if session.game.public.finished {
            return false;
        }
        let ready = session.game.public.round >= target_round
            && session.game.public.active_player == 0
            && session.game.pending().is_none()
            && session.view()["harvest"].is_null()
            && session.game.will_harvest_after_work() == final_worker
            && (!require_food || session.game.public.players[0].supply.food >= 1)
            && legal_contains(session, space);
        if ready {
            return true;
        }
        let Some(quiet) = quiet_space(session) else {
            return false;
        };
        session
            .play(&json!({"space": quiet, "detail": Detail::None}))
            .unwrap_or_else(|e| panic!("{quiet:?} must be legal: {e}"));
        assert!(
            session.view()["decision"].is_null(),
            "quiet spaces must not offer C112"
        );
        finish_harvest(session);
    }
    false
}

/// Drive the canonical purchase path (strict mode asserts every canonical
/// fact; soft mode merely reports whether the seed yields the whole path).
///
/// Round-by-round, with seat 0 placing twice per round (2p quota 2):
/// R1w1 play C112 on Lessons; R1w2 Farmland plow-only, purchase declined
/// (grain stays 0, the field stands); R2w1 Grain Utilization sow funded by
/// the purchase accepted inside the same action (a decline is refused
/// because the sow would strand without the grain); R2w2 Farmland plow with
/// the purchase accepted (the bought grain persists into the next round);
/// R3w1 Farmland plow at food 0, which must never pause.
fn drive_canonical_purchase_path(session: &mut Session, strict: bool) -> Option<String> {
    macro_rules! skip {
        ($what:expr) => {{
            let what: String = $what.into();
            if strict {
                panic!("canonical C112 path broke: {what}");
            }
            return Some(what);
        }};
    }
    macro_rules! fact {
        ($cond:expr, $what:expr) => {
            if !($cond) {
                skip!($what);
            }
        };
    }
    macro_rules! soft {
        ($res:expr, $what:expr) => {
            match $res {
                Ok(value) => value,
                Err(error) => skip!(format!("{}: {error}", $what)),
            }
        };
    }

    // R1w1: the owner plays C112 from hand on Lessons.
    soft!(
        session.play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
        })),
        "Lessons accepts the dealt C112"
    );
    fact!(
        session
            .game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD),
        "C112 is in play after the Lessons placement"
    );

    // R1w2: Farmland plow-only with the purchase declined.
    if !legal_contains(session, Space::Farmland) {
        skip!("Farmland free for the first plow");
    }
    soft!(
        session.play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }})),
        "Farmland accepts the first plow"
    );
    let id = match c112_offer_id(session) {
        Some(id) => id,
        None => skip!("the first plow pauses on the C112 offer"),
    };
    if strict {
        assert_eq!(
            session.game.public.workers_placed[0], 0,
            "the offer precedes the worker and the action"
        );
        assert_eq!(expect_c112_offer(session, false), id);
    }
    soft!(
        session.resolve_decision(&json!({"decision_id": id, "confirmed": false})),
        "the plow-only purchase can be declined"
    );
    fact!(
        matches!(
            session.game.public.players[0].farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ),
        "the declined plow still plows cell 1"
    );
    fact!(
        session.game.public.players[0].supply.food == 2
            && session.game.public.players[0].supply.grain == 0,
        "declining pays nothing"
    );
    fact!(
        session.view()["decision"].is_null(),
        "no stale decision after the decline"
    );

    // R2w1: Grain Utilization sow funded by the purchase accepted in the
    // same action — the printed purchase happens BEFORE the space resolves.
    if !legal_contains(session, Space::GrainUtilization) {
        skip!("Grain Utilization revealed and free for the funded sow");
    }
    soft!(
        session.play(&json!({
            "space": Space::GrainUtilization,
            "detail": Detail::Sow {
                plantings: vec![Plant { cell: 1, crop: Crop::Grain, extra: false }],
                bake: 0,
            },
        })),
        "Grain Utilization accepts the funded sow"
    );
    let id = match c112_offer_id(session) {
        Some(id) => id,
        None => skip!("the funded sow pauses on the C112 offer"),
    };
    if strict {
        assert_eq!(
            session.game.public.workers_placed[0], 0,
            "the sow offer precedes the worker and the action"
        );
        assert_eq!(expect_c112_offer(session, false), id);
        assert!(
            session
                .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
                .is_err(),
            "declining cannot complete a sow that needs the purchased grain"
        );
    }
    if !strict {
        let declined = session.resolve_decision(&json!({"decision_id": id, "confirmed": false}));
        if declined.is_ok() {
            skip!("the funded sow purchase must not be declinable");
        }
    }
    soft!(
        session.resolve_decision(&json!({"decision_id": id, "confirmed": true})),
        "accepting funds the sow"
    );
    {
        let owner = &session.game.public.players[0];
        fact!(
            owner.supply.food == 1 && owner.supply.grain == 0,
            "1 food paid and the purchased grain was sown by this action"
        );
        fact!(
            owner.farm[1].tile
                == Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 3
                },
            "the purchased grain was sown on cell 1"
        );
    }
    if strict {
        assert_eq!(session.game.public.workers_placed[0], 1);
        assert_eq!(session.game.public.round, 2);
        assert_session_replay(session);
    }

    // R2w2: Farmland plow with the purchase accepted — the bought grain
    // persists into round 3 (no harvest intervenes).
    if !legal_contains(session, Space::Farmland) {
        skip!("Farmland free for the second plow");
    }
    soft!(
        session.play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 2 }})),
        "Farmland accepts the second plow"
    );
    let id = match c112_offer_id(session) {
        Some(id) => id,
        None => skip!("the second plow pauses on the C112 offer"),
    };
    if strict {
        assert_eq!(expect_c112_offer(session, false), id);
    }
    soft!(
        session.resolve_decision(&json!({"decision_id": id, "confirmed": true})),
        "the second purchase is accepted"
    );
    {
        let owner = &session.game.public.players[0];
        fact!(
            owner.supply.food == 0 && owner.supply.grain == 1,
            "the accepted purchase spends the last food and banks 1 grain"
        );
        fact!(
            owner.farm[2].tile
                == Tile::Field {
                    crop: None,
                    remaining: 0
                },
            "the second plow stands on cell 2"
        );
    }
    if strict {
        assert_eq!(session.game.public.round, 3);
        assert_session_replay(session);
    }

    // R3w1: with food 0 the same qualifying space never pauses.
    if !legal_contains(session, Space::Farmland) {
        skip!("Farmland free for the food-0 plow");
    }
    soft!(
        session.play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 3 }})),
        "Farmland accepts the food-0 plow"
    );
    fact!(
        session.view()["decision"].is_null(),
        "food 0 never offers the purchase"
    );
    if strict {
        let owner = &session.game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(
            owner.farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_session_replay(session);
    }
    None
}

/// Find a seed whose CPU opponent leaves every space the canonical path needs
/// free at the right turn (see `drive_canonical_purchase_path`).
fn c112_seed_with_canonical_path() -> u64 {
    let mut first_blocker = None;
    for seed in 1..400 {
        let mut session = c112_session(seed, 0);
        if let Some(reason) = drive_canonical_purchase_path(&mut session, false) {
            first_blocker.get_or_insert(reason);
            continue;
        }
        return seed;
    }
    panic!(
        "no seed in 1..400 yields the canonical plow-then-sow path; first blocker: {:?}",
        first_blocker
    );
}

/// Find a seed whose CPU opponent takes Meeting Place in rounds 1-8, so a
/// harvest round starts on seat 1 and seat 0's second placement is the
/// round-final one (`will_harvest_after_work`) with Farmland still free.
fn c112_seed_with_final_worker_farmland() -> u64 {
    for seed in 1..400 {
        let mut session = c112_session(seed, 0);
        play_c112_from_hand(&mut session);
        if advance_to_placement(&mut session, 4, true, Space::Farmland, true) {
            return seed;
        }
    }
    panic!("no seed in 1..400 reaches a final-worker Farmland turn in a harvest round");
}

#[test]
fn c112_web_three_spaces_purchase_precedes_sow_decline_zero_food_and_replay() {
    let seed = c112_seed_with_canonical_path();
    let mut session = c112_session(seed, 0);
    assert_eq!(session.game.public.players[0].supply.food, 2);
    assert_eq!(session.game.public.players[0].supply.grain, 0);
    assert_eq!(drive_canonical_purchase_path(&mut session, true), None);

    // A similar grain space is outside the printed three.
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
    // The walk tries successive seat-0 turns so the scenario does not depend
    // on which of the two stage-5 cards the shuffled deck places in round 12.
    let mut cultivation = c112_session(seed, 0);
    play_c112_from_hand(&mut cultivation);
    assert!(
        advance_to_placement(&mut cultivation, 12, false, Space::Cultivation, true),
        "Cultivation must become available with food for the exchange"
    );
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

    // The purchase funds the plow + sow in the same action; retry later
    // seat-0 turns in case the CPU took Cultivation in between. The second
    // field must touch the first one (cell 2 neighbors plowed cell 1).
    let mut funded = None;
    for _ in 0..30 {
        finish_harvest(&mut cultivation);
        if cultivation.game.public.finished {
            break;
        }
        let ready = cultivation.game.public.active_player == 0
            && cultivation.game.pending().is_none()
            && cultivation.view()["harvest"].is_null()
            && !cultivation.game.will_harvest_after_work()
            && cultivation.game.public.players[0].supply.food >= 1
            && legal_contains(&cultivation, Space::Cultivation);
        if ready {
            let attempted = cultivation.play(&json!({
                "space": Space::Cultivation,
                "detail": Detail::Cultivate {
                    plow: Some(2),
                    plantings: vec![Plant { cell: 2, crop: Crop::Grain, extra: false }],
                },
            }));
            if attempted.is_ok() {
                funded = Some(expect_c112_offer(&cultivation, false));
                break;
            }
        }
        let Some(quiet) = quiet_space(&cultivation) else {
            break;
        };
        cultivation
            .play(&json!({"space": quiet, "detail": Detail::None}))
            .expect("quiet space must be legal");
        assert!(
            cultivation.view()["decision"].is_null(),
            "quiet spaces must not offer C112"
        );
    }
    let id = funded.expect("the funded Cultivation plow + sow must pause on the offer");
    let food_before = cultivation.game.public.players[0].supply.food;
    cultivation
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accepting funds the Cultivation sow");
    let owner = &cultivation.game.public.players[0];
    assert_eq!(owner.supply.food, food_before - 1);
    assert_eq!(owner.supply.grain, 0, "purchased grain sown by Cultivation");
    assert_eq!(
        owner.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_session_replay(&mut cultivation);
}

#[test]
fn c112_web_other_seat_effect_is_owner_only_and_cpu_default_never_becomes_human_choice() {
    let mut game = c112_game(1, 1);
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
    session.mcts = true;
    session.budget = 1;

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
        let Some(space) = quiet_space(&session) else {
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
    let seed = c112_seed_with_final_worker_farmland();
    let mut session = c112_session(seed, 0);
    play_c112_from_hand(&mut session);
    assert!(
        advance_to_placement(&mut session, 4, true, Space::Farmland, true),
        "seed {seed} must reach a final-worker Farmland turn with food"
    );
    assert!(session.game.will_harvest_after_work());
    assert!(session.game.public.round >= 4);
    let round_before = session.game.public.round;
    let food_at_offer = session.game.public.players[0].supply.food;

    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }}))
        .expect("final-worker Farmland");
    let id = expect_c112_offer(&session, true);
    assert!(
        session.view()["harvest"].is_null(),
        "the PostWorkSequence offer renders the exchange; the harvest choices follow the answer"
    );
    // Saves are refused while the final-worker exchange and its harvest are
    // staged, so the bad-answer rejections are asserted without a save probe.
    for bad in [
        json!({"decision_id": id + 999, "confirmed": true}),
        json!({"decision_id": id, "confirmed": "yes"}),
        json!({"decision_id": id, "confirmed": true, "extra": 1}),
    ] {
        assert!(session.resolve_decision(&bad).is_err(), "must reject {bad}");
    }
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
