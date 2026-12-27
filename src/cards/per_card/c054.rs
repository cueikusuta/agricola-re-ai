// C054 露店 (Market Stall) - per-card definition (Issue #3439).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed identity (ledger row C054 in data/bga-card-base-ledger.csv):
// minor improvement, 0 printed points, printed cost is returning one
// stable from your supply, no printed prerequisite, printed at 2/3/4
// players, played-area destination.
//
// Printed effect (ledger `card_text`, cross-checked against the BGA wiki
// card page https://agricola.cloudfree.jp/?p=3035 recorded in
// data/bga-card-specs/C054.json): after the field phase of each harvest,
// you may exchange 1 grain and 1 fence (both from your own supply) for
// 5 food.
//
// Mechanism: the existing CardEffect::SpendResource vocabulary with
// SpendResourceTrigger::HarvestFieldPhase (after the fields yield, before
// feeding), executed plan-driven by
// `harvest::execute_harvest_spend_resources` from `run_harvest_from_stage`
// (the C110/D133/D155 shape). The single option costs 1 grain (supply)
// plus 1 unbuilt fence piece paid through the shared `fences_paid`
// ledger (`SpendResourceOption::fence_cost`, the same ledger A034
// fences paid to cards use), and grants 5 food. The whole price is
// checked before anything is paid, so an owner short on grain or fence
// materials resolves to nothing; `FeedingPlan::spend_choices["C054"]`
// carries at most one option index per harvest, which is exactly the
// printed once-per-harvest exchange. The food arrives in the feeding
// window, so it can pay that harvest's meals.
//
// Play cost: the printed return of one stable from your supply is the
// new `PlayCostAtom::ReturnSupplyStable` item, paid through
// `Player::remove_stables_from_stock` (the D-4 stock ledger in
// docs/vocab-design/fence-stable-livestock-six-cards.md). It is distinct
// from `PlayCostAtom::ReturnStable`, which returns a built farm stable.
//
// Spec: data/bga-card-specs/C054.json, contract:
// data/bga-card-tests/C054.json (cases C054-normal / C054-declined /
// C054-not-enough). The spec records the exact field-phase trigger
// (`after_field_phase`) and the fence payment as a fence cost; the ledger
// status is synchronized to `tested`.
//
// Registered through build.rs's per-card collector:
// `verified_band_c_cards()` chains `all_per_card_definitions()` through
// its `starts_with('C')` filter, while no band file defines C054, so
// the card joins the default registry exactly once.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PlayCostAtom, PlayCostExpr,
    PostPlayDestination, ResourceAmount, SpendResourceOption,
    SpendResourceTrigger,
};
use crate::model::Good;

