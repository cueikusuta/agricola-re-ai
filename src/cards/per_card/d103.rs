// D103 運河の船頭 (Canal Boatman) - per-card definition (Issue #3589, engine
// foundation Issue #3648). Plain line comments only: this file is pulled in
// via `include!` inside a generated `mod` block, where inner doc comments
// (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): an occupation with no cost and 0 points. Each time the owner
// uses 「漁」 (Fishing) or 「葦原」 (Reed Bank), they may pay 1 food to place
// another person on this card immediately. If they do, they gain either
// 3 stone or 1 grain and 1 vegetable.
//
// Mechanism: `CardEffect::AfterWorkerSpacePlacePersonOnCardForResources`
// (appended at the enum tail). The after-worker handler offers the optional
// decision; confirmation runs `Game::apply_d103_place_person_on_card` in
// `model::pending_resume`, which pays the food, places the person through
// `worker_relocation::place_worker_on_card` (the existing contract: an
// unplaced person from home, counted against the work quota, returned home at
// the Returning Home phase), and grants the chosen reward. The headless
// one-shot path declines.
//
// Unresolved (not guessed; see data/bga-card-specs/D103.json
// `review.unresolved_fields`, and U8 in docs/vocab-design/card-storage-and-stacks.md):
// the source of the placed person and the card's person limit/persistence.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for D103 運河の船頭 (Canal Boatman).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D103".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpacePlacePersonOnCardForResources {
            card_id: "D103".to_owned(),
            spaces: vec![Space::Fishing, Space::ReedBank],
            food_cost: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D103";

    #[test]
    fn d103_definition_matches_the_printed_text() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerSpacePlacePersonOnCardForResources {
                card_id: CARD.to_owned(),
                spaces: vec![Space::Fishing, Space::ReedBank],
                food_cost: 1,
            }]
        );
    }

    /// A two-player game whose card set contains D103 (played in front of
    /// seat 0) padded with inert filler, mirroring the D073 harness.
    fn padded_d103_game() -> (Game, usize) {
        fn inert_pad(id: String, kind: CardKind) -> CardDefinition {
            CardDefinition {
                id,
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            }
        }
        let mut definitions = vec![card_definition()];
        for i in 0..16 {
            definitions.push(inert_pad(format!("PAD_OCC_{i}"), CardKind::Occupation));
            definitions.push(inert_pad(format!("PAD_MIN_{i}"), CardKind::MinorImprovement));
        }
        let mut hands = vec![vec![], vec![]];
        for (p, hand) in hands.iter_mut().enumerate() {
            for j in 0..7 {
                let idx = p * 7 + j;
                hand.push(format!("PAD_OCC_{idx}"));
                hand.push(format!("PAD_MIN_{idx}"));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 103,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .expect("padded D103 game setup");
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        (game, 0)
    }

    /// Fishing with 1 food accumulated and 2 food in stock: after the use the
    /// owner holds 3 food, enough for the 1-food payment.
    fn fishing_ready_game() -> (Game, usize) {
        let (mut game, p0) = padded_d103_game();
        game.public.accumulations.insert(Space::Fishing, 1);
        game.public.players[p0].supply.food = 2;
        (game, p0)
    }

    fn hosted_count(game: &Game) -> usize {
        game.public
            .round_placement_history
            .card_hosted_workers
            .iter()
            .filter(|w| w.card_id == CARD)
            .count()
    }

    fn custom(kind: &PendingKind) -> (&str, &serde_json::Value) {
        let PendingKind::Custom {
            source_card,
            payload,
        } = kind
        else {
            panic!("unexpected pending kind: {kind:?}");
        };
        (source_card, payload)
    }

    fn confirm(reward: &str) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true, "reward": reward }),
        }
    }

    #[test]
    fn d103_fishing_pays_food_places_person_and_grants_stone() {
        let (mut game, p0) = fishing_ready_game();
        let before_placed = game.public.workers_placed[p0];
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(decision) = tr else {
            panic!("the affordable placement must pause for the owner's choice");
        };
        let (source, payload) = custom(&decision.kind);
        assert_eq!(source, CARD);
        assert_eq!(payload["cost_food"], 1);
        assert_eq!(payload["reward_options"][0], "stone_3");

        assert_eq!(
            game.resolve_pending_and_resume(confirm("stone_3")).unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 2, "2 stock + 1 fishing - 1 paid");
        assert_eq!(p.supply.stone, 3, "the printed 3 stone");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(hosted_count(&game), 1, "one person placed on the card");
        assert_eq!(
            game.public.workers_placed[p0],
            before_placed + 2,
            "the Fishing use itself plus the card-hosted person"
        );
        assert!(game.validate().is_ok(), "state stays valid");
    }

    #[test]
    fn d103_reed_bank_grants_grain_and_vegetable() {
        let (mut game, p0) = padded_d103_game();
        game.public.accumulations.insert(Space::ReedBank, 1);
        game.public.players[p0].supply.food = 1;
        let tr = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(tr, Transition::Paused(_)));
        assert_eq!(
            game.resolve_pending_and_resume(confirm("grain_1_vegetable_1"))
                .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 0, "1 stock - 1 paid; Reed Bank yields reed, not food");
        assert_eq!(p.supply.reed, 1, "the Reed Bank accumulation is kept");
        assert_eq!(p.supply.grain, 1, "the printed grain");
        assert_eq!(p.supply.vegetable, 1, "the printed vegetable");
        assert_eq!(p.supply.stone, 0);
        assert_eq!(hosted_count(&game), 1);
    }

    #[test]
    fn d103_real_grain_reward_notifies_both_counter_cards_once() {
        use crate::cards::card_set_for_game;
        use crate::model::Good;

        let set = card_set_for_game(2, true);
        let featured = ["C120", "D103", "B021"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation {
                        2
                    } else {
                        1
                    }
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 103,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        work(&mut game, 0, Space::Lessons, occupation("C120"));
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        work(&mut game, 0, Space::Lessons, occupation("D103"));
        work(&mut game, 1, Space::Forest, Detail::None);
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B021".into(),
            },
        );
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 8);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 4);
        let Transition::Paused(offer) = game.apply_with_decisions(take(Space::Fishing)).unwrap()
        else {
            panic!("D103 must offer its real reward");
        };
        assert_eq!(custom(&offer.kind).0, CARD);
        let before = game.public.players[0].supply.clone();
        let mut stone = game.clone();
        stone.resolve_pending_and_resume(confirm("stone_3")).unwrap();
        assert_eq!(stone.public.card_accumulations[&0]["C120"][&Good::Clay], 8);
        assert_eq!(stone.public.card_accumulations[&0]["B021"][&Good::Food], 4);
        assert_eq!(stone.public.players[0].supply.food, before.food - 1);
        assert_eq!(stone.public.players[0].supply.stone, before.stone + 3);
        game.resolve_pending_and_resume(confirm("grain_1_vegetable_1")).unwrap();
        assert_eq!(game.public.players[0].supply.grain, before.grain + 1);
        assert_eq!(game.public.players[0].supply.vegetable, before.vegetable + 1);
        assert_eq!(game.public.players[0].supply.clay, before.clay + 1);
        assert_eq!(game.public.players[0].supply.food, before.food);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }


    #[test]
    fn d103_decline_changes_nothing() {
        let (mut game, p0) = fishing_ready_game();
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(tr, Transition::Paused(_)));
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 3, "3 food kept, nothing paid");
        assert_eq!(p.supply.stone, 0);
        assert_eq!(hosted_count(&game), 0);
    }

    #[test]
    fn d103_rejects_a_reward_that_was_not_offered() {
        let (mut game, _p0) = fishing_ready_game();
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(tr, Transition::Paused(_)));
        assert!(
            game.resolve_pending_and_resume(confirm("wood_9")).is_err(),
            "an unknown reward is refused"
        );
    }

    #[test]
    fn d103_without_food_is_not_offered() {
        let (mut game, p0) = padded_d103_game();
        game.public.accumulations.insert(Space::Fishing, 0);
        game.public.players[p0].supply.food = 0;
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(tr, Transition::Completed, "no food, no offer");
        assert_eq!(hosted_count(&game), 0);
    }

    fn take(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    #[test]
    fn d103_last_person_never_gets_an_unusable_offer() {
        for space in [Space::Fishing, Space::ReedBank] {
            let (mut game, owner) = fishing_ready_game();
            game.apply(take(Space::Forest)).unwrap();
            game.apply(take(Space::ClayPit)).unwrap();
            assert_eq!(game.public.active_player, owner);
            assert_eq!(game.public.workers_placed[owner], 1);
            let step = game.apply_with_decisions(take(space)).unwrap();
            assert_eq!(step, Transition::Completed);
            assert_eq!(game.public.workers_placed[owner], 2);
            assert_eq!(hosted_count(&game), 0);
            assert!(game.public.players[owner].supply.food >= 2);
            game.validate().unwrap();
        }
    }

    #[test]
    fn d103_returned_person_counts_through_harvest_and_final_scoring() {
        use crate::harvest_window_and_adjacency::{
            HarvestDecisionChoice, HarvestDecisionOffer, HarvestSubStage, QueuedHarvestOffer,
        };

        for round in [4, 14] {
            let (mut game, owner) = fishing_ready_game();
            while game.public.round < round {
                game.start_round().unwrap();
            }
            for player in &mut game.public.players {
                player.supply.food = 10;
            }
            let step = game.apply_with_decisions(take(Space::Fishing)).unwrap();
            assert!(matches!(step, Transition::Paused(_)));
            game.resolve_pending_and_resume(confirm("stone_3")).unwrap();
            assert_eq!(hosted_count(&game), 1);
            game.apply(take(Space::Forest)).unwrap();
            game.enqueue_harvest_offer(QueuedHarvestOffer {
                offer: HarvestDecisionOffer {
                    offer_id: "pause-before-fields".into(),
                    card_id: "fixture".into(),
                    player: owner,
                    stage: HarvestSubStage::FieldPhase,
                    discard_down_to: vec![],
                    follow_up: None,
                    optional: true,
                },
                follow_up_choices: vec![],
            });
            let step = game.apply_with_decisions(take(Space::ClayPit)).unwrap();
            assert!(matches!(step, Transition::Paused(_)));
            assert_eq!(hosted_count(&game), 0);
            assert_eq!(game.public.workers_placed, vec![2, 2]);
            assert_eq!(game.public.used.len(), 3);
            let history = &game.public.round_placement_history;
            assert_eq!(history.returned_card_workers.len(), 1);
            assert_eq!(history.returned_card_workers[0].card_id, CARD);
            let json = serde_json::to_string(history).unwrap();
            let restored: crate::worker_relocation::RoundPlacementHistory =
                serde_json::from_str(&json).unwrap();
            assert_eq!(&restored, history);
            game.validate().unwrap();

            let step = game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice: HarvestDecisionChoice::Decline,
                    chosen_follow_up: None,
                    sites: vec![],
                })
                .unwrap();
            assert_eq!(step, Transition::Completed);
            game.validate().unwrap();
            let history = &game.public.round_placement_history;
            if round == 14 {
                assert!(game.public.finished);
                assert_eq!(history.returned_card_workers.len(), 1);
                game.public.round_placement_history.clear();
                assert!(game.validate().is_err(), "missing card placement");
            } else {
                assert_eq!(game.public.round, round + 1);
                assert!(history.returned_card_workers.is_empty());
            }
        }
    }

    #[test]
    fn d103_other_spaces_stay_silent_and_headless_declines() {
        let (mut other, op0) = fishing_ready_game();
        let tr = other
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(tr, Transition::Completed, "only Fishing and Reed Bank");
        assert_eq!(other.public.players[op0].supply.food, 2);

        let (mut headless, hp0) = fishing_ready_game();
        headless
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert!(!headless.has_pending(), "headless play declines for real");
        assert_eq!(headless.public.players[hp0].supply.food, 3);
        assert_eq!(hosted_count(&headless), 0);
    }
}
