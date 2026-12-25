// C163 素材運び (Material Deliveryman) - per-card definition (Issue #3499).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger data/bga-card-base-ledger.csv C163, spec
// data/bga-card-specs/C163.json review.status=bga_checked):
//   いずれかのプレイヤー（あなたも含む）が累積スペースから5/6/7/8以上の品物を
//   取るたび、共通のストックから木材/レンガ/葦/石材1を得る。
// Whenever ANY player (including the owner) takes 5/6/7/8+ goods from an
// accumulation space, the owner gains 1 wood/clay/reed/stone from the general
// supply. 'Goods' includes building resources, food and animals.
//
// Cost: none. Points: 0. Post-play: played_area. 4-player eligible.
//
// Mechanism: CardEffect::AfterAnyTakeAccumulationCountGain with descending
// AtLeast tiers, resolved by the dedicated after-worker any-player scan
// `dispatch_after_any_take_accumulation_count_gain` in
// src/card_events/dispatch.rs, using the pre-event accumulation snapshot
// (snapshot=before_event). Only the single highest matching tier pays.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C163 素材運び (Material Deliveryman).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C163".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterAnyTakeAccumulationCountGain {
            tiers: vec![
                (8, vec![(Good::Stone, 1)]),
                (7, vec![(Good::Reed, 1)]),
                (6, vec![(Good::Clay, 1)]),
                (5, vec![(Good::Wood, 1)]),
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::model::{Good, Player, Space};
    use crate::registry::build_default_registry;
    use std::collections::{BTreeMap, BTreeSet};

    const C163: &str = "C163";

    fn c163_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn owner_with_c163() -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(C163.to_owned());
        player
    }

    fn total_goods(player: &Player) -> u32 {
        [
            Good::Wood,
            Good::Clay,
            Good::Reed,
            Good::Stone,
            Good::Food,
            Good::Grain,
            Good::Vegetable,
        ]
        .iter()
        .map(|good| player.supply.get(*good))
        .sum()
    }

    // Runs the real after-worker dispatcher with the pre-event accumulation
    // snapshots, after the used space has been emptied by the take action.
    fn after_take(
        set: &CardSet,
        actor: usize,
        space: Space,
        previous_goods: Option<&BTreeMap<Space, u32>>,
        previous_animals: Option<&BTreeMap<Space, u32>>,
        players: &mut [Player],
    ) {
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food = BTreeMap::new();
        dispatch_after_worker_with_previous(
            set,
            actor,
            space,
            None,
            &mut cards,
            players,
            &mut market,
            &mut well,
            1,
            0,
            &BTreeSet::new(),
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_food,
            None,
            previous_goods,
            previous_animals,
            1,
            Vec::new(),
        )
        .expect("after-worker dispatch must succeed");
    }

    #[test]
    fn c163_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, C163);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterAnyTakeAccumulationCountGain {
                tiers: vec![
                    (8, vec![(Good::Stone, 1)]),
                    (7, vec![(Good::Reed, 1)]),
                    (6, vec![(Good::Clay, 1)]),
                    (5, vec![(Good::Wood, 1)]),
                ],
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c163_is_collected_by_the_generated_per_card_registration() {
        assert!(
            all_per_card_definitions()
                .iter()
                .any(|card| card.id == C163),
            "auto-collected by build.rs from src/cards/per_card/c163.rs"
        );
        assert!(
            verified_band_c_cards().iter().any(|card| card.id == C163),
            "chained into verified_band_c_cards (C-prefixed per-card ids)"
        );
        let registry = build_default_registry().expect("default registry must build");
        assert!(
            registry.card_id(C163).is_some(),
            "present in the default registry catalog"
        );
        assert!(
            card_set_for_game(4, true).definition(C163).is_some(),
            "in the 4-player deal pool (spec eligibility 4:yes)"
        );
    }

    #[test]
    fn c163_threshold_tiers_map_to_wood_clay_reed_stone_from_general_stock() {
        let set = c163_set();
        for (taken, expected) in [
            (5, Good::Wood),
            (6, Good::Clay),
            (7, Good::Reed),
            (8, Good::Stone),
            (9, Good::Stone),
        ] {
            let mut players = vec![owner_with_c163(), Player::new(0, 0)];
            let before_owner = total_goods(&players[0]);
            let before_actor = total_goods(&players[1]);
            let mut previous_goods = BTreeMap::new();
            previous_goods.insert(Space::Forest, taken);
            after_take(
                &set,
                1,
                Space::Forest,
                Some(&previous_goods),
                None,
                &mut players,
            );
            assert_eq!(
                total_goods(&players[0]) - before_owner,
                1,
                "taken={taken}: exactly one good from the general supply"
            );
            for good in [
                Good::Wood,
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(
                    players[0].supply.get(good),
                    usize::from(good == expected) as u32,
                    "taken={taken}: only {expected:?} is granted (single highest tier)"
                );
            }
            assert_eq!(
                total_goods(&players[1]),
                before_actor,
                "taken={taken}: the acting player receives no bonus"
            );
        }
    }

    #[test]
    fn c163_triggers_for_any_player_including_the_owner_and_multiple_owners() {
        let set = c163_set();
        let mut previous_goods = BTreeMap::new();
        previous_goods.insert(Space::Forest, 5);

        // The owner's own take triggers the card (the 5 wood from the action
        // itself is paid by the core action, outside this after-worker scan).
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        after_take(
            &set,
            0,
            Space::Forest,
            Some(&previous_goods),
            None,
            &mut players,
        );
        assert_eq!(
            players[0].supply.get(Good::Wood),
            1,
            "the owner's own take grants 1 wood from C163 (あなたも含む)"
        );
        assert_eq!(players[1].supply.get(Good::Wood), 0);

        // Every owner of C163 benefits when another player takes the goods.
        let mut players = vec![owner_with_c163(), owner_with_c163()];
        after_take(
            &set,
            0,
            Space::Forest,
            Some(&previous_goods),
            None,
            &mut players,
        );
        assert_eq!(
            players[0].supply.get(Good::Wood),
            1,
            "acting owner also gets their own C163 bonus"
        );
        assert_eq!(
            players[1].supply.get(Good::Wood),
            1,
            "other owner gets 1 wood from the general supply"
        );
    }

    #[test]
    fn c163_does_not_trigger_below_threshold_or_outside_accumulation_spaces() {
        let set = c163_set();
        // 4 goods is below the 5 threshold.
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        let mut previous_goods = BTreeMap::new();
        previous_goods.insert(Space::Forest, 4);
        after_take(
            &set,
            1,
            Space::Forest,
            Some(&previous_goods),
            None,
            &mut players,
        );
        assert_eq!(total_goods(&players[0]), 0, "4 < 5 grants nothing");

        // A non-accumulation space with a stale snapshot does not qualify.
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        let mut previous_goods = BTreeMap::new();
        previous_goods.insert(Space::Fencing, 5);
        after_take(
            &set,
            1,
            Space::Fencing,
            Some(&previous_goods),
            None,
            &mut players,
        );
        assert_eq!(total_goods(&players[0]), 0, "non-accumulation space");

        // Without the pre-event snapshot the scan fails closed.
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        after_take(&set, 1, Space::Forest, None, None, &mut players);
        assert_eq!(total_goods(&players[0]), 0, "missing snapshot");
    }

    #[test]
    fn c163_counts_food_and_animals_as_goods_from_accumulation_spaces() {
        let set = c163_set();
        // Food accumulation: 5 food -> 1 wood.
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        let mut previous_goods = BTreeMap::new();
        previous_goods.insert(Space::Fishing, 5);
        after_take(
            &set,
            1,
            Space::Fishing,
            Some(&previous_goods),
            None,
            &mut players,
        );
        assert_eq!(players[0].supply.get(Good::Wood), 1);
        assert_eq!(players[0].supply.get(Good::Food), 0);

        // Animal accumulation: 6 animals -> 1 clay.
        let mut players = vec![owner_with_c163(), Player::new(0, 0)];
        let mut previous_animals = BTreeMap::new();
        previous_animals.insert(Space::SheepMarket, 6);
        after_take(
            &set,
            1,
            Space::SheepMarket,
            None,
            Some(&previous_animals),
            &mut players,
        );
        assert_eq!(players[0].supply.get(Good::Clay), 1);
        assert_eq!(total_goods(&players[0]), 1);
    }
}
