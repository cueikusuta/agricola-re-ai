//! End-to-end tests for the Issue #794 / #1593 heterogeneous action-space item
//! foundation, exercised through the public crate API and [`Game::apply`].
//!
//! These tests verify that:
//! - goods other than a space's native accumulating good can be placed on any
//!   action space (accumulating or not),
//! - direct take / leave / return / remove operations work on board state,
//! - placed extra goods are collected into the supplying player's supply when
//!   the space is used by a worker,
//! - paired-space helpers (C093/C130/E166 style) move and place goods correctly.

use agricola_re_ai::accum_hetero_ops::{
    animal_on_space, collect_all_goods_on_space, good_on_space, has_extra_goods,
    leave_bundle_on_space, leave_good_on_space, move_good_across_pair, place_animal_on_space,
    place_good_on_pair_other, place_good_on_space, remove_good_from_space_to_supply,
    return_native_to_space_leaving, space_stock, take_animal_from_space, take_good_from_space,
    take_up_to_good_from_space, ItemSource, SpacePair,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Space};

fn two_player_game() -> Game {
    Game::new(Config {
        seed: 42,
        additional_action_space_enabled: false,
        players: 2,
    })
}

#[test]
fn tier_2_heterogeneous_good_on_accumulating_space_collected_on_worker_use() {
    let mut game = two_player_game();
    let active = game.public.active_player;
    let forest_wood_before = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    assert!(forest_wood_before > 0);

    // C093-style: place 1 stone from the general supply onto Forest (a wood
    // accumulation space) — a heterogeneous good on an accumulating space.
    place_good_on_space(
        &mut game.public,
        game.config.players,
        Space::Forest,
        Good::Stone,
        1,
        ItemSource::GeneralSupply,
    )
    .unwrap();

    assert!(has_extra_goods(&game.public, Space::Forest));
    let snap = space_stock(&game.public, game.config.players, Space::Forest);
    assert_eq!(snap.good_count(Good::Wood), forest_wood_before);
    assert_eq!(snap.good_count(Good::Stone), 1);
    assert_eq!(snap.total_goods(), forest_wood_before + 1);

    let wood_before = game.public.players[active].supply.wood;
    let stone_before = game.public.players[active].supply.stone;

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // Native wood and the extra stone are both collected on worker use.
    assert_eq!(
        game.public.players[active].supply.wood,
        wood_before + forest_wood_before
    );
    assert_eq!(game.public.players[active].supply.stone, stone_before + 1);
    assert!(!has_extra_goods(&game.public, Space::Forest));
    assert_eq!(
        good_on_space(
            &game.public,
            game.config.players,
            Space::Forest,
            Good::Stone
        ),
        0
    );
}

#[test]
fn tier_2_extra_good_on_non_accumulating_space_collected_on_next_visit() {
    let mut game = two_player_game();
    let p0 = game.public.active_player;
    let food_before = game.public.players[p0].supply.food;

    // D101-style: leave 1 food from the player's supply onto a non-accumulating
    // space (Grain Utilization).
    leave_good_on_space(
        &mut game.public,
        game.config.players,
        p0,
        Space::GrainUtilization,
        Good::Food,
        1,
    )
    .unwrap();
    assert_eq!(game.public.players[p0].supply.food, food_before - 1);
    assert_eq!(
        good_on_space(
            &game.public,
            game.config.players,
            Space::GrainUtilization,
            Good::Food
        ),
        1
    );

    // Place 1 reed on DayLaborer (non-accumulating, normally grants 2 food).
    place_good_on_space(
        &mut game.public,
        game.config.players,
        Space::DayLaborer,
        Good::Reed,
        1,
        ItemSource::GeneralSupply,
    )
    .unwrap();

    let food_before = game.public.players[p0].supply.food;
    let reed_before = game.public.players[p0].supply.reed;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    assert_eq!(game.public.players[p0].supply.food, food_before + 2);
    assert_eq!(game.public.players[p0].supply.reed, reed_before + 1);
    assert!(!has_extra_goods(&game.public, Space::DayLaborer));
}

