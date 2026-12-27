// D044 森の井戸 (Forest Well) - per-card definition (Issue #3065, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed shape (ledger row D044 in data/bga-card-base-ledger.csv, the
// authoritative source for this card): a minor improvement costing 1 stone
// and 1 food, worth 1 point, playable only with 2 occupations. On play, 1
// food is placed on each of the upcoming round spaces, up to the number of
// wood in the owner's supply; at the start of each of those rounds, take
// that food. The wood is only counted, never spent.
//
// Which rounds: docs/rule-decisions.md (D-deck entry) and the review note in
// data/bga-card-specs/D044.json (Unofficial Compendium v4.1, a secondary
// source) fix them as the consecutive rounds right after the play round, one
// per wood, up to round 14, with no choice by the player.
//
// Existing vocabulary covers the whole effect: OnPlayPlaceOnRoundSpaces with
// DynamicNextN { WoodInSupply } plus StartRoundCollectOwnRoundSpace — the
// same pair D045 羊の井戸 uses with a different count source — so no new
// engine ops are needed. The ledger and the spec JSON keep
// implementation_status not_started; scripts/validate_bga_card_specs.py
// requires spec == ledger, so the status flip is left to the batch step that
// owns the ledger CSV.
//
// `src/d_well_and_truffle_ops.rs::forest_well_food_rounds` predates this
// definition and stays as-is; the definition does not call it.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundCountSource,
    RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D044 森の井戸 (Forest Well).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D044".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Stone, 1), (Good::Food, 1)],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::DynamicNextN {
                    source: RoundCountSource::WoodInSupply,
                },
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardDefinition, CardEffect,
        CardKind, CardRequirement, CardSet, PostPlayDestination, RoundCountSource,
        RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "D044";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D044.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D044.json"
    ));

    const FOOD: RoundSpacePayload = RoundSpacePayload::Good {
        good: Good::Food,
        amount: 1,
    };

    // Effect-free occupations that only exist to satisfy the prerequisite.
    const OCCUPATIONS: [&str; 2] = ["TEST-OCC-1", "TEST-OCC-2"];

    fn d044_set() -> CardSet {
        let mut definitions = vec![card_definition()];
        for id in OCCUPATIONS {
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        CardSet { definitions }
    }

    /// A player with the two prerequisite occupations already in the played
    /// area, the printed stock, and `wood` wood for the count source.
    fn owner_with_occupations(wood: u32, stone: u32, food: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.supply.wood = wood;
        player.supply.stone = stone;
        player.supply.food = food;
        player
            .played_cards
            .extend(OCCUPATIONS.iter().map(|id| (*id).to_owned()));
        player
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d044_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Stone, 1), (Good::Food, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::DynamicNextN {
                        source: RoundCountSource::WoodInSupply,
                    },
                    payloads: vec![FOOD],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D044 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                { "good": "stone", "amount": 1 },
                { "good": "food", "amount": 1 }
            ])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(
            spec["play"]["prerequisites"][0]["params"]["note"], "職業2",
            "the printed 2-occupation prerequisite"
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D044 contract");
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
        assert!(
            contract.contains(&"D044-cost-prereq"),
            "D044-cost-prereq must stay"
        );
    }

    // Issue #3065 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d044_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which the collected game set chains: the
    // registered game set must therefore contain D044 at every count.
    #[test]
    fn d044_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D044 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Stone, 1), (Good::Food, 1)]);
            assert_eq!(card.points, 1);
        }
    }

    // ---------------- play legality ----------------

    /// The printed cost is 1 stone + 1 food and the printed prerequisite is
    /// 2 occupations.
    #[test]
    fn d044_needs_stone_food_and_two_occupations() {
        let set = d044_set();
        let card = set.definition(CARD).expect("D044 in the test set");

        let mut player = Player::new(0, 0);
        player.supply.stone = 1;
        player.supply.food = 1;
        player.played_cards.push(OCCUPATIONS[0].to_owned());
        assert!(!can_play(&set, card, &player, 1, 0), "1 occupation");
        player.played_cards.push(OCCUPATIONS[1].to_owned());
        assert!(can_play(&set, card, &player, 1, 0), "2 occupations");
        assert!(can_play(&set, card, &player, 14, 0), "round 14 is legal");

        player.supply.stone = 0;
        assert!(!can_play(&set, card, &player, 1, 0), "stone is required");
        player.supply.stone = 1;
        player.supply.food = 0;
        assert!(!can_play(&set, card, &player, 1, 0), "food is required");
    }

    // ---------------- dispatch harness (D045 shape) ----------------

    /// Pays the printed `def.cost` and runs the on-play dispatch for a
    /// single player. The player must already satisfy the prerequisite.
    fn play_card_in_round(
        set: &CardSet,
        player: &mut Player,
        card_id: &str,
        round: u8,
    ) -> Result<(), String> {
        let def = set
            .definition(card_id)
            .ok_or_else(|| format!("missing card {card_id}"))?;
        if !can_play(set, def, player, round, 0) {
            return Err(format!("cannot play {card_id}"));
        }
        for &(good, amount) in &def.cost {
            let cur = player.supply.get(good);
            player.supply.set(good, cur - amount);
        }
        player.played_cards.push(card_id.to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false,
        )?;
        *player = players.into_iter().next().unwrap();
        Ok(())
    }

    /// Runs the round-start automatic collection for a single player.
    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    fn assert_food_marking(player: &Player, round: u8) {
        let deliveries = player
            .round_space_deliveries
            .get(&round)
            .unwrap_or_else(|| panic!("round {round} must be marked"));
        assert_eq!(deliveries.len(), 1, "one delivery on round {round}");
        assert_eq!(deliveries[0].payload, FOOD, "round {round} carries 1 food");
        assert_eq!(deliveries[0].card_id, CARD);
    }

    // ---------------- placement and collection ----------------

    /// One food per wood in supply at play time, on the consecutive rounds
    /// right after the play round, capped at round 14 with no player choice.
    #[test]
    fn d044_places_one_food_per_wood_up_to_round_14() {
        let set = d044_set();
        let cases: [(u8, u32, &[u8]); 5] = [
            (5, 0, &[]),
            (5, 3, &[6, 7, 8]),
            (12, 10, &[13, 14]),
            (14, 5, &[]),
            (1, 20, &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]),
        ];
        for (round, wood, expected) in cases {
            let mut player = owner_with_occupations(wood, 1, 1);
            play_card_in_round(&set, &mut player, CARD, round)
                .unwrap_or_else(|err| panic!("round {round}, {wood} wood: {err}"));
            assert_eq!(
                marked_rounds(&player),
                expected,
                "round {round}, {wood} wood"
            );
            assert_eq!(player.supply.wood, wood, "the wood is counted, not spent");
            for round in expected {
                assert_food_marking(&player, *round);
            }
        }
    }

    /// 「これらのラウンドのはじめにその食料を得る」: each placed food is
    /// collected at the start of its own round. Losing wood afterwards does
    /// not take placed food back.
    #[test]
    fn d044_collects_each_food_at_the_start_of_its_round() {
        let set = d044_set();
        let mut player = owner_with_occupations(2, 1, 1);
        play_card_in_round(&set, &mut player, CARD, 4).unwrap();
        assert_eq!(marked_rounds(&player), vec![5, 6]);

        player.supply.wood = 0;
        collect_round(&set, &mut player, 5);
        assert_eq!(player.supply.food, 1);
        collect_round(&set, &mut player, 6);
        assert_eq!(player.supply.food, 2);
        collect_round(&set, &mut player, 7);
        assert_eq!(player.supply.food, 2, "nothing is left to collect");
        assert!(player.round_space_deliveries.is_empty());
    }

    // ---------------- engine production path ----------------

    /// Engine production path (D045's proven fixture shape): fixed 7+7
    /// hands per seat, D044 played from seat 0's hand through the Meeting
    /// Place action with the prerequisite occupations in play, then finish
    /// round 1 and receive the first food as round 2 opens.
    #[test]
    fn d044_production_play_pays_cost_and_collects_in_round_2() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != CARD {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        // Move the prerequisite occupations out of the undealt pile: they
        // enter the owner's played area directly below, and the round-end
        // full validation rejects a card that sits in two zones.
        set.definitions.extend(
            d044_set()
                .definitions
                .into_iter()
                .filter(|card| card.id != CARD),
        );

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("D044 scenario game setup");
        game.cards
            .undealt
            .retain(|id| !OCCUPATIONS.contains(&id.as_str()));

        let owner = &mut game.public.players[0];
        owner.supply.stone = 1;
        owner.supply.food = 1;
        owner.supply.wood = 2;
        owner
            .played_cards
            .extend(OCCUPATIONS.iter().map(|id| (*id).to_owned()));

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D044 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, 0, "the stone is paid");
        assert_eq!(owner.supply.food, 0, "the food cost is paid");
        assert_eq!(owner.supply.wood, 2, "the wood is counted, not spent");
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "D044 stays in the played area"
        );
        assert_eq!(marked_rounds(owner), vec![2, 3]);

        // Finish round 1 (2 players x 2 workers): the remaining three
        // actions belong to the other seats and stay effect-free here.
        for space in [Space::DayLaborer, Space::Forest, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("finishing round 1 should succeed");
        }

        assert_eq!(game.public.round, 2);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 1, "round 2 start pays 1 food");
        assert_eq!(marked_rounds(owner), vec![3]);
    }
}
