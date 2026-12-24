// A056 かご (Basket) - per-card definition (Issue #3106, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from src/cards/after_worker_space.rs. Keeping both the shared
// literal and this file would be a duplicate definition site that
// scripts/audit_card_reachability.py --check rejects.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A056 かご (Basket).
///
/// Minor improvement, 1 reed, 0 printed points, no prerequisites (ledger
/// `data/bga-card-base-ledger.csv` row A056; spec
/// `data/bga-card-specs/A056.json`). Printed text (ledger `card_text`):
/// 「木材の累積スペースを使うたびに、すぐに木材2を食料3に交換できる。そうした場合、
/// 交換した木材は、その累積スペースに置く。」
///
/// Effect: one `CardEffect::AfterWorkerOptionalExchange` per wood
/// accumulation space (spec trigger `after_worker_space`, condition
/// `worker_space_used` over Forest / Copse / Grove), 2 wood for 3 food,
/// `optional: true`, `frequency: every_use`, permanent. The A056-specific
/// `return_to: accumulation_space` half is resolved by the dedicated
/// `("A056", "optional_exchange")` arm in `apply_after_worker_optional_decision`
/// (src/card_events/worker.rs): the paid 2 wood are placed onto the used
/// accumulation space through the public accumulations map, exactly like the
/// A108 キノコ探し and B017 森林鋤 space returns (the shared B063 味見 arm pays
/// to the supply only and is untouched). The offer only appears when the
/// 2 wood are payable, and the headless one-shot path declines the printed
/// 「〜できる」 exchange (pending.rs decline list, B017/B060 precedent).
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends every non-C per-card definition (excluding D009/A036/D056 by id),
/// so the default registry keeps registering A056 exactly once, with the
/// same definition it carried inside `verified_after_worker_space_cards`.
/// Test contract: `data/bga-card-tests/A056.json`
/// (`A056-normal` / `A056-not-triggered`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A056".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![
            // 「木材の累積スペース」= the three wood accumulation spaces on
            // the current boards; one effect row per space, the same shape
            // B017 森林鋤 uses for its three wood spaces.
            CardEffect::AfterWorkerOptionalExchange {
                space: Space::Forest,
                give: Good::Wood,
                give_amount: 2,
                receive: Good::Food,
                receive_amount: 3,
            },
            CardEffect::AfterWorkerOptionalExchange {
                space: Space::Copse,
                give: Good::Wood,
                give_amount: 2,
                receive: Good::Food,
                receive_amount: 3,
            },
            CardEffect::AfterWorkerOptionalExchange {
                space: Space::Grove,
                give: Good::Wood,
                give_amount: 2,
                receive: Good::Food,
                receive_amount: 3,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "A056";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A056.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A056.json"
    ));

    fn config(players: usize, seed: u64, additional: bool) -> Config {
        Config {
            seed,
            additional_action_space_enabled: additional,
            players,
        }
    }

    /// A game whose active player owns A056 with `wood` wood in supply.
    /// Teleport A056 into exactly one zone (the B058/PR-#385 pattern): clear
    /// every hand AND the undealt pile, otherwise a seed that did not deal
    /// A056 leaves it in `undealt` while it also sits in the played area, and
    /// the one-zone card partition breaks at the next full validation.
    fn game_with_a056(cfg: Config, wood: u32) -> Game {
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[seat];
        owner.played_cards.push(ID.to_string());
        owner.supply.wood = wood;
        game
    }

    /// Assert the paused decision is A056's optional exchange on `space` and
    /// confirm it (the A108 resolution shape: `{"confirmed": true}`).
    fn confirm_pending_a056_exchange(game: &mut Game, space: Space) {
        let pending = game
            .pending()
            .expect("A056 must pause on the exchange offer");
        let PendingKind::Custom {
            source_card,
            payload,
            ..
        } = &pending.kind
        else {
            panic!(
                "A056 offers a Custom optional decision, got {:?}",
                pending.kind
            );
        };
        assert_eq!(source_card, ID);
        assert_eq!(
            payload.get("action").and_then(|v| v.as_str()),
            Some("optional_exchange"),
            "A056 rides the shared optional-exchange decision shape"
        );
        assert_eq!(
            payload
                .get("space")
                .and_then(|v| serde_json::from_value::<Space>(v.clone()).ok()),
            Some(space),
            "the exchange is offered on the space that was just used"
        );
        assert_eq!(
            payload
                .get("cost_good")
                .and_then(|v| serde_json::from_value::<Good>(v.clone()).ok()),
            Some(Good::Wood),
            "the printed exchange pays wood"
        );
        assert_eq!(
            payload.get("cost_amount").and_then(|v| v.as_u64()),
            Some(2),
            "the printed exchange pays 2 wood"
        );
        assert_eq!(
            payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value::<Good>(v.clone()).ok()),
            Some(Good::Food)
        );
        assert_eq!(
            payload.get("receive_amount").and_then(|v| v.as_u64()),
            Some(3),
            "the printed exchange grants 3 food"
        );
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("the confirmed A056 exchange must resume the action");
    }

    /// Definition parity with the printed card (ledger row A056), the spec
    /// JSON (`data/bga-card-specs/A056.json`) and the test contract
    /// (`data/bga-card-tests/A056.json` cases `A056-normal` /
    /// `A056-not-triggered`).
    #[test]
    fn a056_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // 「木材の累積スペースを使うたびに」: Forest / Copse / Grove.
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Copse,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Grove,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
            ]
        );
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "A056 prints no prerequisites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A056 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "かご");
        assert_eq!(spec["identity"]["name_en"], "Basket");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "reed");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["optional"], serde_json::json!(true));
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["snapshot"], "after_event");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "exchange");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["give"][0]["good"], "wood");
        assert_eq!(step["params"]["give"][0]["amount"], 2);
        assert_eq!(step["params"]["receive"][0]["good"], "food");
        assert_eq!(step["params"]["receive"][0]["amount"], 3);
        assert_eq!(step["params"]["return_to"], "accumulation_space");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("A056 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["A056-normal", "A056-not-triggered"]);
        assert_eq!(cases[0]["setup"]["wood"], 2);
        assert_eq!(cases[0]["action"]["use_space"], "forest");
        assert_eq!(cases[0]["action"]["exchange"], serde_json::json!(true));
        assert_eq!(cases[0]["expected"]["wood_delta"], -2);
        assert_eq!(cases[0]["expected"]["food_delta"], 3);
        assert_eq!(cases[0]["expected"]["space_wood_delta"], 2);
        assert_eq!(cases[1]["action"]["use_space"], "clay_pit");
        assert_eq!(cases[1]["expected"]["wood_delta"], 0);
        assert_eq!(cases[1]["expected"]["food_delta"], 0);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    /// Issue #3106 completion condition: build.rs collects the definition
    /// exactly once (the shared `verified_after_worker_space_cards` literal
    /// is gone), and the band-A chain keeps the card registered and dealt at
    /// every eligible player count (spec eligibility 2/3/4 = yes).
    #[test]
    fn a056_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("A056 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "A056 is dealt at {players} players"
            );
        }
    }

    /// A056-normal (spec case, wood 2, Forest, exchange): relative to the
    /// state right after the space payout the exchange spends 2 wood
    /// (`wood_delta` -2), grants 3 food (`food_delta` +3) and places the
    /// exchanged wood onto Forest (`space_wood_delta` +2).
    #[test]
    fn a056_normal_forest_exchange_returns_wood_to_space() {
        let mut game = game_with_a056(config(2, 0xA056, false), 2);
        let seat = game.public.active_player;
        let wood_before = game.public.players[seat].supply.wood;
        let food_before = game.public.players[seat].supply.food;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("using Forest must be legal");
        // The pause happens AFTER the core action paid out Forest's own wood.
        let Transition::Paused(_) = tr else {
            panic!("A056 must offer the exchange after a wood accumulation space use");
        };
        let wood_after_space = game.public.players[seat].supply.wood;
        assert_eq!(
            wood_after_space,
            wood_before + 3,
            "round-1 Forest pays out its own 3 wood before the exchange offer"
        );
        assert!(
            !game.public.accumulations.contains_key(&Space::Forest),
            "Forest pays out everything it holds"
        );

        confirm_pending_a056_exchange(&mut game, Space::Forest);

        let p = &game.public.players[seat];
        assert_eq!(
            p.supply.wood,
            wood_before + 1,
            "spec A056-normal wood_delta -2: 3 gained, 2 exchanged away"
        );
        assert_eq!(
            p.supply.food,
            food_before + 3,
            "spec A056-normal food_delta +3"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest),
            Some(&2),
            "spec A056-normal space_wood_delta +2: the exchanged wood is placed on Forest"
        );
    }

    /// The 2-player additional Copse (1 wood) fires the same exchange: the
    /// second effect row covers Copse (seed proven by the A108 Copse test).
    #[test]
    fn a056_copse_exchange_returns_wood_to_space() {
        let mut game = game_with_a056(config(2, 0xA108, true), 2);
        let seat = game.public.active_player;
        let food_before = game.public.players[seat].supply.food;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Copse,
                detail: Detail::None,
            })
            .expect("using Copse must be legal");
        assert!(matches!(tr, Transition::Paused(_)));

        confirm_pending_a056_exchange(&mut game, Space::Copse);

        let p = &game.public.players[seat];
        assert_eq!(p.supply.wood, 1, "Copse 1 wood + 2 held - 2 exchanged");
        assert_eq!(p.supply.food, food_before + 3);
        assert_eq!(
            game.public.accumulations.get(&Space::Copse),
            Some(&2),
            "the exchanged wood is placed back onto Copse"
        );
    }

    /// The 3-player Grove (2 wood) fires the exchange too: the third effect
    /// row covers Grove.
    #[test]
    fn a056_three_players_grove_exchange_returns_wood_to_space() {
        let mut game = game_with_a056(config(3, 0x5157, false), 0);
        let seat = game.public.active_player;
        let food_before = game.public.players[seat].supply.food;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Grove,
                detail: Detail::None,
            })
            .expect("using Grove must be legal");
        assert!(matches!(tr, Transition::Paused(_)));

        confirm_pending_a056_exchange(&mut game, Space::Grove);

        let p = &game.public.players[seat];
        assert_eq!(p.supply.wood, 0, "Grove 2 wood - 2 exchanged");
        assert_eq!(p.supply.food, food_before + 3);
        assert_eq!(
            game.public.accumulations.get(&Space::Grove),
            Some(&2),
            "the exchanged wood is placed back onto Grove"
        );
    }

    /// A056-not-triggered (spec case, wood 2, ClayPit): a non-wood space
    /// never offers the exchange — the action completes without a pause and
    /// neither the wood nor the food moves.
    #[test]
    fn a056_not_triggered_on_clay_pit() {
        let mut game = game_with_a056(config(2, 0xA056, false), 2);
        let seat = game.public.active_player;
        let wood_before = game.public.players[seat].supply.wood;
        let food_before = game.public.players[seat].supply.food;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .expect("using ClayPit must be legal");
        assert_eq!(
            tr,
            Transition::Completed,
            "A056 must not pause on a non-wood space"
        );
        assert_eq!(
            game.public.players[seat].supply.wood, wood_before,
            "spec A056-not-triggered wood_delta 0: the exchange never fired"
        );
        assert_eq!(
            game.public.players[seat].supply.food, food_before,
            "spec A056-not-triggered food_delta 0"
        );
        assert!(!game.has_pending());
    }

    /// The headless one-shot `apply` declines the printed 「〜できる」
    /// exchange (`PendingKind::default_resolution`, B017/B060/A108
    /// precedent): the board state is exactly the non-owner's — the exchange
    /// never spends or returns anything.
    #[test]
    fn a056_headless_apply_declines_and_matches_a_non_owner_game() {
        let mut owner_game = game_with_a056(config(2, 0xA056, false), 0);
        let owner_seat = owner_game.public.active_player;
        owner_game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("headless Forest use must resolve with the declined default");
        assert!(!owner_game.has_pending());

        let mut plain_game = Game::with_cards(config(2, 0xA056, false), card_set_for_game(2, true))
            .expect("valid card-enabled game");
        let plain_seat = plain_game.public.active_player;
        assert_eq!(plain_seat, owner_seat, "same seed, same seat");
        plain_game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("plain Forest use resolves");

        let owner_p = &owner_game.public.players[owner_seat];
        let plain_p = &plain_game.public.players[plain_seat];
        assert_eq!(
            owner_p.supply.wood, plain_p.supply.wood,
            "declined A056 = no exchange"
        );
        assert_eq!(
            owner_p.supply.food, plain_p.supply.food,
            "declined A056 grants no food"
        );
        assert_eq!(
            owner_game.public.accumulations.get(&Space::Forest),
            plain_game.public.accumulations.get(&Space::Forest),
            "declined A056 returns no wood to Forest"
        );
        assert_eq!(
            owner_game.public.accumulations.get(&Space::Forest),
            None,
            "nothing was returned: Forest paid out everything"
        );
    }

    /// Only the card owner is offered the exchange: another seat using a
    /// wood space completes without a pause and the owner's supply is
    /// untouched.
    #[test]
    fn a056_non_owner_use_is_ignored() {
        let mut game = Game::with_cards(config(2, 0xA056, false), card_set_for_game(2, true))
            .expect("valid card-enabled game");
        let actor = game.public.active_player;
        let owner = 1 - actor;
        // Teleport A056 into the owner's played area so it still occupies
        // exactly one zone (see `game_with_a056`).
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.players[owner].played_cards.push(ID.to_string());
        game.public.players[owner].supply.wood = 3;
        let owner_food = game.public.players[owner].supply.food;
        let owner_wood = game.public.players[owner].supply.wood;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("the non-owner's Forest use must resolve");
        assert_eq!(
            tr,
            Transition::Completed,
            "A056 must not pause for a non-owner's wood space use"
        );
        assert_eq!(game.public.players[owner].supply.wood, owner_wood);
        assert_eq!(game.public.players[owner].supply.food, owner_food);
    }
}
