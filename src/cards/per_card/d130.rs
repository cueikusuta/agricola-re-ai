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
    fn d130_pool_and_owner_history() {
        assert!(card_set_for_game(2, true).definition(ID).is_none());
        for count in [3, 4] {
            let set = card_set_for_game(count, true);
            assert_eq!(set.definition(ID).unwrap().kind, CardKind::Occupation);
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
