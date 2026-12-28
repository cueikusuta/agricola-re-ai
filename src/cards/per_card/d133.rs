// D133 ビール露店経営者 (Beer Tent Operator) - per-card definition (Issue #3252).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row D133
// `card_text`): 「収穫の食料供給フェイズで、このカードを使って木材1小麦1をボーナ
// ス1点食料2に換えられる。」 ("In the feeding phase of each harvest, you can
// use this card to turn 1 wood plus 1 grain into 1 bonus point and 2 food" —
// Unofficial Compendium v4.1 wording, recorded in
// data/bga-card-specs/D133.json's reference list).
//
// Identity (ledger row + data/bga-card-specs/D133.json): occupation, no
// play cost, no printed prerequisite (`play.prerequisites` is `[]`), 0
// printed points, `post_play = played_area`. NOT printed at 2 players
// (ledger/spec `eligible_2: no`, `eligible_3/4: yes`; Consul Dirigens
// eligibility), declared as the leading `Prerequisite { MinimumPlayers(3) }`
// exactly like D155 — the deal pool takes player-count eligibility from the
// ledger columns, and the prerequisite records the same rule on the
// definition itself.
//
// Effect: rides the existing `CardEffect::SpendResource` vocabulary, so no
// new variant and no dispatcher/band/engine change is needed. The option
// pays exactly 1 wood and 1 grain and grants 2 food and 1 bonus point;
// `optional: true` keeps the exchange an owner choice (the printed
// 「換えられる」), and it stays usable even when the family is already fed.
// `SpendResourceTrigger::HarvestFeeding` runs plan-driven through
// `harvest::execute_harvest_spend_resources` (`FeedingPlan::spend_choices`
// carries at most ONE option index per card per harvest, which is the
// printed 「このカードを使って…換えられる」 once-per-harvest cap; a stale or
// tampered plan can never buy the exchange twice), and
// `card_events::apply_resolved_spend_option` checks the whole price before
// paying anything, so an owner short the wood or the grain resolves to
// nothing, never a partial payment. The window runs before the meal payment,
// so the gained food can feed the family, and the bonus point lands on
// `bonus_points` — the same earned-points ledger the sibling feeding-phase
// exchanges (E153 石の彫刻家, A062 樽詰ビール) report through. The generic
// event scans stay dormant for harvest triggers (registry `continue`,
// `effect_condition_holds == false`), which is why the registry indexes no
// event candidate for this card.
//
// Spec: data/bga-card-specs/D133.json (`review.status = bga_checked`, test
// cases `D133-feeding-phase-convert-wood-grain`, `D133-optional-activation`,
// `D133-once-per-harvest-limit`), contract: data/bga-card-tests/D133.json.
// The spec and ledger both record `implementation_status: tested`
// (`scripts/validate_bga_card_specs.py`). Rule sources
// recorded by the row: Consul Dirigens rules (official Asmodee PDF in the
// ledger `eligibility_basis` column), agricola.cloudfree.jp ?p=2788
// (third-party wiki, secondary) and the Unofficial Compendium v4.1
// (compiled rulings, secondary).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so D133 joins the default registry
// and the 3-/4-player deal pools without touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::Good;

