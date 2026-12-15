use agricola_re_ai::model::{Config, Game, Good, Player, Supply};
use agricola_re_ai::payment_plan::{
    apply_payment_plan, can_afford, enumerate_payment_plans, validate_payment_plan, CostContext,
    CostModifier, PaymentPlan, ResourceBundle,
};

fn player_with_supply(entries: &[(Good, u32)]) -> Player {
    let mut game = Game::new(Config::default());
    let mut player = game.public.players.remove(0);
    player.supply = Supply::default();
    for &(good, amount) in entries {
        player.supply.set(good, amount);
    }
    player
}

#[test]
fn resource_bundle_helpers_and_atomic_deduction() {
    let mut bundle = ResourceBundle::from_entries([
        (Good::Wood, 2),
        (Good::Wood, 3),
        (Good::Clay, 0),
        (Good::Reed, 1),
    ]);
    assert_eq!(bundle.get(Good::Wood), 5);
    assert_eq!(bundle.get(Good::Clay), 0);
    assert_eq!(bundle.get(Good::Reed), 1);
    assert_eq!(bundle.total(), 6);
    assert!(!bundle.as_map().contains_key(&Good::Clay));

    bundle.add(Good::Stone, 2);
    assert_eq!(bundle.total(), 8);

    let sub = ResourceBundle::from_entries([(Good::Wood, 3), (Good::Stone, 2)]);
    let remainder = bundle.sub_checked(&sub).expect("should subtract cleanly");
    assert_eq!(
        remainder,
        ResourceBundle::from_entries([(Good::Wood, 2), (Good::Reed, 1)])
    );
    assert!(remainder
        .sub_checked(&ResourceBundle::single(Good::Reed, 2))
        .is_none());

    // Fail-closed deduction: player has enough Wood, not enough Reed.
    let mut player = player_with_supply(&[(Good::Wood, 5), (Good::Reed, 0)]);
    let cost = ResourceBundle::from_entries([(Good::Wood, 3), (Good::Reed, 1)]);
    assert!(!cost.can_be_paid_by(&player));
    assert!(cost.deduct_from_player(&mut player).is_err());
    // Supply must be completely unchanged.
    assert_eq!(player.supply.get(Good::Wood), 5);
    assert_eq!(player.supply.get(Good::Reed), 0);

    // Sufficient inventory deducts atomically.
    player.supply.set(Good::Reed, 2);
    assert!(cost.can_be_paid_by(&player));
    assert_eq!(
        ResourceBundle::from_player_inventory(&player),
        ResourceBundle::from_entries([(Good::Wood, 5), (Good::Reed, 2)])
    );
    cost.deduct_from_player(&mut player)
        .expect("atomic deduction should succeed");
    assert_eq!(player.supply.get(Good::Wood), 2);
    assert_eq!(player.supply.get(Good::Reed), 1);
}

#[test]
fn free_override_short_circuits_cost_and_other_modifiers() {
    let base = ResourceBundle::from_entries([(Good::Wood, 5), (Good::Reed, 2)]);
    let modifiers = vec![
        CostModifier::CostOverride {
            context: CostContext::RoomBuild,
            replacement: ResourceBundle::from_entries([(Good::Clay, 3), (Good::Reed, 1)]),
        },
        CostModifier::FreeOverride {
            context: CostContext::RoomBuild,
        },
    ];
    let empty_inv = ResourceBundle::empty();

    assert!(can_afford(
        CostContext::RoomBuild,
        &base,
        &modifiers,
        &empty_inv
    ));
    let plans = enumerate_payment_plans(CostContext::RoomBuild, &base, &modifiers, &empty_inv);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].paid, ResourceBundle::empty());
    assert_eq!(
        plans[0].applied_modifiers,
        vec!["free_override".to_string()]
    );
}

#[test]
fn cost_override_plus_flat_discount_and_saturating_floor() {
    let base = ResourceBundle::from_entries([(Good::Wood, 5), (Good::Reed, 2)]);
    let modifiers = vec![
        CostModifier::CostOverride {
            context: CostContext::RoomBuild,
            replacement: ResourceBundle::from_entries([(Good::Wood, 3), (Good::Reed, 2)]),
        },
        CostModifier::FlatDiscount {
            context: CostContext::RoomBuild,
            good: Good::Wood,
            amount: 5, // exceeds overridden 3 -> saturates at 0
        },
        CostModifier::FlatDiscount {
            context: CostContext::RoomBuild,
            good: Good::Reed,
            amount: 1,
        },
    ];
    let inventory = ResourceBundle::from_entries([(Good::Reed, 1)]);

    let plans = enumerate_payment_plans(CostContext::RoomBuild, &base, &modifiers, &inventory);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].paid, ResourceBundle::single(Good::Reed, 1));
    assert_eq!(plans[0].paid.get(Good::Wood), 0);
}

