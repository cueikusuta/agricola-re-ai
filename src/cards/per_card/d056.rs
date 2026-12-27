// D056 屠畜場 (Fatstock Stretcher) - per-card definition (Issue #3113, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source named by the Issue; `:鍋:` is the pot icon):
//   「:鍋:進歩で羊か猪を食料に換えるたび、追加で食料1を得る。」
// Each time a cooking improvement converts a sheep or wild boar into food,
// the owner gains 1 additional food per converted animal. Cattle and
// discards without a cooking improvement never trigger.
//
// Rulings checked 2026-12-25 (sources and official/unofficial status recorded
// per AGENTS.md item 3; no D056-specific official Lookout FAQ entry exists, so
// the printed text stays the primary source):
// - Primary (official printed text, the ledger `card_text` above): only a
//   *cooking (pot-icon) improvement* conversion counts, only sheep/wild boar
//   count, and the 1 food is gained 「たび」 — i.e. per conversion of an
//   animal, not per action.
// - Unofficial, corroborating (mirror of the printed English card): the
//   Unofficial Agricola Revised Edition Compendium v4.1
//   (https://techhenzy.com/agricola-revised-edition-unofficial-compendium/,
//   mirrored at https://www.scribd.com/document/749914746, page dated
//   2024-01-10) prints "Each time you turn a sheep or wild boar into food
//   using a cooking improvement, you get 1 additional food." — the same
//   scope as the ledger text.
// - Unofficial, corroborating the per-animal reading: that compendium's
//   Fireplace ruling ("you can convert any quantity of animals and
//   vegetables to food at the same time") plus the Japanese Unofficial
//   Agricola Compendium summary based on v8.0
//   (https://shiwehi.com/boardgame/agricola/agricola_rule.pdf, dated
//   2019-11-30), which records for the analogous pot-icon cards
//   三つ足やかん 「4つの品物を食料に換えると追加で食料2を」 and スパイス
//   「複数個の野菜を同時に食料に換えた場合、野菜1つごとに食料1を得る」:
//   every converted item counts, so D056 pays 1 food per converted animal.
// - Unofficial (scope exclusion): the Unofficial Agricola Compendium
//   (https://reedstonefood.com/agricola/compendium.html, Meat Seller note 4)
//   states "Ovens are not a cooking improvement". Clay/Stone Oven
//   conversions therefore never trigger D056, and without a fireplace or
//   cooking hearth no animal can be cooked at all — which the engine's rate
//   tables (Fireplace2/3 and Hearth4/5 only) already enforce.
// None of the sources contradicts the printed text, so the spec keeps no
// `review.unresolved_fields`. tests/d056_slaughterhouse.rs pins the oven
// exclusion, the per-animal scaling on one action, the cooking-hearth rate
// and the non-owner boundary on top of the per-route coverage below.
//
// Cost: 1 wood, 0 printed points, no prerequisite, stays in the played area
// (Issue #715: only minor improvements 001-009 are traveling cards). Spec
// data/bga-card-specs/D056.json records the same shape and the effect
// trigger `after_cooking_conversion` with predicate
// `converted_animal_in(sheep, boar)`.
//
// Mechanism: the printed grant is engine-level, so this definition carries
// `effects: vec![]` on purpose (same engine-level pattern as D014/D036;
// scripts/card_impl_diff.py keeps D056 in ENGINE_WIRED_EFFECTS for exactly
// this shape). `d_round_and_cooking_ops::apply_slaughterhouse_bonus` /
// `slaughterhouse_bonus_per_animal` fire from every cooking-conversion
// route: the anytime `FreeAction::CookAnimal` (src/engine/anytime.rs),
// cooking while accommodating market or card animals (`place_animals` with
// `plan.cook`, src/engine/animals.rs), paying an animal play cost
// (src/field_sow_occ_ops.rs), and the harvest feeding slaughter
// (`feed_animals`, src/harvest.rs — the bonus joins the conversion yield
// before the owed split, so it can also cover meals). All routes require a
// cooking improvement; behaviour is pinned by tests/d056_slaughterhouse.rs
// (contract D056-sheep-conversion-food) and the helper below.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(). verified_band_d_cards() chains exactly this
// id at its tail (the band-C/C069 shape) because protected
// tests/d056_slaughterhouse.rs builds its play-contract set from that
// function, and verified_band_a_cards() drops D056 by exact id, so the
// registered pools collect the card exactly once. The former band-D
// literal was removed in this change: a second `id: "D056"` literal would
// be a duplicate definition site that
// scripts/audit_card_reachability.py --check rejects.
//
// Spec: data/bga-card-specs/D056.json; contract: data/bga-card-tests/D056.json.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D056 屠畜場 (Fatstock Stretcher).
///
/// Minor improvement, cost 1 wood, no prerequisite, 0 printed points, and
/// the played-area destination. The printed cooking-conversion grant is
/// applied at the engine's conversion sites (see the file header), so the
/// effect vector stays empty by design.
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
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards,
        verified_band_d_cards, CardKind, CardSet, PostPlayDestination,
    };
    use crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus;
    use crate::model::{Animal, Good, Player};

    const CARD: &str = "D056";
    /// The ledger `card_text` the Issue names as the source of truth.
    const PRINTED: &str = ":鍋:進歩で羊か猪を食料に換えるたび、追加で食料1を得る。";
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D056.json"
    ));
    const TESTS: &str = include_str!(concat!(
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
    fn d056_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the grant is applied at the engine cooking-conversion sites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D056 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["effects"][0]["trigger"], "after_cooking_conversion");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "converted_animal_in"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D056 contract");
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
        for required in ["D056-cost-prereq", "D056-sheep-conversion-food"] {
            assert!(contract.contains(&required), "{required} must stay");
        }

        // Contract D056-cost-prereq expects the 1-wood play to be legal, and
        // D056-sheep-conversion-food expects exactly +1 food when a cooking
        // improvement converts one sheep: that is the printed scope the engine
        // hooks implement, so pin the contract expectations here as well.
        for case in tests["cases"].as_array().expect("contract cases") {
            match case["id"].as_str().expect("case id") {
                "D056-cost-prereq" => {
                    assert_eq!(case["setup"]["wood"], 1);
                    assert!(case["expected"]["can_play"].as_bool().unwrap_or(false));
                }
                "D056-sheep-conversion-food" => {
                    let action = &case["action"]["convert_animal_to_food"];
                    assert_eq!(action["animal"], "sheep");
                    assert_eq!(action["via"], "cooking_improvement");
                    assert_eq!(case["expected"]["extra_food_delta"], 1);
                }
                _ => {}
            }
        }
    }

    // The Issue names the ledger `card_text` as the source of truth, so the
    // definition is cross-checked against the D056 ledger row itself (column
    // indices follow the ledger header) and against the printed scope.
    #[test]
    fn d056_definition_matches_the_ledger_card_text() {
        let row = LEDGER.lines().find(|line| line.starts_with("D056,"));
        let row = row.expect("D056 ledger row");
        let columns: Vec<&str> = row.split(',').collect();
        assert_eq!(columns[0], CARD);
        assert_eq!(columns[2], "minor_improvement");
        assert_eq!(columns[6], "wood:1");
        assert_eq!(columns[8], "none");
        assert_eq!(columns[9], "0");
        assert_eq!(columns[27], "tested");
        assert_eq!(columns[32], PRINTED);

        let definition = card_definition();
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // The grant sits at the engine's cooking-conversion sites, so the
        // effect vector is empty by design (see the file header); the scope
        // those sites implement is exactly the printed sentence.
        assert!(definition.effects.is_empty());
        assert!(PRINTED.starts_with(":鍋:"));
        assert!(PRINTED.contains("羊か猪"));
        assert!(PRINTED.contains("追加で食料1"));
        assert!(PRINTED.contains("たび"));
    }

    // Issue #3113 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d056_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(): the registered game set must contain D056
    // at every player count, and band D — not band A — must be the band
    // output that carries it (band A drops the id by exact id).
    #[test]
    fn d056_is_collected_into_the_game_card_set_through_band_d() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D056 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }

        let in_band_d: Vec<_> = verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(
            in_band_d.len(),
            1,
            "band D chains exactly one D056 for its protected consumers"
        );
        assert_eq!(in_band_d[0].cost, vec![(Good::Wood, 1)]);
        assert!(in_band_d[0].effects.is_empty());
        assert!(
            !verified_band_a_cards().iter().any(|card| card.id == CARD),
            "band A must drop D056 so no registered array carries it twice"
        );
    }

    // ---------------- play legality (contract D056-cost-prereq) ----------------

    /// The printed cost is 1 wood and there is no prerequisite: any round
    /// is legal once the wood is in stock.
    #[test]
    fn d056_needs_one_wood_and_no_prerequisite() {
        let set = d056_set();
        let card = set.definition(CARD).expect("D056 in set");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 1);
        assert!(can_play(&set, card, &player, 1, 0), "round 1 is legal");
        assert!(can_play(&set, card, &player, 14, 0), "round 14 is legal");

        let poor = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &poor, 1, 0),
            "the printed 1 wood cost is required"
        );
    }

    // ---------------- engine-level grant (contract D056-sheep-conversion-food) ----------------

    /// The cooking-conversion bonus the engine routes apply: +1 food per
    /// sheep or wild boar for the card owner only; cattle and non-owners
    /// never qualify. tests/d056_slaughterhouse.rs drives the same helpers
    /// through the real cook/feed routes.
    #[test]
    fn d056_sheep_or_boar_conversion_grants_one_extra_food() {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(CARD.to_owned());

        assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Sheep, 1), 1);
        assert_eq!(owner.supply.food, 1);
        assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Boar, 2), 2);
        assert_eq!(owner.supply.food, 3);
        assert_eq!(
            apply_slaughterhouse_bonus(&mut owner, Animal::Cattle, 1),
            0,
            "cattle conversions never grant the bonus"
        );
        assert_eq!(owner.supply.food, 3);

        let mut stranger = Player::new(1, 0);
        assert_eq!(
            apply_slaughterhouse_bonus(&mut stranger, Animal::Sheep, 1),
            0,
            "only the card owner gains the extra food"
        );
        assert_eq!(stranger.supply.food, 0);
    }
}
