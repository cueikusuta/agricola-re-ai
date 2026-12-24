// D108 石工 (Stone Carver) - per-card definition (Issue #3218).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D108
// `card_text`): 「収穫時、このカードで石材ちょうど1を食料3に変換できる。」
// ("Each harvest, you may use this card to turn exactly 1 stone into 3 food.")
//
// Identity (ledger row + data/bga-card-specs/D108.json): occupation, no
// play cost, no printed prerequisite (`play.prerequisites` is `[]`), 0
// printed points, `post_play = played_area`. Eligible at 2/3/4 players
// (ledger/spec `eligible_2/3/4: yes`; Consul Dirigens basis recorded in the
// ledger `eligibility_basis` column), so no `MinimumPlayers` prerequisite is
// declared.
//
// Migration: the definition moved verbatim from band_d.rs (the
// `verified_band_d_cards` literal was deleted so the id registers exactly
// once through the build.rs per-card collector that
// `verified_band_a_cards` chains); no other band entry changed. The
// registry derives the deal pools from its entries, so the 2/3/4-player
// pool contents are unchanged by the move.
//
// Effect execution: the printed exchange is plan-driven through
// `FeedingPlan::d108_exchange` inside
// `harvest::execute_harvest_feeding_exchanges` — the feeding phase, before
// the meal payment, so converted food can feed the family, and at most one
// conversion per harvest because the plan carries a single bool. The hook
// and the plan bool stay in place on purpose:
// - Save-format compatibility: `d108_exchange` (declined or not) is part of
//   the serialized pending feeding-plan bytes that `integrity_hash` covers,
//   and the pre-A061 fixture round trip in src/harvest.rs pins those bytes;
//   removing the field would reject saves stamped while it existed.
// - Vocabulary stability: the declarative effect stays
//   `HarvestFeedingOptionalExchange` because
//   `building_resources_converted_to_food_by_card` (the E144 qualifying
//   scan, asserted by the band_e_tests matrix) matches exactly that
//   variant; re-declaring the exchange as `SpendResource` would change
//   which cards that scan reports — an engine-mechanism change outside this
//   card's scope.
//
// Spec: data/bga-card-specs/D108.json (`review.status = bga_checked`,
// `implementation_status = implemented`, test cases `D108-convert-stone` /
// `D108-no-stone`), contract: data/bga-card-tests/D108.json. Rule sources
// recorded by the spec: agricola.cloudfree.jp ?p=2813 (third-party wiki,
// secondary) and the Unofficial Compendium v4.1 (compiled rulings,
// secondary).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so D108 joins the default registry
// pool without touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D108 石工 (Stone Carver).
///
/// Occupation, no cost, 0 printed points, eligible at every player count.
/// One optional `HarvestFeedingOptionalExchange` option exchanges exactly
/// 1 stone for 3 food once per harvest in the feeding phase — see the file
/// header for sources and the execution channel.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D108".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFeedingOptionalExchange {
            options: vec![FeedingExchangeOption {
                give: vec![(Good::Stone, 1)],
                take_field_grain: false,
                receive_food: 3,
                receive_points: 0,
                receive_animal: false,
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition, CardEffect,
        CardKind, CardSet, PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good};

    const CARD: &str = "D108";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D108.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D108.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d108_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFeedingOptionalExchange { options }] => {
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.give,
                    vec![(Good::Stone, 1)],
                    "the printed price is exactly 1 stone"
                );
                assert!(
                    !option.take_field_grain,
                    "the printed text pays the stone from the supply"
                );
                assert_eq!(option.receive_food, 3, "1 stone buys 3 food");
                assert_eq!(option.receive_points, 0, "no bonus point is granted");
                assert!(!option.receive_animal, "no animal is granted");
            }
            other => panic!("unexpected D108 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D108 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "石工");
        assert_eq!(spec["identity"]["name_en"], "Stone Carver");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "yes", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "implemented");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D108 contract");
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
        assert_eq!(
            contract,
            vec!["D108-convert-stone", "D108-no-stone"],
            "the contract cases must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d108_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D108 reaches the default registry, and the printed
        // all-count eligibility keeps it in every deal pool.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D108 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D108 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(card_set_for_game(2, true).definition(CARD).is_some());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with D108 in seat 0's played area. The set is
    /// padded with inert cards so `CardSet::validate` and the deal stay
    /// deterministic; `stone` seeds seat 0's stock and `food` covers every
    /// family's meals so the feeding step consumes the same amount in every
    /// run.
    fn setup(stone: u32, food: u32) -> Game {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 108,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("2p D108 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game.public.players[0].supply.stone = stone;
        game
    }

    /// Runs one harvest of `round` for the prepared game. `exchange` sets
    /// seat 0's `d108_exchange` plan flag (accept); without it the owner
    /// declines and every other plan field stays at its default, so the two
    /// runs differ only in the printed choice.
    fn run_harvest(mut game: Game, round: u8, exchange: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        if exchange {
            feeding[0].d108_exchange = true;
        }
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.harvest(&feeding, &breeding)
            .expect("the harvest must complete");
        game
    }

    /// Contract case D108-convert-stone: accepting pays exactly 1 stone and
    /// grants 3 food; the declined control run keeps its supplies. The runs
    /// share every other harvest step, so the deltas are exactly the
    /// printed exchange.
    #[test]
    fn d108_exchange_pays_one_stone_for_three_food() {
        let declined = run_harvest(setup(2, 6), 4, false);
        let accepted = run_harvest(setup(2, 6), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.stone, 2, "the declined run keeps its stone");
        assert_eq!(after.stone, 1, "exactly 1 stone is paid");
        assert_eq!(
            after.food,
            before.food + 3,
            "3 food is granted on top of the identical meal payment"
        );
    }

    /// Contract case D108-no-stone: the window is best-effort — without the
    /// 1 stone to pay, the accepted choice resolves to nothing (no partial
    /// payment) and the harvest still completes.
    #[test]
    fn d108_exchange_without_stone_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 6), 4, false);
        let accepted = run_harvest(setup(0, 6), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.stone, 0, "there is no stone to spend");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// The plan carries one bool per harvest, so exactly one exchange
    /// resolves per harvest even with surplus stone, and the next harvest
    /// opens a fresh window: 「収穫時」 means once in EVERY harvest.
    #[test]
    fn d108_exchange_resolves_once_per_harvest_and_reopens_next_harvest() {
        // Surplus stone: exactly one exchange resolves in the round-4
        // harvest (the plan carries a single bool).
        let once = run_harvest(setup(3, 6), 4, true);
        assert_eq!(
            once.public.players[0].supply.stone, 2,
            "only one exchange in the round-4 harvest"
        );

        // 「収穫時」 means once in EVERY harvest: identical fresh setups
        // that declined round 4, topped up so the round-7 meal payment
        // never forces begging, then differing only in the round-7 choice,
        // so the round-7 deltas are exactly the printed exchange.
        let mut declined = run_harvest(setup(3, 6), 4, false);
        let mut accepted = run_harvest(setup(3, 6), 4, false);
        for game in [&mut declined, &mut accepted] {
            for player in &mut game.public.players {
                player.supply.food += 6;
            }
        }
        let declined = run_harvest(declined, 7, false);
        let accepted = run_harvest(accepted, 7, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.stone, 3, "the declined round-7 run keeps its stone");
        assert_eq!(
            after.stone,
            before.stone - 1,
            "exactly one more exchange in the round-7 harvest"
        );
        assert_eq!(
            after.food,
            before.food + 3,
            "3 more food on top of the identical round-7 meal payment"
        );
    }

    #[test]
    fn d108_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 108,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