#[test]
fn choice_discount_enumerates_distinct_valid_reductions_and_deduplicates() {
    let base = ResourceBundle::from_entries([(Good::Wood, 2), (Good::Clay, 2), (Good::Reed, 1)]);
    let modifiers = vec![CostModifier::ChoiceDiscount {
        context: CostContext::MajorImprovement,
        eligible_goods: vec![Good::Wood, Good::Clay, Good::Wood], // duplicate good in list
        amount: 2,
    }];
    let inventory =
        ResourceBundle::from_entries([(Good::Wood, 5), (Good::Clay, 5), (Good::Reed, 5)]);

    let plans =
        enumerate_payment_plans(CostContext::MajorImprovement, &base, &modifiers, &inventory);
    let paid_bundles: Vec<ResourceBundle> = plans.iter().map(|p| p.paid.clone()).collect();
    // 3 distinct distributions of 2 off {Wood:2, Clay:2}:
    // (-2 Wood, 0 Clay) => {Clay:2, Reed:1}
    // (-1 Wood, -1 Clay) => {Wood:1, Clay:1, Reed:1}
    // (0 Wood, -2 Clay) => {Wood:2, Reed:1}
    assert_eq!(paid_bundles.len(), 3);
    assert!(paid_bundles.contains(&ResourceBundle::from_entries([
        (Good::Clay, 2),
        (Good::Reed, 1),
    ])));
    assert!(paid_bundles.contains(&ResourceBundle::from_entries([
        (Good::Wood, 1),
        (Good::Clay, 1),
        (Good::Reed, 1),
    ])));
    assert!(paid_bundles.contains(&ResourceBundle::from_entries([
        (Good::Wood, 2),
        (Good::Reed, 1),
    ])));

    // Choice discount exceeding total eligible cost saturates cleanly.
    let small_base = ResourceBundle::from_entries([(Good::Wood, 1), (Good::Food, 2)]);
    let over_discount = vec![CostModifier::ChoiceDiscount {
        context: CostContext::MajorImprovement,
        eligible_goods: vec![Good::Wood, Good::Clay],
        amount: 4,
    }];
    let rich_inv = ResourceBundle::from_entries([(Good::Food, 2)]);
    let small_plans = enumerate_payment_plans(
        CostContext::MajorImprovement,
        &small_base,
        &over_discount,
        &rich_inv,
    );
    assert_eq!(small_plans.len(), 1);
    assert_eq!(small_plans[0].paid, ResourceBundle::single(Good::Food, 2));
}

