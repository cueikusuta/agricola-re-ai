//! A034 剪定ばさみ (Loppers): [lb-compose] Phase 2 contract file.
//!
//! This file and `data/bga-card-tests/A034.json` are the contract authority
//! for the A034 fence-payment work. They are EDIT-FORBIDDEN in the Phase 3
//! (implementation) run; if a pinned item turns out to be unsatisfiable by any
//! implementation, the Phase 3 runner must comment
//! `[lb-compose-test-challenge] <reason + spec basis>` instead of editing.
//!
//! Contract source: the integrated checklist on task t_09941138 (human
//! decisions t_ce71ce78 #1904/#1925 have final say: the ストックの柵 is an
//! UNBUILT fence material; one payment lowers the usable 15-segment budget to
//! 14; the payment is a COMMON mechanism, not an A034-only one; the 職業2
//! prerequisite correction of the authoritative spec was approved).
//!
//! ## Observable-surface notes (read before touching the engine)
//!
//! - The integration API (`Game::apply`) cannot represent a paused state: an
//!   action whose card chain raises a player decision is rejected with a
//!   precise `Err` and NO state change (the PR #392 headless contract; only
//!   the crate-internal `apply_with_plans` + `resolve_pending_and_resume`
//!   path can carry the pause). The offer-gate tests below therefore read
//!   that `Err` as "the offer exists" and assert the full rollback.
//! - The full engine pause → resolve path on an engine-created decision
//!   (including the byte-identical replay with `fences_paid` preserved) stays
//!   pinned by the in-crate test
//!   `card_events::tests::a034_optional_decision_e2e_engine_path_pause_resume`,
//!   which Phase 3 must keep green. This file covers the public-API surface
//!   plus the save/load round trip.
//! - The decision payload vocabulary pinned in
//!   `a034_exchange_resolution_is_atomic_and_a_decline_pays_nothing` mirrors
//!   the engine's own decision writer at the Phase 2 commit. The integrated
//!   checklist names the context type `after_worker_optional_fence_exchange`;
//!   if Phase 3 migrates the context type, the equivalent decision semantics
//!   (atomic payment+gain, decline no-op) must keep these tests resolvable,
//!   or the runner uses the `[lb-compose-test-challenge]` escape hatch.
//!
//! ## What Phase 3 still owes (checklist items NOT pinned here)
//!
//! - Re-implement the A034 arms and the resolution path on the CURRENT main
//!   structure (main removed the old
//!   `apply_after_worker_optional_decision` helper this branch extends).
//! - Every fence-limit check (engine + validation) must consult the single
//!   ledger `fences.len() + fences_paid <= 15` (`Player::fence_budget_used`)
//!   so the ledger cannot be bypassed by one code path.
//! - E074 トネリコの木 engine behavior (place up to 5 fences from the supply
//!   on the card; fences taken from the card build for free outside the 15
//!   budget) is `implementation_status: not_started` — only its SPEC facts
//!   are pinned below. A008's prerequisite behavior stays with its own
//!   definition tests; only its spec prerequisites are pinned here.
//! - Whether `fences_paid` enters the state hash is a documented design
//!   decision to revisit in Phase 3 (currently excluded, `bonus_points`
//!   pattern); this file deliberately does NOT pin either direction.

use agricola_re_ai::cards::{
    card_set_for_game, verified_basic_card_set, CardEffect, CardKind, CardRequirement,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// Explicit 7+7 hands with A034 seeded as seat 0's first minor (the same
/// fixture shape as the in-crate A034 e2e; seed 0 reveals Fencing in round 2).
/// Also returns seat 0's first two occupation ids for the 職業2 prerequisite.
fn hands_with_a034_in_seat0() -> (Vec<Vec<String>>, [String; 2]) {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("A034").is_some(),
        "A034 must be in the 2p pool"
    );
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::MinorImprovement) && c.id != "A034")
        .map(|c| c.id.clone())
        .collect();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::Occupation))
        .map(|c| c.id.clone())
        .collect();
    assert!(minors.len() >= 14, "pool needs 14 minors");
    assert!(occupations.len() >= 14, "pool needs 14 occupations");
    let mut minor_pool = vec!["A034".to_string()];
    minor_pool.extend(minors);
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
    let mut cursor = 0usize;
    for hand in hands.iter_mut() {
        for _ in 0..7 {
            hand.push(minor_pool[cursor].clone());
            cursor += 1;
        }
    }
    let mut cursor = 0usize;
    for hand in hands.iter_mut() {
        for _ in 0..7 {
            hand.push(occupations[cursor].clone());
            cursor += 1;
        }
    }
    let seat0_occupations = [occupations[0].clone(), occupations[1].clone()];
    (hands, seat0_occupations)
}

