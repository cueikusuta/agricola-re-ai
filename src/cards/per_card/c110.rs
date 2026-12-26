// C110 自家醸造師 (Home Brewer) - per-card definition (Issue #3363).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row C110
// `card_text`): 「収穫の畑フェイズの後に、小麦ちょうど1を食料3かボーナス1点に
// 変換してもよい。」 ("After the field phase of each harvest, you may convert
// exactly 1 grain into 3 food or 1 bonus point" - the same reading the
// Unofficial Compendium v4.1 (p.34, C110) and the BGA card wiki (?p=2979)
// record, both cited by data/bga-card-specs/C110.json and by
// docs/rule-decisions.md 2026-12-13 "C帯 needs_resolution バッチ C1-5").
//
// Identity (ledger row + spec JSON): occupation, no play cost, no printed
// prerequisite (`play.prerequisites` is `[]`), 0 printed points,
// `post_play = played_area`, printed at 2/3/4 players (ledger and spec
// `bga.eligibility` all "yes", so the definition carries no
// `MinimumPlayers` prerequisite).
//
// Effect: exactly one printed conversion, optional, at most once per
// harvest, with a two-way payoff - 3 food OR 1 bonus point for exactly
// 1 grain taken from the owner's supply. The food arrives in the harvest's
// feeding window (`src/harvest.rs` runs the field-phase exchange pass right
// after `harvest_fields_with_plan` and before the feeding-phase exchanges),
// so it can pay that harvest's meals; the grain just harvested from the
// fields is already in the supply at that point
// (`harvest_fields_for_plans` gains the harvested crops), which is why the
// printed 「畑フェイズの後」 timing matters.
//
// Mechanism: the existing `CardEffect::SpendResource` vocabulary with
// `SpendResourceTrigger::HarvestFieldPhase`, executed plan-driven by
// `harvest::execute_harvest_spend_resources` from `run_harvest_from_stage`
// (the D133/D155/C041 shape). No new `CardEffect` variant, no new trigger
// and no dispatcher change: harvest triggers stay dormant in the generic
// event scans (`effect_condition_holds` returns false for them), so the
// exchange can never fire twice. `FeedingPlan::spend_choices` carries at
// most ONE option index per card per harvest ("C110" -> 0 = 3 food,
// 1 = 1 bonus point; an omitted entry declines), which is exactly the
// printed 「ちょうど1」 once-per-harvest cap, and
// `card_events::apply_resolved_spend_option` checks the whole price before
// paying anything, so an owner without the grain resolves to nothing
// (never a partial payment). The bonus point lands on `bonus_points`, the
// same earned-points ledger the sibling harvest exchanges (D133, E153,
// A062) report through, so `card_points` keeps equaling printed points.
//
// Why not the spec's `harvest_feeding` approximation or the V01
// `after_field_phase` draft trigger: the live engine already has the exact
// printed window as `SpendResourceTrigger::HarvestFieldPhase` (after the
// fields yield, before feeding), so the exchange needs neither the
// approximation nor the unregistered V01 trigger. The spec JSON keeps its
// `needs_resolution` note and both the ledger and the spec keep
// `implementation_status: not_started`; they must agree
// (`scripts/validate_bga_card_specs.py`), so the status flip stays with the
// batch step that owns the ledger CSV (the A061/D133/D155 precedent).
//
// Spec: data/bga-card-specs/C110.json, contract: data/bga-card-tests/C110.json
// (cases C110-normal / C110-edge / C110-declined /
// C110-harvested-grain-usable-for-feeding).
//
// Registered through build.rs's per-card collector: `verified_band_c_cards()`
// chains `all_per_card_definitions()` through its `starts_with('C')` filter,
// so C110 joins the default registry and the 2/3/4-player deal pools without
// touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination, ResourceAmount, SpendResourceOption,
    SpendResourceTrigger,
};
use crate::model::Good;

