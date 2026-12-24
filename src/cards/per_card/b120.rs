// B120 掃除屋 (Sweep) - per-card definition (Issue #3251).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「一番新しくラウンドスペースに置かれたカードの、上にあるアクションスペースを
//     使うたびに、その前にレンガ2を得る。」
// Each time BEFORE the owner uses the action space above the card most
// recently placed on a round space, gain 2 brick. レンガ (brick) maps to
// `Good::Clay`, the mapping the codebase already fixed for B156 倉庫番
// ("gain brick (Clay) 1") and the B117 情報屋 stone-vs-brick decision, so the
// gain is 2 clay into the owner's supply.
//
// Which space is "above the most recently placed round space card":
// docs/rule-decisions.md (2026-12-04 B120 entry) fixed the physical printed
// card as 「最新のラウンドカードの左隣」 ("left of the card that has been most
// recently placed on a round space") and confirmed BGA deliberately reworded
// it to "above" for its own board layout (BGA forum t=46225 developer
// explanation, t=49896 physical-vs-BGA difference). Under the project's
// BGA-precedence decision for source conflicts, and matching the spec JSON
// predicate `is_action_space_above_most_recent_round_space_card`, this
// definition carries `AdjacentRoundSpaceLayout::BgaAbove` (a revealed slot of
// 2..=13 targets the previous revealed round card's space; slot 1 and the
// fully revealed slot 14 have no space above). The printed-text reading
// (`AdjacentRoundSpaceLayout::PhysicalLeft`, slots 2..=7 | 9..=13) stays
// available through `ActionTimingRule::b120_sweep(layout)` for printed-text
// work — both layouts are covered by the shared harness tests in
// src/action_timing_ops.rs.
//
// The effect rides the existing action-timing vocabulary
// (`PassiveRule::ActionTiming` carrying `ActionTimingRule::b120_sweep(..)`
// from Issue #833's 12-card timing infrastructure; the builder already
// existed, so no engine mechanism is added or changed here). Like D016/B092,
// `ActionTiming` rules are not yet read by the live worker dispatch (only
// C112 脱穀者's `OptionalExchangeGood` is, in `before_space_exchange`), so
// `RegisteredCard::has_unwired_gameplay_effect` keeps this card out of new
// games' deal pool until that wiring lands. The definition still reaches the
// default registry through the build.rs-collected per-card chain in
// `verified_band_a_cards`, and the GainGood half demonstrably works through
// the shared `ActionTimingScenario` harness below and in action_timing_ops.rs.
//
// Cost: none, 0 printed points, no prerequisite (ledger row B120; eligible
// 2/3/4 players = yes). Spec: data/bga-card-specs/B120.json; contract cases:
// data/bga-card-tests/B120.json (`B120-action-space-above-recent-round-space-clay`,
// `B120-other-action-space-no-clay`). The ledger keeps
// `implementation_status: not_started` and the spec JSON keeps
// `review.implementation_status: not_started` so the two stay consistent;
// the status flip is left to the batch step that owns the CSV.

use crate::action_timing_ops::{ActionTimingRule, AdjacentRoundSpaceLayout};
use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};