/// A two-player game whose seat 0 holds A034 (explicit hands, seed 0).
fn a034_game() -> Game {
    let (hands, _) = hands_with_a034_in_seat0();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
        hands,
        0,
    )
    .expect("game setup with A034 in seat 0's hand")
}

/// Rounds 1-5: two occupations (the 職業2 prerequisite), A034 played, and
/// enough wood banked for a four-segment fence plus the exchange payment.
/// Round 5 opens with seat 0 active and the Fencing space unused.
fn drive_to_a034_ready(game: &mut Game) {
    let (_, occs) = hands_with_a034_in_seat0();
    fn step(game: &mut Game, space: Space, detail: Detail, what: &str) {
        game.apply(Action { space, detail }).expect(what);
    }
    // Round 1: the first occupation is free at Lessons.
    step(game, Space::Forest, Detail::None, "round 1 Forest");
    step(game, Space::DayLaborer, Detail::None, "seat 1");
    step(
        game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: occs[0].clone(),
        },
        "the first occupation is free at Lessons",
    );
    step(
        game,
        Space::GrainSeeds,
        Detail::None,
        "seat 1 closes round 1",
    );
    assert_eq!(game.public.round, 2, "round 2 opened");
    assert!(
        game.public.revealed.contains(&RoundCard::Fencing),
        "seed 0 reveals Fencing in round 2"
    );
    // Round 2: the second occupation pays 1 food.
    step(game, Space::Forest, Detail::None, "round 2 Forest");
    step(game, Space::ClayPit, Detail::None, "seat 1");
    step(
        game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: occs[1].clone(),
        },
        "the second occupation pays 1 food",
    );
    step(game, Space::ReedBank, Detail::None, "seat 1 closes round 2");
    // Round 3: bank more wood.
    step(game, Space::Forest, Detail::None, "round 3 Forest");
    step(game, Space::DayLaborer, Detail::None, "seat 1");
    step(game, Space::ClayPit, Detail::None, "seat 0's second worker");
    step(
        game,
        Space::GrainSeeds,
        Detail::None,
        "seat 1 closes round 3",
    );
    // Round 4: play A034 (cost 1 wood) and bank the last wood.
    step(
        game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A034".to_string(),
        },
        "A034 played with two occupations in front",
    );
    step(game, Space::ReedBank, Detail::None, "seat 1");
    step(game, Space::Forest, Detail::None, "round 4 Forest");
    // A034 is played and seat 0 just placed a worker WITHOUT building a
    // fence: the exchange is a fence-BUILD trigger, so nothing is offered
    // (the A034_not_offered_without_a_fence_build contract, engine level).
    assert!(
        !game.has_pending(),
        "a non-fence worker action must not offer the exchange"
    );
    step(
        game,
        Space::DayLaborer,
        Detail::None,
        "seat 1 closes round 4",
    );
    assert_eq!(game.public.round, 5, "round 5 opened");
    // Round 5: the last wood, then the Fencing space follows.
    step(game, Space::Forest, Detail::None, "round 5 Forest");
    step(game, Space::ClayPit, Detail::None, "seat 1");
    assert!(
        game.public.players[0].supply.wood >= 5,
        "4 fence wood + 1 exchange wood, got {}",
        game.public.players[0].supply.wood
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A034"));
}

