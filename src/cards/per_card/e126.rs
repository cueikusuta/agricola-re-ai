// E126 収税官 (Tax Collector) - per-card definition (Issue #3370).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E126 `card_text`, the
// authoritative transcription the Issue names): once living in a stone
// house, at the start of each round choose exactly one of 2 wood, 2 clay,
// 1 reed or 1 stone and gain it.
//
// Identity (ledger row + data/bga-card-specs/E126.json): occupation, no
// play cost, no prerequisite (it may be played before renovating to
// stone), 0 printed points, `post_play = played_area`.
//
// Vocabulary: there was no existing `CardEffect` combining the
// stone-house gate, the round-start trigger and the mutually exclusive
// choice gain (`StartRoundGain` carries a single good, and
// `StartRoundChooseExchange` has no house gate), so this card uses the
// dedicated tail variant `StartRoundChooseGainIfStoneHouse`. Issue #3370
// explicitly allows a card-specific implementation when the existing
// vocabulary cannot express the printed effect. The round-start dispatch
// has no player-decision channel (`pause_permitted: false`), so — the
// C103 `StartRoundChooseExchange` / `OnPlayGainChoice` precedent — the
// engine deterministically grants the first printed option (2 wood, the
// choice the E126-normal contract case names); the full printed option
// list stays in the definition, and every printed choice's reward is
// pinned through `stone_house_and_alt_ops::apply_e126_tax_collector_round_start`.
//
// Sources: the ledger `card_text` transcription; data/bga-card-specs/
// E126.json `bga.references` — third-party BGA wiki (checked 2026-11-14)
// and the unofficial Revised Edition Compendium v4.1 (checked
// 2026-12-03). No Lookout ruling was needed: the printed text, the spec
// and the test contract agree on trigger, gate and options.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E126 収税官 (Tax Collector).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E126".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundChooseGainIfStoneHouse {
            options: vec![
                (Good::Wood, 2),
                (Good::Clay, 2),
                (Good::Reed, 1),
                (Good::Stone, 1),
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_start_round;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        CardState, PostPlayDestination,
    };
    use crate::engine::action_grant_tests::draft;
    use crate::engine::{Action, Detail};
    use crate::model::{Good, House, Player, Space, Supply};
    use crate::stone_house_and_alt_ops::{
        apply_e126_tax_collector_round_start, HouseMaterial, TaxCollectorChoice,
    };
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "E126";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E126.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E126.json"
    ));

    /// The four printed choices, in printed order.
    fn printed_options() -> Vec<(Good, u32)> {
        vec![
            (Good::Wood, 2),
            (Good::Clay, 2),
            (Good::Reed, 1),
            (Good::Stone, 1),
        ]
    }

    fn owner(house: House) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.house = house;
        player
    }

    /// Runs one production round-start dispatch for a lone E126 owner.
    fn dispatch_round_start(player: &mut Player, round: u8) {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut players = vec![player.clone()];
        let mut cards = CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &BTreeSet::new(),
            &mut BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .expect("E126 round-start dispatch");
        *player = players[0].clone();
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e126_definition_matches_the_ledger_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no individual cost");
        assert_eq!(card.points, 0, "no printed points");
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::StartRoundChooseGainIfStoneHouse {
                options: printed_options(),
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E126 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "収税官");
        assert_eq!(spec["identity"]["name_en"], "Tax Collector");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_start");
        assert_eq!(effect["conditions"][0]["predicate"], "house_is");
        assert_eq!(effect["conditions"][0]["params"]["house"], "stone");
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(
            effect["steps"][0]["params"]["choice"],
            serde_json::json!([
                {"good": "wood", "amount": 2},
                {"good": "clay", "amount": 2},
                {"good": "reed", "amount": 1},
                {"good": "stone", "amount": 1},
            ])
        );
        assert_eq!(
            effect["steps"][0]["params"]["mutually_exclusive"].as_bool(),
            Some(true)
        );
        assert_eq!(effect["optional"].as_bool(), Some(false));
        assert_eq!(effect["frequency"], "once_per_round");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E126 contract JSON");
        let cases: Vec<&str> = contract["cases"]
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(cases, vec!["E126-normal", "E126-not-stone-house"]);
        assert_eq!(
            contract["cases"][0]["action"]["choose_gain"], "wood",
            "E126-normal is the printed first choice"
        );
        assert_eq!(contract["cases"][0]["expected"]["wood_delta"], 2);
    }

    #[test]
    fn e126_is_registered_once_and_playable_in_every_default_pool() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let definition = card_definition();
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("E126 in the default pool");
            assert_eq!(found.kind, CardKind::Occupation);
            assert_eq!(found.cost, definition.cost);
            assert_eq!(found.points, definition.points);
            assert_eq!(found.effects, definition.effects);
            assert_eq!(found.post_play, definition.post_play);
            // No cost and no prerequisite: playable at any round with an
            // empty supply, including before renovating to stone.
            for round in [1, 4, 7, 14] {
                assert!(can_play(&set, found, &Player::new(0, 0), round, 0));
            }
        }
    }

    // ---------------- round-start dispatch ----------------

    /// E126-normal: in a stone house the round-start dispatch grants the
    /// first printed option (2 wood — the deterministic engine default
    /// for a choice the round-start channel cannot pause on), once per
    /// round start.
    #[test]
    fn e126_round_start_grants_two_wood_each_round_in_a_stone_house() {
        let mut player = owner(House::Stone);
        dispatch_round_start(&mut player, 5);
        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
        assert_eq!(player.supply.stone, 0);
        dispatch_round_start(&mut player, 6);
        assert_eq!(player.supply.wood, 4, "one choice per round start");
    }

    /// E126-not-stone-house: wood and clay houses grant nothing.
    #[test]
    fn e126_round_start_grants_nothing_outside_a_stone_house() {
        for house in [House::Wood, House::Clay] {
            let mut player = owner(house);
            dispatch_round_start(&mut player, 5);
            assert_eq!(player.supply.wood, 0, "{house:?} house grants no wood");
            assert_eq!(player.supply.clay, 0, "{house:?} house grants no clay");
            assert_eq!(player.supply.reed, 0, "{house:?} house grants no reed");
            assert_eq!(player.supply.stone, 0, "{house:?} house grants no stone");
        }
    }

    /// Every printed choice pays exactly its printed reward through the
    /// shared ops helper, and only in a stone house.
    #[test]
    fn e126_every_printed_choice_pays_its_reward_in_the_ops_helper() {
        for (choice, good, amount) in [
            (TaxCollectorChoice::Wood2, Good::Wood, 2),
            (TaxCollectorChoice::Clay2, Good::Clay, 2),
            (TaxCollectorChoice::Reed1, Good::Reed, 1),
            (TaxCollectorChoice::Stone1, Good::Stone, 1),
        ] {
            let mut supply = Supply::default();
            assert_eq!(
                apply_e126_tax_collector_round_start(
                    HouseMaterial::Stone,
                    Some(choice),
                    &mut supply,
                ),
                Some((good, amount))
            );
            assert_eq!(supply.get(good), amount);
            assert_eq!(
                apply_e126_tax_collector_round_start(
                    HouseMaterial::Clay,
                    Some(choice),
                    &mut supply,
                ),
                None,
                "a clay house never pays {choice:?}"
            );
            assert_eq!(supply.get(good), amount, "the clay call paid nothing");
        }
        let mut supply = Supply::default();
        assert_eq!(
            apply_e126_tax_collector_round_start(HouseMaterial::Stone, None, &mut supply),
            None,
            "no choice, no gain"
        );
    }

    // ---------------- live game ----------------

    fn played_e126(house: House) -> crate::model::Game {
        let mut game = draft(CARD, 2);
        game.public.players[0].house = house;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("play E126 through Lessons");
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|card| card == CARD));
        game
    }

    fn building_supply(game: &crate::model::Game, seat: usize) -> (u32, u32, u32, u32) {
        let supply = &game.public.players[seat].supply;
        (supply.wood, supply.clay, supply.reed, supply.stone)
    }

    /// Production path: playing E126 and then opening the next round in
    /// a stone house gains 2 wood for the owner only.
    #[test]
    fn e126_next_round_start_after_play_grants_the_owner_only() {
        let mut game = played_e126(House::Stone);
        let owner_before = building_supply(&game, 0);
        let other_before = building_supply(&game, 1);
        game.start_round().expect("open the next round");
        let owner_after = building_supply(&game, 0);
        assert_eq!(owner_after.0, owner_before.0 + 2);
        assert_eq!(owner_after.1, owner_before.1);
        assert_eq!(owner_after.2, owner_before.2);
        assert_eq!(owner_after.3, owner_before.3);
        assert_eq!(
            building_supply(&game, 1),
            other_before,
            "the other household gains nothing"
        );
    }

    /// Production path, negative case: a clay-house owner opening the
    /// next round gains no building resources.
    #[test]
    fn e126_next_round_start_in_a_clay_house_grants_nothing() {
        let mut game = played_e126(House::Clay);
        let owner_before = building_supply(&game, 0);
        game.start_round().expect("open the next round");
        assert_eq!(building_supply(&game, 0), owner_before);
    }
}
