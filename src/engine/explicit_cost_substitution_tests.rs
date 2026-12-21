use super::*;
use crate::cards::verified_basic_card_set;
use crate::model::{
    Config, CostSubstitutionEntry, CostSubstitutionPlan, CostSubstitutionRule,
    CostSubstitutionScope, Game, Good, RoundCard,
};
use std::collections::BTreeMap;

fn setup_two_player_game(seed: u64) -> Game {
    let set = verified_basic_card_set(2).expect("2-player basic card set");
    let minor_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
        .take(14)
        .map(|c| c.id.clone())
        .collect();
    let occ_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == crate::cards::CardKind::Occupation)
        .take(14)
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(minor_ids.len(), 14);
    assert_eq!(occ_ids.len(), 14);

    let mut hands = vec![Vec::new(), Vec::new()];
    for i in 0..7 {
        hands[0].push(minor_ids[i].clone());
        hands[0].push(occ_ids[i].clone());
        hands[1].push(minor_ids[7 + i].clone());
        hands[1].push(occ_ids[7 + i].clone());
    }

    let cfg = Config {
        players: 2,
        seed,
        ..Config::default()
    };
    Game::with_cards_and_hands_with_start_player(cfg, set, hands, 0)
        .expect("game with cards and hands")
}

fn millwright_teaching_then_fencing(lessons: Space) -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(4, true);
    assert!(set.definitions.iter().any(|card| card.id == "D088"));
    assert!(set.definitions.iter().any(|card| card.id == "A016"));
    let mut hands = vec![
        vec!["D088".to_owned(), "A016".to_owned()],
        vec![],
        vec![],
        vec![],
    ];
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "D088");
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A016");
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(
            occupations
                .by_ref()
                .take(if seat == 0 { 6 } else { 7 })
                .map(|card| card.id.clone()),
        );
        hand.extend(
            minors
                .by_ref()
                .take(if seat == 0 { 6 } else { 7 })
                .map(|card| card.id.clone()),
        );
    }
    let mut game = (0..64)
        .map(|seed| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary four-player setup with Millwright")
        })
        .find(|game| game.public.revealed.contains(&RoundCard::Fencing))
        .expect("an ordinary opening with Fencing");
    game.apply(Action {
        space: lessons,
        detail: Detail::PlayOccupation {
            card_id: "D088".into(),
        },
    })
    .expect("play Millwright through the normal occupation action");
    for space in [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("finish the opening round through ordinary placements");
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.round, 2);
    game
}

#[test]
fn d088_fencing_respects_an_explicit_decline() {
    for lessons in [Space::Lessons, Space::ExtraLessons] {
        assert_millwright_fencing(millwright_teaching_then_fencing(lessons));
    }
}

fn assert_millwright_fencing(mut game: Game) {
    let player = &game.public.players[0];
    assert_eq!((player.supply.wood, player.supply.grain), (3, 1));
    assert_eq!(player.fence_material_budget(), 4);
    assert!(!game.fence_hints().proposals.is_empty());

    let fence = || Detail::Fence {
        pastures: vec![vec![2]],
    };
    let decline = || Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(fence()),
            plan: CostSubstitutionPlan::default(),
        },
    };

    assert!(game.apply(decline()).is_err());
    let player = &game.public.players[0];
    assert_eq!((player.supply.wood, player.supply.grain), (3, 1));
    assert_eq!(game.public.workers_placed[0], 0);
    assert!(player.fences.is_empty());

    let mut enough_wood = game.clone();
    enough_wood.public.players[0].supply.wood = 4;
    enough_wood
        .apply(decline())
        .expect("an explicit decline with enough wood pays no grain");
    let player = &enough_wood.public.players[0];
    assert_eq!((player.supply.wood, player.supply.grain), (0, 1));
    assert_eq!(player.fences.len(), 4);

    let grain_plan = |amount| Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(fence()),
            plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                material_from: Good::Wood,
                material_to: Good::Grain,
                amount,
            }]),
        },
    };
    let mut ordinary = game.clone();
    ordinary
        .apply(grain_plan(1))
        .expect("explicit grain payment after an ordinary occupation play");
    let saved = ordinary.save_json().expect("save the ordinary game");
    let restored = Game::load_json(&saved).expect("replay the chosen payment");
    assert_eq!(restored.public.players[0].fences.len(), 4);
    assert_eq!(restored.public.players[0].supply.wood, 0);
    assert_eq!(restored.public.players[0].supply.grain, 0);

    let mut explicit = game.clone();
    explicit.public.players[0].supply.wood = 4;
    explicit.public.players[0].supply.grain = 3;
    assert!(explicit.apply(grain_plan(3)).is_err());
    explicit
        .apply(grain_plan(2))
        .expect("owner can substitute two grain even with enough wood");
    let player = &explicit.public.players[0];
    assert_eq!((player.supply.wood, player.supply.grain), (2, 1));
    assert_eq!(player.fences.len(), 4);

    game.apply(Action {
        space: Space::Fencing,
        detail: fence(),
    })
    .expect("omitting a plan retains automatic fallback");
    let player = &game.public.players[0];
    assert_eq!((player.supply.wood, player.supply.grain), (0, 0));
    assert_eq!(player.fences.len(), 4);
}

