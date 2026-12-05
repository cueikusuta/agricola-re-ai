//! Contract tests for the worker-placement foundation batch (Kanban task
//! t_5dbfd79f, 23 cards): A022 電報, A028 森の学校, A092 養父母, A094 怠惰な種まき,
//! B022 旅行靴, B024 投げ縄, B094 家畜警護, B129 隣り合わせた人, C042 激しい空腹,
//! C125 夜間労働者, C129 二人目の配偶者, D022 労働許可証, D024 兄弟愛, D053 茶屋,
//! D134 牡蠣食べ, D151 スピンドクター, E021 羊皮の絨毯, E022 ゲストルーム,
//! E062 発酵生地, E093 牽引役, E125 遅れてきた旅人, E129 模倣者, E150 石打ち.
//!
//! Compose Phase 2 (contract-test-first commit): this file pins the integrated
//! contract checklist against the committed verification files
//! (data/bga-card-tests/{ID}.json authored in this commit; data/bga-card-specs
//! stays the authoritative record) plus the engine-level placement invariants
//! that already hold today (the A025/A026/B151 occupancy-sharing family and
//! the round-start/quota reset contract). The 23 per-card effects are NOT
//! implemented yet: Phase 3 adds the CardEffect variants at the enum tail,
//! resolves the needs_resolution specs, and must keep every assertion here
//! green.
//!
//! Phase 3 additionally owes (recorded in the contract JSONs, verified then):
//! - occupancy ledger generalization: `space_occupants` becomes
//!   `BTreeMap<Space, Vec<usize>>` (placement order) while `used` stays a
//!   one-use-per-round `BTreeSet`; `Game::validate` /
//!   `validate_search_public` keep the placements-consistency check and the
//!   A025/A026 1..=2 precedent intact (occupancy-IGNORE placements from the
//!   six passive cards must not corrupt either ledger);
//! - temporary workers (A022/B022/D022/E022/E093/E125): a stock-derived
//!   worker placeable only inside the granted round, returned to stock at
//!   homecoming (B022: removed from the game instead), never counted in
//!   family size, feeding, the family cap of 5, or the next round's
//!   work_quota — and the grant must adjust the placement ledger
//!   (workers_placed/work_quota) consistently so the round still ends with
//!   workers_placed == work_quota;
//! - turn-order exceptions (C125 preemptive placement before the start
//!   player, E125 after-all-placed extra placement, D053/D134/E062
//!   skip-then-delayed placement) and in-turn consecutive placements
//!   (A094/B024/B094/C042/D024/D151) expressed as additional placement
//!   rights that never break `next_worker_or_round`, the event budget, the
//!   card_uses limits, or the ChooseTriggerOrder pause/resume contract
//!   (Issues #268/#270);
//! - spec resolution for the 18 needs_resolution cards (printed text + BGA
//!   primary sources), review-status promotion, and unresolved records kept
//!   fail-closed where the sources stay silent (D022 >14 clamp, E021 base
//!   cost, E125 all-placed scope, E150 space enumeration).

use agricola_re_ai::cards::{card_set_for_game, update_card_points_on_play, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space};
use serde_json::Value;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// The integrated contract checklist per card (compose Phase 2): the allowed
/// unified trigger sites, per-case frequency and round-gate vocabulary, the
/// condition scope, and the optional/decision-owner class. The player-count
/// gate is derived from the spec's `bga.eligibility` at test time (first
/// eligible count; unknown-only stays fail-closed at 4 per the 148-168 rule).
struct CardContract {
    id: &'static str,
    triggers: &'static [&'static str],
    frequencies: &'static [&'static str],
    round_gates: &'static [&'static str],
    owner_scopes: &'static [&'static str],
    optional: bool,
    decision_owner: &'static str,
    required_cases: &'static [&'static str],
}

