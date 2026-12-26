// B023 最終章 (Final Scenario) - per-card definition (Issue #3461).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「ラウンド13またはその前に出す。」 (play only in round 13 or earlier)
//   「ラウンド14のアクションスペースカードを表にしてあなたの前に置く。それがゲームボード
//      に置かれるまでのあいだ、あなただけが使える。」
// On play (rounds 1-13), reveal the round 14 action space card face-up in front of the
// owner; until it is placed on the game board, only the owner may use it.
//
// Cost: none, 0 printed points (ledger row B023; eligible 2/3/4 players = yes).
//
// Honest status: the printed effect is NOT implemented. `reveal_round_space_early`
// (operation: other, round 14) has no engine vocabulary in this repository yet - it is
// one of the open "other" operations tracked by
// docs/unimplemented-vocabulary-inventory-2026-12-09.md and deliberately separated as
// U7 in docs/vocab-design/future-round-deliveries.md (separate foundation PR, never
// mixed into the V09 round-space delivery ledger). What is registered here is only
// the play constraint: the card may not be played in round 14. Playing it grants
// nothing. The spec JSON keeps `review.status: needs_resolution` and lists the
// unresolved fields; do not mark it verified, do not flip the ledger status, and
// do not invent a fake grant effect.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundFilter,
};

/// Returns the CardDefinition for B023 最終章 (Final Scenario).
///
/// Prerequisite-only: rounds 1-13. No printed effect is registered (see the module
/// doc above for the unresolved-effect status).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B023".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::RoundIn(RoundFilter::range(1, 13)),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{CardEffect, CardKind, CardRequirement, PostPlayDestination};

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B023.json"
    ));

    #[test]
    fn b023_definition_matches_the_printed_spec_and_contract() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B023 contract JSON");
        assert_eq!(contract["cases"][0]["id"], "B023-early-reveal");

        let definition = card_definition();
        assert_eq!(definition.id, "B023");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "no printed cost");
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        // Honest status: the printed round-14 reveal effect is unresolved and must
        // not be disguised as a grant marker. The registered definition carries the
        // prerequisite only.
        assert_eq!(
            definition.effects.len(),
            1,
            "B023 should carry only the prerequisite effect (the reveal is unwired)"
        );
        match &definition.effects[0] {
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(range),
            } => {
                assert_eq!(
                    range.rounds.len(),
                    13,
                    "prerequisite should have 13 rounds (1-13)"
                );
                assert!(
                    range.rounds.iter().all(|&r| (1..=13).contains(&r)),
                    "all rounds should be in range 1-13"
                );
            }
            other => panic!("unexpected B023 effect[0]: {other:?}"),
        }

        // No fake gain effect may be registered; the honest definition is prerequisite-only.
        assert!(
            definition
                .effects
                .iter()
                .all(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "B023 must not register any fake gain effect"
        );
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::OnPlayGainIfRound { .. })),
            "B023 must not register a placeholder OnPlayGainIfRound marker"
        );

        // Verify contract test case ids match spec
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert!(
            cases.contains(&"B023-early-reveal"),
            "B023-early-reveal must be in contract cases"
        );
        assert_eq!(
            cases.len(),
            1,
            "contract should hold exactly the one unwired case"
        );
    }
}
