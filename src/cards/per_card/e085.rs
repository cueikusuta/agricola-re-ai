// E085 皮なめし職人 (Master Tanner) - per-card definition (Issue #2860, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E085 皮なめし職人 (Master Tanner).
///
/// Two effects:
/// 1. When converting a boar or cattle to food, the owner may place 1 of that
///    food on this card. Executed at every engine conversion site
///    (`harvest::feed_animals`, `place_animals` cook plans and the
///    `FreeAction::CookAnimal` free action) via
///    `d_round_and_cooking_ops::e085_placement_allowance`; the printed
///    「〜置いてもよい」 is resolved as: place while the card's food is still
///    below the owner's physical room count (placements at or above the
///    threshold have no printed effect, and the threshold is re-reached after
///    building more rooms — the BGA wiki reading).
/// 2. While the food on this card equals the owner's physical room count, this
///    card is a room for 1 person: a live condition checked by
///    `Player::e085_counts_as_room` inside `Player::housing_capacity`
///    (spec effect snapshot `live_state`, not a permanent latch).
///
/// Spec: data/bga-card-specs/E085.json, test contract:
/// data/bga-card-tests/E085.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E085".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::ConvertAnimalToFoodBoar,
            CardEffect::ConvertAnimalToFoodCattle,
            CardEffect::CheckCardBecomesRoom,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};

    const CARD: &str = "E085";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E085.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E085.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e085_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E085");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::ConvertAnimalToFoodBoar, CardEffect::ConvertAnimalToFoodCattle, CardEffect::CheckCardBecomesRoom] =>
                {}
            other => panic!("unexpected E085 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E085 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "皮なめし職人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = &spec["effects"];
        assert_eq!(
            effects.as_array().map(|a| a.len()),
            Some(3),
            "E085 should have 3 effects"
        );
        assert_eq!(effects[0]["trigger"], "convert_animal_to_food");
        assert_eq!(effects[0]["conditions"][0]["predicate"], "animal_is");
        assert_eq!(effects[0]["conditions"][0]["params"]["type"], "boar");
        assert_eq!(effects[1]["trigger"], "convert_animal_to_food");
        assert_eq!(effects[1]["conditions"][0]["predicate"], "animal_is");
        assert_eq!(effects[1]["conditions"][0]["params"]["type"], "cattle");
        assert_eq!(effects[2]["trigger"], "check_card_becomes_room");
        assert_eq!(spec["review"]["implementation_status"], "not_started");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E085 contract");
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
        for required in [
            "E085-normal",
            "E085-becomes-room",
            "E085-boar-only",
            "E085-cattle-only",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e085_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain E085 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E085 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            match card.effects.as_slice() {
                [CardEffect::ConvertAnimalToFoodBoar, CardEffect::ConvertAnimalToFoodCattle, CardEffect::CheckCardBecomesRoom] =>
                    {}
                other => panic!("unexpected registered E085 effects: {other:?}"),
            }
        }
    }
}
