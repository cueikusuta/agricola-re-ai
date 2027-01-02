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
//! Engine facts the scenarios build on (verified against `src/engine.rs` and
//! `src/model.rs`): a fresh farmyard has no fields, so `can_sow` — and with it
//! Grain Utilization — is illegal until the owner plows one on Farmland; the
//! C112 grant (`round_space_payers`) supplies exactly the missing grain seed
//! at legality time. The 2p work quota is 2 workers per seat, so a human
//! placement is round-final only when the CPU seat opens the round
//! (`start_player = 1`); such placements are staged as a `PostWorkSequence`
//! (offer `cancellable: true`, saves refused), while any other placement
//! pauses live (`cancellable: false`, saves allowed).

use super::replay::assert_session_replay;
use super::*;
use crate::breeding::BreedingPlan;
use crate::engine::Plant;
use crate::harvest::FeedingPlan;
use crate::model::{Crop, Player, RoundCard, Tile};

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

fn c112_game(seed: u64, owner: usize, start_player: usize) -> Game {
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
        start_player,
    )
    .expect("controlled deal with C112 in the owner's hand")
}

fn c112_session(seed: u64, owner: usize) -> Session {
    c112_session_with_start(seed, owner, 0)
}

fn c112_session_with_start(seed: u64, owner: usize, start_player: usize) -> Session {
    let game = c112_game(seed, owner, start_player);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    // The deterministic default evaluation CPU always takes Grain Utilization
    // in round 1, so use the existing MCTS CPU option (ai="mcts", budget=1)
    // to obtain legal deals where the opponent leaves the needed spaces free.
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

fn played_c112(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == CARD)
}

fn plowed(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    )
}

fn sown_grain(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    )
}

fn decline(id: u64) -> Value {
    json!({"decision_id": id, "confirmed": false})
}

fn accept(id: u64) -> Value {
    json!({"decision_id": id, "confirmed": true})
}

/// Run one step of the canonical path: `Err` reports the skip reason in soft
/// mode and panics in strict mode. `None` means the step succeeded.
fn drive_step(result: Result<(), String>, what: &str, strict: bool) -> Option<String> {
    if let Err(error) = result {
        let text = format!("{what}: {error}");
        if strict {
            panic!("canonical C112 path broke: {text}");
        }
        return Some(text);
    }
    None
}

/// Assert one canonical fact: `Err` reports the broken fact in soft mode and
/// panics in strict mode. `None` means the fact held.
fn check_fact(ok: bool, what: &str, strict: bool) -> Option<String> {
    if ok {
        return None;
    }
    if strict {
        panic!("canonical C112 path broke: {what}");
    }
    Some(what.to_string())
}

fn skip_reason(what: &str, strict: bool) -> Option<String> {
    if strict {
        panic!("canonical C112 path broke: {what}");
    }
    Some(what.to_string())
}

fn play_c112_from_hand(session: &mut Session) {
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
        }))
        .expect("Lessons must accept the dealt C112 occupation");
    assert!(played_c112(&session.game.public.players[0]));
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
        // The observation always carries "harvest" (null between harvests);
        // only a string phase opens a feeding/breeding choice.
        let Some(phase) = view["harvest"]["phase"].as_str() else {
            return;
        };
        match phase {
            "feeding" => session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .expect("feeding plan must be accepted"),
            "breeding" => session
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
    advance_to_placement_with_food(
        session,
        target_round,
        final_worker,
        space,
        u32::from(require_food),
    )
}

