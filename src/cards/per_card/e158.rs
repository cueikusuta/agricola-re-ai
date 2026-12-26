// E158 \u77f3\u6750\u4fdd\u7ba1\u4eba (Stone Custodian) - per-card definition (Issue #3738).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text in data/bga-card-base-ledger.csv, read in
// our own words): occupation, no cost, 0 printed points. At the end of each
// work phase, gain 1 food for each stone accumulation space that currently
// holds stone. Multiple stones on one space count once.
//
// Semantics confirmed against the ledger, data/bga-card-specs/E158.json and
// the test contract data/bga-card-tests/E158.json (one-space / two-spaces /
// none / multiple-stones-one-space). The stone accumulation spaces are the
// Western Quarry (Stage 2) and Eastern Quarry (Stage 4) round-card spaces,
// present in all 1-4 player games per the Lookout Official Rules PDF cited
// in the spec JSON; an unrevealed quarry has no entry in the live
// accumulation snapshot and therefore cannot grant.
//
// Mechanism: the tail variant
// `CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood` rides the
// end-of-work-phase dispatcher (`EventKind::WorkPhaseEnd`). The engine
// threads the live `public.accumulations` snapshot through
// `DispatchContext::accumulations` at that site; the condition scan and the
// handler both count listed spaces holding >= 1 unit and grant 1 food per
// such space. With no stone standing on either quarry the grant is zero.
//
// Sources: ledger row E158 in data/bga-card-base-ledger.csv, spec
// data/bga-card-specs/E158.json, test contract
// data/bga-card-tests/E158.json. Non-official cross-check (accessed
// 2026-12-26): Agricola Unofficial Compendium v4.1 / BGA card wiki English
// list, both recording 1 food per stone accumulation space holding stone at
// the end of each work phase. No official Lookout ruling specific to this
// card was found; the printed ledger text remains authoritative.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for E158 Stone Custodian.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E158".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood {
                spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::card_events::dispatch_work_phase_end_with_accumulations;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::model::{Good, Player, Space};
    use crate::registry::{build_default_registry, EventKind};

    const CARD: &str = "E158";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E158.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E158.json"
    ));

    #[test]
    fn e158_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the card has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood {
                    spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
                    good: Good::Food,
                    amount: 1,
                }
            ]
        );
    }

    #[test]
    fn e158_spec_and_contract_describe_the_work_phase_end_gain() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E158 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_en"], "Stone Custodian");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_work_phase");
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_round");
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(effect["steps"][0]["params"]["good"], "food");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E158 contract JSON");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec![
                "E158-one-space",
                "E158-two-spaces",
                "E158-none",
                "E158-multiple-stones-one-space"
            ]
        );
        assert_eq!(contract["cases"][0]["expected"]["food_delta"], 1);
        assert_eq!(contract["cases"][1]["expected"]["food_delta"], 2);
        assert_eq!(contract["cases"][2]["expected"]["food_delta"], 0);
        assert_eq!(contract["cases"][3]["expected"]["food_delta"], 1);
    }

    #[test]
    fn e158_effect_meta_is_registered_for_work_phase_end() {
        let meta = effect_meta(&card_definition().effects[0]);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(
            meta.tag,
            "end_of_work_phase_gain_per_accumulation_space_with_good"
        );
    }

    #[test]
    fn e158_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect E158 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E158 must join the game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(CARD)
            .expect("E158 must be registered in the default registry");
        assert_eq!(
            registry
                .get_by_external(CARD)
                .expect("E158 must stay catalogued")
                .to_card_definition(),
            card_definition()
        );
        assert!(registry
            .event_candidates(EventKind::WorkPhaseEnd)
            .contains(&card_id));
    }

    /// Drive the production end-of-work-phase dispatcher with the given
    /// live accumulation snapshot and return the owner's food afterwards.
    fn food_after_work_phase_end(western: Option<u32>, eastern: Option<u32>) -> u32 {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec![]],
            undealt: vec![],
        };
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(CARD.to_owned());
        let mut players = vec![owner];
        let mut accumulations = BTreeMap::new();
        if let Some(n) = western {
            accumulations.insert(Space::WesternQuarry, n);
        }
        if let Some(n) = eastern {
            accumulations.insert(Space::EasternQuarry, n);
        }
        let mut card_accumulations = BTreeMap::new();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_work_phase_end_with_accumulations(
            &set,
            &mut cards,
            &mut players,
            &mut card_accumulations,
            &mut improvement_market,
            &mut delayed_well,
            2,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
        )
        .expect("the work-phase-end dispatch resolves");
        assert!(pending.is_none(), "E158 never pauses for a decision");
        players[0].supply.food
    }

    /// E158-one-space: one revealed quarry holding stone grants 1 food.
    #[test]
    fn e158_one_space_grants_one_food_at_work_phase_end() {
        assert_eq!(food_after_work_phase_end(Some(2), None), 1);
        assert_eq!(food_after_work_phase_end(None, Some(1)), 1);
    }

    /// E158-two-spaces: both quarries holding stone grant 2 food.
    #[test]
    fn e158_two_spaces_grant_two_food_at_work_phase_end() {
        assert_eq!(food_after_work_phase_end(Some(1), Some(3)), 2);
    }

    /// E158-none: no stone on any revealed quarry grants nothing.
    #[test]
    fn e158_none_grants_nothing_at_work_phase_end() {
        assert_eq!(food_after_work_phase_end(None, None), 0);
        assert_eq!(food_after_work_phase_end(Some(0), Some(0)), 0);
    }

    /// E158-multiple-stones-one-space: three stones on one quarry still
    /// count as one space, so the grant stays at 1 food.
    #[test]
    fn e158_multiple_stones_on_one_space_count_once() {
        assert_eq!(food_after_work_phase_end(Some(3), Some(0)), 1);
    }

    /// The normal game path: a played E158 in a live game card set pays out
    /// through the engine's own work-phase-end dispatch, and a second
    /// player without the card gains nothing.
    #[test]
    fn e158_pays_through_the_normal_game_path_for_the_owner_only() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3738,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("valid card-enabled game");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        assert_eq!(game.public.round, 1, "with_cards already opened round 1");
        game.public.players[0]
            .played_cards
            .push(CARD.to_owned());
        // Reveal both quarries with stone standing on them at the moment the
        // last worker of the round commits.
        game.public.accumulations.insert(Space::WesternQuarry, 1);
        game.public.accumulations.insert(Space::EasternQuarry, 2);
        game.public.players[0].supply.food = 0;
        game.public.players[1].supply.food = 0;

        // Drive the round's placements through the headless engine path:
        // seat 0 takes the Meeting Place, seat 1 takes Fishing (food-neutral,
        // unlike the Day Laborer space which pays food itself), seat 0
        // takes the Forest, and seat 1 takes the Grain Seeds. Those four
        // placements fill the round-1 quota (two workers per seat), so the
        // engine runs its own work-phase-end dispatch before returning
        // anyone home.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .expect("seat 0 placement resolves");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 placement resolves");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 0 second placement resolves");
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 second placement resolves and ends the work phase");
        assert_eq!(
            game.public.players[0].supply.food, 2,
            "owner gains 1 food per quarry holding stone at work-phase end"
        );
        assert_eq!(
            game.public.players[1].supply.food, 0,
            "a player without E158 gains nothing"
        );
    }
}
