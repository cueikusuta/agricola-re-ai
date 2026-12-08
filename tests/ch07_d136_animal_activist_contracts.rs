//! Contract tests for D136 家畜活動家 (Animal Activist), task t_3a34259a.
//!
//! Card text (BGA wiki, agricola.cloudfree.jp/?p=2785): 「未開始のラウンドが
//! 3/6/9ラウンドあれば、すぐに木材2/3/4を得る。得点計算時、柵に囲われた厩が
//! 最も多いプレイヤーはボーナス2点を得る。」
//!
//! Compose Phase 2 (contract-first commit): this file pins the integrated
//! contract checklist against the committed verification file
//! (data/bga-card-tests/D136.json, authored in this commit; data/bga-card-specs
//! stays the authoritative record and keeps its needs_resolution status until
//! Phase 3 resolves it) plus the engine-level invariants that already hold
//! today. D136 itself is NOT implemented yet: Phase 3 adds the CardEffect
//! variants at the enum tail, registers the band_d definition, resolves the
//! spec, and must keep every assertion here green.
//!
//! Pinned contract (integrated checklist + lb-answer msg 45039):
//! - Occupation, cost [], prerequisites [], printed points 0, eligible in
//!   3p/4p only (bga eligibility 2:no / 3:yes / 4:yes → MinimumPlayers(3)).
//! - On play: threshold table over remaining rounds = 15 - current_round:
//!   remaining >= 9 → 4 wood, >= 6 → 3, >= 3 → 2, otherwise (1-2) → 0.
//!   This is an AT-LEAST table, not an exact 3/6/9 match: the wiki's
//!   recommendation to play it early as 4 wood (and A135's sibling note that
//!   earlier play pays more wood) confirm threshold semantics, so remaining 8
//!   pays the >=6 tier's 3 wood. There is NO 1-round tier (A135's 1→1 stage
//!   is deliberately excluded). The gain is once per play, instant, with no
//!   decision owner.
//! - At scoring: 2 VP to every player with the most fenced stables, where a
//!   fenced stable is a cell with `stable == true` on a `Tile::Pasture` (the
//!   score.rs `fenced_stables` category). Ties are SHARED: all tied players
//!   each get +2 (unified rule for C136/D136/E136 per lb-answer msg 45039).
//!   All players at 0 fenced stables are all tied, so the shared rule applies
//!   literally and every player gets +2. The winner need not own D136; the
//!   bonus is credited per winner through the new cross_player_card_bonus
//!   score category, and a non-winning owner gets 0.
//! - Effect order: the on-play wood gain fires first (instant), the scoring
//!   bonus stays permanent and is evaluated from the live farm state at final
//!   scoring.
//!
//! Phase 3 additionally owes (verified then, against these pins):
//! - A NEW CardEffect variant appended at the enum tail for the threshold
//!   on-play gain. The existing `OnPlayGainIfRemainingRounds` is an EXACT
//!   match: its handler (src/card_events.rs
//!   `handle_on_play_gain_if_remaining_rounds`) debug-asserts
//!   `15 - round == remaining_rounds` and its condition scan only dispatches
//!   the row equal to the remaining count, so reusing it with rows {3:2,
//!   6:3, 9:4} would pay 0 wood at remaining 8 and cannot satisfy the
//!   threshold boundary pinned below. Existing definitions' serialized bytes
//!   must not move (content-hash pin below guards the A135/B117/B160 slice).
//! - A NEW `ScoreBonusRule` variant (MostFencedStables) appended at the enum
//!   tail plus a cross-player scoring pass: for every player tied for the
//!   maximum of the score.rs `fenced_stables` category across all players,
//!   insert the bonus per winner (insert the category only when non-zero, per
//!   the replay-compatibility note on the parent card). Exhaustive matches to
//!   update: src/policy.rs `card_priority` (~L565), src/registry.rs EventKind
//!   indexing (~L427) and its amount validation (~L549+).
//! - data/bga-card-specs/D136.json: resolve the needs_resolution round-count
//!   predicate (threshold table) and the tie rule (shared), promote
//!   review.status, and keep review.test_case_ids ⊆ this file's cases.
//! - The MinimumPlayers(3) play-time guard with positive (3p/4p) and negative
//!   (2p) eligibility tests.

use agricola_re_ai::cards::{card_set_for_game, verified_band_a_cards, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Pasture, Player, Space, Tile};
use serde_json::Value;
use std::collections::BTreeSet;