const CONTRACTS: &[CardContract] = &[
    CardContract {
        id: "A022",
        triggers: &["card_played", "round_start"],
        frequencies: &["once_per_play", "every_round"],
        round_gates: &["always", "marked_round_only"],
        owner_scopes: &["owner_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "A022-normal",
            "A022-round",
            "A022-boundary-round-14",
            "A022-temporary-worker-lifecycle",
            "A022-round-end-accounting",
        ],
    },
    CardContract {
        id: "A028",
        triggers: &["passive"],
        frequencies: &["always"],
        round_gates: &["always"],
        owner_scopes: &["other_players_only", "owner_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "A028-normal",
            "A028-substitute",
            "A028-self-occupied-not-allowed",
            "A028-substitute-scope-occupation-only",
        ],
    },
    CardContract {
        id: "A092",
        triggers: &["family_growth"],
        frequencies: &["per_growth"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "A092-normal",
            "A092-not-triggered",
            "A092-boundary",
            "A092-timing-contract-pending",
            "A092-feeding-unchanged",
            "A092-decline",
            "A092-per-growth",
        ],
    },
    CardContract {
        id: "A094",
        triggers: &["sow_declined"],
        frequencies: &["per_use"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "A094-normal",
            "A094-not-triggered",
            "A094-boundary",
            "A094-card-granted-sow",
            "A094-deadlock-progress",
        ],
    },
    CardContract {
        id: "B022",
        triggers: &["card_played", "homecoming"],
        frequencies: &["once_per_play"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "B022-eligible",
            "B022-not-eligible",
            "B022-grant-not-a-newborn",
            "B022-temporary-worker-removal",
        ],
    },
    CardContract {
        id: "B024",
        triggers: &["card_played"],
        frequencies: &["once_per_play"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "B024-valid-placement",
            "B024-invalid-placement",
            "B024-both-markets",
            "B024-consecutive-turn",
            "B024-max-two",
            "B024-turn-progress",
        ],
    },
    CardContract {
        id: "B094",
        triggers: &["after_worker_space"],
        frequencies: &["per_use"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "B094-build-fences-wood-and-extra-worker",
            "B094-wood-before-fence-cost",
            "B094-extra-placement-deadlock",
            "B094-other-spaces-no-effect",
        ],
    },
    CardContract {
        id: "B129",
        triggers: &["passive"],
        frequencies: &["always"],
        round_gates: &["always"],
        owner_scopes: &["neighbor_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "B129-timing-pending",
            "B129-neighbor-occupied-allowed",
            "B129-opposite-occupied-not-allowed",
            "B129-self-occupied-not-allowed",
            "B129-three-player-all-neighbors",
            "B129-seat-order-fixed",
        ],
    },
    CardContract {
        id: "C042",
        triggers: &["after_worker_space"],
        frequencies: &["per_use"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "C042-vegetable-seeds-bonus",
            "C042-legal-play",
            "C042-decline-both",
            "C042-gain-matches-placement-type",
            "C042-deadlock-progress",
            "C042-other-seeds-no-trigger",
        ],
    },
    CardContract {
        id: "C125",
        triggers: &["work_phase_start"],
        frequencies: &["per_phase"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "C125-normal",
            "C125-wood-accumulation",
            "C125-clay-accumulation",
            "C125-reed-not-building-material",
            "C125-stone-quarry",
            "C125-material-in-supply-not-allowed",
            "C125-empty-accumulation-not-allowed",
            "C125-once-per-phase",
            "C125-preemptive-turn-integrity",
        ],
    },
    CardContract {
        id: "C129",
        triggers: &["card_played", "passive"],
        frequencies: &["once_per_play", "always"],
        round_gates: &["always", "rounds_12_13"],
        owner_scopes: &["owner_only", "other_players_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "C129-normal",
            "C129-urgent-child-wish",
            "C129-insufficient-food",
            "C129-family-cap-5",
            "C129-self-occupied-not-allowed",
            "C129-round-gate-11",
        ],
    },
    CardContract {
        id: "D022",
        triggers: &["card_played"],
        frequencies: &["once_per_play"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "D022-normal",
            "D022-target-exceeds-14",
            "D022-temporary-worker-lifecycle",
            "D022-zero-materials-current-round",
        ],
    },
    CardContract {
        id: "D024",
        triggers: &["own_turn_work_phase"],
        frequencies: &["per_phase"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "D024-four-people",
            "D024-not-four-people",
            "D024-same-space-two",
            "D024-condition-reevaluated",
            "D024-turn-progress",
            "D024-family-five-no-pairing",
        ],
    },
    CardContract {
        id: "D053",
        triggers: &["own_turn_work_phase"],
        frequencies: &["once_per_round"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "D053-cost-prereq",
            "D053-skip-second-placement",
            "D053-delayed-placement-completes",
            "D053-once-per-round",
            "D053-first-placement-not-skippable",
        ],
    },
    CardContract {
        id: "D134",
        triggers: &["after_worker_space", "own_turn_work_phase"],
        frequencies: &["per_use"],
        round_gates: &["always"],
        owner_scopes: &["any_player_use"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "D134-opponent-uses-fishing-gain-point",
            "D134-skip-next-placement",
            "D134-multiple-fishing-combo",
            "D134-opponent-fishing-vp-and-skip",
            "D134-self-fishing-triggers",
            "D134-debt-skip-next-own-placement",
            "D134-debts-accumulate",
            "D134-zero-unplaced-no-crash",
            "D134-debt-expires-at-round-end",
            "D134-deferred-placement-completes",
        ],
    },
    CardContract {
        id: "D151",
        triggers: &["after_worker_space"],
        frequencies: &["per_use"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "D151-small-theater-place-on-occupied",
            "D151-small-theater-place-on-free",
            "D151-small-theater-decline",
            "D151-other-action-no-effect",
            "D151-per-use-frequency",
            "D151-second-use-grants-again",
            "D151-deadlock-progress",
        ],
    },
    CardContract {
        id: "E021",
        triggers: &["passive"],
        frequencies: &["always"],
        round_gates: &["always"],
        owner_scopes: &["other_players_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "E021-occupied",
            "E021-other-space",
            "E021-self-occupied-not-allowed",
            "E021-all-wish-spaces-covered",
            "E021-cost-unresolved",
        ],
    },
    CardContract {
        id: "E022",
        triggers: &["card_played", "own_turn_work_phase"],
        frequencies: &["once_per_play", "once_per_round"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E022-normal",
            "E022-use",
            "E022-empty",
            "E022-timing-contract-pending",
            "E022-once-per-round",
            "E022-delayed-placement-completes",
            "E022-food-on-card-ledger",
        ],
    },
    CardContract {
        id: "E062",
        triggers: &["own_turn_work_phase"],
        frequencies: &["once_per_round"],
        round_gates: &["always"],
        owner_scopes: &["board_state"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E062-use",
            "E062-not-all",
            "E062-owner-included-in-condition",
            "E062-once-per-round",
            "E062-skip-completes-round",
            "E062-prereq-not-met",
        ],
    },
    CardContract {
        id: "E093",
        triggers: &["first_turn_of_round"],
        frequencies: &["once_per_round"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E093-normal",
            "E093-spaces-available",
            "E093-multiple-rounds",
            "E093-not-first-turn",
            "E093-quota-accounting",
            "E093-condition-timing",
        ],
    },
    CardContract {
        id: "E125",
        triggers: &["card_played", "after_all_placed"],
        frequencies: &["once_per_play", "once_per_round"],
        round_gates: &["always"],
        owner_scopes: &["owner_only"],
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E125-normal",
            "E125-extra-person",
            "E125-resource-choice-set",
            "E125-delayed-placement-order",
            "E125-quota-accounting",
            "E125-all-placed-scope-unresolved",
        ],
    },
    CardContract {
        id: "E129",
        triggers: &["passive"],
        frequencies: &["always"],
        round_gates: &["rounds_1_9"],
        owner_scopes: &["other_players_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "E129-normal",
            "E129-requires-day-laborer-person",
            "E129-round-10-not-allowed",
            "E129-accumulating-not-exempt",
            "E129-self-occupied-not-allowed",
        ],
    },
    CardContract {
        id: "E150",
        triggers: &["passive"],
        frequencies: &["always"],
        round_gates: &["always"],
        owner_scopes: &["other_players_only"],
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "E150-play",
            "E150-occupied-stone-space-allowed",
            "E150-self-occupied-not-allowed",
            "E150-stone-room-discount-only",
            "E150-space-coverage-unresolved",
        ],
    },
];

