use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Skillful Renovator. The renovation reward includes people already placed
/// this round even if the renovation itself did not require a placement.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C119".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 1,
            },
            CardEffect::AfterRenovationGainPerWorkerPlaced { good: Good::Wood },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, House, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution};

    fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }

    fn other_workers(game: &mut Game) {
        for (i, space) in [Space::ClayPit, Space::GrainSeeds, Space::Copse]
            .into_iter()
            .enumerate()
        {
            work(game, i + 1, space, Detail::None);
        }
    }

    // Use real hands and four rounds of work. Seat 1 also collects enough
    // clay and reed to renovate, independently of the owner's cards.
    fn round_five(with_ladder: bool) -> Game {
        round_five_for(with_ladder, 0)
    }

    pub(crate) fn round_five_for(with_ladder: bool, owner: usize) -> Game {
        let set = card_set_for_game(4, true);
        let ids = ["C119", "D013", "D081"];
        let mut hands = vec![ids.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !ids.contains(&card.id.as_str()));
            for hand in &mut hands {
                let held = hand
                    .iter()
                    .filter(|id| set.definition(id).unwrap().kind == kind)
                    .count();
                hand.extend(pool.by_ref().take(7 - held).map(|card| card.id.clone()));
            }
        }
        hands.rotate_right(owner);
        let mut game = (1..=64)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    owner,
                )
                .unwrap();
                (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                    .then_some(game)
            })
            .unwrap();
        let work = |game: &mut Game, offset: usize, space, detail| {
            self::work(game, (owner + offset) % 4, space, detail);
        };
        for round in 1..=4 {
            assert_eq!(game.public.round, round);
            match round {
                1 => {
                    let before = game.public.players[owner].supply.clone();
                    work(
                        &mut game,
                        0,
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "C119".into(),
                        },
                    );
                    let after = &game.public.players[owner].supply;
                    assert_eq!(after.wood, before.wood + 1);
                    assert_eq!(after.clay, before.clay + 1);
                }
                2 | 3 => work(&mut game, 0, Space::ResourceMarket, Detail::None),
                _ => work(&mut game, 0, Space::Fishing, Detail::None),
            }
            work(&mut game, 1, Space::ClayPit, Detail::None);
            work(&mut game, 2, Space::GrainSeeds, Detail::None);
            work(&mut game, 3, Space::Copse, Detail::None);
            match round {
                1 => work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "D013".into(),
                    },
                ),
                3 if with_ladder => work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "D081".into(),
                    },
                ),
                4 => work(&mut game, 0, Space::Hollow, Detail::None),
                _ => work(&mut game, 0, Space::Forest, Detail::None),
            }
            work(&mut game, 1, Space::ReedBank, Detail::None);
            work(&mut game, 2, Space::Grove, Detail::None);
            work(&mut game, 3, Space::DayLaborer, Detail::None);
        }
        assert_eq!(game.public.round, 5);
        game
    }

    pub(crate) fn renovation() -> Action {
        Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        }
    }

    fn replay(game: &Game) {
        game.validate().unwrap();
        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replayed.public, game.public);
    }

    fn trowel() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "D013".into(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    #[test]
    fn c119_normal_and_edge_count_own_placements_only() {
        let start = round_five(false);
        for ordinal in [1_u32, 2] {
            let mut game = start.clone();
            if ordinal == 2 {
                work(&mut game, 0, Space::Fishing, Detail::None);
                other_workers(&mut game);
            }
            let wood = game.public.players[0].supply.wood;
            game.apply(renovation()).unwrap();
            assert_eq!(game.public.players[0].house, House::Clay);
            assert_eq!(game.public.players[0].supply.wood, wood + ordinal);
            replay(&game);
        }
        let mut game = start;
        work(&mut game, 0, Space::Fishing, Detail::None);
        let wood = game.public.players[0].supply.wood;
        game.apply(renovation()).unwrap();
        assert_eq!(game.public.players[1].house, House::Clay);
        assert_eq!(game.public.players[0].supply.wood, wood);
        replay(&game);
    }

    #[test]
    fn c119_free_renovation_does_not_count_an_extra_person() {
        let start = round_five(false);
        for placed in [0_u8, 1] {
            let mut game = start.clone();
            if placed == 1 {
                work(&mut game, 0, Space::Fishing, Detail::None);
                other_workers(&mut game);
            }
            let wood = game.public.players[0].supply.wood;
            game.apply_free(0, trowel()).unwrap();
            assert_eq!(game.public.players[0].house, House::Stone);
            assert_eq!(game.public.workers_placed[0], placed);
            assert_eq!(game.public.players[0].supply.wood, wood + u32::from(placed));
            replay(&game);
        }
    }

    #[test]
    fn c119_order_preserves_the_count_for_work_and_free_renovations() {
        let mut start = round_five(true);
        work(&mut start, 0, Space::Fishing, Detail::None);
        other_workers(&mut start);
        let wood = start.public.players[0].supply.wood;
        for free in [false, true] {
            let mut game = start.clone();
            if free {
                game.apply_free(0, trowel()).unwrap();
            } else {
                game.apply_with_decisions(renovation()).unwrap();
            }
            let PendingKind::ChooseTriggerOrder { triggers, .. } = &game.pending().unwrap().kind
            else {
                panic!("C119 and D081 must offer an order");
            };
            assert_eq!(triggers.len(), 2);
            assert!(triggers.iter().any(|(id, _, _)| id == "C119"));
            let saved = game.save_json().unwrap();
            for chosen_order in [vec![0, 1], vec![1, 0]] {
                let mut branch = Game::load_json(&saved).unwrap();
                branch
                    .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                        chosen_order,
                    })
                    .unwrap();
                assert!(branch.pending().is_none());
                let expected = if free { 1 } else { 2 };
                assert_eq!(branch.public.workers_placed[0], expected);
                assert_eq!(
                    branch.public.players[0].supply.wood,
                    wood + u32::from(expected)
                );
                replay(&branch);
            }
        }
    }
}
