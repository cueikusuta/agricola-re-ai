# D130 Recreational Carpenter - per-card definition (Issue #3727)
# Plain line comments only: this file is pulled in via `include!` inside a
# generated `mod` block, where inner doc comments (`//!`) fail with E0753.
#
# Printed text (data/bga-card-base-ledger.csv row D130 `card_text`, the
# authoritative source named by the Issue):
#
#   「アクションスペース「集会所」を使用しなかった労働フェイズの終わりに、\
#   人物を配置せず「部屋の建設」アクションを行える。」\

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};

/// Returns the CardDefinition for D130 日曜大工 (Recreational Carpenter).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D130".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ActionTiming(ActionTimingRule::d130_meeting_place_avoidance()),
        },
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingPhase, ActionTimingRule,
        ActionTimingScenario,
    };
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::{Player, Space};

    const ID: &str = "D130";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/D130.json"));
    const CONTRACT: &str = include_str!(concat(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/D130.json"));

    /// The single timing rule carried by the definition.
    fn d130_rule() -> ActionTimingRule {
        match card_definition().effects.as_slice() {
            [CardEffect::Passive { rule: rule }] => rule.clone(),
            other => panic!("D130 carries exactly one action-timing passive, got {other:?}"),
        }
    }

    fn d130_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------
    #[test]
    fn d130_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        // The condition is that MeetingPlace was NOT used in the worker space phase.
        // The effect allows room construction without placing a person.
        assert_eq!(
            d130_rule(),
            ActionTimingRule {
                card_id: ID.to_owned(),
                phase: ActionTimingPhase::BeforeWorkerSpace,
                condition: ActionSpaceCondition::NotSpaceIn(vec![Space::MeetingPlace]),
                effect: ActionTimingEffect::BuildRoomWithoutPerson,
                optional: true,
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D130 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "日曜大工");
        assert_eq!(spec["identity"]["name_en"], "Recreational Carpenter");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "before_worker_space");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "worker_space_not_used"
        );
        assert_eq!(
            spec["effects"][0]["conditions"][0]["params"]["spaces"],
            serde_json::json!([\"meeting_place\"])
        );
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["kind"],
            "build_room_without_person"
        );
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["optional"].as_bool(),
            Some(true)
        );
        assert_eq!(spec["effects"][0]["frequency"], "every_use");
        assert_eq!(spec["effects"][0]["snapshot"], "before_event");
    }

    #[test]
    fn d130_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
    }

    #[test]
    fn d130_is_dealt() {
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(ID).is_some());
        }
    }
}