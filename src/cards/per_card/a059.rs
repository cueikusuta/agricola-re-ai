// A059 じゃがいも畝立て機 (Potato Ridger) - per-card definition (wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A059 じゃがいも畝立て機 (Potato Ridger).
///
/// Minor improvement, cost 1 wood, 0 printed points (ledger
/// `data/bga-card-base-ledger.csv` row A059; printed body:
/// 「野菜1以上を収穫するたびに、その後あなたのストックに野菜3以上あれば、
/// 野菜1だけを食料6に換えられる。野菜4以上あれば必ず換えなければ
/// ならない。」). Each harvest that grants the owner at least one vegetable
/// evaluates the shared #591 harvest-conversion foundation right after the
/// field phase, on the post-field stock:
/// - stock below 3 vegetables: nothing happens,
/// - exactly 3: the owner MAY exchange exactly 1 vegetable for 6 food
///   (spec `decision_owner: owner`; decided through the pre-harvest
///   `FeedingPlan::a059_exchange` opt-in, like every A062/C055/C059/A118
///   plan-driven harvest exchange),
/// - 4 or more: the owner MUST exchange (the engine applies it without a
///   flag, like every mandatory printed conversion).
///
/// The definition carries the dormant `HarvestFieldOptionalExchange`
/// vocabulary marker (A118 樹木庭師 family; the event-dispatch scan stays
/// dormant for it, `harvest_condition_holds` returns `false`) with the
/// printed amounts 1 vegetable -> 6 food, so the definition stays the
/// vocabulary-level source of truth while the engine executes the rule
/// through `crate::harvest::apply_a059_potato_ridger_after_fields` and the
/// decided `evaluate_a059_potato_ridger` foundation
/// (`src/harvest_conversion_ops.rs`). The engine keeps the C106 じゃがいも
/// 収穫者 / B132 地主 `vegetable_yield` pre-removal count as the single
/// source of truth for "harvested at least one vegetable this field phase".
///
/// Spec: data/bga-card-specs/A059.json, test contract:
/// data/bga-card-tests/A059.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A059".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::HarvestFieldOptionalExchange {
            cost: Good::Vegetable,
            cost_amount: 1,
            gain: Good::Food,
            gain_amount: 6,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        card_set_for_game, verified_basic_card_set, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::harvest::{apply_a059_potato_ridger_after_fields, FeedingPlan};
    use crate::harvest_conversion_ops::PotatoRidgerDecision;
    use crate::model::{Config, Crop, Game, Good, Player, Tile};

    const CARD: &str = "A059";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A059.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A059.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a059_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A059");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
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
                assert_eq!(*cost, Good::Vegetable, "the exchange gives 1 vegetable");
                assert_eq!(*cost_amount, 1, "exactly 1 vegetable (野菜1だけ)");
                assert_eq!(*gain, Good::Food);
                assert_eq!(*gain_amount, 6);
            }
            other => panic!("unexpected A059 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A059 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        // Optional branch: stock >= 3, give 1 vegetable, receive 6 food.
        let optional = &spec["effects"][0];
        assert_eq!(optional["trigger"], "after_harvest_vegetable_gain");
        assert_eq!(optional["conditions"][0]["predicate"], "resource_at_least");
        assert_eq!(optional["conditions"][0]["params"]["good"], "vegetable");
        assert_eq!(optional["conditions"][0]["params"]["n"], 3);
        assert_eq!(optional["steps"][0]["operation"], "exchange");
        assert_eq!(
            optional["steps"][0]["params"]["give"][0]["good"],
            "vegetable"
        );
        assert_eq!(optional["steps"][0]["params"]["give"][0]["amount"], 1);
        assert_eq!(optional["steps"][0]["params"]["receive"][0]["good"], "food");
        assert_eq!(optional["steps"][0]["params"]["receive"][0]["amount"], 6);
        assert_eq!(optional["optional"], true);
        assert_eq!(optional["decision_owner"], "owner");
        // Mandatory branch: stock >= 4, the engine decides (no choice).
        let mandatory = &spec["effects"][1];
        assert_eq!(mandatory["conditions"][0]["params"]["n"], 4);
        assert_eq!(mandatory["optional"], false);
        assert_eq!(mandatory["decision_owner"], "none");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A059 contract");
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
        for required in ["A059-optional", "A059-mandatory", "A059-not-triggered"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a059_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A059 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A059 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        }
    }

    // ---------------- foundation-level contract edges ----------------

    /// A player holding the ridger with `vegetables` in stock.
    fn owner(vegetables: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.supply.set(Good::Vegetable, vegetables);
        player
    }

    fn plan(opt_in: bool) -> FeedingPlan {
        FeedingPlan {
            a059_exchange: opt_in,
            ..Default::default()
        }
    }

    fn run(players: &mut [Player], harvested: &[u32], plans: &[FeedingPlan]) -> Result<(), String> {
        apply_a059_potato_ridger_after_fields(players, harvested, plans, &[card_definition()])
    }

    // Contract A059-optional: stock 3 after the field phase, the owner opts
    // in -> exactly 1 vegetable becomes 6 food.
    #[test]
    fn a059_optional_contract_exchanges_when_the_owner_opts_in() {
        let mut players = [owner(3)];
        let plans = [plan(true)];
        run(&mut players, &[1], &plans).expect("the exchange must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 2);
        assert_eq!(players[0].supply.get(Good::Food), 6);
    }

    // Without the plan opt-in the optional exchange never fires.
    #[test]
    fn a059_optional_contract_declines_by_default() {
        let mut players = [owner(3)];
        let plans = [plan(false)];
        run(&mut players, &[1], &plans).expect("the step must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 3);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    // Contract A059-mandatory: stock 4 after the field phase — the exchange
    // runs even though the plan (and any decline) says no.
    #[test]
    fn a059_mandatory_contract_applies_even_when_the_plan_declines() {
        let mut players = [owner(4)];
        let plans = [plan(false)];
        run(&mut players, &[1], &plans).expect("the exchange must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 3);
        assert_eq!(players[0].supply.get(Good::Food), 6);
    }

    // Contract A059-not-triggered: stock 2 after the field phase is below the
    // printed 3-vegetable threshold even with the opt-in set.
    #[test]
    fn a059_not_triggered_contract_below_three_vegetables() {
        let mut players = [owner(2)];
        let plans = [plan(true)];
        run(&mut players, &[1], &plans).expect("the step must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 2);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    // 「野菜1以上を収穫するたびに」: without a vegetable harvest the stock
    // threshold alone never triggers the exchange.
    #[test]
    fn a059_not_triggered_without_a_vegetable_harvest() {
        let mut players = [owner(4)];
        let plans = [plan(true)];
        run(&mut players, &[0], &plans).expect("the step must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 4);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    // Only the owner converts; another player's stock never moves.
    #[test]
    fn a059_ignores_players_without_the_card() {
        let mut other = Player::new(1, 0);
        other.supply.set(Good::Vegetable, 4);
        let mut players = [owner(4), other];
        let plans = [plan(true), plan(true)];
        run(&mut players, &[1, 1], &plans).expect("the step must run");
        assert_eq!(players[1].supply.get(Good::Vegetable), 4);
        assert_eq!(players[1].supply.get(Good::Food), 0);
        assert_eq!(players[0].supply.get(Good::Food), 6);
    }

    // C108 居候 skips the whole harvest: no field phase, no trigger window.
    #[test]
    fn a059_skips_the_c108_skipped_harvest() {
        let mut player = owner(4);
        player.c108_next_harvest_skip.armed = true;
        let mut players = [player];
        let plans = [plan(true)];
        run(&mut players, &[1], &plans).expect("the step must run");
        assert_eq!(players[0].supply.get(Good::Vegetable), 4);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    // The decided foundation keeps its printed shape: optional at exactly 3,
    // mandatory from 4.
    #[test]
    fn a059_foundation_decisions_stay_optional_at_three_mandatory_from_four() {
        assert_eq!(
            crate::harvest_conversion_ops::evaluate_a059_potato_ridger(0, 5),
            PotatoRidgerDecision::NotEligible
        );
        assert_eq!(
            crate::harvest_conversion_ops::evaluate_a059_potato_ridger(1, 3),
            PotatoRidgerDecision::Optional {
                pay_vegetable: 1,
                gain_food: 6
            }
        );
        assert_eq!(
            crate::harvest_conversion_ops::evaluate_a059_potato_ridger(2, 4),
            PotatoRidgerDecision::Mandatory {
                pay_vegetable: 1,
                gain_food: 6
            }
        );
    }

    // ---------------- real-engine behaviour ----------------

    /// Two-player game with the ridger in front of seat 0, one standing
    /// vegetable field, and enough food to pay the whole feeding phase in
    /// food (2 family members -> 4 food) so deltas stay readable.
    fn game_with_a059(vegetable_stock: u32, standing_field: bool) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 59,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        if standing_field {
            game.public.players[0].farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        game.public.players[0]
            .supply
            .set(Good::Vegetable, vegetable_stock);
        game.public.players[0].supply.set(Good::Food, 20);
        game.public.players[1].supply.set(Good::Food, 20);
        game.public.round = 4;
        game
    }

    fn run_harvest(game: &mut Game, opt_in: bool) {
        let plans = vec![plan(opt_in), plan(false)];
        let breeding = (0..2)
            .map(|seat| BreedingPlan::simple(&game.public.players[seat]))
            .collect::<Vec<_>>();
        game.harvest(&plans, &breeding)
            .expect("the harvest must run to completion");
    }

    // Mandatory branch through the real harvest step: the field phase grants
    // the printed vegetable (stock 3 -> 4), the engine exchanges exactly 1
    // vegetable for 6 food, then the family eats 4 food.
    #[test]
    fn a059_mandatory_exchange_fires_in_a_real_harvest() {
        let mut game = game_with_a059(3, true);
        run_harvest(&mut game, false);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Vegetable), 3, "4 - 1 exchanged");
        assert_eq!(owner.supply.get(Good::Food), 22, "20 + 6 - 4 feeding");
    }

    // Optional branch: stock lands on exactly 3, the default plan declines,
    // and the opt-in exchanges.
    #[test]
    fn a059_optional_exchange_needs_the_plan_opt_in_in_a_real_harvest() {
        let mut declined = game_with_a059(2, true);
        run_harvest(&mut declined, false);
        let owner = &declined.public.players[0];
        assert_eq!(owner.supply.get(Good::Vegetable), 3, "no exchange at 3");
        assert_eq!(owner.supply.get(Good::Food), 16, "20 - 4 feeding only");

        let mut opted_in = game_with_a059(2, true);
        run_harvest(&mut opted_in, true);
        let owner = &opted_in.public.players[0];
        assert_eq!(owner.supply.get(Good::Vegetable), 2, "3 - 1 exchanged");
        assert_eq!(owner.supply.get(Good::Food), 22, "20 + 6 - 4 feeding");
    }

    // 「野菜1以上を収穫するたびに」: a harvest with no vegetable yield keeps
    // even a 4-vegetable stock untouched through the real harvest step.
    #[test]
    fn a059_real_harvest_without_a_vegetable_yield_never_exchanges() {
        let mut game = game_with_a059(4, false);
        run_harvest(&mut game, true);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Vegetable), 4);
        assert_eq!(owner.supply.get(Good::Food), 16, "20 - 4 feeding only");
    }
}
