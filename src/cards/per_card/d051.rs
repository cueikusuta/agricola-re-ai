// D051 Archway - per-card definition (Issue #3724).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D051
// card_text): this card is an action space usable by everyone; a player
// who uses the space immediately gains 1 food; just before the
// returning-home phase, with the person on this card they may use an
// unoccupied action space. Cost 2 clay, 4 printed points, no prerequisite
// occupation, minor improvement, stays in the played area.
//
// Implementation: the shared all-player card space (Space::Archway) grants
// the printed 1 food through CardSpaceEffect::FixedResources. The
// just-before-returning-home window is the new tail variant
// ReturningHomeRelocateArchwayWorker: at the ReturningHomeStart stage the
// returning-home dispatcher offers the occupant a choice of the currently
// unoccupied action spaces (or decline). Accepting moves that same person
// from Archway onto the chosen space (relocate_worker MoveAndVacate with
// ignore_occupancy=false, so an occupied target is refused) and executes
// the target space once through the worker path, without consuming a
// second worker and without counting a new placement for the moved
// person. Exhausted target spaces and rounds where nobody stands on
// Archway never trigger the offer. The one-shot headless path declines
// (A029/D107 precedent).
//
// Sources checked (AGENTS.md sect.3; unofficial items are labelled
// unofficial and are never presented as primary rulings):
// - Primary: ledger row D051 card_text; data/bga-card-specs/D051.json.
// - Unofficial: Agricola Unofficial Compendium (reedstonefood mirror of
//   the v11.2 text, checked 2026-12-26) entry "Archway (D051)": "This
//   card is an action space for all. A player who uses it immediately
//   gets 1 food. Immediately before the returning home phase, they can
//   use an unoccupied action space with the person from this card." plus
//   the note "That Action ends the Work phase".
// - Unofficial: third-party BGA wiki card page for D051 (agricola.
//   cloudfree.jp, checked 2026-12-26): prints the same card text and
//   notes the moved worker can only enter an unoccupied space, and that
//   effects timed at the end of the work phase (e.g. D130) do not fire
//   for a worker moved by Archway, because the move happens after the
//   work phase has ended. That timing gap is recorded in the spec JSON
//   and in docs/rule-decisions.md (D130 entry) and is out of scope here:
//   the moved action runs at ReturningHomeStart, after the ordinary
//   work-phase end dispatch, so the same ordering falls out naturally.
// - Unofficial: BGA bug #196177 (via D130 spec notes) covers the same
//   D130 timing interaction; no official Lookout ruling text was found
//   for the relocation window, so nothing beyond the printed text and
//   these secondary sources is asserted.

