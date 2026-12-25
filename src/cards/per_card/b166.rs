// B166 牛飼いの女 (Cattle Feeder) - per-card definition (Issue #3228).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body, paraphrased from data/bga-card-base-ledger.csv row B166
// `card_text` (also data/bga-card-specs/B166.json): whenever the owner uses
// the Grain Seeds action space, they may pay 1 additional food to gain 1
// cattle. The payment is optional and repeats on every Grain Seeds use
// (spec effect `optional = true`, `frequency = every_use`,
// `decision_owner = owner`, `snapshot = after_event`).
//
// Cost, points and eligibility: occupation, no play cost, no printed
// prerequisite, 0 printed points, played area. Four players only
// (`eligible_2/3: no`, `eligible_4: yes` in the ledger; basis
// `consul_dirigens_rule`), expressed by the leading `MinimumPlayers(4)`
// prerequisite exactly as the band-B definition did.
//
// Vocabulary: the whole effect is existing vocabulary. The single
// `CardEffect::AfterWorkerOptionalBuySpecificAnimal` step rides the shared
// after-worker route: the registry indexes it under EventKind::WorkerPlaced
// (src/registry/builder.rs), src/card_events/conditions.rs admits the Grain
// Seeds trigger, and src/card_events/resolve.rs offers the payable animal
// placements built by worker::fixed_animal_purchase_options (the farm pet
// slot, free pastures, free stables, card holdings, or an immediately cooked
// cow when a hearth/oven allows it). The decision is the existing
// `PendingKind::Custom` payload `b166_cattle_purchase` handled by
// src/pending.rs and rendered by src/web.rs, so this file needs no engine
// change, no new CardEffect variant and no dedicated ops module.
//
// Spec: data/bga-card-specs/B166.json (review.status `bga_checked`,
// unresolved_fields [], test_case_ids B166-normal / B166-not-triggered; the
// agricola.cloudfree.jp page is a third-party BGA wiki cross-check, not an
// official Lookout source). Test contract: data/bga-card-tests/B166.json;
// the end-to-end engine/web coverage stays in tests/b166_cattle_feeder.rs.
//
// Moved from src/cards/band_b.rs (`verified_band_b_cards`) into this file per
// Issue #3228's one-card-one-file rule: a second id literal in the band file
// would be a duplicate definition site that scripts/audit_card_reachability.py
// --check rejects. Registration goes through build.rs's per-card collector:
// `verified_band_a_cards` appends `all_per_card_definitions()`, so B166 keeps
// reaching the default registry pool with no band-file entry (the same route
// as B091/B157), and player-count eligibility still comes from the ledger's
// `eligible_2/3/4` columns in src/registry.rs.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Space};

/// Returns the CardDefinition for B166 牛飼いの女 (Cattle Feeder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B166".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerOptionalBuySpecificAnimal {
                space: Space::GrainSeeds,
                animal: Animal::Cattle,
                food_cost: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind,
        CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::cards::{verified_band_a_cards, verified_band_b_cards};
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "B166";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B166.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B166.json"
    ));

    /// Definition parity with the ledger text, the spec and the test
    /// contract: occupation, no cost, no printed prerequisite, 0 points,
    /// played area, and one optional food-1-for-cattle-1 offer on every
    /// Grain Seeds use (the contract's B166-normal / B166-not-triggered
    /// cases).
    #[test]
    fn b166_definition_matches_the_printed_card() {
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("contract");
        assert_eq!(contract["card_id"], "B166");
        assert_eq!(contract["cases"][0]["id"], "B166-normal");
        assert_eq!(contract["cases"][1]["id"], "B166-not-triggered");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec");
        assert_eq!(spec["card_id"], "B166");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "牛飼いの女");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        let eligibility = &spec["bga"]["eligibility"];
        assert_eq!(eligibility, &serde_json::json!({"2": "no", "3": "no", "4": "yes"}));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(effect["conditions"][0]["params"]["space"], "grain_seeds");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        let choice = &effect["steps"][0]["params"];
        assert_eq!(choice["kind"], "choice");
        let option = &choice["options"][0];
        assert_eq!(option["give"], serde_json::json!([{"good": "food", "amount": 1}]));
        assert_eq!(option["receive"], serde_json::json!([{"good": "cattle", "amount": 1}]));

        let card = card_definition();
        assert_eq!(card.id, "B166");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerOptionalBuySpecificAnimal {
                    space: Space::GrainSeeds,
                    animal: Animal::Cattle,
                    food_cost: 1,
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B166 keeps reaching the default registry pool. The definition moved
    /// out of band_b.rs, so no band-B collector may list it anymore: a second
    /// site would be a duplicate the reachability audit rejects.
    #[test]
    fn b166_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(!verified_band_b_cards().iter().any(|card| card.id == CARD));

        let registry = crate::cards::default_registry();
        let entry = registry.get_by_external(CARD).expect("B166 in the registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::No);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    /// Four-player game with B166 in seat 0's played area. Empty pad cards
    /// keep the hand deal valid without adding another trigger, and every
    /// food balance starts at zero so each test controls affordability.
    fn setup() -> Game {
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
        let cfg = Config {
            players: 4,
            seed: 166,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(cfg, CardSet { definitions }).expect("4p B166 game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.food = 0;
        }
        game
    }

    fn use_grain_seeds(game: &mut Game) -> Transition {
        let action = Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        };
        game.apply_with_decisions(action)
            .unwrap_or_else(|e| panic!("Grain Seeds must be legal: {e}"))
    }

    /// B166-normal: paying 1 food after Grain Seeds costs exactly that food
    /// and puts the cattle on the owner's farm.
    #[test]
    fn b166_pays_one_food_for_one_cattle_after_grain_seeds() {
        let mut game = setup();
        let grain_before = game.public.players[0].supply.grain;
        game.public.players[0].supply.food = 1;
        let Transition::Paused(decision) = use_grain_seeds(&mut game) else {
            panic!("the owner must decide whether to buy the cattle");
        };
        assert_eq!(decision.player, 0);
        let kind = &decision.kind;
        let PendingKind::Custom { source_card, payload } = kind else {
            panic!("expected the B166 purchase decision: {kind:?}");
        };
        assert_eq!(source_card.as_str(), CARD);
        assert_eq!(payload["type"], serde_json::json!("b166_cattle_purchase"));
        assert_eq!(payload["cost"], serde_json::json!(1));
        let options = payload["options"].as_array().expect("options");
        assert!(!options.is_empty(), "an empty farm can hold the cattle");

        let pay = PendingResolution::Custom {
            payload: serde_json::json!({"option": 0}),
        };
        game.resolve_pending_and_resume(pay).expect("paying one food buys the cattle");
        assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
    }

    /// B166-not-triggered: declining the offer, or using Grain Seeds without
    /// the food to pay, leaves the farm and the food supply untouched.
    #[test]
    fn b166_declining_or_unaffordable_food_keeps_the_farm_unchanged() {
        let mut game = setup();
        game.public.players[0].supply.food = 1;
        assert!(matches!(use_grain_seeds(&mut game), Transition::Paused(_)));
        let decline = PendingResolution::Custom {
            payload: serde_json::json!({"option": null}),
        };
        game.resolve_pending_and_resume(decline).expect("declining the offer ends the turn");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 1);

        let mut broke = setup();
        assert_eq!(broke.public.players[0].supply.food, 0);
        assert!(matches!(use_grain_seeds(&mut broke), Transition::Completed));
        assert_eq!(broke.public.players[0].pet, None);
        assert_eq!(broke.public.players[0].supply.food, 0);
    }
}
