// A097 Freshman - per-card definition (Issue #3299).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Identity (data/bga-card-base-ledger.csv row A097 and
// data/bga-card-specs/A097.json, which agree): occupation, no play cost, no
// prerequisite, 0 printed points, post_play = played_area, eligible at 2, 3
// and 4 players.
//
// Printed effect, in my own words (the verbatim transcription stays in the
// ledger card_text column): once per turn and once per harvest, instead of
// an action that bakes bread, the owner may play an occupation from hand at
// no occupation cost; the Bake Bread action is replaced, not performed.
//
// Source distinction (AGENTS.md #3): the PRIMARY source is the ledger
// card_text column. The once-per-turn limit even without grain or oven
// comes from the official errata as summarized in the Unofficial
// Compendium v4.1 A097 entry (p.26) and recorded in
// docs/rule-decisions.md, so it is a secondary confirmation, not a
// primary source; the BGA wiki card page is also secondary. No secondary
// source is presented as primary here. This matches the spec record
// data/bga-card-specs/A097.json: review.status is bga_checked with empty
// unresolved_fields, and the replace_action operation is registered in
// docs/bga-card-effect-vocabulary.md.
//
// Wiring: CardEffect::BeforeBakeBreadReplaceWithFreeOccupation is offered
// from dispatch_before_work_step's Actor/ActorBake bake scan, pauses as
// PendingKind::A097ReplaceBakeBreadWithFreeOccupation, and on acceptance
// plays the chosen occupation free via the replacement-food-cost channel
// while cancelling the bake. Only the native work-turn path is supported.
// Harvest, card grants, nested choices and Web selection remain unsupported.
// Test contract: data/bga-card-tests/A097.json
// (A097-normal, A097-not-triggered, A097-boundary).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for A097 Freshman.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A097".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::BeforeBakeBreadReplaceWithFreeOccupation],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_basic_card_set, CardDefinition,
        CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "A097";
    const FREE_OCC: &str = "A097_SCEN_OCC";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A097.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A097.json"
    ));

    // Synthetic occupation with a printed food cost, so accepting the
    // replacement must prove the cost is waived (the food supply must not
    // drop by the printed cost).
    fn scenario_occupation() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: FREE_OCC.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 3)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    // Swap the given round card into the revealed round-1 slot while
    // preserving the revealed/hidden deck partition.
    fn reveal(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = card;
            game.hidden_round_deck[pos] = displaced;
        }
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    // 2-player game: seat 0 owns A097 in the played area (when `played`)
    // and holds the synthetic occupation; both seats have three persons.
    fn a097_game(seed: u64, played: bool) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        if set.definition(CARD).is_none() {
            set.definitions.push(card_definition());
        }
        if set.definition("D066").is_none() {
            set.definitions.push(
                crate::cards::verified_band_d_cards()
                    .into_iter()
                    .find(|card| card.id == "D066")
                    .unwrap(),
            );
        }
        if set.definition("C061").is_none() {
            set.definitions.push(
                crate::cards::verified_band_c_cards()
                    .into_iter()
                    .find(|card| card.id == "C061")
                    .unwrap(),
            );
        }
        set.definitions.push(scenario_occupation());
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("A097 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD && id != FREE_OCC);
        }
        game.cards.undealt.retain(|id| id != CARD && id != FREE_OCC);
        for player in &mut game.public.players {
            player.family = 3;
        }
        if played {
            game.public.players[0].played_cards.push(CARD.to_owned());
        } else {
            // Not played: A097 stays in the card partition (undealt) so
            // validate() still sees every implemented card exactly once;
            // it simply is not in any played area, so it cannot fire.
            game.cards.undealt.push(CARD.to_owned());
        }
        game.cards.hands[0].push(FREE_OCC.to_owned());
        game.public.start_player = 0;
        game.start_round().expect("round 1 start");
        assert_eq!(game.public.work_quota, vec![3, 3]);
        assert_eq!(game.public.active_player, 0);
        game
    }

    // Seat 0 can bake bread: Fireplace2 plus one grain (market copy removed).
    fn prepare_baker(game: &mut Game) {
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
    }

    // Bake-only use of Grain Utilization: sows nothing, bakes one bread.
    fn bake_only_action() -> Action {
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        }
    }

    fn accept_free_occupation() -> PendingResolution {
        PendingResolution::A097ReplaceBakeBreadWithFreeOccupation {
            detail: Some(Detail::PlayOccupation {
                card_id: FREE_OCC.to_owned(),
            }),
        }
    }

    #[test]
    fn a097_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::BeforeBakeBreadReplaceWithFreeOccupation]
        );
    }

    #[test]
    fn a097_is_collected_once_and_enters_default_pools() {
        let collected = all_per_card_definitions()
            .iter()
            .filter(|card| card.id == CARD)
            .count();
        assert_eq!(collected, 1);
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("{players}-player pool carries A097"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    #[test]
    fn a097_spec_and_contract_stay_named() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A097 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({ "2": "yes", "3": "yes", "4": "yes" })
        );
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("A097 contract is valid JSON");
        let ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        for required in ["A097-normal", "A097-not-triggered", "A097-boundary"] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    // Contract A097-normal: accepting replaces the Bake Bread action with a
    // free occupation play; no bread is baked and no printed cost is paid.
    #[test]
    fn a097_accept_replaces_bake_with_free_occupation() {
        let mut game = a097_game(3299, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(bake_only_action())
            .expect("bake action pauses on the A097 offer");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(matches!(
            game.pending.as_ref().map(|pending| &pending.kind),
            Some(PendingKind::A097ReplaceBakeBreadWithFreeOccupation { .. })
        ));
        let resolved = game
            .resolve_pending_and_resume(accept_free_occupation())
            .expect("accepting plays the free occupation");
        assert_eq!(resolved, Transition::Completed);
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert!(player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.grain, 1, "no grain was consumed by baking");
        assert_eq!(player.supply.food, food_before, "the printed cost is waived");
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        // A work turn must leave the separate harvest allowance untouched.
        let turn_key = crate::pending::a097_turn_key(0, game.public.round, 1);
        assert_eq!(game.public.card_uses.get(&turn_key).copied(), Some(1));
        let harvest_key = crate::pending::a097_harvest_key(
            0,
            crate::cards::completed_harvest_count(game.public.round) as u8,
        );
        assert_eq!(game.public.card_uses_game.get(&harvest_key).copied(), None);
        game.validate().expect("the replacement leaves a valid state");
    }

    // Declining the offer lets the ordinary Bake Bread proceed.
    #[test]
    fn a097_decline_bakes_normally() {
        let mut game = a097_game(3300, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(bake_only_action())
            .expect("bake action pauses on the A097 offer");
        assert!(matches!(transition, Transition::Paused(_)));
        game.resolve_pending_and_resume(
            PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None },
        )
        .expect("declining resolves the turn");
        let player = &game.public.players[0];
        assert!(!player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.grain, 0, "the grain was baked");
        assert_eq!(
            player.supply.food,
            food_before + 2,
            "Fireplace2 yields 2 food"
        );
        game.validate().expect("a declined baking leaves a valid state");
    }

    // Once per turn: with this turn's replacement ledger already
    // consumed (the state an accepted replacement leaves behind), a Bake
    // Bread action must not offer again and completes as an ordinary bake.
    #[test]
    fn a097_replacement_is_capped_once_per_turn() {
        let mut game = a097_game(3301, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food_before = game.public.players[0].supply.food;
        let turn_key = crate::pending::a097_turn_key(0, game.public.round, 1);
        game.public.card_uses.insert(turn_key, 1);
        let transition = game
            .apply_with_decisions(bake_only_action())
            .expect("capped bake applies without an A097 offer");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert!(!player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.grain, 0, "the capped bake executed normally");
        assert_eq!(player.supply.food, food_before + 2);
        game.validate().expect("the turn-capped path leaves a valid state");
    }

    #[test]
    fn typed_fireplace_replacement_round_trips() {
        use crate::baking_capability::{BakingSource, BakingSourceAllocation};
        let mut game = a097_game(3310, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food = game.public.players[0].supply.food;
        // Fixture edits are outside the event log. Replay from this exact
        // checkpoint so both the work and the resolution hashes are checked.
        let checkpoint = game.clone();
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Major(Improvement::Fireplace2),
                    grain: 1,
                }],
            },
        };
        assert!(matches!(
            game.apply_with_decisions(action).unwrap(),
            Transition::Paused(_)
        ));
        let saved = game.save_json().unwrap();
        for accept in [true, false] {
            let mut restored: Game = serde_json::from_str(&saved).unwrap();
            assert_eq!(restored.state_hash(), game.state_hash());
            let mut original = game.clone();
            for branch in [&mut original, &mut restored] {
                let choice = if accept {
                    accept_free_occupation()
                } else {
                    PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None }
                };
                assert_eq!(
                    branch.resolve_pending_and_resume(choice).unwrap(),
                    Transition::Completed
                );
                let owner = &branch.public.players[0];
                assert_eq!(owner.supply.grain, u32::from(accept));
                assert_eq!(owner.supply.food, food + if accept { 0 } else { 2 });
                assert_eq!(owner.played_cards.iter().any(|id| id == FREE_OCC), accept);
            }
            assert_eq!(original.state_hash(), restored.state_hash());
            let mut replay = checkpoint.clone();
            let events = &restored.log.events;
            assert!(events.len() >= checkpoint.log.events.len() + 2);
            for index in checkpoint.log.events.len()..events.len() {
                replay.apply_recorded_at(events, index, false).unwrap();
            }
            assert_eq!(replay.state_hash(), original.state_hash());
        }
    }

    #[test]
    fn freshman_only_triggers_beer_stein_after_an_actual_bake() {
        use crate::baking_capability::{BakingSource, BakingSourceAllocation};
        use crate::engine::{BakeAllocation, Plant};
        use crate::model::{Crop, Tile};
        for round in 4..=7 {
            let mut game = a097_game(3312, true);
            while game.public.round < round {
                game.public.revealed.push(game.hidden_round_deck.pop().unwrap());
                game.public.round += 1;
            }
            prepare_baker(&mut game);
            for hand in &mut game.cards.hands {
                hand.retain(|id| id != "C061");
            }
            game.cards.undealt.retain(|id| id != "C061");
            game.public.players[0].played_cards.push("C061".into());
            if round == 5 {
                game.public.start_player = 1;
                game.public.active_player = 1;
                for space in [
                    Space::Forest,
                    Space::ReedBank,
                    Space::ClayPit,
                    Space::Fishing,
                    Space::DayLaborer,
                ] {
                    work(&mut game, space);
                }
                assert_eq!(game.public.workers_placed, vec![2, 3]);
            }
            let sow = round >= 6;
            let owner = &mut game.public.players[0];
            owner.supply.grain = if sow { 3 } else { 2 };
            let food = owner.supply.food;
            let detail = if sow {
                owner.farm[2].tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
                Detail::SowDetailed {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    baking: vec![BakeAllocation {
                        improvement: Improvement::Fireplace2,
                        grain: 1,
                    }],
                }
            } else {
                Detail::BakeWithSources {
                    baking: vec![BakingSourceAllocation {
                        source: BakingSource::Major(Improvement::Fireplace2),
                        grain: 1,
                    }],
                }
            };
            let checkpoint = game.clone();
            game.apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail,
            })
            .unwrap();
            let mut accepted: Game = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            assert_eq!(
                accepted.resolve_pending_and_resume(accept_free_occupation()).unwrap(),
                Transition::Completed
            );
            assert!(accepted.pending.is_none());
            let owner = &accepted.public.players[0];
            assert_eq!((owner.supply.grain, owner.supply.food), (2, food));
            if sow {
                assert!(matches!(owner.farm[2].tile, Tile::Field { remaining: 3, .. }));
            }
            let mut replay = checkpoint;
            let events = &accepted.log.events;
            for index in replay.log.events.len()..events.len() {
                replay.apply_recorded_at(events, index, false).unwrap();
            }
            assert_eq!(replay.state_hash(), accepted.state_hash());
            game.resolve_pending_and_resume(
                PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None },
            )
            .unwrap();
            let pending = game.pending.as_ref().unwrap();
            assert!(matches!(
                &pending.kind,
                PendingKind::AfterBakeBreadOptionalExchange { source_card, .. }
                    if source_card == "C061"
            ));
            assert_eq!(game.public.players[0].supply.grain, 1);
            let crate::pending::Continuation::PostWork { completion, .. } = &pending.continuation else {
                panic!("Beer Stein must resume post-work");
            };
            let mut receipt = completion.clone();
            assert!(receipt.baked_for_post_work());
            receipt.a097_bake_cancelled = true;
            assert!(!receipt.baked_for_post_work());
            receipt.site_manager_baked = true;
            assert!(receipt.baked_for_post_work());

            // Resolve the real child decision too, including the last-worker
            // continuation. The exchange must be offered and paid exactly once.
            assert_eq!(
                game.resolve_pending_and_resume(
                    PendingResolution::AfterBakeBreadOptionalExchange { confirmed: true },
                )
                .unwrap(),
                Transition::Completed
            );
            let owner = &game.public.players[0];
            assert_eq!((owner.supply.grain, owner.supply.food), (0, food + 4));
            assert_eq!(owner.bonus_points, 1);
            assert!(game.pending.is_none());
        }
    }

    #[test]
    fn freshman_leaves_packaging_artist_worker_actions_intact() {
        let mut set = card_set_for_game(3, true);
        if set.definition("C140").is_none() {
            set.definitions.push(
                crate::cards::verified_band_c_cards()
                    .into_iter()
                    .find(|card| card.id == "C140")
                    .unwrap(),
            );
        }
        set.definitions.push(scenario_occupation());
        let mut base = Game::with_cards(
            Config {
                players: 3,
                seed: 3313,
                additional_action_space_enabled: false,
            },
            set,
        )
        .unwrap();
        for id in [CARD, "C140", FREE_OCC] {
            for hand in &mut base.cards.hands {
                hand.retain(|held| held != id);
            }
            base.cards.undealt.retain(|held| held != id);
        }
        base.cards.hands[0].push(FREE_OCC.to_owned());
        base.public.players[0]
            .played_cards
            .extend([CARD.to_owned(), "C140".to_owned()]);
        base.public.start_player = 0;
        base.start_round().unwrap();
        prepare_baker(&mut base);
        base.public.players[0].supply.clay = 2;
        base.public.players[0].supply.reed = 1;
        // Test the offer boundary directly, independent of C140's worker
        // parser. The same typed allocation is eligible only on Grain Utilization.
        use crate::baking_capability::{BakingSource, BakingSourceAllocation};
        for space in [
            Space::GrainUtilization,
            Space::MeetingPlace,
            Space::MajorImprovement,
            Space::HouseRedevelopment,
        ] {
            let action = Action {
                space,
                detail: Detail::BakeWithSources {
                    baking: vec![BakingSourceAllocation {
                        source: BakingSource::Major(Improvement::Fireplace2),
                        grain: 1,
                    }],
                },
            };
            let mut probe = base.clone();
            let offer = crate::card_events::dispatch_before_work_step(
                &probe.card_set,
                0,
                &action,
                &probe.public.players,
                &probe.cards.hands,
                &probe.public.improvement_market,
                probe.public.round,
                &mut probe.event_budget,
                &mut probe.public.card_uses,
                &mut probe.public.card_uses_game,
                &probe.card_use_limits,
                crate::pending::BeforeWorkStage::Actor,
                0,
                0,
                1,
            )
            .unwrap();
            assert_eq!(
                offer.is_some_and(|(decision, ..)| decision.is_a097_replacement_offer()),
                space == Space::GrainUtilization
            );
        }
        for space in [
            Space::MajorImprovement,
            Space::HouseRedevelopment,
            Space::MeetingPlace,
        ] {
            let mut game = base.clone();
            match space {
                Space::MajorImprovement => reveal(&mut game, RoundCard::MajorImprovement),
                Space::HouseRedevelopment => reveal(&mut game, RoundCard::HouseRedevelopment),
                _ => {}
            }
            let mut replay = game.clone();
            let food = game.public.players[0].supply.food;
            let income = game.public.accumulations.get(&space).copied().unwrap_or(0);
            assert_eq!(
                game.apply_with_decisions(Action {
                    space,
                    detail: Detail::SubstituteBakeBread,
                })
                .unwrap(),
                Transition::Completed
            );
            let owner = &game.public.players[0];
            assert_eq!(owner.supply.grain, 0);
            assert_eq!(owner.supply.food, food + 2 + income);
            assert_eq!(game.public.workers_placed[0], 1);
            assert!(game.cards.hands[0].iter().any(|id| id == FREE_OCC));
            if space == Space::HouseRedevelopment {
                assert_eq!(owner.house, crate::model::House::Clay);
                assert_eq!((owner.supply.clay, owner.supply.reed), (0, 0));
            }
            let events = &game.log.events;
            for index in replay.log.events.len()..events.len() {
                replay.apply_recorded_at(events, index, false).unwrap();
            }
            assert_eq!(replay.state_hash(), game.state_hash());
        }
    }

    #[test]
    fn declining_freshman_preserves_potter_ceramics() {
        let mut game = a097_game(3311, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D066");
        }
        game.cards.undealt.retain(|id| id != "D066");
        game.public.players[0].played_cards.push("D066".into());
        game.public.players[0].supply.clay = 1;
        game.apply_with_decisions(bake_only_action()).unwrap();
        game.resolve_pending_and_resume(
            PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None },
        )
        .unwrap();
        assert!(matches!(
            game.pending.as_ref().map(|pending| &pending.kind),
            Some(PendingKind::BeforeWorkerExchange { source_card, .. }) if source_card == "D066"
        ));
    }

    #[test]
    fn a097_work_turn_is_independent_of_harvest() {
        let mut game = a097_game(3305, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let key = crate::pending::a097_harvest_key(
            0,
            crate::cards::completed_harvest_count(game.public.round) as u8,
        );
        game.public.card_uses_game.insert(key, 1);
        work(&mut game, Space::Forest);
        work(&mut game, Space::DayLaborer);
        assert!(matches!(
            game.apply_with_decisions(bake_only_action()).unwrap(),
            Transition::Paused(_)
        ));
    }

    // Contract A097-not-triggered: without A097 in play the Bake Bread
    // action never offers a replacement and bakes normally.
    #[test]
    fn a097_does_not_fire_when_not_played() {
        let mut game = a097_game(3302, false);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(bake_only_action())
            .expect("bake applies without any offer");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert!(!player.played_cards.iter().any(|id| id == CARD));
        assert!(!player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, food_before + 2);
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        game.validate().expect("an unowned card leaves a valid state");
    }

    // Ordinary Bake Bread still works on the headless apply path: the
    // pending auto-declines and the bake executes.
    #[test]
    fn a097_headless_apply_still_bakes() {
        let mut game = a097_game(3303, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        let food_before = game.public.players[0].supply.food;
        game.apply(bake_only_action()).expect("headless bake applies");
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert!(!player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, food_before + 2);
        game.validate().expect("the headless bake leaves a valid state");
    }

    // Contract A097-boundary: Grain Utilization with no grain and no oven
    // may still offer the replacement (official errata via Compendium
    // v4.1 p.26); accepting cancels the bake, so the unperformable bake
    // never executes.
    #[test]
    fn a097_boundary_offer_without_grain_or_oven() {
        let mut game = a097_game(3304, true);
        reveal(&mut game, RoundCard::GrainUtilization);
        game.public.players[0].supply.grain = 0;
        game.public.players[0]
            .improvements
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(bake_only_action())
            .expect("the offer fires before any bake execution");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(matches!(
            game.pending.as_ref().map(|pending| &pending.kind),
            Some(PendingKind::A097ReplaceBakeBreadWithFreeOccupation { .. })
        ));
        let resolved = game
            .resolve_pending_and_resume(accept_free_occupation())
            .expect("accepting replaces the unperformable bake");
        assert_eq!(resolved, Transition::Completed);
        let player = &game.public.players[0];
        assert!(player.played_cards.iter().any(|id| id == FREE_OCC));
        assert_eq!(player.supply.food, food_before, "the printed cost is waived");
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        game.validate().expect("the boundary replacement leaves a valid state");
    }
}
