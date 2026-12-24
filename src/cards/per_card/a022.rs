// A022 電報 (Telegram) - per-card definition (Issue #3083).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for A022 電報 (Telegram).
///
/// Minor improvement, cost 2 food, 1 printed point.
/// On play, add the number of fences remaining in the owner's supply
/// (`15 - player.fences.len()`) to the current round and mark that round space.
/// At the start of that round, grant 1 temporary worker from supply that can
/// be placed in that round only (`TemporaryWorkerReturnPolicy::ReturnToSupply`),
/// excluded from harvest feeding and family-size scoring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A022".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 1,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::FencesInSupply,
            payloads: vec![RoundSpacePayload::Marker],
            action: None,
            from_supply: false,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
    use crate::model::{Config, Game, Good, RoundSpacePayload};
    use crate::worker_placement_ops::{
        grant_temporary_worker_to_seat, return_round_temporary_workers,
        seat_family_count_for_feeding, seat_temporary_workers_remaining,
        seat_total_placeable_workers, take_next_seat_worker_kind, TemporaryWorkerReturnPolicy,
        WorkerTokenKind,
    };

    #[test]
    fn a022_definition_shape_matches_spec() {
        let def = card_definition();
        assert_eq!(def.id, "A022");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Food, 2)]);
        assert_eq!(def.points, 1);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::FencesInSupply,
                payloads: vec![RoundSpacePayload::Marker],
                action: None,
                from_supply: false,
            }]
        );
    }

    #[test]
    fn a022_fences_in_supply_target_round_resolution() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 22,
            ..Config::default()
        });
        let player = &mut game.public.players[0];

        // 0 fences built => 15 in supply => round 1 + 15 = 16 (> 14) => None.
        assert_eq!(
            RoundSpaceTargets::FencesInSupply.resolve(1, player),
            vec![None]
        );

        // 10 fences built => 5 in supply => round 1 + 5 = 6.
        for i in 0..10 {
            player.fences.insert(crate::model::FenceEdge {
                r: i / 5,
                c: i % 5,
                horizontal: true,
            });
        }
        assert_eq!(
            RoundSpaceTargets::FencesInSupply.resolve(1, player),
            vec![Some(6)]
        );

        // All 15 fences built => 0 in supply => None.
        for i in 10..15 {
            player.fences.insert(crate::model::FenceEdge {
                r: i / 5,
                c: i % 5,
                horizontal: true,
            });
        }
        assert_eq!(
            RoundSpaceTargets::FencesInSupply.resolve(1, player),
            vec![None]
        );
    }

    #[test]
    fn a022_temporary_worker_lifecycle() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 22,
            ..Config::default()
        });

        // At the marked round start, A022 grants 1 temporary worker (ReturnToSupply).
        grant_temporary_worker_to_seat(
            &mut game.public,
            0,
            "A022",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );

        // Feeding and family size remain 2 (temporary worker excluded).
        assert_eq!(seat_family_count_for_feeding(&game.public, 0), 2);
        assert_eq!(game.public.work_quota[0], 2);
        assert_eq!(seat_total_placeable_workers(&game.public, 0), 3);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);

        // Placement order: regular family members first, then A022 temporary worker.
        assert_eq!(
            take_next_seat_worker_kind(&mut game.public, 0),
            Some(WorkerTokenKind::RegularFamily)
        );
        game.public.workers_placed[0] = 2;
        assert_eq!(
            take_next_seat_worker_kind(&mut game.public, 0),
            Some(WorkerTokenKind::Temporary {
                source_card_id: "A022".to_owned(),
                return_policy: TemporaryWorkerReturnPolicy::ReturnToSupply,
            })
        );
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);

        // Round-end return clears temporary workers and records ReturnToSupply.
        grant_temporary_worker_to_seat(
            &mut game.public,
            0,
            "A022",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
        let summary = return_round_temporary_workers(&mut game.public);
        assert_eq!(
            summary.temp_returned_to_supply,
            vec![(0, "A022".to_owned())]
        );
        assert!(summary.temp_removed_from_game.is_empty());
        assert!(game.public.temporary_workers.is_empty());
    }
}