/// The integrated contract checklist for D136 (compose Phase 2). The
/// verification file data/bga-card-tests/D136.json is the machine-readable
/// form; this table lists the case ids every implementation must satisfy.
const REQUIRED_CASES: &[&str] = &[
    // On-play threshold tiers (remaining rounds = 15 - current round).
    "D136-on-play-9-rounds-remaining-gain-4-wood",
    "D136-on-play-6-rounds-remaining-gain-3-wood",
    "D136-on-play-3-rounds-remaining-gain-2-wood",
    // Threshold boundary: 8 remaining pays the >=6 tier (not an exact match).
    "D136-on-play-8-rounds-remaining-gain-3-wood",
    // Below the >=3 threshold no wood is paid; no 1-round tier exists.
    "D136-on-play-2-rounds-remaining-no-wood",
    "D136-on-play-1-round-remaining-no-wood",
    // Scoring bonus: single winner, shared ties, all-zero shared literal,
    // cross-player winner, both multiplayer counts.
    "D136-scoring-most-fenced-stables-bonus",
    "D136-scoring-tie-most-fenced-stables",
    "D136-scoring-zero-fenced-stables-all-tied",
    "D136-scoring-owner-not-most-cross-player-bonus",
    "D136-scoring-multiplayer-3p",
    "D136-scoring-multiplayer-4p",
    // 2-player games are excluded (MinimumPlayers(3)).
    "D136-eligibility-2p-blocked",
];

/// The at-least wood table: remaining >= 9 → 4, >= 6 → 3, >= 3 → 2, else 0.
/// Ordered descending; there is deliberately no 1-round tier.
const WOOD_TABLE_THRESHOLDS: &[(u64, u64)] = &[(9, 4), (6, 3), (3, 2)];

fn threshold_wood(remaining_rounds: u64) -> u64 {
    WOOD_TABLE_THRESHOLDS
        .iter()
        .find(|&&(threshold, _)| remaining_rounds >= threshold)
        .map(|&(_, wood)| wood)
        .unwrap_or(0)
}

fn read_json(relative_path: &str) -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join(relative_path);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

fn d136_cases() -> Vec<Value> {
    let doc = read_json("data/bga-card-tests/D136.json");
    assert_eq!(
        doc["card_id"].as_str(),
        Some("D136"),
        "contract file card_id mismatch"
    );
    doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("D136: cases must be an array"))
        .clone()
}

