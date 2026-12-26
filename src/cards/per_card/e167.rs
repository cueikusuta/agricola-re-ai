// E167 酪農家 (Dairy Crier) - per-card definition (Issue #2321).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Animal, Good};

/// Returns the CardDefinition for E167 酪農家 (Dairy Crier).
///
/// On play, every player (including the owner) independently chooses
/// 2 sheep or 2 food (`decision_owner: affected_player`, resolved in
/// turn order from the acting player per
/// `player_targeting::PlayerSelector::AffectedPlayersTurnOrder`); the
/// owner additionally gains 1 cattle. The queue is stamped by
/// `dispatch_play`'s dedicated scan and resolved through per-player
/// `Custom` decisions carrying the offers (validated at resolution; see
/// `model::pending_resume::apply_e167_dairy_choice`).
///
/// Spec: data/bga-card-specs/E167.json, test contract:
/// data/bga-card-tests/E167.json. The base ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON
/// must match the ledger (`scripts/validate_bga_card_specs.py`), so the
/// status flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E167".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayEachPlayerChooseGain {
            good_options: vec![(Good::Food, 2)],
            animal_option: Some((Animal::Sheep, 2)),
            owner_extra_animal: Animal::Cattle,
            owner_extra_amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Animal, Good};

    const CARD: &str = "E167";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E167.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E167.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e167_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E167");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(
            definition.use_limit.is_none(),
            "E167 triggers once per play"
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayEachPlayerChooseGain {
                good_options,
                animal_option,
                owner_extra_animal,
                owner_extra_amount,
            }] => {
                assert_eq!(good_options, &vec![(Good::Food, 2)]);
                assert_eq!(*animal_option, Some((Animal::Sheep, 2)));
                assert_eq!(*owner_extra_animal, Animal::Cattle);
                assert_eq!(*owner_extra_amount, 1);
            }
            other => panic!("unexpected E167 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E167 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "酪農家");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(
            effect["decision_owner"], "affected_player",
            "each affected player decides for themselves"
        );
        assert_eq!(spec["review"]["implementation_status"], "in_progress");
        assert!(
            spec["review"]["unresolved_fields"]
                .as_array()
                .is_some_and(|fields| fields.is_empty()),
            "the affected-player resolution order is settled by the B6 V12 rule"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E167 contract");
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
        assert!(contract.contains(&"E167-play"), "E167-play must stay");
        assert!(
            contract.contains(&"E167-other-sheep"),
            "E167-other-sheep must stay"
        );
        assert!(
            contract.contains(&"E167-other-food"),
            "E167-other-food must stay"
        );
    }

    #[test]
    fn e167_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the verified presets chain:
        // the registered game set must therefore contain E167.
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E167 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        assert_eq!(collected.kind, CardKind::Occupation);
        let set = crate::cards::card_set_for_game(3, true);
        let card = set
            .definition(CARD)
            .expect("E167 must join the game card set");
        assert_eq!(card.effects, card_definition().effects);
    }
}
