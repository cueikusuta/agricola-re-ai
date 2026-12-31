use super::*;
use crate::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
use crate::pending::{PendingKind, PendingResolution};

fn reserve(game: &mut Game, player: usize, payload: RoundSpacePayload, action: RoundSpaceAction) {
    game.public.players[player]
        .reserve_round_space_action(1, 2, "fixture", payload, action)
        .unwrap();
}

fn resolve(game: &mut Game, entry: usize, detail: Option<Detail>) -> Result<Transition> {
    game.resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })
}

#[test]
fn reserved_stables_are_not_available_for_normal_building() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    for round in [4, 7, 10] {
        player
            .reserve_round_space_delivery(1, round, "test", RoundSpacePayload::Stable)
            .unwrap();
    }
    assert_eq!(player.stables_committed(), 3);
    build_stable(&mut player, 1).unwrap();
    assert_eq!(player.stables_committed(), 4);
    let before = player.clone();
    assert!(build_stable(&mut player, 2).is_err());
    assert!(player
        .reserve_round_space_delivery(1, 11, "test", RoundSpacePayload::Stable)
        .is_err());
    assert_eq!(player, before);
}

#[test]
fn reserved_goods_leave_stock_and_invalid_reservations_are_atomic() {
    let mut player = Player::new(0, 3);
    let food = RoundSpacePayload::Good {
        good: Good::Food,
        amount: 2,
    };
    player
        .reserve_round_space_delivery(2, 4, "test", food)
        .unwrap();
    assert_eq!(player.supply.food, 1);
    let before = player.clone();
    assert!(player
        .reserve_round_space_delivery(2, 5, "test", food)
        .is_err());
    assert!(player
        .reserve_round_space_delivery(2, 2, "test", food)
        .is_err());
    assert_eq!(player, before);
    assert_eq!(player.round_space_deliveries[&4][0].payload, food);
}

#[test]
fn fixture_d091_paid_field_and_simultaneous_stable_resolve_in_chosen_order() {
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Stable,
        RoundSpaceAction::BuildStable,
    );
    reserve(
        &mut game,
        p,
        RoundSpacePayload::FieldTile,
        RoundSpaceAction::Plow { food_cost: 1 },
    );
    game.start_round().unwrap();
    assert!(
        matches!(&game.pending().unwrap().kind, PendingKind::RoundSpace { entries, .. } if entries.len() == 2)
    );
    let before = game.public.players[p].clone();
    assert!(resolve(&mut game, 1, Some(Detail::Plow { cell: 0 })).is_err());
    assert_eq!(game.public.players[p], before);
    let food = game.public.players[p].supply.food;
    assert!(matches!(
        resolve(&mut game, 1, Some(Detail::Plow { cell: 1 })).unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.players[p].supply.food, food - 1);
    assert_eq!(game.public.players[p].fields(), 1);
    assert!(matches!(
        resolve(
            &mut game,
            0,
            Some(Detail::Build {
                rooms: vec![],
                stables: vec![2]
            })
        )
        .unwrap(),
        Transition::Completed
    ));
    assert_eq!(game.public.players[p].occupied_stables(), 1);
    assert_eq!(game.public.players[p].stables_committed(), 1);
    assert!(game.pending().is_none());
}

#[test]
fn d069_purchase_pays_food_and_grants_the_reserved_vegetable_only_when_confirmed() {
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    game.public.players[p].supply.vegetable = 1;
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Good {
            good: Good::Vegetable,
            amount: 1,
        },
        RoundSpaceAction::BuyPayload { food_cost: 1 },
    );
    let food = game.public.players[p].supply.food;
    assert_eq!(game.public.players[p].supply.vegetable, 0);
    game.start_round().unwrap();
    assert!(matches!(
        resolve(&mut game, 0, Some(Detail::None)).unwrap(),
        Transition::Paused(_) | Transition::Completed
    ));
    assert_eq!(game.public.players[p].supply.food, food - 1);
    assert_eq!(game.public.players[p].supply.vegetable, 1);
}

#[test]
fn d069_declining_the_purchase_consumes_the_reservation_without_gaining() {
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    game.public.players[p].supply.vegetable = 1;
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Good {
            good: Good::Vegetable,
            amount: 1,
        },
        RoundSpaceAction::BuyPayload { food_cost: 1 },
    );
    let food = game.public.players[p].supply.food;
    game.start_round().unwrap();
    assert!(matches!(
        resolve(&mut game, 0, None).unwrap(),
        Transition::Paused(_) | Transition::Completed
    ));
    assert_eq!(game.public.players[p].supply.food, food);
    assert_eq!(game.public.players[p].supply.vegetable, 0);
}

