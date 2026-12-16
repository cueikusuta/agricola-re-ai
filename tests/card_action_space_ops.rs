use agricola_re_ai::card_action_space_ops::{
    BoardOccupancySnapshot, CardActionSpaceRegistry, MajorImprovementId, SpaceUseBlockReason,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn a039_chapel_public_space_owner_free_and_non_owner_pays_grain_toll() {
    let mut reg = CardActionSpaceRegistry::new();
    reg.register_a039_chapel(0);

    let mut supplies = vec![Supply::default(), Supply::default()];
    let mut bonus_points = vec![0, 0];
    let board = BoardOccupancySnapshot::default();

    // Non-owner without grain cannot use Chapel.
    let err = reg
        .use_space("A039", 1, &mut supplies, &mut bonus_points, &board)
        .unwrap_err();
    assert_eq!(
        err,
        SpaceUseBlockReason::InsufficientToll {
            good: Good::Grain,
            required: 1,
            have: 0,
        }
    );

    // Non-owner with 1 grain transfers it to owner (seat 0) and gains 3 bonus points.
    supplies[1].set(Good::Grain, 2);
    let outcome = reg
        .use_space("A039", 1, &mut supplies, &mut bonus_points, &board)
        .unwrap();
    assert_eq!(outcome.toll_paid, Some((Good::Grain, 1)));
    assert_eq!(outcome.bonus_points_gained, 3);
    assert_eq!(supplies[1].get(Good::Grain), 1);
    assert_eq!(supplies[0].get(Good::Grain), 1);
    assert_eq!(bonus_points[1], 3);

    // Space is occupied for the rest of the round.
    let occ_err = reg
        .use_space("A039", 0, &mut supplies, &mut bonus_points, &board)
        .unwrap_err();
    assert_eq!(occ_err, SpaceUseBlockReason::AlreadyOccupied { by_seat: 1 });

    // Next round after Returning Home: owner uses Chapel without paying grain.
    reg.clear_round_occupancy();
    let owner_outcome = reg
        .use_space("A039", 0, &mut supplies, &mut bonus_points, &board)
        .unwrap();
    assert_eq!(owner_outcome.toll_paid, None);
    assert_eq!(owner_outcome.bonus_points_gained, 3);
    assert_eq!(supplies[0].get(Good::Grain), 1);
    assert_eq!(bonus_points[0], 3);
}

#[test]
fn a162_forest_tallyman_requires_both_forest_and_clay_pit_occupied() {
    let mut reg = CardActionSpaceRegistry::new();
    reg.register_a162_forest_tallyman(0);

    let mut supplies = vec![Supply::default(), Supply::default()];
    let mut bonus_points = vec![0, 0];

    // Only Forest occupied -> blocked.
    let partial = BoardOccupancySnapshot {
        forest_occupied: true,
        clay_pit_occupied: false,
    };
    assert_eq!(
        reg.use_space("A162", 0, &mut supplies, &mut bonus_points, &partial)
            .unwrap_err(),
        SpaceUseBlockReason::RequiredBoardSpacesUnoccupied
    );

    // Both occupied, but non-owner -> blocked.
    let both = BoardOccupancySnapshot {
        forest_occupied: true,
        clay_pit_occupied: true,
    };
    assert_eq!(
        reg.use_space("A162", 1, &mut supplies, &mut bonus_points, &both)
            .unwrap_err(),
        SpaceUseBlockReason::OwnerOnly { owner_seat: 0 }
    );

    // Both occupied, owner uses it -> gains 2 clay and 3 wood.
    let outcome = reg
        .use_space("A162", 0, &mut supplies, &mut bonus_points, &both)
        .unwrap();
    assert_eq!(
        outcome.resources_gained,
        vec![(Good::Clay, 2), (Good::Wood, 3)]
    );
    assert_eq!(supplies[0].get(Good::Clay), 2);
    assert_eq!(supplies[0].get(Good::Wood), 3);
}

#[test]
fn d116_tree_inspector_accumulates_wood_owner_only_and_resets_on_quarry_reveal() {
    let mut reg = CardActionSpaceRegistry::new();
    reg.register_d116_tree_inspector(0);

    let mut supplies = vec![Supply::default(), Supply::default()];
    let mut bonus_points = vec![0, 0];
    let board = BoardOccupancySnapshot::default();

    // Two rounds pass -> 2 wood accumulated on card.
    reg.refill_round_accumulations();
    reg.refill_round_accumulations();
    assert_eq!(reg.get("D116").unwrap().accumulated_goods, 2);

    // Non-owner cannot use personal accumulation space.
    assert_eq!(
        reg.use_space("D116", 1, &mut supplies, &mut bonus_points, &board)
            .unwrap_err(),
        SpaceUseBlockReason::OwnerOnly { owner_seat: 0 }
    );

    // Quarry newly revealed -> all wood on D116 is discarded.
    let resets = reg.on_stone_accumulation_space_revealed();
    assert_eq!(resets.len(), 1);
    assert_eq!(resets[0].card_id, "D116");
    assert_eq!(resets[0].discarded_amount, 2);
    assert_eq!(reg.get("D116").unwrap().accumulated_goods, 0);

    // Next round refills 1 wood; owner takes it.
    reg.refill_round_accumulations();
    let outcome = reg
        .use_space("D116", 0, &mut supplies, &mut bonus_points, &board)
        .unwrap();
    assert_eq!(outcome.resources_gained, vec![(Good::Wood, 1)]);
    assert_eq!(supplies[0].get(Good::Wood), 1);
    assert_eq!(reg.get("D116").unwrap().accumulated_goods, 0);
}

#[test]
fn e161_elder_baker_owner_space_grants_3_grain_and_unlocks_stone_oven_via_minor() {
    let mut reg = CardActionSpaceRegistry::new();
    reg.register_e161_elder_baker(0);

    let mut supplies = vec![Supply::default(), Supply::default()];
    let mut bonus_points = vec![0, 0];
    let board = BoardOccupancySnapshot::default();

    // Passive override: owner can build Stone Oven on a Minor Improvement action; others cannot.
    assert!(reg.can_build_major_via_minor(0, MajorImprovementId::StoneOven));
    assert!(!reg.can_build_major_via_minor(1, MajorImprovementId::StoneOven));
    assert!(!reg.can_build_major_via_minor(0, MajorImprovementId::BasketmakersWorkshop));

    // Non-owner cannot use Elder Baker space.
    assert_eq!(
        reg.use_space("E161", 1, &mut supplies, &mut bonus_points, &board)
            .unwrap_err(),
        SpaceUseBlockReason::OwnerOnly { owner_seat: 0 }
    );

    // Owner uses Elder Baker space -> gains 3 grain.
    let outcome = reg
        .use_space("E161", 0, &mut supplies, &mut bonus_points, &board)
        .unwrap();
    assert_eq!(outcome.resources_gained, vec![(Good::Grain, 3)]);
    assert_eq!(supplies[0].get(Good::Grain), 3);
}