/// A game with NO A034 anywhere (verified pool), driven to a round-2 Fencing
/// action — the control proving the offer Err is A034's, not Fencing's.
fn control_game_without_a034() -> Game {
    let set = verified_basic_card_set(2).expect("verified two-player card set");
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::Occupation))
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::MinorImprovement))
        .map(|c| c.id.clone())
        .collect();
    let mut hands: Vec<Vec<String>> = Vec::new();
    for seat in 0..2 {
        let mut hand: Vec<String> = occupations[seat * 7..(seat + 1) * 7].to_vec();
        hand.extend(minors[seat * 7..(seat + 1) * 7].iter().cloned());
        hands.push(hand);
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("control game setup");
    game.public.players[0].supply.wood = 10;
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail })
            .expect("round 1 filler");
    }
    assert_eq!(game.public.round, 2, "round 2 opened");
    assert!(game.public.revealed.contains(&RoundCard::Fencing));
    game
}

/// The A034 exchange decision with the engine's own decision payload
/// vocabulary (mirrors the decision the engine writes after a fence build).
fn a034_exchange_decision(player: usize, state_hash_before: &str) -> PendingDecision {
    PendingDecision::new(
        0,
        player,
        PendingKind::Custom {
            source_card: "A034".to_string(),
            payload: json!({
                "type": "after_worker_optional",
                "card": "A034",
                "action": "fence_exchange",
                "cost_good": "wood",
                "cost_amount": 1,
                "cost_fence_amount": 1,
                "receive_good": "food",
                "receive_amount": 2,
                "receive_points": 1,
            }),
        },
        state_hash_before.to_string(),
        json!({}),
    )
}

/// Read a nested JSON path with a helpful failure message. Numeric path
/// segments address array items (`serde_json`'s string indexing only covers
/// objects).
fn jpath<'a>(value: &'a Value, path: &[&str]) -> &'a Value {
    let mut current: &'a Value = value;
    for &key in path {
        current = if let Value::Array(items) = current {
            let index: usize = key.parse().expect("array index in path");
            &items[index]
        } else {
            &current[key]
        };
    }
    current
}

fn ju64(value: &Value, path: &[&str]) -> u64 {
    jpath(value, path)
        .as_u64()
        .unwrap_or_else(|| panic!("integer expected at {path:?}"))
}

fn jstr<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    jpath(value, path)
        .as_str()
        .unwrap_or_else(|| panic!("string expected at {path:?}"))
}

// ---------------------------------------------------------------------------
// Contract pins: spec + test-contract JSONs (read-only)
// ---------------------------------------------------------------------------