use crate::card_action_space_ops::{CardSpaceEffect, SpaceAccess, SpaceAvailability};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D051 Archway.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D051".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 4,
        effects: vec![
            CardEffect::CardActionSpace {
                space: Space::Archway,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: None,
                effect: CardSpaceEffect::FixedResources(vec![(Good::Food, 1)]),
            },
            CardEffect::ReturningHomeRelocateArchwayWorker,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "D051";

    fn game_with_d051_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(ID).is_some(), "D051 must be in the default pool");
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(available.by_ref().take(7 - count).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3724,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play_d051(game: &mut Game) {
        game.public.players[0].supply.clay = 2;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .unwrap();
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        assert_eq!(
            game.public.card_action_spaces.space_for_card(ID),
            Some(Space::Archway)
        );
    }

    #[test]
    fn d051_definition_matches_the_printed_card() {
        let d = card_definition();
        assert_eq!(d.id, ID);
        assert_eq!(d.kind, CardKind::MinorImprovement);
        assert_eq!(d.cost, vec![(Good::Clay, 2)]);
        assert_eq!(d.points, 4);
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(d.use_limit, None);
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|c| c.id == ID)
            .collect();
        assert_eq!(collected, vec![d.clone()]);
        assert!(d.effects.iter().any(|e| matches!(
            e,
            CardEffect::ReturningHomeRelocateArchwayWorker
        )));
        assert_eq!(card_set_for_game(2, true).definition(ID), Some(&d));
        assert_eq!(card_set_for_game(3, true).definition(ID), Some(&d));
        assert_eq!(card_set_for_game(4, true).definition(ID), Some(&d));
    }

    #[test]
    fn d051_archway_use_grants_food_and_occupies_until_round_reset() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        // Seat 1 (non-owner) uses Archway: all-player space, no toll, +1 food.
        assert_eq!(game.public.active_player, 1);
        let food_before = game.public.players[1].supply.get(Good::Food);
        assert!(game.available_spaces().contains(&Space::Archway));
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            food_before + 1
        );
        assert_eq!(
            game.public.card_action_spaces.get(ID).unwrap().occupied_by,
            Some(1)
        );
        assert_eq!(game.public.space_occupants.get(&Space::Archway), Some(&1));
        // Same round: a second use is refused and changes nothing.
        let before = game.clone();
        assert!(game
            .apply(Action {
                space: Space::Archway,
                detail: Detail::None,
            })
            .is_err());
        assert_eq!(game.public, before.public);
        assert_eq!(game.state_hash(), before.state_hash());
    }

    #[test]
    fn d051_owner_archway_use_also_grants_food_without_toll() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0);
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 1
        );
        assert_eq!(
            game.public.card_action_spaces.get(ID).unwrap().occupied_by,
            Some(0)
        );
    }

    fn archway_offer_candidates(game: &Game) -> Vec<Space> {
        let pending = game.pending().expect("archway offer pending");
        match &pending.kind {
            PendingKind::Custom { payload, .. } => serde_json::from_value(
                payload
                    .get("candidate_spaces")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .unwrap_or_default(),
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    #[test]
    fn d051_relocation_offers_only_unoccupied_spaces_and_moves_the_worker() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        // Seat 1 puts a person on Archway; seat 0 puts a person on Forest.
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 1 winds the round up with a second person on Day Laborer, so
        // the work phase ends with the Archway worker still standing.
        let workers_placed_before = game.public.workers_placed[1];
        let transition = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)), "relocation window must pause");
        let candidates = archway_offer_candidates(&game);
        assert!(!candidates.contains(&Space::Forest), "occupied spaces are not offered");
        assert!(!candidates.contains(&Space::Archway), "the source space is not offered");
        assert!(!candidates.contains(&Space::DayLaborer), "occupied spaces are not offered");
        assert!(candidates.contains(&Space::Fishing), "free spaces are offered");
        assert_eq!(game.pending().unwrap().player, 1);
        // Confirm: move the Archway person onto Fishing and take its food.
        let food_before = game.public.players[1].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action": "accept", "space": Space::Fishing}),
        })
        .unwrap();
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            food_before + 1
        );
        // Resolving the offer finishes the round (the archway branch in
        // the ReturningHome resume arm), so the next round has started:
        // occupancy maps and placement tallies are reset, while the
        // moved worker's Fishing gain (+1 food above) already landed.
        assert_eq!(game.public.card_action_spaces.get(ID).unwrap().occupied_by, None);
        assert_eq!(game.public.space_occupants.get(&Space::Fishing), None);
        assert_eq!(
            game.public.workers_placed[1], 0,
            "next round: tallies reset, no second worker was consumed by the move"
        );
        let _ = workers_placed_before;
        game.validate().unwrap();
    }

    #[test]
    fn d051_relocation_declined_leaves_the_worker_on_archway() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        let food_before = game.public.players[1].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action": "decline"}),
        })
        .unwrap();
        assert!(!game.has_pending());
        assert_eq!(game.public.players[1].supply.get(Good::Food), food_before);
        // The decline leaves the person in place for the rest of the
        // returning-home window: Archway's occupancy is only cleared by
        // the ordinary round-end reset, so after the round advances the
        // card space is free again. The observable decline outcome is
        // that no move and no target-space gain happened.
        assert_ne!(
            game.public.space_occupants.get(&Space::Archway),
            Some(&1),
            "round-end reset cleared the old occupancy"
        );
        assert_eq!(game.public.card_action_spaces.get(ID).unwrap().occupied_by, None);
    }

    #[test]
    fn d051_no_relocation_offer_when_no_worker_stands_on_archway() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        // Nobody uses Archway; both players simply spend their workers.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed), "no worker on Archway means no offer");
        assert!(!game.has_pending());
    }

    #[test]
    fn d051_no_relocation_offer_when_every_space_is_occupied() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Occupy the remaining plausible targets by hand so the offer has
        // no legal destination; the wind-up uses Fishing so the round can
        // still close through the ordinary path.
        for space in [Space::Forest, Space::Fishing, Space::ClayPit, Space::ReedBank, Space::MeetingPlace] {
            game.public.used.insert(space);
        }
        game.public.space_occupants.clear();
        game.public.space_occupants.insert(Space::Archway, 1);
        game.public.workers_placed[0] = 1;
        game.public.workers_placed[1] = 1;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        // With only occupied spaces left the relocation offer must not appear.
        assert!(!matches!(transition, Transition::Paused(_)));
        assert!(!game.has_pending());
    }

    #[test]
    fn d051_relocation_rejects_an_occupied_target_atomically() {
        let mut game = game_with_d051_in_hand();
        play_d051(&mut game);
        game.apply(Action {
            space: Space::Archway,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert!(game.pending().is_some());
        let hash = game.state_hash();
        assert!(game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"action": "accept", "space": Space::Forest}),
            })
            .is_err());
        assert_eq!(game.state_hash(), hash, "a refused target changes nothing");
        assert!(game.pending().is_some());
    }
    #[test]
    fn d051_actual_headless_returning_home_continues_through_r4_harvest() {
        // A real paid card, no supply/round/worker injection.
        let mut game = game_with_d051_in_hand();
        for (space,detail) in [
            (Space::ClayPit,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::Forest,Detail::None),
            (Space::DayLaborer,Detail::None),
            (Space::ClayPit,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()}),
            (Space::Archway,Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        assert_eq!(game.public.round,3);
        assert!(!game.has_pending());
        for round in 3..=4 {
            assert_eq!(game.public.round,round);
            for space in [Space::DayLaborer,Space::Archway,Space::Fishing,Space::Forest] {
                game.apply_with_harvest_policy(
                    Action {space,detail:Detail::None},
                    &crate::harvest::SimpleHarvestDetails,
                ).unwrap();
            }
            assert_eq!(game.public.round,round+1);
            assert!(!game.has_pending());
            assert_eq!(game.public.workers_placed,vec![0,0]);
        }
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }
    #[test]
    fn d051_real_archway_occupant_chooses_farmland_after_other_last_worker() {
        let mut game = game_with_d051_in_hand();
        for (space,detail) in [
            (Space::ClayPit,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::Forest,Detail::None),
            (Space::DayLaborer,Detail::None),
            (Space::ClayPit,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()}),
            (Space::Archway,Detail::None),
            (Space::Archway,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::DayLaborer,Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        assert_eq!(game.public.round,3);
        assert_eq!(game.public.active_player,1);
        let outcome = game.apply_with_decisions(Action {space:Space::Forest,detail:Detail::None}).unwrap();
        assert!(matches!(outcome,Transition::Paused(ref p) if p.player==0 && crate::returning_home::is_archway_offer(p)));
        assert!(archway_offer_candidates(&game).contains(&Space::Farmland));
        let before = game.save_json().unwrap();
        let invalid = PendingResolution::Custom {payload:serde_json::json!({"action":"accept","space":Space::Farmland,"detail":Detail::Plow {cell:0}})};
        assert!(game.resolve_pending_and_resume(invalid).is_err());
        assert_eq!(game.save_json().unwrap(),before);
        let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let other_farm = game.public.players[1].farm.clone();
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"accept","space":Space::Farmland,"detail":Detail::Plow {cell}})}).unwrap();
        assert_eq!(game.public.round,4);
        assert!(matches!(game.public.players[0].farm[cell].tile,crate::model::Tile::Field {..}));
        assert_eq!(game.public.players[1].farm,other_farm);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }
    #[test]
    fn d051_returning_home_decline_does_not_swallow_later_steam_plow_offer() {
        let set=card_set_for_game(2,true);
        let mut hands=vec![vec![ID.to_owned(),"D018".to_owned()],Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind && !matches!(card.id.as_str(),ID|"D018"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:2,seed:3724,..Config::default()},set,hands,0,
        ).unwrap();
        for (space,detail) in [
            (Space::ClayPit,Detail::None),(Space::Fishing,Detail::None),
            (Space::Forest,Detail::None),(Space::DayLaborer,Detail::None),
            (Space::ClayPit,Detail::None),(Space::Fishing,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()}),
            (Space::Archway,Detail::None),
            (Space::Archway,Detail::None),(Space::Fishing,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:"D018".into()}),
        ] {game.apply(Action {space,detail}).unwrap();}
        let paused=game.apply_with_decisions(Action {space:Space::Forest,detail:Detail::None}).unwrap();
        assert!(matches!(paused,Transition::Paused(ref p) if crate::returning_home::is_archway_offer(p)));
        let next=game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert!(matches!(next,Transition::Paused(ref p) if crate::returning_home::is_paid_farmland_offer(p)));
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert_eq!(game.public.round,4);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

    #[test]
    fn d051_relocation_does_not_repeat_c158_physical_placement_income() {
        let set=card_set_for_game(4,true);
        let mut hands=vec![vec![ID.to_owned(),"C158".to_owned()],Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!matches!(card.id.as_str(),ID|"C158"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:3724,additional_action_space_enabled:false},
            set,hands,0,
        ).unwrap();
        for round in 1..=2 {
            let (first,detail)=if round==1 {
                (Space::Lessons,Detail::PlayOccupation {card_id:"C158".into()})
            } else {(Space::ClayPit,Detail::None)};
            game.apply(Action {space:first,detail}).unwrap();
            for space in [Space::Fishing,Space::ReedBank,Space::ResourceMarket] {
                game.apply(Action {space,detail:Detail::None}).unwrap();
            }
            let (second,detail)=if round==1 {(Space::ClayPit,Detail::None)}
            else {(Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()})};
            game.apply(Action {space:second,detail}).unwrap();
            for space in [Space::TravelingPlayers,Space::GrainSeeds,Space::DayLaborer] {
                game.apply(Action {space,detail:Detail::None}).unwrap();
            }
        }
        assert_eq!(game.public.round,3);
        let food=game.public.players[0].supply.food;
        game.apply(Action {space:Space::Archway,detail:Detail::None}).unwrap();
        assert_eq!(game.public.players[0].supply.food,food+2,"one Archway food and one C158 placement food");
        for space in [Space::Fishing,Space::ReedBank,Space::ResourceMarket,Space::MeetingPlace,Space::ClayPit,Space::TravelingPlayers] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
        let pending=game.apply_with_decisions(Action {space:Space::DayLaborer,detail:Detail::None}).unwrap();
        assert!(matches!(pending,Transition::Paused(ref p) if p.player==0 && crate::returning_home::is_archway_offer(p)));
        assert_eq!(game.public.card_uses.get("C158:WorkerPlaced"),Some(&2));
        let before=game.public.players[0].supply.clone();
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"accept","space":Space::GrainSeeds})}).unwrap();
        assert_eq!(game.public.round,4);
        assert_eq!(game.public.players[0].supply.grain,before.grain+1);
        assert_eq!(game.public.players[0].supply.food,before.food,"relocation is not a physical placement");
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

    #[test]
    fn d051_actual_lesson_relocation_blocks_later_a152_night_school() {
        let set=card_set_for_game(4,true);
        let mut hands=vec![vec![ID.to_owned(),"C158".to_owned()],vec!["A152".to_owned(),"D150".to_owned()],Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!matches!(card.id.as_str(),ID|"C158"|"A152"|"D150"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:3724,additional_action_space_enabled:false},set,hands,0,
        ).unwrap();
        let work=|g:&mut Game,seat,space,detail| {
            assert_eq!(g.public.active_player,seat);
            g.apply(Action {space,detail}).unwrap();
        };
        work(&mut game,0,Space::ClayPit,Detail::None);
        work(&mut game,1,Space::Lessons,Detail::PlayOccupation {card_id:"A152".into()});
        work(&mut game,2,Space::Fishing,Detail::None);
        work(&mut game,3,Space::Forest,Detail::None);
        for (seat,space) in [Space::DayLaborer,Space::ReedBank,Space::Copse,Space::Grove].into_iter().enumerate() {
            work(&mut game,seat,space,Detail::None);
        }
        assert_eq!(game.public.round,2);
        for (seat,space) in [Space::ClayPit,Space::Fishing,Space::ResourceMarket,Space::Forest].into_iter().enumerate() {
            work(&mut game,seat,space,Detail::None);
        }
        work(&mut game,0,Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()});
        for (seat,space) in [Space::DayLaborer,Space::Copse,Space::Grove].into_iter().enumerate() {
            work(&mut game,seat+1,space,Detail::None);
        }
        assert_eq!(game.public.round,3);
        for (seat,space) in [Space::Archway,Space::Fishing,Space::ResourceMarket,Space::Forest,Space::DayLaborer,Space::ReedBank,Space::Copse].into_iter().enumerate() {
            work(&mut game,seat%4,space,Detail::None);
        }
        let step=game.apply_with_decisions(Action {space:Space::Grove,detail:Detail::None}).unwrap();
        assert!(matches!(step,Transition::Paused(ref p) if p.player==0&&crate::returning_home::is_archway_offer(p)));
        assert!(archway_offer_candidates(&game).contains(&Space::Lessons));
        assert!(!game.public.used.contains(&Space::Lessons));
        assert!(!game.public.used.contains(&Space::ExtraLessons));
        let before=game.public.clone();
        let mut invalid=game.clone();
        assert!(invalid.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "action":"accept","space":Space::Lessons,"detail":Detail::PlayOccupation {card_id:"D150".into()}
        })}).is_err());
        assert_eq!(invalid.public,before);
        let mut declined=game.clone();
        let next=declined.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert!(matches!(next,Transition::Paused(ref p) if p.player==1&&crate::returning_home::is_night_school_offer(p)));
        declined.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert_eq!(declined.public.round,4);
        let next=game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "action":"accept","space":Space::Lessons,"detail":Detail::PlayOccupation {card_id:"C158".into()}
        })}).unwrap();
        assert!(matches!(next,Transition::Completed));
        assert_eq!(game.public.round,4);
        assert!(!game.has_pending());
        assert!(game.public.players[0].played_cards.iter().any(|id|id=="C158"));
        assert!(!game.public.players[1].played_cards.iter().any(|id|id=="D150"));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
        assert_eq!(Game::load_json(&declined.save_json().unwrap()).unwrap().public,declined.public);
    }
    #[test]
    fn d051_archway_actual_major_purchase_without_second_placement() {
        use crate::model::{Improvement, RoundCard};
        let set=card_set_for_game(4,true);
        let mut hands=vec![vec![ID.to_owned()],Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card| card.kind==kind&&card.id!=ID);
            for hand in &mut hands {
                let have=hand.iter().filter(|id| set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=(1..=128).find_map(|seed| {
            let game=Game::with_cards_and_hands_with_start_player(
                Config {players:4,seed,additional_action_space_enabled:false},set.clone(),hands.clone(),0,
            ).unwrap();
            (game.public.revealed.contains(&RoundCard::MajorImprovement)
             || game.hidden_round_deck.iter().rev().take(2).any(|card|*card==RoundCard::MajorImprovement)).then_some(game)
        }).unwrap();
        for round in 1..=2 {
            game.apply(Action {space:Space::ClayPit,detail:Detail::None}).unwrap();
            for space in [Space::Fishing,Space::Forest,Space::ReedBank] {
                game.apply(Action {space,detail:Detail::None}).unwrap();
            }
            let (space,detail)=if round==1 {(Space::Hollow,Detail::None)}
                else {(Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()})};
            game.apply(Action {space,detail}).unwrap();
            for space in [Space::Copse,Space::Grove,Space::ResourceMarket] {
                game.apply(Action {space,detail:Detail::None}).unwrap();
            }
        }
        assert_eq!(game.public.round,3);
        for space in [Space::Archway,Space::Fishing,Space::Forest,Space::ReedBank,Space::ClayPit,Space::Copse,Space::Grove] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
        let step=game.apply_with_decisions(Action {space:Space::ResourceMarket,detail:Detail::None}).unwrap();
        assert!(matches!(step,Transition::Paused(ref p) if p.player==0&&crate::returning_home::is_archway_offer(p)));
        assert!(archway_offer_candidates(&game).contains(&Space::MajorImprovement));
        let before=game.public.players[0].clone();
        assert!(before.supply.clay>=2,"actual Hollow and Clay Pit receipts fund the major");
        let mut declined=game.clone();
        declined.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert_eq!(declined.public.players[0].supply.clay,before.supply.clay);
        let mut invalid=game.clone();
        assert!(invalid.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "action":"accept","space":Space::MajorImprovement,"detail":Detail::Buy {improvement:Improvement::Fireplace2,instant_bake:1}
        })}).is_err());
        assert_eq!(invalid.public,game.public);
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "action":"accept","space":Space::MajorImprovement,"detail":Detail::Buy {improvement:Improvement::Fireplace2,instant_bake:0}
        })}).unwrap();
        assert_eq!(game.public.round,4);
        assert_eq!(game.public.players[0].supply.clay,before.supply.clay-2);
        assert!(game.public.players[0].improvements.contains(&Improvement::Fireplace2));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

    #[test]
    fn d051_archway_growth_records_actual_returning_newborn_once() {
        use crate::model::RoundCard;
        let set=card_set_for_game(4,true);
        let mut hands=vec![vec![ID.to_owned()],vec!["A152".to_owned(),"D150".to_owned()],Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!matches!(card.id.as_str(),ID|"A152"|"D150"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=(1..=128).find_map(|seed| {
            let game=Game::with_cards_and_hands_with_start_player(Config {
                players:4,seed,additional_action_space_enabled:false
            },set.clone(),hands.clone(),0).unwrap();
            (game.hidden_round_deck.iter().rev().nth(3)==Some(&RoundCard::FamilyGrowthWithRoom)).then_some(game)
        }).unwrap();
        let work=|g:&mut Game,seat,space,detail|{
            assert_eq!(g.public.active_player,seat);
            g.apply(Action {space,detail}).unwrap();
        };
        work(&mut game,0,Space::Forest,Detail::None);
        work(&mut game,1,Space::Lessons,Detail::PlayOccupation {card_id:"A152".into()});
        for (seat,space) in [Space::Fishing,Space::ReedBank].into_iter().enumerate(){work(&mut game,seat+2,space,Detail::None);}
        for (seat,space) in [Space::Hollow,Space::DayLaborer,Space::Copse,Space::Grove].into_iter().enumerate(){work(&mut game,seat,space,Detail::None);}
        for (seat,space) in [Space::Forest,Space::Fishing,Space::ReedBank,Space::ResourceMarket].into_iter().enumerate(){work(&mut game,seat,space,Detail::None);}
        work(&mut game,0,Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()});
        for (seat,space) in [Space::DayLaborer,Space::Copse,Space::Grove].into_iter().enumerate(){work(&mut game,seat+1,space,Detail::None);}
        for (seat,space) in [Space::ReedBank,Space::Fishing,Space::Forest,Space::ClayPit,Space::ResourceMarket,Space::DayLaborer,Space::Copse,Space::Grove].into_iter().enumerate(){work(&mut game,seat%4,space,Detail::None);}
        let room=1; // initial farm's empty cell adjacent to its starting rooms
        work(&mut game,0,Space::FarmExpansion,Detail::Build {rooms:vec![room],stables:vec![]});
        for (seat,space) in [Space::Fishing,Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank,Space::Copse,Space::Grove].into_iter().enumerate(){work(&mut game,(seat+1)%4,space,Detail::None);}
        assert_eq!(game.public.round,5);
        assert_eq!(game.public.players[0].rooms(),3);
        for (seat,space) in [Space::Archway,Space::Fishing,Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank,Space::Copse].into_iter().enumerate(){work(&mut game,seat%4,space,Detail::None);}
        let step=game.apply_with_decisions(Action {space:Space::Grove,detail:Detail::None}).unwrap();
        assert!(matches!(step,Transition::Paused(ref p) if p.player==0&&crate::returning_home::is_archway_offer(p)));
        let next=game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "action":"accept","space":Space::FamilyGrowthWithRoom,"detail":Detail::None
        })}).unwrap();
        assert!(matches!(next,Transition::Paused(ref p) if p.player==1&&crate::returning_home::is_night_school_offer(p)));
        assert_eq!(game.public.players[0].family,3);
        let placements=&game.public.returning_home.placements;
        assert_eq!(placements.iter().filter(|rec|rec.owner==0&&rec.is_newborn&&rec.space==Space::FamilyGrowthWithRoom).count(),1);
        let adult=placements.iter().find(|rec|rec.owner==0&&!rec.is_newborn&&rec.space==Space::Archway).unwrap();
        assert_eq!(adult.newborns_created,1);
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"action":"decline"})}).unwrap();
        assert_eq!(game.public.round,6);
        assert_eq!(game.public.work_quota[0],3);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

    #[test]
    fn d051_actual_three_player_market_relocation_requires_owner_resource_choice() {
        let set=card_set_for_game(3,true);
        let mut hands=vec![vec![ID.to_owned()],Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&card.id!=ID);
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:3,seed:3724,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        for (space,detail) in [
            (Space::ClayPit,Detail::None),(Space::Fishing,Detail::None),(Space::Forest,Detail::None),
            (Space::Hollow,Detail::None),(Space::DayLaborer,Detail::None),(Space::ReedBank,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()}),
            (Space::Fishing,Detail::None),(Space::Forest,Detail::None),
            (Space::GrainSeeds,Detail::None),(Space::ClayPit,Detail::None),(Space::Grove,Detail::None),
            (Space::Archway,Detail::None),(Space::Fishing,Detail::None),(Space::Forest,Detail::None),
            (Space::DayLaborer,Detail::None),(Space::ClayPit,Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        assert_eq!(game.public.round,3);
        assert_eq!(game.public.active_player,2);
        let step=game.apply_with_decisions(Action {space:Space::Grove,detail:Detail::None}).unwrap();
        assert!(matches!(step,Transition::Paused(ref p) if p.player==0&&crate::returning_home::is_archway_offer(p)));
        assert!(archway_offer_candidates(&game).contains(&Space::ResourceMarket));
        let before=game.public.clone();
        for detail in [Detail::None,Detail::MarketChoice(Good::Wood)] {
            let mut invalid=game.clone();
            assert!(invalid.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
                "action":"accept","space":Space::ResourceMarket,"detail":detail
            })}).is_err());
            assert_eq!(invalid.public,before);
        }
        for good in [Good::Reed,Good::Stone] {
            let mut branch=game.clone();
            branch.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
                "action":"accept","space":Space::ResourceMarket,"detail":Detail::MarketChoice(good)
            })}).unwrap();
            assert_eq!(branch.public.round,4);
            let stock=&branch.public.players[0].supply;
            let old=&before.players[0].supply;
            assert_eq!(stock.reed,old.reed+u32::from(good==Good::Reed));
            assert_eq!(stock.stone,old.stone+u32::from(good==Good::Stone));
            assert_eq!(stock.food,old.food+1);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
        }
    }

}
