// E070 輪作畑 (Crop Rotation Field) - per-card definition (Issue #2386 wave).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, re-checked against
// the third-party BGA wiki page for E070 on 2026-11-24; unofficial source,
// not Lookout):
//   「このカードは畑である。このカードから最後の小麦か最後の野菜を取り除く
//     たび、すぐにそれぞれ野菜か小麦をこのカードにまくことができる。」
// (This card is a field. Each time you remove the last grain or vegetable from
// this card, you may immediately sow vegetable or grain, respectively, on this
// card.)
//
// Ledger columns (authoritative transcription): minor improvement, cost none,
// prerequisite 職業1 (`CardRequirement::MinimumOccupations(1)`), 0 printed
// points. `data/bga-card-specs/E070.json` agrees, and the test contract is
// `data/bga-card-tests/E070.json` (E070-resow-on-empty, E070-no-resow-partial,
// E070-resow-vegetable-side, E070-decline-resow, E070-resow-outside-harvest).
//
// Implementation map:
// - the printed prerequisite is the `Prerequisite` effect below;
// - the played card itself is ONE standard virtual field
//   (`CardFieldSpec::standard`: counts/plants as 1, grain or vegetable,
//   standard stack sizes), registered exactly once per play in
//   `card_zones::play_from_hand_in_round` - the same funnel as E072
//   アーティチョーク畑, so it is addressable by the ordinary
//   GrainUtilization/Cultivation Sow before the first harvest;
// - removing the LAST grain or the last vegetable from the card lets the owner
//   immediately sow the opposite crop there as a normal sow paying 1 of that
//   opposite crop from the owner's personal supply (2016 Revised Edition
//   rulebook p.9, `docs/rule-decisions.md` #728). Wired both in the regular
//   harvest field phase (`FeedingPlan::e070_resow`, frozen with the other
//   field-phase choices) and in immediate field phases (`E025` / `C072` via
//   `PendingKind::Custom` `e070_immediate_resow` with save/replay and Web UI).
//   The shared helper `harvest::resow_opposite_crop_after_last_removal`
//   materialises the printed re-sow; a partial removal never triggers, lacking
//   the opposite seed fails closed, and non-standard card fields are untouched.
//
// Spec: data/bga-card-specs/E070.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for E070 輪作畑 (Crop Rotation Field).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E070".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(1),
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
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game};

    const CARD: &str = "E070";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E070.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E070.json"
    ));

    fn e070_game() -> Game {
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![card_definition()]));
        game
    }

    /// Play E070 through the shared play funnel, so the virtual field is
    /// registered exactly as in a real game.
    fn play_e070(game: &mut Game) {
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};

        game.cards.hands[0] = vec![CARD.to_owned()];
        let round = game.public.round;
        let mut improvement_market = Vec::new();
        let mut ctx = CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut improvement_market,
        };
        play_from_hand_in_round(&mut ctx, 0, CARD, round).expect("E070 play resolves");
    }

    fn plans_for_two(plan: FeedingPlan) -> Vec<FeedingPlan> {
        vec![plan, FeedingPlan::default()]
    }

    fn sow_card_crop(game: &mut Game, crop: crate::card_field::CardFieldCrop, remaining: u8) {
        crate::card_field::resow_card_field_free(&mut game.public.players[0], CARD, 0, crop)
            .expect("E070 card field stack");
        game.public.players[0].card_fields[0].slots[0]
            .as_mut()
            .expect("slot sown")
            .remaining = remaining;
    }

    fn card_slot(game: &Game) -> Option<crate::card_field::CardFieldPlanting> {
        game.public.players[0].card_fields[0].slots[0]
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e070_definition_matches_the_printed_spec_and_contract() {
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
                rule: CardRequirement::MinimumOccupations(1),
            }],
            "the printed prerequisite is 職業1; the field and re-sow hooks live in \
             card_zones/harvest because the card-field vocabulary has no CardEffect yet"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E070 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "輪作畑");
        assert_eq!(spec["identity"]["name_en"], "Crop Rotation Field");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 1 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let effects = spec["effects"].as_array().expect("two effects");
        assert_eq!(effects.len(), 2, "card_as_field plus re-sow");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E070 contract");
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
            "E070-resow-on-empty",
            "E070-no-resow-partial",
            "E070-resow-vegetable-side",
            "E070-decline-resow",
            "E070-resow-outside-harvest",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e070_is_collected_into_the_game_card_set() {
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E070 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E070 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play registration ----------------

    #[test]
    fn e070_play_registers_one_standard_card_field_exactly_once() {
        use crate::card_field::{CardFieldCrop, SowHarvestLike};

        let mut game = e070_game();
        play_e070(&mut game);

        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec![CARD.to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = &owner.card_fields[0];
        assert_eq!(field.spec.card_id, CARD);
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 1);
        assert_eq!(
            field.spec.allowed_crops,
            vec![CardFieldCrop::Grain, CardFieldCrop::Vegetable]
        );
        assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::StandardCrop);
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None]);

        assert!(crate::card_field::register_card_field(
            &mut game.public.players[0],
            crate::card_field::CardFieldSpec::standard(CARD),
        )
        .is_err());
    }

    /// Both printed crops are sowable on the card through the ordinary Sow
    /// engine entry point (grain 3, vegetable 2), paying 1 seed each time.
    #[test]
    fn e070_sows_grain_and_vegetables_like_a_normal_field() {
        use crate::engine::{can_sow, card_field_sow_cell, sow, Plant};
        use crate::model::Crop;

        let mut game = e070_game();
        play_e070(&mut game);
        let cell = card_field_sow_cell(0, 0);

        let p = &mut game.public.players[0];
        assert!(!can_sow(p));
        p.supply.grain = 1;
        assert!(can_sow(p), "an empty standard card field takes grain");
        sow(
            p,
            &[Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .expect("grain sow on the card field");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.card_fields[0].slots[0].expect("grain sown").remaining, 3);

        // Harvest one grain off the card, then sow a vegetable on the empty
        // slot the same way.
        game.harvest_fields().expect("harvest the card field");
        assert_eq!(game.public.players[0].supply.grain, 1);
        crate::card_field::remove_from_card_field(
            &mut game.public.players[0],
            CARD,
            0,
            2,
            crate::card_field::CardFieldRemovalCause::CardEffect,
        )
        .expect("clear the card field");
        let p = &mut game.public.players[0];
        p.supply.vegetable = 1;
        sow(
            p,
            &[Plant {
                cell,
                crop: Crop::Vegetable,
                extra: false,
            }],
        )
        .expect("vegetable sow on the card field");
        assert_eq!(
            p.card_fields[0].slots[0].expect("vegetable sown").remaining,
            2
        );
    }

    // ---------------- harvest hook (contract cases) ----------------

    /// Contract case `E070-resow-on-empty`: removing the last vegetable
    /// immediately sows 1 grain-equivalent stack (3 grain) on the card.
    #[test]
    fn e070_resow_on_empty() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Vegetable, 1);
        game.public.players[0].supply.grain = 1;
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(
            game.public.players[0].supply.grain, 0,
            "normal sow spends 1 grain from the owner's supply"
        );
        let slot = card_slot(&game).expect("the card re-sowed grain");
        assert_eq!(slot.crop, crate::card_field::CardFieldCrop::Grain);
        assert_eq!(slot.remaining, 3, "the opposite crop sows like grain");
    }

    /// Contract case `E070-no-resow-partial`: harvesting one grain while two
    /// remain does not trigger the re-sow, even when the plan accepts.
    #[test]
    fn e070_no_resow_partial() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Grain, 3);
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        let slot = card_slot(&game).expect("grain still stands");
        assert_eq!(slot.crop, crate::card_field::CardFieldCrop::Grain);
        assert_eq!(slot.remaining, 2);
    }

    /// Contract case `E070-resow-vegetable-side`: the last grain re-sows 1
    /// vegetable stack (2 vegetables) paying 1 vegetable from personal supply.
    #[test]
    fn e070_resow_vegetable_side() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Grain, 1);
        game.public.players[0].supply.vegetable = 1;
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(
            game.public.players[0].supply.vegetable, 0,
            "normal sow spends 1 vegetable from the owner's supply"
        );
        let slot = card_slot(&game).expect("the card re-sowed vegetables");
        assert_eq!(slot.crop, crate::card_field::CardFieldCrop::Vegetable);
        assert_eq!(slot.remaining, 2);
    }

    /// Accepting the re-sow without the opposite seed in supply fails closed
    /// instead of conjuring a free crop (docs/rule-decisions.md #728).
    #[test]
    fn e070_resow_fails_closed_without_opposite_seed() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Grain, 1);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        let err = game
            .harvest_fields_with_plan(&plans_for_two(plan))
            .expect_err("re-sow without opposite seed must fail closed");
        assert!(
            err.to_lowercase().contains("insufficient") || err.to_lowercase().contains("vegetable"),
            "unexpected error: {err}"
        );
    }

    /// Contract case `E070-decline-resow`: the re-sow is a may; declining
    /// leaves the card empty.
    #[test]
    fn e070_decline_resow() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Vegetable, 1);

        game.harvest_fields_with_plan(&plans_for_two(FeedingPlan::default()))
            .expect("harvest field phase");

        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(card_slot(&game), None, "declining leaves the card empty");
    }

    /// Contract case `E070-resow-outside-harvest`: the printed trigger is the
    /// removal, not the harvest, so the shared helper re-sows on a card-effect
    /// removal too (the harvest hook is its only production caller today).
    #[test]
    fn e070_resow_outside_harvest() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Vegetable, 1);
        game.public.players[0].supply.grain = 1;
        let event = crate::card_field::remove_from_card_field(
            &mut game.public.players[0],
            CARD,
            0,
            1,
            crate::card_field::CardFieldRemovalCause::CardEffect,
        )
        .expect("card-effect removal");

        assert!(event.removed_last_good);
        assert!(crate::harvest::resow_opposite_crop_after_last_removal(
            &mut game.public.players[0],
            &event
        )
        .expect("re-sow helper"));
        let slot = card_slot(&game).expect("grain re-sown outside the harvest");
        assert_eq!(slot.crop, crate::card_field::CardFieldCrop::Grain);
        assert_eq!(slot.remaining, 3);
        assert_eq!(
            game.public.players[0].supply.grain, 0,
            "outside-harvest re-sow also spends 1 grain from personal supply"
        );
    }

    /// Removing a grain while others remain never re-sows, even through the
    /// shared helper.
    #[test]
    fn e070_helper_ignores_partial_removal() {
        let mut game = e070_game();
        play_e070(&mut game);
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Grain, 3);
        let event = crate::card_field::remove_from_card_field(
            &mut game.public.players[0],
            CARD,
            0,
            1,
            crate::card_field::CardFieldRemovalCause::CardEffect,
        )
        .expect("card-effect removal");

        assert!(!event.removed_last_good);
        assert!(!crate::harvest::resow_opposite_crop_after_last_removal(
            &mut game.public.players[0],
            &event
        )
        .expect("re-sow helper"));
        assert_eq!(card_slot(&game).expect("grain left").remaining, 2);
    }

    /// Another card field emptied in the same field phase stays empty: the
    /// printed trigger is THIS card's field, so the hook filters the harvest
    /// events by card id instead of re-sowing every emptied field.
    #[test]
    fn e070_hook_only_resows_the_e070_card() {
        let mut game = e070_game();
        play_e070(&mut game);
        {
            let p = &mut game.public.players[0];
            crate::card_field::register_card_field(
                p,
                crate::card_field::CardFieldSpec::standard("fixture-field"),
            )
            .expect("fixture card field");
            crate::card_field::resow_card_field_free(
                p,
                "fixture-field",
                0,
                crate::card_field::CardFieldCrop::Grain,
            )
            .expect("fixture grain");
            p.card_fields[1].slots[0].as_mut().unwrap().remaining = 1;
        }
        sow_card_crop(&mut game, crate::card_field::CardFieldCrop::Grain, 1);
        game.public.players[0].supply.vegetable = 1;
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        game.harvest_fields_with_plan(&plans_for_two(plan))
            .expect("harvest field phase");

        // The fixture field is empty and stays empty, whichever position the
        // registration gave it; the E070 field re-sowed the opposite crop.
        let owner = &game.public.players[0];
        let fixture = owner
            .card_fields
            .iter()
            .find(|field| field.spec.card_id == "fixture-field")
            .expect("fixture stays registered");
        assert_eq!(fixture.slots, vec![None]);
        let slot = card_slot(&game).expect("the E070 card re-sowed");
        assert_eq!(slot.crop, crate::card_field::CardFieldCrop::Vegetable);
        assert_eq!(slot.remaining, 2);
    }

    /// The plan entry requires the printed card, like every plan-driven hook.
    #[test]
    fn e070_plan_without_the_played_card_fails_closed() {
        // The definition is in the card set but the owner never played it.
        let mut game = e070_game();
        let plan = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };

        let error = game
            .harvest_fields_with_plan(&plans_for_two(plan))
            .expect_err("no played E070, no re-sow");
        assert!(
            error.contains("e070 resow requires a played E070"),
            "{error}"
        );
    }

    /// The plan flag is omitted while declined (byte-identical pending
    /// decisions) and the accepted shape round-trips through JSON, which is the
    /// Web answer shape.
    #[test]
    fn e070_resow_choice_is_serde_stable() {
        let declined = serde_json::to_value(FeedingPlan::default()).expect("serialize");
        assert!(declined.get("e070_resow").is_none(), "{declined}");

        let accepted = FeedingPlan {
            e070_resow: true,
            ..FeedingPlan::default()
        };
        let value = serde_json::to_value(&accepted).expect("serialize");
        assert_eq!(value["e070_resow"], true);
        let restored: FeedingPlan = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, accepted);
    }
}