fn advance_to_placement_with_food(
    session: &mut Session,
    target_round: u8,
    final_worker: bool,
    space: Space,
    min_food: u32,
) -> bool {
    for _ in 0..200 {
        finish_harvest(session);
        if session.game.public.finished {
            return false;
        }
        let round_ok = session.game.public.round >= target_round;
        let seat_ok = session.game.public.active_player == 0;
        let calm = session.game.pending().is_none() && session.view()["harvest"].is_null();
        let final_ok = session.game.will_harvest_after_work() == final_worker;
        let fed = session.game.public.players[0].supply.food >= min_food;
        let open = legal_contains(session, space);
        if round_ok && seat_ok && calm && final_ok && fed && open {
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
    let play_lessons = json!({
        "space": Space::Lessons,
        "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
    });
    let plow_1 = json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }});
    let sow_grain_1 = json!({
        "space": Space::GrainUtilization,
        "detail": Detail::Sow {
            plantings: vec![Plant { cell: 1, crop: Crop::Grain, extra: false }],
            bake: 0,
        },
    });
    let plow_2 = json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 2 }});
    let plow_3 = json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 3 }});

    drive_step(
        session.play(&play_lessons),
        "Lessons accepts the dealt C112",
        strict,
    )?;
    check_fact(
        played_c112(&session.game.public.players[0]),
        "C112 in play",
        strict,
    )?;

    check_fact(
        legal_contains(session, Space::Farmland),
        "Farmland free for plow 1",
        strict,
    )?;
    drive_step(
        session.play(&plow_1),
        "Farmland accepts the first plow",
        strict,
    )?;
    let Some(id) = c112_offer_id(session) else {
        return skip_reason("the first plow pauses", strict);
    };
    if strict {
        assert_eq!(
            session.game.public.workers_placed[0], 0,
            "the offer precedes the worker and the action"
        );
        assert_eq!(expect_c112_offer(session, false), id);
        reject_bad_answers(session, id);
    }
    drive_step(
        session.resolve_decision(&decline(id)),
        "the plow purchase declines",
        strict,
    )?;
    let owner = &session.game.public.players[0];
    check_fact(
        plowed(&owner.farm[1].tile),
        "the declined plow stands",
        strict,
    )?;
    let unchanged = owner.supply.food == 2 && owner.supply.grain == 0;
    check_fact(unchanged, "decline pays nothing", strict)?;
    check_fact(
        session.view()["decision"].is_null(),
        "no stale decision",
        strict,
    )?;

    check_fact(
        legal_contains(session, Space::GrainUtilization),
        "Grain Utilization revealed and free",
        strict,
    )?;
    drive_step(
        session.play(&sow_grain_1),
        "Grain Utilization accepts the funded sow",
        strict,
    )?;
    let Some(id) = c112_offer_id(session) else {
        return skip_reason("the funded sow pauses", strict);
    };
    if strict {
        assert_eq!(
            session.game.public.workers_placed[0], 0,
            "the sow offer precedes the worker and the action"
        );
        assert_eq!(expect_c112_offer(session, false), id);
        assert!(
            session.resolve_decision(&decline(id)).is_err(),
            "declining cannot complete a sow that needs the purchased grain"
        );
    }
    if !strict {
        let declined = session.resolve_decision(&decline(id));
        check_fact(declined.is_err(), "the funded sow must not decline", strict)?;
    }
    drive_step(
        session.resolve_decision(&accept(id)),
        "accepting funds the sow",
        strict,
    )?;
    let owner = &session.game.public.players[0];
    let settled = owner.supply.food == 1 && owner.supply.grain == 0;
    check_fact(settled, "the funded sow settled", strict)?;
    check_fact(
        sown_grain(&owner.farm[1].tile),
        "cell 1 sown with grain",
        strict,
    )?;
    if strict {
        assert_eq!(session.game.public.workers_placed[0], 1);
        assert_eq!(session.game.public.round, 2);
        assert_session_replay(session);
    }

    check_fact(
        legal_contains(session, Space::Farmland),
        "Farmland free for plow 2",
        strict,
    )?;
    drive_step(
        session.play(&plow_2),
        "Farmland accepts the second plow",
        strict,
    )?;
    let Some(id) = c112_offer_id(session) else {
        return skip_reason("the second plow pauses", strict);
    };
    if strict {
        assert_eq!(expect_c112_offer(session, false), id);
    }
    drive_step(
        session.resolve_decision(&accept(id)),
        "the second purchase is accepted",
        strict,
    )?;
    let owner = &session.game.public.players[0];
    let banked = owner.supply.food == 0 && owner.supply.grain == 1;
    check_fact(banked, "plow 2 purchase banked", strict)?;
    check_fact(plowed(&owner.farm[2].tile), "cell 2 plowed", strict)?;
    if strict {
        assert_eq!(session.game.public.round, 3);
        assert_session_replay(session);
    }

    check_fact(
        legal_contains(session, Space::Farmland),
        "Farmland free for plow 3",
        strict,
    )?;
    drive_step(
        session.play(&plow_3),
        "Farmland accepts the food-0 plow",
        strict,
    )?;
    check_fact(
        session.view()["decision"].is_null(),
        "food 0 never offers",
        strict,
    )?;
    if strict {
        let owner = &session.game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.supply.grain, 1);
        assert!(plowed(&owner.farm[3].tile));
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

