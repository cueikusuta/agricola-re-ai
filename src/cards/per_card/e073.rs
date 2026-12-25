// E073 大鎌 (Scythe) - per-card definition (Issue #3325).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E073 `card_text`, the
// authoritative transcription the Issue names):
//   各収穫の畑フェイズに、ちょうど1つの畑を選び、そこに植えられた品物全てを
//   収穫できる。
// ("During the field phase of each harvest, you may choose exactly one field
// and harvest all goods planted in it.")
//
// Identity (ledger row + data/bga-card-specs/E073.json): minor improvement,
// cost 1 wood (`play.cost = [{good: wood, amount: 1}]`, ledger `wood:1`), no
// prerequisite (`play.prerequisites = []`), 0 printed points, `post_play =
// played_area`.
//
// Vocabulary: the whole effect is field-phase state, so - exactly like E112
// 穀物泥棒 in src/cards/band_e.rs - the definition carries no CardEffect and
// the printed rule is resolved inside the harvest field phase
// (`harvest::harvest_fields_with_plan` /
// `harvest::harvest_fields_for_plans`). The owner names one standing planted
// field through `FeedingPlan::e073_full_harvest_field`; that field yields ALL
// of its crops instead of the printed single crop, while every other field
// keeps the normal field phase. The offer is optional
// (`effect.optional = true`, frequency `every_harvest`), so `None` declines
// and nothing changes.
//
// Rule readings recorded before this change are kept: docs/rule-decisions.md
// calls 大鎌 "1畑の全作物を収穫する置換効果" and, on the strength of BGA bug
// #119328, fixes that it cannot be used on the same field as E112 穀物泥棒
// (`harvest_fields_with_plan` rejects that plan and `FeedingPlan::validate`
// rejects the shape). The spec's English note reads "harvest all the crops
// planted in it"; the engine implements the per-field replacement reading
// because it is the one the project already recorded (a whole-phase reading
// would contradict the recorded E112 interplay and make the card a strict
// downgrade of the printed field phase).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (E073
// is neither a C-deck id nor one of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and every deal
// pool exactly once. E073 was never listed in a band file, and this change
// adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/E073.json; contract:
// data/bga-card-tests/E073.json (cases E073-harvest-all and
// E073-other-fields-untouched, both covered below).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E073 大鎌 (Scythe).
///
/// Minor improvement, cost 1 wood, no prerequisite, 0 printed points, played
/// area. The field-phase effect itself lives in the harvest plan
/// (`FeedingPlan::e073_full_harvest_field`), so this definition carries no
/// `CardEffect` — the E112 shape.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E073".to_owned(),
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
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardKind,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::{e073_planted_fields, FeedingPlan};
    use crate::model::{Config, Crop, Game, Good, Player, Space, Tile};
    use crate::registry::build_default_registry;

    const ID: &str = "E073";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E073.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E073.json"
    ));

    // ---------------- definition / spec / contract ----------------

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, 1 wood, no prerequisite, 0 printed
    /// points, played area, and an optional every-harvest field-phase effect
    /// that harvests all goods of exactly one chosen field.
    #[test]
    fn e073_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.is_empty(), "E073 is harvest-plan state");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E073 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "大鎌");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        // The status flip is owned by the batch step that edits the base
        // ledger CSV (the E167 precedent), so only the allowed vocabulary is
        // pinned here.
        let status = spec["review"]["implementation_status"]
            .as_str()
            .expect("E073 implementation_status");
        assert!(
            ["not_started", "in_progress", "implemented", "tested"].contains(&status),
            "unexpected E073 implementation_status {status}"
        );

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_field_phase");
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(
            effect["steps"][0]["params"]["action"],
            "harvest_all_from_one_field"
        );
        assert_eq!(effect["steps"][0]["params"]["choose"], "exactly_one_field");
        assert_eq!(
            effect["steps"][0]["params"]["scope"],
            "all_planted_goods_in_that_field"
        );
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_harvest");
        assert_eq!(effect["decision_owner"], "owner");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("E073 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("E073 contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["E073-harvest-all", "E073-other-fields-untouched"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("E073 spec test ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "the spec ids must match the contract");
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends, so
    /// E073 reaches the default registry and every deal pool without any band
    /// file entry.
    #[test]
    fn e073_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "E073 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E073 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("E073 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    // ---------------- harvest field phase ----------------

    /// Two-player game with E073 in seat 0's hand, dealt from the default
    /// registry pool. `CardState::from_hands` requires exactly seven
    /// occupations and seven minor improvements per seat, so both hands are
    /// filled from the same deal pool (seat 0 keeps E073).
    fn e073_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E073 must be registered in the default deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![ID.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3807,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E073 scenario game setup")
    }

    /// The printed play: 1 wood from the owner's supply, then the card is in
    /// front of them.
    fn play_e073(game: &mut Game) {
        game.public.players[0].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing E073 for 1 wood must succeed");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "the printed 1-wood cost is paid"
        );
    }

    fn plan_for(game: &Game) -> Vec<FeedingPlan> {
        vec![FeedingPlan::default(); game.public.players.len()]
    }

    /// `E073-harvest-all`: the chosen field yields ALL of its standing crops
    /// (3 grain from a 3-grain field, once, leaving the field empty), while
    /// `E073-other-fields-untouched`: the other planted field keeps the
    /// printed single-crop harvest — the card replaces one field's harvest,
    /// not the whole field phase.
    #[test]
    fn e073_harvests_all_crops_from_the_chosen_field() {
        let mut game = e073_game();
        play_e073(&mut game);
        game.public.round = 4;
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            };
            owner.farm[3].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            };
        }
        let grain_before = game.public.players[0].supply.grain;
        let vegetable_before = game.public.players[0].supply.vegetable;
        let mut plans = plan_for(&game);
        plans[0].e073_full_harvest_field = Some(2);
        game.harvest_fields_with_plan(&plans)
            .expect("the E073 field phase resolves");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.grain,
            grain_before + 3,
            "the chosen field yields all 3 grain at once"
        );
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the chosen field is empty afterwards"
        );
        assert_eq!(
            owner.supply.vegetable,
            vegetable_before + 1,
            "the unchosen field harvests exactly one vegetable"
        );
        assert_eq!(
            owner.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            },
            "the unchosen field keeps its other vegetable"
        );
    }

    /// Declining the offer (`None`, the default plan) leaves the printed field
    /// phase untouched: exactly one crop per planted field.
    #[test]
    fn e073_declined_offer_harvests_one_crop_per_field() {
        let mut game = e073_game();
        play_e073(&mut game);
        game.public.round = 4;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let grain_before = game.public.players[0].supply.grain;
        let plans = plan_for(&game);
        game.harvest_fields_with_plan(&plans)
            .expect("the plain field phase resolves");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, grain_before + 1);
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }

    /// The plan is fail-closed: naming a field without the played card, or a
    /// field that holds nothing, is rejected before the farm is touched.
    #[test]
    fn e073_requires_the_played_card_and_a_standing_field() {
        let mut game = e073_game();
        game.public.round = 4;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let before = game.public.clone();
        let mut plans = plan_for(&game);
        plans[0].e073_full_harvest_field = Some(2);
        let error = game.harvest_fields_with_plan(&plans).unwrap_err();
        assert!(
            error.contains("requires a played E073"),
            "unexpected error: {error}"
        );
        assert_eq!(game.public, before, "a rejected plan changes nothing");

        play_e073(&mut game);
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let error = game.harvest_fields_with_plan(&plans).unwrap_err();
        assert!(
            error.contains("requires one standing planted field"),
            "unexpected error: {error}"
        );
    }

    /// BGA bug #119328 (recorded in docs/rule-decisions.md): 大鎌 and 穀物泥棒
    /// are both per-field harvest replacements, so the same field cannot be
    /// named by both in one field phase.
    #[test]
    fn e073_cannot_share_the_field_with_e112() {
        let mut game = e073_game();
        play_e073(&mut game);
        game.public.players[0].played_cards.push("E112".to_owned());
        game.public.round = 4;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut plans = plan_for(&game);
        plans[0].e073_full_harvest_field = Some(2);
        plans[0].e112_leave_crop_fields = vec![2];
        let error = game.harvest_fields_with_plan(&plans).unwrap_err();
        assert!(
            error.contains("cannot share the chosen field"),
            "unexpected error: {error}"
        );
        assert!(
            plans[0].validate().is_err(),
            "the plan shape is rejected too"
        );
    }

    /// The choice stays out of the saved plan JSON while declined (the
    /// A059/E112 `skip_serializing_if` pattern), so pending decisions stamped
    /// before this option existed keep byte-identical serialization and their
    /// integrity hash still verifies on load.
    #[test]
    fn e073_choice_stays_out_of_saved_plans_until_it_is_used() {
        let declined = serde_json::to_value(FeedingPlan::default()).expect("plan JSON");
        assert!(
            !declined
                .as_object()
                .expect("plan object")
                .contains_key("e073_full_harvest_field"),
            "a declined E073 offer must not appear in save JSON"
        );
        let accepted = FeedingPlan {
            e073_full_harvest_field: Some(2),
            ..FeedingPlan::default()
        };
        let value = serde_json::to_value(&accepted).expect("plan JSON");
        assert_eq!(value["e073_full_harvest_field"], 2);
    }

    /// The legal targets are the owner's standing planted fields of either
    /// crop; empty fields are not offered, and a skipped harvest offers
    /// nothing.
    #[test]
    fn e073_targets_are_standing_planted_fields() {
        let mut owner = Player::new(0, 2);
        owner.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        owner.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        owner.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(e073_planted_fields(&owner), vec![1, 2]);
        owner.c108_next_harvest_skip.armed = true;
        assert!(
            e073_planted_fields(&owner).is_empty(),
            "a skipped harvest has no field phase"
        );
    }
}
