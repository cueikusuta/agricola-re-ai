use std::collections::BTreeMap;

use agricola_re_ai::card_events::apply_after_worker_optional_decision;
use agricola_re_ai::cards::CardEffect;
use agricola_re_ai::model::{
    pasture_border, validate_player_state, Good, Pasture, Player, Space, Tile,
};
use agricola_re_ai::pending::{PendingDecision, PendingKind};

#[test]
fn fence_payment_ledger_tracks_budget_and_enforces_15_fence_limit() {
    let mut player = Player::new(0, 3);
    assert_eq!(player.fences_paid, 0);
    assert_eq!(player.fence_budget_used(), 0);
    assert_eq!(player.fence_materials_remaining(), 15);

    // Zero fences_paid is omitted from serialization to keep LOG_VERSION=5 hashes stable.
    let serialized_zero = serde_json::to_string(&player).expect("serialize player");
    assert!(!serialized_zero.contains("fences_paid"));

    // Place 4 fences on the farm, then pay 2 fence materials to a card.
    player.farm[1].tile = Tile::Pasture { id: 1 };
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![1],
        animal: None,
        quantity: 0,
    });
    player.fences = pasture_border(&[1]);
    assert_eq!(player.fence_budget_used(), 4);
    assert_eq!(player.fence_materials_remaining(), 11);

    player
        .pay_fence_materials(2)
        .expect("pay 2 fence materials");
    assert_eq!(player.fences_paid, 2);
    assert_eq!(player.fence_budget_used(), 6);
    assert_eq!(player.fence_materials_remaining(), 9);
    assert!(validate_player_state(&[2], &[0], 0, &player).is_ok());

    // Paying more than remaining fails cleanly without mutating state.
    assert!(player.pay_fence_materials(10).is_err());
    assert_eq!(player.fences_paid, 2);

    // Paying the exact remaining 9 reaches 15 and still passes validation.
    player
        .pay_fence_materials(9)
        .expect("pay remaining 9 fence materials");
    assert_eq!(player.fence_budget_used(), 15);
    assert_eq!(player.fence_materials_remaining(), 0);
    assert!(validate_player_state(&[2], &[0], 0, &player).is_ok());

    // Exceeding 15 combined fences + fences_paid fails validate_player_state.
    player.fences_paid += 1;
    assert!(validate_player_state(&[2], &[0], 0, &player).is_err());
}

#[test]
fn after_fence_build_exchange_effect_metadata_and_optional_decision_resolution() {
    let effect = CardEffect::AfterFenceBuildExchange {
        wood_amount: 1,
        fence_amount: 1,
        food_amount: 1,
        points: 1,
    };
    assert_eq!(effect.public_tag(), "after_fence_build_exchange");

    let mut player = Player::new(0, 0);
    player.supply.wood = 3;
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((1, 0));
    player.fences.insert((1, 1));

    let pending = PendingDecision::new(
        0,
        0,
        PendingKind::Custom {
            source_card: "TEST_AFBE".to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": "TEST_AFBE",
                "space": Space::Fencing,
                "action": "after_fence_build_exchange",
                "cost_good": Good::Wood,
                "cost_amount": 1,
                "fence_amount": 1,
                "food_amount": 1,
                "points": 1,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );

    let mut delayed_well = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();

    // Declining leaves resources, fences_paid, and bonus_points unchanged.
    let mut declined = player.clone();
    apply_after_worker_optional_decision(
        &pending,
        &mut declined,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        false,
    )
    .expect("decline decision");
    assert_eq!(declined.supply.wood, 3);
    assert_eq!(declined.supply.food, 0);
    assert_eq!(declined.fences_paid, 0);
    assert_eq!(declined.bonus_points, 0);

    // Confirming pays 1 wood + 1 fence material and grants 1 food + 1 bonus point.
    apply_after_worker_optional_decision(
        &pending,
        &mut player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        true,
    )
    .expect("confirm decision");
    assert_eq!(player.supply.wood, 2);
    assert_eq!(player.supply.food, 1);
    assert_eq!(player.fences_paid, 1);
    assert_eq!(player.fence_materials_remaining(), 10);
    assert_eq!(player.bonus_points, 1);
}