fn case_by_id<'a>(cases: &'a [Value], id: &str) -> &'a Value {
    cases
        .iter()
        .find(|case| case["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("D136: contract case {id} missing"))
}

/// Every contract case must name the unified trigger site, the frequency, the
/// (absent) extra round gate, the player-count eligibility, the condition
/// scope, the effect order, and the optional/decision-owner class of the
/// integrated checklist.
#[test]
fn every_d136_case_carries_the_integrated_invariants() {
    for case in d136_cases() {
        let case_id = case["id"].as_str().expect("case id");
        let setup = &case["setup"];
        assert_eq!(
            setup["round_gate"].as_str(),
            Some("always"),
            "{case_id}: D136 has no extra round gate"
        );
        assert_eq!(
            setup["min_players"].as_u64(),
            Some(3),
            "{case_id}: D136 is a 3+/4+ player card"
        );
        assert_eq!(
            setup["effect_order"].as_str(),
            Some("on_play_wood_then_end_scoring_bonus"),
            "{case_id}: wood gain first (instant), scoring bonus second (permanent)"
        );
        let expected = &case["expected"];
        assert_eq!(
            expected["optional"].as_bool(),
            Some(false),
            "{case_id}: no player decision, the effects auto-apply"
        );
        assert_eq!(
            expected["decision_owner"].as_str(),
            Some("none"),
            "{case_id}: no decision owner"
        );
        match setup["trigger"].as_str().expect("trigger") {
            // Instant once-per-play owner gain.
            "on_play" => {
                assert_eq!(
                    setup["frequency"].as_str(),
                    Some("once_per_play"),
                    "{case_id}: on-play gain fires once per play"
                );
                assert_eq!(
                    setup["owner_scope"].as_str(),
                    Some("owner"),
                    "{case_id}: the wood goes to the owner"
                );
                assert_eq!(
                    setup["remaining_rounds_definition"].as_str(),
                    Some("15 - current_round"),
                    "{case_id}: remaining rounds follow the A135 convention"
                );
            }
            // End-game bonus evaluated across all players.
            "end_scoring" => {
                assert_eq!(
                    setup["frequency"].as_str(),
                    Some("end_of_game"),
                    "{case_id}: the bonus is evaluated once at final scoring"
                );
                assert_eq!(
                    setup["owner_scope"].as_str(),
                    Some("cross_player"),
                    "{case_id}: the bonus winner need not own D136"
                );
                assert_eq!(
                    setup["counted_from"].as_str(),
                    Some("live_farm_state_at_final_scoring"),
                    "{case_id}: fenced stables are counted at scoring time, not play time"
                );
                assert_eq!(
                    setup["fenced_stables_definition"].as_str(),
                    Some("cell.stable == true AND cell.tile == Pasture (score.rs fenced_stables category)"),
                    "{case_id}: fenced stable definition must match the score.rs category"
                );
                assert_eq!(
                    expected["bonus_vp_per_winner"].as_u64(),
                    Some(2),
                    "{case_id}: the bonus is 2 VP per winner"
                );
                assert_eq!(
                    expected["cross_player_card_bonus_category"].as_bool(),
                    Some(true),
                    "{case_id}: the bonus is recorded in the cross-player category"
                );
            }
            other => panic!("{case_id}: unexpected trigger {other}"),
        }
    }
}

/// The contract file must cover every case id the integrated checklist
/// requires.
#[test]
fn contract_files_cover_the_integrated_checklist() {
    let cases = d136_cases();
    let ids: BTreeSet<&str> = cases
        .iter()
        .filter_map(|case| case["id"].as_str())
        .collect();
    for &required in REQUIRED_CASES {
        assert!(
            ids.contains(required),
            "required contract case {required} missing"
        );
    }
}

/// Every on-play case's expected wood delta must equal the at-least table
/// (>=9 → 4, >=6 → 3, >=3 → 2, otherwise 0) applied to its remaining rounds —
/// this is what rules out both an exact 3/6/9 match and a 1-round tier.
#[test]
fn d136_on_play_wood_matches_the_threshold_table() {
    let cases = d136_cases();
    for case in &cases {
        let case_id = case["id"].as_str().expect("case id");
        let setup = &case["setup"];
        if setup["trigger"].as_str() != Some("on_play")
            || case["expected"]["play_allowed"].as_bool() != Some(true)
        {
            // The eligibility case pins the blocked 2-player play, not a wood
            // delta; only allowed plays exercise the threshold table.
            continue;
        }
        let remaining = setup["remaining_rounds"]
            .as_u64()
            .expect("remaining rounds");
        let expected_wood = case["expected"]["wood_delta"].as_u64().expect("wood delta");
        assert_eq!(
            expected_wood,
            threshold_wood(remaining),
            "{case_id}: {remaining} remaining rounds must pay {} wood",
            threshold_wood(remaining)
        );
    }
    // Explicit pins for the checklist boundary rows.
    assert_eq!(
        case_by_id(&cases, "D136-on-play-8-rounds-remaining-gain-3-wood")["expected"]["wood_delta"]
            .as_u64(),
        Some(3),
        "remaining 8 sits in the >=6 tier: threshold semantics, not exact match"
    );
    assert_eq!(
        case_by_id(&cases, "D136-on-play-2-rounds-remaining-no-wood")["expected"]["wood_delta"]
            .as_u64(),
        Some(0),
        "remaining 2 is below the >=3 threshold"
    );
    assert_eq!(
        case_by_id(&cases, "D136-on-play-1-round-remaining-no-wood")["expected"]["wood_delta"]
            .as_u64(),
        Some(0),
        "no 1-round tier (A135's 1->1 stage is excluded)"
    );
    // The declared table itself must not grow a 1-round tier.
    assert!(
        !WOOD_TABLE_THRESHOLDS
            .iter()
            .any(|&(threshold, _)| threshold == 1),
        "D136 must not carry A135's 1->1 stage"
    );
}

/// The scoring cases must encode the shared-tie resolution (lb-answer msg
/// 45039): winners list == players tied for the most fenced stables,
/// including the all-tied-at-zero literal application.
#[test]
fn d136_scoring_cases_encode_the_shared_tie_rule() {
    let cases = d136_cases();
    for case in &cases {
        let case_id = case["id"].as_str().expect("case id");
        let setup = &case["setup"];
        if setup["trigger"].as_str() != Some("end_scoring") {
            continue;
        }
        let fenced = setup["fenced_stables"].as_object().expect("fenced stables");
        let max = fenced
            .values()
            .filter_map(|value| value.as_u64())
            .max()
            .expect("at least one player");
        let tied: Vec<&String> = fenced
            .iter()
            .filter(|(_, count)| count.as_u64() == Some(max))
            .map(|(player, _)| player)
            .collect();
        let winners: Vec<&str> = case["expected"]["winners"]
            .as_array()
            .expect("winners")
            .iter()
            .map(|value| value.as_str().expect("winner id"))
            .collect();
        let expected: Vec<&str> = tied.iter().map(|id| id.as_str()).collect();
        assert_eq!(
            winners, expected,
            "{case_id}: winners must be exactly the players tied for the most"
        );
        let shared = case["expected"]["shared_tie"]
            .as_bool()
            .expect("shared_tie");
        assert_eq!(
            shared,
            tied.len() > 1,
            "{case_id}: shared_tie must mirror the tie width"
        );
        let owner = setup["d136_owner"].as_str().expect("d136 owner");
        let owner_vp = case["expected"]["owner_bonus_vp"]
            .as_u64()
            .expect("owner vp");
        let owner_is_tied = tied.iter().any(|id| id.as_str() == owner);
        assert_eq!(
            owner_vp,
            if owner_is_tied { 2 } else { 0 },
            "{case_id}: the owner only scores the 2 VP when tied for the most"
        );
    }
    // The all-zero case applies the shared rule literally: everyone wins.
    let zero = case_by_id(&cases, "D136-scoring-zero-fenced-stables-all-tied");
    let winners: Vec<&str> = zero["expected"]["winners"]
        .as_array()
        .expect("winners")
        .iter()
        .map(|value| value.as_str().expect("winner id"))
        .collect();
    assert_eq!(
        winners.len(),
        zero["setup"]["fenced_stables"]
            .as_object()
            .expect("fenced")
            .len(),
        "all players tied at 0 fenced stables must ALL get the bonus"
    );
    // The cross-player case: the owner stays at 0 when not tied for the most.
    let cross = case_by_id(&cases, "D136-scoring-owner-not-most-cross-player-bonus");
    assert_eq!(
        cross["expected"]["owner_bonus_vp"].as_u64(),
        Some(0),
        "a non-winning owner scores 0 from D136"
    );
    assert_ne!(
        cross["setup"]["d136_owner"].as_str(),
        cross["expected"]["winners"][0].as_str(),
        "the cross-player case must have a non-owner winner"
    );
}

/// Mirror of scripts/validate_bga_card_specs.py's subset rule: the spec's
/// referenced test case ids must exist in the contract file. Phase 3's spec
/// resolution may reference MORE of these cases but never fewer.
#[test]
fn d136_spec_references_only_present_contract_cases() {
    let spec = read_json("data/bga-card-specs/D136.json");
    let cases = d136_cases();
    let ids: BTreeSet<&str> = cases
        .iter()
        .filter_map(|case| case["id"].as_str())
        .collect();
    let referenced = spec["review"]["test_case_ids"]
        .as_array()
        .unwrap_or_else(|| panic!("D136: spec review.test_case_ids missing"));
    for case_id in referenced {
        let case_id = case_id.as_str().expect("string case id");
        assert!(
            ids.contains(case_id),
            "D136: spec references missing contract case {case_id}"
        );
    }
}

/// Spec facts that hold TODAY and must survive Phase 3's resolution: identity,
/// play fields and the BGA eligibility row (2:no / 3:yes / 4:yes →
/// MinimumPlayers(3) in Phase 3).
#[test]
fn d136_spec_pins_todays_identity_play_and_eligibility() {
    let spec = read_json("data/bga-card-specs/D136.json");
    assert_eq!(spec["identity"]["kind"].as_str(), Some("occupation"));
    assert_eq!(
        spec["identity"]["name_en"].as_str(),
        Some("Animal Activist")
    );
    assert_eq!(spec["play"]["action"].as_str(), Some("occupation"));
    assert!(
        spec["play"]["cost"].as_array().expect("cost").is_empty(),
        "D136 costs nothing to play"
    );
    assert!(
        spec["play"]["prerequisites"]
            .as_array()
            .expect("prerequisites")
            .is_empty(),
        "D136 has no card prerequisites"
    );
    assert_eq!(spec["play"]["printed_points"].as_u64(), Some(0));
    assert_eq!(spec["bga"]["eligibility"]["2"].as_str(), Some("no"));
    assert_eq!(spec["bga"]["eligibility"]["3"].as_str(), Some("yes"));
    assert_eq!(spec["bga"]["eligibility"]["4"].as_str(), Some("yes"));
}

/// Engine-path pin with EXISTING vocabulary: on-play gains land immediately at
/// the play action. A135 (the RemainingRounds family sibling) played through
/// the Lessons route in a 4-player game at round 6 with 9 rounds remaining
/// (the at-least-9 tier) pays its 4 wood during the very same `Game::apply`
/// call. This is the dispatch site D136's Phase 3 variant plugs into; note
/// 9 remaining is the row both exact-match and threshold semantics agree on.
#[test]
fn a135_on_play_wood_lands_immediately_at_the_play_action() {
    let mut set = card_set_for_game(4, true);
    if set.definition("A135").is_none() {
        let a135 = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A135")
            .expect("A135 must be defined in verified_band_a_cards");
        set.definitions.push(a135);
    }
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed: 11,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("4-player game setup");

    // Move A135 into seat 0's hand regardless of where the deal put it.
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A135");
    }
    game.cards.undealt.retain(|id| id != "A135");
    game.cards.hands[0].push("A135".to_owned());

    // Drive to round 6: 15 - 6 = 9 rounds remaining (the >=9 tier).
    for _ in 0..5 {
        game.start_round().expect("round start must succeed");
    }
    assert_eq!(game.public.round, 6, "the drive must reach round 6");
    game.public.active_player = 0;
    // Plenty of food everywhere so nothing else can interfere.
    for player in &mut game.public.players {
        player.supply.food = 10;
    }

    let wood_before = game.public.players[0].supply.wood;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A135".to_owned(),
        },
    })
    .expect("A135 play through the Lessons route");
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 4,
        "the on-play gain must land immediately at the play action (9 remaining = 4 wood)"
    );
    assert!(game.pending.is_none(), "instant gains never pause");
    game.validate()
        .expect("engine invariants survive the on-play dispatch");
}