/// The authoritative spec JSON, the expanded test contract, and the same-shape
/// E074/A008 spec facts of the integrated checklist.
#[test]
fn contract_json_pins_the_integrated_checklist() {
    let root = env!("CARGO_MANIFEST_DIR");
    let spec: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/data/bga-card-specs/A034.json"))
            .expect("A034 spec readable"),
    )
    .expect("A034 spec parses");
    let contract: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/data/bga-card-tests/A034.json"))
            .expect("A034 contract readable"),
    )
    .expect("A034 contract parses");

    // Card basic shape.
    assert_eq!(jstr(&spec, &["identity", "kind"]), "minor_improvement");
    assert_eq!(jstr(&spec, &["play", "action"]), "minor_improvement");
    assert_eq!(ju64(&spec, &["play", "cost", "0", "amount"]), 1);
    assert_eq!(jstr(&spec, &["play", "cost", "0", "good"]), "wood");
    assert_eq!(ju64(&spec, &["play", "printed_points"]), 0);
    assert_eq!(jstr(&spec, &["post_play", "destination"]), "played_area");

    // 職業2 prerequisite (human decision approved spec correction, A008 shape).
    assert_eq!(
        jstr(&spec, &["play", "prerequisites", "0", "predicate"]),
        "occupation_count"
    );
    assert_eq!(
        ju64(&spec, &["play", "prerequisites", "0", "params", "n"]),
        2
    );

    // Effect: after_fence_build, optional, every_use, permanent, owner decides.
    assert_eq!(
        jstr(&spec, &["effects", "0", "trigger"]),
        "after_fence_build"
    );
    assert_eq!(jpath(&spec, &["effects", "0", "optional"]), &json!(true));
    assert_eq!(jstr(&spec, &["effects", "0", "frequency"]), "every_use");
    assert_eq!(jstr(&spec, &["effects", "0", "duration"]), "permanent");
    assert_eq!(jstr(&spec, &["effects", "0", "decision_owner"]), "owner");
    // Exchange: give 1 wood + 1 fence -> receive 2 food + 1 point.
    assert_eq!(
        jstr(&spec, &["effects", "0", "steps", "0", "operation"]),
        "exchange"
    );
    assert_eq!(
        jstr(
            &spec,
            &["effects", "0", "steps", "0", "params", "give", "0", "good"]
        ),
        "wood"
    );
    assert_eq!(
        ju64(
            &spec,
            &["effects", "0", "steps", "0", "params", "give", "0", "amount"]
        ),
        1
    );
    assert_eq!(
        jstr(
            &spec,
            &["effects", "0", "steps", "0", "params", "give", "1", "good"]
        ),
        "fence"
    );
    assert_eq!(
        ju64(
            &spec,
            &["effects", "0", "steps", "0", "params", "give", "1", "amount"]
        ),
        1
    );
    assert_eq!(
        jstr(
            &spec,
            &["effects", "0", "steps", "0", "params", "receive", "0", "good"]
        ),
        "food"
    );
    assert_eq!(
        ju64(
            &spec,
            &["effects", "0", "steps", "0", "params", "receive", "0", "amount"]
        ),
        2
    );
    assert_eq!(
        jstr(
            &spec,
            &["effects", "0", "steps", "0", "params", "receive", "1", "good"]
        ),
        "points"
    );
    assert_eq!(
        ju64(
            &spec,
            &["effects", "0", "steps", "0", "params", "receive", "1", "amount"]
        ),
        1
    );

    // Required contract cases (the original two plus the checklist viewpoints).
    let cases: Vec<&str> = contract["cases"]
        .as_array()
        .expect("cases array")
        .iter()
        .map(|c| c["id"].as_str().expect("case id"))
        .collect();
    for required in [
        "A034-normal",
        "A034-declined",
        "A034_not_offered_without_a_fence_build",
        "A034_not_offered_without_wood",
        "A034_not_offered_when_the_fence_budget_is_exhausted",
        "A034_fences_on_each_fence_building_action",
        "A034_exchange_single_choice_per_action",
        "A034_prereq_occupation_count_2",
        "A034_fence_material_exhausted_pay_rejected",
        "A034_replay_preserves_fences_paid",
    ] {
        assert!(
            cases.contains(&required),
            "contract case {required} missing"
        );
    }
    // spec.test_case_ids ⊆ contract cases (mirrors the Python gate).
    for id in spec["review"]["test_case_ids"].as_array().expect("ids") {
        let id = id.as_str().expect("id string");
        assert!(cases.contains(&id), "spec case {id} missing from contract");
    }
    // Per-case invariants of the two base cases.
    let normal = &contract["cases"][0];
    assert_eq!(normal["id"], "A034-normal");
    assert_eq!(normal["expected"]["wood_delta"], -1);
    assert_eq!(normal["expected"]["food_delta"], 2);
    assert_eq!(normal["expected"]["points_delta"], 1);
    let declined = &contract["cases"][1];
    assert_eq!(declined["id"], "A034-declined");
    assert_eq!(declined["expected"]["wood_delta"], 0);

    // E074 トネリコの木: the same mechanism axis, spec facts only (the engine
    // behavior is not_started and stays Phase 3's obligation).
    let e074: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/data/bga-card-specs/E074.json"))
            .expect("E074 spec readable"),
    )
    .expect("E074 spec parses");
    let e074_contract: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/data/bga-card-tests/E074.json"))
            .expect("E074 contract readable"),
    )
    .expect("E074 contract parses");
    assert_eq!(
        jstr(&e074, &["effects", "0", "steps", "0", "params", "action"]),
        "place_fences_on_card"
    );
    assert_eq!(
        ju64(&e074, &["effects", "0", "steps", "0", "params", "amount"]),
        5
    );
    assert_eq!(
        jpath(&e074, &["effects", "0", "steps", "0", "params", "up_to"]),
        &json!(true)
    );
    assert_eq!(
        jstr(&e074, &["effects", "0", "steps", "0", "params", "source"]),
        "supply"
    );
    assert_eq!(
        jstr(&e074, &["effects", "1", "steps", "0", "params", "action"]),
        "free_fences_from_this_card"
    );
    assert_eq!(
        jstr(&e074, &["effects", "1", "steps", "0", "params", "while"]),
        "fences_remain_on_card"
    );
    assert_eq!(
        jstr(&e074, &["effects", "1", "steps", "0", "params", "scope"]),
        "fence_construction"
    );
    let e074_cases: Vec<&str> = e074_contract["cases"]
        .as_array()
        .expect("E074 cases")
        .iter()
        .map(|c| c["id"].as_str().expect("case id"))
        .collect();
    for id in e074["review"]["test_case_ids"]
        .as_array()
        .expect("E074 ids")
    {
        let id = id.as_str().expect("id string");
        assert!(
            e074_cases.contains(&id),
            "E074 spec case {id} missing from contract"
        );
    }

    // A008: both prerequisite predicates of the integrated checklist.
    let a008: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/data/bga-card-specs/A008.json"))
            .expect("A008 spec readable"),
    )
    .expect("A008 spec parses");
    let prereqs = a008["play"]["prerequisites"]
        .as_array()
        .expect("A008 prereqs");
    let has = |predicate: &str| {
        prereqs
            .iter()
            .any(|p| p["predicate"] == json!(predicate) && p["params"]["n"] == json!(2))
    };
    assert!(has("occupation_count"), "A008 needs occupation_count n:2");
    assert!(has("improvement_count"), "A008 needs improvement_count n:2");
}