/// The A025/A026/B151 slice of the 4-player pool whose serialized definitions
/// (and therefore the slice's content hash) must never move, even after
/// Phase 3 appends new CardEffect variants at the enum tail. These three
/// cards are the engine's occupancy-sharing precedent this batch builds on.
const EXISTING_DEFINITIONS_PINNED_HASH: &str =
    "83b0a4ab1f440c700e406ae79dd71fa1b684a4f3148176dbca57585a90a5425d";

fn read_json(relative_path: &str) -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join(relative_path);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

fn contract_cases(id: &str) -> Vec<Value> {
    let doc = read_json(&format!("data/bga-card-tests/{id}.json"));
    assert_eq!(
        doc["card_id"].as_str(),
        Some(id),
        "{id}: contract file card_id mismatch"
    );
    doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{id}: cases must be an array"))
        .clone()
}

/// Pre-existing case ids (authored before this compose batch). They predate
/// the integrated checklist metadata and are exempt from the per-case
/// invariants check; Phase 3 may retrofit the metadata onto them but must
/// never rename or drop them (add-only contract).
const LEGACY_CASES: &[&str] = &[
    "A022-normal",
    "A022-round",
    "A028-normal",
    "A028-substitute",
    "A092-normal",
    "A092-not-triggered",
    "A092-boundary",
    "A092-timing-contract-pending",
    "A094-normal",
    "A094-not-triggered",
    "A094-boundary",
    "A094-card-granted-sow",
    "B022-eligible",
    "B022-not-eligible",
    "B024-valid-placement",
    "B024-invalid-placement",
    "B094-build-fences-wood-and-extra-worker",
    "B129-timing-pending",
    "C042-vegetable-seeds-bonus",
    "C042-legal-play",
    "C125-normal",
    "C125-wood-accumulation",
    "C125-clay-accumulation",
    "C129-normal",
    "C129-urgent-child-wish",
    "D022-normal",
    "D024-four-people",
    "D024-not-four-people",
    "D053-cost-prereq",
    "D134-opponent-uses-fishing-gain-point",
    "D134-skip-next-placement",
    "D134-multiple-fishing-combo",
    "D151-small-theater-place-on-occupied",
    "D151-small-theater-place-on-free",
    "D151-small-theater-decline",
    "D151-other-action-no-effect",
    "E021-occupied",
    "E021-other-space",
    "E022-normal",
    "E022-use",
    "E022-empty",
    "E062-use",
    "E062-not-all",
    "E093-normal",
    "E093-spaces-available",
    "E093-multiple-rounds",
    "E125-normal",
    "E125-extra-person",
    "E129-normal",
    "E150-play",
];

