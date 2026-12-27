// A029 ビールベンチ (Ale-Benches) - per-card definition (波1a, Issue #2800).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;
use crate::returning_home::OtherPlayerFilter;
use std::collections::BTreeMap;

/// Returns the CardDefinition for A029 ビールベンチ (Ale-Benches).
///
/// Minor improvement, cost 1 wood, prerequisite 2 occupations (ledger
/// condition column 「職業2」 = the BGA spec `occupation_count n=2`, the A034
/// reading), 0 printed points. Printed body (ledger
/// `data/bga-card-base-ledger.csv` row A029, the source of truth for this
/// task): 「各ラウンドの帰宅フェイズに、小麦1だけを払えばボーナス1点を得る。
/// そうしたなら、ほかの各プレイヤーは食料1を得る。」
///
/// At the returning-home phase of each round the owner MAY pay exactly 1
/// grain to gain 1 bonus point; on acceptance every OTHER player gains 1
/// food (the owner gains no goods). The effect rides the existing
/// returning-home RoundEnd vocabulary end to end: the per-card variant
/// `CardEffect::ReturningHomeOptionalPayment` is collected by
/// `returning_home::scheduled_round_end_effects` into
/// `ReturningHomeOp::OptionalPayment { cost: grain 1, gain_points: 1,
/// grant_to_others: AllOthers food 1 }` (once per round), the queue pauses
/// with the owner's Accept/Decline decision
/// (`Continuation::ReturningHome`), and the resolution finishes the same
/// round tail (`Game::finish_round_end_after_pause`). The one-shot headless
/// path declines the printed 「may」 (the B017 "never spend without a
/// decision" precedent), so AI simulations never spend the grain.
///
/// The BGA spec (data/bga-card-specs/A029.json, `review.status:
/// bga_checked`) places the trigger at `round_end`; the executable
/// foundation test (`returning_home.rs`
/// `a029_round_end_optional_payment_accept_decline_and_unaffordable`) pins
/// the same `ReturningHomeStage::RoundEnd`. The ledger keeps
/// `implementation_status: not_started` for this card and the spec JSON
/// matches it (台帳CSV is frozen for this task), so the spec-side status
/// stays untouched (the A072 precedent).
///
/// Spec: data/bga-card-specs/A029.json, test contract:
/// data/bga-card-tests/A029.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A029".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::ReturningHomeOptionalPayment {
                cost: BTreeMap::from([(Good::Grain, 1)]),
                gain_goods: BTreeMap::new(),
                gain_points: 1,
                grant_to_others: Some((OtherPlayerFilter::AllOthers, Good::Food, 1)),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, verified_basic_card_set, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{
        is_returning_home_optional_payment_offer, scheduled_round_end_effects, OtherPlayerFilter,
        ReturningHomeOp, ReturningHomeResolution, ReturningHomeStage,
    };
    use std::collections::BTreeMap;

    const CARD: &str = "A029";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A029.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A029.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a029_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A029");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            }, CardEffect::ReturningHomeOptionalPayment {
                cost,
                gain_goods,
                gain_points,
                grant_to_others,
            }] => {
                assert_eq!(
                    cost,
                    &BTreeMap::from([(Good::Grain, 1)]),
                    "the printed payment is exactly 1 grain"
                );
                assert!(
                    gain_goods.is_empty(),
                    "the printed text grants the owner no goods"
                );
                assert_eq!(*gain_points, 1, "the printed payout is 1 bonus point");
                assert_eq!(
                    grant_to_others.as_ref(),
                    Some(&(OtherPlayerFilter::AllOthers, Good::Food, 1)),
                    "on acceptance each other player gains 1 food"
                );
            }
            other => panic!("unexpected A029 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A029 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 2 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_end");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "once_per_round");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "grain", "amount": 1 })
        );
        assert_eq!(effect["steps"][1]["operation"], "gain_points");
        assert_eq!(effect["steps"][1]["params"]["points"], 1);
        assert_eq!(effect["steps"][2]["operation"], "gain_resource");
        assert_eq!(
            effect["steps"][2]["params"],
            serde_json::json!({ "good": "food", "amount": 1, "target": "all_other_players" })
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A029 contract");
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
        for required in ["A029-normal", "A029-not-triggered", "A029-declined"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a029_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A029 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A029 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            assert!(card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::ReturningHomeOptionalPayment { .. })));
        }
    }

    // ---------------- scheduling ----------------

    /// Two-player game where seat 0 owns A029 and holds `grain` grain. The
    /// deal pool keeps its untouched composition: A029 is removed from the
    /// dealt hands/undealt piles before the fixture pins ownership.
    fn game_with_a029(grain: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 29,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A029");
        }
        game.cards.undealt.retain(|id| id != "A029");
        game.public.players[0].played_cards.push("A029".to_owned());
        game.public.players[0].supply.set(Good::Grain, grain);
        game.public.active_player = 0;
        game
    }

    /// Places the round's first three workers in rotation; the caller's next
    /// placement (seat 1's second) completes the round quota and reaches the
    /// returning-home / RoundEnd boundary.
    fn place_three_workers(game: &mut Game) {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("player 0 places a worker");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("player 1 places a worker");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("player 0 places a second worker");
    }

    fn resolution(res: ReturningHomeResolution) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(res).unwrap(),
        }
    }

    #[test]
    fn a029_schedules_once_per_round_at_the_round_end_stage() {
        let game = game_with_a029(1);
        let effects = scheduled_round_end_effects(&game);
        assert_eq!(effects.len(), 1, "one played copy schedules one entry");
        let effect = &effects[0];
        assert_eq!(effect.stage, ReturningHomeStage::RoundEnd);
        assert_eq!(effect.owner, 0);
        assert_eq!(effect.card_id, "A029");
        assert_eq!(effect.max_per_round, Some(1));
        match &effect.op {
            ReturningHomeOp::OptionalPayment {
                cost,
                gain_goods,
                gain_points,
                grant_to_others,
                extra_action,
                workerless_space,
            } => {
                assert_eq!(cost, &BTreeMap::from([(Good::Grain, 1)]));
                assert!(gain_goods.is_empty());
                assert_eq!(*gain_points, 1);
                assert_eq!(
                    grant_to_others.as_ref(),
                    Some(&(OtherPlayerFilter::AllOthers, Good::Food, 1))
                );
                assert!(extra_action.is_none() && workerless_space.is_none());
            }
            other => panic!("unexpected scheduled op: {other:?}"),
        }
        // The headless offer predicate stays honest against a non-offer
        // pending (the offer shape itself is checked end to end by the
        // accept test below).
        assert!(!is_returning_home_optional_payment_offer(
            &crate::pending::PendingDecision::new(
                0,
                0,
                crate::pending::PendingKind::ChooseGain {
                    source_card: "TEST".into(),
                    options: vec![],
                },
                String::new(),
                serde_json::json!({}),
            )
        ));
    }

    // ---------------- contract behaviour (real engine flow) ----------------

    /// A029-normal: accepting pays 1 grain, scores 1 bonus point and feeds
    /// every other player 1 food; the round then advances normally.
    #[test]
    fn a029_accept_pays_grain_scores_point_and_feeds_others() {
        let mut game = game_with_a029(1);
        place_three_workers(&mut game);
        let food_before: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|p| p.supply.get(Good::Food))
            .collect();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .expect("the final placement reaches the RoundEnd pause");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "the affordable optional payment must pause for the owner"
        );
        let pending = game.pending().expect("the A029 decision is stored");
        assert!(is_returning_home_optional_payment_offer(pending));
        assert_eq!(pending.player, 0);

        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::Accept))
            .expect("the accepted payment resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain),
            0,
            "the owner pays exactly 1 grain"
        );
        assert_eq!(game.public.players[0].bonus_points, 1);
        for (seat, before) in food_before.iter().enumerate() {
            let expected = if seat == 0 { *before } else { before + 1 };
            assert_eq!(
                game.public.players[seat].supply.get(Good::Food),
                expected,
                "only the other players gain 1 food"
            );
        }
        assert_eq!(game.public.round, 2, "the round advances after the pause");
        assert!(game.pending.is_none());
        // The printed frequency is per round: the fresh ledger schedules the
        // payment again for the next round.
        assert_eq!(
            scheduled_round_end_effects(&game).len(),
            1,
            "every round offers the payment again"
        );
    }

    /// A029-declined: declining leaves every supply and the bonus points
    /// untouched; the round still advances.
    #[test]
    fn a029_decline_keeps_the_grain_and_advances_the_round() {
        let mut game = game_with_a029(2);
        place_three_workers(&mut game);
        let food_before: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|p| p.supply.get(Good::Food))
            .collect();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .expect("the affordable optional payment must pause for the owner");
        assert!(matches!(transition, Transition::Paused(_)));
        game.resolve_pending_and_resume(resolution(ReturningHomeResolution::Decline))
            .expect("the declined payment resumes and finishes the round");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 2);
        assert_eq!(game.public.players[0].bonus_points, 0);
        for (seat, before) in food_before.iter().enumerate() {
            assert_eq!(
                game.public.players[seat].supply.get(Good::Food),
                *before,
                "declining grants nobody food"
            );
        }
        assert_eq!(game.public.round, 2);
        assert!(game.pending.is_none());
    }

    /// A029-not-triggered: without the grain the queue completes without a
    /// decision (the one-shot path never sees a pause) and the round
    /// advances.
    #[test]
    fn a029_without_grain_never_pauses() {
        let mut game = game_with_a029(0);
        place_three_workers(&mut game);
        let food_before: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|p| p.supply.get(Good::Food))
            .collect();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("an unaffordable optional payment never pauses the one-shot path");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(game.public.players[0].bonus_points, 0);
        for (seat, before) in food_before.iter().enumerate() {
            assert_eq!(game.public.players[seat].supply.get(Good::Food), *before);
        }
        assert_eq!(game.public.round, 2);
    }

    /// The one-shot headless path resolves the pause with the stored decline
    /// default: `apply` never surfaces the decision and never spends the
    /// grain (the B017 "never spend without a decision" precedent).
    #[test]
    fn a029_headless_one_shot_declines_the_optional_payment() {
        let mut game = game_with_a029(1);
        place_three_workers(&mut game);
        let food_before: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|p| p.supply.get(Good::Food))
            .collect();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("the headless default declines the printed may");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
        assert_eq!(game.public.players[0].bonus_points, 0);
        for (seat, before) in food_before.iter().enumerate() {
            assert_eq!(game.public.players[seat].supply.get(Good::Food), *before);
        }
        assert_eq!(game.public.round, 2);
    }
}
