//! Contract tests for the ten work-phase-end trigger cards (task t_7b45f356):
//! B140 農場労働者, B158 森林地区管理, D130 日曜大工, D142 じゃがいも植え,
//! E020 鉄のくわ, E023 養蜂場, E026 日時計, E087 改築名人, E143 炭鉱夫,
//! E158 石材保管人.
//!
//! Compose Phase 2 (contract-first commit): this file pins the integrated
//! contract checklist against the committed verification files
//! (data/bga-card-tests/{ID}.json authored in this commit; data/bga-card-specs
//! stays the authoritative record) and the engine-level WorkPhaseEnd
//! invariants that already hold today (the B117/B160 family). The ten
//! per-card effects are NOT implemented yet: Phase 3 adds the CardEffect
//! variants at the enum tail, resolves the needs_resolution specs
//! (B140/D130/D142/E143/E158), and must keep every assertion here green.
//!
//! Phase 3 additionally owes (recorded in the contract JSONs, verified then):
//! - registry definition registration plus positive/negative firing unit
//!   tests in the tests/b_ch01_remaining_effects.rs B117/B160 pattern;
//! - CardSet::content_hash invariance for all pre-existing card definitions
//!   (pinned below for the B054/B117/B160 slice; pool-level m6_verified_pool
//!   and the MCTS sample-game digest gates run in CI per AGENTS.md §18).

use agricola_re_ai::cards::{card_set_for_game, update_card_points_on_play, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, HARVEST_ROUNDS};
use serde_json::Value;
use std::collections::BTreeSet;

/// The integrated contract checklist per card (compose Phase 2): the
/// player-count eligibility, the unified WorkPhaseEnd trigger site, the
/// per-round frequency, the extra round gate, the condition scope, and the
/// optional/decision-owner class (auto-gain vs. additional action).
struct CardContract {
    id: &'static str,
    min_players: u64,
    round_gate: &'static str,
    owner_scope: &'static str,
    optional: bool,
    decision_owner: &'static str,
    required_cases: &'static [&'static str],
}

const CONTRACTS: &[CardContract] = &[
    // Auto-gain: a new good placed on a farmyard space pays food 2 once per
    // work phase; the per-round placement ledger resets at round start.
    CardContract {
        id: "B140",
        min_players: 3,
        round_gate: "always",
        owner_scope: "own_farm_placements",
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "B140-sow",
            "B140-animal-move",
            "B140-none",
            "B140-timing-pending",
            "B140-multiple-placements-once",
            "B140-ledger-reset-next-round",
            "B140-new-livestock",
            "B140-building-materials",
            "B140-play-card-not-a-good",
            "B140-harvest-round7-before-feeding",
        ],
    },
    // Auto-gain: the OWNER used both Forest and Copse (小さな森) this round.
    CardContract {
        id: "B158",
        min_players: 4,
        round_gate: "always",
        owner_scope: "own_use",
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "B158-normal",
            "B158-not-triggered",
            "B158-other-player-used-forest",
            "B158-round7-before-feeding",
        ],
    },
    // Additional action: build rooms without placing a worker unless the
    // owner used Meeting Place this round (printed costs still apply).
    CardContract {
        id: "D130",
        min_players: 3,
        round_gate: "always",
        owner_scope: "own_use",
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "D130-did-not-use-meeting-place-build-room",
            "D130-used-meeting-place-no-effect",
            "D130-archway-interaction",
            "D130-decline-state-unchanged",
            "D130-multi-player-seat-order",
        ],
    },
    // Auto-gain: the owner occupies exactly one of ClayPit/ReedBank while the
    // other space stands unoccupied.
    CardContract {
        id: "D142",
        min_players: 3,
        round_gate: "always",
        owner_scope: "own_occupancy",
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "D142-clay-pit-occupied-reed-free",
            "D142-reed-bank-occupied-clay-free",
            "D142-both-occupied",
            "D142-neither-occupied",
            "D142-other-player-occupies-clay-pit",
            "D142-owner-reed-other-clay",
        ],
    },
    // Additional action: plow 1 field without a worker when the owner's
    // workers stand on BOTH seed spaces.
    CardContract {
        id: "E020",
        min_players: 4,
        round_gate: "always",
        owner_scope: "own_workers",
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E020-normal",
            "E020-partial",
            "E020-other-player-workers-not-counted",
            "E020-no-plow-site-not-offered",
            "E020-decline-state-unchanged",
            "E020-multi-player-seat-order",
        ],
    },
    // Additional action: sow exactly one crop on one field (needs 4+
    // occupations via CardRequirement::MinimumOccupations(4)).
    CardContract {
        id: "E023",
        min_players: 4,
        round_gate: "always",
        owner_scope: "none",
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E023-normal",
            "E023-declined",
            "E023-exactly-one-crop",
            "E023-no-site-not-offered",
            "E023-eligibility-minimum-occupations-4",
            "E023-multi-player-seat-order",
        ],
    },
    // Additional action: sow without a worker, only in rounds 7 and 9.
    CardContract {
        id: "E026",
        min_players: 4,
        round_gate: "rounds_7_9",
        owner_scope: "none",
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E026-round7",
            "E026-round8",
            "E026-round9",
            "E026-sow-before-harvest",
            "E026-decline-state-unchanged",
            "E026-multi-player-seat-order",
        ],
    },
    // Additional action: renovate without a worker in rounds 7 and 9, one
    // chosen material cheaper (new mechanism, stone target excluded).
    CardContract {
        id: "E087",
        min_players: 4,
        round_gate: "rounds_7_9",
        owner_scope: "none",
        optional: true,
        decision_owner: "owner",
        required_cases: &[
            "E087-round7",
            "E087-round9",
            "E087-both",
            "E087-round8-no-fire",
            "E087-stone-house-not-offered",
            "E087-discount-choice-materials",
            "E087-decline-state-unchanged",
            "E087-multi-player-seat-order",
        ],
    },
    // Auto-gain: from round 3 on, ALL clay accumulation spaces (ClayPit +
    // Hollow; 「レンガ」=粘土) empty pay stone 1 + food 1.
    CardContract {
        id: "E143",
        min_players: 4,
        round_gate: "round_at_least_3",
        owner_scope: "board_state",
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "E143-play",
            "E143-round3-all-empty",
            "E143-round2-empty-not-yet",
            "E143-clay-remaining",
            "E143-one-empty-one-occupied",
        ],
    },
    // Auto-gain: one food per stone accumulation space (WesternQuarry /
    // EasternQuarry) holding stone, counted from the board state.
    CardContract {
        id: "E158",
        min_players: 4,
        round_gate: "always",
        owner_scope: "board_state",
        optional: false,
        decision_owner: "none",
        required_cases: &[
            "E158-one-space",
            "E158-two-spaces",
            "E158-none",
            "E158-before-reveal-zero",
            "E158-multi-holder-equal-gain",
        ],
    },
];

