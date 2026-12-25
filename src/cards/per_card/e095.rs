// E095 製粉業者 (Miller) - per-card definition (Issue #3273).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/E095.json, the authoritative source):
//   1. すぐにコストを支払ってパン焼き進歩を建設できる。
//      (When played, may build a baking improvement paying normal cost.)
//   2. 他のプレイヤーが「小麦の種」のアクションスペースを使用するたびに、「パンを焼く」アクションを得る。
//      (When other players use Grain Seeds action, gain Bake Bread action.)
//
// Cost: none (spec play.cost []), no prerequisite, 0 printed points.
// Eligibility: all player counts (spec bga.eligibility 2=unknown / 3=unknown / 4=unknown,
// and no MinimumPlayers/MaximumPlayers prerequisite effect).
//
// Mechanism:
//   - Effect 1: `CardEffect::OnPlayBuildMajorImprovement` with ClayOven / StoneOven options,
//     resolving through the play dispatcher's Before phase. Auto-builds the first affordable
//     baking improvement in the market, paying the fixed cost below.
//   - Effect 2: `CardEffect::OtherPlayerInterruptCard { kind: E095Miller }`. When another
//     player uses `GrainSeeds`, the engine's `dispatch_e095_miller_interrupt` opens the
//     owner's granted Bake Bread action (resolved through `e095_grant_bake_bread`).
//
// Spec: data/bga-card-specs/E095.json. Test contract:
// data/bga-card-tests/E095.json (E095-build-baking / E095-other-player-grain-seeds / E095-both).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Improvement};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

/// Returns the CardDefinition for E095 製粉業者 (Miller).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E095".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayBuildMajorImprovement {
                options: vec![Improvement::ClayOven, Improvement::StoneOven],
                cost: vec![(Good::Clay, 3), (Good::Stone, 1)],
            },
            CardEffect::OtherPlayerInterruptCard {
                kind: OtherPlayerInterruptCardKind::E095Miller,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Good, Improvement};
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E095.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E095.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e095_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E095");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayBuildMajorImprovement {
                    options: vec![Improvement::ClayOven, Improvement::StoneOven],
                    cost: vec![(Good::Clay, 3), (Good::Stone, 1)],
                },
                CardEffect::OtherPlayerInterruptCard {
                    kind: OtherPlayerInterruptCardKind::E095Miller,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E095 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "製粉業者");
        assert_eq!(spec["identity"]["name_en"], "Miller");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            assert_eq!(
                spec["bga"]["eligibility"][players], "unknown",
                "E095 eligibility for {players} players is unknown in the spec"
            );
        }
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = &spec["effects"];
        assert_eq!(
            effects.as_array().map(|a| a.len()),
            Some(2),
            "E095 should have 2 effects"
        );
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[1]["trigger"], "other_player_uses_grain_seeds");
        assert_eq!(effects[1]["optional"], false);
        assert_eq!(effects[1]["decision_owner"], "none");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E095 contract");
        let cases: Vec<&serde_json::Value> =
            tests["cases"].as_array().expect("cases").iter().collect();
        assert_eq!(
            cases.len(),
            3,
            "E095-build-baking / E095-other-player-grain-seeds / E095-both"
        );
        assert_eq!(cases[0]["id"], "E095-build-baking");
        assert_eq!(cases[1]["id"], "E095-other-player-grain-seeds");
        assert_eq!(cases[2]["id"], "E095-both");
        assert_eq!(spec["review"]["implementation_status"], "not_started");
    }

    #[test]
    fn e095_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(); the registered game set must contain E095.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition("E095")
                .expect("E095 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }
}
