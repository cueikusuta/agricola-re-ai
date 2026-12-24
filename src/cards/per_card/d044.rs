// D044 森の井戸 (Forest Well) - per-card definition (Issue #3065, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Source of truth: data/bga-card-base-ledger.csv row D044 (card_text, cost,
// prerequisite). Summary in our own words: a minor improvement costing 1 stone
// and 1 food, needing 2 occupations, worth 1 point. On play, 1 food goes on
// each of the next round spaces, at most as many as the wood in the owner's
// stock; each food is taken at the start of its round.
//
// Which rounds: docs/rule-decisions.md (D-deck entry) and the review note in
// data/bga-card-specs/D044.json (Unofficial Compendium v4.1, a secondary
// source) fix them as the consecutive rounds right after the play round, one
// per wood, up to round 14, with no choice by the player. The wood is only
// counted, never spent.
//
// Existing vocabulary covers the whole effect: OnPlayPlaceOnRoundSpaces with
// DynamicNextN { WoodInSupply } plus StartRoundCollectOwnRoundSpace. The spec
// JSON still lists the effect as unresolved for lack of vocabulary; Issue
// #3065 keeps the spec JSON out of scope, as does the ledger status column.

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
        all_per_card_definitions, can_play, CardDefinition, CardKind, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};
    use std::collections::{BTreeMap, BTreeSet};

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

    /// Runs the on-play dispatch for one player whose play is already
    /// committed (card in the played area), as in the B044 harness.
    fn play_in_round(set: &CardSet, player: &mut Player, round: u8) {
        // Dispatch re-checks the prerequisite and skips the guarded placement
        // without it, so the player needs both occupations in play.
        player
            .played_cards
            .extend(OCCUPATIONS.iter().map(|id| (*id).to_owned()));
        player.played_cards.push("D044".to_owned());
        let mut cards = CardState::default();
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
            "D044",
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
        )
        .expect("D044 on-play dispatch");
        *player = players.into_iter().next().unwrap();
    }

    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState::default();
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
        .expect("D044 round-start dispatch");
        *player = players.into_iter().next().unwrap();
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    #[test]
    fn d044_definition_matches_the_ledger_and_is_registered() {
        let card = card_definition();
        assert_eq!(card.id, "D044");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Stone, 1), (Good::Food, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(all_per_card_definitions()
            .iter()
            .any(|definition| definition == &card));
    }

    #[test]
    fn d044_cost_and_two_occupation_prerequisite() {
        let contract: serde_json::Value =
            serde_json::from_str(TESTS).expect("D044 contract JSON");
        assert_eq!(contract["cases"][0]["id"], "D044-cost-prereq");
        assert_eq!(contract["cases"][0]["expected"]["can_play"], true);

        let set = d044_set();
        let card = set.definition("D044").expect("D044 in the test set");
        let mut player = Player::new(0, 0);
        player.supply.stone = 1;
        player.supply.food = 1;
        player.played_cards.push(OCCUPATIONS[0].to_owned());
        assert!(!can_play(&set, card, &player, 1, 0), "1 occupation");
        player.played_cards.push(OCCUPATIONS[1].to_owned());
        assert!(can_play(&set, card, &player, 1, 0), "2 occupations, no wood");
        player.supply.stone = 0;
        assert!(!can_play(&set, card, &player, 1, 0), "stone is required");
        player.supply.stone = 1;
        player.supply.food = 0;
        assert!(!can_play(&set, card, &player, 1, 0), "food is required");
    }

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
            let mut player = Player::new(0, 0);
            player.supply.wood = wood;
            play_in_round(&set, &mut player, round);
            assert_eq!(
                marked_rounds(&player),
                expected,
                "round {round}, {wood} wood"
            );
            assert_eq!(player.supply.wood, wood, "wood is counted, not spent");
            assert_eq!(player.supply.food, 0, "nothing is gained on play");
            for deliveries in player.round_space_deliveries.values() {
                assert_eq!(deliveries.len(), 1);
                assert_eq!(deliveries[0].card_id, "D044");
                assert_eq!(deliveries[0].payload, FOOD);
            }
        }
    }

    #[test]
    fn d044_collects_each_food_at_the_start_of_its_round() {
        let set = d044_set();
        let mut player = Player::new(0, 0);
        player.supply.wood = 2;
        play_in_round(&set, &mut player, 4);
        // Losing wood afterwards does not take placed food back.
        player.supply.wood = 0;
        collect_round(&set, &mut player, 5);
        assert_eq!(player.supply.food, 1);
        collect_round(&set, &mut player, 6);
        assert_eq!(player.supply.food, 2);
        collect_round(&set, &mut player, 7);
        assert_eq!(player.supply.food, 2);
        assert!(player.round_space_deliveries.is_empty());
    }

    /// Engine path: play from hand through Meeting Place, pay the cost, then
    /// finish round 1 and receive the first food as round 2 opens.
    #[test]
    fn d044_production_play_pays_cost_and_collects_in_round_2() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.retain(|card| card.id != "D044");
        set.definitions.push(card_definition());
        let pick = |kind: CardKind, skip: usize| -> Vec<String> {
            set.definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "D044")
                .skip(skip)
                .take(7)
                .map(|card| card.id.clone())
                .collect()
        };
        let mut hand0 = vec!["D044".to_owned()];
        hand0.extend(pick(CardKind::MinorImprovement, 0).into_iter().take(6));
        hand0.extend(pick(CardKind::Occupation, 0));
        let mut hand1 = pick(CardKind::MinorImprovement, 7);
        hand1.extend(pick(CardKind::Occupation, 7));
        set.definitions.extend(
            d044_set()
                .definitions
                .into_iter()
                .filter(|card| card.id != "D044"),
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
        // Move the prerequisite occupations out of the undealt pile: the
        // round-end full validation rejects a card that sits in two zones.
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
                card_id: "D044".to_owned(),
            },
        })
        .expect("playing D044 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, 0);
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.supply.wood, 2);
        assert!(owner.played_cards.iter().any(|id| id == "D044"));
        assert_eq!(marked_rounds(owner), vec![2, 3]);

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
