// B108 - data/bga-card-specs/B108.json
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "B108".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::AfterWorkerSpaceBakeBread {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::{
        action_grant_tests::{draft, roundtrip, take},
        Action, Detail,
    };
    use crate::model::{Game, Improvement};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn definition_and_pool() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition("B108").unwrap();
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    fn setup(players: usize, owner: usize, grain: u32, fireplace: bool) -> Game {
        let mut game = draft("B108", players);
        game.cards.hands[0].retain(|id| id != "B108");
        game.public.players[owner].played_cards.push("B108".into());
        if fireplace {
            game.public
                .improvement_market
                .retain(|i| *i != Improvement::Fireplace2);
        }
        let p = &mut game.public.players[0];
        p.supply.grain = grain;
        if fireplace {
            p.improvements.push(Improvement::Fireplace2);
        }
        game
    }

    fn offer(game: &mut Game, space: Space) {
        let result = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(pending) = result else {
            panic!("expected bake offer")
        };
        assert_eq!(pending.player, 0);
        assert!(
            matches!(pending.kind,PendingKind::BakeBread{ref source_card,trigger_space,..} if source_card=="B108" && trigger_space==space)
        );
    }

    #[test]
    fn wood_spaces_offer_optional_baking() {
        for (players, space) in [
            (2, Space::Forest),
            (3, Space::Grove),
            (4, Space::Grove),
            (4, Space::Copse),
        ] {
            for confirmed in [true, false] {
                let mut game = setup(players, 0, 1, true);
                let food = game.public.players[0].supply.food;
                offer(&mut game, space);
                game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed })
                    .unwrap();
                let supply = &game.public.players[0].supply;
                assert_eq!(
                    (supply.grain, supply.food),
                    if confirmed { (0, food + 2) } else { (1, food) }
                );
            }
        }
    }

    #[test]
    fn requires_owner_wood_grain_and_baker() {
        for (space, owner, grain, fireplace) in [
            (Space::ClayPit, 0, 1, true),
            (Space::ReedBank, 0, 1, true),
            (Space::Forest, 1, 1, true),
            (Space::Forest, 0, 0, true),
            (Space::Forest, 0, 1, false),
        ] {
            let mut game = setup(2, owner, grain, fireplace);
            game.apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
            assert!(game.pending.is_none());
            assert_eq!(game.public.active_player, 1);
        }
    }

    fn before_forest() -> (Game, Game) {
        let mut game = draft("B108", 2);
        let initial = game.clone();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B108".into(),
            },
        })
        .unwrap();
        for space in [
            Space::Fishing,
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::ClayPit,
            Space::Fishing,
        ] {
            take(&mut game, space);
        }
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        take(&mut game, Space::DayLaborer);
        (initial, game)
    }

    #[test]
    fn headless_forest_bakes_once_and_replays() {
        let (initial, mut game) = before_forest();
        let food = game.public.players[0].supply.food;
        assert_eq!(game.public.players[0].supply.grain, 1);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert!(game.pending.is_none());
        let supply = &game.public.players[0].supply;
        assert_eq!((supply.grain, supply.food), (0, food + 2));
        roundtrip(initial, &game);
    }

    #[test]
    fn legacy_card_action_space_forest_does_not_offer_baking() {
        let mut game = setup(2, 0, 1, true);
        game.public.card_action_spaces.register_e161_elder_baker(0);
        let grain = game.public.players[0].supply.grain;
        let before = game.public.clone();
        let action = Action {
            space: Space::Forest,
            detail: Detail::UseCardActionSpace {
                card_id: "E161".into(),
            },
        };
        game.execute_worker_with_field_gains(&before.players[0], &action)
            .unwrap();
        let result = game
            .apply_post_work_card_effects(
                0,
                &action,
                &before.players[0],
                crate::engine::PostWorkMode::Commit {
                    offer_order: true,
                    defer_a142: false,
                },
                &before.accumulations,
                &before.animal_accumulations,
            )
            .unwrap();
        assert!(matches!(result, (Transition::Completed, None)));
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.grain, grain + 3);
    }

    #[test]
    fn replay_bake_from_draft() {
        let (initial, mut game) = before_forest();
        offer(&mut game, Space::Forest);
        roundtrip(initial.clone(), &game);
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: false })
            .unwrap();
        assert!(declined.pending.is_none());
        assert_eq!(declined.public.players[0].supply.grain, 1);
        roundtrip(initial.clone(), &declined);
        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .unwrap();
        roundtrip(initial, &game);
    }
}