/// Player-count eligibility derived from the spec's `bga.eligibility`: the
/// first count marked "yes"; a fully unknown record stays fail-closed at 4
/// (148-168 rule, AGENTS.md / spec gate convention).
fn spec_min_players(spec: &Value) -> u64 {
    let eligibility = &spec["bga"]["eligibility"];
    let any_yes = ["2", "3", "4"]
        .iter()
        .any(|k| eligibility[*k].as_str() == Some("yes"));
    if !any_yes {
        return 4;
    }
    ["2", "3", "4"]
        .iter()
        .find(|k| eligibility[*k].as_str() == Some("yes"))
        .and_then(|k| k.parse::<u64>().ok())
        .expect("player count key")
}

/// Every contract case (except legal-play cases, which are not effect
/// firings) must name the unified trigger site, a frequency from the card's
/// vocabulary, the card's round gate, the eligibility-derived player gate,
/// the condition scope, and the optional/decision-owner class of the
/// integrated checklist.
#[test]
fn every_contract_case_carries_the_integrated_invariants() {
    for contract in CONTRACTS {
        let cases = contract_cases(contract.id);
        let by_id: BTreeMap<&str, &Value> = cases
            .iter()
            .map(|case| (case["id"].as_str().expect("case id"), case))
            .collect();
        for &required in contract.required_cases {
            let case = by_id
                .get(required)
                .unwrap_or_else(|| panic!("{}: required case {required} missing", contract.id));
            if case["scope"].as_str() == Some("legal_play") {
                continue;
            }
            let case_id = case["id"].as_str().expect("case id");
            if LEGACY_CASES.contains(&case_id) {
                continue;
            }
            let setup = &case["setup"];
            let trigger = setup["trigger"]
                .as_str()
                .unwrap_or_else(|| panic!("{case_id}: setup.trigger (unified site) missing"));
            assert!(
                contract.triggers.contains(&trigger),
                "{case_id}: trigger {trigger:?} outside the card's unified sites {:?}",
                contract.triggers
            );
            let frequency = setup["frequency"]
                .as_str()
                .unwrap_or_else(|| panic!("{case_id}: setup.frequency missing"));
            assert!(
                contract.frequencies.contains(&frequency),
                "{case_id}: frequency {frequency:?} outside {:?}",
                contract.frequencies
            );
            let round_gate = setup["round_gate"]
                .as_str()
                .unwrap_or_else(|| panic!("{case_id}: setup.round_gate missing"));
            assert!(
                contract.round_gates.contains(&round_gate),
                "{case_id}: round gate {round_gate:?} outside {:?}",
                contract.round_gates
            );
            let expected_min = spec_min_players(&read_json(&format!(
                "data/bga-card-specs/{}.json",
                contract.id
            )));
            assert_eq!(
                setup["min_players"].as_u64(),
                Some(expected_min),
                "{case_id}: player-count gate must follow the spec eligibility"
            );
            let owner_scope = setup["owner_scope"]
                .as_str()
                .unwrap_or_else(|| panic!("{case_id}: setup.owner_scope missing"));
            assert!(
                contract.owner_scopes.contains(&owner_scope),
                "{case_id}: owner scope {owner_scope:?} outside {:?}",
                contract.owner_scopes
            );
            let expected = &case["expected"];
            assert_eq!(
                expected["optional"].as_bool(),
                Some(contract.optional),
                "{case_id}: optional class mismatch"
            );
            assert_eq!(
                expected["decision_owner"].as_str(),
                Some(contract.decision_owner),
                "{case_id}: decision owner mismatch"
            );
        }
    }
}

