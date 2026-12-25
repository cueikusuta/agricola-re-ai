// C016 畑の柵 (Field Fences) - per-card definition (Issue #3329).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C016 畑の柵 (Field Fences).
///
/// Minor improvement, cost 2 food, no prerequisite, 0 printed points
/// (ledger row C016, data/bga-card-specs/C016.json). Printed body (ledger
/// `card_text`, cross-checked against the BGA wiki page ?p=3073): the owner
/// may immediately take one Build Fences action, and during that action
/// fence segments bordering a field tile cost no wood.
///
/// Timing note: the printed action is optional (「行ってもよい」;
/// `effects[0].optional` corrected to `true` in docs/rule-decisions.md,
/// Compendium v4.1 / BGA wiki). The shared engine vocabulary expresses the
/// discount as the one-shot `PassiveRule::FreeFieldFencesOnce` flag: playing
/// the card arms `Player::free_field_fences_once`, and the next fencing
/// action (src/engine/fencing.rs) builds field-adjacent segments for free
/// and consumes the flag. The immediate-action prompt itself is not opened
/// as a separate pending decision; the discount semantics (field-adjacent
/// segments free, exactly one fencing action) are the existing mechanism
/// this card migrated onto.
/// Spec: data/bga-card-specs/C016.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C016".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::FreeFieldFencesOnce,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, verified_band_c_cards,
        verified_basic_card_set, CardSet,
    };
    use crate::engine::build_pastures_with_plan;
    use crate::model::{Player, Tile};

    fn c016_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Plays C016 through the canonical legacy `cards::play` path (the same
    /// path the presets passive test activated the inline definition
    /// through): pays the cost, applies the passive, moves the card to the
    /// played area.
    fn play_c016(player: &mut Player) -> Result<(), String> {
        let set = c016_set();
        let mut hand = vec!["C016".to_string()];
        play(
            &set,
            &mut hand,
            player,
            "C016",
            CardKind::MinorImprovement,
            1,
            0,
        )
    }

    #[test]
    fn c016_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C016");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 2)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::FreeFieldFencesOnce,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c016_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must be collected exactly once and reach the default registry and
        // the full game catalog through verified_band_c_cards' C chain.
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == "C016")
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert!(verified_band_c_cards().iter().any(|card| card.id == "C016"));
        assert!(card_set_for_game(2, true).definition("C016").is_some());
        // C-deck cards stay out of the built-in A/B two-player preset.
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition("C016").is_none());
    }

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/C016.json`: 2-food cost, no prerequisite, 0
    /// points, played-area destination, and the optional immediate
    /// Build Fences step with free field-adjacent segments. The optional
    /// flag follows docs/rule-decisions.md (Compendium v4.1 / BGA wiki
    /// ?p=3073 corrected `effects[0]` from forced to optional) and the
    /// ledger card_text 「行ってもよい」.
    #[test]
    fn c016_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let spec_path = root.join("data").join("bga-card-specs").join("C016.json");
        let text = std::fs::read_to_string(&spec_path).expect("read C016 spec JSON");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C016 spec is valid JSON");
        assert_eq!(spec["card_id"], "C016");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "畑の柵");
        assert_eq!(spec["play"]["cost"][0]["good"], "food");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(spec["play"]["prerequisites"].as_array().map(Vec::len), Some(0));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0]["optional"], true);
        assert_eq!(effects[0]["decision_owner"], "owner");
        let params = &effects[0]["steps"][0]["params"];
        assert_eq!(params["kind"], "build_fences_now");
        assert_eq!(params["free_fences_adjacent_to_fields"], true);

        // The test contract carries the normal / zero-adjacent / cost cases
        // this file's behavior tests below pin at the engine level.
        let contract_path = root.join("data").join("bga-card-tests").join("C016.json");
        let text = std::fs::read_to_string(&contract_path).expect("read C016 test contract");
        let contract: serde_json::Value =
            serde_json::from_str(&text).expect("C016 contract is valid JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract carries cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(case_ids, vec!["C016-normal", "C016-zero-adjacent", "C016-cost"]);
    }

    /// Contract C016-cost: playing pays exactly 2 food, arms the one-shot
    /// field-fence discount, and the card stays in the played area for its
    /// printed 0 points.
    #[test]
    fn c016_play_pays_two_food_and_arms_the_discount() {
        let mut player = Player::new(0, 0);
        player.supply.food = 5;
        play_c016(&mut player).expect("C016 play should succeed with 2 food");
        assert_eq!(player.supply.food, 3, "food_delta -2 (C016-cost)");
        assert!(player.free_field_fences_once, "the one-shot flag is armed");
        assert_eq!(player.played_cards, vec!["C016".to_string()]);
        assert_eq!(player.card_points, 0, "printed points are 0");
    }

    #[test]
    fn c016_cannot_be_played_without_two_food() {
        let mut player = Player::new(0, 0);
        player.supply.food = 1;
        assert!(play_c016(&mut player).is_err());
        assert_eq!(player.supply.food, 1, "nothing is paid on a failed play");
        assert!(!player.free_field_fences_once);
        assert!(player.played_cards.is_empty());
    }

    /// Contract C016-normal at the engine level: with a field tile at cell
    /// 12, fencing cells 13/14 builds 6 segments, the segment bordering the
    /// field is free, so 5 wood is paid; the flag is consumed, and a second
    /// fencing action (cells 7/8, where cell 7 also borders the field at
    /// 12) pays full price for all 5 of its new segments.
    #[test]
    fn c016_field_adjacent_fences_are_free_once() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        player.supply.wood = 20;
        player.farm[12].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play_c016(&mut player).expect("C016 play should succeed");
        assert!(player.free_field_fences_once);

        build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None)
            .expect("fencing 13/14 should succeed");
        assert_eq!(
            player.supply.wood, 15,
            "6 segments, the field-bordering one free: wood_delta -5"
        );
        assert_eq!(player.fences.len(), 6);
        assert!(!player.free_field_fences_once, "flag is consumed");

        build_pastures_with_plan(&mut player, &[vec![7, 8]], None, None)
            .expect("fencing 7/8 should succeed");
        assert_eq!(
            player.supply.wood, 10,
            "one-shot: the second fencing pays for all 5 new segments"
        );
        assert_eq!(player.fences.len(), 11);
    }

    /// Contract C016-zero-adjacent: with no field tile on the farm, the
    /// armed discount saves nothing — every segment costs its normal wood —
    /// and the flag is still consumed by that fencing action.
    #[test]
    fn c016_zero_adjacent_fences_all_cost_wood() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        player.supply.wood = 20;
        play_c016(&mut player).expect("C016 play should succeed");

        build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None)
            .expect("fencing 13/14 should succeed");
        assert_eq!(
            player.supply.wood, 14,
            "no field-adjacent segment: all 6 segments paid"
        );
        assert_eq!(player.fences.len(), 6);
        assert!(!player.free_field_fences_once, "flag is consumed");
    }
}
