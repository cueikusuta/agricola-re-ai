// D130 日曜大工 (Issue #3727). The ledger and the unofficial D130 wiki
// agree on owner-only non-use. Lookout RE pp. 6-7 place the work phase
// before returning home and require normal room payment. The hook runs
// before D051 can move a worker, including one that plays D130.
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::{owned_used_spaces, Game, Space};
use crate::pending::{Continuation, PendingDecision, PendingKind};

const ID: &str = "D130";

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // The work-phase boundary handles this action, not the on-play dispatcher.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn eligible_owner(game: &Game) -> Option<usize> {
    let owner = game
        .public
        .players
        .iter()
        .position(|p| p.played_cards.iter().any(|id| id == ID))?;
    (!owned_used_spaces(&game.public.used_by_player, owner).contains(&Space::MeetingPlace))
        .then_some(owner)
}

pub(crate) fn offer(game: &mut Game, owner: usize) -> Option<PendingDecision> {
    let player = &game.public.players[owner];
    let default_sites =
        crate::engine::default_room_build_sites(player, 0, Some(game.public.round));
    if default_sites.is_empty() && !crate::engine::can_pay_room_with_wood(player, 0, &game.card_set)
    {
        return None;
    }
    let kind = PendingKind::BuildRooms {
        source_card: ID.to_owned(),
        valid_sites: crate::engine::room_build_candidates(player),
        default_sites,
        reed_discount_per_room: 0,
        // Action identity only. No worker enters or claims Farm Expansion.
        trigger_space: Space::FarmExpansion,
    };
    let mut decision = PendingDecision::new(
        game.next_decision_id,
        owner,
        kind,
        game.state_hash(),
        serde_json::json!({"card": ID, "optional": true}),
    );
    game.next_decision_id += 1;
    decision.continuation = Continuation::AfterWorkPhaseRooms;
    Some(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::model::Config;
    use crate::pending::{PendingResolution, Transition};

    fn scenario() -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 3727,
                ..Config::default()
            },
            card_set_for_game(3, true),
        )
        .unwrap();
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let player = &mut game.public.players[1];
        player.played_cards.push(ID.into());
        player.supply.wood = 10;
        player.supply.reed = 4;
        game.public.used_by_player = vec![Default::default(); 3];
        game.public.workers_placed = game.public.work_quota.clone();
        game
    }

    #[test]
    fn d130_actual_three_player_round_end_room_choice_and_meeting_place_history() {
        let set = card_set_for_game(3, true);
        assert!(set.definition(ID).is_some());
        let mut hands = vec![vec![ID.to_owned()], Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3727,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            g.apply(crate::engine::Action { space, detail }).unwrap();
        };
        use crate::engine::{Action, Detail};
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation { card_id: ID.into() },
        );
        work(&mut game, 1, Space::Grove, Detail::None);
        work(&mut game, 2, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 2, Space::Hollow, Detail::None);
        assert_eq!(game.public.round, 2);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Grove, Detail::None);
        work(&mut game, 2, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        assert_eq!(game.public.active_player, 2);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 6);
        assert_eq!(owner.supply.reed, 2);
        assert!(eligible_owner(&game).is_some());
        for (rival_meeting_place, count) in [(false, 0usize), (false, 1), (true, 1)] {
            let mut branch = game.clone();
            let Transition::Paused(pending) = branch
                .apply_with_decisions(Action {
                    space: if rival_meeting_place {
                        Space::MeetingPlace
                    } else {
                        Space::Hollow
                    },
                    detail: Detail::None,
                })
                .unwrap()
            else {
                panic!("D130 owner must receive a real end-of-work offer");
            };
            assert_eq!(pending.player, 0);
            assert_eq!(branch.public.round, 2);
            assert_eq!(branch.public.workers_placed, branch.public.work_quota);
            assert!(!owned_used_spaces(&branch.public.used_by_player, 0)
                .contains(&Space::FarmExpansion));
            let PendingKind::BuildRooms {
                source_card,
                default_sites,
                ..
            } = pending.kind
            else {
                panic!("expected actual D130 room offer");
            };
            assert_eq!(source_card, ID);
            assert_eq!(default_sites.len(), 1);
            let workers = branch.log.events.iter().filter(|e| e.kind == "work").count();
            assert_eq!(
                branch
                    .resolve_pending_and_resume(PendingResolution::BuildRooms {
                        sites: default_sites[..count].to_vec(),
                    })
                    .unwrap(),
                Transition::Completed
            );
            assert_eq!(branch.public.round, 3);
            let owner = &branch.public.players[0];
            assert_eq!(owner.rooms(), 2 + count);
            assert_eq!(owner.supply.wood, 6 - 5 * count as u32);
            assert_eq!(owner.supply.reed, 2 - 2 * count as u32);
            assert_eq!(
                branch.log.events.iter().filter(|e| e.kind == "work").count(),
                workers
            );
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
            if !rival_meeting_place && count == 0 {
                // The owner still has one full room payment, but their own
                // Meeting Place use in the following work phase excludes D130.
                work(&mut branch, 0, Space::MeetingPlace, Detail::None);
                work(&mut branch, 1, Space::Grove, Detail::None);
                work(&mut branch, 2, Space::ClayPit, Detail::None);
                work(&mut branch, 0, Space::DayLaborer, Detail::None);
                work(&mut branch, 1, Space::Fishing, Detail::None);
                assert_eq!(
                    branch
                        .apply_with_decisions(Action {
                            space: Space::Hollow,
                            detail: Detail::None,
                        })
                        .unwrap(),
                    Transition::Completed
                );
                assert_eq!(branch.public.round, 4);
                assert_eq!(branch.public.players[0].rooms(), 2);
                assert_eq!(branch.public.players[0].supply.wood, 6);
                assert_eq!(branch.public.players[0].supply.reed, 2);
                assert_eq!(
                    Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                    branch.public
                );
            }
        }
    }

    #[test]
    fn d130_actual_last_worker_learns_occupation_before_end_of_work_offer() {
        use crate::engine::{Action, Detail};

        let set = card_set_for_game(3, true);
        let mut hands = vec![Vec::new(), Vec::new(), vec![ID.to_owned()]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3727,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |g: &mut Game, seat, space| {
            assert_eq!(g.public.active_player, seat);
            g.apply(Action { space, detail: Detail::None }).unwrap();
        };
        for (seat, space) in [
            (0, Space::Fishing),
            (1, Space::ClayPit),
            (2, Space::Grove),
            (0, Space::DayLaborer),
            (1, Space::Hollow),
            (2, Space::Forest),
        ] {
            work(&mut game, seat, space);
        }
        assert_eq!(game.public.round, 2);
        for (seat, space) in [
            (0, Space::Fishing),
            (1, Space::ClayPit),
            (2, Space::ReedBank),
            (0, Space::DayLaborer),
            (1, Space::Hollow),
        ] {
            work(&mut game, seat, space);
        }
        assert_eq!(game.public.active_player, 2);
        assert!(!game.will_harvest_after_work());
        let owner = &game.public.players[2];
        let wood = owner.supply.wood;
        let reed = owner.supply.reed;
        assert!(wood >= 5 && reed >= 2);
        assert!(!owner.played_cards.iter().any(|id| id == ID));
        let workers_before = game.public.workers_placed[2];
        let mut ordinary = game.clone();
        work(&mut ordinary, 2, Space::GrainSeeds);
        assert_eq!(ordinary.public.round, 3);
        assert_eq!(ordinary.public.players[2].rooms(), 2);
        let Transition::Paused(pending) = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation { card_id: ID.into() },
            })
            .unwrap()
        else {
            panic!("occupation learned on the actual last worker must receive D130");
        };
        assert_eq!(pending.player, 2);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.workers_placed[2], workers_before + 1);
        assert!(game.public.players[2].played_cards.iter().any(|id| id == ID));
        let PendingKind::BuildRooms { source_card, default_sites, .. } = pending.kind else {
            panic!("expected D130 room offer");
        };
        assert_eq!(source_card, ID);
        assert!(!default_sites.is_empty());
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::BuildRooms {
                sites: vec![default_sites[0]],
            })
            .unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[2].rooms(), 3);
        assert_eq!(game.public.players[2].supply.wood, wood - 5);
        assert_eq!(game.public.players[2].supply.reed, reed - 2);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
    }

    #[test]
    fn d130_pool_and_owner_history() {
        assert!(card_set_for_game(2, true).definition(ID).is_none());
        for count in [3, 4] {
            let set = card_set_for_game(count, true);
            let definition = set.definition(ID).unwrap();
            assert_eq!(definition.kind, CardKind::Occupation);
            assert!(definition.cost.is_empty());
            assert_eq!(definition.points, 0);
            assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        }
        let mut game = scenario();
        game.public.used_by_player[1].insert(Space::MeetingPlace);
        assert!(game.pause_at_night_school().unwrap().is_none());
        game.public.used_by_player.clear();
        game.public.players[1].supply.reed = 1;
        assert!(game.pause_at_night_school().unwrap().is_none());
    }

    #[test]
    fn d130_paid_rooms_or_decline_then_resume_once() {
        for count in 0..=2 {
            let mut game = scenario();
            game.public.used_by_player[0].insert(Space::MeetingPlace);
            let workers = game.public.workers_placed.clone();
            let Some(Transition::Paused(pending)) = game.pause_at_night_school().unwrap() else {
                panic!("expected D130");
            };
            assert_eq!(pending.player, 1);
            assert_eq!(workers, game.public.workers_placed);
            assert!(!game.public.used.contains(&Space::FarmExpansion));
            let PendingKind::BuildRooms { default_sites, .. } = pending.kind else {
                panic!("expected rooms");
            };
            assert_eq!(default_sites.len(), 2);
            let result = game
                .resolve_pending_and_resume(PendingResolution::BuildRooms {
                    sites: default_sites[..count].to_vec(),
                })
                .unwrap();
            assert_eq!(result, Transition::Completed);
            assert_eq!(game.public.round, 2);
            let player = &game.public.players[1];
            assert_eq!(player.rooms(), 2 + count);
            assert_eq!(player.supply.wood, 10 - 5 * count as u32);
            assert_eq!(player.supply.reed, 4 - 2 * count as u32);
        }
    }
}