/// The contract files must cover every case id the integrated checklist
/// requires (data/bga-card-tests is the machine-readable checklist).
#[test]
fn contract_files_cover_the_integrated_checklist() {
    for contract in CONTRACTS {
        let cases = contract_cases(contract.id);
        let ids: BTreeSet<&str> = cases
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        for &required in contract.required_cases {
            assert!(
                ids.contains(required),
                "{}: required contract case {required} missing",
                contract.id
            );
        }
    }
}

/// Mirror of scripts/validate_bga_card_specs.py's subset rule: every
/// spec-referenced test case id must exist in the contract file. Adding
/// cases (this commit) never breaks it; Phase 3's spec updates keep it.
#[test]
fn specs_reference_only_present_contract_cases() {
    for contract in CONTRACTS {
        let spec = read_json(&format!("data/bga-card-specs/{}.json", contract.id));
        let cases = contract_cases(contract.id);
        let ids: BTreeSet<&str> = cases
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        let referenced = spec["review"]["test_case_ids"]
            .as_array()
            .unwrap_or_else(|| panic!("{}: spec review.test_case_ids missing", contract.id));
        for case_id in referenced {
            let case_id = case_id.as_str().expect("string case id");
            assert!(
                ids.contains(case_id),
                "{}: spec references missing contract case {case_id}",
                contract.id
            );
        }
    }
}

/// Fail-closed review state, derived from the committed specs themselves:
/// every `needs_resolution` card keeps a non-empty `review.unresolved_fields`
/// record and every `bga_checked` card keeps an empty one. Phase 3 resolves
/// the specs (effects text + review promotion from the printed text + BGA
/// primary sources) and must move both sides together — a promoted card with
/// lingering unresolved fields, or an unresolved card that silently lost its
/// record, fails here.
#[test]
fn unresolved_cards_stay_fail_closed_and_checked_cards_stay_clean() {
    for contract in CONTRACTS {
        let spec = read_json(&format!("data/bga-card-specs/{}.json", contract.id));
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .unwrap_or_else(|| panic!("{}: review.unresolved_fields missing", contract.id));
        let status = spec["review"]["status"].as_str().expect("review status");
        match status {
            "needs_resolution" => assert!(
                !unresolved.is_empty(),
                "{}: needs_resolution card must keep unresolved_fields non-empty",
                contract.id
            ),
            "bga_checked" => assert!(
                unresolved.is_empty(),
                "{}: bga_checked card must keep unresolved_fields empty",
                contract.id
            ),
            other => panic!("{}: unexpected review status {other:?}", contract.id),
        }
    }
}

/// A real card instance move into `player`'s played area (hand or `undealt` →
/// played), keeping the one-zone-per-card invariant the committed apply path
/// validates (tests/ch07 pattern / b_ch01 pattern).
fn move_card_to_played_area(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

/// Build a 4-player experimental-pool game (contains B151 behind its
/// MinimumPlayers(4) guard).
fn game_4p(seed: u64) -> Game {
    Game::with_cards(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(4, true),
    )
    .expect("experimental-pool game setup")
}

/// Apply one worker placement for the CURRENT active player.
fn place(game: &mut Game, space: Space) {
    let actor = game.public.active_player;
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|error| {
        panic!(
            "placement {space:?} by {actor}: {error}; start={} placed={:?} occupants={:?} owner={:?}",
            game.public.start_player,
            game.public.workers_placed,
            game.public.space_occupants,
            game.public.space_occupant_owner
        )
    });
}