fn finish_other_seats_first_work(game: &mut Game) {
    for space in [Space::ClayPit, Space::ReedBank, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("other players can take ordinary resources");
    }
    assert_eq!(game.public.active_player, 0);
}

fn chosen_millwright_fence(entries: Vec<CostSubstitutionEntry>) -> Action {
    Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Fence {
                pastures: vec![vec![2]],
            }),
            plan: CostSubstitutionPlan::new(entries),
        },
    }
}

fn ordinarily_play_rammed_clay_after_millwright(lessons: Space) -> Game {
    let mut game = millwright_teaching_then_fencing(lessons);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".into(),
        },
    })
    .expect("play Rammed Clay through Meeting Place");
    finish_other_seats_first_work(&mut game);
    game
}

fn take_one_wood_from_copse(game: &mut Game) {
    // The second seat emptied Copse in round 1. Its round-2 refill is one
    // wood, unlike Forest, which refills with three wood.
    assert_eq!(game.public.accumulations.get(&Space::Copse), Some(&1));
    game.apply(Action {
        space: Space::Copse,
        detail: Detail::None,
    })
    .expect("take exactly one more wood without changing grain");
}

#[test]
fn ordinarily_played_millwright_and_rammed_clay_can_share_one_fence_payment() {
    for lessons in [Space::Lessons, Space::ExtraLessons] {
        let mut game = ordinarily_play_rammed_clay_after_millwright(lessons);
        let before = &game.public.players[0];
        assert_eq!(
            (before.supply.wood, before.supply.clay, before.supply.grain),
            (3, 1, 1)
        );
        assert_eq!(before.fence_material_budget(), 5);

        let payment = [
            CostSubstitutionEntry {
                material_from: Good::Wood,
                material_to: Good::Clay,
                amount: 1,
            },
            CostSubstitutionEntry {
                material_from: Good::Wood,
                material_to: Good::Grain,
                amount: 1,
            },
        ];
        game.apply(chosen_millwright_fence(payment.to_vec()))
            .expect("pay two wood, one clay and one grain for four boundaries");
        let after = &game.public.players[0];
        assert_eq!(
            (after.supply.wood, after.supply.clay, after.supply.grain),
            (1, 0, 0)
        );
        assert_eq!(after.fences.len(), 4);
        assert_eq!(game.public.workers_placed[0], 2);
        let save = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&save).unwrap().state_hash(),
            game.state_hash()
        );
    }
}

#[test]
fn ordinary_millwright_owner_can_decline_grain_when_wood_covers_the_fence() {
    for lessons in [Space::Lessons, Space::ExtraLessons] {
        let mut game = millwright_teaching_then_fencing(lessons);
        take_one_wood_from_copse(&mut game);
        finish_other_seats_first_work(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 4);
        assert_eq!(game.public.players[0].supply.grain, 1);
        game.apply(chosen_millwright_fence(vec![]))
            .expect("choose wood only on an ordinary work action");
        let after = &game.public.players[0];
        assert_eq!((after.supply.wood, after.supply.grain), (0, 1));
        assert_eq!(after.fences.len(), 4);
        let save = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&save).unwrap().state_hash(),
            game.state_hash()
        );
    }
}