/// The A034 card definition pins the checklist vocabulary exactly: cost 1
/// wood, 0 printed points, Prerequisite(MinimumOccupations(2)) and the
/// AfterFenceBuildExchange(1 wood + 1 fence -> 2 food + 1 point), played onto
/// the played area.
#[test]
fn a034_definition_pins_cost_prerequisite_and_exchange() {
    let set = card_set_for_game(2, true);
    let card = set.definition("A034").expect("A034 in the pool");
    assert!(matches!(card.kind, CardKind::MinorImprovement));
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.effects.len(), 2);
    assert!(matches!(
        &card.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2)
        }
    ));
    assert!(matches!(
        card.effects[1],
        CardEffect::AfterFenceBuildExchange {
            wood_amount: 1,
            fence_amount: 1,
            food_amount: 2,
            points: 1
        }
    ));
    assert!(matches!(card.post_play, PostPlayDestination::PlayedArea));
}

// ---------------------------------------------------------------------------
// Engine contract: the offer gate (public API)
// ---------------------------------------------------------------------------

/// A fence-building action by the A034 owner requires the exchange decision:
/// the one-shot apply rejects it (interrupt not representable) and rolls the
/// whole action back; a non-fence action never offers anything.
#[test]
fn a034_offer_gate_requires_a_fence_build() {
    let mut game = a034_game();
    drive_to_a034_ready(&mut game);

    // No fence build -> no offer is asserted inside the drive (the round-4
    // Forest runs with A034 already played and nothing is offered).

    // The fence build carries the exchange offer: the one-shot apply must
    // refuse (headless contract) and leave the game untouched.
    let wood_before = game.public.players[0].supply.wood;
    let err = game
        .apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14]],
            },
        })
        .expect_err("the affordable A034 owner must be offered the exchange");
    assert!(
        err.contains("pending decision") || err.contains("interrupt"),
        "the refusal must name the pause, got: {err}"
    );
    assert_eq!(
        game.public.players[0].fences.len(),
        0,
        "the refusal rolls the whole action back"
    );
    assert_eq!(
        game.public.players[0].supply.wood, wood_before,
        "no wood moved on the rolled-back action"
    );
    assert!(!game.has_pending(), "nothing is committed on the refusal");

    // Control: the same Fencing action WITHOUT A034 completes (so the Err
    // above is the exchange offer, not Fencing being unplayable).
    let mut control = control_game_without_a034();
    control
        .apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14]],
            },
        })
        .expect("without A034 the same fence build completes");
    assert_eq!(control.public.players[0].fences.len(), 4);
    assert!(!control.has_pending());
}

