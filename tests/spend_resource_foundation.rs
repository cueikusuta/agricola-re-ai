//! Public API unit tests for the `operation: spend_resource` shared foundation
//! and registry presence of A168, B017, B123, and E018.

use agricola_re_ai::cards::{
    apply_spend_costs, can_afford_spend_costs, eval_count_kind, spend_option_is_playable, CardSet,
    CountKind, ResourceSpend, SpendDestination, SpendOption, SpendReward,
};
use agricola_re_ai::model::{Good, Player, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution};
use agricola_re_ai::registry::build_default_registry;

#[test]
fn spend_cost_helpers_are_atomic_on_insufficient_resources() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 2;
    player.supply.food = 0;

    let costs = vec![
        ResourceSpend {
            good: Good::Wood,
            amount: 2,
            destination: SpendDestination::Supply,
        },
        ResourceSpend {
            good: Good::Food,
            amount: 1,
            destination: SpendDestination::Supply,
        },
    ];

    assert!(!can_afford_spend_costs(&player, &costs));
    let before = player.supply.clone();
    assert!(apply_spend_costs(&mut player, &costs, None).is_err());
    assert_eq!(
        player.supply, before,
        "failed spend must not partially deduct earlier costs"
    );

    player.supply.food = 1;
    assert!(can_afford_spend_costs(&player, &costs));
    let deposits =
        apply_spend_costs(&mut player, &costs, Some(Space::Forest)).expect("spend succeeds");
    assert!(deposits.is_empty());
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.food, 0);
}

#[test]
fn spend_cost_returns_accumulation_deposit_for_used_space() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 3;

    let costs = vec![ResourceSpend {
        good: Good::Wood,
        amount: 2,
        destination: SpendDestination::UsedAccumulationSpace,
    }];

    // Missing trigger space must fail without mutating supply.
    assert!(apply_spend_costs(&mut player, &costs, None).is_err());
    assert_eq!(player.supply.wood, 3);

    let deposits = apply_spend_costs(&mut player, &costs, Some(Space::Forest))
        .expect("deposit to Forest succeeds");
    assert_eq!(player.supply.wood, 1);
    assert_eq!(deposits, vec![(Space::Forest, 2)]);
}

#[test]
fn spend_option_is_playable_checks_both_cost_and_plow_sites() {
    let mut player = Player::new(0, 0);
    player.supply.food = 1;
    let opt = SpendOption {
        costs: vec![ResourceSpend {
            good: Good::Food,
            amount: 1,
            destination: SpendDestination::Supply,
        }],
        reward: SpendReward::PlowField { amount: 1 },
    };
    assert!(!spend_option_is_playable(&player, &opt, &[]));
    assert!(spend_option_is_playable(&player, &opt, &[0]));
    player.supply.food = 0;
    assert!(!spend_option_is_playable(&player, &opt, &[0]));
}

#[test]
fn count_kind_rooms_tracks_player_room_count() {
    let mut player = Player::new(0, 0);
    assert_eq!(
        eval_count_kind(
            &CardSet {
                definitions: vec![]
            },
            &player,
            CountKind::Rooms
        ),
        2
    );
    player.farm[10].tile = Tile::Room;
    assert_eq!(
        eval_count_kind(
            &CardSet {
                definitions: vec![]
            },
            &player,
            CountKind::Rooms
        ),
        3
    );
}

#[test]
fn spend_resource_pending_default_resolution_declines_optional_and_rejects_mandatory() {
    let optional_kind = PendingKind::SpendResource {
        source_card: "B123".to_owned(),
        optional: true,
        options: vec![],
        trigger_space: None,
        valid_plow_sites: vec![],
    };
    assert_eq!(
        optional_kind.default_resolution(),
        Some(PendingResolution::SpendResource {
            option_index: None,
            plow_site_indices: vec![],
            animal_plan: None,
        })
    );

    let mandatory_kind = PendingKind::SpendResource {
        source_card: "TEST".to_owned(),
        optional: false,
        options: vec![],
        trigger_space: None,
        valid_plow_sites: vec![],
    };
    assert_eq!(mandatory_kind.default_resolution(), None);
}

#[test]
fn registry_indexes_all_four_spend_resource_cards() {
    let registry = build_default_registry().expect("default registry builds");
    for id in ["A168", "B017", "B123", "E018"] {
        assert!(
            registry.get_by_external(id).is_some(),
            "card {id} should be registered in default registry"
        );
    }
}
