// A130 ママっ子 (Mummy's Boy) - per-card definition (Issue #3532).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, cost 0, 0 printed points, no prerequisites
// (data/bga-card-specs/A130.json; cross-checked against the BGA references
// recorded in the spec). The printed effect (paraphrased): once per round,
// when placing the owner's 3rd-or-later person, that person may also use
// the action space occupied by the owner's 2nd person; the owner marks
// the moment they place the 2nd person.
//
// BLOCKED (no behaviour is faked): the existing shared-space vocabulary
// cannot express this. `PassiveRule::BassinetFirstOccupied` (A025) targets
// the FIRST non-accumulating space occupied by ANOTHER player once per
// round; the engine's `passive_shared_space_allowed` / `occupancy_ignore_allowed`
// all require the occupant to be a different player, while A130 re-uses the
// owner's OWN 2nd-person space; `PassiveRule::IgnoreOccupationExceptMeetingPlace`
// (B151) is gated on living in a 2-room wooden house with no
// once-per-round cap; D024's same-space re-entry is scoped to a declared
// simultaneous pair with exactly 4 family members. No existing
// `CardEffect`/`PassiveRule` variant carries "your 3rd-or-later person may
// re-enter the space of your 2nd person, once per round". Implementing
// A130 therefore needs a new vocabulary variant plus engine wiring in the
// placement gates (`legal_spaces` / `passive_shared_space_allowed` /
// `occupancy_ignore_allowed`) and a per-round used marker — engine work
// outside the per-card scope of Issue #3532, so it is recorded in
// data/bga-card-specs/A130.json `review.unresolved_fields` and tracked
// as a separate vocabulary task. Per docs/agents/card-worker.md §3/§4
// the card is NOT registered as a finished card: `effects` stays empty
// here only as an honest placeholder definition, and the card must not be
// dealt until the vocabulary lands.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for A130 ママっ子 (Mummy's Boy).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A130".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardKind, PostPlayDestination};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A130.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A130.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a130_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, "A130");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A130 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let step = &spec["effects"][0]["steps"][0]["params"];
        assert_eq!(step["kind"], "reuse_second_person_space");
        assert_eq!(step["once_per_round"], true);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A130 contract");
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
        for required in ["A130-normal", "A130-twice"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a130_is_collected_exactly_once_by_the_per_card_registry() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions().
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "A130")
                .count(),
            1
        );
    }

    // The reuse effect has no existing vocabulary (see the file header).
    // This test pins the honest state: the spec records the block, and no
    // effect is wired yet — the card must not be treated as finished.
    #[test]
    fn a130_reuse_effect_is_recorded_as_blocked_without_a_fake_effect() {
        let definition = card_definition();
        assert!(
            definition.effects.is_empty(),
            "A130 must not fake reuse with an unrelated vocabulary variant"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A130 spec JSON");
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .iter()
            .filter_map(|field| field.as_str())
            .collect::<Vec<_>>();
        assert!(
            unresolved
                .iter()
                .any(|field| field.contains("reuse_second_person_space")),
            "the missing vocabulary must stay recorded: {unresolved:?}"
        );
    }
}