#[test]
fn resource_substitution_ratios_max_uses_and_chaining() {
    // 1:1 substitution with max_uses cap.
    let base = ResourceBundle::single(Good::Wood, 3);
    let bounded_mod = vec![CostModifier::ResourceSubstitution {
        context: CostContext::FenceBuild,
        from: Good::Wood,
        to: Good::Clay,
        ratio_from: 1,
        ratio_to: 1,
        max_uses: Some(1),
    }];
    let inv = ResourceBundle::from_entries([(Good::Wood, 3), (Good::Clay, 3)]);
    let plans = enumerate_payment_plans(CostContext::FenceBuild, &base, &bounded_mod, &inv);
    let paid: Vec<ResourceBundle> = plans.iter().map(|p| p.paid.clone()).collect();
    assert_eq!(
        paid,
        vec![
            ResourceBundle::from_entries([(Good::Wood, 2), (Good::Clay, 1)]),
            ResourceBundle::single(Good::Wood, 3),
        ]
    );

    // 1:2 substitution (pay 2 food instead of 1 stone) — sorts lowest total first.
    let stone_cost = ResourceBundle::single(Good::Stone, 2);
    let ratio_mod = vec![CostModifier::ResourceSubstitution {
        context: CostContext::MinorImprovement,
        from: Good::Stone,
        to: Good::Food,
        ratio_from: 1,
        ratio_to: 2,
        max_uses: None,
    }];
    let inv2 = ResourceBundle::from_entries([(Good::Stone, 2), (Good::Food, 4)]);
    let plans2 = enumerate_payment_plans(
        CostContext::MinorImprovement,
        &stone_cost,
        &ratio_mod,
        &inv2,
    );
    let totals: Vec<u32> = plans2.iter().map(|p| p.paid.total()).collect();
    assert_eq!(totals, vec![2, 3, 4]);
    assert_eq!(plans2[0].paid, ResourceBundle::single(Good::Stone, 2));
    assert_eq!(
        plans2[1].paid,
        ResourceBundle::from_entries([(Good::Stone, 1), (Good::Food, 2)])
    );
    assert_eq!(plans2[2].paid, ResourceBundle::single(Good::Food, 4));

    // Chained substitution (Wood -> Clay -> Food) works regardless of modifier order.
    let chain_forward = vec![
        CostModifier::ResourceSubstitution {
            context: CostContext::Occupation,
            from: Good::Wood,
            to: Good::Clay,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: None,
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::Occupation,
            from: Good::Clay,
            to: Good::Food,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: None,
        },
    ];
    let chain_reverse = vec![chain_forward[1].clone(), chain_forward[0].clone()];
    let wood_cost = ResourceBundle::single(Good::Wood, 1);
    let food_only = ResourceBundle::single(Good::Food, 1);

    let forward_plans = enumerate_payment_plans(
        CostContext::Occupation,
        &wood_cost,
        &chain_forward,
        &food_only,
    );
    let reverse_plans = enumerate_payment_plans(
        CostContext::Occupation,
        &wood_cost,
        &chain_reverse,
        &food_only,
    );
    assert_eq!(forward_plans.len(), 1);
    assert_eq!(forward_plans[0].paid, ResourceBundle::single(Good::Food, 1));
    assert_eq!(reverse_plans.len(), 1);
    assert_eq!(reverse_plans[0].paid, ResourceBundle::single(Good::Food, 1));

    // Bidirectional substitution cycle terminates cleanly.
    let cycle_mods = vec![
        CostModifier::ResourceSubstitution {
            context: CostContext::StableBuild,
            from: Good::Wood,
            to: Good::Clay,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: None,
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::StableBuild,
            from: Good::Clay,
            to: Good::Wood,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: None,
        },
    ];
    let stable_cost = ResourceBundle::single(Good::Wood, 2);
    let stable_inv = ResourceBundle::from_entries([(Good::Wood, 2), (Good::Clay, 2)]);
    let cycle_plans = enumerate_payment_plans(
        CostContext::StableBuild,
        &stable_cost,
        &cycle_mods,
        &stable_inv,
    );
    assert_eq!(cycle_plans.len(), 3);
}

#[test]
fn can_afford_enabled_by_discount_and_substitution() {
    let base = ResourceBundle::from_entries([(Good::Wood, 3), (Good::Reed, 1)]);
    let inventory =
        ResourceBundle::from_entries([(Good::Wood, 1), (Good::Clay, 1), (Good::Food, 1)]);

    assert!(!can_afford(CostContext::RoomBuild, &base, &[], &inventory));

    let modifiers = vec![
        CostModifier::FlatDiscount {
            context: CostContext::RoomBuild,
            good: Good::Wood,
            amount: 1,
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::RoomBuild,
            from: Good::Wood,
            to: Good::Clay,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: Some(1),
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::RoomBuild,
            from: Good::Reed,
            to: Good::Food,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: Some(1),
        },
    ];
    assert!(can_afford(
        CostContext::RoomBuild,
        &base,
        &modifiers,
        &inventory
    ));
}

#[test]
fn apply_payment_plan_is_atomic_and_fail_closed() {
    let base = ResourceBundle::from_entries([(Good::Wood, 2), (Good::Reed, 1)]);
    let modifiers = vec![CostModifier::ResourceSubstitution {
        context: CostContext::RoomBuild,
        from: Good::Wood,
        to: Good::Clay,
        ratio_from: 1,
        ratio_to: 1,
        max_uses: Some(1),
    }];

    // Insufficient inventory -> Err and no mutation.
    let mut poor_player = player_with_supply(&[(Good::Wood, 1), (Good::Clay, 1), (Good::Reed, 0)]);
    let chosen = ResourceBundle::from_entries([(Good::Wood, 1), (Good::Clay, 1), (Good::Reed, 1)]);
    assert!(apply_payment_plan(
        &mut poor_player,
        CostContext::RoomBuild,
        &base,
        &modifiers,
        &chosen
    )
    .is_err());
    assert_eq!(poor_player.supply.get(Good::Wood), 1);
    assert_eq!(poor_player.supply.get(Good::Clay), 1);
    assert_eq!(poor_player.supply.get(Good::Reed), 0);

    // Affordable but invalid chosen bundle -> Err and no mutation.
    let mut rich_player = player_with_supply(&[(Good::Wood, 3), (Good::Clay, 3), (Good::Reed, 2)]);
    let underpaid = ResourceBundle::from_entries([(Good::Wood, 1), (Good::Reed, 1)]);
    assert!(apply_payment_plan(
        &mut rich_player,
        CostContext::RoomBuild,
        &base,
        &modifiers,
        &underpaid
    )
    .is_err());
    assert_eq!(rich_player.supply.get(Good::Wood), 3);
    assert_eq!(rich_player.supply.get(Good::Clay), 3);
    assert_eq!(rich_player.supply.get(Good::Reed), 2);

    // Valid chosen bundle -> Ok and exact deduction.
    let applied = apply_payment_plan(
        &mut rich_player,
        CostContext::RoomBuild,
        &base,
        &modifiers,
        &chosen,
    )
    .expect("valid payment plan should apply");
    assert_eq!(applied.paid, chosen);
    assert_eq!(rich_player.supply.get(Good::Wood), 2);
    assert_eq!(rich_player.supply.get(Good::Clay), 2);
    assert_eq!(rich_player.supply.get(Good::Reed), 1);
}