/// Returns the CardDefinition for C054 露店 (Market Stall).
///
/// Minor improvement, 0 printed points, printed cost of returning one
/// stable from your supply, played-area destination. One optional
/// `SpendResource` effect in the harvest field-phase-end window exchanges
/// 1 grain + 1 unbuilt fence for 5 food.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C054".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::PlayCost {
                expr: PlayCostExpr::Item {
                    item: PlayCostAtom::ReturnSupplyStable { amount: 1 },
                },
            },
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::HarvestFieldPhase,
                options: vec![SpendResourceOption {
                    costs: vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    gain_goods: vec![(Good::Food, ResourceAmount::Fixed(5))],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 0,
                    fence_cost: 1,
                }],
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        expand_play_cost_expr, CardDefinition, CardEffect, CardKind, CardSet,
        PlayCostAtom, PlayCostExpr, PostPlayDestination, ResourceAmount,
        SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Player};

    const CARD: &str = "C054";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C054.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C054.json"
    ));
    // `FeedingPlan::spend_choices` option index of the printed exchange.
    const CHOICE_EXCHANGE: usize = 0;

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c054_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "the printed cost is the stable return");
        assert_eq!(definition.points, 0, "the card prints 0 points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match &definition.effects[..] {
            [CardEffect::PlayCost { expr }, CardEffect::SpendResource {
                trigger,
                options,
                optional,
            }] => {
                assert_eq!(
                    *expr,
                    PlayCostExpr::Item {
                        item: PlayCostAtom::ReturnSupplyStable { amount: 1 },
                    },
                    "the printed cost returns one stable from your supply"
                );
                assert_eq!(
                    *trigger,
                    SpendResourceTrigger::HarvestFieldPhase,
                    "the printed window is the end of each harvest's field phase"
                );
                assert!(*optional, "the printed exchange is an owner choice");
                assert_eq!(options.len(), 1, "the printed exchange is a single pair");
                let exchange = &options[CHOICE_EXCHANGE];
                assert_eq!(
                    exchange.costs,
                    vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    "the exchange pays exactly 1 grain from supply"
                );
                assert_eq!(
                    exchange.fence_cost, 1,
                    "the exchange pays exactly 1 fence from supply"
                );
                assert_eq!(
                    exchange.gain_goods,
                    vec![(Good::Food, ResourceAmount::Fixed(5))],
                    "the exchange grants exactly 5 food"
                );
                assert_eq!(exchange.gain_points, 0);
                assert!(exchange.gain_animal.is_none());
                assert!(exchange.gain_animals.is_empty());
            }
            other => panic!("unexpected C054 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C054 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_en"], "Market Stall");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["play"]["cost_expr"]["item"]["kind"], "return_stable"
        );
        assert_eq!(spec["play"]["cost_expr"]["item"]["amount"], 1);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({ "2": "yes", "3": "yes", "4": "yes" }),
            "the ledger prints the card for 2/3/4 players"
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "after_field_phase");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["give"][1]["good"],
            "fence"
        );
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );
        assert_eq!(spec["effects"][0]["optional"], serde_json::json!(true));
        assert_eq!(spec["effects"][0]["frequency"], "every_harvest");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C054 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec!["C054-normal", "C054-declined", "C054-not-enough"],
            "all three printed contract cases must stay"
        );
        // C054-normal: use_card pays the grain and grants 5 food; the
        // contract's fence component is charged through the fence ledger.
        assert_eq!(tests["cases"][0]["action"]["use_card"], serde_json::json!(true));
        assert_eq!(tests["cases"][0]["expected"]["grain_delta"], -1);
        assert_eq!(tests["cases"][0]["expected"]["food_delta"], 5);
        // C054-declined: no paid grain, no granted food.
        assert_eq!(tests["cases"][1]["action"]["use_card"], serde_json::json!(false));
        assert_eq!(tests["cases"][1]["expected"]["food_delta"], 0);
        // C054-not-enough: zero grain with no choice resolves to nothing.
        assert_eq!(tests["cases"][2]["setup"]["grain"], 0);
        assert_eq!(tests["cases"][2]["expected"]["food_delta"], 0);
    }

    #[test]
    fn c054_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_c_cards() chains
        // through its starts_with('C') filter; no band file defines C054.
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
                .expect("C054 in the per-card collector"),
            card_definition()
        );
        use crate::card_pool::Eligibility;
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("C054 in the default registry");
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "the ledger prints C054 at {players} players"
            );
        }
    }

    #[test]
    fn c054_play_cost_expands_to_one_supply_stable() {
        let expr = PlayCostExpr::Item {
            item: PlayCostAtom::ReturnSupplyStable { amount: 1 },
        };
        let options = expand_play_cost_expr(&expr, 1);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].return_supply_stables, 1);
        assert_eq!(options[0].return_stables, 0, "no built stable is returned");
        assert!(options[0].goods.is_empty());
        assert!(options[0].animals.is_empty());
    }

    #[test]
    fn c054_plays_for_one_supply_stable_and_stays_in_the_played_area() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(
            can_play(&set, &definition, &player, 1, 0),
            "a fresh personal supply holds unbuilt stables to return"
        );

        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("playing C054 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
        assert_eq!(
            player.stables_removed_from_stock, 1,
            "the printed cost removes one stable from the personal supply"
        );
        assert_eq!(
            player.stables_remaining_in_stock(),
            3,
            "three unbuilt stables remain in the personal supply"
        );
        assert_eq!(
            player.fences_paid, 0,
            "the play cost never touches fence materials"
        );
    }

    #[test]
    fn c054_cannot_play_without_a_supply_stable() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        player.remove_stables_from_stock(4).expect("drain the stock ledger");
        assert_eq!(player.stables_remaining_in_stock(), 0);
        assert!(
            !can_play(&set, &definition, &player, 1, 0),
            "the printed supply-stable return cannot be paid"
        );
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player round-4 game. C054 moves into seat 0's played area when
    /// `owned`, and `grain`/`food` seed seat 0's stock. The opponent keeps
    /// enough food to feed their own family, so each run differs only in
    /// seat 0's printed choice and stock fences.
    fn setup(grain: u32, food: u32, owned: bool, fences_paid: u32) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3439,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("2p C054 game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        game.public.players[0].supply.grain = grain;
        game.public.players[0].supply.food = food;
        if fences_paid > 0 {
            game.public.players[0]
                .pay_fence_materials(fences_paid)
                .expect("seed the fences_paid ledger");
        }
        game.public.players[1].supply.food = 6;
        game.public.round = 4;
        game
    }

    /// Runs the prepared round-4 harvest for both seats with `choice` as
    /// seat 0's option index; `None` is the declining plan and leaves every
    /// other plan field at its default.
    fn run_harvest(mut game: Game, choice: Option<usize>) -> Game {
        let mut feeding = vec![FeedingPlan::default(); 2];
        if let Some(index) = choice {
            feeding[0].spend_choices.insert(CARD.to_owned(), index);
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

    /// Contract case C054-normal: the affordable selection pays exactly
    /// 1 grain and 1 unbuilt fence from the owner's stock and grants 5
    /// food on top of the identical meal payment.
    #[test]
    fn c054_choosing_the_exchange_pays_grain_and_fence_for_five_food() {
        let declined = run_harvest(setup(2, 6, true, 0), None);
        let exchanged = run_harvest(setup(2, 6, true, 0), Some(CHOICE_EXCHANGE));
        let before = &declined.public.players[0];
        let after = &exchanged.public.players[0];
        assert_eq!(before.supply.grain, 2, "the declined run keeps its grain");
        assert_eq!(before.supply.food, 2, "2 adults eat 4 of the 6 stored");
        assert_eq!(before.fences_paid, 0, "the declined run keeps its fences");
        assert_eq!(
            after.supply.grain,
            before.supply.grain - 1,
            "exactly 1 grain is paid from the stock"
        );
        assert_eq!(
            after.supply.food,
            before.supply.food + 5,
            "the exchange grants exactly 5 food"
        );
        assert_eq!(
            after.fences_paid,
            before.fences_paid + 1,
            "exactly 1 fence is paid from the stock ledger"
        );
        assert_eq!(
            after.fence_materials_remaining(),
            before.fence_materials_remaining() - 1,
            "one fewer fence material remains in the personal supply"
        );
        assert_eq!(after.bonus_points, before.bonus_points);
    }

    /// Contract case C054-declined: the effect is optional, so a plan
    /// without a `spend_choices` entry keeps the grain, the fences and the
    /// food, and matches the cardless twin.
    #[test]
    fn c054_declined_keeps_grain_fences_and_food() {
        let declined = run_harvest(setup(2, 6, true, 0), None);
        let twin = run_harvest(setup(2, 6, false, 0), None);
        let me = &declined.public.players[0];
        let other = &twin.public.players[0];
        assert_eq!(me.supply.grain, 2, "no grain is paid without the choice");
        assert_eq!(me.supply.food, other.supply.food, "the meals are the only cost");
        assert_eq!(me.fences_paid, other.fences_paid);
        assert_eq!(me.fence_materials_remaining(), other.fence_materials_remaining());
    }

    /// Contract case C054-not-enough: without the grain the chosen option
    /// resolves to nothing instead of granting a partial payoff, so no
    /// fence is consumed either.
    #[test]
    fn c054_without_grain_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 6, true, 0), None);
        let exchanged = run_harvest(setup(0, 6, true, 0), Some(CHOICE_EXCHANGE));
        let before = &declined.public.players[0];
        let after = &exchanged.public.players[0];
        assert_eq!(after.supply.grain, 0);
        assert_eq!(
            after.supply.food,
            before.supply.food,
            "no food without the grain payment"
        );
        assert_eq!(
            after.fences_paid,
            before.fences_paid,
            "no fence is paid without the grain payment"
        );
    }

    /// Atomicity on the other half of the price: with all 15 fence
    /// materials already committed the exchange declines as a whole, so
    /// the grain stays in stock and no food is granted.
    #[test]
    fn c054_without_a_stock_fence_resolves_to_nothing() {
        let declined = run_harvest(setup(2, 6, true, 15), None);
        let exchanged = run_harvest(setup(2, 6, true, 15), Some(CHOICE_EXCHANGE));
        let before = &declined.public.players[0];
        let after = &exchanged.public.players[0];
        assert_eq!(before.fence_materials_remaining(), 0);
        assert_eq!(
            after.supply.grain,
            before.supply.grain,
            "the grain is not paid without the fence payment"
        );
        assert_eq!(after.supply.food, before.supply.food);
        assert_eq!(after.fences_paid, before.fences_paid);
    }

    /// The printed unit is one exchange per harvest: a second grain and
    /// fence in stock are never converted by the same harvest.
    #[test]
    fn c054_exchanges_at_most_once_per_harvest() {
        let declined = run_harvest(setup(3, 6, true, 0), None);
        let exchanged = run_harvest(setup(3, 6, true, 0), Some(CHOICE_EXCHANGE));
        let before = &declined.public.players[0];
        let after = &exchanged.public.players[0];
        assert_eq!(
            after.supply.grain,
            before.supply.grain - 1,
            "only one grain may be spent per harvest"
        );
        assert_eq!(
            after.fences_paid,
            before.fences_paid + 1,
            "only one fence may be spent per harvest"
        );
        assert_eq!(
            after.supply.food,
            before.supply.food + 5,
            "the second grain and fence stay unconverted"
        );
    }

    /// Without the played card the same plan entry resolves to nothing:
    /// the exchange is a card effect, not a free-standing plan option.
    #[test]
    fn c054_choice_without_the_printed_card_resolves_to_nothing() {
        let declined = run_harvest(setup(2, 6, false, 0), None);
        let unowned = run_harvest(setup(2, 6, false, 0), Some(CHOICE_EXCHANGE));
        let before = &declined.public.players[0];
        let after = &unowned.public.players[0];
        assert_eq!(after.supply.grain, before.supply.grain);
        assert_eq!(after.supply.food, before.supply.food);
        assert_eq!(after.fences_paid, before.fences_paid);
    }

    /// C108 露店: the owner skips the whole harvest (field, feeding and
    /// breeding phases), so the field-phase window never opens for them.
    #[test]
    fn c054_respects_the_c108_harvest_skip() {
        let mut game = setup(2, 6, true, 0);
        game.public.players[0].c108_next_harvest_skip.arm();
        let exchanged = run_harvest(game, Some(CHOICE_EXCHANGE));
        assert_eq!(exchanged.public.players[0].supply.grain, 2);
        assert_eq!(exchanged.public.players[0].supply.food, 6);
        assert_eq!(exchanged.public.players[0].fences_paid, 0);
    }

    /// The definition carries only the printed play-cost return and the
    /// printed exchange: no prerequisite gates the 2/3/4-player print.
    #[test]
    fn c054_definition_carries_only_the_printed_cost_and_exchange() {
        let definition: CardDefinition = card_definition();
        assert_eq!(definition.effects.len(), 2);
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "2/3/4 players are all printed eligible, so no prerequisite gates it"
        );
        assert!(definition.cost.is_empty());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }
}
