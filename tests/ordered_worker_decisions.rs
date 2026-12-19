//! Simultaneous AfterWorker effects must not consume the worker before the
//! owner has resolved the next decision in the chosen order (#268, #270).
use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardSet, CardState, PlowFieldTrigger};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn simple(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn ready(players: usize, played: [&str; 2], target: u8, cards: CardSet) -> Game {
    // Find a real 7+7 hand containing the two occupations. Nothing is added
    // to a running game, and every work action is replayable.
    let (seed, hands) = (0..4_096)
        .find_map(|seed| {
            let deal = CardState::deal(&cards, seed, players);
            played
                .iter()
                .all(|id| deal.hands[0].iter().any(|s| s == id))
                .then_some((seed, deal.hands))
        })
        .unwrap();
    let harvest = target == 4;
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        usize::from(harvest),
    )
    .unwrap();
    // Starting player 1 puts player 0's second worker last in round 4.
    for round in 1..=target {
        for second in [false, true] {
            for _ in 0..players {
                assert_eq!(g.public.round, round);
                let a = if g.public.active_player != 0 {
                    let available = g.available_spaces();
                    simple(
                        [
                            Space::Forest,
                            Space::ClayPit,
                            Space::Grove,
                            Space::Fishing,
                            Space::ReedBank,
                            Space::Hollow,
                        ]
                        .into_iter()
                        .find(|s| available.contains(s))
                        .unwrap(),
                    )
                } else if second && round == target {
                    assert_eq!(g.will_harvest_after_work(), harvest);
                    return g;
                } else if round <= 2 && !second {
                    Action {
                        space: Space::Lessons,
                        detail: Detail::PlayOccupation {
                            card_id: played[usize::from(round) - 1].into(),
                        },
                    }
                } else if round == 3 && second {
                    Action {
                        space: Space::Farmland,
                        detail: Detail::Plow { cell: 6 },
                    }
                } else {
                    simple(Space::DayLaborer)
                };
                g.apply(a).unwrap();
            }
        }
    }
    unreachable!()
}

fn restore(g: &Game) -> Game {
    let restored = Game::load_json(&g.save_json().unwrap()).unwrap();
    assert_eq!(restored.pending(), g.pending());
    assert_eq!(restored.integrity_hash(), g.integrity_hash());
    assert_eq!(restored.log.events, g.log.events);
    restored
}

fn replay(g: &Game) {
    let restored = Game::replay_with_setup_and_start_player(
        g.config.clone(),
        (*g.card_set).clone(),
        g.log.initial_hands.clone(),
        g.log.initial_start_player_override,
        &g.log.events,
    )
    .unwrap();
    assert_eq!(restored.state_hash(), g.state_hash());
    assert_eq!(restored.log.events, g.log.events);
}
fn choose(order: &[usize]) -> PendingResolution {
    PendingResolution::ChooseTriggerOrder {
        chosen_order: order.to_vec(),
    }
}

fn bundle(confirmed: bool) -> PendingResolution {
    PendingResolution::Custom {
        payload: serde_json::json!({"confirmed":confirmed}),
    }
}

fn rejected(g: &mut Game, answer: PendingResolution) {
    let before = g.save_json().unwrap();
    assert!(g.resolve_pending_and_resume(answer).is_err());
    assert_eq!(g.save_json().unwrap(), before);
}

#[test]
fn single_bundle_resumes_work_without_an_ordered_suffix() {
    // C121 is still in hand: only C142 can trigger in the first round.
    let mut g = ready(3, ["C142", "C121"], 1, card_set_for_game(3, true));
    let before = g.public.players[0].supply.clone();
    let Transition::Paused(child) = g.apply_with_decisions(simple(Space::GrainSeeds)).unwrap()
    else {
        panic!("no bundle")
    };
    assert!(matches!(&child.kind,PendingKind::Custom{source_card,..} if source_card=="C142"));
    assert!(child.context.get("ordered_effects").is_none());
    for confirm in [false, true] {
        let mut done = restore(&g);
        assert_eq!(
            done.resolve_pending_and_resume(bundle(confirm)).unwrap(),
            Transition::Completed
        );
        assert_eq!(done.public.workers_placed[0], 2);
        assert_eq!(
            done.public.players[0].supply.grain,
            before.grain + 1 + u32::from(confirm)
        );
        assert_eq!(
            done.public.players[0].supply.vegetable,
            before.vegetable + u32::from(confirm)
        );
        replay(&restore(&done));
    }
}

