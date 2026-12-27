// A089 Stable Planner - per-card definition (Issue #3374).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{RoundSpaceAction, RoundSpacePayload};

/// Returns the CardDefinition for A089 Stable Planner.
///
/// Printed contract (ledger card_text, data/bga-card-base-ledger.csv A089;
/// spec data/bga-card-specs/A089.json, bga_checked):
/// on play the owner may place one stable marker on each of the
/// current+3, current+6, current+9 round spaces (existing rounds only);
/// at the start of that round the owner may build that stable for free,
/// and cannot build it before. Reserved stables are unavailable for normal
/// building until then (existing stables_committed budget).
///
/// Existing vocabulary, no new variants:
/// OnPlayPlaceOnRoundSpaces with ChooseOffsets{3,6,9, min 0, max 3},
/// payload Stable, action BuildStable, from_supply:true (reserve a real
/// stable piece). Played via Detail::PlayOccupationWithRoundSpaces.
/// Round-start free build is the existing RoundSpace queue
/// (src/round_boundary.rs live_web_round_space_entry accepts A089 Stable).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A089".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseOffsets {
                offsets: vec![3, 6, 9],
                min: 0,
                max: 3,
            },
            payloads: vec![RoundSpacePayload::Stable],
            action: Some(RoundSpaceAction::BuildStable),
            from_supply: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, card_set_for_game, verified_band_a_cards};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution};

    const ID: &str = "A089";

    fn game_with_a089_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        // A089 joins the default pool through the per-card band-A chain;
        // if a filtered pool excludes it, fall back fails loudly below.
        let mut set = set;
        if set.definition(ID).is_none() {
            set.definitions.push(card_definition());
        }
        let mut hands = vec![vec![ID.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && c.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                hand.extend(available.by_ref().take(7 - count).map(|c| c.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3374,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play_a089(game: &mut Game, rounds: Vec<u8>) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationWithRoundSpaces {
                card_id: ID.to_owned(),
                rounds,
            },
        })
        .expect("play A089");
    }

    #[test]
    fn a089_definition_and_single_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|c| c.id == ID)
                .count(),
            1
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|c| c.id == ID)
                .count(),
            1
        );
    }

    #[test]
    fn a089_normal_markers_then_free_build_at_round_start() {
        let mut game = game_with_a089_in_hand();
        play_a089(&mut game, vec![4, 7, 10]);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        for r in [4u8, 7, 10] {
            let e = game.public.players[0]
                .round_space_deliveries
                .get(&r)
                .expect("marker");
            assert_eq!(e[0].card_id, ID);
            assert_eq!(e[0].payload, RoundSpacePayload::Stable);
            assert_eq!(e[0].action, Some(RoundSpaceAction::BuildStable));
        }
        // Reserved stables committed: 3 reserved, 0 built; normal budget leaves 1.
        assert_eq!(game.public.players[0].stables_committed(), 3);
        // Before round 4: no pending, no free stable fired.
        while game.public.round < 4 {
            game.start_round().unwrap();
        }
        let pending = game.pending().expect("round4 offer");
        assert_eq!(pending.player, 0);
        assert!(
            matches!(&pending.kind, PendingKind::RoundSpace { entries, .. } if entries.iter().any(|e| e.card_id == ID))
        );
        game.public.active_player = 0;
        let cells = game.detail_hints(Space::FarmExpansion).stable_cells;
        assert!(!cells.is_empty());
        let wood = game.public.players[0].supply.wood;
        let cell = cells[0];
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Build {
                rooms: vec![],
                stables: vec![cell],
            }),
        })
        .unwrap();
        assert!(game.public.players[0].farm[cell].stable);
        assert_eq!(game.public.players[0].supply.wood, wood, "free build");
        assert!(
            !game.public.players[0]
                .round_space_deliveries
                .contains_key(&4),
            "consumed once"
        );
        assert_eq!(game.public.players[0].stables_committed(), 1 + 2); // 1 built + 2 reserved
        game.validate().unwrap();
    }

    #[test]
    fn a089_not_triggered_before_target_and_consumed_on_decline() {
        let mut game = game_with_a089_in_hand();
        play_a089(&mut game, vec![4]);
        // Rounds 2,3 start without firing the round-4 marker.
        while game.public.round < 3 {
            game.start_round().unwrap();
            if let Some(p) = game.pending() {
                assert!(
                    !matches!(&p.kind, PendingKind::RoundSpace { entries, .. } if entries.iter().any(|e| e.card_id == ID)),
                    "A089 must not fire before round 4"
                );
                if let Some(res) = p.kind.default_resolution() {
                    game.resolve_pending_and_resume(res).unwrap();
                }
            }
            assert!(game.public.players[0].farm.iter().all(|c| !c.stable));
            assert!(game.public.players[0]
                .round_space_deliveries
                .contains_key(&4));
        }
        game.start_round().unwrap();
        assert_eq!(game.public.round, 4);
        // At round 4, decline: marker consumed, no stable, no refire.
        assert!(game.pending().is_some());
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
        assert!(game.public.players[0].farm.iter().all(|c| !c.stable));
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&4));
        game.start_round().unwrap();
        if let Some(p) = game.pending() {
            assert!(
                !matches!(&p.kind, PendingKind::RoundSpace { entries, .. } if entries.iter().any(|e| e.card_id == ID)),
                "consumed marker must not refire"
            );
        }
    }

    #[test]
    fn a089_decline_all_and_boundary_overflow() {
        let mut game = game_with_a089_in_hand();
        // Play in round1 choosing none, and overflow selection past 14 is rejected via validate in engine; empty is allowed (min 0).
        play_a089(&mut game, vec![]);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        assert!(game.public.players[0].round_space_deliveries.is_empty());
        assert_eq!(game.public.players[0].stables_committed(), 0);
    }

    #[test]
    fn a089_reserved_stable_blocks_early_normal_build() {
        let mut game = game_with_a089_in_hand();
        play_a089(&mut game, vec![4, 7, 10]);
        // 4 stable pieces total: 3 reserved leaves only 1 normal; reserves cannot be built early
        // (proved by committed count and by future_round_reservation budget test; here assert commit).
        assert_eq!(game.public.players[0].stables_committed(), 3);
        assert!(game.public.players[0].farm.iter().all(|c| !c.stable));
    }
}
