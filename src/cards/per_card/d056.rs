// D056 屠畜場 (Fatstock Stretcher) - per-card definition (Issue #3113, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// transcription, in our own words): whenever a cooking improvement (鍋進歩,
// the pot-icon fireplace / cooking hearth set) converts a sheep or wild boar
// into food, gain 1 additional food per conversion. Cattle conversions and
// discards without a cooking improvement never qualify.
//
// Cost: 1 wood, 0 printed points, no prerequisite; playable at 2/3/4 players
// (ledger row D056, BGA wiki agricola.cloudfree.jp/?p=2865). The card stays
// in the owner's played area (Issue #715: only minor improvements 001-009
// are traveling cards).
//
// The definition carries `effects: vec![]` on purpose: the printed grant runs
// at the engine's cooking-conversion sites via
// `d_round_and_cooking_ops::apply_slaughterhouse_bonus` — the anytime cook
// (`FreeAction::CookAnimal`), cooking while accommodating market or card
// animals (`place_animals` with `plan.cook`), and the harvest feeding
// slaughter (`feed_animals`); all three require a cooking improvement (same
// engine-level pattern as D036). `ENGINE_WIRED_EFFECTS` in
// scripts/card_impl_diff.py records that citation, so the empty vector is
// reported as the informational `effect-wired-outside-definition` finding,
// not a hard gap. Full behaviour is pinned by the protected
// tests/d056_slaughterhouse.rs.
//
// Wave 2 moved the canonical definition here from the literal that used to
// sit in `verified_band_d_cards` (src/cards/band_d.rs). Protected
// tests/d056_slaughterhouse.rs still builds its play sets from that band
// function, so the band vector projects this per-card definition instead of
// keeping a second literal (the D009 projection pattern in presets.rs
// `verified_exchange_cards`); values are identical, so registry chapters,
// deal pools and seeded deals are unchanged. The default registry receives
// the definition through the band-D vector and through
// `verified_band_a_cards`' per-card chain; `merge_card_variants` groups by
// external id and player count, so it registers D056 exactly once.
//
// Spec: data/bga-card-specs/D056.json (bga_checked); contract cases:
// data/bga-card-tests/D056.json (`D056-cost-prereq`,
// `D056-sheep-conversion-food`).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D056 屠畜場 (Fatstock Stretcher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D056".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardKind, CardSet};
    use crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus;
    use crate::model::{Animal, Player};

    const ID: &str = "D056";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D056.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D056.json"
    ));

    fn d056_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------
    #[test]
    fn d056_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D056");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(crate::model::Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // The grant is engine-wired, so the vocabulary vector stays empty
        // (see the module comment; the report calls this out informationally).
        assert!(definition.effects.is_empty());

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D056 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_cooking_conversion");
        assert_eq!(effect["conditions"][0]["predicate"], "converted_animal_in");
        assert_eq!(
            effect["conditions"][0]["params"]["animals"],
            serde_json::json!(["sheep", "boar"])
        );
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(effect["steps"][0]["params"]["good"], "food");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "none");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("D056 contract");
        let cases: Vec<&str> = contract["cases"]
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        for required in ["D056-cost-prereq", "D056-sheep-conversion-food"] {
            assert!(cases.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn d056_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        // The band-D vector projects this file's definition, so the registry
        // keeps cataloguing D056 with identical values.
        let band_projection = crate::cards::verified_band_d_cards()
            .into_iter()
            .find(|definition| definition.id == ID)
            .expect("D056 projected into verified_band_d_cards");
        assert_eq!(band_projection, card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("D056 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "D056 is dealt at {players} players"
            );
        }
    }

    // ---------------- engine-level grant smoke ----------------
    // Full cooking-route behaviour is pinned by the protected
    // tests/d056_slaughterhouse.rs; this smoke keeps the wiring citation
    // honest for the per-card definition: +1 food per sheep or wild boar
    // converted by the owner, never for cattle or non-owners.
    #[test]
    fn d056_engine_grant_pays_one_food_per_sheep_or_boar_conversion() {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(ID.to_owned());
        let before = owner.supply.food;
        assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Sheep, 2), 2);
        assert_eq!(owner.supply.food, before + 2, "1 food per converted sheep");
        assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Boar, 1), 1);
        assert_eq!(owner.supply.food, before + 3, "1 food per converted boar");
        // Cattle conversions never qualify.
        assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Cattle, 3), 0);
        assert_eq!(owner.supply.food, before + 3);

        let mut bystander = Player::new(1, 0);
        let bystander_before = bystander.supply.food;
        assert_eq!(
            apply_slaughterhouse_bonus(&mut bystander, Animal::Sheep, 2),
            0,
            "non-owners never qualify"
        );
        assert_eq!(bystander.supply.food, bystander_before);
    }

    // The card set built from this file alone resolves the definition.
    #[test]
    fn d056_set_resolves_the_definition() {
        assert_eq!(d056_set().definition(ID).cloned(), Some(card_definition()));
    }
}