/// Find a seed whose CPU seat opens the rounds, so seat 0's second placement
/// in a harvest round is the round-final one (`will_harvest_after_work`) with
/// Farmland still free and food for the exchange.
fn c112_seed_with_final_worker_farmland() -> u64 {
    let play_lessons = json!({
        "space": Space::Lessons,
        "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
    });
    for seed in 1..400 {
        let mut session = c112_session_with_start(seed, 0, 1);
        if session.game.public.active_player != 0 && session.advance_cpu().is_err() {
            continue;
        }
        if session.play(&play_lessons).is_err() {
            continue;
        }
        if advance_to_placement_with_food(&mut session, 4, true, Space::Farmland, 5) {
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

    // A similar grain space is outside the printed three. Grain Seeds is a
    // later-stage round card, so the quiet walk waits for its reveal before
    // playing it.
    let mut similar = c112_session(seed, 0);
    play_c112_from_hand(&mut similar);
    let reached = advance_to_placement(&mut similar, 4, false, Space::GrainSeeds, false);
    assert!(reached, "Grain Seeds must become legal for a seat-0 turn");
    let quiet_food = similar.game.public.players[0].supply.food;
    let quiet_grain = similar.game.public.players[0].supply.grain;
    similar
        .play(&json!({"space": Space::GrainSeeds, "detail": Detail::None}))
        .expect("Grain Seeds is legal");
    assert!(
        similar.view()["decision"].is_null(),
        "Grain Seeds must not offer"
    );
    let owner = &similar.game.public.players[0];
    assert_eq!(owner.supply.food, quiet_food);
    assert_eq!(owner.supply.grain, quiet_grain + 1);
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
    let plow_only = json!({
        "space": Space::Cultivation,
        "detail": Detail::Cultivate { plow: Some(1), plantings: vec![] },
    });
    cultivation
        .play(&plow_only)
        .expect("Cultivation plow is legal");
    let id = expect_c112_offer(&cultivation, false);
    let food_before = cultivation.game.public.players[0].supply.food;
    cultivation
        .resolve_decision(&decline(id))
        .expect("declining a plow-only action is legal");
    let owner = &cultivation.game.public.players[0];
    assert_eq!(owner.supply.food, food_before);
    assert_eq!(owner.supply.grain, 0);
    assert!(plowed(&owner.farm[1].tile));
    assert_session_replay(&mut cultivation);

    // The purchase funds the plow + sow in the same action; retry later
    // seat-0 turns in case the CPU took Cultivation in between. The second
    // field plows cell 2 while the purchased grain is sown onto it.
    let plow_sow = json!({
        "space": Space::Cultivation,
        "detail": Detail::Cultivate {
            plow: Some(2),
            plantings: vec![Plant { cell: 2, crop: Crop::Grain, extra: false }],
        },
    });
    let mut funded = None;
    for _ in 0..30 {
        finish_harvest(&mut cultivation);
        if cultivation.game.public.finished {
            break;
        }
        let pending = cultivation.game.pending().is_none();
        let quiet_harvest = cultivation.view()["harvest"].is_null();
        let not_final = !cultivation.game.will_harvest_after_work();
        let fed = cultivation.game.public.players[0].supply.food >= 1;
        let open = legal_contains(&cultivation, Space::Cultivation);
        if pending
            && quiet_harvest
            && not_final
            && fed
            && open
            && cultivation.play(&plow_sow).is_ok()
        {
            funded = Some(expect_c112_offer(&cultivation, false));
            break;
        }
        let Some(quiet) = quiet_space(&cultivation) else {
            break;
        };
        cultivation
            .play(&json!({"space": quiet, "detail": Detail::None}))
            .expect("quiet legal");
        assert!(
            cultivation.view()["decision"].is_null(),
            "quiet spaces must not offer C112"
        );
    }
    let id = funded.expect("the funded Cultivation plow + sow must pause on the offer");
    let food_before = cultivation.game.public.players[0].supply.food;
    cultivation
        .resolve_decision(&accept(id))
        .expect("accepting funds the Cultivation sow");
    let owner = &cultivation.game.public.players[0];
    assert_eq!(owner.supply.food, food_before - 1);
    assert_eq!(owner.supply.grain, 0);
    assert!(sown_grain(&owner.farm[2].tile));
    assert_session_replay(&mut cultivation);
}

#[test]
fn c112_web_other_seat_effect_is_owner_only_and_cpu_default_never_becomes_human_choice() {
    let mut game = c112_game(1, 1, 0);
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
    assert!(played_c112(&game.public.players[1]));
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
            .expect("quiet action");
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
    let mut session = c112_session_with_start(seed, 0, 1);
    if session.game.public.active_player != 0 {
        session.advance_cpu().expect("the CPU opens the round");
    }
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: CARD.to_string() },
        }))
        .expect("Lessons must accept the dealt C112 occupation");
    assert!(advance_to_placement_with_food(
        &mut session,
        4,
        true,
        Space::Farmland,
        5
    ));
    assert!(session.game.will_harvest_after_work());
    assert!(session.game.public.round >= 4);
    let round_before = session.game.public.round;
    let owner = &session.game.public.players[0];
    let food_at_offer = owner.supply.food;
    assert!(
        food_at_offer >= 5,
        "pay 1 and feed the two adults without consuming grain"
    );
    assert_eq!(owner.supply.grain, 0);
    assert!(owner
        .farm
        .iter()
        .all(|slot| !matches!(slot.tile, Tile::Field { crop: Some(_), .. })));

    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }}))
        .expect("final-worker Farmland");
    let id = expect_c112_offer(&session, true);
    assert!(
        session.view()["harvest"].is_null(),
        "the PostWorkSequence offer renders alone; the harvest follows the answer"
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
        .resolve_decision(&accept(id))
        .expect("accept must settle before harvest");
    // The final-worker answer is staged until the real harvest commit.
    // Quiet legal placements produced no grain or crops, so the feeding
    // projection must independently show exactly C112's exchange.
    assert_eq!(
        session.game.public.players[0].supply.food, food_at_offer,
        "the staged answer defers the exchange to the harvest commit"
    );
    // The pre-harvest projection must stop on the same round and include
    // the actual exchange and plow, not silently auto-feed before the user.
    let Some(PendingHarvest::Feeding(work)) = session.pending.as_ref() else {
        panic!("accepted exchange must lead to manual feeding");
    };
    let before_feeding = work.final_work_projection(&session.game).unwrap();
    assert_eq!(before_feeding.public.round, round_before);
    assert_eq!(
        before_feeding.public.workers_placed,
        before_feeding.public.work_quota
    );
    let projected_owner = &before_feeding.public.players[0];
    assert_eq!(projected_owner.supply.food, food_at_offer - 1);
    assert_eq!(projected_owner.supply.grain, 1);
    assert!(plowed(&projected_owner.farm[1].tile));
    let view = session.view();
    assert_eq!(view["harvest"]["phase"], "feeding");
    let projected = &view["harvest"]["preview"]["players"][0];
    assert_eq!(view["harvest"]["preview"]["round"], json!(round_before));
    assert_eq!(projected["supply"]["food"], json!(food_at_offer - 1));
    assert_eq!(projected["supply"]["grain"], 1);
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let breeding = session.view();
    assert_eq!(breeding["harvest"]["phase"], "breeding");
    let fed = &breeding["harvest"]["preview"]["players"][0]["supply"];
    assert_eq!(fed["food"], json!(food_at_offer - 5));
    assert_eq!(fed["grain"], 1);
    session
        .harvest(&json!({"breeding": BreedingPlan {
            births: vec![],
            before_birth: None,
            e090_plows: 0,
        }}))
        .unwrap();
    assert!(session.view()["harvest"].is_null());
    assert_eq!(session.game.public.round, round_before + 1);
    let owner = &session.game.public.players[0];
    assert_eq!(
        owner.supply.food,
        food_at_offer - 5,
        "purchase plus two adult meals"
    );
    assert_eq!(
        owner.supply.grain, 1,
        "accepted purchase survives the committed harvest"
    );
    assert!(plowed(&owner.farm[1].tile));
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
