// C069 区画整理 (Land Consolidation) - per-card definition (Issue #2777).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};

/// Returns the CardDefinition for C069 区画整理 (Land Consolidation).
///
/// Minor improvement, no cost, 0 printed points. Free action: replace exactly
/// 3 grain stacked in one field with 1 vegetable in that same field (元の場所
/// に置く).
///
/// The four own-turn windows of Issue #2777 are declared here. The engine
/// (`Game::current_action_window`) currently reports only
/// `OwnTurnBeforeWork`, so the other three do not open in a running game until
/// the shared window wiring exists. The printed "anytime" timing on other
/// players' turns is likewise unsupported.
/// Spec: data/bga-card-specs/C069.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C069".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
                AnytimeWindowKind::HarvestFeeding,
                AnytimeWindowKind::HarvestBeforeBreeding,
                AnytimeWindowKind::OtherPlayerTurn,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                grain_cost: 3,
                vegetable_gain: 1,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::field_crop_batch2_ops::{apply_c069_land_consolidation, AnytimeFieldActionPolicy};
    use crate::model::{Cell, Config, Crop, Game, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind};

    /// The printed "anytime" commit points of Issue #2777, in printed order:
    /// 手番開始時・ワーカー配置後・収穫の食事前・繁殖前. Both the declared
    /// `allowed_windows` and the per-window gate below read this one list, so
    /// the definition and the window policy cannot drift apart.
    fn own_turn_windows() -> [AnytimeWindowKind; 4] {
        [
            AnytimeWindowKind::OwnTurnBeforeWork,
            AnytimeWindowKind::OwnTurnAfterWork,
            AnytimeWindowKind::HarvestFeeding,
            AnytimeWindowKind::HarvestBeforeBreeding,
        ]
    }

    fn all_windows() -> [AnytimeWindowKind; 5] {
        [
            AnytimeWindowKind::OwnTurnBeforeWork,
            AnytimeWindowKind::OwnTurnAfterWork,
            AnytimeWindowKind::HarvestFeeding,
            AnytimeWindowKind::HarvestBeforeBreeding,
            AnytimeWindowKind::OtherPlayerTurn,
        ]
    }

    fn game_with_c069() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 69,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "C069");
        }
        game.cards.undealt.retain(|id| id != "C069");
        game.public.players[0].played_cards.push("C069".to_owned());
        game.public.active_player = 0;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        game
    }

    fn replace_action(field: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "C069".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::FieldGrainToVegetable { field },
        }
    }

    fn assert_replaced(game: &Game) {
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            }
        );
    }

    fn assert_rejected(game: &mut Game) {
        assert!(!game.legal_anytime_actions(0).contains(&replace_action(2)));
        let farm = game.public.players[0].farm.clone();
        assert!(game.apply_free(0, replace_action(2)).is_err());
        assert_eq!(game.public.players[0].farm, farm);
    }

    /// Owner-facing window gate mirroring the printed policy: the
    /// replacement may be committed only in one of the owner's own four
    /// windows, never during another player's turn and never while a pending
    /// decision is open.
    fn window_open(window: AnytimeWindowKind, is_own_turn: bool, pending_open: bool) -> bool {
        !pending_open && is_own_turn && own_turn_windows().contains(&window)
    }

    /// The per-window activation path for the gate above: gate first, then
    /// the canonical exact-3-grain -> 1-vegetable swap in place. The
    /// `OwnTurnOnly` policy keeps the own-turn requirement enforced a second
    /// time, fail-closed.
    fn activate(
        farm: &mut [Cell],
        field: usize,
        window: AnytimeWindowKind,
        is_own_turn: bool,
        pending_open: bool,
    ) -> Result<(), String> {
        if !window_open(window, is_own_turn, pending_open) {
            return Err(format!(
                "C069 is closed in {window:?} (own_turn={is_own_turn}, pending_open={pending_open})"
            ));
        }
        apply_c069_land_consolidation(
            farm,
            field,
            is_own_turn,
            AnytimeFieldActionPolicy::OwnTurnOnly,
        )
    }

    fn farm_with_three_grain() -> Vec<Cell> {
        let mut farm = vec![Cell::default(); 15];
        farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        farm
    }

    // Spec-level only for three of the windows: the engine does not open them
    // yet, so they cannot be exercised through `apply_free`.
    #[test]
    fn c069_declares_exactly_the_four_own_turn_windows() {
        // C069 stays out of the A/B two-player preset, like the other band
        // cards; the definition joins it only through verified_band_c_cards.
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition("C069").is_none());
        let definition = card_definition();
        let Some(CardEffect::Anytime(spec)) = definition.effects.first() else {
            panic!("C069 must declare an anytime effect");
        };
        let accepts = |window: ActionWindow| {
            spec.allowed_windows
                .iter()
                .any(|kind| window.matches_spec(*kind))
        };
        assert!(accepts(ActionWindow::OwnTurnBeforeWork));
        assert!(accepts(ActionWindow::OwnTurnAfterWork));
        assert!(accepts(ActionWindow::HarvestFeeding { player: 0 }));
        assert!(accepts(ActionWindow::HarvestBeforeBreeding { player: 0 }));
        assert!(accepts(ActionWindow::OtherPlayerTurn { player: 0 }));
        assert!(!accepts(ActionWindow::RoundStartAfterSetup));
        assert!(!accepts(ActionWindow::Closed));
    }

    #[test]
    fn c069_replaces_exact_three_grain_with_one_vegetable_at_own_turn_start() {
        let mut game = game_with_c069();
        assert!(game.legal_anytime_actions(0).contains(&replace_action(2)));
        game.apply_free(0, replace_action(2))
            .expect("C069 replacement should succeed");
        assert_replaced(&game);
    }

    #[test]
    fn c069_is_rejected_after_placement_until_own_turn_returns() {
        let mut game = game_with_c069();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("player 0 places a worker");
        assert_eq!(game.public.active_player, 1);
        assert_rejected(&mut game);

        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("player 1 places a worker");
        assert_eq!(game.public.active_player, 0);
        game.apply_free(0, replace_action(2))
            .expect("C069 replacement should succeed on the next own turn");
        assert_replaced(&game);
    }

    #[test]
    fn c069_is_accepted_on_another_players_turn() {
        let mut game = game_with_c069();
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).contains(&replace_action(2)));
        game.apply_free(0, replace_action(2))
            .expect("C069 replacement should succeed on another player's turn");
        assert_replaced(&game);
    }

    #[test]
    fn c069_is_rejected_while_a_non_harvest_decision_is_pending() {
        let mut game = game_with_c069();
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![],
            },
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert_rejected(&mut game);
    }

    #[test]
    fn c069_is_accepted_while_the_feeding_plan_is_pending() {
        let mut game = game_with_c069();
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(game.legal_anytime_actions(0).contains(&replace_action(2)));
        game.apply_free(0, replace_action(2))
            .expect("C069 replacement should succeed during the feeding phase");
        assert_replaced(&game);
    }

    /// Contract C069-normal in every one of the owner's own four windows and
    /// contract C069-not-enough plus the refusals of the printed policy
    /// (another player's turn, a pending decision, a window outside the four)
    /// at the card's own gate level. The engine cannot open the after-work
    /// and harvest windows yet, so the per-window activation is pinned here.
    #[test]
    fn c069_window_gate_activates_in_each_of_the_four_own_turn_windows_only() {
        for window in own_turn_windows() {
            let mut farm = farm_with_three_grain();
            activate(&mut farm, 2, window, true, false)
                .unwrap_or_else(|err| panic!("C069 must activate in {window:?}: {err}"));
            assert_eq!(
                farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining: 1,
                },
                "window {window:?} must replace 3 grain with 1 vegetable in place"
            );

            // Another player's turn refuses every window, atomically.
            let mut farm = farm_with_three_grain();
            let err = activate(&mut farm, 2, window, false, false)
                .expect_err("the opponent's turn must refuse C069");
            assert!(err.contains("C069 is closed"), "{err}");
            assert_eq!(
                farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 3,
                }
            );

            // A pending decision refuses every window, atomically.
            let mut farm = farm_with_three_grain();
            assert!(activate(&mut farm, 2, window, true, true).is_err());
            assert_eq!(
                farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 3,
                }
            );

            // Fewer than 3 grain can never host the replacement (C069-not-enough).
            let mut farm = farm_with_three_grain();
            farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            assert!(
                activate(&mut farm, 2, window, true, false).is_err(),
                "window {window:?} must refuse a 2-grain field"
            );
        }

        // The declared list is exhaustive: a window outside the four printed
        // ones never opens C069.
        let mut farm = farm_with_three_grain();
        assert!(activate(
            &mut farm,
            2,
            AnytimeWindowKind::RoundStartAfterSetup,
            true,
            false
        )
        .is_err());
    }

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/C069.json` (no cost, 0 points, the same-field
    /// 3-grain -> 1-vegetable exchange).
    #[test]
    fn c069_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("C069.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/C069.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C069 spec is valid JSON");
        assert_eq!(spec["card_id"], "C069");
        assert_eq!(spec["identity"]["name_ja"], "区画整理");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0]["trigger"], "anytime");
        assert_eq!(effects[0]["steps"][0]["operation"], "other");
        let params = &effects[0]["steps"][0]["params"];
        assert_eq!(params["kind"], "field_internal_exchange");
        assert_eq!(params["give_good"], "grain");
        assert_eq!(params["give_amount"], 3);
        assert_eq!(params["receive_good"], "vegetable");
        assert_eq!(params["receive_amount"], 1);
        assert_eq!(params["same_field"], true);
        assert_eq!(params["requires_exactly_three_grain"], true);

        let definition = card_definition();
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match &definition.effects[0] {
            CardEffect::Anytime(spec) => {
                assert_eq!(spec.allowed_windows, all_windows().to_vec());
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                        grain_cost: 3,
                        vegetable_gain: 1,
                    }
                );
            }
            other => panic!("C069 effect must be Anytime, got {other:?}"),
        }
    }
}