#[test]
fn round_space_condition_is_checked_at_resolution_and_goods_return_on_decline() {
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Room,
        RoundSpaceAction::BuildRoom {
            required_house: Some(House::Stone),
        },
    );
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
        RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence],
        },
    );
    let after_reserving = game.public.players[p].supply.food;
    game.start_round().unwrap();
    assert!(resolve(
        &mut game,
        0,
        Some(Detail::Build {
            rooms: vec![1],
            stables: vec![]
        })
    )
    .is_err());
    assert!(matches!(
        resolve(&mut game, 0, None).unwrap(),
        Transition::Paused(_)
    ));
    assert!(matches!(
        resolve(&mut game, 0, None).unwrap(),
        Transition::Completed
    ));
    assert_eq!(game.public.players[p].rooms(), 2);
    assert_eq!(game.public.players[p].supply.food, after_reserving + 1);
}

#[test]
fn fixture_b014_stone_room_builds_without_materials_when_condition_holds() {
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    game.public.players[p].house = House::Stone;
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Room,
        RoundSpaceAction::BuildRoom {
            required_house: Some(House::Stone),
        },
    );
    game.start_round().unwrap();
    let stock = game.public.players[p].supply.clone();
    resolve(
        &mut game,
        0,
        Some(Detail::Build {
            rooms: vec![1],
            stables: vec![],
        }),
    )
    .unwrap();
    assert_eq!(game.public.players[p].rooms(), 3);
    assert_eq!(game.public.players[p].supply, stock);
}

#[test]
fn round_space_recovered_food_precedes_fence_or_sow_action() {
    for fence in [false, true] {
        let mut game = Game::new(Config::default());
        let p = game.public.start_player;
        game.public.players[p].supply.wood = 4;
        game.public.players[p].supply.grain = 1;
        plow(&mut game.public.players[p], 1).unwrap();
        reserve(
            &mut game,
            p,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
            RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence],
            },
        );
        let food = game.public.players[p].supply.food;
        game.start_round().unwrap();
        let detail = if fence {
            Detail::Fence {
                pastures: vec![vec![2]],
            }
        } else {
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            }
        };
        resolve(&mut game, 0, Some(detail)).unwrap();
        assert_eq!(game.public.players[p].supply.food, food + 1);
        if fence {
            assert_eq!(game.public.players[p].pastures.len(), 1);
        } else {
            assert!(matches!(
                game.public.players[p].farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ));
        }
        assert!(game.public.workers_placed.iter().all(|count| *count == 0));
    }
}

#[test]
fn round_space_players_resolve_in_start_player_order() {
    let mut game = Game::new(Config::default());
    let first = game.public.start_player;
    let second = (first + 1) % 2;
    reserve(
        &mut game,
        second,
        RoundSpacePayload::Marker,
        RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::FreeOccupation],
        },
    );
    reserve(
        &mut game,
        first,
        RoundSpacePayload::Marker,
        RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::FreeOccupation],
        },
    );
    game.start_round().unwrap();
    assert_eq!(game.pending().unwrap().player, first);
    assert!(matches!(
        resolve(&mut game, 0, None).unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.pending().unwrap().player, second);
    assert!(matches!(
        resolve(&mut game, 0, None).unwrap(),
        Transition::Completed
    ));
}

#[test]
fn round_space_sow_fires_sow_effect_but_not_worker_effect() {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
    let mut game = Game::new(Config::default());
    let p = game.public.start_player;
    let effect_card = CardDefinition {
        id: "sow-fixture".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![
            CardEffect::AfterSowGain {
                good: Good::Grain,
                amount: 1,
            },
            CardEffect::AfterSowGainPerDistinctCrop { amount: 1 },
            CardEffect::AfterWorkerGain {
                space: Space::GrainUtilization,
                good: Good::Wood,
                amount: 5,
            },
        ],
    };
    game.replace_card_set(CardSet::new(vec![effect_card]));
    game.public.players[p]
        .played_cards
        .push("sow-fixture".into());
    game.public.players[p].supply.grain = 0;
    plow(&mut game.public.players[p], 1).unwrap();
    reserve(
        &mut game,
        p,
        RoundSpacePayload::Marker,
        RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::Sow],
        },
    );
    game.start_round().unwrap();
    let food = game.public.players[p].supply.food;
    let wood = game.public.players[p].supply.wood;
    resolve(
        &mut game,
        0,
        Some(Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        }),
    )
    .unwrap();
    assert_eq!(game.public.players[p].supply.food, food + 1);
    assert_eq!(game.public.players[p].supply.grain, 0);
    assert_eq!(game.public.players[p].supply.wood, wood);
}
