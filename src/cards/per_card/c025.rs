// C025 - per-card definition (Issue #3454).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C025 `card_text`, the
// authoritative transcription):
//   In the work phase, if your last action space used is an accumulation
//   space, immediately afterwards gain a "Bake Bread" action.
//
// Identity (ledger row + data/bga-card-specs/C025.json): minor improvement,
// cost wood:2, no prerequisite, 1 printed point, played-area destination,
// eligible at 2/3/4 players.
//
// Sources: the ledger card_text is the primary source. Cross-checks recorded
// in the spec JSON are secondary/non-official (third-party BGA wiki page
// p=3064, Unofficial Compendium v4.1 C025 entry, BGA bug #87102 reply that
// the standard Bake Bread action requires a baking improvement). No
// Lookout-issued ruling specific to C025 was located; the reading below
// follows the printed text plus those secondary cross-checks.
//
// Mechanism: the `CardEffect::AfterLastAccumulationSpaceBakeBread` variant.
// The condition scan (`worker_condition_holds`) requires both `worker_is_last`
// (the engine's after-worker hook computes it against the owner's work quota,
// gated on the owner history snapshot) and `Space::is_accumulation_space`
// (player-count/cards aware; MeetingPlace excluded in the Revised Edition card
// game, animal markets included).
// Instead of falling back to a boolean `PendingKind::BakeBread` offer (which
// dropped legitimate owner pre/post-bake choices such as C061/A030/D066/C060
// and prevented partial allocation on multi-grain ovens), C025 emits
// `PendingKind::GrantedAction { source_card: "C025", action: BakeBread, .. }`
// reusing the `registered_bake_grant` Web UI for explicit per-oven grain
// allocation. Canonical before-bake effects (C060, D066,
// BeforeBakeBreadOptionalExchange, B067) run before the grant (accepting a
// pre-bake effect makes the bake mandatory via `c025_must_bake`), and canonical
// after-bake effects (E057/C053/B029 inside `apply_baking_quote`, plus A063,
// A030/C061, and `ChooseTriggerOrder`) run with `c025_parent_resume` so the
// parent `AfterWorker` chain resumes strictly after C025 without skipping or
// re-firing siblings. `registered_legacy_bake_pending` remains strict for
// A024/B025 only.
//
// Known external boundary: A097 (BeforeBakeBreadReplaceWithFreeOccupation)
// remains `in_progress` without card-grant or Web support (tracked in
// data/bga-card-specs/A097.json).
//
// Spec note: data/bga-card-specs/C025.json records this reading as resolved
// rule semantics with two unregistered vocabulary items
// (`worker_placement_ordinal(n='last', scope='owner')` and the
// `any_accumulation_space` selector). Both are now expressed natively by
// the engine predicates above.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C025".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 1,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::AfterLastAccumulationSpaceBakeBread],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baking_capability::{
        c025_bake_grant_is_genuine, registered_legacy_bake_pending, typed_bake_grant_is_genuine,
        BakingSource, BakingSourceAllocation,
    };
    use crate::cards::card_set_for_game;
    use crate::engine::{
        action_grant_tests::{draft, take},
        Action, Detail,
    };
    use crate::model::{Config, Game, Improvement, Space};
    use crate::pending::{ChainStep, Continuation, PendingKind, PendingResolution, Transition};
    use crate::registry::EventKind;
    use crate::turn_flow_ops::GrantedActionKind;

    #[test]
    fn definition_and_pool() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition("C025").unwrap();
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 2)]);
            assert_eq!(card.points, 1);
            assert_eq!(card.effects, card_definition().effects);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    fn setup(players: usize, owner: usize, grain: u32, fireplace: bool) -> Game {
        let mut game = draft("C025", players);
        game.cards.hands[0].retain(|id| id != "C025");
        game.cards.hands[1].retain(|id| id != "C025");
        game.public.players[owner].played_cards.push("C025".into());
        if fireplace {
            game.public
                .improvement_market
                .retain(|i| *i != Improvement::Fireplace2);
            game.public.players[owner]
                .improvements
                .push(Improvement::Fireplace2);
        }
        game.public.players[owner].supply.grain = grain;
        game
    }

    fn setup_with_cards(
        players: usize,
        owner: usize,
        played: &[&str],
        ovens: &[Improvement],
        grain: u32,
    ) -> Game {
        let mut set = card_set_for_game(players, true);
        for id in played {
            if set.definition(id).is_none() {
                set.definitions
                    .push(crate::cards::card_definition(id).unwrap());
            }
        }
        set.definitions
            .sort_by_key(|card| !played.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); players];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut defs = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(defs.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 3454,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for id in played {
            for hand in &mut game.cards.hands {
                hand.retain(|c| c != id);
            }
            game.public.players[owner]
                .played_cards
                .push((*id).to_owned());
        }
        for oven in ovens {
            game.public.improvement_market.retain(|i| i != oven);
            game.public.players[owner].improvements.push(*oven);
        }
        game.public.players[owner].supply.grain = grain;
        game
    }

    fn bake_detail(source: Improvement, grain: u32) -> PendingResolution {
        PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Major(source),
                    grain,
                }],
            }),
        }
    }

    // Round 1, 2 players, each with 2 workers: placement order is
    // P0(1), P1(1), P0(2=last), P1(2=last).
    fn expect_bake_offer(space: Space, optional: bool, transition: Transition) {
        let Transition::Paused(pending) = transition else {
            panic!("expected bake offer after {space:?}");
        };
        assert_eq!(pending.player, 0);
        assert!(matches!(
            pending.kind,
            PendingKind::GrantedAction {
                ref source_card,
                action: GrantedActionKind::BakeBread,
                trigger_space,
                optional: offer_optional,
            } if source_card == "C025" && trigger_space == space && offer_optional == optional
        ));
        assert_eq!(pending.context["worker_is_last"], serde_json::json!(true));
    }

    #[test]
    fn last_accumulation_space_offers_optional_baking() {
        for confirmed in [true, false] {
            let mut game = setup(2, 0, 1, true);
            take(&mut game, Space::DayLaborer); // P0 worker 1 of 2 (not last)
            assert!(game.pending.is_none(), "no offer: not the last worker");
            take(&mut game, Space::Fishing); // P1 worker 1 of 2
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                })
                .unwrap();
            expect_bake_offer(Space::Forest, true, transition);
            let food = game.public.players[0].supply.food;
            let resolution = if confirmed {
                bake_detail(Improvement::Fireplace2, 1)
            } else {
                PendingResolution::GrantedAction { detail: None }
            };
            game.resolve_pending_and_resume(resolution).unwrap();
            let supply = &game.public.players[0].supply;
            assert_eq!(
                (supply.grain, supply.food),
                if confirmed { (0, food + 2) } else { (1, food) }
            );
        }
    }

    #[test]
    fn registered_legacy_recognition_requires_genuine_proof() {
        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(pending) = transition else {
            panic!("expected C025 bake offer");
        };
        // C025 uses the typed grant route, never the legacy boolean fallback.
        assert!(!registered_legacy_bake_pending(&game, &pending));
        assert!(typed_bake_grant_is_genuine(&game, &pending));
        assert!(c025_bake_grant_is_genuine(&game, &pending));

        // Forged last-worker proof: recognition must fail closed.
        let mut forged = game.clone();
        forged.pending_mut().unwrap().context["worker_is_last"] = serde_json::json!(false);
        assert!(!typed_bake_grant_is_genuine(&forged, forged.pending().unwrap()));

        // Forged non-accumulation trigger space: recognition must fail.
        let mut forged = game.clone();
        forged.pending_mut().unwrap().kind = PendingKind::GrantedAction {
            source_card: "C025".into(),
            action: GrantedActionKind::BakeBread,
            trigger_space: Space::DayLaborer,
            optional: true,
        };
        assert!(!typed_bake_grant_is_genuine(&forged, forged.pending().unwrap()));

        // Forged mandatory flag without `c025_must_bake`: must fail.
        let mut forged = game.clone();
        forged.pending_mut().unwrap().kind = PendingKind::GrantedAction {
            source_card: "C025".into(),
            action: GrantedActionKind::BakeBread,
            trigger_space: Space::Forest,
            optional: false,
        };
        assert!(!typed_bake_grant_is_genuine(&forged, forged.pending().unwrap()));

        // Wrong continuation step: must fail.
        let mut forged = game.clone();
        let wrong_cont = match forged.pending().unwrap().continuation.clone() {
            Continuation::PostWork {
                player,
                mut resume,
                completion,
            } => {
                resume.step = ChainStep::AfterHarvestBake;
                Continuation::PostWork {
                    player,
                    resume,
                    completion,
                }
            }
            other => other,
        };
        forged.pending_mut().unwrap().continuation = wrong_cont;
        assert!(!typed_bake_grant_is_genuine(&forged, forged.pending().unwrap()));

        // Unplayed C025: must fail.
        let mut forged = game.clone();
        forged.public.players[0]
            .played_cards
            .retain(|id| id != "C025");
        assert!(!typed_bake_grant_is_genuine(&forged, forged.pending().unwrap()));

        // Held typed route (C061 played) with a physical oven: C025 is still
        // recognized via the typed grant route so C061 can chain afterward,
        // while `registered_legacy_bake_pending` stays strictly closed.
        let mut held_game = setup_with_cards(
            2,
            0,
            &["C025", "C061"],
            &[Improvement::Fireplace2],
            2,
        );
        assert!(
            !crate::baking_capability::can_open_typed_bake_grant(
                held_game.card_set.card_set(),
                &held_game.public.players[0],
            ),
            "precondition: C061 must hold the generic typed route closed"
        );
        take(&mut held_game, Space::DayLaborer);
        take(&mut held_game, Space::Fishing);
        let held_transition = held_game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(held_pending) = held_transition else {
            panic!("expected C025 bake offer with C061 played");
        };
        assert!(!registered_legacy_bake_pending(&held_game, &held_pending));
        assert!(typed_bake_grant_is_genuine(&held_game, &held_pending));
        assert!(c025_bake_grant_is_genuine(&held_game, &held_pending));
    }

    #[test]
    fn c025_c061_clay_oven_and_fireplace2_preserve_owner_choices() {
        // ClayOven (cap 1, 5 food) + C061 + 2 grain: bake 1 -> C061 offered.
        for accept_c061 in [true, false] {
            let mut game =
                setup_with_cards(2, 0, &["C025", "C061"], &[Improvement::ClayOven], 2);
            take(&mut game, Space::DayLaborer);
            take(&mut game, Space::Fishing);
            let food = game.public.players[0].supply.food;
            let bp = game.public.players[0].bonus_points;
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                })
                .unwrap();
            expect_bake_offer(Space::Forest, true, transition);
            let next = game
                .resolve_pending_and_resume(bake_detail(Improvement::ClayOven, 1))
                .unwrap();
            let Transition::Paused(child) = next else {
                panic!("C061 must pause after baking 1 of 2 grain on ClayOven");
            };
            assert!(matches!(
                child.kind,
                PendingKind::AfterBakeBreadOptionalExchange {
                    ref source_card, ..
                } if source_card == "C061"
            ));
            game.resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed: accept_c061,
            })
            .unwrap();
            assert!(game.pending.is_none());
            let p = &game.public.players[0];
            if accept_c061 {
                assert_eq!((p.supply.grain, p.supply.food, p.bonus_points), (0, food + 7, bp + 1));
            } else {
                assert_eq!((p.supply.grain, p.supply.food, p.bonus_points), (1, food + 5, bp));
            }
        }

        // ClayOven + C061 + 1 grain: 0 grain remains after bake -> no C061.
        let mut game = setup_with_cards(2, 0, &["C025", "C061"], &[Improvement::ClayOven], 1);
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        let food = game.public.players[0].supply.food;
        let t = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        expect_bake_offer(Space::Forest, true, t);
        let done = game
            .resolve_pending_and_resume(bake_detail(Improvement::ClayOven, 1))
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, food + 5);

        // Fireplace2 + C061 + 2 grain: partial bake 1 leaves 1 for C061;
        // baking all 2 skips C061; declining C025 skips C061.
        let mut game =
            setup_with_cards(2, 0, &["C025", "C061"], &[Improvement::Fireplace2], 2);
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        let food = game.public.players[0].supply.food;
        let bp = game.public.players[0].bonus_points;
        let t = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        expect_bake_offer(Space::Forest, true, t);

        let mut partial = game.clone();
        let next = partial
            .resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 1))
            .unwrap();
        let Transition::Paused(child) = next else {
            panic!("partial bake of 1/2 grain on Fireplace2 must offer C061");
        };
        assert!(matches!(
            child.kind,
            PendingKind::AfterBakeBreadOptionalExchange {
                ref source_card, ..
            } if source_card == "C061"
        ));
        partial
            .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed: true,
            })
            .unwrap();
        let p = &partial.public.players[0];
        assert_eq!((p.supply.grain, p.supply.food, p.bonus_points), (0, food + 4, bp + 1));

        let mut full = game.clone();
        let done = full
            .resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 2))
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        let p = &full.public.players[0];
        assert_eq!((p.supply.grain, p.supply.food, p.bonus_points), (0, food + 4, bp));

        let mut declined = game;
        let done = declined
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        let p = &declined.public.players[0];
        assert_eq!((p.supply.grain, p.supply.food, p.bonus_points), (2, food, bp));
    }

    #[test]
    fn c025_a030_c061_choose_trigger_order_and_trailing_after_worker() {
        // C076 (+2 wood on Forest) and C025 both fire in AfterWorker::After,
        // so the owner picks the outer AfterWorker order. A030 and C061 both
        // fire in AfterBakeBread::Interrupt (where ChooseTriggerOrder is
        // excluded by design; they pause sequentially in played_cards order).
        // Verify both outer orders and both accept/decline combinations on the
        // second exchange preserve c025_outer_ordered_effects and run C076
        // exactly once, with matching save hashes.
        for c025_first in [true, false] {
            for accept_second in [true, false] {
                let mut game = setup_with_cards(
                    2,
                    0,
                    &["C025", "C076", "A030", "C061"],
                    &[Improvement::Fireplace2],
                    3,
                );
                take(&mut game, Space::DayLaborer);
                take(&mut game, Space::Fishing);
                let wood = game.public.players[0].supply.wood;
                let food = game.public.players[0].supply.food;
                let bp = game.public.players[0].bonus_points;
                let Transition::Paused(outer_choice) = game
                    .apply_with_decisions(Action {
                        space: Space::Forest,
                        detail: Detail::None,
                    })
                    .unwrap()
                else {
                    panic!("C025 + C076 must pause with AfterWorker ChooseTriggerOrder");
                };
                let PendingKind::ChooseTriggerOrder {
                    site: EventKind::WorkerPlaced,
                    ref triggers,
                    ..
                } = outer_choice.kind
                else {
                    panic!("expected outer AfterWorker ChooseTriggerOrder");
                };
                assert_eq!(triggers.len(), 2);
                let c025_idx = triggers.iter().position(|(id, _, _)| id == "C025").unwrap();
                let c076_idx = 1 - c025_idx;
                let outer_order = if c025_first {
                    vec![c025_idx, c076_idx]
                } else {
                    vec![c076_idx, c025_idx]
                };
                let t = game
                    .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                        chosen_order: outer_order,
                    })
                    .unwrap();
                expect_bake_offer(Space::Forest, true, t);
                let Transition::Paused(first) = game
                    .resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 1))
                    .unwrap()
                else {
                    panic!("A030 must pause after baking 1/3 grain");
                };
                assert!(matches!(
                    first.kind,
                    PendingKind::AfterBakeBreadOptionalExchange {
                        ref source_card, ..
                    } if source_card == "A030"
                ));
                let Transition::Paused(second) = game
                    .resolve_pending_and_resume(
                        PendingResolution::AfterBakeBreadOptionalExchange { confirmed: true },
                    )
                    .unwrap()
                else {
                    panic!("C061 must pause after A030 resolves");
                };
                assert!(matches!(
                    second.kind,
                    PendingKind::AfterBakeBreadOptionalExchange {
                        ref source_card, ..
                    } if source_card == "C061"
                ));
                let done = game
                    .resolve_pending_and_resume(
                        PendingResolution::AfterBakeBreadOptionalExchange {
                            confirmed: accept_second,
                        },
                    )
                    .unwrap();
                assert!(matches!(done, Transition::Completed));
                let p = &game.public.players[0];
                assert_eq!(p.supply.grain, if accept_second { 0 } else { 1 });
                assert_eq!(p.supply.food, food + if accept_second { 6 } else { 4 });
                assert_eq!(p.bonus_points, bp + if accept_second { 2 } else { 1 });
                // Round 1 Forest yields 3 wood; C076 adds 2 exactly once.
                assert_eq!(p.supply.wood, wood + 5);
                let saved = game.save_json().expect("save");
                let restored = serde_json::from_str::<Game>(&saved).expect("deserialize");
                assert_eq!(restored.state_hash(), game.state_hash());
                assert_eq!(restored.integrity_hash(), game.integrity_hash());
            }
        }
    }

    #[test]
    fn c025_d066_before_bake_exchange_and_mandatory_bake() {
        // 0 grain + 1 clay + D066 + Fireplace2.
        let mut game =
            setup_with_cards(2, 0, &["C025", "D066"], &[Improvement::Fireplace2], 0);
        game.public.players[0].supply.clay = 1;
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        let wood = game.public.players[0].supply.wood;
        let food = game.public.players[0].supply.food;

        // Headless declines D066 (`auto_take: false`) so it never forces a bake.
        let mut headless = game.clone();
        headless
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(headless.public.players[0].supply.clay, 1);
        assert_eq!(headless.public.players[0].supply.grain, 0);
        assert_eq!(headless.public.players[0].supply.food, food);
        assert_eq!(headless.public.players[0].supply.wood, wood + 3);

        // Decline D066 interactively: completes without baking.
        let mut declined = game.clone();
        let Transition::Paused(offer) = declined
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap()
        else {
            panic!("expected D066 before-bake exchange offer");
        };
        assert!(matches!(
            offer.kind,
            PendingKind::BeforeWorkerExchange {
                ref source_card,
                auto_take: false,
                ..
            } if source_card == "D066"
        ));
        let done = declined
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        assert_eq!(declined.public.players[0].supply.clay, 1);
        assert_eq!(declined.public.players[0].supply.grain, 0);
        assert_eq!(declined.public.players[0].supply.food, food);

        // Accept D066 interactively: bake becomes mandatory (`optional: false`).
        let mut accepted = game;
        accepted
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let grant = accepted
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
            .unwrap();
        expect_bake_offer(Space::Forest, false, grant);
        assert!(accepted
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .is_err());
        accepted
            .resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 1))
            .unwrap();
        assert_eq!(accepted.public.players[0].supply.clay, 0);
        assert_eq!(accepted.public.players[0].supply.grain, 0);
        assert_eq!(accepted.public.players[0].supply.food, food + 2);
        assert_eq!(accepted.public.players[0].supply.wood, wood + 3);

        // D066 + C061 + ClayOven + 1 grain + 1 clay -> accept D066 -> mandatory
        // ClayOven bake of 1 grain -> C061 offered for the remaining grain.
        let mut combo = setup_with_cards(
            2,
            0,
            &["C025", "D066", "C061"],
            &[Improvement::ClayOven],
            1,
        );
        combo.public.players[0].supply.clay = 1;
        take(&mut combo, Space::DayLaborer);
        take(&mut combo, Space::Fishing);
        let food = combo.public.players[0].supply.food;
        let bp = combo.public.players[0].bonus_points;
        combo
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let grant = combo
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
            .unwrap();
        expect_bake_offer(Space::Forest, false, grant);
        let c061 = combo
            .resolve_pending_and_resume(bake_detail(Improvement::ClayOven, 1))
            .unwrap();
        assert!(matches!(c061, Transition::Paused(_)));
        combo
            .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed: true,
            })
            .unwrap();
        let p = &combo.public.players[0];
        assert_eq!(
            (p.supply.clay, p.supply.grain, p.supply.food, p.bonus_points),
            (0, 0, food + 7, bp + 1)
        );
    }

    #[test]
    fn c025_c060_before_bake_build_oven_and_decline() {
        let mut game = setup_with_cards(2, 0, &["C025", "C060"], &[], 1);
        game.public.players[0].supply.clay = 3;
        game.public.players[0].supply.stone = 1;
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        let food = game.public.players[0].supply.food;
        let wood = game.public.players[0].supply.wood;

        let mut declined = game.clone();
        let Transition::Paused(offer) = declined
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap()
        else {
            panic!("expected C060 before-bake oven offer");
        };
        assert!(matches!(
            offer.kind,
            PendingKind::Custom {
                ref source_card,
                ref payload,
            } if source_card == "C060" && payload["type"] == "c060_before_bake_build"
        ));
        let done = declined
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"build": null}),
            })
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        assert!(!declined.public.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(declined.public.players[0].supply.grain, 1);
        assert_eq!(declined.public.players[0].supply.food, food);

        let mut accepted = game;
        accepted
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let grant = accepted
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"build": "clay_oven"}),
            })
            .unwrap();
        expect_bake_offer(Space::Forest, false, grant);
        assert!(accepted
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .is_err());
        accepted
            .resolve_pending_and_resume(bake_detail(Improvement::ClayOven, 1))
            .unwrap();
        let p = &accepted.public.players[0];
        assert!(p.improvements.contains(&Improvement::ClayOven));
        assert_eq!(
            (p.supply.clay, p.supply.stone, p.supply.grain, p.supply.food, p.supply.wood),
            (0, 0, 0, food + 5, wood + 3)
        );
    }

    #[test]
    fn c025_b067_counts_triggering_accumulation_worker() {
        let mut game =
            setup_with_cards(2, 0, &["C025", "B067"], &[Improvement::Fireplace2], 0);
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        let food = game.public.players[0].supply.food;
        let wood = game.public.players[0].supply.wood;
        let t = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        expect_bake_offer(Space::Forest, true, t);
        game.resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 1))
            .unwrap();
        let p = &game.public.players[0];
        assert_eq!((p.supply.grain, p.supply.food, p.supply.wood), (0, food + 2, wood + 3));
    }

    #[test]
    fn non_last_accumulation_space_does_not_offer() {
        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::Forest); // P0 worker 1 of 2 (not last)
        assert!(
            game.pending.is_none(),
            "accumulation space but not last: no offer"
        );
    }

    #[test]
    fn last_non_accumulation_space_does_not_offer() {
        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        take(&mut game, Space::GrainSeeds); // P0 worker 2 of 2 (last, not accumulation)
        assert!(game.pending.is_none(), "last but not accumulation: no offer");
    }

    #[test]
    fn unplayed_and_non_owner_and_unable_to_bake_do_not_offer() {
        // Not played at all: the owner's last accumulation space resolves
        // without an offer.
        let mut game = draft("C025", 2);
        game.cards.hands[0].retain(|id| id != "C025");
        game.public
            .improvement_market
            .retain(|i| *i != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        take(&mut game, Space::Forest);
        assert!(game.pending.is_none(), "C025 not played: no offer");

        // Owned by P1: P0's last accumulation space does not offer to P0.
        let mut game = setup(2, 1, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        take(&mut game, Space::Forest); // P0 worker 2 of 2 (last, not owner)
        assert!(
            game.pending.is_none(),
            "owner is the other seat: no offer for P0"
        );

        // Owner cannot bake (no grain / no baking improvement): no offer,
        // and the placement resolves normally.
        for (grain, fireplace) in [(0, true), (1, false)] {
            let mut game = setup(2, 0, grain, fireplace);
            take(&mut game, Space::DayLaborer);
            take(&mut game, Space::Fishing);
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            assert!(game.pending.is_none(), "cannot bake: no pending offer");
        }
    }

    #[test]
    fn real_play_then_headless_last_forest_bakes_once_and_save_roundtrips() {
        let mut game = draft("C025", 2);
        // Fixture prerequisites are set before the first recorded event, so
        // the save below starts from exactly this state.
        game.public.players[0].supply.wood = 2;
        game.public
            .improvement_market
            .retain(|i| *i != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        let wood_before = game.public.players[0].supply.wood;
        // Play C025 through the normal improvement path at MeetingPlace,
        // paying its printed wood:2 cost.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C025".into(),
            },
        })
        .unwrap();
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C025"));
        assert_eq!(game.public.players[0].supply.wood, wood_before - 2);
        // P0 already used worker 1 to play the minor; P1 takes, then P0's
        // remaining (last) worker takes Forest.
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        let food = game.public.players[0].supply.food;

        // Headless apply declines optional GrantedAction (matching E115/B016/E015
        // and docs/card-acceptance-policy.md §2.3).
        let mut headless = game.clone();
        headless
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(headless.pending.is_none());
        assert_eq!(headless.public.players[0].supply.grain, 1);
        assert_eq!(headless.public.players[0].supply.food, food);

        // Explicit allocation via apply_with_decisions bakes exactly once.
        let t = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        expect_bake_offer(Space::Forest, true, t);
        game.resolve_pending_and_resume(bake_detail(Improvement::Fireplace2, 1))
            .unwrap();
        assert!(game.pending.is_none());
        let supply = &game.public.players[0].supply;
        assert_eq!((supply.grain, supply.food), (0, food + 2));
        // Fixture edits precede the first recorded event, so organic event
        // replay from the prestate cannot reconstruct them; the save
        // round-trip checks state/integrity hash equality here (full event
        // replay is covered by the Web tests for round 7).
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
