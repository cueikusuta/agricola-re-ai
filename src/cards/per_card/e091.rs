// E091 畑作り (Plow Builder) - per-card definition (Issue #2859).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, MajorCostOverrideMode, MajorViaMinorScope, PassiveRule,
    PostPlayDestination,
};
use crate::model::Improvement;

/// Returns the CardDefinition for E091 畑作り (Plow Builder).
///
/// Occupation, no cost, 0 printed points, no prerequisites (ledger row E091;
/// printed body: 「大きい進歩の家具製作所を「小さい進歩」アクションでも
/// 建設できる。収穫の間に家具製作所(またはその改良進歩)を使うとき、食料1を
/// 支払って畑1を耕せる」).
///
/// Two effects:
///
/// 1. `CardEffect::Passive { rule: AllowMajorViaMinorScoped { scope: Only([Joinery]) } }`
///    lets the owner build Joinery (家具製作所, a Major Improvement) through a
///    Minor Improvement action (Meeting Place), at Joinery's normal cost
///    (2 wood + 2 stone). The engine reads this live from played cards via
///    `major_via_minor_allowed`, the same foundation D131 uses.
/// 2. At harvest, when Joinery was used, the owner may pay 1 food to plow 1
///    field. This is executed plan-driven in `harvest::feed` through
///    `FeedingPlan::e091_plow`: accepting names the owner's chosen legal cell
///    and pays 1 food; declining omits the choice. Invalid or unaffordable
///    accepted positions are rejected without committing the harvest.
///
/// Spec: data/bga-card-specs/E091.json; contract: data/bga-card-tests/E091.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E091".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::AllowMajorViaMinorScoped {
                scope: MajorViaMinorScope::Only(vec![Improvement::Joinery]),
                cost_override: None,
                cost_mode: Some(MajorCostOverrideMode::Override),
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, major_via_minor_allowed, CardEffect, CardKind, MajorCostOverrideMode,
        MajorViaMinorScope, PassiveRule, PostPlayDestination,
    };
    use crate::model::{Config, Game, Improvement};

    const CARD: &str = "E091";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E091.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E091.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e091_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E091");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Passive { rule }] => {
                assert!(matches!(
                    rule,
                    PassiveRule::AllowMajorViaMinorScoped {
                        scope: MajorViaMinorScope::Only(improvements),
                        cost_override: None,
                        cost_mode: Some(MajorCostOverrideMode::Override),
                    } if improvements == &vec![Improvement::Joinery]
                ));
            }
            other => panic!("unexpected E091 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E091 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "畑作り");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E091 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn e091_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E091 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- effect 1: build Joinery as a minor improvement ----------------

    #[test]
    fn e091_allows_building_joinery_via_minor_improvement() {
        let set = card_set_for_game(2, true);
        assert!(
            major_via_minor_allowed(&set, &["E091".to_owned()], Improvement::Joinery),
            "E091 in play permits building Joinery via a Minor Improvement action"
        );
        assert!(
            !major_via_minor_allowed(&set, &[], Improvement::Joinery),
            "without E091, Joinery is not buildable via a Minor Improvement action"
        );
    }

    // ---------------- save / reload ----------------

    #[test]
    fn e091_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