/// The B054/B117/B160 slice of the 4-player pool whose serialized definitions
/// (and therefore the slice's content hash) must never move, even after
/// Phase 3 appends new CardEffect variants at the enum tail.
const EXISTING_DEFINITIONS_PINNED_HASH: &str =
    "482702f8fde1c5c58f1d61372f5a86f6fda77a2d74844d103ac4d6ff967d4ebb";

fn read_json(relative_path: &str) -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join(relative_path);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

fn contract_cases(id: &str) -> (Value, Vec<Value>) {
    let doc = read_json(&format!("data/bga-card-tests/{id}.json"));
    assert_eq!(
        doc["card_id"].as_str(),
        Some(id),
        "{id}: contract file card_id mismatch"
    );
    let cases = doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{id}: cases must be an array"))
        .clone();
    (doc, cases)
}

/// A real card instance move into `player`'s played area (hand or `undealt` →
/// played), keeping the one-zone-per-card invariant the committed apply path
/// validates (tests/b_ch01_remaining_effects.rs pattern).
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

/// Build a 4-player experimental-pool game (contains B160 behind its
/// MinimumPlayers(4) guard) and make sure `owner` owns B160.
fn game_with_b160_owner(seed: u64, owner: usize) -> Game {
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(4, true),
    )
    .expect("experimental-pool game setup");
    move_card_to_played_area(&mut game, owner, "B160");
    game
}

/// Apply one worker placement for the CURRENT active player.
fn place(game: &mut Game, space: Space) {
    let actor = game.public.active_player;
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|error| panic!("placement {space:?} by {actor}: {error}"));
}

/// How many of this round's worker placements are still outstanding.
fn placements_left(game: &Game) -> u32 {
    let placed: u32 = game
        .public
        .workers_placed
        .iter()
        .copied()
        .map(u32::from)
        .sum();
    let quota: u32 = game.public.work_quota.iter().copied().map(u32::from).sum();
    quota - placed
}

