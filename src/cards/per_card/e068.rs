// E068 サクランボ果樹園 (Cherry Orchard) - per-card definition (Issue #3324).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text, cross-checked against the third-party BGA
// wiki page for E068 on 2026-12-24; unofficial source, not Lookout):
//   sow and harvest wood on this card the way grain is sown and harvested;
//   each time the last wood is harvested from this card, gain 1 vegetable.
//
// Cost: none, no prerequisite, 0 printed points (ledger and BGA wiki agree).
// The played card itself is one virtual card field (counts/plants as 1,
// wood only, sown & harvested like grain: pay 1 wood, place 3, yield 1 wood
// per field phase). Harvested wood stays wood (`Good::Wood`): the grain-like
// amounts only fix the stack sizes, so the wood never counts as grain for
// grain-field effects or scoring. The field registration on play is wired in
// `card_zones::play_from_hand_in_round` (the D075 wood-field shape), wood
// sowing reaches the field through `engine::wood_sow_cells`, and the
// last-wood vegetable grant is wired inline in the harvest field phase (the
// E072 shape), keyed on this card id, because the shared `card_field`
// infrastructure has no `CardEffect` vocabulary yet (the same reason C070,
// D075 and E072 carry no field `CardEffect`).
//
// Spec: data/bga-card-specs/E068.json. Test contract:
// data/bga-card-tests/E068.json (E068-sow-wood-like-grain,
// E068-nonlast-wood-no-vegetable, E068-last-wood-gains-vegetable). The spec
// and ledger keep `implementation_status: not_started` for this wave (the
// ledger CSV is out of scope here); the batch ledger sync promotes both.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E068 サクランボ果樹園 (Cherry Orchard).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E068".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardKind, IndexedCardSet, PostPlayDestination,
    };

    const CARD: &str = "E068";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E068.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E068.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e068_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E068");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![], "the printed cost is none");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "no prerequisite and no CardEffect vocabulary for the card field"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E068 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "サクランボ果樹園");
        assert_eq!(spec["identity"]["name_en"], "Cherry Orchard");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let effects = spec["effects"].as_array().expect("two effects");
        assert_eq!(effects.len(), 2, "card_as_field plus last-wood grant");
        assert_eq!(effects[0]["trigger"], "passive");
        let field_step = &effects[0]["steps"][0];
        assert_eq!(field_step["operation"], "other");
        assert_eq!(field_step["params"]["kind"], "card_as_field");
        assert_eq!(field_step["params"]["counts_as_fields"], 1);
        assert_eq!(field_step["params"]["plants_as_fields"], 1);
        assert_eq!(
            field_step["params"]["allowed_crops"],
            serde_json::json!(["wood"])
        );
        assert_eq!(field_step["params"]["sow_harvest_like"], "grain");
        assert_eq!(field_step["params"]["is_farmyard_tile"], false);
        assert_eq!(effects[1]["trigger"], "harvest_field_phase");
        assert_eq!(
            effects[1]["conditions"][1]["predicate"],
            "harvested_last_wood"
        );
        let grant = &effects[1]["steps"][0];
        assert_eq!(grant["operation"], "gain_resource");
        assert_eq!(grant["params"]["good"], "vegetable");
        assert_eq!(grant["params"]["amount"], 1);
        assert_eq!(effects[1]["optional"], false);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(
            spec["review"]["implementation_status"], "in_progress",
            "ledger CSV is untouched in this wave; the batch sync promotes it"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E068 contract");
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
            "E068-sow-wood-like-grain",
            "E068-nonlast-wood-no-vegetable",
            "E068-last-wood-gains-vegetable",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e068_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the verified presets chain.
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E068 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E068 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- play registration ----------------

    #[test]
    fn e068_play_registers_one_wood_card_field_exactly_once() {
        use crate::card_field::{CardFieldCrop, SowHarvestLike};
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
        use crate::cards::CardSet;
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(IndexedCardSet::new(CardSet {
            definitions: vec![card_definition()],
        }));
        game.cards.hands[0] = vec!["E068".to_owned()];
        let mut improvement_market = Vec::new();

        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut improvement_market,
            };
            play_from_hand_in_round(&mut ctx, 0, "E068", 1).expect("E068 play resolves");
        }
        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec!["E068".to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = &owner.card_fields[0];
        assert_eq!(field.spec.card_id, "E068");
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 1);
        assert_eq!(field.spec.allowed_crops, vec![CardFieldCrop::Wood]);
        assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::LikeGrain);
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None]);

        // A duplicate registration fails closed (the deck holds one copy).
        assert!(crate::card_field::register_card_field(
            &mut game.public.players[0],
            crate::card_field::CardFieldSpec::wood_like_grain("E068", 1, 1),
        )
        .is_err());
    }

    // ---------------- sowing (contract: E068-sow-wood-like-grain) ----------------

    #[test]
    fn e068_sow_wood_like_grain_places_three_and_rejects_grain() {
        use crate::card_field::{
            register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec,
        };
        use crate::engine::{can_sow, card_field_sow_cell, sow, wood_sow_cells, Plant};
        use crate::model::{Crop, Player};

        let mut p = Player::new(0, 0);
        register_card_field(&mut p, CardFieldSpec::wood_like_grain("E068", 1, 1)).unwrap();
        let cell = card_field_sow_cell(0, 0);

        // Without wood in hand the empty card field keeps Sow unavailable,
        // and no wood sow target is offered.
        assert!(!can_sow(&p));
        assert_eq!(wood_sow_cells(&p).collect::<Vec<_>>(), Vec::<usize>::new());

        // Only wood may be sown: a grain planting on the card-field cell is
        // rejected without paying anything.
        p.supply.grain = 1;
        let grain = Plant {
            cell,
            crop: Crop::Grain,
            extra: false,
        };
        assert!(sow(&mut p, &[grain]).is_err());
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);

        // Sowing wood pays 1 wood from the supply and places the grain-like
        // stack of 3, addressed through the wood slot encoding.
        p.supply.wood = 1;
        assert!(can_sow(&p));
        assert_eq!(wood_sow_cells(&p).collect::<Vec<_>>(), vec![cell]);
        let wood = Plant::wood(cell).expect("wood planting on the card field");
        let json = serde_json::to_value(&wood).unwrap();
        assert_eq!(json["crop"], "wood");
        assert_eq!(json["cell"], cell);
        assert_eq!(serde_json::from_value::<Plant>(json).unwrap(), wood);
        sow(&mut p, &[wood]).expect("E068 wood sow resolves");
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.grain, 1, "sowing wood never touches grain");
        assert_eq!(
            p.card_fields[0].slots[0],
            Some(CardFieldPlanting {
                crop: CardFieldCrop::Wood,
                remaining: 3,
            })
        );
    }

    // ---------------- harvest grant ----------------

    fn e068_game() -> crate::model::Game {
        use crate::cards::CardSet;
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(IndexedCardSet::new(CardSet {
            definitions: vec![card_definition()],
        }));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E068".into());
        crate::card_field::register_card_field(
            p,
            crate::card_field::CardFieldSpec::wood_like_grain("E068", 1, 1),
        )
        .unwrap();
        game
    }

    fn e068_sow_fixture(game: &mut crate::model::Game, remaining: u8) {
        use crate::card_field::{resow_card_field_free, CardFieldCrop};

        let p = &mut game.public.players[0];
        resow_card_field_free(p, "E068", 0, CardFieldCrop::Wood).unwrap();
        // The contract stands an exact number of wood on the card field; the
        // grain-like stack is 3, so trim the fixture to the case shape.
        p.card_fields[0].slots[0].as_mut().unwrap().remaining = remaining;
    }

    /// Contract case `E068-nonlast-wood-no-vegetable`: harvesting one wood
    /// while more remains grants no vegetable.
    #[test]
    fn e068_nonlast_wood_harvest_grants_no_vegetable() {
        let mut game = e068_game();
        e068_sow_fixture(&mut game, 2);

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, 1, "the harvested good is wood");
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(
            p.card_fields[0].slots[0].expect("wood remains").remaining,
            1
        );
    }

    /// Contract case `E068-last-wood-gains-vegetable`: harvesting the last
    /// wood grants 1 vegetable, and the grant repeats on the next cycle
    /// (「収穫するたびに」).
    #[test]
    fn e068_last_wood_harvest_gains_vegetable_each_cycle() {
        let mut game = e068_game();
        e068_sow_fixture(&mut game, 1);

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);

        e068_sow_fixture(&mut game, 1);
        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, 2);
        assert_eq!(p.supply.vegetable, 2, "the grant fires again next cycle");
        assert_eq!(p.card_fields[0].slots, vec![None]);
    }

    /// Full production loop: pay 1 wood through the engine sow (3 placed),
    /// then three field phases yield 1 wood each and only the third, which
    /// takes the last wood, grants the vegetable.
    #[test]
    fn e068_sown_field_yields_wood_and_grants_vegetable_on_the_last() {
        use crate::engine::{card_field_sow_cell, sow, Plant};

        let mut game = e068_game();
        {
            let p = &mut game.public.players[0];
            p.supply.wood = 1;
            let wood = Plant::wood(card_field_sow_cell(0, 0)).expect("wood planting");
            sow(p, &[wood]).expect("E068 wood sow resolves");
        }
        for turn in 1..=3u32 {
            game.harvest_fields().unwrap();
            let p = &game.public.players[0];
            assert_eq!(p.supply.wood, turn, "one wood per field phase");
            assert_eq!(
                p.supply.vegetable,
                u32::from(turn == 3),
                "the vegetable arrives only with the last wood"
            );
        }
        assert_eq!(game.public.players[0].card_fields[0].slots, vec![None]);
    }

    /// Emptying another card's wood field never triggers E068.
    #[test]
    fn e068_other_card_field_last_wood_grants_no_vegetable() {
        use crate::card_field::{resow_card_field_free, CardFieldCrop, CardFieldSpec};

        let mut game = e068_game();
        {
            let p = &mut game.public.players[0];
            crate::card_field::register_card_field(
                p,
                CardFieldSpec::wood_like_grain("fixture-wood", 1, 1),
            )
            .unwrap();
            resow_card_field_free(p, "fixture-wood", 0, CardFieldCrop::Wood).unwrap();
            p.card_fields[1].slots[0].as_mut().unwrap().remaining = 1;
        }

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, 1, "the other field still yielded its wood");
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.card_fields[1].slots, vec![None]);
    }

    /// The printed trigger is harvesting the last wood, not any removal:
    /// taking the last wood off the card by a card effect grants nothing.
    #[test]
    fn e068_card_effect_removal_of_last_wood_grants_no_vegetable() {
        use crate::card_field::{remove_from_card_field, CardFieldRemovalCause};

        let mut game = e068_game();
        e068_sow_fixture(&mut game, 1);
        let p = &mut game.public.players[0];

        let event =
            remove_from_card_field(p, "E068", 0, 1, CardFieldRemovalCause::CardEffect).unwrap();

        assert!(event.removed_last_good);
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.wood, 0, "a card-effect removal credits nothing");
        assert_eq!(p.card_fields[0].slots, vec![None]);
    }

    /// An immediate field phase (the C072 production path) yields the last
    /// wood the same way the harvest field phase does.
    #[test]
    fn e068_immediate_field_phase_last_wood_gains_vegetable() {
        let mut game = e068_game();
        e068_sow_fixture(&mut game, 1);

        let (grain, stack_grain) = crate::harvest::yield_field_phase_for_player(
            &mut game.public.players[0],
            0,
            &game.card_set,
            None,
        )
        .unwrap();

        assert_eq!((grain, stack_grain), (0, 0));
        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.card_fields[0].slots, vec![None]);
    }
}
