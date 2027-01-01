// E010 Straw Hat - per-card definition (Issue #3605).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (ledger card_text in data/bga-card-base-ledger.csv, read in
// our own words): minor improvement, cost 1 reed, 0 printed points, no
// prerequisite. At the end of the work phases of rounds 3 and 6, move
// your person from the Farmland action space onto an unoccupied action
// space and take that action, or gain 1 food.
//
// Mechanism: the tail variant
// `CardEffect::ReturningHomeStrawHatRelocateOrFood`. At the
// ReturningHomeStart stage (just before the returning-home phase, after
// the ordinary work-phase-end dispatch) the returning-home machinery
// offers the owner, when the owner's own person stands on Farmland in
// round 3 or 6, the currently unoccupied action spaces, the food
// alternative, or decline (ReturningHomeOp::RelocateFarmlandWorkerOrFood,
// the D051 Archway shape). Accepting a target relocates the same person
// with worker_relocation MoveAndVacate (ignore_occupancy=false) and
// executes the target space once without consuming a second worker;
// option 0 grants 1 food and leaves the person on Farmland; declining
// grants nothing. Other rounds, no owner person on Farmland, and the
// unplayed case never offer. The one-shot headless path declines.
//
// Sources: ledger row E010 card_text (primary); data/bga-card-specs/E010.json
// and data/bga-card-tests/E010.json. Non-official cross-check (accessed
// 2026-12-27): third-party BGA wiki card list (agricola.cloudfree.jp)
// records the identical English text ("At the end of the work phases of
// rounds 3 and 6, you can move your person from the Farmland action space
// to an unoccupied action space and take that action, or get 1 food");
// the warehouse compendium Large Sunhat entry (agricola.no) corroborates
// the round 3/6 Farmland-relocation-or-food shape. No official Lookout
// ruling specific to this card was found; the printed ledger text
// remains authoritative.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E010 Straw Hat.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E010".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![CardEffect::ReturningHomeStrawHatRelocateOrFood],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    const CARD: &str = "E010";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/E010.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/E010.json"));

    #[test]
    fn e010_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, vec![CardEffect::ReturningHomeStrawHatRelocateOrFood]);
    }

    #[test]
    fn e010_spec_and_contract_describe_the_round_3_6_farmland_offer() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E010 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_en"], "Straw Hat");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "reed");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_work_phase");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["conditions"][0]["predicate"], "round_in");
        assert_eq!(effect["conditions"][0]["params"]["values"], serde_json::json!([3, 6]));
        assert_eq!(effect["conditions"][1]["predicate"], "worker_on_space");
        assert_eq!(effect["conditions"][1]["params"]["space"], "farmland");

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E010 contract JSON");
        let cases: Vec<&str> = contract["cases"].as_array().expect("contract cases").iter().map(|case| case["id"].as_str().expect("case id")).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"].as_array().expect("spec ids").iter().map(|id| id.as_str().expect("spec id")).collect();
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(cases, vec!["E010-move", "E010-food", "E010-round4"]);
        assert_eq!(contract["cases"][0]["expected"]["person_moved"], true);
        assert_eq!(contract["cases"][1]["expected"]["food_delta"], 1);
        assert_eq!(contract["cases"][2]["expected"]["food_delta"], 0);
    }

    #[test]
    fn e010_effect_meta_is_registered() {
        use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
        let meta = effect_meta(&card_definition().effects[0]);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(meta.tag, "returning_home_straw_hat_relocate_or_food");
    }

    #[test]
    fn e010_is_collected_once_and_registered() {
        assert_eq!(all_per_card_definitions().iter().filter(|card| card.id == CARD).count(), 1, "build.rs must collect E010 exactly once");
        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry.card_id(CARD).expect("E010 must be registered in the default registry");
        assert_eq!(registry.get_by_external(CARD).expect("E010 must stay catalogued").to_card_definition(), card_definition());
        let _ = card_id;
    }

    fn e010_game(round: u8, played: bool) -> Game {
        let mut game = Game::with_cards(Config { players: 2, seed: 3605, additional_action_space_enabled: false }, card_set_for_game(2, true)).expect("valid card-enabled game");
        for hand in game.cards.hands.iter_mut() { hand.retain(|id| id != CARD); }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        // `Game::validate` requires revealed.len() == round and
        // revealed + hidden partition of the 14 round cards. Reveal by
        // popping the hidden deck exactly like `start_round` does, so the
        // stage-order prefix and the partition stay exact.
        // A fresh game already revealed round 1 via its first
        // `start_round`, so only rounds 2.. need further reveals.
        while (game.public.revealed.len() as u8) < round {
            let card = game.hidden_round_deck.pop().expect("round cards available");
            game.public.revealed.push(card);
        }
        game.public.round = round;
        assert_eq!(game.public.revealed.len(), usize::from(round), "revealed count matches round");
        assert_eq!(game.public.revealed.len() + game.hidden_round_deck.len(), 14, "round deck partition stays exact");
        if played { game.public.players[0].played_cards.push(CARD.to_owned()); }
        game
    }

    fn offer_candidates(game: &Game) -> Vec<Space> {
        let pending = game.pending().expect("straw hat offer pending");
        match &pending.kind {
            PendingKind::Custom { payload, .. } => serde_json::from_value(payload.get("candidate_spaces").cloned().unwrap_or(serde_json::Value::Null)).unwrap_or_default(),
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    fn fill_round_with_farmland(game: &mut Game, owner_on_farmland: bool) -> Transition {
        if owner_on_farmland {
            game.apply(Action { space: Space::Farmland, detail: Detail::Plow { cell: 2 } }).expect("seat 0 Farmland placement resolves");
        } else {
            game.apply(Action { space: Space::Forest, detail: Detail::None }).expect("seat 0 Forest placement resolves");
        }
        game.apply(Action { space: Space::ClayPit, detail: Detail::None }).expect("seat 1 placement resolves");
        if owner_on_farmland {
            game.apply(Action { space: Space::Forest, detail: Detail::None }).expect("seat 0 second placement resolves");
        } else {
            game.apply(Action { space: Space::GrainSeeds, detail: Detail::None }).expect("seat 0 second placement resolves");
        }
        game.apply_with_decisions(Action { space: Space::DayLaborer, detail: Detail::None }).expect("final placement resolves")
    }

    #[test]
    fn e010_move_offers_only_unoccupied_spaces_and_takes_the_action() {
        let mut game = e010_game(3, true);
        // Fishing pays its whole accumulation pile. Seed it before the
        // round is filled (this fixture jumps straight to round 3 without
        // `start_round`): mutating state after the pending decision is
        // created would break its state-hash binding.
        game.public.accumulations.insert(Space::Fishing, 2);
        let transition = fill_round_with_farmland(&mut game, true);
        assert!(matches!(transition, Transition::Paused(_)), "round 3 Farmland window must pause");
        let candidates = offer_candidates(&game);
        assert!(!candidates.contains(&Space::Farmland), "the source space is not offered");
        assert!(!candidates.contains(&Space::Forest), "occupied spaces are not offered");
        assert!(!candidates.contains(&Space::DayLaborer), "occupied spaces are not offered");
        assert!(!candidates.is_empty(), "free spaces are offered");
        assert_eq!(game.pending().unwrap().player, 0);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let fishing_pile = game.public.accumulations.get(&Space::Fishing).copied().unwrap_or(0);
        assert_eq!(fishing_pile, 2, "seeded Fishing pile is present before resolving");
        game.resolve_pending_and_resume(PendingResolution::Custom { payload: serde_json::json!({"action": "accept", "space": Space::Fishing}) }).unwrap();
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before + fishing_pile, "E010-move: the moved person takes the Fishing action and collects its pile");
    }

    #[test]
    fn e010_food_choice_grants_one_food_without_moving() {
        let mut game = e010_game(3, true);
        let transition = fill_round_with_farmland(&mut game, true);
        assert!(matches!(transition, Transition::Paused(_)));
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom { payload: serde_json::json!({"action": "choose_option", "index": 0}) }).unwrap();
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before + 1, "E010-food: the food alternative grants exactly 1 food");
    }

    #[test]
    fn e010_declined_grants_nothing() {
        let mut game = e010_game(3, true);
        let transition = fill_round_with_farmland(&mut game, true);
        assert!(matches!(transition, Transition::Paused(_)));
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom { payload: serde_json::json!({"action": "decline"}) }).unwrap();
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before, "declining grants no food and takes no action");
    }

    #[test]
    fn e010_no_offer_outside_rounds_3_and_6() {
        let mut game = e010_game(1, true);
        let transition = fill_round_with_farmland(&mut game, true);
        assert!(matches!(transition, Transition::Completed), "round 1 must not open the Straw Hat window");
        assert!(!game.has_pending());
    }

    #[test]
    fn e010_no_offer_without_owner_person_on_farmland() {
        let mut game = e010_game(3, true);
        let transition = fill_round_with_farmland(&mut game, false);
        assert!(matches!(transition, Transition::Completed), "no owner person on Farmland means no offer");
        assert!(!game.has_pending());
    }

    #[test]
    fn e010_no_offer_when_unplayed_and_round_gate_predicate() {
        let mut unplayed = e010_game(3, false);
        unplayed.commit_worker_placement(0, Space::Farmland);
        assert!(crate::returning_home::straw_hat_relocation_offers(&unplayed).is_empty(), "unplayed E010 never offers");

        let mut round4 = e010_game(4, true);
        round4.commit_worker_placement(0, Space::Farmland);
        assert!(crate::returning_home::straw_hat_relocation_offers(&round4).is_empty(), "E010-round4: round 4 never offers");

        let mut round6 = e010_game(6, true);
        round6.commit_worker_placement(0, Space::Farmland);
        let offers = crate::returning_home::straw_hat_relocation_offers(&round6);
        assert_eq!(offers.len(), 1, "round 6 offers exactly once");
        assert_eq!(offers[0].max_per_round, Some(1), "the offer is capped at once per round");
        let candidates: Vec<Space> = match &offers[0].op {
            crate::returning_home::ReturningHomeOp::RelocateFarmlandWorkerOrFood { candidate_spaces } => candidate_spaces.clone(),
            other => panic!("unexpected op: {other:?}"),
        };
        assert!(!candidates.contains(&Space::Farmland), "the source space is never a candidate");
    }

    #[test]
    fn e010_rejects_an_occupied_target_atomically() {
        let mut game = e010_game(3, true);
        let transition = fill_round_with_farmland(&mut game, true);
        assert!(matches!(transition, Transition::Paused(_)));
        let hash = game.state_hash();
        assert!(game.resolve_pending_and_resume(PendingResolution::Custom { payload: serde_json::json!({"action": "accept", "space": Space::Forest}) }).is_err());
        assert_eq!(game.state_hash(), hash, "a refused target changes nothing");
        assert!(game.pending().is_some());
    }

    #[test]
    fn e010_relocation_resumes_b091_then_c080_once_and_replays() {
        for round in [3, 6] {
            let mut set = card_set_for_game(2, true);
            let named = [CARD, "B091", "C080"];
            set.definitions
                .sort_by_key(|c| !named.contains(&c.id.as_str()));
            let mut hands = vec![Vec::new(); 2];
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let mut deck = set.definitions.iter().filter(|c| c.kind == kind);
                for hand in &mut hands {
                    hand.extend(deck.by_ref().take(7).map(|c| c.id.clone()));
                }
            }
            let config = Config {
                players: 2,
                seed: 10003,
                additional_action_space_enabled: false,
            };
            let mut game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            for (space, detail) in [
                (Space::ReedBank, Detail::None),
                (Space::ClayPit, Detail::None),
                (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: CARD.into(),
                    },
                ),
                (Space::Fishing, Detail::None),
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B091".into(),
                    },
                ),
                (Space::ClayPit, Detail::None),
                (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "C080".into(),
                    },
                ),
                (Space::Fishing, Detail::None),
            ] {
                game.apply(Action { space, detail }).unwrap();
            }
            while game.public.round < round {
                for space in [
                    Space::Fishing,
                    Space::ClayPit,
                    Space::Forest,
                    Space::DayLaborer,
                ] {
                    game.apply(Action {
                        space,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
            }
            game.apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            })
            .unwrap();
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: None,
            })
            .unwrap();
            for space in [Space::ClayPit, Space::Fishing] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            assert_eq!(game.public.active_player, 1);
            game.apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            let quota = game.public.work_quota.clone();
            let stone = game.public.players[0].supply.stone;
            let food = game.public.players[0].supply.food;
            let step = game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"action":"accept","space":Space::DayLaborer}),
                })
                .unwrap();
            assert!(matches!(step, Transition::Paused(p) if p.player == 0 &&
                matches!(&p.kind, PendingKind::PlowFields { source_card, .. } if source_card == "B091")));
            let pending = game.pending().unwrap();
            let crate::pending::Continuation::PostWork {
                resume, completion, ..
            } = &pending.continuation
            else {
                panic!("the relocated worker must keep its action cursor");
            };
            assert!(resume.space_applied);
            assert_eq!(completion.placement.as_ref().unwrap().ordinal, 1);
            assert_eq!(game.public.workers_placed, quota);
            assert_eq!(game.public.players[0].supply.food, food + 2);
            let saved = game.save_json().unwrap();
            let mut game = Game::load_json(&saved).unwrap();
            assert!(game
                .resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: vec![999],
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), saved);
            let mut decline = game.clone();
            decline
                .resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: vec![],
                })
                .unwrap();
            assert_eq!(decline.public.round, round + 1);
            assert_eq!(decline.public.players[0].farm_fields(), 1);
            let step = game
                .resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: vec![0],
                })
                .unwrap();
            assert!(matches!(step, Transition::Paused(p) if
                matches!(&p.kind, PendingKind::SpendResource { source_card, .. } if source_card == "C080")));
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.workers_placed, quota);
            let saved = game.save_json().unwrap();
            for accepted in [false, true] {
                let mut restored = Game::load_json(&saved).unwrap();
                let result = restored
                    .resolve_pending_and_resume(PendingResolution::SpendResource {
                        option_index: accepted.then_some(0),
                    })
                    .unwrap();
                assert!(matches!(result, Transition::Completed));
                assert_eq!(restored.public.round, round + 1);
                assert_eq!(restored.public.players[0].farm_fields(), 2);
                assert_eq!(
                    restored.public.players[0].supply.stone,
                    stone + u32::from(accepted)
                );
                let replay = Game::replay_with_setup_and_start_player(
                    config.clone(),
                    set.clone(),
                    Some(hands.clone()),
                    Some(0),
                    &restored.log.events,
                )
                .unwrap();
                assert_eq!(replay.public, restored.public);
            }
        }
    }

    #[test]
    fn e010_b152_moves_the_same_committed_person_again_and_replays() {
        let mut set = card_set_for_game(4, true);
        let named = [CARD, "B152", "A086"];
        set.definitions
            .sort_by_key(|c| !named.contains(&c.id.as_str()));
        let mut hands = vec![Vec::new(); 4];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(deck.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let config = Config {
            players: 4,
            seed: 3594,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        for (space, detail) in [
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Lessons, Detail::PlayOccupation { card_id: "B152".into() }),
            (Space::Grove, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::ResourceMarket, Detail::None),
            (Space::MeetingPlace, Detail::PlayMinor { card_id: CARD.into() }),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Grove, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::ResourceMarket, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.active_player, 0);
        for (space, detail) in [
            (Space::Farmland, Detail::Plow { cell: 2 }),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Grove, Detail::None),
            (Space::Hollow, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        game.apply_with_decisions(Action {
            space: Space::ResourceMarket,
            detail: Detail::None,
        })
        .unwrap();
        let food = game.public.players[0].supply.food;
        let theater = game.public.accumulations[&Space::TravelingPlayers];
        let quota = game.public.work_quota.clone();
        let step = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action":"accept","space":Space::DayLaborer}),
        }).unwrap();
        assert!(matches!(step, Transition::Paused(p) if p.is_junior_artist_offer()));
        assert_eq!(game.public.workers_placed, quota);
        assert_eq!(game.public.players[0].supply.food, food + 2);
        assert_eq!(game.public.space_occupancy_ledger.occupant_count(Space::DayLaborer), 1);
        assert_eq!(game.public.space_occupancy_ledger.occupant_count(Space::Farmland), 0);
        let saved = game.save_json().unwrap();
        let mut game = Game::load_json(&saved).unwrap();
        let bad = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":true,"target_space":Space::Forest}),
        });
        assert!(bad.is_err());
        assert_eq!(game.save_json().unwrap(), saved);
        // Lessons on the second relocation can itself offer a choice.
        let mut nested = game.clone();
        let nested_step = nested.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":true,"target_space":Space::Lessons,
                "detail":Detail::PlayOccupation {card_id:"A086".into()}}),
        }).unwrap();
        assert!(matches!(nested_step, Transition::Paused(p) if
            matches!(&p.kind, PendingKind::ChooseGain {source_card,..} if source_card == "A086")));
        assert_eq!(nested.public.workers_placed, quota);
        assert_eq!(nested.public.space_occupancy_ledger.occupant_count(Space::Lessons), 1);
        assert_eq!(nested.public.space_occupancy_ledger.occupant_count(Space::DayLaborer), 0);
        let grain = nested.public.players[0].supply.grain;
        let nested_save = nested.save_json().unwrap();
        let mut restored_nested = Game::load_json(&nested_save).unwrap();
        restored_nested.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: crate::pending::GainOption {good:Good::Grain,amount:1},
        }).unwrap();
        assert_eq!(restored_nested.public.round, 4);
        assert_eq!(restored_nested.public.players[0].supply.grain, grain + 1);
        let replay_nested = Game::replay_with_setup_and_start_player(
            config.clone(), set.clone(), Some(hands.clone()), Some(0), &restored_nested.log.events,
        ).unwrap();
        assert_eq!(replay_nested.public, restored_nested.public);
        let mut decline = game.clone();
        decline.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":false}),
        }).unwrap();
        assert_eq!(decline.public.round, 4);
        assert_eq!(decline.public.players[0].supply.food, food + 2);
        let step = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":true,"target_space":Space::TravelingPlayers}),
        }).unwrap();
        assert!(matches!(step, Transition::Completed));
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, food + 2 - 1 + theater);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        ).unwrap();
        assert_eq!(replay.public, game.public);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
    }

    #[test]
    fn e010_b130_relocation_keeps_one_worker_and_one_payment() {
        use crate::model::RoundCard;
        let mut set = card_set_for_game(4, true);
        let named = [CARD, "B130"];
        set.definitions
            .sort_by_key(|c| !named.contains(&c.id.as_str()));
        let mut hands = vec![Vec::new(); 4];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(deck.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        // Find an actual seeded round deck exposing both printed spaces in
        // R3; never rewrite the deck or place resources/workers directly.
        let (config, mut game) = (1..=96).find_map(|seed| {
            let config = Config {
                players: 4,
                seed,
                additional_action_space_enabled: false,
            };
            let game = Game::with_cards_and_hands_with_start_player(
                config.clone(), set.clone(), hands.clone(), 0,
            ).unwrap();
            let first_three: Vec<_> = game.public.revealed.iter().copied()
                .chain(game.hidden_round_deck.iter().rev().take(2).copied()).collect();
            (first_three.contains(&RoundCard::Fencing)
                && first_three.contains(&RoundCard::GrainUtilization))
                .then_some((config, game))
        }).expect("a seeded round deck with Fencing and Grain Utilization in R3");
        for (space, detail) in [
            (Space::ReedBank, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Lessons, Detail::PlayOccupation { card_id: "B130".into() }),
            (Space::Grove, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::ResourceMarket, Detail::None),
            (Space::MeetingPlace, Detail::PlayMinor { card_id: CARD.into() }),
            (Space::GrainSeeds, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Grove, Detail::None),
            (Space::Hollow, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 2 }),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 3);
        game.apply_with_decisions(Action {
            space: Space::Hollow, detail: Detail::None,
        }).unwrap();
        let food = game.public.players[0].supply.food;
        let grain = game.public.players[0].supply.grain;
        let wood = game.public.players[0].supply.wood;
        assert!(wood >= 4);
        let quota = game.public.work_quota.clone();
        let step = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action":"accept","space":Space::GrainUtilization,
                "detail":Detail::Sow { plantings: vec![crate::engine::Plant {
                    cell: 2, crop: crate::model::Crop::Grain, extra: false,
                }], bake:0 }}),
        }).unwrap();
        assert!(matches!(step, Transition::Paused(p) if p.is_full_peasant_offer()));
        assert_eq!(game.public.workers_placed, quota);
        assert_eq!(game.public.players[0].supply.grain, grain - 1);
        assert_eq!(game.public.space_occupancy_ledger.occupant_count(Space::GrainUtilization), 1);
        let saved = game.save_json().unwrap();
        let mut game = Game::load_json(&saved).unwrap();
        let step = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":true,"detail":Detail::Fence { pastures:vec![vec![3]] }}),
        }).unwrap();
        assert!(matches!(step, Transition::Completed),
            "the B130 once-per-turn cap must not reoffer the sibling move under a new ordinal: {step:?}");
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, food - 1);
        assert_eq!(game.public.players[0].supply.grain, grain - 1);
        assert_eq!(game.public.players[0].supply.wood, wood - 4);
        let replay = Game::replay_with_setup_and_start_player(
            config, set, Some(hands), Some(0), &game.log.events,
        ).unwrap();
        assert_eq!(replay.public, game.public);
    }

    // Diagnostic regression for the exact official M7-on eval/random wave.
    // The without-E010 set is a test-only counterfactual, not a way to
    // remove E010 from production or to bypass the unchanged M7 gate.
    #[test]
    fn e010_a_m7_on_pool_delta_reports_exact_failing_action() {
        use crate::benchmark::SeatPolicies;
        use crate::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
        use crate::policy::{CardChoiceDetails, RandomPolicy, resolve_decision, apply_policy_action};
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let current = card_set_for_game(2, true);
        let mut baseline = current.clone();
        baseline.definitions.retain(|card| card.id != CARD);
        assert_eq!(baseline.definitions.len() + 1, current.definitions.len());
        let details = CardChoiceDetails;
        let eval = DetailAwareEvaluationPolicy {
            weights: WeightedEvaluationPolicy {prior_weight:0.5,state_weight:2.0},
            details: &details,
        };
        let random = RandomPolicy;
        let mut failures = Vec::new();
        for (label, set) in [("without-E010", &baseline), ("with-E010", &current)] {
            for seed in 901..911 {
                for swapped in [false, true] {
                    let config = Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: true,
                    };
                    let mut game = Game::with_cards(config, set.clone()).unwrap();
                    let initial_hands = game.cards.hands.clone();
                    let seats = if swapped {
                        SeatPolicies {seats:[&random,&eval]}
                    } else {
                        SeatPolicies {seats:[&eval,&random]}
                    };
                    let mut obs_cache = None;
                    for _ in 0..320 {
                        if game.public.finished {
                            break;
                        }
                        let actor = game.public.active_player;
                        let obs = game.observation_cached(actor, &mut obs_cache).unwrap();
                        let legal = game.legal_spaces();
                        let mut rng = ChaCha8Rng::seed_from_u64(
                            game.log.action_seed
                                ^ (game.log.events.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        );
                        let decision = resolve_decision(
                            &obs, &legal, &seats, &details, &mut rng, None,
                        );
                        game.recycle_observation_definitions(obs, &mut obs_cache);
                        let action = match decision {
                            Ok((action, _)) => action,
                            Err(error) => {
                                failures.push(format!("{label} seed={seed} swapped={swapped} R{} seat={actor}: {error}", game.public.round));
                                break;
                            }
                        };
                        let round = game.public.round;
                        let played = game.public.players.iter().map(|p| p.played_cards.clone()).collect::<Vec<_>>();
                        let hand = game.cards.hands[actor].clone();
                        if let Err(error) = apply_policy_action(
                            &mut game, action.clone(), &crate::harvest::SimpleHarvestDetails,
                        ) {
                            failures.push(format!("{label} seed={seed} swapped={swapped} R{round} seat={actor} action={action:?} initial_hands={initial_hands:?} played={played:?} hand={hand:?}: {error}"));
                            break;
                        }
                    }
                    if !game.public.finished && !failures.iter().any(|line| {
                        line.starts_with(&format!("{label} seed={seed} swapped={swapped} "))
                    }) {
                        failures.push(format!("{label} seed={seed} swapped={swapped} did not finish"));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "M7-on exact eval/random diagnostic:\n{}", failures.join("\n"));
    }

}