#[test]
fn direct_take_leave_return_remove_and_take_up_to_on_public_state() {
    let mut game = two_player_game();
    let p0 = 0;
    let clay_before = game.public.players[p0].supply.clay;

    // Seed ClayPit with 1 native clay and 2 extra stone.
    game.public.accumulations.insert(Space::ClayPit, 1);
    place_good_on_space(
        &mut game.public,
        game.config.players,
        Space::ClayPit,
        Good::Stone,
        2,
        ItemSource::GeneralSupply,
    )
    .unwrap();

    // Direct take fails closed when requesting more than is available.
    assert!(take_good_from_space(
        &mut game.public,
        game.config.players,
        p0,
        Space::ClayPit,
        Good::Clay,
        2
    )
    .is_err());

    // Exact take drains the native entry cleanly.
    let taken = take_good_from_space(
        &mut game.public,
        game.config.players,
        p0,
        Space::ClayPit,
        Good::Clay,
        1,
    )
    .unwrap();
    assert_eq!(taken, 1);
    assert_eq!(game.public.players[p0].supply.clay, clay_before + 1);
    assert!(!game.public.accumulations.contains_key(&Space::ClayPit));

    // take_up_to takes all remaining 2 stone when asking for 5.
    let taken_stone = take_up_to_good_from_space(
        &mut game.public,
        game.config.players,
        p0,
        Space::ClayPit,
        Good::Stone,
        5,
    )
    .unwrap();
    assert_eq!(taken_stone, 2);
    assert_eq!(game.public.players[p0].supply.stone, 2);
    assert!(game.public.space_extra_goods.is_empty());

    // Leave 1 wood from the player's supply onto ClayPit.
    game.public.players[p0].supply.wood = 1;
    leave_good_on_space(
        &mut game.public,
        game.config.players,
        p0,
        Space::ClayPit,
        Good::Wood,
        1,
    )
    .unwrap();
    assert_eq!(game.public.players[p0].supply.wood, 0);
    assert_eq!(
        good_on_space(
            &game.public,
            game.config.players,
            Space::ClayPit,
            Good::Wood
        ),
        1
    );

    // Return the wood back to the general supply.
    remove_good_from_space_to_supply(
        &mut game.public,
        game.config.players,
        Space::ClayPit,
        Good::Wood,
        1,
    )
    .unwrap();
    assert_eq!(
        good_on_space(
            &game.public,
            game.config.players,
            Space::ClayPit,
            Good::Wood
        ),
        0
    );
    assert!(game.public.space_extra_goods.is_empty());
}

#[test]
fn return_native_to_space_leaving_tops_up_shortfall_through_public_api() {
    let mut game = two_player_game();
    game.public.accumulations.remove(&Space::Forest);
    game.public.players[0].supply.wood = 5;

    let returned =
        return_native_to_space_leaving(&mut game.public, game.config.players, 0, Space::Forest, 2)
            .unwrap();
    assert_eq!(returned, 2);
    assert_eq!(game.public.players[0].supply.wood, 3);
    assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&2));

    // Already at >= 2: no-op.
    let returned_again =
        return_native_to_space_leaving(&mut game.public, game.config.players, 0, Space::Forest, 2)
            .unwrap();
    assert_eq!(returned_again, 0);
    assert_eq!(game.public.players[0].supply.wood, 3);
}

#[test]
fn pair_operations_cover_c093_c130_and_e166_through_public_api() {
    let mut game = Game::new(Config {
        seed: 42,
        additional_action_space_enabled: false,
        players: 4,
    });

    // C093: used Forest -> place 1 stone on ClayPit.
    let dest = place_good_on_pair_other(
        &mut game.public,
        game.config.players,
        SpacePair::ForestClayPit,
        Space::Forest,
        Good::Stone,
        1,
        ItemSource::GeneralSupply,
    )
    .unwrap();
    assert_eq!(dest, Space::ClayPit);
    assert_eq!(
        good_on_space(
            &game.public,
            game.config.players,
            Space::ClayPit,
            Good::Stone
        ),
        1
    );

    // C130: used Grove -> place 2 reed on Hollow.
    let dest = place_good_on_pair_other(
        &mut game.public,
        game.config.players,
        SpacePair::GroveHollow,
        Space::Grove,
        Good::Reed,
        2,
        ItemSource::GeneralSupply,
    )
    .unwrap();
    assert_eq!(dest, Space::Hollow);
    assert_eq!(
        good_on_space(&game.public, game.config.players, Space::Hollow, Good::Reed),
        2
    );

    // E166: move 1 food from Fishing to Traveling Players.
    game.public.accumulations.insert(Space::Fishing, 2);
    game.public.accumulations.insert(Space::TravelingPlayers, 1);
    let dest = move_good_across_pair(
        &mut game.public,
        game.config.players,
        SpacePair::FishingTravelingPlayers,
        Space::Fishing,
        Good::Food,
        1,
    )
    .unwrap();
    assert_eq!(dest, Space::TravelingPlayers);
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    assert_eq!(
        game.public.accumulations.get(&Space::TravelingPlayers),
        Some(&2)
    );
}

#[test]
fn collect_all_goods_on_space_merges_native_and_extra() {
    let mut game = two_player_game();
    game.public.accumulations.insert(Space::Forest, 3);
    place_good_on_space(
        &mut game.public,
        game.config.players,
        Space::Forest,
        Good::Stone,
        2,
        ItemSource::GeneralSupply,
    )
    .unwrap();

    let collected =
        collect_all_goods_on_space(&mut game.public, game.config.players, 0, Space::Forest)
            .unwrap();
    assert_eq!(collected.get(&Good::Wood), Some(&3));
    assert_eq!(collected.get(&Good::Stone), Some(&2));
    assert_eq!(game.public.players[0].supply.wood, 3);
    assert_eq!(game.public.players[0].supply.stone, 2);
    assert!(!game.public.accumulations.contains_key(&Space::Forest));
    assert!(!has_extra_goods(&game.public, Space::Forest));
}