/// Returns the CardDefinition for B120 掃除屋 (Sweep).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B120".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ActionTiming(ActionTimingRule::b120_sweep(
                AdjacentRoundSpaceLayout::BgaAbove,
            )),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingOutcome, ActionTimingPhase,
        ActionTimingRule, ActionTimingScenario, AdjacentRoundSpaceLayout,
    };
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::{Good, Player, RoundCard, Space};

    const CARD: &str = "B120";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B120.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B120.json"
    ));

    /// The single timing rule carried by the definition.
    fn b120_rule() -> ActionTimingRule {
        match card_definition().effects.as_slice() {
            [CardEffect::Passive {
                rule: PassiveRule::ActionTiming(rule),
            }] => rule.clone(),
            other => panic!("B120 carries exactly one action-timing passive, got {other:?}"),
        }
    }

    fn b120_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Revealed round cards for slots 1..=count (index 0 = slot 1).
    fn revealed_rounds(count: usize) -> Vec<RoundCard> {
        RoundCard::ALL.iter().copied().take(count).collect()
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b120_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // 「...の、上にあるアクションスペースを使うたびに、その前にレンガ2を得る」:
        // before-worker phase, BGA "above" adjacency, 2 clay, mandatory.
        assert_eq!(
            b120_rule(),
            ActionTimingRule {
                card_id: CARD.to_owned(),
                phase: ActionTimingPhase::BeforeWorkerSpace,
                condition: ActionSpaceCondition::AdjacentToMostRecentRoundSpace(
                    AdjacentRoundSpaceLayout::BgaAbove,
                ),
                effect: ActionTimingEffect::GainGood {
                    good: Good::Clay,
                    amount: 2,
                },
                optional: false,
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B120 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "掃除屋");
        assert_eq!(spec["identity"]["name_en"], "Sweep");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "on_action_space_use");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "is_action_space_above_most_recent_round_space_card"
        );
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "clay");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 2);
        assert_eq!(spec["effects"][0]["optional"], false);
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B120 contract");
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
        assert_eq!(
            contract,
            vec![
                "B120-action-space-above-recent-round-space-clay",
                "B120-other-action-space-no-clay",
            ]
        );
    }

    // Issue #3251 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn b120_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // Like D016/B092, the timing rule is not read by live worker dispatch yet,
    // so the card is registered in the default registry but kept out of the
    // deal pool (`has_unwired_gameplay_effect`).
    #[test]
    fn b120_is_registered_but_not_dealt_until_its_rule_is_wired() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(
            registry.get_by_external(CARD).is_some(),
            "B120 is in the default registry"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_none(),
                "B120 would do nothing in a real {players}-player game yet"
            );
        }
    }

    // ---------------- effect (ActionTimingScenario harness) ----------------

    /// Contract case `B120-action-space-above-recent-round-space-clay`:
    /// before using the action space above the most recently placed round
    /// space card (slot 7 just placed, so slot 6's card), the owner gains
    /// 2 clay.
    #[test]
    fn b120_gains_two_clay_before_the_space_above_the_recent_round_card() {
        let revealed = revealed_rounds(7);
        let above = Space::from(revealed[5]);
        let mut scenario = ActionTimingScenario::new(2, 3251)
            .with_round(7)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());

        let hits = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, above, true, None)
            .expect("the above-space trigger resolves");
        assert_eq!(
            hits,
            vec![(
                CARD.to_owned(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Clay,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.clay, 2, "2 clay before the work");
    }

    /// Contract case `B120-other-action-space-no-clay`: any other space gains
    /// nothing — the most recent card's own space (that is C160 先行騎手's
    /// trigger, not B120's) and a fixed space alike.
    #[test]
    fn b120_other_action_spaces_gain_no_clay() {
        let revealed = revealed_rounds(7);
        let most_recent = Space::from(revealed[6]);
        let mut scenario = ActionTimingScenario::new(2, 3252)
            .with_round(7)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());

        let hits = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, most_recent, true, None)
            .expect("the most-recent-space trigger resolves");
        assert!(hits.is_empty(), "the newest card's space is not B120's");
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Forest,
                true,
                None,
            )
            .expect("a fixed-space trigger resolves");
        assert!(hits.is_empty(), "fixed spaces never trigger B120");
        assert_eq!(scenario.player(0).supply.clay, 0, "no clay was granted");
    }

    /// Slot boundaries under the BGA layout: slot 1 (nothing revealed before
    /// it) and slot 14 (the last slot, `2..=13` ends at 13) have no space
    /// above, so nothing triggers there.
    #[test]
    fn b120_first_and_last_slots_have_no_space_above() {
        let mut scenario = ActionTimingScenario::new(2, 3253)
            .with_round(1)
            .with_revealed(revealed_rounds(1))
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(RoundCard::ALL[0]),
                true,
                None,
            )
            .expect("slot 1 resolves");
        assert!(hits.is_empty(), "slot 1 has no space above it");

        let mut scenario = ActionTimingScenario::new(2, 3254)
            .with_round(14)
            .with_revealed(revealed_rounds(14))
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(RoundCard::ALL[12]),
                true,
                None,
            )
            .expect("slot 14 resolves");
        assert!(hits.is_empty(), "slot 14 has no space above it");
    }

    /// The BGA board reading is the one the spec fixes: at slot 8 the space
    /// above the newest card triggers (`2..=13`), while the printed physical
    /// "left" reading would have no neighbour there. This pins why the
    /// definition carries `BgaAbove`.
    #[test]
    fn b120_slot_eight_triggers_under_the_bga_board_reading() {
        let revealed = revealed_rounds(8);
        let above = Space::from(revealed[6]);
        let mut scenario = ActionTimingScenario::new(2, 3255)
            .with_round(8)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, above, true, None)
            .expect("the slot-8 above-space trigger resolves");
        assert_eq!(
            hits,
            vec![(
                CARD.to_owned(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Clay,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.clay, 2);
    }

    // ---------------- play legality ----------------

    /// The printed card has no cost and no prerequisite: it plays for free
    /// into the played area at any round.
    #[test]
    fn b120_plays_for_free_into_the_played_area() {
        let set = b120_set();
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("a costless occupation plays with an empty supply");
        assert!(hand.is_empty(), "the card leaves the hand");
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.supply.clay, 0, "playing grants nothing by itself");
    }
}