#[test]
fn explicit_wood_only_keeps_both_rammed_clay_and_millwright_stock() {
    for lessons in [Space::Lessons, Space::ExtraLessons] {
        let mut game = ordinarily_play_rammed_clay_after_millwright(lessons);
        take_one_wood_from_copse(&mut game);
        for space in [Space::Forest, Space::Grove, Space::Hollow] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("finish round two with normal placements");
        }
        assert_eq!((game.public.round, game.public.active_player), (3, 0));
        let before = &game.public.players[0];
        assert!(before.played_cards.iter().any(|id| id == "D088"));
        assert!(before.played_cards.iter().any(|id| id == "A016"));
        assert_eq!(
            (before.supply.wood, before.supply.clay, before.supply.grain),
            (4, 1, 1)
        );

        game.apply(chosen_millwright_fence(vec![]))
            .expect("choose wood only when both replacements are available");
        let after = &game.public.players[0];
        assert_eq!(
            (after.supply.wood, after.supply.clay, after.supply.grain),
            (0, 1, 1)
        );
        assert_eq!(after.fences.len(), 4);
        let save = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&save).unwrap().state_hash(),
            game.state_hash()
        );
    }
}

#[test]
fn explicit_substitution_applies_even_when_base_materials_are_sufficient() {
    // Case (a): player has enough wood for a 4-wood fence, but chooses to
    // conserve wood by substituting 2 clay for 2 wood via A016 (Rammed Clay).
    let mut game = setup_two_player_game(101);
    game.public.revealed.push(RoundCard::Fencing);
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.clay = 3;
    game.public.players[0]
        .cost_substitutions
        .push(CostSubstitutionRule {
            scope: CostSubstitutionScope::FenceBuilding,
            material_from: Good::Wood,
            material_to: Good::Clay,
            max_per_action: None,
        });

    let plan = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Wood,
        material_to: Good::Clay,
        amount: 2,
    }]);

    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Fence {
                pastures: vec![vec![2]],
            }),
            plan,
        },
    })
    .expect("explicit clay substitution should succeed even with 4 wood in supply");

    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.workers_placed[0], 1);
    assert_eq!(game.public.players[0].fences.len(), 4);
}

#[test]
fn explicit_mixed_substitution_across_resource_types_and_caps() {
    // Case (b) & (c): mixed substitution across two rules (clay unlimited + grain capped at 2)
    // when building a 4-wood fence.
    let mut game = setup_two_player_game(202);
    game.public.revealed.push(RoundCard::Fencing);
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.grain = 2;
    game.public.players[0]
        .cost_substitutions
        .push(CostSubstitutionRule {
            scope: CostSubstitutionScope::FenceBuilding,
            material_from: Good::Wood,
            material_to: Good::Clay,
            max_per_action: None,
        });
    game.public.players[0]
        .cost_substitutions
        .push(CostSubstitutionRule {
            scope: CostSubstitutionScope::FenceBuilding,
            material_from: Good::Wood,
            material_to: Good::Grain,
            max_per_action: Some(2),
        });

    let mixed_plan = CostSubstitutionPlan::new(vec![
        CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Clay,
            amount: 1,
        },
        CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Grain,
            amount: 2,
        },
    ]);

    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Fence {
                pastures: vec![vec![2]],
            }),
            plan: mixed_plan,
        },
    })
    .expect("mixed 1 clay + 2 grain + 1 wood payment should succeed");

    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn rejects_over_cap_unaffordable_and_invalid_substitution_plans() {
    // Case (d): over-cap, unaffordable, wrong-scope, and exceeding-base-cost plans are rejected.
    let mut p = Player::new(0, 0);
    p.supply.wood = 5;
    p.supply.clay = 5;
    p.supply.grain = 1;
    p.cost_substitutions.push(CostSubstitutionRule {
        scope: CostSubstitutionScope::FenceBuilding,
        material_from: Good::Wood,
        material_to: Good::Clay,
        max_per_action: Some(2),
    });
    p.cost_substitutions.push(CostSubstitutionRule {
        scope: CostSubstitutionScope::FenceBuilding,
        material_from: Good::Wood,
        material_to: Good::Grain,
        max_per_action: Some(2),
    });

    let base = BTreeMap::from([(Good::Wood, 4)]);

    // Over-cap: 3 clay exceeds max_per_action = 2.
    let over_cap = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Wood,
        material_to: Good::Clay,
        amount: 3,
    }]);
    assert!(p
        .resolve_cost_with_substitution_plan(
            CostSubstitutionScope::FenceBuilding,
            &base,
            Some(&over_cap),
        )
        .is_err());

    // Unaffordable: 2 grain requested when supply only has 1 grain.
    let unaffordable = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Wood,
        material_to: Good::Grain,
        amount: 2,
    }]);
    assert!(p
        .resolve_cost_with_substitution_plan(
            CostSubstitutionScope::FenceBuilding,
            &base,
            Some(&unaffordable),
        )
        .is_err());

    // Wrong scope: ImprovementCost does not authorize FenceBuilding rules.
    let valid_fence = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Wood,
        material_to: Good::Clay,
        amount: 2,
    }]);
    assert!(p
        .resolve_cost_with_substitution_plan(
            CostSubstitutionScope::ImprovementCost,
            &base,
            Some(&valid_fence),
        )
        .is_err());

    // Exceeds base cost: cannot substitute 5 wood for a 4-wood cost.
    let over_base = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Wood,
        material_to: Good::Clay,
        amount: 5,
    }]);
    assert!(p
        .resolve_cost_with_substitution_plan(
            CostSubstitutionScope::FenceBuilding,
            &base,
            Some(&over_base),
        )
        .is_err());
}