#[test]
fn context_isolation_prevents_cross_context_modifiers() {
    let base = ResourceBundle::from_entries([(Good::Wood, 5), (Good::Reed, 2)]);
    let renovation_only_mods = vec![
        CostModifier::FreeOverride {
            context: CostContext::Renovation,
        },
        CostModifier::FlatDiscount {
            context: CostContext::Renovation,
            good: Good::Reed,
            amount: 2,
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::Renovation,
            from: Good::Wood,
            to: Good::Clay,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: None,
        },
    ];
    let inventory =
        ResourceBundle::from_entries([(Good::Wood, 5), (Good::Clay, 5), (Good::Reed, 2)]);

    let room_plans = enumerate_payment_plans(
        CostContext::RoomBuild,
        &base,
        &renovation_only_mods,
        &inventory,
    );
    assert_eq!(room_plans.len(), 1);
    assert_eq!(room_plans[0].paid, base);
    assert!(room_plans[0].applied_modifiers.is_empty());

    let reno_plans = enumerate_payment_plans(
        CostContext::Renovation,
        &base,
        &renovation_only_mods,
        &inventory,
    );
    assert_eq!(reno_plans.len(), 1);
    assert_eq!(reno_plans[0].paid, ResourceBundle::empty());
}

#[test]
fn determinism_and_serde_roundtrip() {
    let base = ResourceBundle::from_entries([(Good::Wood, 3), (Good::Clay, 2), (Good::Reed, 1)]);
    let modifiers = vec![
        CostModifier::FlatDiscount {
            context: CostContext::MinorImprovement,
            good: Good::Wood,
            amount: 1,
        },
        CostModifier::ChoiceDiscount {
            context: CostContext::MinorImprovement,
            eligible_goods: vec![Good::Clay, Good::Wood, Good::Reed],
            amount: 1,
        },
        CostModifier::ResourceSubstitution {
            context: CostContext::MinorImprovement,
            from: Good::Wood,
            to: Good::Food,
            ratio_from: 1,
            ratio_to: 1,
            max_uses: Some(1),
        },
    ];
    let inventory = ResourceBundle::from_entries([
        (Good::Wood, 5),
        (Good::Clay, 5),
        (Good::Reed, 5),
        (Good::Food, 5),
    ]);

    let first =
        enumerate_payment_plans(CostContext::MinorImprovement, &base, &modifiers, &inventory);
    assert!(!first.is_empty());
    for _ in 0..10 {
        let again =
            enumerate_payment_plans(CostContext::MinorImprovement, &base, &modifiers, &inventory);
        assert_eq!(first, again);
    }

    // Verify sorted order (non-decreasing total, then lexicographic bundle).
    for pair in first.windows(2) {
        assert!(pair[0] <= pair[1]);
    }

    // Verify validate_payment_plan matches every enumerated plan.
    for plan in &first {
        let validated = validate_payment_plan(
            CostContext::MinorImprovement,
            &base,
            &modifiers,
            &inventory,
            &plan.paid,
        )
        .expect("enumerated plan must validate");
        assert_eq!(validated, *plan);
    }

    // Verify serde round-trip for modifiers and plans.
    let mods_json = serde_json::to_string(&modifiers).expect("serialize modifiers");
    let mods_back: Vec<CostModifier> =
        serde_json::from_str(&mods_json).expect("deserialize modifiers");
    assert_eq!(modifiers, mods_back);

    let plans_json = serde_json::to_string(&first).expect("serialize plans");
    let plans_back: Vec<PaymentPlan> =
        serde_json::from_str(&plans_json).expect("deserialize plans");
    assert_eq!(first, plans_back);
}