/// B151 小百姓 is the engine's occupancy-IGNORE precedent: while the owner
/// lives in a 2-room wooden house every action space except the Meeting Place
/// counts as unoccupied for them. This drives a full round where the second
/// player shares the Day Laborer through B151, and pins the placement ledger
/// invariants the new batch must preserve: `space_occupants` counts both
/// workers on the shared space, `used` keeps one entry, `workers_placed ==
/// work_quota` at the round end, and the round-start reset clears every
/// occupancy ledger.
#[test]
fn b151_share_keeps_the_placement_ledger_consistent_across_the_round() {
    let mut game = game_4p(42);
    // Seats are expressed RELATIVE to the round's start player (the deal is
    // seed-random): seat(k) is the k-th player in turn order.
    let start = game.public.start_player;
    let seat = |k: usize| (start + k) % 4;
    let placed_by_seat = |game: &Game| -> Vec<u8> {
        (0..4)
            .map(|k| game.public.workers_placed[seat(k)])
            .collect()
    };
    let quota_by_seat =
        |game: &Game| -> Vec<u8> { (0..4).map(|k| game.public.work_quota[seat(k)]).collect() };
    move_card_to_played_area(&mut game, seat(1), "B151");
    game.validate().expect("setup validates");

    // Seat 0 uses the Day Laborer; seat 1 (B151) enters the same used space.
    place(&mut game, Space::DayLaborer);
    assert_eq!(
        game.public.active_player,
        seat(1),
        "seat order after seat 0"
    );
    place(&mut game, Space::DayLaborer);
    assert_eq!(
        game.public.space_occupants.get(&Space::DayLaborer),
        Some(&2),
        "both workers live on the shared space"
    );
    assert_eq!(
        game.public.space_occupant_owner.get(&Space::DayLaborer),
        Some(&seat(0)),
        "the first-occupant identity records seat 0"
    );
    assert_eq!(game.public.used.len(), 1, "used keeps one entry per space");
    assert_eq!(placed_by_seat(&game), vec![1, 1, 0, 0]);
    game.validate().expect("shared occupancy validates");

    // Seat 2 has no passive: the used Day Laborer is illegal for them.
    assert_eq!(
        game.public.active_player,
        seat(2),
        "seat order after seat 1"
    );
    assert!(
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_err(),
        "a player without an occupancy exemption cannot re-enter a used space"
    );

    // Complete the round (quota 2 per player): seats 2,3,0,1,2 and finally 3.
    place(&mut game, Space::Fishing);
    place(&mut game, Space::Forest);
    place(&mut game, Space::ClayPit);
    place(&mut game, Space::ReedBank);
    place(&mut game, Space::GrainSeeds);
    assert_eq!(
        placed_by_seat(&game),
        vec![2, 2, 2, 1],
        "only seat 3's second placement remains"
    );
    assert_eq!(quota_by_seat(&game), vec![2, 2, 2, 2]);
    place(&mut game, Space::Copse);

    // The last placement filled the quota: the engine advanced to round 2 and
    // reset every per-round ledger.
    assert_eq!(game.public.round, 2, "round must advance automatically");
    assert_eq!(placed_by_seat(&game), vec![0, 0, 0, 0]);
    assert_eq!(
        quota_by_seat(&game),
        vec![2, 2, 2, 2],
        "quota recomputed from family at round start"
    );
    assert!(
        game.public.space_occupants.is_empty(),
        "occupancy counts reset at round start"
    );
    assert!(
        game.public.space_occupant_owner.is_empty(),
        "first-occupant identities reset at round start"
    );
    assert!(game.public.used.is_empty());
    assert!(game.public.card_uses.is_empty());
    game.validate().expect("post-round state validates");
}

