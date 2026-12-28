// A061 箕 (Winnowing Fan) - per-card definition (Issue #2830, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A061 箕 (Winnowing Fan).
///
/// Minor improvement, cost 1 reed, 0 printed points (ledger
/// `data/bga-card-base-ledger.csv` row A061; printed body:
/// 「各収穫の畑フェイズの後に、パンマーク進歩を使って小麦1だけを食料に
/// 換えられる。（これは「パンを焼く」アクションとみなさない）」).
/// After the field phase of each harvest, the owner may convert exactly
/// 1 grain into food when a bread-marked (baking) improvement is in play.
///
/// Spec/ledger reconciliation (the card asked to check both against the
/// printed body):
/// - 所持前提: the printed 「パンマーク進歩を使って」 requires a bread-marked
///   improvement in play; the spec JSON carried `conditions: []` (no
///   possession condition). The printed body and the test contract
///   (`data/bga-card-tests/A061.json` case `A061-no-improvement`:
///   `grain_baked: 0` without a baking improvement) are authoritative, so the
///   execution gates on the engine's bake-action predicate
///   (`engine::can_bake_bread`: the fireplace/hearth/oven family — the same
///   set the E067 穀物袋 handler counts).
/// - 換算率: the printed body names no numeric rate; the ledger's source
///   (Consul Dirigens rules PDF) and the spec's `food_per_grain: 2` with the
///   contract case `A061-normal` (`food_delta: 2`) fix the rate at
///   1 grain -> 2 food.
/// - trigger: the spec JSON still says `trigger: after_harvest`, but the
///   printed 「各収穫の畑フェイズの後に」 (after the FIELD phase) is
///   authoritative — the converted food must be usable for the feeding phase
///   that follows.
///
/// Implementation rides the shared A118 樹木庭師 field-phase-exchange
/// vocabulary `CardEffect::HarvestFieldOptionalExchange` as the definition
/// marker; the exchange is plan-driven via `FeedingPlan::a061_bake`
/// (`src/harvest.rs`), executed in the pre-feeding pass of
/// `Game::finish_harvest_feeding` so the converted food can cover meals, and
/// the generic dispatcher scan stays dormant for this variant (same as A118).
/// The printed effect is a single unit (「小麦1だけ」), so the plan carries a
/// bool: at most one such exchange resolves per harvest. The conversion is
/// deliberately NOT routed through the `engine::bake_bread*` helpers, so no
/// bake-bread trigger chain fires — the printed
/// 「これは「パンを焼く」アクションとみなさない」 (`harvest_conversion_ops`
/// records the same `counts_as_bake_action = false` metadata).
///
/// Spec: data/bga-card-specs/A061.json, test contract:
/// data/bga-card-tests/A061.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A061".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![CardEffect::HarvestFieldOptionalExchange {
            cost: Good::Grain,
            cost_amount: 1,
            gain: Good::Food,
            gain_amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Improvement};

    const CARD: &str = "A061";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A061.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A061.json"
    ));

    #[test]
    fn a061_real_feeding_exchange_accepts_a060_as_bread_marked_source() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        use crate::pending::Transition;

        let set = card_set_for_game(2, true);
        let featured = [CARD, "A060"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 && kind == CardKind::MinorImprovement {
                    2
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 61,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let minor = |id: &str| Detail::PlayMinor {
            card_id: id.into(),
        };
        let buy = || Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        };
        work(&mut game, 0, Space::ReedBank, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::MeetingPlace, minor(CARD));
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 3);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        let fireplace_bought = game.legal_spaces().contains(&Space::MajorImprovement);
        if fireplace_bought {
            work(&mut game, 0, Space::MajorImprovement, buy());
        } else {
            work(&mut game, 0, Space::Fishing, Detail::None);
        }
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 4);
        if fireplace_bought {
            work(&mut game, 0, Space::MeetingPlace, minor("A060"));
        } else {
            work(&mut game, 0, Space::MajorImprovement, buy());
        }
        work(&mut game, 1, Space::ReedBank, Detail::None);
        if fireplace_bought {
            work(&mut game, 0, Space::Fishing, Detail::None);
        } else {
            work(&mut game, 0, Space::MeetingPlace, minor("A060"));
        }
        assert_eq!(game.public.active_player, 1);
        assert!(game.will_harvest_after_work());
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert!(owner.played_cards.iter().any(|id| id == "A060"));
        assert!(!owner.improvements.contains(&Improvement::Fireplace2));
        assert!(game.public.improvement_market.contains(&Improvement::Fireplace2));
        assert!(!crate::engine::can_bake_bread(owner));
        assert!(crate::engine::can_bake_registered(&game.card_set, owner));
        let grain = owner.supply.grain;
        let food = owner.supply.food;
        assert!(grain > 0 && food >= 4);
        for accepted in [false, true] {
            let mut branch = game.clone();
            let mut feeding = vec![FeedingPlan::default(); 2];
            feeding[0].a061_bake = accepted;
            let breeding: Vec<_> = branch.public.players.iter().map(BreedingPlan::simple).collect();
            let done = branch
                .apply_with_plans(
                    Action {
                        space: Space::Forest,
                        detail: Detail::None,
                    },
                    Some(feeding),
                    Some(breeding),
                    &crate::harvest::SimpleHarvestDetails,
                )
                .unwrap();
            assert!(matches!(done, Transition::Completed));
            assert_eq!(branch.public.round, 5);
            let owner = &branch.public.players[0];
            let used = u32::from(accepted);
            assert_eq!(owner.supply.grain, grain - used);
            assert_eq!(owner.supply.food, food - 4 + used * 2);
            assert_eq!(owner.begging, 0);
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a061_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A061");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFieldOptionalExchange {
                cost,
                cost_amount,
                gain,
                gain_amount,
            }] => {
                assert_eq!(*cost, Good::Grain, "the printed unit is exactly 1 grain");
                assert_eq!(*cost_amount, 1, "the printed unit is exactly 1 grain");
                assert_eq!(*gain, Good::Food);
                assert_eq!(
                    *gain_amount, 2,
                    "the printed conversion rate is 1 grain -> 2 food"
                );
            }
            other => panic!("unexpected A061 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A061 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "reed", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        // The spec trigger token still reads `after_harvest`; the printed
        // ledger body (「各収穫の畑フェイズの後に」) is authoritative and the
        // conversion runs after the field phase of each harvest — see the
        // file header. The step parameters below match the printed body.
        assert_eq!(effect["steps"][0]["params"]["kind"], "bake_single_grain");
        assert_eq!(effect["steps"][0]["params"]["food_per_grain"], 2);
        assert_eq!(
            effect["steps"][0]["params"]["counts_as_bake_bread"],
            serde_json::json!(false),
            "the printed body excludes this from the Bake Bread action"
        );
        assert_eq!(effect["optional"], serde_json::json!(true));
        assert_eq!(effect["frequency"], "every_harvest");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A061 contract");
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
            .map(|id| id.as_str().expect("id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        for required in ["A061-normal", "A061-multiple", "A061-no-improvement"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a061_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A061 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A061 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Reed, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with A061 in seat 0's played area at round 4 (a
    /// harvest round). `fireplace` arms the bread-marked-improvement gate
    /// with a Fireplace; 6 stored food covers the whole family's meals so
    /// the feeding phase never consumes the baked food.
    fn game_with_a061(grain: u32, food: u32, fireplace: bool) -> Game {
        let set = card_set_for_game(2, true);
        let config = Config {
            players: 2,
            seed: 61,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let me = &mut game.public.players[0];
        me.played_cards.push(CARD.to_owned());
        me.supply.grain = grain;
        me.supply.food = food;
        if fireplace {
            me.improvements.push(Improvement::Fireplace2);
        }
        game.public.round = 4;
        game
    }

    /// Runs one round-4 harvest for the prepared game with `a061_bake` as
    /// seat 0's plan choice. Every other plan field stays at its default, so
    /// a control run with the flag declined isolates exactly the printed
    /// conversion.
    fn run_harvest(mut game: Game, a061_bake: bool) -> Game {
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0].a061_bake = a061_bake;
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

    /// Contract case A061-normal: grain -1, food +2 relative to the declined
    /// control run (all other harvest steps are identical between the runs).
    #[test]
    fn a061_normal_bakes_exactly_one_grain_for_two_food() {
        let declined = run_harvest(game_with_a061(1, 6, true), false);
        let baked = run_harvest(game_with_a061(1, 6, true), true);
        assert_eq!(
            baked.public.players[0].supply.grain,
            declined.public.players[0].supply.grain - 1,
            "exactly one grain is paid"
        );
        assert_eq!(
            baked.public.players[0].supply.food,
            declined.public.players[0].supply.food + 2,
            "the conversion yields 2 food"
        );
    }

    /// Contract case A061-multiple: with 2 grain in stock the owner still
    /// bakes at most 1 grain this harvest (the printed 「小麦1だけ」 is a
    /// single unit; the plan flag resolves at most once per harvest).
    #[test]
    fn a061_bakes_at_most_one_grain_per_harvest() {
        let declined = run_harvest(game_with_a061(2, 6, true), false);
        let baked = run_harvest(game_with_a061(2, 6, true), true);
        assert_eq!(
            baked.public.players[0].supply.grain,
            declined.public.players[0].supply.grain - 1,
            "a second grain must stay unbaked"
        );
        assert_eq!(
            baked.public.players[0].supply.food,
            declined.public.players[0].supply.food + 2
        );
    }

    /// Contract case A061-no-improvement: without a bread-marked (baking)
    /// improvement in play the conversion never fires (grain_delta 0,
    /// food_delta 0 relative to the declined control run).
    #[test]
    fn a061_without_a_baking_improvement_bakes_nothing() {
        let declined = run_harvest(game_with_a061(1, 6, false), false);
        let baked = run_harvest(game_with_a061(1, 6, false), true);
        assert_eq!(
            baked.public.players[0].supply.grain, declined.public.players[0].supply.grain,
            "no baking improvement, no conversion"
        );
        assert_eq!(
            baked.public.players[0].supply.food, declined.public.players[0].supply.food,
            "no baking improvement, no food granted"
        );
    }

    /// The declined plan resolves to nothing even with the improvement and
    /// the grain in stock (the optional printed 「換えられる」).
    #[test]
    fn a061_declined_changes_nothing() {
        let declined = run_harvest(game_with_a061(2, 6, true), false);
        assert_eq!(declined.public.players[0].supply.grain, 2);
        // 6 stored food covers the 4-food meals exactly, so the declined run
        // ends where it started plus nothing.
        assert_eq!(declined.public.players[0].supply.food, 2);
    }

    /// C108 居候: the owner skips the whole harvest (field, feeding and
    /// breeding phases), so the after-field-phase conversion has no window
    /// and the supplies stay untouched.
    #[test]
    fn a061_respects_the_c108_harvest_skip() {
        let mut game = game_with_a061(1, 6, true);
        game.public.players[0].c108_next_harvest_skip.arm();
        let baked = run_harvest(game, true);
        assert_eq!(baked.public.players[0].supply.grain, 1);
        assert_eq!(baked.public.players[0].supply.food, 6);
    }
}