/// wood = 0 at the exchange moment: the unpayable cost is indistinguishable
/// from a decline — the fence build still completes, nothing is paid or
/// gained, and no offer is committed.
#[test]
fn a034_not_offered_when_exchange_unpayable() {
    let mut game = a034_game();
    drive_to_a034_ready(&mut game);
    // Exactly the fencing wood: after 4 segments the exchange wood is gone.
    game.public.players[0].supply.wood = 4;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
        },
    })
    .expect("4 wood buys exactly the 4-segment pasture");
    let p = &game.public.players[0];
    assert_eq!(p.fences.len(), 4, "the build itself resolved");
    assert_eq!(p.supply.wood, 0, "the build consumed the wood");
    assert_eq!(p.supply.food, food_before, "no exchange food");
    assert_eq!(p.bonus_points, 0, "no exchange points");
    assert_eq!(p.fences_paid, 0, "no material paid");
    assert!(!game.has_pending(), "unpayable cost = no offer");
}

/// built + paid = 15: no segment is left, the build is rejected by the shared
/// budget and no exchange offer can arise (pay_fence_material would Err).
#[test]
fn a034_not_offered_when_budget_exhausted() {
    let mut game = a034_game();
    drive_to_a034_ready(&mut game);
    game.public.players[0].fences_paid = 15;
    assert_eq!(game.public.players[0].fence_materials_remaining(), 0);
    let action = Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
        },
    };
    game.validate_action(&action)
        .expect_err("no segment left to build");
    game.apply(action)
        .expect_err("the build is rejected by the shared budget");
    assert!(!game.has_pending(), "no offer on an exhausted budget");
    assert_eq!(game.public.players[0].fences.len(), 0);
    assert_eq!(game.public.players[0].fences_paid, 15, "nothing changed");
}

// ---------------------------------------------------------------------------
// Engine contract: resolution semantics (public API)
// ---------------------------------------------------------------------------

/// A confirmed decision pays 1 wood AND 1 unbuilt fence material and gains 2
/// food + 1 bonus point in ONE resolution; a declined decision changes
/// nothing. Both resolve on the save/load round trip, so the ledger also
/// survives serialization (checklist: リプレイ/serde往復で fences_paid 保持).
#[test]
fn a034_exchange_resolution_is_atomic_and_a_decline_pays_nothing() {
    fn banked_wood_game(seed: u64) -> (Game, usize, u32, u32) {
        let mut game = Game::new(Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        });
        let seat = game.public.active_player;
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest gathers wood");
        let wood = game.public.players[seat].supply.wood;
        assert!(wood >= 1, "Forest banks wood, got {wood}");
        let food = game.public.players[seat].supply.food;
        (game, seat, wood, food)
    }

    // Confirmed: atomic payment + gain.
    let (mut game, seat, wood_before, food_before) = banked_wood_game(9);
    game.pending = Some(a034_exchange_decision(seat, &game.state_hash()));
    let saved = game.save_json().expect("save must succeed");
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    assert!(
        restored.has_pending(),
        "the decision survives the round trip"
    );
    restored
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "confirmed": true }),
        })
        .expect("the confirmed decision resolves");
    assert!(!restored.has_pending(), "the decision is consumed");
    let p = &restored.public.players[seat];
    assert_eq!(p.supply.wood, wood_before - 1, "1 wood paid");
    assert_eq!(p.supply.food, food_before + 2, "2 food received");
    assert_eq!(p.bonus_points, 1, "1 bonus point");
    assert_eq!(p.fences_paid, 1, "1 unbuilt fence material on the ledger");
    assert_eq!(p.fence_budget_used(), 1, "built 0 + paid 1");
    assert_eq!(p.fence_materials_remaining(), 14, "the cap drops to 14");
    restored.validate().expect("the game stays valid");

    // Declined: nothing is paid or gained (A034-declined contract).
    let (mut game, seat, wood_before, food_before) = banked_wood_game(11);
    game.pending = Some(a034_exchange_decision(seat, &game.state_hash()));
    let saved = game.save_json().expect("save must succeed");
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    restored
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "confirmed": false }),
        })
        .expect("the declined decision resolves");
    let p = &restored.public.players[seat];
    assert_eq!(p.supply.wood, wood_before, "a decline pays nothing");
    assert_eq!(p.supply.food, food_before, "a decline gains nothing");
    assert_eq!(p.bonus_points, 0, "a decline scores nothing");
    assert_eq!(p.fences_paid, 0, "a decline books no material");
    restored.validate().expect("the game stays valid");
}