/// A026 (Sleeping Corner) is the OTHER-PLAYER-ONLY occupancy
/// precedent the six new passive cards must follow, and family growth is the
/// precedent for "grants never move this round's quota": P0 grows the family
/// mid-round via the Wish for Children space, the round's quota stays at the
/// round-start family size, P1 (A026) shares the space afterwards, and P0 can
/// never re-enter the space their own worker occupies.
#[test]
fn a026_shares_only_another_players_wish_space_and_growth_leaves_quota_untouched() {
    let mut game = game_4p(7);
    let start = game.public.start_player;
    let seat = |k: usize| (start + k) % 4;
    let placed_by_seat = |game: &Game| -> Vec<u8> {
        (0..4)
            .map(|k| game.public.workers_placed[seat(k)])
            .collect()
    };
    let quota_by_seat =
        |game: &Game| -> Vec<u8> { (0..4).map(|k| game.public.work_quota[seat(k)]).collect() };
    move_card_to_played_area(&mut game, seat(1), "A026");
    game.public.players[seat(1)].has_sleeping_corner = true;
    // Both seats need one room more than the family to grow with room (the
    // sharer also grows through the shared space).
    game.public.players[seat(0)].extra_housing = 1;
    game.public.players[seat(1)].extra_housing = 1;
    // Reveal the Wish for Children round card (the engine's own A026 unit
    // test pattern): revealed.len() must equal the round, revealed + hidden
    // must stay 14.
    game.hidden_round_deck
        .retain(|&c| c != RoundCard::FamilyGrowthWithRoom);
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 2;
    game.validate().expect("setup validates");

    // Seat 0 grows the family mid-round.
    place(&mut game, Space::FamilyGrowthWithRoom);
    assert_eq!(game.public.players[seat(0)].family, 3, "family grew");
    assert_eq!(game.public.players[seat(0)].newborns, 1, "newborn recorded");
    assert_eq!(
        game.public.work_quota[seat(0)],
        2,
        "mid-round family growth must NOT raise this round's quota"
    );
    assert_eq!(
        game.public
            .space_occupant_owner
            .get(&Space::FamilyGrowthWithRoom),
        Some(&seat(0))
    );
    assert_eq!(
        game.public.active_player,
        seat(1),
        "seat order after seat 0"
    );

    // Seat 1 (A026) shares the single-occupant Wish for Children space.
    place(&mut game, Space::FamilyGrowthWithRoom);
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom),
        Some(&2),
        "the share reaches exactly two occupants"
    );

    // Seats 2/3 take their turns, then seat 0 must NOT be able to re-enter
    // the space their own worker occupies (base double-use rule; the
    // exemption is other-player-only).
    place(&mut game, Space::Fishing);
    place(&mut game, Space::Forest);
    assert_eq!(game.public.active_player, seat(0), "seat 0's second turn");
    assert!(
        game.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_err(),
        "own-occupied spaces are never exempted"
    );
    place(&mut game, Space::DayLaborer);
    place(&mut game, Space::ClayPit);
    place(&mut game, Space::GrainSeeds);
    assert_eq!(
        placed_by_seat(&game),
        vec![2, 2, 2, 1],
        "only seat 3's second placement remains"
    );
    assert_eq!(quota_by_seat(&game), vec![2, 2, 2, 2]);
    place(&mut game, Space::ReedBank);

    // The round advanced (we revealed the Wish space in round 2, so the
    // round now ends into round 3); the quota reflects the family growth and
    // every per-round ledger reset cleanly.
    assert_eq!(game.public.round, 3);
    assert_eq!(
        quota_by_seat(&game),
        vec![3, 3, 2, 2],
        "next round's quota picks up each mid-round growth exactly once"
    );
    assert_eq!(placed_by_seat(&game), vec![0, 0, 0, 0]);
    assert!(game.public.space_occupants.is_empty());
    assert!(game.public.space_occupant_owner.is_empty());
    assert_eq!(game.public.players[seat(0)].newborns, 0, "newborns reset");
    game.validate().expect("post-round state validates");
}

/// Lane-B principle: appending new CardEffect variants at the enum tail must
/// not change the serialized bytes of existing card definitions. This pin
/// holds the A025/A026/B151 occupancy-precedent slice of the 4-player pool at
/// a fixed content hash; Phase 3 keeps it green without editing the constant.
#[test]
fn existing_occupancy_precedent_definitions_serialize_stably() {
    let pool = card_set_for_game(4, true);
    let definitions: Vec<_> = ["A025", "A026", "B151"]
        .iter()
        .map(|id| {
            pool.definition(id)
                .unwrap_or_else(|| panic!("{id} must stay in the 4-player pool"))
                .clone()
        })
        .collect();
    let slice = CardSet { definitions };
    assert_eq!(
        slice.content_hash(),
        EXISTING_DEFINITIONS_PINNED_HASH,
        "the existing occupancy-sharing family's serialized definitions moved"
    );
}
