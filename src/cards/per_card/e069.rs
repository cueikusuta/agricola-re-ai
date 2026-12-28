// E069 スイカ畑 (Melon Patch) - per-card definition (Issue #2386).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, re-checked against
// the third-party BGA wiki page for E069 on 2026-12-25; unofficial source,
// not Lookout):
//   「このカードは野菜のみをまくことができる畑である。このカードから最後の
//     野菜を収穫するたびに、畑1を耕すことができる。」
// (This card is a field where only vegetables may be sown. Each time you
// harvest the last vegetable from this card, you may plow 1 field.)
//
// Ledger columns (authoritative transcription): minor improvement, cost none,
// prerequisite 職業2 (`CardRequirement::MinimumOccupations(2)`), 0 printed
// points. `data/bga-card-specs/E069.json` agrees, and the test contract is
// `data/bga-card-tests/E069.json` (E069-nonlast-vegetable-no-plow,
// E069-last-vegetable-plow-optional, E069-decline-optional-plow).
//
// Implementation map:
// - the printed prerequisite is the `Prerequisite` effect below;
// - the played card itself is ONE vegetable-only virtual field
//   (`CardFieldSpec::vegetable_only`: counts/plants as 1, vegetables only,
//   vegetable stack sizes), registered exactly once per play in
//   `card_zones::play_from_hand_in_round` - the same funnel as C070 レタス畑,
//   so every engine play path (action-space arms and granted-action
//   resolvers) installs it before any later Sow can address it. Grain and
//   other crops are rejected by the shared `card_field` spec, and end-game
//   field-tile points do not double-count the virtual field
//   (`is_farmyard_tile == false`; the card prints 0 points itself);
// - harvesting the LAST vegetable from this card lets the owner plow exactly
//   one farmyard cell, at their choice (`FeedingPlan::e069_plow_field`,
//   frozen with the other field-phase choices and answered through the
//   harvest feeding plan). The hook lives inline in
//   `harvest::Game::harvest_fields_for_plans` next to the E068/E072 card-field
//   hooks because the shared `card_field` infrastructure has no `CardEffect`
//   vocabulary yet. A non-last vegetable, another card field, and a
//   non-harvest removal never plow; accepting with an illegal cell fails
//   closed instead of plowing the first free cell.
//
// Spec: data/bga-card-specs/E069.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for E069 スイカ畑 (Melon Patch).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E069".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardKind, CardRequirement, CardSet,
        PostPlayDestination,
    };
    use crate::harvest::{FeedSource, FeedingPlan};
    use crate::model::{Config, Game};

    const CARD: &str = "E069";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E069.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E069.json"
    ));

    fn e069_game() -> Game {
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![card_definition()]));
        game
    }

    /// Play E069 through the shared play funnel (the engine path every play
    /// arm and granted-action resolver uses) so the virtual field is
    /// registered exactly as in a real game.
    fn play_e069(game: &mut Game) {
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};

        game.cards.hands[0] = vec![CARD.to_owned()];
        let round = game.public.round;
        let mut improvement_market = Vec::new();
        let mut ctx = CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut improvement_market,
        };
        play_from_hand_in_round(&mut ctx, 0, CARD, round).expect("E069 play resolves");
    }

    fn e069_field(game: &Game) -> &crate::card_field::CardField {
        game.public.players[0]
            .card_fields
            .iter()
            .find(|field| field.spec.card_id == CARD)
            .expect("E069 card field is registered")
    }

    fn plans_for_two(plan: FeedingPlan) -> Vec<FeedingPlan> {
        vec![plan, FeedingPlan::default()]
    }

    fn sow_card_vegetables(game: &mut Game, remaining: u8) {
        crate::card_field::resow_card_field_free(
            &mut game.public.players[0],
            CARD,
            0,
            crate::card_field::CardFieldCrop::Vegetable,
        )
        .expect("E069 vegetable stack");
        game.public.players[0].card_fields[0].slots[0]
            .as_mut()
            .expect("slot sown")
            .remaining = remaining;
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e069_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![], "the printed cost is none");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![crate::cards::CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            }],
            "the printed prerequisite is 職業2; the field and plow hooks live in \
             card_zones/harvest because the card-field vocabulary has no CardEffect yet"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E069 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "スイカ畑");
        assert_eq!(spec["identity"]["name_en"], "Melon Patch");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 2 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let effects = spec["effects"].as_array().expect("two effects");
        assert_eq!(effects.len(), 2, "card_as_field plus last-vegetable plow");
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[0]["steps"][0]["operation"], "modify_capacity");
        assert_eq!(
            effects[0]["steps"][0]["params"]["sowable"],
            serde_json::json!(["vegetable"])
        );
        assert_eq!(effects[1]["trigger"], "harvest_field_phase");
        let conditions = effects[1]["conditions"].as_array().expect("conditions");
        assert_eq!(conditions.len(), 2);
        assert_eq!(conditions[0]["predicate"], "field_is");
        assert_eq!(conditions[1]["predicate"], "harvested_last_vegetable");
        assert_eq!(effects[1]["steps"][0]["operation"], "plow_field");
        assert_eq!(effects[1]["optional"], true);
        assert_eq!(effects[1]["decision_owner"], "owner");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E069 contract");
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
            "E069-nonlast-vegetable-no-plow",
            "E069-last-vegetable-plow-optional",
            "E069-decline-optional-plow",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e069_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the verified presets chain.
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E069 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E069 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects,
                vec![crate::cards::CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                }]
            );
        }
    }

    // ---------------- play registration ----------------

    #[test]
    fn e069_play_registers_one_vegetable_only_card_field_exactly_once() {
        use crate::card_field::{CardFieldCrop, SowHarvestLike};

        let mut game = e069_game();
        play_e069(&mut game);

        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec![CARD.to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = e069_field(&game);
        assert_eq!(field.spec.card_id, CARD);
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 1);
        assert_eq!(field.spec.allowed_crops, vec![CardFieldCrop::Vegetable]);
        assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::LikeVegetable);
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None]);

        // A duplicate registration fails closed (the deck holds one copy).
        assert!(crate::card_field::register_card_field(
            &mut game.public.players[0],
            crate::card_field::CardFieldSpec::vegetable_only(CARD),
        )
        .is_err());
    }

    /// Only vegetables may be sown on the card field: a grain planting is
    /// rejected before anything is paid, exactly like C070 レタス畑.
    #[test]
    fn e069_grain_is_rejected_but_vegetables_sow_like_vegetables() {
        use crate::card_field::{sow_card_field, CardFieldCrop};
        use crate::engine::{can_sow, card_field_sow_cell, sow, Plant};
        use crate::model::Crop;

        let mut game = e069_game();
        play_e069(&mut game);
        let cell = card_field_sow_cell(0, 0);

        let p = &mut game.public.players[0];
        assert!(!can_sow(p), "no seed in supply keeps Sow unavailable");
        p.supply.grain = 1;
        assert!(
            !can_sow(p),
            "grain cannot be sown on the vegetable-only card field"
        );
        let grain = Plant {
            cell,
            crop: Crop::Grain,
            extra: false,
        };
        assert!(sow(p, &[grain]).is_err());
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);

        p.supply.grain = 0;
        p.supply.vegetable = 1;
        assert!(can_sow(p));
        let vegetable = Plant {
            cell,
            crop: Crop::Vegetable,
            extra: false,
        };
        sow(p, &[vegetable]).expect("E069 vegetable sow resolves");
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(
            p.card_fields[0].slots[0]
                .expect("card field sown")
                .remaining,
            2,
            "LikeVegetable places 2"
        );
        assert!(sow_card_field(p, CARD, 0, CardFieldCrop::Grain, false).is_err());
    }

    // ---------------- harvest hook (contract cases) ----------------

    /// Contract case `E069-nonlast-vegetable-no-plow`: harvesting one of two
    /// vegetables leaves one on the card and plows nothing, even when the plan
    /// asked for the plow.
    #[test]
    fn e069_nonlast_vegetable_no_plow() {
        let mut game = e069_game();
        play_e069(&mut game);
        sow_card_vegetables(&mut game, 2);
        let plan = FeedingPlan {
            e069_plow_field: Some(11),
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 1, "the harvested vegetable arrives");
        assert_eq!(
            p.card_fields[0].slots[0].expect("vegetable left").remaining,
            1
        );
        assert_eq!(
            p.farm_fields(),
            0,
            "no field is plowed for a non-last harvest"
        );
    }

    /// Contract case `E069-last-vegetable-plow-optional`: harvesting the last
    /// vegetable lets the owner plow the chosen legal cell.
    #[test]
    fn e069_last_vegetable_plow_optional() {
        let mut game = e069_game();
        play_e069(&mut game);
        sow_card_vegetables(&mut game, 1);
        let plan = FeedingPlan {
            e069_plow_field: Some(11),
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);
        assert_eq!(p.farm_fields(), 1, "exactly one field is plowed");
        assert!(
            matches!(
                p.farm[11].tile,
                crate::model::Tile::Field { crop: None, .. }
            ),
            "the plow lands on the cell the owner named"
        );
    }

    /// Contract case `E069-decline-optional-plow`: declining leaves the farm
    /// untouched (the harvest itself still happens).
    #[test]
    fn e069_decline_optional_plow() {
        let mut game = e069_game();
        play_e069(&mut game);
        sow_card_vegetables(&mut game, 1);

        game.harvest_fields_with_plan(&plans_for_two(FeedingPlan::default()))
            .expect("harvest field phase");

        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);
        assert_eq!(p.farm_fields(), 0, "declining plows nothing");
    }

    /// The trigger is the LAST vegetable harvested FROM THIS CARD: emptying
    /// another card field never plows.
    #[test]
    fn e069_other_card_field_last_vegetable_does_not_plow() {
        let mut game = e069_game();
        play_e069(&mut game);
        {
            let p = &mut game.public.players[0];
            crate::card_field::register_card_field(
                p,
                crate::card_field::CardFieldSpec::vegetable_only("fixture-veg-field"),
            )
            .expect("fixture card field");
            crate::card_field::resow_card_field_free(
                p,
                "fixture-veg-field",
                0,
                crate::card_field::CardFieldCrop::Vegetable,
            )
            .expect("fixture vegetable");
            p.card_fields[1].slots[0].as_mut().unwrap().remaining = 1;
        }
        let plan = FeedingPlan {
            e069_plow_field: Some(11),
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 1, "the other card field yielded it");
        assert_eq!(p.farm_fields(), 0);
        assert_eq!(p.card_fields[1].slots, vec![None]);
    }

    /// A non-harvest removal of the last vegetable is not the printed trigger.
    #[test]
    fn e069_card_effect_removal_does_not_plow() {
        let mut game = e069_game();
        play_e069(&mut game);
        sow_card_vegetables(&mut game, 1);

        let event = crate::card_field::remove_from_card_field(
            &mut game.public.players[0],
            CARD,
            0,
            1,
            crate::card_field::CardFieldRemovalCause::CardEffect,
        )
        .expect("card-effect removal");

        assert!(event.removed_last_good);
        assert_eq!(game.public.players[0].farm_fields(), 0);
        assert_eq!(game.public.players[0].card_fields[0].slots, vec![None]);
    }

    /// An illegal plow cell is refused instead of silently falling back to the
    /// first free farmyard cell.
    #[test]
    fn e069_illegal_plow_cell_fails_closed() {
        let mut game = e069_game();
        play_e069(&mut game);
        sow_card_vegetables(&mut game, 1);
        // Cell 1 already holds a field, so it is not a legal plow site.
        crate::engine::plow_at(&mut game.public.players[0], 1, true).expect("first field");
        let plan = FeedingPlan {
            e069_plow_field: Some(1),
            ..FeedingPlan::default()
        };

        let error = game
            .harvest_fields_with_plan(&plans_for_two(plan))
            .expect_err("an occupied cell is not a legal plow site");
        assert!(error.contains("field needs empty tile"), "{error}");
        assert_eq!(game.public.players[0].farm_fields(), 1);
    }

    /// The plow requires the printed card, like every other plan-driven hook.
    #[test]
    fn e069_plan_without_the_played_card_fails_closed() {
        // The definition is in the card set but the owner never played it.
        let mut game = e069_game();
        let plan = FeedingPlan {
            e069_plow_field: Some(11),
            ..FeedingPlan::default()
        };

        let error = game
            .harvest_fields_with_plan(&plans_for_two(plan))
            .expect_err("no played E069, no plow");
        assert!(
            error.contains("e069 plow requires a played E069"),
            "{error}"
        );
    }

    /// The plan field is omitted from the serialized plan while declined so
    /// pending decisions stamped before it existed stay byte-identical, and a
    /// chosen cell round-trips through JSON (the Web answer shape).
    #[test]
    fn e069_plow_choice_is_serde_stable() {
        let declined = serde_json::to_value(FeedingPlan::default()).expect("serialize");
        assert!(declined.get("e069_plow_field").is_none(), "{declined}");

        let accepted = FeedingPlan {
            e069_plow_field: Some(7),
            ..FeedingPlan::default()
        };
        let value = serde_json::to_value(&accepted).expect("serialize");
        assert_eq!(value["e069_plow_field"], 7);
        let restored: FeedingPlan = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, accepted);

        assert!(FeedingPlan {
            e069_plow_field: Some(crate::model::FARM_CELLS),
            ..FeedingPlan::default()
        }
        .validate()
        .is_err());
        // The feeding order stays valid for both the accepted and declined shape.
        assert!(accepted.validate().is_ok());
    }

    /// The default feeding plan (what the AI and the untouched Web form submit)
    /// declines the optional plow.
    #[test]
    fn e069_default_plan_declines() {
        let plan = FeedingPlan::default();
        assert_eq!(plan.e069_plow_field, None);
        assert_eq!(plan.priorities, FeedSource::ALL.to_vec());
        assert!(
            crate::cards::card_set_for_game(2, true)
                .definition(CARD)
                .is_some(),
            "the card stays in the distribution pool"
        );
    }
}
