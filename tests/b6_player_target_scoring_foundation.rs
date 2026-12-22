use agricola_re_ai::model::{Config, Crop, Game, Good, Pasture, Tile};
use agricola_re_ai::player_targeting::{
    apply_space_use_tax, can_pay_space_use_tax, ceil_div, max_scoring_categories_count,
    meets_player_count_threshold, negate_unused_space_penalty, override_family_scoring_delta,
    per_entity_threshold_sum, resolve_players, total_animal_capacity, transfer_resource,
    turn_order_from, MostMetric, PlayerSelector, PlayerTargetContext, SpaceUseTax,
    TaxFailurePolicy,
};
use agricola_re_ai::score::score;

#[test]
fn player_selectors_handle_ties_sole_most_and_turn_order() {
    let mut game = Game::new(Config {
        players: 4,
        ..Config::default()
    });
    // Seat 1 and Seat 3 tie for most rooms (3 rooms each)
    game.public.players[1].farm[2].tile = Tile::Room;
    game.public.players[3].farm[2].tile = Tile::Room;
    // Seat 2 has sole most vegetables on fields (2)
    game.public.players[2].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    let ctx = PlayerTargetContext {
        owner: 0,
        acting_player: Some(2),
        affected_players: vec![0, 1, 3],
    };

    // B136 執事: all tied most rooms -> [1, 3]
    assert_eq!(
        resolve_players(
            &game.public,
            &PlayerSelector::AllTiedMost {
                metric: MostMetric::Rooms,
                min_value: 1,
            },
            &ctx
        ),
        vec![1, 3]
    );
    // SoleMost on tied rooms -> empty
    assert!(resolve_players(
        &game.public,
        &PlayerSelector::SoleMost {
            metric: MostMetric::Rooms,
            min_value: 1,
        },
        &ctx
    )
    .is_empty());
    // SoleMost on vegetables on fields -> [2]
    assert_eq!(
        resolve_players(
            &game.public,
            &PlayerSelector::SoleMost {
                metric: MostMetric::VegetablesOnFields,
                min_value: 1,
            },
            &ctx
        ),
        vec![2]
    );
    // D139 / E160: OwnerAndActingPlayer -> [0, 2]; deduplicates when equal
    assert_eq!(
        resolve_players(&game.public, &PlayerSelector::OwnerAndActingPlayer, &ctx),
        vec![0, 2]
    );
    // E167 / D159: AffectedPlayersTurnOrder starting from acting_player=2 -> [3, 0, 1]
    assert_eq!(turn_order_from(4, 2), vec![2, 3, 0, 1]);
    assert_eq!(
        resolve_players(
            &game.public,
            &PlayerSelector::AffectedPlayersTurnOrder,
            &ctx
        ),
        vec![3, 0, 1]
    );
}

#[test]
fn space_use_tax_and_cross_player_resource_transfer() {
    let mut game = Game::new(Config {
        players: 3,
        ..Config::default()
    });
    game.public.players[0].supply.food = 1;
    game.public.players[1].supply.food = 2;
    game.public.players[2].supply.food = 0;

    let tax = SpaceUseTax {
        owner: 0,
        cost: vec![(Good::Food, 1)],
        if_cannot_pay: TaxFailurePolicy::Illegal,
    };

    // Owner is never taxed by their own card
    assert!(can_pay_space_use_tax(&game.public, 0, &tax));
    assert!(!apply_space_use_tax(&mut game.public, 0, &tax).unwrap());
    assert_eq!(game.public.players[0].supply.food, 1);

    // Seat 1 pays 1 food to Seat 0
    assert!(can_pay_space_use_tax(&game.public, 1, &tax));
    assert!(apply_space_use_tax(&mut game.public, 1, &tax).unwrap());
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[1].supply.food, 1);

    // Seat 2 has 0 food -> Illegal blocks use
    assert!(!can_pay_space_use_tax(&game.public, 2, &tax));
    assert!(apply_space_use_tax(&mut game.public, 2, &tax).is_err());

    // D128 transfer_resource: Seat 0 pays 1 food to Seat 2
    transfer_resource(&mut game.public, 0, 2, Good::Food, 1).unwrap();
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[2].supply.food, 1);
    assert!(transfer_resource(&mut game.public, 0, 2, Good::Food, 99).is_err());
}

#[test]
fn v06_end_scoring_extensions_cover_ceil_thresholds_categories_and_penalties() {
    // D031 貯蔵部屋: 0.5pt rounded up
    assert_eq!(ceil_div(0, 2), 0);
    assert_eq!(ceil_div(1, 2), 1);
    assert_eq!(ceil_div(2, 2), 1);
    assert_eq!(ceil_div(3, 2), 2);
    assert_eq!(ceil_div(5, 2), 3);

    // C099 ガーデンデザイナー: per-field food 1/4/7 -> 1/2/3 pts
    let table = [(1, 1), (4, 2), (7, 3)];
    assert_eq!(per_entity_threshold_sum(&[0, 1, 5, 7], &table, None), 6);
    assert_eq!(
        per_entity_threshold_sum(&[1, 1, 1, 1], &[(1, 1)], Some(3)),
        3
    );

    // B035 装蹄刀: player-count dependent sheep threshold
    let b035 = [(2, 8), (3, 7), (4, 6)];
    assert!(meets_player_count_threshold(8, &b035, 2));
    assert!(!meets_player_count_threshold(7, &b035, 2));
    assert!(meets_player_count_threshold(7, &b035, 3));

    // D132 隠れ農夫: negate unused space penalty without creating positive points
    assert_eq!(negate_unused_space_penalty(4, 10, 1, None), (4, 4));
    assert_eq!(negate_unused_space_penalty(4, 2, 1, None), (2, 2));
    assert_eq!(negate_unused_space_penalty(4, 10, 1, Some(3)), (3, 3));

    // E159 老いた守銭奴: 4pt/person instead of 3pt/person -> +1 per family member
    assert_eq!(override_family_scoring_delta(5, 4), 5);

    // D100 君主: count standard categories reaching 4 points + C136 animal capacity
    let mut game = Game::new(Config::default());
    let p = &mut game.public.players[0];
    p.supply.grain = 8; // 4 pts
    p.supply.vegetable = 4; // 4 pts
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    });
    p.farm[2].stable = true; // 2-cell pasture with 1 stable = 8 capacity + 1 pet = 9
    assert_eq!(total_animal_capacity(p), 9);
    let sc = score(p);
    assert_eq!(max_scoring_categories_count(&sc), 2);
}