/// Returns the CardDefinition for C110 自家醸造師 (Home Brewer).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played-area
/// destination. One optional `SpendResource` effect in the harvest
/// field-phase-end window offers the printed two-way conversion of exactly
/// 1 grain: option 0 grants 3 food, option 1 grants 1 bonus point.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C110".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestFieldPhase,
            options: vec![
                SpendResourceOption {
                    costs: vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    gain_goods: vec![(Good::Food, ResourceAmount::Fixed(3))],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 0,
                    fence_cost: 0,
                },
                SpendResourceOption {
                    costs: vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    gain_goods: Vec::new(),
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 1,
                    fence_cost: 0,
                },
            ],
            optional: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, CardDefinition,
        CardEffect, CardKind, CardSet, PostPlayDestination, ResourceAmount, SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Crop, Game, Good, Player, Tile};

    const CARD: &str = "C110";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C110.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C110.json"
    ));
    // `FeedingPlan::spend_choices` option indices: the contract's
    // `action.choose` values map onto the printed options in this order.
    const CHOICE_FOOD: usize = 0;
    const CHOICE_POINTS: usize = 1;

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c110_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0, "the card prints 0 points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::SpendResource {
                trigger,
                options,
                optional,
            }] => {
                assert_eq!(
                    *trigger,
                    SpendResourceTrigger::HarvestFieldPhase,
                    "the printed window is the end of each harvest's field phase"
                );
                assert!(
                    *optional,
                    "the printed 「変換してもよい」 is an owner choice, not a mandate"
                );
                assert_eq!(options.len(), 2, "the printed payoff is either/or");
                let food = &options[CHOICE_FOOD];
                assert_eq!(
                    food.costs,
                    vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    "the printed unit is exactly 1 grain"
                );
                assert_eq!(
                    food.gain_goods,
                    vec![(Good::Food, ResourceAmount::Fixed(3))],
                    "the food side of the choice grants exactly 3 food"
                );
                assert_eq!(food.gain_points, 0, "the food side grants no points");
                assert!(food.gain_animal.is_none());
                assert!(food.gain_animals.is_empty());
                let points = &options[CHOICE_POINTS];
                assert_eq!(
                    points.costs,
                    vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    "the point side pays the same exactly 1 grain"
                );
                assert!(
                    points.gain_goods.is_empty(),
                    "the point side grants no food"
                );
                assert_eq!(points.gain_points, 1, "the point side grants 1 point");
                assert!(points.gain_animal.is_none());
                assert!(points.gain_animals.is_empty());
            }
            other => panic!("unexpected C110 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C110 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "自家醸造師");
        assert_eq!(spec["identity"]["name_en"], "Home Brewer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({ "2": "yes", "3": "yes", "4": "yes" }),
            "the ledger prints the card for 2/3/4 players, so no prerequisite gates it"
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        // The printed either/or payoff: the same 1 grain buys 3 food or a point.
        let effect = &spec["effects"][0];
        assert_eq!(effect["optional"], serde_json::json!(true));
        assert_eq!(effect["frequency"], "once_per_harvest");
        let options = effect["steps"][0]["params"]["options"]
            .as_array()
            .expect("printed choice options");
        assert_eq!(options.len(), 2);
        for option in options {
            assert_eq!(option["kind"], "exchange");
            assert_eq!(option["give"][0]["good"], "grain");
            assert_eq!(option["give"][0]["amount"], 1);
        }
        assert_eq!(options[CHOICE_FOOD]["receive"][0]["good"], "food");
        assert_eq!(options[CHOICE_FOOD]["receive"][0]["amount"], 3);
        assert_eq!(options[CHOICE_POINTS]["receive"][0]["good"], "points");
        assert_eq!(options[CHOICE_POINTS]["receive"][0]["amount"], 1);

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C110 contract");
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
            vec![
                "C110-normal",
                "C110-edge",
                "C110-declined",
                "C110-harvested-grain-usable-for-feeding",
            ],
            "all four printed contract cases must stay"
        );
        // Case 0/1: the two ways the same grain may be spent.
        assert_eq!(tests["cases"][0]["action"]["choose"], "food");
        assert_eq!(tests["cases"][0]["expected"]["grain_delta"], -1);
        assert_eq!(tests["cases"][0]["expected"]["food_delta"], 3);
        assert_eq!(tests["cases"][0]["expected"]["points_delta"], 0);
        assert_eq!(tests["cases"][1]["action"]["choose"], "points");
        assert_eq!(tests["cases"][1]["expected"]["grain_delta"], -1);
        assert_eq!(tests["cases"][1]["expected"]["food_delta"], 0);
        assert_eq!(tests["cases"][1]["expected"]["points_delta"], 1);
        // Case 2: declining keeps the grain.
        assert_eq!(tests["cases"][2]["action"]["use_card"], false);
        assert_eq!(tests["cases"][2]["expected"]["grain_delta"], 0);
    }

    #[test]
    fn c110_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_c_cards() chains
        // through its `starts_with('C')` filter.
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
                .expect("C110 in the per-card collector"),
            card_definition()
        );
        use crate::card_pool::Eligibility;
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("C110 in the default registry");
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
                "the ledger prints C110 at {players} players"
            );
        }
    }

    #[test]
    fn c110_plays_for_no_cost_and_stays_in_the_played_area() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("playing C110 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
        assert_eq!(
            player.bonus_points, 0,
            "the harvest exchange fires later, never on play"
        );
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player round-4 game. C110 moves into seat 0's played area when
    /// `owned`, and `grain`/`food` seed seat 0's stock. The opponent keeps
    /// enough food to feed their own family, so each run differs only in
    /// seat 0's printed choice.
    fn setup(grain: u32, food: u32, owned: bool) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 110,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("2p C110 game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        game.public.players[0].supply.grain = grain;
        game.public.players[0].supply.food = food;
        game.public.players[1].supply.food = 6;
        game.public.round = 4;
        game
    }

    /// Plants a standing crop on `cell` of seat 0's farm yard.
    fn plant(game: &mut Game, cell: usize, crop: Crop, remaining: u8) {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: Some(crop),
            remaining,
        };
    }

    /// Runs the prepared round-4 harvest for both seats with `choice` as
    /// seat 0's option index (0 = 3 food, 1 = 1 bonus point); `None` is the
    /// declining plan and leaves every other plan field at its default.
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

    /// Contract case C110-normal: the food side pays exactly 1 grain and
    /// grants 3 food on top of the identical meal payment, and no points.
    #[test]
    fn c110_choosing_food_pays_one_grain_for_three_food() {
        let declined = run_harvest(setup(2, 6, true), None);
        let food = run_harvest(setup(2, 6, true), Some(CHOICE_FOOD));
        let before = &declined.public.players[0];
        let after = &food.public.players[0];
        assert_eq!(before.supply.grain, 2, "the declined run keeps its grain");
        assert_eq!(before.supply.food, 2, "2 adults eat 4 of the 6 stored");
        assert_eq!(
            after.supply.grain,
            before.supply.grain - 1,
            "exactly 1 grain is paid"
        );
        assert_eq!(
            after.supply.food,
            before.supply.food + 3,
            "the food side grants exactly 3 food"
        );
        assert_eq!(
            after.bonus_points, before.bonus_points,
            "the food side grants no bonus point"
        );
    }

    /// Contract case C110-edge: the point side pays the same exactly 1 grain
    /// and grants 1 bonus point instead of any food.
    #[test]
    fn c110_choosing_points_pays_one_grain_for_one_bonus_point() {
        let declined = run_harvest(setup(2, 6, true), None);
        let points = run_harvest(setup(2, 6, true), Some(CHOICE_POINTS));
        let before = &declined.public.players[0];
        let after = &points.public.players[0];
        assert_eq!(
            after.supply.grain,
            before.supply.grain - 1,
            "exactly 1 grain is paid"
        );
        assert_eq!(
            after.supply.food, before.supply.food,
            "the point side grants no food"
        );
        assert_eq!(
            after.bonus_points,
            before.bonus_points + 1,
            "the point side grants exactly 1 bonus point"
        );
    }

    /// Contract case C110-declined: the effect is optional, so a plan without
    /// a `spend_choices` entry keeps the grain and matches the cardless twin.
    #[test]
    fn c110_declined_keeps_the_grain_food_and_points() {
        let declined = run_harvest(setup(2, 6, true), None);
        let twin = run_harvest(setup(2, 6, false), None);
        let supply = &declined.public.players[0].supply;
        let twin_supply = &twin.public.players[0].supply;
        assert_eq!(supply.grain, 2, "no grain is paid without the choice");
        assert_eq!(supply.food, twin_supply.food, "the meals are the only cost");
        assert_eq!(declined.public.players[0].bonus_points, 0);
    }

    /// Contract case C110-harvested-grain-usable-for-feeding: the window sits
    /// after the field phase and before feeding, so the grain this harvest
    /// took from a field can be converted and the 3 food pay that harvest's
    /// meals (2 adults need 4 food: 1 stored + 3 converted).
    #[test]
    fn c110_harvested_grain_is_convertible_before_feeding() {
        let mut harvested = setup(0, 1, true);
        plant(&mut harvested, 1, Crop::Grain, 1);
        let fed = run_harvest(harvested, Some(CHOICE_FOOD));
        let me = &fed.public.players[0];
        assert_eq!(me.supply.grain, 0, "the harvested grain was converted");
        assert_eq!(me.supply.food, 0, "1 stored + 3 converted - 4 eaten");
        assert_eq!(me.begging, 0, "the converted food covers the whole meal");
        assert_eq!(
            me.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the field yielded its single grain"
        );

        // The control run has no conversion: the default feeding plan pays the
        // 1 stored food and then the harvested grain at the engine's 1:1
        // `FeedSource::Grain` rate, which still leaves 2 of the 4 owed food
        // uncovered - the printed conversion is what closes that gap.
        let mut control = setup(0, 1, true);
        plant(&mut control, 1, Crop::Grain, 1);
        let declined = run_harvest(control, None);
        let me = &declined.public.players[0];
        assert_eq!(me.supply.grain, 0, "the raw grain is all the plan had left");
        assert_eq!(me.supply.food, 0);
        assert_eq!(me.begging, 2, "2 of the 4 owed food stay uncovered");
    }

    /// The printed unit is 「ちょうど1」: one option index per harvest, so a
    /// second grain in stock is never converted by the same harvest.
    #[test]
    fn c110_converts_at_most_one_grain_per_harvest() {
        let declined = run_harvest(setup(3, 6, true), None);
        let food = run_harvest(setup(3, 6, true), Some(CHOICE_FOOD));
        let after = &food.public.players[0];
        assert_eq!(
            after.supply.grain,
            declined.public.players[0].supply.grain - 1,
            "only one grain may be spent per harvest"
        );
        assert_eq!(
            after.supply.food,
            declined.public.players[0].supply.food + 3,
            "the second grain stays unconverted"
        );
    }

    /// Without the played card the same plan entry resolves to nothing: the
    /// exchange is a card effect, not a free-standing plan option.
    #[test]
    fn c110_choice_without_the_printed_card_resolves_to_nothing() {
        let declined = run_harvest(setup(2, 6, false), None);
        let unowned = run_harvest(setup(2, 6, false), Some(CHOICE_FOOD));
        let before = &declined.public.players[0];
        let after = &unowned.public.players[0];
        assert_eq!(after.supply.grain, before.supply.grain);
        assert_eq!(after.supply.food, before.supply.food);
        assert_eq!(after.bonus_points, before.bonus_points);
    }

    /// The payment is atomic: without the 1 grain the chosen option resolves
    /// to nothing instead of granting a partial payoff.
    #[test]
    fn c110_without_grain_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 6, true), None);
        let food = run_harvest(setup(0, 6, true), Some(CHOICE_FOOD));
        assert_eq!(
            food.public.players[0].supply.food,
            declined.public.players[0].supply.food,
            "no food without the grain payment"
        );
        assert_eq!(food.public.players[0].supply.grain, 0);

        let declined = run_harvest(setup(0, 6, true), None);
        let points = run_harvest(setup(0, 6, true), Some(CHOICE_POINTS));
        assert_eq!(
            points.public.players[0].bonus_points,
            declined.public.players[0].bonus_points,
            "no point without the grain payment"
        );
    }

    /// C108 居候: the owner skips the whole harvest (field, feeding and
    /// breeding phases), so the field-phase window never opens for them.
    #[test]
    fn c110_respects_the_c108_harvest_skip() {
        let mut game = setup(2, 6, true);
        game.public.players[0].c108_next_harvest_skip.arm();
        let food = run_harvest(game, Some(CHOICE_FOOD));
        assert_eq!(food.public.players[0].supply.grain, 2);
        assert_eq!(food.public.players[0].supply.food, 6);
        assert_eq!(food.public.players[0].bonus_points, 0);
    }

    /// The definition only adds the printed exchange: an occupation with no
    /// cost, no prerequisite and no on-play gain.
    #[test]
    fn c110_definition_carries_only_the_printed_exchange() {
        let definition: CardDefinition = card_definition();
        assert_eq!(definition.effects.len(), 1);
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
