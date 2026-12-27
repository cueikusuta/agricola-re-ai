// A048 削り馬 (Shaving Horse) - per-card definition (Issue #3195).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative):
//   「木材1以上を入庫する（ストックに入れる）たびに、その後あなたのストックに
//     木材5以上あれば木材1を食料3に交換でき、木材7以上あれば必ず交換しなければ
//     ならない。」
//
// Cost: 1 wood (ledger `wood:1`, spec play.cost), no prerequisite, 0 printed
// points, eligible in 2/3/4-player games, stays in the played area.
//
// Mechanism:
// - `CardEffect::AfterWoodDepositThresholdExchange` rides the after-worker
//   dispatch (`EventKind::WorkerPlaced` with the engine's pre-action player
//   snapshot, the same snapshot-diff pattern as B027 工具箱 / D027 再教育).
// - When the owner's own work turn increases `player.supply.wood` against
//   `prev.supply.wood` (`wood_deposited >= 1`):
//   - `wood_after < 5`: no exchange available.
//   - `5 <= wood_after <= 6`: opens an optional
//     `PendingKind::AfterWoodDepositThresholdExchange` decision when pausing
//     is permitted (declined on the headless one-shot path, matching B027 /
//     D027 / B016 / A108 precedent).
//   - `wood_after >= 7`: executes the mandatory 1 wood -> 3 food exchange
//     immediately without opening a decision.
// - Both paths reuse
//   `crate::threshold_and_cache_ops::apply_a048_shaving_horse_after_wood_deposit`
//   so the threshold rules live in a single place.
//
// Known boundary (recorded, not guessed):
// - Non-worker wood deposits (start-of-round deliveries such as B119/A081,
//   anytime exchanges, or gross wood gained and spent within the same action
//   where net `supply.wood <= prev.supply.wood`) and C117 補助作業員's
//   post-interrupt wood grant are not dispatched through the `WorkerPlaced`
//   snapshot diff. Promoting a generic `AfterGoodGain` hook across every
//   deposit site is tracked separately (`after_wood_gain` currently has only
//   A048 and E047 in `docs/unimplemented-vocabulary-inventory-2026-12-09.md`).
//
// Sources: ledger row A048 in `data/bga-card-base-ledger.csv`, spec
// `data/bga-card-specs/A048.json` (BGA card wiki ja/en cross-check), and test
// contract `data/bga-card-tests/A048.json`.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A048 削り馬 (Shaving Horse).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A048".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::AfterWoodDepositThresholdExchange],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

    const CARD: &str = "A048";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A048.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A048.json"
    ));

    fn game_with_a048(players: usize, seed: u64, wood: u32) -> Game {
        let mut game = Game::with_cards(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            card_set_for_game(players, true),
        )
        .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let owner = &mut game.public.players[seat];
        owner.played_cards.push(CARD.to_owned());
        owner.supply.wood = wood;
        game
    }

    #[test]
    fn a048_definition_matches_the_ledger_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWoodDepositThresholdExchange]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("valid A048 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("valid A048 contract JSON");
        assert_eq!(contract["card_id"], CARD);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|c| c["id"].as_str().expect("case id"))
            .collect();
        for required in ["A048-optional", "A048-mandatory", "A048-not-triggered"] {
            assert!(case_ids.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a048_is_collected_into_the_game_card_set_exactly_once() {
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().filter(|c| c.id.as_str() == CARD).count(),
            1,
            "A048 must be collected exactly once by build.rs"
        );
        let expected = card_definition();
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let matches: Vec<_> = set
                .definitions
                .iter()
                .filter(|c| c.id.as_str() == CARD)
                .collect();
            assert_eq!(
                matches.len(),
                1,
                "A048 must be registered exactly once for {players} players"
            );
            assert_eq!(matches[0], &expected);
        }
    }

    #[test]
    fn a048_effect_meta_is_registered() {
        let meta = effect_meta(&CardEffect::AfterWoodDepositThresholdExchange);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(meta.tag, "after_wood_deposit_threshold_exchange");
    }

    #[test]
    fn a048_forest_below_five_wood_does_not_trigger() {
        let mut game = game_with_a048(2, 4801, 2);
        let seat = game.public.active_player;
        game.public.accumulations.insert(Space::Forest, 2);
        let food_before = game.public.players[seat].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action must succeed");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[seat].supply.wood, 4);
        assert_eq!(game.public.players[seat].supply.food, food_before);
        game.validate().expect("valid game state");
    }

    #[test]
    fn a048_forest_five_wood_offers_optional_exchange_and_accepts() {
        let mut game = game_with_a048(2, 4802, 4);
        let seat = game.public.active_player;
        game.public.accumulations.insert(Space::Forest, 1);
        let food_before = game.public.players[seat].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action must succeed");
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("A048 must offer optional exchange at 5 wood"),
        };
        assert_eq!(pending.player, seat);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWoodDepositThresholdExchange {
                source_card: CARD.to_owned(),
                wood_deposited: 1,
                wood_after: 5,
            }
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWoodDepositThresholdExchange {
                exchange: true,
            })
            .expect("accepting A048 optional exchange must succeed");
        assert_eq!(done, Transition::Completed);
        assert_eq!(game.public.players[seat].supply.wood, 4);
        assert_eq!(game.public.players[seat].supply.food, food_before + 3);
        game.validate().expect("valid game state after exchange");
    }

    #[test]
    fn a048_forest_six_wood_declines_optional_exchange() {
        let mut game = game_with_a048(2, 4803, 4);
        let seat = game.public.active_player;
        game.public.accumulations.insert(Space::Forest, 2);
        let food_before = game.public.players[seat].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action must succeed");
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("A048 must offer optional exchange at 6 wood"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterWoodDepositThresholdExchange {
                source_card: CARD.to_owned(),
                wood_deposited: 2,
                wood_after: 6,
            }
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWoodDepositThresholdExchange {
                exchange: false,
            })
            .expect("declining A048 optional exchange at 6 wood must succeed");
        assert_eq!(done, Transition::Completed);
        assert_eq!(game.public.players[seat].supply.wood, 6);
        assert_eq!(game.public.players[seat].supply.food, food_before);
        game.validate().expect("valid game state after decline");
    }

    #[test]
    fn a048_forest_seven_plus_wood_exchanges_mandatorily() {
        let mut game = game_with_a048(2, 4804, 4);
        let seat = game.public.active_player;
        game.public.accumulations.insert(Space::Forest, 3);
        let food_before = game.public.players[seat].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action must succeed");
        assert_eq!(
            transition,
            Transition::Completed,
            "mandatory exchange at 7+ wood resolves immediately without pausing"
        );
        assert!(!game.has_pending());
        assert_eq!(game.public.players[seat].supply.wood, 6);
        assert_eq!(game.public.players[seat].supply.food, food_before + 3);
        game.validate().expect("valid game state after mandatory exchange");
    }

    #[test]
    fn a048_validate_resolution_rejects_decline_at_seven_wood() {
        let decision = PendingDecision::new(
            0,
            0,
            PendingKind::AfterWoodDepositThresholdExchange {
                source_card: CARD.to_owned(),
                wood_deposited: 1,
                wood_after: 7,
            },
            String::new(),
            serde_json::json!({ "card": CARD }),
        );
        assert!(decision
            .validate_resolution(&PendingResolution::AfterWoodDepositThresholdExchange {
                exchange: false,
            })
            .is_err());
        assert!(decision
            .validate_resolution(&PendingResolution::AfterWoodDepositThresholdExchange {
                exchange: true,
            })
            .is_ok());
        assert_eq!(
            decision.kind.default_resolution(),
            Some(PendingResolution::AfterWoodDepositThresholdExchange { exchange: true })
        );
    }

    #[test]
    fn a048_non_wood_gain_and_wood_spend_do_not_trigger() {
        let mut game = game_with_a048(2, 4805, 8);
        let seat = game.public.active_player;
        let food_before = game.public.players[seat].supply.food;
        game.public.accumulations.insert(Space::ClayPit, 1);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .expect("clay pit action must succeed");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(game.public.players[seat].supply.wood, 8);
        assert_eq!(game.public.players[seat].supply.food, food_before);

        // Next turn by the other seat so the owner acts again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        // Building a stable spends 2 wood (8 -> 6): no deposit, no trigger.
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![1],
                },
            })
            .expect("building a stable must succeed");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[seat].supply.wood, 6);
        assert_eq!(game.public.players[seat].supply.food, food_before);
        game.validate().expect("valid game state");
    }

    #[test]
    fn a048_playing_a048_itself_does_not_trigger_on_play_turn() {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 4806,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.cards.hands[seat].push(CARD.to_owned());
        game.public.players[seat].supply.wood = 8;
        let food_before = game.public.players[seat].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            })
            .expect("playing A048 must succeed");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending());
        assert!(game.public.players[seat]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert_eq!(game.public.players[seat].supply.wood, 7);
        assert_eq!(game.public.players[seat].supply.food, food_before);
        game.validate().expect("valid game state");
    }

    #[test]
    fn a048_other_player_wood_deposit_does_not_trigger_owner() {
        let mut game = game_with_a048(2, 4807, 4);
        let owner = game.public.active_player;
        let other = 1 - owner;
        game.public.players[other].supply.wood = 5;
        game.public.accumulations.insert(Space::Forest, 2);
        let other_food_before = game.public.players[other].supply.food;

        // Owner passes turn on Day Laborer (no wood deposit; the day-laborer
        // food grant lands on the owner, so the baseline below is captured
        // after this turn and only guards the other player's Forest action).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        let owner_food_before = game.public.players[owner].supply.food;

        // Other player takes Forest (5 -> 7 wood): A048 belongs to `owner`.
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("other player forest action must succeed");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[other].supply.wood, 7);
        assert_eq!(game.public.players[other].supply.food, other_food_before);
        assert_eq!(game.public.players[owner].supply.wood, 4);
        assert_eq!(game.public.players[owner].supply.food, owner_food_before);
        game.validate().expect("valid game state");
    }

    #[test]
    fn a048_headless_apply_declines_optional_and_applies_mandatory() {
        // Optional (5 wood): headless one-shot apply declines.
        let mut optional_game = game_with_a048(2, 4808, 4);
        let seat = optional_game.public.active_player;
        optional_game.public.accumulations.insert(Space::Forest, 1);
        let food_before = optional_game.public.players[seat].supply.food;
        optional_game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("headless apply at 5 wood must succeed");
        assert_eq!(optional_game.public.players[seat].supply.wood, 5);
        assert_eq!(optional_game.public.players[seat].supply.food, food_before);

        // Mandatory (7 wood): headless one-shot apply still converts.
        let mut mandatory_game = game_with_a048(2, 4809, 4);
        let seat = mandatory_game.public.active_player;
        mandatory_game.public.accumulations.insert(Space::Forest, 3);
        let food_before = mandatory_game.public.players[seat].supply.food;
        mandatory_game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("headless apply at 7 wood must succeed");
        assert_eq!(mandatory_game.public.players[seat].supply.wood, 6);
        assert_eq!(
            mandatory_game.public.players[seat].supply.food,
            food_before + 3
        );
    }

    #[test]
    fn a048_copse_and_grove_also_trigger() {
        // 3-player game has Grove; 4-player game has Copse.
        let mut g3 = game_with_a048(3, 4810, 5);
        let seat = g3.public.active_player;
        g3.public.accumulations.insert(Space::Grove, 2);
        let food_before = g3.public.players[seat].supply.food;
        let transition = g3
            .apply_with_decisions(Action {
                space: Space::Grove,
                detail: Detail::None,
            })
            .expect("grove action must succeed");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(g3.public.players[seat].supply.wood, 6);
        assert_eq!(g3.public.players[seat].supply.food, food_before + 3);
        g3.validate().expect("valid 3p game state");

        let mut g4 = game_with_a048(4, 4811, 5);
        let seat = g4.public.active_player;
        g4.public.accumulations.insert(Space::Copse, 1);
        let food_before = g4.public.players[seat].supply.food;
        let transition = g4
            .apply_with_decisions(Action {
                space: Space::Copse,
                detail: Detail::None,
            })
            .expect("copse action must succeed");
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("A048 must offer optional exchange on copse"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterWoodDepositThresholdExchange {
                source_card: CARD.to_owned(),
                wood_deposited: 1,
                wood_after: 6,
            }
        );
        g4.resolve_pending_and_resume(PendingResolution::AfterWoodDepositThresholdExchange {
            exchange: true,
        })
        .expect("accepting exchange on copse must succeed");
        assert_eq!(g4.public.players[seat].supply.wood, 5);
        assert_eq!(g4.public.players[seat].supply.food, food_before + 3);
        g4.validate().expect("valid 4p game state");
    }
}