#[test]
fn simultaneous_immediate_gains_still_finish_on_the_order_answer() {
    let mut g = ready(3, ["B142", "C121"], 2, card_set_for_game(3, true));
    let mut expected = g.public.players[0].supply.clone();
    expected.grain += 1;
    expected.vegetable += 1;
    expected.clay += 1;
    expected.work_material_receipts.as_mut().unwrap()[1] += 1;
    let Transition::Paused(order) = g.apply_with_decisions(simple(Space::GrainSeeds)).unwrap()
    else {
        panic!("no order")
    };
    assert!(matches!(order.kind, PendingKind::ChooseTriggerOrder { .. }));
    for selection in [[0, 1], [1, 0]] {
        let mut done = restore(&g);
        assert_eq!(
            done.resolve_pending_and_resume(choose(&selection)).unwrap(),
            Transition::Completed
        );
        assert!(done.pending().is_none());
        assert_eq!(done.public.players[0].supply, expected);
        assert_eq!(done.public.workers_placed[0], 2);
        replay(&restore(&done));
    }
}

#[test]
fn both_worker_orders_keep_the_prefix_and_apply_the_suffix_once() {
    for (n, played) in [(3, ["C142", "C121"]), (4, ["C121", "C142"])] {
        let mut g = ready(n, played, 2, card_set_for_game(n, true));
        let before = g.public.clone();
        let log = g.log.events.len();
        let Transition::Paused(order) = g.apply_with_decisions(simple(Space::GrainSeeds)).unwrap()
        else {
            panic!("no order")
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &order.kind else {
            panic!("wrong prompt")
        };
        assert_eq!(triggers.len(), 2);
        assert_eq!(triggers[0].0, played[0]);
        assert_eq!(triggers[1].0, played[1]);
        rejected(&mut g, choose(&[0, 0]));
        for (first, card) in played.into_iter().enumerate() {
            let mut waiting = restore(&g);
            let Transition::Paused(child) = waiting
                .resolve_pending_and_resume(choose(&[first, 1 - first]))
                .unwrap()
            else {
                panic!("no bundle")
            };
            assert!(
                matches!(&child.kind, PendingKind::Custom{ source_card,.. } if source_card=="C142")
            );
            assert_eq!(child.id, order.id + 1);
            assert_eq!(child.continuation, order.continuation);
            assert_eq!(waiting.public.workers_placed, before.workers_placed);
            let start = &before.players[0].supply;
            assert_eq!(
                waiting.public.players[0].supply.clay,
                start.clay + u32::from(card == "C121")
            );
            assert_eq!(waiting.public.players[0].supply.grain, start.grain + 1);
            assert_eq!(waiting.public.players[0].supply.vegetable, start.vegetable);
            rejected(&mut waiting, choose(&[0, 1]));
            rejected(
                &mut waiting,
                PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":"no"}),
                },
            );
            for confirm in [true, false] {
                let mut done = restore(&waiting);
                assert!(matches!(
                    done.resolve_pending_and_resume(bundle(confirm)).unwrap(),
                    Transition::Completed
                ));
                assert!(done.pending().is_none());
                assert_eq!(done.public.workers_placed[0], before.workers_placed[0] + 1);
                assert_eq!(done.public.active_player, 1);
                let mut expected = start.clone();
                expected.clay += 1;
                expected.work_material_receipts.as_mut().unwrap()[1] += 1;
                expected.grain += 1 + u32::from(confirm);
                expected.vegetable += u32::from(confirm);
                assert_eq!(done.public.players[0].supply, expected);
                for p in 1..n {
                    let mut expected = before.players[p].supply.clone();
                    expected.grain += u32::from(confirm);
                    assert_eq!(done.public.players[p].supply, expected);
                }
                assert_eq!(
                    done.log.events[log..]
                        .iter()
                        .map(|e| e.kind.as_str())
                        .collect::<Vec<_>>(),
                    ["work", "pending_resolution", "pending_resolution"]
                );
                rejected(&mut done, bundle(confirm));
                replay(&restore(&done));
            }
        }
    }
}

