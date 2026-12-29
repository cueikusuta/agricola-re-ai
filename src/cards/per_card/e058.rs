// E058 昼どきのビール (Lunchtime Beer) - per-card definition (Issue #3455).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E058 `card_text`, the
// authoritative transcription the Issue names):
//   各収穫の開始時に、その収穫の畑フェイズと繁殖フェイズをスキップする
//   ことで、代わりにちょうど食料1を得ることができる。
// ("At the start of each harvest, you can choose to skip the field and
// breeding phase of that harvest and get exactly 1 food instead.")
//
// Identity (ledger row + data/bga-card-specs/E058.json): minor improvement,
// no cost (`play.cost = []`, ledger empty cost), no prerequisite
// (`play.prerequisites = []`), 0 printed points, `post_play = played_area`.
//
// Vocabulary: the whole effect is harvest-phase state, so - exactly like
// E073 大鎌 in src/cards/per_card/e073.rs - the definition carries no
// `CardEffect` and the printed rule is resolved inside the harvest flow.
// The owner's exclusive choice is carried by
// `FeedingPlan::e058_skip_field_and_breeding`: `true` skips this harvest's
// field phase and breeding phase and grants exactly 1 food instead (via
// `field_crop_batch4_ops::apply_e058_harvest_choice`), while the feeding
// phase still runs (the printed text names only the field and breeding
// phases). `false` (the default) declines and the printed field and
// breeding phases run normally. The choice is optional
// (`effect.optional = true`, frequency `every_harvest`), so a declined
// harvest changes nothing.
//
// The common foundation (`apply_e058_harvest_choice` and the
// `E058HarvestChoice` / `E058Outcome` types) lives in
// `src/field_crop_batch4_ops.rs` (Kanban task `t_2e8ff4c1`, merged as
// PR #882); this file adds the per-card definition and wiring.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (E058
// is neither a C-deck id nor one of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and every
// deal pool exactly once. E058 was never listed in a band file, and this
// change adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/E058.json; contract:
// data/bga-card-tests/E058.json (cases E058-skip and E058-normal, both
// covered below).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E058 昼どきのビール (Lunchtime Beer).
///
/// Minor improvement, no cost, no prerequisite, 0 printed points, played
/// area. The harvest-start skip effect itself lives in the feeding plan
/// (`FeedingPlan::e058_skip_field_and_breeding`), so this definition carries
/// no `CardEffect` — the E073 shape.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E058".to_owned(),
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
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardKind,
        PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Crop, Game, Tile};
    use crate::registry::build_default_registry;

    const ID: &str = "E058";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E058.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E058.json"
    ));

    // ---------------- definition / spec / contract ----------------

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, no cost, no prerequisite, 0 printed
    /// points, played area, and an optional every-harvest harvest-start
    /// effect that skips the field and breeding phases for exactly 1 food.
    #[test]
    fn e058_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.is_empty(), "E058 is harvest-plan state");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E058 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "昼どきのビール");
        assert_eq!(spec["identity"]["name_en"], "Lunchtime Beer");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_start");
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(
            effect["steps"][0]["params"]["kind"],
            "skip_field_and_breeding_for_food"
        );
        assert_eq!(effect["steps"][0]["params"]["food_gain"], 1);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_harvest");
        assert_eq!(effect["decision_owner"], "owner");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("E058 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("E058 contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["E058-skip", "E058-normal"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("E058 spec test ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "the spec ids must match the contract");
        assert_eq!(contract["cases"][0]["expected"]["food_delta"], 1);
        assert_eq!(contract["cases"][0]["expected"]["field_phase_skipped"], true);
        assert_eq!(contract["cases"][0]["expected"]["breeding_phase_skipped"], true);
        assert_eq!(contract["cases"][1]["expected"]["food_delta"], 0);
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends,
    /// so E058 reaches the default registry and every deal pool without any
    /// band file entry.
    #[test]
    fn e058_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "E058 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E058 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("E058 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    // ---------------- harvest field phase ----------------

    /// Two-player game with E058 in seat 0's played area (the contract's
    /// `card_played: true`), dealt from the default registry pool.
    /// `CardState::from_hands` requires exactly seven occupations and seven
    /// minor improvements per seat, so both hands are filled from the same
    /// deal pool (seat 0 keeps E058 out of its hand and places it directly
    /// in the played area).
    fn e058_game(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E058 must be registered in the default deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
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
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E058 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[0];
        owner.played_cards.retain(|id| id != ID);
        owner.played_cards.push(ID.to_owned());
        owner.card_points += card_definition().points;
        game
    }

    fn plan_for(game: &Game) -> Vec<FeedingPlan> {
        vec![FeedingPlan::default(); game.public.players.len()]
    }

    /// `E058-skip`: the owner accepts the skip, so the field phase is
    /// skipped (no crop is harvested from the planted field) and exactly 1
    /// food is gained instead. The feeding phase still runs (the printed
    /// text names only the field and breeding phases).
    #[test]
    fn e058_skip_grants_one_food_and_skips_the_field_phase() {
        let mut game = e058_game(0xE058);
        game.public.round = 4;
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            };
        }
        let food_before = game.public.players[0].supply.food;
        let grain_before = game.public.players[0].supply.grain;
        let mut plans = plan_for(&game);
        plans[0].e058_skip_field_and_breeding = true;
        game.harvest_fields_with_plan(&plans)
            .expect("the E058 skip field phase resolves");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.food,
            food_before + 1,
            "the skip grants exactly 1 food"
        );
        assert_eq!(
            owner.supply.grain, grain_before,
            "the field phase is skipped: no grain is harvested"
        );
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            },
            "the planted field is untouched by the skipped field phase"
        );
    }

    /// `E058-normal`: the owner declines the skip, so the printed field
    /// phase runs normally (one crop per planted field) and no bonus food
    /// is gained.
    #[test]
    fn e058_normal_harvest_runs_the_field_phase() {
        let mut game = e058_game(0xE0581);
        game.public.round = 4;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let food_before = game.public.players[0].supply.food;
        let grain_before = game.public.players[0].supply.grain;
        let plans = plan_for(&game);
        game.harvest_fields_with_plan(&plans)
            .expect("the normal field phase resolves");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.food, food_before,
            "a declined skip grants no food"
        );
        assert_eq!(
            owner.supply.grain, grain_before + 1,
            "the printed field phase harvests exactly one crop"
        );
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }

    /// The skip is fail-closed: a plan that requests the skip without the
    /// played E058 is rejected before any food is granted.
    #[test]
    fn e058_skip_requires_the_played_card() {
        let mut game = e058_game(0xE0582);
        game.public.round = 4;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[0].played_cards.retain(|id| id != ID);
        let before = game.public.clone();
        let mut plans = plan_for(&game);
        plans[0].e058_skip_field_and_breeding = true;
        let error = game.harvest_fields_with_plan(&plans).unwrap_err();
        assert!(
            error.contains("requires a played E058"),
            "unexpected error: {error}"
        );
        assert_eq!(game.public, before, "a rejected plan changes nothing");
    }

    /// The choice stays out of the saved plan JSON while declined (the
    /// A059/E112 `skip_serializing_if` pattern), so pending decisions
    /// stamped before this option existed keep byte-identical serialization
    /// and their integrity hash still verifies on load.
    #[test]
    fn e058_choice_stays_out_of_saved_plans_until_it_is_used() {
        let declined = serde_json::to_value(FeedingPlan::default()).expect("plan JSON");
        assert!(
            !declined
                .as_object()
                .expect("plan object")
                .contains_key("e058_skip_field_and_breeding"),
            "a declined E058 offer must not appear in save JSON"
        );
        let accepted = FeedingPlan {
            e058_skip_field_and_breeding: true,
            ..FeedingPlan::default()
        };
        let value = serde_json::to_value(&accepted).expect("plan JSON");
        assert_eq!(value["e058_skip_field_and_breeding"], true);
    }
}