#[test]
fn explicit_substitution_works_for_major_improvement_and_rejects_non_cost_actions() {
    let mut game = setup_two_player_game(303);
    if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        game.public.revealed.push(RoundCard::MajorImprovement);
    }
    // Fireplace2 costs 2 clay; grant an ImprovementCost rule allowing food for clay (capped at 1).
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 2;
    game.public.players[0]
        .cost_substitutions
        .push(CostSubstitutionRule {
            scope: CostSubstitutionScope::ImprovementCost,
            material_from: Good::Clay,
            material_to: Good::Food,
            max_per_action: Some(1),
        });

    let plan = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
        material_from: Good::Clay,
        material_to: Good::Food,
        amount: 1,
    }]);

    // Non-cost action (DayLaborer) must reject non-empty substitution plan.
    let err = game
        .validate_action(&Action {
            space: Space::DayLaborer,
            detail: Detail::WithCostSubstitution {
                detail: Box::new(Detail::None),
                plan: plan.clone(),
            },
        })
        .expect_err("DayLaborer must reject non-empty substitution plan");
    assert!(err.contains("not supported"));

    // MajorImprovement purchase uses explicit substitution even though 2 clay is in supply.
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            }),
            plan,
        },
    })
    .expect("explicit improvement substitution should succeed");

    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
}

#[test]
fn explicit_substitution_serde_and_state_hash_stability() {
    let game = setup_two_player_game(404);
    let baseline_hash = game.state_hash();

    let action = Action {
        space: Space::Fencing,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Fence {
                pastures: vec![vec![0]],
            }),
            plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                material_from: Good::Wood,
                material_to: Good::Clay,
                amount: 2,
            }]),
        },
    };
    let json = serde_json::to_string(&action).expect("serialize WithCostSubstitution");
    let decoded: Action = serde_json::from_str(&json).expect("deserialize WithCostSubstitution");
    assert_eq!(decoded, action);
    assert_eq!(game.state_hash(), baseline_hash);
}

#[test]
fn enumerate_cost_substitution_plans_includes_empty_mixed_and_respects_caps() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 3;
    p.supply.clay = 2;
    p.supply.grain = 1;
    p.cost_substitutions.push(CostSubstitutionRule {
        scope: CostSubstitutionScope::FenceBuilding,
        material_from: Good::Wood,
        material_to: Good::Clay,
        max_per_action: Some(1),
    });
    p.cost_substitutions.push(CostSubstitutionRule {
        scope: CostSubstitutionScope::FenceBuilding,
        material_from: Good::Wood,
        material_to: Good::Grain,
        max_per_action: Some(2),
    });
    let base = BTreeMap::from([(Good::Wood, 3)]);
    let plans = p.enumerate_cost_substitution_plans(CostSubstitutionScope::FenceBuilding, &base);
    // Empty + (0 clay, 1 grain) + (1 clay, 0 grain) + (1 clay, 1 grain) = 4 plans.
    assert_eq!(plans.len(), 4);
    assert!(plans.contains(&CostSubstitutionPlan::default()));
    assert!(plans.contains(&CostSubstitutionPlan::new(vec![
        CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Clay,
            amount: 1,
        },
        CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Grain,
            amount: 1,
        },
    ])));
}
