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
// Implementation status: `Game::space_pool` grants the owner access to
// `Space::FarmRedevelopment` while the round-14 card is still private (rounds
// 1-13), and `start_round` later reveals the same card to every player in round
// 14. The prerequisite is the only `CardEffect` this card needs; the reveal is
// derived from the card remaining in the owner's played area.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundFilter,
};

/// Returns the CardDefinition for B023 最終章 (Final Scenario).
///
/// Prerequisite: rounds 1-13. The round-14 reveal is implemented by the engine's
/// private action-space availability (see the module comments above).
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

        // The round-14 reveal is implemented by the engine's private action-space
        // availability rather than a CardEffect, so the definition carries the
        // prerequisite only and must not be disguised as a fake grant marker.
        assert_eq!(
            definition.effects.len(),
            1,
            "B023 should carry only the prerequisite effect"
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