/// Engine pin for the fenced-stable definition the D136 bonus must reuse: the
/// score.rs `fenced_stables` category counts cells with `stable == true` on a
/// `Tile::Pasture` only — stables on empty farmyard cells stay out (they are
/// the separate `unused`/unfenced family).
#[test]
fn fenced_stables_score_category_counts_only_pasture_stables() {
    fn player_with_fenced_stables(id: usize, fenced: &[usize], unfenced: &[usize]) -> Player {
        let mut player = Player::new(id, 10);
        for (index, &cell) in fenced.iter().enumerate() {
            player.farm[cell].tile = Tile::Pasture { id: index as u8 };
            player.farm[cell].stable = true;
            player.pastures.push(Pasture {
                id: index as u8,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
        }
        for &cell in unfenced {
            player.farm[cell].stable = true;
        }
        player
    }

    let most = player_with_fenced_stables(0, &[6, 8, 10], &[12]);
    let fewer = player_with_fenced_stables(1, &[6, 8], &[]);
    let none = player_with_fenced_stables(2, &[], &[6, 8, 10, 12]);

    let category = |player: &Player| {
        agricola_re_ai::score::score(player)
            .categories
            .get("fenced_stables")
            .copied()
            .expect("fenced_stables category must exist")
    };
    assert_eq!(
        category(&most),
        3,
        "3 pasture stables (the empty-cell stable stays out)"
    );
    assert_eq!(category(&fewer), 2);
    assert_eq!(
        category(&none),
        0,
        "stables on empty cells are not fenced stables"
    );
}

/// Lane-B principle: appending the Phase 3 CardEffect / ScoreBonusRule
/// variants at the enum tails must not change the serialized bytes of existing
/// card definitions. This pin holds the A135/B117/B160 slice of the 4-player
/// pool at a fixed content hash; Phase 3 keeps it green without editing the
/// constant.
#[test]
fn existing_d136_sibling_definitions_serialize_stably_across_vocabulary_growth() {
    let pool = card_set_for_game(4, true);
    let definitions: Vec<_> = ["A135", "B117", "B160"]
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
        "the existing RemainingRounds/WorkPhaseEnd/EndGameBonus definitions moved"
    );
}

/// Computed once against the Phase 2 base; do not edit while implementing
/// Phase 3.
const EXISTING_DEFINITIONS_PINNED_HASH: &str =
    "2fd3de2b91bba705ea676c632bd222b6b37119e5f163c00b42896e49c9a11d9d";
