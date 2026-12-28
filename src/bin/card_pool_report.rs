//! M10-CORE (#139): machine-readable verified-pool / G1-G2 report.
//!
//! Output is one JSON object. `verified_*` counts are `0` until `#115` records
//! official verification; that is a correct report, not a failure.
use agricola_re_ai::card_pool::{
    builtin_implemented_cards, builtin_review_registry, pool_gate_report, ReviewStatus,
};
use agricola_re_ai::cards::{card_set_for_game, card_set_full_catalog, CardSet};
use serde_json::json;

fn main() {
    let definitions = builtin_implemented_cards();
    let set = CardSet { definitions };
    let registry = builtin_review_registry();
    // Exact production paths, including data eligibility and conditional
    // registry exclusions. This is reachability evidence, not effect correctness.
    let runtime_registered_card_ids = card_set_full_catalog()
        .definitions
        .into_iter()
        .map(|card| card.id)
        .collect::<Vec<_>>();
    let runtime_deal_cards = [2usize, 3, 4].map(|players| {
        json!({
            "players": players,
            "card_ids": card_set_for_game(players, true)
                .definitions
                .into_iter()
                .map(|card| card.id)
                .collect::<Vec<_>>(),
        })
    });

    let per_players = [2usize, 3, 4]
        .iter()
        .map(|&players| serde_json::to_value(pool_gate_report(&set, &registry, players)).unwrap())
        .collect::<Vec<_>>();

    let by_status = |status: ReviewStatus| {
        registry
            .iter()
            .filter(|entry| entry.review_status == status)
            .count()
    };

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "source": "src/card_pool.rs",
            "implemented_card_count": set.definitions.len(),
            // C4 / Issue #2116: the exact runtime definition list, so the static
            // reachability audit can be diffed against the registry instead of
            // counting every "A123" string literal in the source.
            "defined_card_ids": set.definitions.iter().map(|card| card.id.clone()).collect::<Vec<_>>(),
            "runtime_registered_card_ids": runtime_registered_card_ids,
            "runtime_deal_cards": runtime_deal_cards,
            "runtime_evidence_note": "Exact production pool membership only; no claim that owning tests ran or printed effects are correct.",
            "registry_entry_count": registry.len(),
            "registry_status_counts": {
                "unverified": by_status(ReviewStatus::Unverified),
                "reviewed-needs-official": by_status(ReviewStatus::ReviewedNeedsOfficial),
                "verified": by_status(ReviewStatus::Verified),
                "rejected": by_status(ReviewStatus::Rejected),
            },
            "gates": {
                "g1_min_per_kind": 40,
                "g2_target_per_kind": 80,
            },
            "official_verification_included": false,
            "note": "No card is counted as official until #115 records an official source; zero is the expected current result.",
            "per_players": per_players,
        }))
        .expect("pool report JSON")
    );
}
