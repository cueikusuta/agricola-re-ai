// C049 ビール屋台 (Beer Stall) - per-card definition (Issue #3438).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C049, card_text):
// 「各収穫の食料供給フェイズで、柵で囲まれていない空の厩1つにつき、
// 小麦1を食料5に交換できる。」
//
// At each harvest's feeding phase, for each empty stable not enclosed by
// fences (a stable on a Tile::Empty cell with no stable_animal), the owner
// may exchange 1 grain for 5 food. The conversion count is capped by the
// number of such stables (at most 4 in the revised edition). The player
// chooses how many to convert (0 = decline).
//
// Identity (ledger row + data/bga-card-specs/C049.json): minor improvement,
// cost 1 wood, 0 printed points, no prerequisite, post_play = played_area,
// eligible at 2, 3, and 4 players.
//
// Effect: `CardEffect::HarvestFeedingOptionalExchange` with one option
// (give 1 grain, receive 5 food) declares the printed unit rate. The actual
// per-stable multiplier is plan-driven via `FeedingPlan::c049_buys`: the
// policy signals how many conversions to perform, the engine counts the
// owner's unfenced empty stables at execution time, clamps the plan value,
// and applies the exchange before meal payment (the same
// `execute_harvest_feeding_exchanges` path as A062, C055, C059, D062, D108).
// A zero (declined) plan resolves to nothing. The helper
// `apply_beer_stall_feeding` in `src/c_harvest_and_round_ops.rs` validates
// the count and performs the exchange.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains
// (C-prefixed ids only), so the definition reaches the default registry and
// every 2-4 player deal pool exactly once.
//
// Spec: data/bga-card-specs/C049.json; contract: data/bga-card-tests/C049.json.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for C049 ビール屋台 (Beer Stall).
///
/// Minor improvement, 1 wood cost, 0 printed points. During each harvest's
/// feeding phase, the owner may convert 1 grain into 5 food per empty
/// unfenced stable. See the file header for sources and the wiring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C049".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::HarvestFeedingOptionalExchange {
            options: vec![FeedingExchangeOption {
                give: vec![(Good::Grain, 1)],
                take_field_grain: false,
                receive_food: 5,
                receive_points: 0,
                receive_animal: false,
            }],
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
        CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Player, Tile};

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
            [CardEffect::HarvestFeedingOptionalExchange { options }] => {
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.give,
                    vec![(Good::Grain, 1)],
                    "the printed price is exactly 1 grain per stable"
                );
                assert!(
                    !option.take_field_grain,
                    "the grain is paid from supply, never taken from a field"
                );
                assert_eq!(option.receive_food, 5, "1 grain becomes 5 food per stable");
                assert_eq!(option.receive_points, 0, "no bonus point is granted");
                assert!(!option.receive_animal, "no animal is granted");
            }
            other => panic!("unexpected C049 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C049 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "ビール屋台");
        assert_eq!(spec["identity"]["name_en"], "Beer Stall");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{"good": "wood", "amount": 1}]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value =
            serde_json::from_str(TESTS).expect("C049 contract");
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec!["C049-empty-stable-wheat-for-food", "C049-legal-play"],
            "both printed contract cases must stay"
        );
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn c049_is_collected_into_the_game_card_set() {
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
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("C049 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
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
        player.supply.wood = 1;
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
        .expect("playing C049 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.card_points, 0);
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with C049 optionally in seat 0's played area.
    /// `grain` seeds seat 0's stock; every player's `food` covers the
    /// family's meals so the feeding step consumes the same amount in the
    /// accepted and declined runs and the deltas read as the printed
    /// exchange alone.
    fn setup(grain: u32, food: u32, owned: bool, unfenced_empty_stables: u32) -> Game {
        let config = Config {
            players: 2,
            seed: 49,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards(config, card_set_for_game(2, true)).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game.public.players[0].supply.grain = grain;
        // Place the requested number of unfenced empty stables on the farm.
        // Stables on Tile::Empty cells with no stable_animal are "unfenced
        // empty stables" (same predicate as animal_bonuses.rs).
        let mut placed = 0u32;
        for cell in game.public.players[0].farm.iter_mut() {
            if placed >= unfenced_empty_stables {
                break;
            }
            if matches!(cell.tile, Tile::Empty) && !cell.stable {
                cell.stable = true;
                cell.stable_animal = None;
                placed += 1;
            }
        }
        game
    }

    /// Runs one harvest of `round` for the prepared game. `buys` sets
    /// seat 0's `c049_buys` plan field (number of conversions).
    fn run_harvest(mut game: Game, round: u8, buys: u32) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0].c049_buys = buys;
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

    #[test]
    fn c049_organic_harvest_projection_matches_real_feeding_and_replay() {
        use crate::engine::{Action, Detail};
        use crate::harvest::HarvestDetailPolicy;
        use crate::model::{Observation, Space};

        struct Buy(u32);
        impl HarvestDetailPolicy for Buy {
            fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                FeedingPlan {
                    c049_buys: if obs.player_id == 0 { self.0 } else { 0 },
                    ..Default::default()
                }
            }
            fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                BreedingPlan::simple(&obs.public.players[obs.player_id])
            }
        }

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec![CARD.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 49,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        // Real R1 paid play, followed by R2 construction of two stables.
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor { card_id: CARD.into() },
        );
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(
            &mut game,
            0,
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![1, 2],
            },
        );
        work(&mut game, 1, Space::ReedBank, Detail::None);

        // R3 and R4 build the grain and food stock solely by ordinary work.
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.players[0].supply.grain, 2);
        let food_before = game.public.players[0].supply.food;
        assert!(food_before >= 4);

        for count in 0..=3 {
            let mut projected = game.clone();
            let plans = [
                FeedingPlan { c049_buys: count, ..Default::default() },
                FeedingPlan::default(),
            ];
            projected.project_prepared_harvest_feeding(&plans).unwrap();
            let mut actual = game.clone();
            actual
                .apply_with_harvest_policy(
                    Action { space: Space::ClayPit, detail: Detail::None },
                    &Buy(count),
                )
                .unwrap();
            let supply = &actual.public.players[0].supply;
            // The existing over-request contract clamps to the actual empty
            // stable count and grain stock rather than minting extra food.
            let converted = count.min(2);
            assert_eq!(supply.grain, 2 - converted);
            assert_eq!(supply.food, food_before - 4 + converted * 5);
            assert_eq!(projected.public.players[0].supply, *supply);
            assert_eq!(
                Game::load_json(&actual.save_json().unwrap()).unwrap().public,
                actual.public
            );
        }
    }

    /// Contract case C049-empty-stable-wheat-for-food: accepting with 2
    /// unfenced empty stables pays exactly 2 grain and grants exactly 10
    /// food. The declined control run keeps its supplies.
    #[test]
    fn c049_converts_grain_to_food_per_unfenced_empty_stable() {
        let declined = run_harvest(setup(4, 8, true, 2), 4, 0);
        let accepted = run_harvest(setup(4, 8, true, 2), 4, 2);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.grain, 4, "the declined run keeps its grain");
        assert_eq!(after.grain, 2, "exactly 2 grain is paid for 2 stables");
        assert_eq!(
            after.food,
            before.food + 10,
            "10 food is granted (2 stables × 5 food each)"
        );
    }

    /// Requesting more conversions than unfenced empty stables clamps at
    /// the stable count (no over-conversion, no harvest abort).
    #[test]
    fn c049_clamps_at_the_number_of_unfenced_empty_stables() {
        let declined = run_harvest(setup(5, 8, true, 1), 4, 0);
        let over_requested = run_harvest(setup(5, 8, true, 1), 4, 4);
        let before = &declined.public.players[0].supply;
        let after = &over_requested.public.players[0].supply;
        assert_eq!(after.grain, 4, "only 1 grain is paid (capped at 1 stable)");
        assert_eq!(
            after.food,
            before.food + 5,
            "5 food is granted (1 stable × 5 food, not 4 × 5)"
        );
    }

    /// Without grain to pay, the accepted request resolves to nothing
    /// (no partial payment, no food minted).
    #[test]
    fn c049_no_grain_cannot_convert() {
        let declined = run_harvest(setup(0, 8, true, 2), 4, 0);
        let accepted = run_harvest(setup(0, 8, true, 2), 4, 2);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.grain, 0, "there is no grain to spend");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// Without any unfenced empty stables, the exchange produces nothing.
    #[test]
    fn c049_no_unfenced_empty_stables_produces_nothing() {
        let declined = run_harvest(setup(3, 8, true, 0), 4, 0);
        let accepted = run_harvest(setup(3, 8, true, 0), 4, 2);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.grain, 3, "no grain is paid without empty stables");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// The exchange is the owner's card effect: a player who has not
    /// played C049 gains nothing from the plan flag even with grain and
    /// empty stables available.
    #[test]
    fn c049_exchange_without_ownership_does_nothing() {
        let declined = run_harvest(setup(3, 8, false, 2), 4, 0);
        let accepted = run_harvest(setup(3, 8, false, 2), 4, 2);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.grain, 3, "no grain is paid without the card");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// Each harvest opens a fresh conversion window: the exchange is
    /// per-harvest, not once per game.
    #[test]
    fn c049_exchange_reopens_each_harvest() {
        let mut game = run_harvest(setup(6, 8, true, 2), 4, 2);
        let after_first = &game.public.players[0].supply;
        assert_eq!(after_first.grain, 4, "2 grain paid in the round-4 harvest");
        let food_after_first = after_first.food;

        let declined_second = run_harvest(game.clone(), 7, 0);
        game = run_harvest(game, 7, 2);
        let declined_supply = &declined_second.public.players[0].supply;
        let after_second = &game.public.players[0].supply;
        assert_eq!(declined_supply.grain, 4, "the declined run keeps its grain");
        assert_eq!(
            after_second.grain, 2,
            "2 more grain paid in the round-7 harvest"
        );
        assert_eq!(
            after_second.food,
            declined_supply.food + 10,
            "the reopened window grants 10 more food"
        );
        assert!(food_after_first > 0);
    }

    #[test]
    fn c049_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 49,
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