/// Returns the CardDefinition for D133 ビール露店経営者 (Beer Tent Operator).
///
/// Occupation, no cost, 0 printed points; the leading `MinimumPlayers(3)`
/// prerequisite records the ledger's 2-player ineligibility. One optional
/// `SpendResource` option exchanges exactly 1 wood plus 1 grain for 1 bonus
/// point and 2 food once per harvest in the feeding phase — see the file
/// header for sources and the wiring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D133".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::HarvestFeeding,
                options: vec![SpendResourceOption {
                    costs: vec![
                        (Good::Wood, ResourceAmount::Fixed(1)),
                        (Good::Grain, ResourceAmount::Fixed(1)),
                    ],
                    gain_goods: vec![(Good::Food, ResourceAmount::Fixed(2))],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 1,
                    fence_cost: 0,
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
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
        ResourceAmount, SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Player};

    const CARD: &str = "D133";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D133.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D133.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d133_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::SpendResource { trigger, options, optional },
            ] => {
                assert_eq!(*trigger, SpendResourceTrigger::HarvestFeeding);
                assert!(
                    *optional,
                    "the printed 換えられる is an owner choice, not a mandate"
                );
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.costs,
                    vec![
                        (Good::Wood, ResourceAmount::Fixed(1)),
                        (Good::Grain, ResourceAmount::Fixed(1)),
                    ],
                    "the printed price is exactly 1 wood plus 1 grain"
                );
                assert_eq!(
                    option.gain_goods,
                    vec![(Good::Food, ResourceAmount::Fixed(2))],
                    "the exchange grants exactly 2 food"
                );
                assert!(option.gain_animal.is_none(), "no animal is granted");
                assert_eq!(option.gain_points, 1, "the exchange grants 1 bonus point");
            }
            other => panic!("unexpected D133 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D133 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "ビール露店経営者");
        assert_eq!(spec["identity"]["name_en"], "Beer Tent Operator");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "harvest_feeding");
        assert_eq!(spec["effects"][0]["frequency"], "once_per_harvest");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["give"][0]["good"],
            "wood"
        );
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["receive"][0]["good"],
            "food"
        );
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D133 contract");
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
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec![
                "D133-feeding-phase-convert-wood-grain",
                "D133-optional-activation",
                "D133-once-per-harvest-limit",
            ],
            "all three printed contract cases must stay"
        );
        // Case 0: the exchange pays 1 wood + 1 grain for 2 food + 1 point.
        assert_eq!(tests["cases"][0]["expected"]["owner_resources"]["wood"], 0);
        assert_eq!(tests["cases"][0]["expected"]["owner_resources"]["grain"], 0);
        assert_eq!(tests["cases"][0]["expected"]["owner_resources"]["food"], 2);
        assert_eq!(tests["cases"][0]["expected"]["bonus_points"], 1);
        // Case 1: declining keeps every resource and the points.
        assert_eq!(tests["cases"][1]["expected"]["owner_resources"]["wood"], 1);
        assert_eq!(tests["cases"][1]["expected"]["owner_resources"]["grain"], 1);
        assert_eq!(tests["cases"][1]["expected"]["owner_resources"]["food"], 4);
        assert_eq!(tests["cases"][1]["expected"]["bonus_points"], 0);
        // Case 2: a second exchange in the same harvest is not allowed.
        assert_eq!(tests["cases"][2]["expected"]["allowed"], false);
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d133_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D133 reaches the default registry and the 3-/4-player
        // deal pools, while the printed 2-player ineligibility keeps it out
        // of the 2-player pool.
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
                .expect("D133 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D133 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
    }

    // ---------------- play path ----------------

    #[test]
    fn d133_plays_for_no_cost_and_stays_in_the_played_area() {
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
        .expect("playing D133 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
    }

    // ---------------- real-engine behaviour ----------------

    /// A three-player game with D133 optionally in seat 0's played area (the
    /// printed eligibility starts at 3 players). The set is padded with inert
    /// cards so `CardSet::validate` and the deal stay deterministic;
    /// `wood`/`grain` seed seat 0's stock and `food` covers every family's
    /// meals so the feeding step consumes the same amount in every run and
    /// the deltas read as the printed exchange alone (the D155 fixture shape;
    /// the contract's `setup.owner_resources` abstracts the same isolation).
    fn setup(wood: u32, grain: u32, food: u32, owned: bool) -> Game {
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
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 133,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("3p D133 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.into());
        }
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game.public.players[0].supply.wood = wood;
        game.public.players[0].supply.grain = grain;
        game
    }

    /// Runs one harvest of `round` for the prepared game. `exchange` puts
    /// D133's single option index into seat 0's `spend_choices` (accept);
    /// without it the owner declines and every other plan field stays at its
    /// default, so the two runs differ only in the printed choice.
    fn run_harvest(mut game: Game, round: u8, exchange: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 3];
        if exchange {
            feeding[0].spend_choices.insert(CARD.to_owned(), 0);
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

    /// Contract case D133-feeding-phase-convert-wood-grain: accepting pays
    /// exactly 1 wood and 1 grain and grants 2 food and 1 bonus point; the
    /// declined control run keeps its supplies. The runs share every other
    /// harvest step, so the deltas are exactly the printed exchange.
    #[test]
    fn d133_exchange_pays_one_wood_and_one_grain_for_two_food_and_one_point() {
        let declined = run_harvest(setup(2, 1, 6, true), 4, false);
        let accepted = run_harvest(setup(2, 1, 6, true), 4, true);
        let before = &declined.public.players[0];
        let after = &accepted.public.players[0];
        assert_eq!(before.supply.wood, 2, "the declined run keeps its wood");
        assert_eq!(before.supply.grain, 1, "the declined run keeps its grain");
        assert_eq!(before.bonus_points, 0, "the declined run earns no points");
        assert_eq!(after.supply.wood, 1, "exactly 1 wood is paid");
        assert_eq!(after.supply.grain, 0, "exactly 1 grain is paid");
        assert_eq!(
            after.supply.food,
            before.supply.food + 2,
            "2 food is granted on top of the identical meal payment"
        );
        assert_eq!(after.bonus_points, 1, "1 bonus point is granted");
    }

    /// Contract case D133-optional-activation: the choice is the owner's —
    /// a declined plan (no spend_choices entry) resolves to nothing even
    /// with the full price in stock, and the harvest still completes. The
    /// contract's `setup.owner_resources` scope is effect-only, so the meal
    /// payment is isolated by a cardless twin run (same seeds, no D133
    /// played): the declined owner ends exactly where the twin does, while
    /// the wood and grain the exchange alone would pay stay in stock.
    #[test]
    fn d133_declined_exchange_keeps_wood_grain_food_and_points() {
        let declined = run_harvest(setup(1, 1, 4, true), 4, false);
        let twin = run_harvest(setup(1, 1, 4, false), 4, false);
        let supply = &declined.public.players[0].supply;
        let twin_supply = &twin.public.players[0].supply;
        assert_eq!(supply.wood, 1, "no wood is paid without the choice");
        assert_eq!(supply.grain, 1, "no grain is paid without the choice");
        assert_eq!(
            supply.food, twin_supply.food,
            "declining matches the cardless twin (the meals are the only food consumer)"
        );
        assert_eq!(declined.public.players[0].bonus_points, 0);
    }

    /// The window is atomic: without the full 1 wood + 1 grain price the
    /// accepted choice resolves to nothing (no partial payment, no food, no
    /// points) and the harvest still completes.
    #[test]
    fn d133_exchange_without_the_full_price_resolves_to_nothing() {
        // Wood only: the grain half of the price is missing.
        let declined = run_harvest(setup(1, 0, 6, true), 4, false);
        let accepted = run_harvest(setup(1, 0, 6, true), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.wood, before.wood, "no partial wood payment");
        assert_eq!(after.grain, before.grain, "no grain is paid either");
        assert_eq!(after.food, before.food, "no food is granted either");
        assert_eq!(accepted.public.players[0].bonus_points, 0);
        // Grain only: the wood half of the price is missing.
        let declined = run_harvest(setup(0, 1, 6, true), 4, false);
        let accepted = run_harvest(setup(0, 1, 6, true), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.wood, before.wood, "no partial wood payment");
        assert_eq!(after.grain, before.grain, "no partial grain payment");
        assert_eq!(after.food, before.food, "no food is granted either");
        assert_eq!(accepted.public.players[0].bonus_points, 0);
    }

    /// Contract case D133-once-per-harvest-limit: exactly one exchange
    /// resolves per harvest even with surplus resources (the plan carries
    /// one option index per card), and the next harvest opens a fresh
    /// window: 「収穫の食料供給フェイズで」 means once in EVERY harvest.
    #[test]
    fn d133_exchange_resolves_once_per_harvest_and_reopens_next_harvest() {
        let mut game = run_harvest(setup(3, 2, 6, true), 4, true);
        let after_first = &game.public.players[0].supply;
        assert_eq!(
            after_first.wood, 2,
            "only one exchange in the round-4 harvest"
        );
        assert_eq!(after_first.grain, 1, "only one grain is paid");
        assert_eq!(game.public.players[0].bonus_points, 1);
        let food_after_first = after_first.food;

        // Control run from the identical post-first-harvest state with the
        // round-7 exchange declined: the deltas isolate the reopened window.
        let declined_second = run_harvest(game.clone(), 7, false);
        game = run_harvest(game, 7, true);
        let declined_supply = &declined_second.public.players[0].supply;
        let after_second = &game.public.players[0].supply;
        assert_eq!(declined_supply.wood, 2, "the declined run keeps its wood");
        assert_eq!(
            after_second.wood, 1,
            "exactly one more exchange in the round-7 harvest"
        );
        assert_eq!(after_second.grain, 0, "exactly one more grain is paid");
        assert_eq!(
            after_second.food,
            declined_supply.food + 2,
            "the reopened window grants 2 more food"
        );
        assert_eq!(
            game.public.players[0].bonus_points,
            declined_second.public.players[0].bonus_points + 1,
            "the reopened window grants 1 more bonus point"
        );
        assert!(food_after_first > 0);
    }

    /// The exchange is the owner's card effect: a player who has not played
    /// D133 gains nothing from the plan flag even with the full price in
    /// stock (the `played_cards.contains` gate in the feeding execution).
    #[test]
    fn d133_exchange_without_ownership_does_nothing() {
        let declined = run_harvest(setup(2, 1, 6, false), 4, false);
        let accepted = run_harvest(setup(2, 1, 6, false), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.wood, before.wood, "no wood is paid without the card");
        assert_eq!(after.grain, before.grain, "no grain is paid either");
        assert_eq!(after.food, before.food, "no food is granted either");
        assert_eq!(accepted.public.players[0].bonus_points, 0);
    }

    #[test]
    fn d133_game_save_and_reload_round_trips() {
        let set = card_set_for_game(3, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 3,
                seed: 133,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