#[test]
fn last_worker_waits_before_harvest_and_starts_the_next_round_once() {
    let mut g = ready(3, ["C142", "C121"], 4, card_set_for_game(3, true));
    let clay = g.public.players[0].supply.clay;
    let workers = g.public.workers_placed.clone();
    g.apply_with_decisions(simple(Space::GrainSeeds)).unwrap();
    for first in 0..2 {
        let mut paused = restore(&g);
        assert!(matches!(
            paused
                .resolve_pending_and_resume(choose(&[first, 1 - first]))
                .unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(paused.public.round, 4);
        assert_eq!(paused.public.workers_placed, workers);
        for confirm in [false, true] {
            let mut done = restore(&paused);
            assert!(matches!(
                done.resolve_pending_and_resume(bundle(confirm)).unwrap(),
                Transition::Completed
            ));
            assert_eq!(done.public.round, 5);
            assert_eq!(done.public.workers_placed, [0, 0, 0]);
            assert_eq!(done.public.players[0].supply.clay, clay + 1);
            replay(&restore(&done));
        }
    }
}

#[test]
fn two_children_transfer_the_remaining_order_and_work_continuation() {
    // Stress the generic continuation with a second existing decision type.
    // This extra effect exists only in this test's deck, before dealing.
    let mut cards = card_set_for_game(3, true);
    cards
        .definitions
        .iter_mut()
        .find(|d| d.id == "C121")
        .unwrap()
        .effects
        .push(CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterWorkerSpaces {
                spaces: vec![Space::GrainSeeds],
            },
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: None,
        });
    let mut g = ready(3, ["C142", "C121"], 2, cards);
    let clay = g.public.players[0].supply.clay;
    let workers = g.public.workers_placed.clone();
    let Transition::Paused(order) = g.apply_with_decisions(simple(Space::GrainSeeds)).unwrap()
    else {
        panic!("no order")
    };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &order.kind else {
        panic!("wrong order")
    };
    assert_eq!(triggers.len(), 3);
    // C121's immediate clay is deliberately last, across both pauses.
    for chosen in [[0, 2, 1], [2, 0, 1]] {
        for confirm in [false, true] {
            let mut next = restore(&g);
            let mut transition = next.resolve_pending_and_resume(choose(&chosen)).unwrap();
            for (index, effect) in chosen[..2].iter().enumerate() {
                let Transition::Paused(child) = transition else {
                    panic!("no child")
                };
                assert_eq!(child.id, order.id + 1 + index as u64);
                assert_eq!(child.continuation, order.continuation);
                assert_eq!(next.public.workers_placed, workers);
                assert_eq!(next.public.players[0].supply.clay, clay);
                next = restore(&next);
                let answer = match (effect, &child.kind) {
                    (0, PendingKind::Custom { source_card, .. }) if source_card == "C142" => {
                        bundle(confirm)
                    }
                    (2, PendingKind::PlowFields { valid_sites, .. }) => {
                        rejected(
                            &mut next,
                            PendingResolution::PlowFields {
                                site_indices: vec![valid_sites.len()],
                            },
                        );
                        PendingResolution::PlowFields {
                            site_indices: if confirm { vec![0] } else { vec![] },
                        }
                    }
                    _ => panic!("unexpected decision {:?}", child.kind),
                };
                transition = next.resolve_pending_and_resume(answer).unwrap();
            }
            assert!(matches!(transition, Transition::Completed));
            assert_eq!(next.public.workers_placed[0], workers[0] + 1);
            assert_eq!(next.public.players[0].supply.clay, clay + 1);
            assert_eq!(
                next.public.players[0].supply.vegetable,
                g.public.players[0].supply.vegetable + u32::from(confirm)
            );
            assert_eq!(
                next.public.players[0]
                    .farm
                    .iter()
                    .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
                    .count(),
                usize::from(confirm)
            );
            replay(&restore(&next));
        }
    }
}
