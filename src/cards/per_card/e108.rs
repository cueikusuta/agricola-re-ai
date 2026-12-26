// E108 ブラックベリー農家 (Blackberry Farmer) - per-card definition (Issue #3466).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect summary (ledger card_text / spec JSON): whenever the owner
// builds fences, place 1 food on remaining round spaces, up to the number of
// fences just built, and gain that food at the start of each of those rounds.
//
// Occupation, no goods cost, 0 printed points, no prerequisite, stays in the
// owner's played area. Implemented with:
// - `AfterFenceBuildPlaceFoodOnRoundSpaces { amount: 1 }` at the `WorkerPlaced`
//   After phase: fences built in this event are counted as
//   `current.fences.len() - previous_player.fences.len()` (project decision
//   D-1/D-7 in docs/rule-decisions.md and
//   docs/vocab-design/fence-stable-livestock-six-cards.md; existing
//   `card_events::fences_built_this_event` convention). Sites without a
//   pre-action snapshot, or cards not already in play before the action,
//   fail closed and place nothing. Each fence-building event schedules
//   independently and stacks in `round_space_deliveries`; targets are the
//   next `built` rounds strictly after `current` and `<= 14`.
// - `StartRoundCollectOwnRoundSpace`: pays each placed food marker to its
//   owner at the start of that round (A047/B119 mechanism).
//
// Registered via build.rs auto-collection into `all_per_card_definitions()`,
// which `verified_band_a_cards()` appends to the shared per-card pool. The
// ledger CSV is intentionally untouched by this PR, so spec and ledger
// `implementation_status` both remain `not_started` until the batch CSV step.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E108 ブラックベリー農家 (Blackberry Farmer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E108".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount: 1 },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::{dispatch_after_worker_with_previous, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, verified_band_a_cards, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::model::{Good, Player, RoundSpacePayload, Space};
    use crate::pending::Transition;

    use super::card_definition;

    const CARD: &str = "E108";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E108.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E108.json"
    ));

    fn e108_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn owner_with_card() -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player
    }

    fn add_synthetic_fences(player: &mut Player, count: u32, seed_offset: u8) {
        for i in 0..count {
            let low = seed_offset.saturating_add(i as u8);
            player.fences.insert((low, low.wrapping_add(50)));
        }
    }

    fn run_worker_event(
        set: &CardSet,
        after: Player,
        before: Option<Player>,
        round: u8,
        space: Space,
    ) -> Player {
        let mut players = vec![after];
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food_schedule = BTreeMap::new();
        let result = dispatch_after_worker_with_previous(
            set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            0,
            &used_spaces,
            &mut accumulations,
            &animal_accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut well_food_schedule,
            before,
            None,
            None,
            1,
            Vec::new(),
        );
        let transition = result.expect("after-worker dispatch succeeds");
        assert!(matches!(transition, Transition::Completed));
        assert!(pending.is_none(), "E108 is mandatory and never pauses");
        players.into_iter().next().unwrap()
    }

    fn fire_fence_build(set: &CardSet, built: u32, round: u8) -> Player {
        let before = owner_with_card();
        let mut after = before.clone();
        add_synthetic_fences(&mut after, built, 100);
        run_worker_event(set, after, Some(before), round, Space::Fencing)
    }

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
        .expect("round-start dispatch succeeds");
        *player = players.into_iter().next().unwrap();
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    fn food_payload() -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    }

    fn assert_single_food_markers(player: &Player, expected_rounds: &[u8]) {
        assert_eq!(marked_rounds(player), expected_rounds);
        for round in expected_rounds {
            let entries = &player.round_space_deliveries[round];
            assert_eq!(
                entries.len(),
                1,
                "round {round} must carry exactly one food marker"
            );
            assert_eq!(entries[0].card_id, CARD);
            assert_eq!(entries[0].payload, food_payload());
            assert!(entries[0].action.is_none());
        }
    }

    #[test]
    fn e108_definition_matches_printed_card_and_spec() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount: 1 },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E108 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "after_fence_build");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E108 contract JSON");
        let contract_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            contract_ids,
            vec![
                "E108-three-fences-place-three-food",
                "E108-one-fence-place-one-food",
                "E108-fences-exceed-remaining-rounds",
            ]
        );
    }

    #[test]
    fn e108_joins_the_shared_per_card_pool_exactly_once() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect e108.rs exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the shared per-card pool must contain E108 once"
        );
        let registered = crate::cards::card_definition(CARD).expect("E108 in the default registry");
        assert_eq!(registered, card_definition());
    }

    #[test]
    fn e108_three_fences_place_three_food_on_remaining_rounds() {
        let set = e108_set();
        let mut player = fire_fence_build(&set, 3, 4);
        // Standing fences before the action do not inflate the count, and
        // placing food from the general supply does not spend stock food.
        assert_eq!(player.supply.food, 0);
        assert_single_food_markers(&player, &[5, 6, 7]);

        collect_round(&set, &mut player, 4);
        assert_eq!(player.supply.food, 0, "the current round never collects");
        collect_round(&set, &mut player, 5);
        assert_eq!(player.supply.food, 1);
        collect_round(&set, &mut player, 6);
        assert_eq!(player.supply.food, 2);
        collect_round(&set, &mut player, 7);
        assert_eq!(player.supply.food, 3);
        assert!(player.round_space_deliveries.is_empty());
    }

    #[test]
    fn e108_one_fence_places_only_one_food() {
        let set = e108_set();
        let mut player = fire_fence_build(&set, 1, 5);
        assert_single_food_markers(&player, &[6]);

        collect_round(&set, &mut player, 6);
        assert_eq!(player.supply.food, 1);
        assert!(player.round_space_deliveries.is_empty());
    }

    #[test]
    fn e108_fences_exceed_remaining_rounds_place_only_remaining_spaces() {
        let set = e108_set();
        let mut player = fire_fence_build(&set, 4, 12);
        assert_single_food_markers(&player, &[13, 14]);

        collect_round(&set, &mut player, 13);
        assert_eq!(player.supply.food, 1);
        collect_round(&set, &mut player, 14);
        assert_eq!(player.supply.food, 2);
        assert!(player.round_space_deliveries.is_empty());

        // Final round: no unstarted round space exists, so nothing is placed.
        let last_round = fire_fence_build(&set, 3, 14);
        assert!(last_round.round_space_deliveries.is_empty());
        assert_eq!(last_round.supply.food, 0);
    }

    #[test]
    fn e108_does_not_fire_without_new_fences_snapshot_or_prior_ownership() {
        let set = e108_set();

        // Zero fences built in the action (even with 4 standing fences).
        let mut before_zero = owner_with_card();
        add_synthetic_fences(&mut before_zero, 4, 10);
        let after_zero = before_zero.clone();
        let zero = run_worker_event(&set, after_zero, Some(before_zero), 4, Space::Fencing);
        assert!(zero.round_space_deliveries.is_empty());

        // Missing pre-action snapshot fails closed.
        let mut after_no_snapshot = owner_with_card();
        add_synthetic_fences(&mut after_no_snapshot, 3, 100);
        let no_snapshot = run_worker_event(&set, after_no_snapshot, None, 4, Space::Fencing);
        assert!(no_snapshot.round_space_deliveries.is_empty());

        // Card entered play only during this action (not in previous snapshot).
        let prev_without_card = Player::new(0, 0);
        let mut after_new_play = owner_with_card();
        add_synthetic_fences(&mut after_new_play, 2, 100);
        let new_play = run_worker_event(
            &set,
            after_new_play,
            Some(prev_without_card),
            4,
            Space::Fencing,
        );
        assert!(new_play.round_space_deliveries.is_empty());
    }

    #[test]
    fn e108_separate_fence_build_events_stack_and_pay_each_marker() {
        let set = e108_set();
        let before = owner_with_card();
        let mut after_first = before.clone();
        add_synthetic_fences(&mut after_first, 2, 100);
        let mut player =
            run_worker_event(&set, after_first, Some(before.clone()), 3, Space::Fencing);
        assert_single_food_markers(&player, &[4, 5]);

        // A second, separate fence-building event schedules independently;
        // overlapping target rounds keep separate delivery entries (2 entries
        // on each of rounds 4 and 5).
        let mut after_second = player.clone();
        add_synthetic_fences(&mut after_second, 2, 120);
        player = run_worker_event(&set, after_second, Some(player.clone()), 3, Space::Fencing);
        assert_eq!(marked_rounds(&player), vec![4, 5]);
        assert_eq!(player.round_space_deliveries[&4].len(), 2);
        assert_eq!(player.round_space_deliveries[&5].len(), 2);
        for entries in player.round_space_deliveries.values() {
            for entry in entries {
                assert_eq!(entry.card_id, CARD);
                assert_eq!(entry.payload, food_payload());
            }
        }

        collect_round(&set, &mut player, 4);
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.round_space_deliveries[&5].len(), 2);
        collect_round(&set, &mut player, 5);
        assert_eq!(
            player.supply.food, 4,
            "2 + 2 markers collected at round starts 4 and 5"
        );
        assert!(player.round_space_deliveries.is_empty());
    }

    #[test]
    fn e108_engine_play_then_fencing_action_schedules_round_space_food() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, RoundCard, Tile};

        let mut set = crate::cards::verified_basic_card_set(2)
            .expect("verified 2-player set for engine scenario");
        set.definitions.retain(|card| card.id != CARD);
        set.definitions.push(card_definition());

        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == crate::cards::CardKind::Occupation && hand0.len() < 7 && card.id != CARD
            {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == crate::cards::CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == crate::cards::CardKind::MinorImprovement
                && hand1.len() < 7
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == crate::cards::CardKind::Occupation
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("E108 scenario game setup");

        // Reveal Fencing in round 2 (a034 fixture convention).
        game.hidden_round_deck
            .retain(|card| *card != RoundCard::Fencing);
        game.hidden_round_deck.push(RoundCard::Fencing);

        // Round 1: seat 0 plays E108 at Lessons, then both seats finish workers.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing E108 occupation succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));

        for (space, detail) in [
            (Space::DayLaborer, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
        ] {
            game.apply(Action { space, detail })
                .expect("round 1 filler action succeeds");
        }
        assert_eq!(game.public.round, 2, "round 2 opened");
        assert_eq!(game.public.active_player, 0);
        assert!(
            game.public.players[0].round_space_deliveries.is_empty(),
            "playing the card itself places no food"
        );

        // Round 2: seat 0 builds one single-cell pasture (4 fence segments).
        game.public.players[0].supply.wood = 20;
        assert!(matches!(game.public.players[0].farm[14].tile, Tile::Empty));
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![14]],
            },
        })
        .expect("building a single-cell pasture is legal");

        let owner = &game.public.players[0];
        assert_eq!(owner.fences.len(), 4, "4 fence segments were built");
        assert_single_food_markers(owner, &[3, 4, 5, 6]);
        assert_eq!(
            owner.supply.food, food_before,
            "scheduled food comes from the general supply, not stock payment"
        );
    }
}