/// The single payment gate: pay_fence_material books unbuilt materials only,
/// never touches the built fence set, and hits the budget boundary at 15
/// (built + paid = 15 -> Err; 建設済+支払済=15 で建設も支払いも不可).
#[test]
fn a034_pay_fence_material_is_the_single_payment_gate() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 5,
        additional_action_space_enabled: false,
    });
    for paid in 1..=15u32 {
        game.public.players[0]
            .pay_fence_material(1)
            .expect("inside the 15-segment budget");
        let p = &game.public.players[0];
        assert_eq!(p.fences_paid, paid);
        assert_eq!(p.fence_budget_used(), paid as usize);
        assert_eq!(p.fence_materials_remaining(), 15 - paid);
    }
    let err = game.public.players[0]
        .pay_fence_material(1)
        .expect_err("built 0 + paid 15 exhausts the budget");
    let p = &game.public.players[0];
    assert_eq!(p.fences_paid, 15, "the rejected payment books nothing");
    assert_eq!(p.fence_materials_remaining(), 0);
    assert!(p.fences.is_empty(), "payment never touches the built set");
    assert!(!err.is_empty());
}

/// Serde round trip: a booked payment survives save/load with the state hash
/// intact (the round trip reproduces the state byte-identically; whether
/// `fences_paid` feeds the hash itself is a Phase 3 decision, not pinned).
#[test]
fn a034_ledger_survives_save_load_round_trip() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    });
    game.public.players[0].fences_paid = 3;
    let hash_before = game.state_hash();
    let saved = game.save_json().expect("save must succeed");
    let restored = Game::load_json(&saved).expect("load must succeed");
    let p = &restored.public.players[0];
    assert_eq!(p.fences_paid, 3, "the ledger survives the round trip");
    assert_eq!(p.fence_budget_used(), 3);
    assert_eq!(p.fence_materials_remaining(), 12);
    assert_eq!(
        restored.state_hash(),
        hash_before,
        "the same state round-trips byte-identically"
    );
}

/// frequency every_use: every fence-building action carries its own offer —
/// even after a rolled-back offer, the next Fencing action offers again (the
/// offer is not once per game; one action with several segments offers exactly
/// one exchange). The full resolve-and-repeat cycle stays pinned by the
/// in-crate e2e test.
#[test]
fn a034_every_use_offers_per_fence_building_action() {
    let mut game = a034_game();
    drive_to_a034_ready(&mut game);
    let wood_before = game.public.players[0].supply.wood;
    let fencing = Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
        },
    };
    let first = game.apply(fencing.clone()).expect_err("first offer");
    assert!(first.contains("pending decision") || first.contains("interrupt"));
    // The refusal rolled the action back: the space is unused, the state is
    // pre-action, and the next fence-building action offers again.
    assert_eq!(game.public.players[0].supply.wood, wood_before);
    let second = game.apply(fencing).expect_err("second offer");
    assert!(second.contains("pending decision") || second.contains("interrupt"));
    assert_eq!(game.public.players[0].supply.wood, wood_before);
    assert!(!game.has_pending(), "the one-shot API commits nothing");
}
