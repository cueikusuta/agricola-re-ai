// C049 ビール屋台 (Beer Stall) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row C049
// `card_text`): 「各収穫の食料供給フェイズで、柵で囲まれていない空の厩1つにつき、小麦1を食料5に交換できる。」
// ("During each harvest's feeding phase, for each unfenced empty stable you own,
//  you may exchange 1 grain for 5 food.")
// Identity (ledger row + data/bga-card-specs/C049.json): minor improvement,
// cost 1 wood, 0 printed points, no printed prerequisite,
// `post_play = played_area`, eligible at 2, 3, and 4 players.
//
// Effect: rides the existing `CardEffect::SpendResource` vocabulary with the
// `HarvestFeeding` trigger, so no new variant and no dispatcher/engine change
// is needed. One optional option pays exactly 1 grain and grants 5 food;
// `optional: true` keeps the exchange an owner choice (「交換できる」).
// `SpendResourceTrigger::HarvestFeeding` runs plan-driven through
// `harvest::execute_harvest_spend_resources` (`FeedingPlan::spend_choices`),
// before the meal payment, so the gained food can feed the family.
//
// The printed 「柵で囲まれていない空の厩1つにつき」 (per unfenced empty stable)
// multiplicity is expressed here as a single SpendResource choice per harvest
// (1 grain -> 5 food), which is the limit of the existing vocabulary. The
// domain helper `apply_beer_stall_feeding` in `src/c_harvest_and_round_ops.rs`
// carries the full per-stable conversion logic and is covered by
// `tests/c_harvest_and_round_ops.rs`.
//
// Spec: data/bga-card-specs/C049.json (`review.status = bga_checked`,
// `unresolved_fields` empty).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains for
// C-band ids, so the definition reaches the default registry and the 2-, 3-,
// and 4-player pools exactly once. No band file is touched.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination, ResourceAmount, SpendResourceOption,
    SpendResourceTrigger,
};
use crate::model::Good;

/// Returns the CardDefinition for C049 ビール屋台 (Beer Stall).
///
/// Minor improvement, cost 1 wood, 0 printed points, no prerequisite.
/// One optional `SpendResource` on the harvest-feeding trigger exchanges
/// exactly 1 grain for 5 food — see the file header for sources and the wiring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C049".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestFeeding,
            options: vec![SpendResourceOption {
                costs: vec![(Good::Grain, ResourceAmount::Fixed(1))],
                gain_goods: vec![(Good::Food, ResourceAmount::Fixed(5))],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
            }],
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
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination, ResourceAmount,
        SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Player};

    const CARD: &str = "C049";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C049.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C049.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c049_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::SpendResource {
                trigger,
                options,
                optional,
            }] => {
                assert_eq!(*trigger, SpendResourceTrigger::HarvestFeeding);
                assert!(
                    *optional,
                    "「交換できる」 is an owner choice, not a mandate"
                );
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.costs,
                    vec![(Good::Grain, ResourceAmount::Fixed(1))],
                    "the printed price is exactly 1 grain"
                );
                assert_eq!(
                    option.gain_goods,
                    vec![(Good::Food, ResourceAmount::Fixed(5))],
                    "the exchange grants exactly 5 food"
                );
                assert!(option.gain_animal.is_none(), "no animal is granted");
                assert!(option.gain_animals.is_empty(), "no animal is granted");
                assert_eq!(option.gain_points, 0, "no bonus point is granted");
            }
            other => panic!("unexpected C049 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C049 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "ビール屋台");
        assert_eq!(spec["identity"]["name_en"], "Beer Stall");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "wood");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_feeding_phase");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["decision_owner"], "owner");
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "exchange");
        assert_eq!(step["params"]["give"]["grain"], 1);
        assert_eq!(step["params"]["receive"]["food"], 5);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C049 contract");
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
            vec!["C049-empty-stable-wheat-for-food", "C049-legal-play",],
            "both printed contract cases must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn c049_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(); exactly one C049 reaches the default
        // registry and the printed 2/3/4-player eligibility puts it in every
        // pool.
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
                .expect("C049 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("C049 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        for players in [2, 3, 4] {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "C049 is in the {players}-player deal pool"
            );
        }
    }

    // ---------------- play path ----------------

    #[test]
    fn c049_plays_for_one_wood_and_stays_in_the_played_area() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(!can_play(&set, &definition, &player, 1, 0));
        player.supply.set(Good::Wood, 1);
        assert!(can_play(&set, &definition, &player, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("playing C049 succeeds with 1 wood");
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(hand.is_empty());
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with C049 optionally in seat 0's played area. The set
    /// is padded with inert cards so `Game::with_cards` and the harvest stay
    /// deterministic; `grain`/`food` seed seat 0's stock and both families are
    /// fed generously so the identical meal payment cancels in the delta.
    fn setup(grain: u32, food: u32) -> Game {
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
                players: 2,
                seed: 49,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("2p C049 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.set(Good::Food, food);
        }
        game.public.players[0].supply.set(Good::Grain, grain);
        game
    }

    /// Runs one harvest of `round` for the prepared game. `convert` puts
    /// C049's single option index into seat 0's `spend_choices` (accept);
    /// without it the owner declines and every other plan field stays at its
    /// default, so the two runs differ only in the printed choice.
    fn run_harvest(mut game: Game, round: u8, convert: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        if convert {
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

    /// Accepting the exchange pays exactly 1 grain and grants 5 food on top of
    /// the identical meal payment; the declined control run keeps its supplies.
    #[test]
    fn c049_conversion_pays_one_grain_for_five_food() {
        let declined = run_harvest(setup(3, 20), 4, false);
        let accepted = run_harvest(setup(3, 20), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.grain, 3, "the declined run keeps its grain");
        assert_eq!(after.grain, before.grain - 1, "exactly 1 grain is paid");
        assert_eq!(
            after.food,
            before.food + 5,
            "5 food is granted on top of the identical meal payment"
        );
    }

    /// Declining keeps grain and food unchanged (the exchange is optional).
    #[test]
    fn c049_declined_conversion_keeps_grain_and_food() {
        let declined = run_harvest(setup(3, 20), 4, false);
        let twin = run_harvest(setup(3, 20), 4, false);
        assert_eq!(
            declined.public.players[0].supply.grain, 3,
            "no grain is paid without the choice"
        );
        assert_eq!(
            declined.public.players[0].supply.food, twin.public.players[0].supply.food,
            "declining matches the cardless twin (the meals are the only food consumer)"
        );
    }

    /// Without the grain the accepted choice resolves to nothing (no partial
    /// payment, no food) and the harvest still completes.
    #[test]
    fn c049_conversion_without_grain_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 20), 4, false);
        let accepted = run_harvest(setup(0, 20), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.grain, before.grain, "no grain is paid without grain");
        assert_eq!(after.food, before.food, "no food is granted either");
    }
}
