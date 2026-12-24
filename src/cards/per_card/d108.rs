// D108 石工 (Stone Carver) - per-card definition (Issue #3218).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D108
// `card_text`): 「収穫時、このカードで石材ちょうど1を食料3に変換できる。」
// ("At harvest, using this card you may convert exactly 1 stone into
// 3 food.")
//
// Identity (ledger row + data/bga-card-specs/D108.json): occupation, no
// play cost, no printed prerequisite (`play.prerequisites` is `[]`), 0
// printed points, `post_play = played_area`, eligible at 2, 3, and 4
// players. The spec JSON (`review.status: bga_checked`, sources recorded
// there: the BGA wiki card page agricola.cloudfree.jp ?p=2813, the English
// card list cross-check, and the Unofficial Compendium v4.1 entry "Each
// harvest, you can use this card to turn exactly 1 stone into 3 food")
// reads the effect as trigger `harvest_feeding`, `optional: true`,
// `frequency: once_per_harvest`, steps spend 1 stone / gain 3 food. The
// ledger and the spec both already record `implementation_status:
// implemented`, so neither file is touched by this change.
//
// Effect: the definition keeps the existing
// `CardEffect::HarvestFeedingOptionalExchange` vocabulary with its single
// printed option (give exactly 1 stone, receive 3 food, no bonus points,
// no animal, no field grain) — the same definition the card carried in
// band D, moved here verbatim so no new vocabulary variant is introduced
// (new vocabulary is only promoted on a third card) and no engine change
// is needed. Execution stays plan-driven in
// `harvest::execute_harvest_feeding_exchanges`: `FeedingPlan::d108_exchange`
// carries at most one acceptance per harvest, the exchange resolves only
// for the owner and only when the owner actually holds the stone
// (best-effort, never a partial payment), and it runs in the feeding
// phase before the meal payment, so the gained food can feed the family.
// A declined plan (flag false) resolves to nothing, which is the printed
// 「変換できる」 optionality.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains
// (D108 is neither a C-deck id nor one of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and every
// 2-4 player deal pool exactly once (the D027/D083 migrated-D-card
// shape). The former band-D literal was removed from
// src/cards/band_d.rs in this change: a second `id: "D108"` literal would
// be a duplicate definition site that
// `scripts/audit_card_reachability.py --check` rejects.
//
// Spec: data/bga-card-specs/D108.json; contract:
// data/bga-card-tests/D108.json (cases `D108-convert-stone`,
// `D108-no-stone`).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D108 石工 (Stone Carver).
///
/// Occupation, no cost, no prerequisite, 0 printed points. Once per
/// harvest, in the feeding phase, the owner may convert exactly 1 stone
/// into 3 food — see the file header for sources and the wiring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D108".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFeedingOptionalExchange {
            options: vec![FeedingExchangeOption {
                give: vec![(Good::Stone, 1)],
                take_field_grain: false,
                receive_food: 3,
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
        verified_band_a_cards, verified_band_d_cards, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Player};

    const CARD: &str = "D108";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D108.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D108.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d108_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFeedingOptionalExchange { options }] => {
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.give,
                    vec![(Good::Stone, 1)],
                    "the printed price is exactly 1 stone"
                );
                assert!(
                    !option.take_field_grain,
                    "the stone is paid from supply, never taken from a field"
                );
                assert_eq!(option.receive_food, 3, "1 stone becomes 3 food");
                assert_eq!(option.receive_points, 0, "no bonus point is granted");
                assert!(!option.receive_animal, "no animal is granted");
            }
            other => panic!("unexpected D108 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D108 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "石工");
        assert_eq!(spec["identity"]["name_en"], "Stone Carver");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        // The printed effect the Issue names as authoritative: at harvest,
        // optionally, once per harvest, exactly 1 stone becomes 3 food.
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_feeding");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "once_per_harvest");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(effect["steps"][0]["params"]["good"], "stone");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["steps"][1]["operation"], "gain_resource");
        assert_eq!(effect["steps"][1]["params"]["good"], "food");
        assert_eq!(effect["steps"][1]["params"]["amount"], 3);

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D108 contract");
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
            vec!["D108-convert-stone", "D108-no-stone"],
            "both printed contract cases must stay"
        );
        assert_eq!(contract["cases"][0]["expected"]["stone_delta"], -1);
        assert_eq!(contract["cases"][0]["expected"]["food_delta"], 3);
        assert_eq!(
            contract["cases"][1]["expected"]["effect_not_triggered"],
            true
        );
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn d108_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D108 reaches the default registry and every deal
        // pool, and the former band-D literal is gone (its removal is what
        // keeps a single definition site for the id).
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
                .expect("D108 in the per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A per-card chain carries D108 exactly once"
        );
        assert!(
            !verified_band_d_cards().iter().any(|card| card.id == CARD),
            "the definition moved out of band D into this per-card file"
        );

        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D108 in default registry");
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
                .unwrap_or_else(|| panic!("D108 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    // ---------------- play path ----------------

    #[test]
    fn d108_plays_for_no_cost_and_stays_in_the_played_area() {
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
        .expect("playing D108 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with D108 optionally in seat 0's played area.
    /// `stone` seeds seat 0's stock; every player's `food` covers the
    /// family's meals so the feeding step consumes the same amount in the
    /// accepted and declined runs and the deltas read as the printed
    /// exchange alone (the A061/D155 fixture shape; the contract's
    /// `setup.food` abstracts the same isolation).
    fn setup(stone: u32, food: u32, owned: bool) -> Game {
        let config = Config {
            players: 2,
            seed: 108,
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
        game.public.players[0].supply.stone = stone;
        game
    }

    /// Runs one harvest of `round` for the prepared game. `exchange` sets
    /// seat 0's `d108_exchange` plan flag (accept); without it the owner
    /// declines and every other plan field stays at its default, so the
    /// two runs differ only in the printed choice.
    fn run_harvest(mut game: Game, round: u8, exchange: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0].d108_exchange = exchange;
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

    /// Contract case D108-convert-stone: accepting pays exactly 1 stone
    /// and grants exactly 3 food; the declined control run keeps its
    /// supplies. The runs share every other harvest step, so the deltas
    /// are exactly the printed exchange.
    #[test]
    fn d108_convert_stone_exchanges_one_stone_for_three_food() {
        let declined = run_harvest(setup(3, 6, true), 4, false);
        let accepted = run_harvest(setup(3, 6, true), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.stone, 3, "the declined run keeps its stone");
        assert_eq!(after.stone, 2, "exactly 1 stone is paid");
        assert_eq!(
            after.food,
            before.food + 3,
            "3 food is granted on top of the identical meal payment"
        );
        game_validate(&accepted);
    }

    /// Contract case D108-no-stone: without the stone to pay the accepted
    /// choice resolves to nothing (no partial payment, no food minted)
    /// and the harvest still completes.
    #[test]
    fn d108_no_stone_cannot_convert() {
        let declined = run_harvest(setup(0, 6, true), 4, false);
        let accepted = run_harvest(setup(0, 6, true), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.stone, 0, "there is no stone to spend");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// Exactly one exchange resolves per harvest even with surplus stone
    /// (the plan carries a single boolean acceptance), and the next
    /// harvest opens a fresh window: the printed 「収穫時」 is once in
    /// EVERY harvest, not once per game.
    #[test]
    fn d108_exchange_resolves_once_per_harvest_and_reopens_next_harvest() {
        let mut game = run_harvest(setup(5, 6, true), 4, true);
        let after_first = &game.public.players[0].supply;
        assert_eq!(
            after_first.stone, 4,
            "only one exchange in the round-4 harvest"
        );
        let food_after_first = after_first.food;

        // Control run from the identical post-first-harvest state with the
        // round-7 exchange declined: the deltas isolate the reopened window.
        let declined_second = run_harvest(game.clone(), 7, false);
        game = run_harvest(game, 7, true);
        let declined_supply = &declined_second.public.players[0].supply;
        let after_second = &game.public.players[0].supply;
        assert_eq!(declined_supply.stone, 4, "the declined run keeps its stone");
        assert_eq!(
            after_second.stone, 3,
            "exactly one more exchange in the round-7 harvest"
        );
        assert_eq!(
            after_second.food,
            declined_supply.food + 3,
            "the reopened window grants 3 more food"
        );
        assert!(food_after_first > 0);
        game_validate(&game);
    }

    /// The exchange is the owner's card effect: a player who has not
    /// played D108 gains nothing from the plan flag even with stone in
    /// stock (the `owns("D108", ..)` gate in the feeding execution).
    #[test]
    fn d108_exchange_without_ownership_does_nothing() {
        let declined = run_harvest(setup(2, 6, false), 4, false);
        let accepted = run_harvest(setup(2, 6, false), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.stone, 2, "no stone is paid without the card");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    #[test]
    fn d108_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 108,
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

    fn game_validate(game: &Game) {
        game.validate().expect("valid game state after D108");
    }
}