/// Every contract case (except legal-play cases, which are not WorkPhaseEnd
/// firings) must name the unified trigger site, the per-round frequency, the
/// card's round gate, the player-count eligibility, the condition scope, and
/// the optional/decision-owner class of the integrated checklist.
#[test]
fn every_work_phase_end_case_carries_the_integrated_invariants() {
    for contract in CONTRACTS {
        let (_, cases) = contract_cases(contract.id);
        assert!(
            cases
                .iter()
                .any(|case| case["scope"].as_str() == Some("legal_play"))
                == matches!(contract.id, "E143" | "E023"),
            "{}: only E023/E143 carry a legal_play case in this chapter",
            contract.id
        );
        for case in &cases {
            let scope = case["scope"].as_str().expect("case scope");
            if scope == "legal_play" {
                continue;
            }
            let case_id = case["id"].as_str().expect("case id");
            let setup = &case["setup"];
            assert_eq!(
                setup["trigger"].as_str(),
                Some("work_phase_end"),
                "{case_id}: trigger must name the unified WorkPhaseEnd site"
            );
            assert_eq!(
                setup["frequency"].as_str(),
                Some("per_round"),
                "{case_id}: every card judges once per round"
            );
            assert_eq!(
                setup["round_gate"].as_str(),
                Some(contract.round_gate),
                "{case_id}: round gate mismatch"
            );
            assert_eq!(
                setup["min_players"].as_u64(),
                Some(contract.min_players),
                "{case_id}: player-count eligibility mismatch"
            );
            assert_eq!(
                setup["owner_scope"].as_str(),
                Some(contract.owner_scope),
                "{case_id}: condition scope mismatch"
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
        let (_, cases) = contract_cases(contract.id);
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
        let (_, cases) = contract_cases(contract.id);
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

/// B140's spec records the resolved condition shape today: at least one new
/// good placed on a farmyard space, animal moves excluded. (The spec-side
/// `item_range` upgrade and the review-status promotion remain Phase 3.)
#[test]
fn b140_spec_keeps_the_resolved_farmyard_goods_predicate() {
    let spec = read_json("data/bga-card-specs/B140.json");
    let condition = &spec["effects"][0]["conditions"][0];
    assert_eq!(
        condition["predicate"].as_str(),
        Some("farmyard_goods_placed"),
        "B140: novel farmyard-goods predicate"
    );
    assert_eq!(
        condition["params"]["min"].as_u64(),
        Some(1),
        "B140: at least one new good"
    );
    assert_eq!(
        condition["params"]["exclude"].as_str(),
        Some("animal_moves"),
        "B140: animal moves stay excluded"
    );
    assert_eq!(
        spec["effects"][0]["optional"].as_bool(),
        Some(false),
        "B140: auto-gain, not a may effect"
    );
    assert_eq!(
        spec["effects"][0]["decision_owner"].as_str(),
        Some("none"),
        "B140: no decision owner"
    );
}

/// E023's spec pins the exactly-one-crop additional action behind the
/// 4-occupation prerequisite (expressed via MinimumOccupations(4) in Phase 3).
#[test]
fn e023_spec_carries_the_minimum_occupations_prerequisite() {
    let spec = read_json("data/bga-card-specs/E023.json");
    let prerequisite = &spec["play"]["prerequisites"][0];
    assert_eq!(
        prerequisite["predicate"].as_str(),
        Some("occupation_count"),
        "E023: occupation-count prerequisite"
    );
    assert_eq!(
        prerequisite["params"]["n"].as_u64(),
        Some(4),
        "E023: exactly four occupations"
    );
    let effect = &spec["effects"][0];
    assert_eq!(effect["optional"].as_bool(), Some(true));
    assert_eq!(effect["decision_owner"].as_str(), Some("owner"));
    assert_eq!(
        effect["steps"][0]["params"]["exactly_one_crop"].as_bool(),
        Some(true),
        "E023: exactly one crop per firing"
    );
}

/// Engine-path pin (existing vocabulary): on harvest round 7 the
/// work-phase-end dispatch still sees the round's used spaces and lands its
/// gain BEFORE the harvest/feeding and the round advance. B160 fires only if
/// `public.used` was still populated when `dispatch_work_phase_end` ran —
/// exactly the invariant the new cards' occupancy conditions rely on.
#[test]
fn b160_grain_gain_lands_before_harvest_on_harvest_round_7() {
    assert!(
        HARVEST_ROUNDS.contains(&7),
        "round 7 must be a harvest round for this pin to be meaningful"
    );
    let mut game = game_with_b160_owner(42, 0);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    assert_eq!(game.public.round, 7, "the drive must reach round 7");

    // Plenty of food everywhere, so the default feeding plan never touches
    // the grain the B160 gain pays.
    for player in &mut game.public.players {
        player.supply.food = 10;
    }
    let grain_before = game.public.players[0].supply.grain;

    // Round-7 rotation: Forest/ClayPit/ReedBank get used this round (first
    // three placements), the rest of the quota uses neutral spaces. The
    // placement order pops from the end of the vector.
    let mut rotation = vec![
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::ReedBank,
        Space::ClayPit,
        Space::Forest,
    ];
    rotation.reverse();

    let round = game.public.round;
    while placements_left(&game) > 0 && game.public.round == round {
        let space = rotation
            .pop()
            .expect("enough distinct spaces for the quota");
        place(&mut game, space);
    }

    assert_eq!(
        game.public.round, 8,
        "the last placement must end the work phase and open round 8"
    );
    assert_eq!(
        game.public.players[0].supply.grain,
        grain_before + 1,
        "B160 must pay 1 grain at the work-phase end of harvest round 7, \
         before the harvest and the used-set clear"
    );
    assert!(game.pending.is_none(), "unconditional gains never pause");
    game.validate()
        .expect("engine invariants survive the harvest-round dispatch");
}

/// Lane-B principle: appending new CardEffect variants at the enum tail must
/// not change the serialized bytes of existing card definitions. This pin
/// holds the B054/B117/B160 slice of the 4-player pool at a fixed
/// content hash; Phase 3 keeps it green without editing the constant.
#[test]
fn existing_work_phase_end_definitions_serialize_stably_across_vocabulary_growth() {
    let pool = card_set_for_game(4, true);
    let definitions: Vec<_> = ["B054", "B117", "B160"]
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
        "the existing WorkPhaseEnd family's serialized definitions moved"
    );
}