#[test]
fn animal_place_and_direct_take_validate_species_and_bounds() {
    let mut game = two_player_game();
    game.public.animal_accumulations.remove(&Space::SheepMarket);

    assert!(place_animal_on_space(&mut game.public, Space::SheepMarket, Animal::Boar, 1).is_err());
    assert!(place_animal_on_space(&mut game.public, Space::Forest, Animal::Sheep, 1).is_err());

    place_animal_on_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 3).unwrap();
    assert_eq!(
        animal_on_space(&game.public, Space::SheepMarket, Animal::Sheep),
        3
    );

    assert!(
        take_animal_from_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 4).is_err()
    );
    let taken =
        take_animal_from_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 3).unwrap();
    assert_eq!(taken, 3);
    assert!(!game
        .public
        .animal_accumulations
        .contains_key(&Space::SheepMarket));
}

#[test]
fn stock_at_capacity_cannot_charge_for_leaving_or_returning_a_good() {
    for good in [Good::Wood, Good::Clay] {
        let mut g = two_player_game();
        g.public.players[0].supply.set(good, 1);
        if good == Good::Wood {
            g.public.accumulations.insert(Space::Forest, u32::MAX);
        } else {
            g.public
                .space_extra_goods
                .entry(Space::Forest)
                .or_default()
                .insert(good, u32::MAX);
        }
        let before = serde_json::to_vec(&g.public).unwrap();
        assert!(leave_good_on_space(&mut g.public, 2, 0, Space::Forest, good, 1).is_err());
        assert_eq!(serde_json::to_vec(&g.public).unwrap(), before);
    }
}

#[test]
fn later_full_stock_keeps_an_entire_return_bundle_unchanged() {
    let mut g = two_player_game();
    g.public.players[0].supply.wood = 1;
    g.public.players[0].supply.clay = 1;
    g.public
        .space_extra_goods
        .entry(Space::Forest)
        .or_default()
        .insert(Good::Clay, u32::MAX);
    let before = serde_json::to_vec(&g.public).unwrap();
    let payment = [(Good::Wood, 1), (Good::Clay, 1)].into_iter().collect();
    assert!(leave_bundle_on_space(&mut g.public, 2, 0, Space::Forest, &payment).is_err());
    assert_eq!(serde_json::to_vec(&g.public).unwrap(), before);
}

#[test]
fn full_supply_refuses_exact_and_up_to_direct_takes_without_draining_stock() {
    for exact in [false, true] {
        let mut g = two_player_game();
        g.public.players[0].supply.clay = u32::MAX;
        g.public
            .space_extra_goods
            .entry(Space::Forest)
            .or_default()
            .insert(Good::Clay, 1);
        let before = serde_json::to_vec(&g.public).unwrap();
        let take = if exact {
            take_good_from_space
        } else {
            take_up_to_good_from_space
        };
        assert!(take(&mut g.public, 2, 0, Space::Forest, Good::Clay, 1).is_err());
        assert_eq!(serde_json::to_vec(&g.public).unwrap(), before);
    }
}

#[test]
fn moving_heterogeneous_stock_to_a_full_destination_does_not_drain_source() {
    use agricola_re_ai::accum_hetero_ops::move_good_between_spaces;
    let mut g = two_player_game();
    for (space, count) in [(Space::Forest, 1), (Space::ReedBank, u32::MAX)] {
        g.public
            .space_extra_goods
            .entry(space)
            .or_default()
            .insert(Good::Clay, count);
    }
    let before = serde_json::to_vec(&g.public).unwrap();
    assert!(move_good_between_spaces(
        &mut g.public,
        2,
        Space::Forest,
        Space::ReedBank,
        Good::Clay,
        1,
    )
    .is_err());
    assert_eq!(serde_json::to_vec(&g.public).unwrap(), before);
}

#[test]
fn direct_take_can_fill_the_supply_to_its_exact_limit() {
    let mut g = two_player_game();
    g.public.players[0].supply.clay = u32::MAX - 1;
    g.public
        .space_extra_goods
        .entry(Space::Forest)
        .or_default()
        .insert(Good::Clay, 1);
    assert_eq!(
        take_up_to_good_from_space(&mut g.public, 2, 0, Space::Forest, Good::Clay, 2).unwrap(),
        1
    );
    assert_eq!(g.public.players[0].supply.clay, u32::MAX);
    assert!(!has_extra_goods(&g.public, Space::Forest));
}
