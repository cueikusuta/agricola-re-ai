// C053 三つ足やかん (Gypsy's Crock) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source for this card; `:鍋:` is the pot icon):
//   「:鍋:進歩を使って品物2つを同時に食料に変えるたび、追加で食料1を得る。」
// Each time the owner uses a cooking improvement (pot-icon improvement:
// Fireplace, Cooking Hearth, or a cooking minor improvement such as A060
// Oriental Fireplace) to simultaneously convert 2 goods into food, gain 1
// additional food. Goods includes animals, and baking bread on a cooking
// improvement counts as converting goods to food (Unofficial Compendium
// v4.1 Fireplace / Cooking Hearth / A060 notes, recorded in the spec JSON;
// the same reading is recorded in docs/rule-decisions.md 2026-12-13).
//
// Cost: 2 clay, 0 prerequisites, 1 printed point, stays in the played area.
// Spec data/bga-card-specs/C053.json (bga_checked; implementation_status
// stays in_progress while same-turn aggregation is still per cooking-improvement use)
// and contract data/bga-card-tests/C053.json.
//
// Mechanism: the printed grant is engine-level, so this definition carries
// `effects: vec![]` on purpose (the D056 屠畜場 / B029 料理教室 pattern;
// scripts/card_impl_diff.py keeps C053 in ENGINE_WIRED_EFFECTS for exactly
// this shape). `d_round_and_cooking_ops::apply_gypsy_crock_bonus` grants
// floor(goods_converted / 2) food per single use of a cooking improvement
// (one per pair converted at the same time), fired from every
// cooking-conversion route:
// - the anytime animal cook (`FreeAction::CookAnimal`, src/engine/anytime.rs)
//   and the anytime vegetable conversion at a fireplace rate
//   (`FreeAction::ConvertCrop` with rate > 1; raw 1:1 conversions never
//   count because no cooking improvement was used),
// - cooking while accommodating market or card animals (`place_animals`
//   with `plan.cook`, src/engine/animals.rs),
// - paying an animal play cost by cooking (`pay_animal_play_cost`,
//   src/field_sow_occ_ops.rs),
// - bread baking on a cooking improvement (`bake_allocated`,
//   src/engine/baking.rs; grain baked on an oven never counts, because the
//   printed card requires a cooking improvement),
// - the harvest feeding phase (src/harvest.rs `feed`: fireplace-rate
//   vegetables and slaughtered animals form one batch, and the bonus joins
//   the feeding yield before begging markers, like the D056 bonus).
// The 2026-12-27 user-approved ruling counts cooking-improvement conversions
// in the same turn as one batch and all feeding-phase conversions as one
// batch. Since 2026-12-28 the engine accumulates same-turn conversions in
// Player.special_ops and grants only the incremental pair bonus; behavior is
// pinned by
// tests/c053_gypsy_crock.rs (contract C053-normal / C053-one-good /
// C053-bake-plus-cook) and the helper tests below.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); verified_band_c_cards() chains it through its
// `starts_with('C')` filter (the C069/C016 shape), so the registered pools
// collect the card exactly once.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C053 三つ足やかん (Gypsy's Crock).
///
/// Minor improvement, cost 2 clay, no prerequisite, 1 printed point, and the
/// played-area destination. The printed cooking-conversion grant is applied
/// at the engine's conversion sites (see the file header), so the effect
/// vector stays empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C053".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus;
    use crate::model::{Good, Player};

    const CARD: &str = "C053";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C053.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C053.json"
    ));

    fn c053_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c053_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the grant is applied at the engine cooking-conversion sites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C053 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 2 }])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["effects"][0]["trigger"], "after_cooking_conversion");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "cooking_conversion_goods"
        );
        // The 2026-12-27 batching ruling is implemented and tested.
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C053 contract");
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
            "C053-normal",
            "C053-one-good",
            "C053-bake-plus-cook",
            "C053-same-turn-batch",
            "C053-timing-pending",
        ] {
            assert!(contract.contains(&required), "{required} must stay in contract");
        }
    }

    #[test]
    fn c053_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(); verified_band_c_cards() chains the
    // C-prefixed slice into the default registry, so the registered game set
    // must contain C053 at every player count, exactly once.
    #[test]
    fn c053_is_collected_into_the_game_card_set_through_band_c() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("C053 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 2)]);
            assert_eq!(card.points, 1);
        }

        let in_band_c: Vec<_> = verified_band_c_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(
            in_band_c.len(),
            1,
            "band C chains exactly one C053 (no duplicate literal in band_c.rs)"
        );
        assert_eq!(in_band_c[0].cost, vec![(Good::Clay, 2)]);
        assert!(in_band_c[0].effects.is_empty());
    }

    // ---------------- cost / prerequisite legality ----------------

    /// The printed cost is 2 clay and there is no prerequisite: any round is
    /// legal once the clay is in stock.
    #[test]
    fn c053_needs_two_clay_and_no_prerequisite() {
        let set = c053_set();
        let card = set.definition(CARD).expect("C053 in set");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Clay, 2);
        assert!(
            can_play(&set, card, &player, 1, 0),
            "round 1 is legal with 2 clay"
        );
        assert!(
            can_play(&set, card, &player, 14, 0),
            "round 14 is legal with 2 clay"
        );

        let poor = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &poor, 1, 0),
            "the printed 2 clay cost is required"
        );
    }

    // ---------------- engine-level grant (contract C053-normal, C053-bake-plus-cook) ----------------

    /// The cooking-conversion bonus the engine routes apply: +1 food per
    /// pair of goods converted in one simultaneous batch, for the card
    /// owner only. tests/c053_gypsy_crock.rs drives the same helper through
    /// the real cook/bake/feed routes.
    #[test]
    fn c053_conversion_batch_grants_one_extra_food_per_pair() {
        let mut owner = Player::new(0, 0);
        assert_eq!(
            apply_gypsy_crock_bonus(&mut owner, 2),
            0,
            "no played card, no bonus"
        );
        owner.played_cards.push(CARD.to_owned());

        for (goods, expected) in [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2)] {
            owner.special_ops.c053_cooking_goods_this_turn = 0;
            assert_eq!(
                apply_gypsy_crock_bonus(&mut owner, goods),
                expected,
                "one batch of {goods} goods grants floor({goods}/2)"
            );
        }
        assert_eq!(owner.supply.food, 6);

        // Separate calls inside one turn accumulate into one batch. Reset the
        // per-turn total to zero first, then convert 1 + 1 goods via two uses.
        owner.special_ops.c053_cooking_goods_this_turn = 0;
        assert_eq!(apply_gypsy_crock_bonus(&mut owner, 1), 0);
        assert_eq!(
            apply_gypsy_crock_bonus(&mut owner, 1),
            1,
            "two separate single-good uses in the same turn form one pair"
        );
        assert_eq!(owner.supply.food, 7);
        assert_eq!(owner.special_ops.c053_cooking_goods_this_turn, 2);

        let mut stranger = Player::new(1, 0);
        assert_eq!(
            apply_gypsy_crock_bonus(&mut stranger, 4),
            0,
            "only the card owner gains the extra food"
        );
        assert_eq!(stranger.supply.food, 0);
    }
}
