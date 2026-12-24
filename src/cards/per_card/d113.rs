// D113 食料商人 (Food Merchant) - per-card definition (Issue #3259).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Identity (ledger row `D113` and data/bga-card-specs/D113.json): occupation,
// no play cost, no prerequisite, 0 printed points, played_area destination,
// eligible in 2-, 3-, and 4-player games.
//
// Effect summary (ledger `card_text`, PlayAgricola card 9864 English body):
// during the harvest field phase, each grain harvested from a field lets the
// owner buy 1 vegetable for 3 food; grain that was the last grain on its field
// lets them buy that vegetable for 2 food instead. Both sentences are optional
// purchases, and the right repeats for each grain harvested from fields in
// every harvest. The spec JSON's `frequency: "once_per_game"` is a spec-side
// placeholder inaccuracy: its `steps` already carry `repeat_per` =
// `grain_harvested` and its `review.status` is `needs_resolution`.
//
// Definition & wiring:
// - `effects` carries the dormant `HarvestFieldOptionalExchange` marker (A118
//   family, also used by A059 and A061) with the regular rate (3 food -> 1
//   vegetable). The generic event-dispatch scan stays dormant for this
//   variant (`harvest_condition_holds` returns `false`), so it never opens a
//   spurious pending decision and never runs the fixed price alone.
// - Actual purchases are card-specific and plan-driven via
//   `FeedingPlan::d113_vegetables` in `src/harvest.rs` (field phase after the
//   fields and card fields yield, after C070's optional food conversion, and
//   before feeding). Grain harvested from a field counts grain taken off
//   farm grain field tiles and grain harvested from virtual card fields
//   (`Field` covers field tiles and field cards; `fields_with_last_crop` uses
//   the same split). It does not count E112 retained grain (taken from general
//   supply while the field token stays put), D126 stack tokens, or card
//   dispatch bonuses from supply. Last-grain slots are recorded from the
//   pre-decrement `remaining == 1` on field tiles and `removed_last_good` on
//   card-field harvest events. Payments and discount order run through the
//   existing card helper
//   `crate::post_action_purchase_ops::apply_d113_food_merchant_on_grain_harvest`
//   (discounted 2-food slots first, then 3-food slots; `Supply::pay` checks
//   food before deducting, so rejected buys take no partial payment).
//
// Status & registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (D113
// is not one of its exact-id exclusions), so D113 enters the default registry
// and the 2/3/4-player deal pools once without touching any `band_*.rs` file
// (no band file carried a D113 definition). The ledger CSV and the spec JSON
// stay untouched (`implementation_status` stays `not_started` and
// `review.status` stays `needs_resolution`), matching the A059/A061 per-card
// wave pattern required by `scripts/validate_bga_card_specs.py` and the
// protected-path constraint.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D113 食料商人 (Food Merchant).
///
/// Occupation, no cost, 0 printed points. The dormant
/// `HarvestFieldOptionalExchange` marker carries the standard 3 food -> 1
/// vegetable rate; the per-field-grain cap and 2-food last-grain pricing are
/// executed plan-driven in `src/harvest.rs` (`FeedingPlan::d113_vegetables`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D113".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFieldOptionalExchange {
            cost: Good::Food,
            cost_amount: 3,
            gain: Good::Vegetable,
            gain_amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::card_field::{register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec};
    use crate::card_pool::Eligibility;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        verified_band_a_cards, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Crop, Game, Good, Player, Tile};

    const CARD: &str = "D113";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D113.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D113.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d113_definition_matches_printed_identity_and_vocabulary() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "D113 costs nothing to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none(), "not a once-per-game card");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFieldOptionalExchange {
                cost,
                cost_amount,
                gain,
                gain_amount,
            }] => {
                assert_eq!(*cost, Good::Food, "paid from food in supply");
                assert_eq!(*cost_amount, 3, "regular price is 3 food per vegetable");
                assert_eq!(*gain, Good::Vegetable);
                assert_eq!(*gain_amount, 1, "1 vegetable per bought unit");
            }
            other => panic!("unexpected D113 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D113 spec JSON");
        assert_eq!(spec["card_id"], "D113");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "食料商人");
        assert_eq!(spec["identity"]["name_en"], "Food Merchant");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_field_phase");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["conditions"][0]["predicate"], "grain_harvested_at_least");
        assert_eq!(effect["conditions"][0]["params"]["n"], 1);
        let repeat = &effect["steps"][0]["params"]["options"][0];
        assert_eq!(repeat["repeat_per"], "grain_harvested");
        assert_eq!(repeat["steps"][0]["operation"], "spend_resource");
        assert_eq!(repeat["steps"][0]["params"]["good"], "food");
        assert_eq!(repeat["steps"][0]["params"]["amount"], 3);
        assert_eq!(repeat["steps"][1]["operation"], "gain_resource");
        assert_eq!(repeat["steps"][1]["params"]["good"], "vegetable");
        assert_eq!(repeat["steps"][1]["params"]["amount"], 1);

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D113 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(cases, spec_ids);
        let expected_ids = vec![
            "D113-buy-veg-per-grain",
            "D113-last-grain-discount",
            "D113-no-grain-harvested",
        ];
        assert_eq!(cases, expected_ids);
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn d113_is_auto_collected_and_registered_for_two_to_four_players() {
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
                .expect("D113 in per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );

        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D113 in default registry");
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(entry.to_card_definition(), card_definition());

        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D113 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    // ---------------- play path ----------------

    #[test]
    fn d113_plays_for_no_cost_and_stays_in_the_played_area() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("playing D113 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
    }

    // ---------------- field-phase helpers ----------------

    /// Two-player game on the real deal pool with D113 optionally in seat 0's
    /// played area. Seat 0's initial farm has no growing crops (only empty
    /// spaces and rooms), and each test plants exactly the tiles it checks.
    /// Starting food/grain/vegetable in supply are seeded explicitly so test
    /// deltas isolate field harvest and D113 purchases.
    fn setup(food: u32, owned: bool) -> Game {
        let config = Config {
            players: 2,
            seed: 113,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, card_set_for_game(2, true)).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.round = 4;
        for player in &mut game.public.players {
            player.supply.food = food;
            player.supply.grain = 0;
            player.supply.vegetable = 0;
        }
        if owned {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        game
    }

    fn plant(player_seat: &mut Player, index: usize, crop: Crop, remaining: u8) {
        player_seat.farm[index].tile = Tile::Field {
            crop: Some(crop),
            remaining,
        };
    }

    fn run_field_phase(mut game: Game, buys: &[u32]) -> Result<Game, String> {
        let mut plans = vec![FeedingPlan::default(); game.public.players.len()];
        for (seat, plan) in plans.iter_mut().enumerate() {
            plan.d113_vegetables = buys.get(seat).copied().unwrap_or(0);
        }
        game.harvest_fields_with_plan(&plans)?;
        Ok(game)
    }

    // ---------------- contract cases through the real field phase ----------------

    /// Contract case D113-buy-veg-per-grain driven by its JSON setup, action,
    /// and expected deltas: 3 grain harvested from non-emptying grain fields,
    /// buying 3 vegetables costs 3 x 3 = 9 food and yields 3 vegetables.
    #[test]
    fn d113_contract_buy_vegetable_per_grain_harvested() {
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D113 contract");
        let case = &contract["cases"][0];
        assert_eq!(case["id"], "D113-buy-veg-per-grain");
        let food = case["setup"]["food"].as_u64().unwrap() as u32;
        let grain_fields = case["setup"]["grain_harvested_this_phase"].as_u64().unwrap() as usize;
        let buy_count = case["action"]["buy_count"].as_u64().unwrap() as u32;
        assert_eq!(case["setup"]["vegetable"].as_u64().unwrap(), 0);

        let mut game = setup(food, true);
        let grain_spaces = [2usize, 3, 6];
        for &index in grain_spaces.iter().take(grain_fields) {
            // remaining 3: after harvesting 1 grain each field still has
            // 2 left, so none of these is a last-grain 2-food slot.
            plant(&mut game.public.players[0], index, Crop::Grain, 3);
        }

        let after = run_field_phase(game, &[buy_count]).expect("purchase succeeds");
        let supply = &after.public.players[0].supply;
        assert_eq!(
            i64::from(supply.get(Good::Food)) - i64::from(food),
            case["expected"]["food_delta"].as_i64().unwrap()
        );
        assert_eq!(
            i64::from(supply.get(Good::Vegetable)),
            case["expected"]["vegetable_delta"].as_i64().unwrap()
        );
        assert_eq!(supply.grain, 3);
    }

    /// Contract case D113-last-grain-discount driven by its JSON: a single
    /// grain harvested as the last grain on its field lets the owner buy
    /// 1 vegetable for 2 food (`food: 5` -> `food_delta: -2`).
    #[test]
    fn d113_contract_last_grain_discount() {
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D113 contract");
        let case = &contract["cases"][1];
        assert_eq!(case["id"], "D113-last-grain-discount");
        let food = case["setup"]["food"].as_u64().unwrap() as u32;
        let grain_fields = case["setup"]["grain_harvested_this_phase"].as_u64().unwrap() as usize;
        assert_eq!(case["setup"]["is_last_grain"], true);
        assert_eq!(grain_fields, 1);
        let buy_count = case["action"]["buy_count"].as_u64().unwrap() as u32;

        let mut game = setup(food, true);
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);

        let after = run_field_phase(game, &[buy_count]).expect("discounted purchase succeeds");
        let supply = &after.public.players[0].supply;
        assert_eq!(
            i64::from(supply.get(Good::Food)) - i64::from(food),
            case["expected"]["food_delta"].as_i64().unwrap()
        );
        assert_eq!(
            i64::from(supply.get(Good::Vegetable)),
            case["expected"]["vegetable_delta"].as_i64().unwrap()
        );
        assert_eq!(supply.grain, 1, "the harvested grain also enters supply");
        let expected_tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(after.public.players[0].farm[2].tile, expected_tile);
    }

    /// Contract case D113-no-grain-harvested driven by its JSON: harvesting
    /// no grain from fields (even when harvesting a vegetable from a
    /// vegetable field) grants no vegetable purchase and spends no food.
    #[test]
    fn d113_contract_no_grain_harvested() {
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D113 contract");
        let case = &contract["cases"][2];
        assert_eq!(case["id"], "D113-no-grain-harvested");
        let food = case["setup"]["food"].as_u64().unwrap() as u32;
        assert_eq!(case["setup"]["grain_harvested_this_phase"].as_u64(), Some(0));
        assert_eq!(case["expected"]["effect_not_triggered"], true);
        let buy_count = case["action"]
            .get("buy_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;

        let mut game = setup(food, true);
        plant(&mut game.public.players[0], 2, Crop::Vegetable, 2);

        let after = run_field_phase(game, &[buy_count]).expect("field phase completes");
        let supply = &after.public.players[0].supply;
        assert_eq!(
            i64::from(supply.get(Good::Food)) - i64::from(food),
            case["expected"]["food_delta"].as_i64().unwrap()
        );
        assert_eq!(case["expected"]["vegetable_delta"], 0);
        assert_eq!(supply.vegetable, 1, "only the harvested vegetable is held");
        assert_eq!(supply.grain, 0);

        let empty_game = setup(10, true);
        assert!(
            run_field_phase(empty_game, &[1]).is_err(),
            "cannot buy without harvesting grain from a field"
        );
    }

    // ---------------- pricing, optionality, and edge rules ----------------

    #[test]
    fn d113_discounted_last_grain_slots_apply_before_regular_slots() {
        let mut game = setup(12, true);
        // Two grain fields yield 1 grain each: field 2 is emptied (last grain,
        // 2 food), field 3 keeps 1 grain (regular grain, 3 food). Field 6 is
        // vegetable and yields 1 vegetable directly to supply.
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);
        plant(&mut game.public.players[0], 3, Crop::Grain, 2);
        plant(&mut game.public.players[0], 6, Crop::Vegetable, 3);

        let after = run_field_phase(game, &[2]).expect("buying 2 of 3 harvested grain succeeds");
        let supply = &after.public.players[0].supply;
        assert_eq!(supply.food, 7, "paid 2 food (discounted) + 3 food = 5");
        assert_eq!(supply.vegetable, 3, "2 bought + 1 harvested");
        assert_eq!(supply.grain, 2, "2 grain harvested from two grain fields");
        let expected_tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert_eq!(after.public.players[0].farm[3].tile, expected_tile);
    }

    #[test]
    fn d113_single_buy_uses_discount_first_and_declining_keeps_all_harvested() {
        let mut game = setup(10, true);
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);
        plant(&mut game.public.players[0], 3, Crop::Grain, 3);

        let declined = run_field_phase(game.clone(), &[0]).expect("decline succeeds");
        assert_eq!(declined.public.players[0].supply.food, 10);
        assert_eq!(declined.public.players[0].supply.vegetable, 0);
        assert_eq!(declined.public.players[0].supply.grain, 2);

        let one = run_field_phase(game, &[1]).expect("one buy succeeds");
        assert_eq!(one.public.players[0].supply.food, 8, "last-grain slot used first");
        assert_eq!(one.public.players[0].supply.vegetable, 1);
        assert_eq!(one.public.players[0].supply.grain, 2);
    }

    #[test]
    fn d113_non_last_grain_costs_three_food_even_with_vegetable_fields_last() {
        let mut game = setup(10, true);
        plant(&mut game.public.players[0], 2, Crop::Grain, 2);
        plant(&mut game.public.players[0], 3, Crop::Vegetable, 1);
        plant(&mut game.public.players[0], 6, Crop::Vegetable, 2);

        let after = run_field_phase(game, &[1]).expect("one regular buy succeeds");
        let supply = &after.public.players[0].supply;
        assert_eq!(supply.food, 7, "grain with 1 left is not last grain: pays 3 food");
        assert_eq!(supply.vegetable, 3, "1 bought plus 2 harvested vegetables");
        assert_eq!(supply.grain, 1);
    }

    #[test]
    fn d113_buying_more_than_field_grain_harvested_is_rejected() {
        let mut game = setup(20, true);
        // Only 1 grain is harvested from fields this phase (a grain field
        // with remaining 4 gives 1 grain during the field phase).
        plant(&mut game.public.players[0], 2, Crop::Grain, 4);

        let err = run_field_phase(game, &[2]).expect_err("cannot buy more than harvested grain");
        assert!(err.contains("D113"), "unexpected error text: {err}");
    }

    #[test]
    fn d113_insufficient_food_is_rejected_atomically() {
        // Regular price is 3 food for a grain field with remaining 2: food 2
        // cannot pay, so nothing is deducted and no vegetable appears.
        let mut game = setup(2, true);
        plant(&mut game.public.players[0], 2, Crop::Grain, 2);
        let err = run_field_phase(game, &[1]).expect_err("2 food cannot buy at the 3-food rate");
        assert!(err.contains("Food"), "unexpected error text: {err}");

        // The same 2 food CAN buy from a last-grain harvest (2-food slot).
        let mut last_game = setup(2, true);
        plant(&mut last_game.public.players[0], 2, Crop::Grain, 1);
        let bought = run_field_phase(last_game, &[1]).expect("2 food buys the discounted slot");
        assert_eq!(bought.public.players[0].supply.food, 0);
        assert_eq!(bought.public.players[0].supply.vegetable, 1);
    }

    #[test]
    fn d113_plan_without_played_d113_is_rejected() {
        let mut game = setup(10, false);
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);
        assert!(run_field_phase(game, &[1]).is_err());
    }

    #[test]
    fn d113_declined_by_default_plan() {
        let mut game = setup(10, true);
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);
        plant(&mut game.public.players[0], 3, Crop::Grain, 2);
        assert_eq!(FeedingPlan::default().d113_vegetables, 0);

        let after = run_field_phase(game, &[0]).expect("field harvest with default plan succeeds");
        let supply = &after.public.players[0].supply;
        assert_eq!(supply.food, 10);
        assert_eq!(supply.vegetable, 0);
        assert_eq!(supply.grain, 2);
    }

    #[test]
    fn d113_e112_retained_grain_from_supply_does_not_count() {
        let mut game = setup(10, true);
        game.public.players[0].played_cards.push("E112".to_owned());
        // Cell 2 is retained by E112: token stays on the field and 1 grain
        // comes from general supply. Cell 3 is harvested normally (3 -> 2).
        plant(&mut game.public.players[0], 2, Crop::Grain, 1);
        plant(&mut game.public.players[0], 3, Crop::Grain, 3);

        let mut one_buy = vec![FeedingPlan::default(); game.public.players.len()];
        one_buy[0].e112_leave_crop_fields = vec![2];
        one_buy[0].d113_vegetables = 1;
        let mut bought = game.clone();
        bought
            .harvest_fields_with_plan(&one_buy)
            .expect("1 field grain harvested, so 1 buy is allowed");
        assert_eq!(bought.public.players[0].supply.grain, 2, "1 field + 1 supply");
        assert_eq!(bought.public.players[0].supply.food, 7, "3 food price");
        assert_eq!(bought.public.players[0].supply.vegetable, 1);
        let retained_tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert_eq!(bought.public.players[0].farm[2].tile, retained_tile);

        // Asking for 2 vegetables would require counting the E112 supply
        // grain, which is not harvested from a field: must be rejected.
        let mut two_buy = vec![FeedingPlan::default(); game.public.players.len()];
        two_buy[0].e112_leave_crop_fields = vec![2];
        two_buy[0].d113_vegetables = 2;
        assert!(game.harvest_fields_with_plan(&two_buy).is_err());
    }

    #[test]
    fn d113_grain_from_card_field_counts_with_last_grain_discount() {
        let mut game = setup(10, true);
        {
            let p = &mut game.public.players[0];
            register_card_field(p, CardFieldSpec::standard("E072"))
                .expect("register virtual card field");
            p.card_fields[0].slots[0] = Some(CardFieldPlanting {
                crop: CardFieldCrop::Grain,
                remaining: 1,
            });
        }

        let after = run_field_phase(game, &[1]).expect("card-field grain enables one buy");
        let supply = &after.public.players[0].supply;
        assert_eq!(supply.grain, 1, "grain harvested from the card field");
        assert_eq!(supply.food, 8, "card field emptied of its grain -> 2 food");
        assert_eq!(supply.vegetable, 1);
        assert!(after.public.players[0].card_fields[0].slots[0].is_none());
    }

    // ---------------- repetition across harvests and serde ----------------

    fn run_full_harvest(mut game: Game, round: u8, buy_count: u32) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); game.public.players.len()];
        feeding[0].d113_vegetables = buy_count;
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.harvest(&feeding, &breeding)
            .expect("the full harvest must complete");
        game
    }

    #[test]
    fn d113_runs_in_each_harvest_field_phase_not_once_per_game() {
        for round in [4, 7] {
            let mut base = setup(20, true);
            // remaining 3 -> yields 1 grain and still holds 2 (not a last
            // grain, so price is 3 food per harvest).
            plant(&mut base.public.players[0], 2, Crop::Grain, 3);
            let declined = run_full_harvest(base.clone(), round, 0);
            let accepted = run_full_harvest(base, round, 1);

            let before = &declined.public.players[0].supply;
            let after = &accepted.public.players[0].supply;
            assert_eq!(before.food - after.food, 3);
            assert_eq!(i64::from(after.vegetable) - i64::from(before.vegetable), 1);
        }
    }

    #[test]
    fn d113_plan_defaults_to_zero_and_omits_zero_from_save_json() {
        let default_json = serde_json::to_value(FeedingPlan::default()).expect("serialize default");
        assert!(
            default_json.get("d113_vegetables").is_none(),
            "0 must stay out of saved plans for byte-identical pending decisions"
        );
        let restored: FeedingPlan = serde_json::from_value(default_json).expect("deserialize");
        assert_eq!(restored.d113_vegetables, 0);
        assert_eq!(restored, FeedingPlan::default());

        let mut chosen = FeedingPlan::default();
        chosen.d113_vegetables = 4;
        let chosen_value = serde_json::to_value(&chosen).expect("serialize chosen");
        assert_eq!(chosen_value["d113_vegetables"], 4);
        let chosen_restored: FeedingPlan =
            serde_json::from_value(chosen_value).expect("deserialize chosen");
        assert_eq!(chosen_restored.d113_vegetables, 4);
        assert_eq!(chosen_restored, chosen);
    }
}
