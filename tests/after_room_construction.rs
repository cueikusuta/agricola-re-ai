//! Tests for `after_room_construction` cards (A014, A093, A111, A123, D015, E049).
//! Strict TDD: RED first (these reference variants not yet implemented), then GREEN.
//!
//! E052 (小部屋 / Cubbyhole) is intentionally NOT implemented here: its
//! `review.status` is `needs_resolution` because the feeding-phase gain is a
//! second, not-yet-specified trigger, so it stays behind the stop-gate rule
//! and is left for a follow-up Issue.

use agricola_re_ai::card_events::{dispatch_after_room_construction, dispatch_start_round};
use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Cell, Config, Game, Good, House, Player, Space, Tile, DEFAULT_EVENT_BUDGET, FARM_CELLS,
};
use agricola_re_ai::pending::PendingDecision;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// Card set for the 6 after_room_construction cards plus fillers so that
/// `CardSet::validate(2)` (7 occupations + 7 minor improvements per player)
/// passes.
fn after_room_card_set() -> CardSet {
    let minor = CardKind::MinorImprovement;
    let occ = CardKind::Occupation;
    let mut definitions: Vec<CardDefinition> = vec![
        // A014 大工の金槌 (Carpenter's Hammer): build >=2 rooms at once ->
        // rebate 2 reed + material (wood 2 / clay 3 / stone 4).
        CardDefinition {
            id: "A014".to_string(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            use_limit: None,
            effects: vec![
                CardEffect::AfterRoomConstructionDiscount {
                    good: Good::Reed,
                    amount: 2,
                    also_rebate: vec![],
                    extra_cost: vec![],
                    material: None,
                    min_rooms_built: 2,
                    per_room: false,
                },
                CardEffect::AfterRoomConstructionDiscount {
                    good: Good::Wood,
                    amount: 2,
                    also_rebate: vec![],
                    extra_cost: vec![],
                    material: Some(House::Wood),
                    min_rooms_built: 2,
                    per_room: false,
                },
                CardEffect::AfterRoomConstructionDiscount {
                    good: Good::Clay,
                    amount: 3,
                    also_rebate: vec![],
                    extra_cost: vec![],
                    material: Some(House::Clay),
                    min_rooms_built: 2,
                    per_room: false,
                },
                CardEffect::AfterRoomConstructionDiscount {
                    good: Good::Stone,
                    amount: 4,
                    also_rebate: vec![],
                    extra_cost: vec![],
                    material: Some(House::Stone),
                    min_rooms_built: 2,
                    per_room: false,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // A093 ベッド造り (Bed Maker): spend 1 wood + 1 grain, grant the
        // room-requiring Family Growth (bga_checked spec).
        CardDefinition {
            id: "A093".to_string(),
            kind: occ,
            cost: vec![],
            points: 0,
            use_limit: None,
            effects: vec![CardEffect::AfterRoomConstructionSpendAndGrant {
                spend: vec![(Good::Wood, 1), (Good::Grain, 1)],
                action: "family_growth".to_string(),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // A111 壁装飾人 (Wall Builder): place food markers on the next 4 rounds,
        // collect all markers due this round at round start.
        CardDefinition {
            id: "A111".to_string(),
            kind: occ,
            cost: vec![],
            points: 0,
            use_limit: None,
            effects: vec![
                CardEffect::AfterRoomConstructionMarkers {
                    good: Good::Food,
                    amount_per_round: 1,
                    rounds: 4,
                },
                CardEffect::CollectRoomMarkers { good: Good::Food },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // A123 梁打ち (Frame Builder): exchange 2 clay for 1 wood per room built.
        CardDefinition {
            id: "A123".to_string(),
            kind: occ,
            cost: vec![],
            points: 0,
            use_limit: None,
            effects: vec![CardEffect::AfterRoomConstructionExchange {
                give: Good::Clay,
                give_amount: 2,
                receive: Good::Wood,
                receive_amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D015 レンガの柱 (Clay Supports): per clay (brick) room built, pay
        // brick2 wood1 reed1 instead of brick5 reed2 — rebate 3 clay + 1 reed
        // and charge 1 extra wood, scaled per room (bga_checked spec).
        CardDefinition {
            id: "D015".to_string(),
            kind: minor,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            use_limit: None,
            effects: vec![CardEffect::AfterRoomConstructionDiscount {
                good: Good::Clay,
                amount: 3,
                also_rebate: vec![(Good::Reed, 1)],
                extra_cost: vec![(Good::Wood, 1)],
                material: Some(House::Clay),
                min_rooms_built: 1,
                per_room: true,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E049 両頭つるはし (Twibil): any player builds a wood room -> owner +1 food.
        CardDefinition {
            id: "E049".to_string(),
            kind: minor,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            use_limit: None,
            effects: vec![CardEffect::AfterRoomConstructionGain {
                good: Good::Food,
                amount: 1,
                room_material: Some(House::Wood),
                min_rooms_built: 1,
                any_player: true,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
    ];
    let mut minor_count = definitions.iter().filter(|c| c.kind == minor).count();
    let mut occ_count = definitions.iter().filter(|c| c.kind == occ).count();
    let target = 14; // 7 per kind * 2 players
    let mut index = 0;
    while minor_count < target {
        definitions.push(filler_card(minor, index));
        minor_count += 1;
        index += 1;
    }
    index = 0;
    while occ_count < target {
        definitions.push(filler_card(occ, index));
        occ_count += 1;
        index += 1;
    }
    CardSet { definitions }
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        id: format!("FILLER_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        use_limit: None,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn game_with_cards(seed: u64) -> Game {
    let card_set = after_room_card_set();
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .unwrap()
}

fn put_in_play(game: &mut Game, player: usize, card_id: &str) {
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
}

/// Build `count` rooms in a single FarmExpansion action (cell 1 is adjacent to
/// the starting room at cell 0; subsequent cells chain off the previous room).
fn build_rooms(game: &mut Game, _player: usize, cells: Vec<usize>) {
    let action = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: cells,
            stables: vec![],
        },
    };
    game.apply(action).unwrap();
}

/// Fresh 2-player state. `previous`/`current` differ only in room count so the
/// dispatcher can compute `rooms_built = current.rooms() - previous.rooms()`.
fn player_state(house: House, rooms: usize, supply_wood: u32, supply_clay: u32) -> Player {
    let mut p = Player::new(0, 0);
    p.house = house;
    p.supply.wood = supply_wood;
    p.supply.clay = supply_clay;
    p.supply.reed = 50;
    p.supply.stone = 50;
    p.supply.grain = 50;
    p.supply.food = 0;
    for cell in &mut p.farm {
        *cell = Cell::default(); // Player::new は cell 0 と 5 に部屋を配置するので、まずクリア
    }
    for cell in p.farm.iter_mut().take(rooms.min(FARM_CELLS)) {
        *cell = Cell {
            tile: Tile::Room,
            ..Cell::default()
        };
    }
    p
}

/// Run `dispatch_after_room_construction` where `builder` goes from
/// `previous_rooms` to `current_rooms` rooms of `house` material.
#[allow(clippy::too_many_arguments)] // threads the same storages as the engine hook
fn dispatch_room_build(
    card_set: &agricola_re_ai::cards::CardSet,
    builder: usize,
    _previous_rooms: usize,
    current_rooms: usize,
    house: House,
    players: &mut [Player],
    supply_wood: u32,
    supply_clay: u32,
) {
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut improvement_market: Vec<agricola_re_ai::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let round = 1;
    let used_spaces: BTreeSet<Space> = BTreeSet::new();
    let mut event_budget = DEFAULT_EVENT_BUDGET;
    let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
    let mut card_uses_game: BTreeMap<String, u32> = BTreeMap::new();
    let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;

    let previous = players[builder].clone();
    // Rebuild rooms on the existing player so played_cards / supply are kept;
    // only the room count and house change.
    let p = &mut players[builder];
    p.house = house;
    p.supply.wood = supply_wood;
    p.supply.clay = supply_clay;
    p.supply.reed = 50;
    p.supply.stone = 50;
    p.supply.grain = 50;
    p.supply.food = 0;
    for cell in &mut p.farm {
        if matches!(cell.tile, Tile::Room) {
            cell.tile = Tile::Empty;
        }
    }
    for cell in p.farm.iter_mut().take(current_rooms.min(FARM_CELLS)) {
        *cell = Cell {
            tile: Tile::Room,
            ..Cell::default()
        };
    }

    let _ = dispatch_after_room_construction(
        card_set,
        builder,
        &previous,
        &mut cards,
        players,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
    );
}

// ========================================================================
// RED: engine integration tests (game.apply drives the post-work hook)
// ========================================================================

#[test]
fn e049_owner_builds_wood_room_grants_food() {
    let mut game = game_with_cards(1);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "E049");
    game.public.players[player].supply.wood = 10;
    game.public.players[player].supply.reed = 10;
    let before = game.public.players[player].supply.food;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.food,
        before + 1,
        "E049 owner building a wood room gains 1 food"
    );
}

#[test]
fn e049_opponent_builds_wood_room_grants_owner_food() {
    let card_set = after_room_card_set();
    let mut players = vec![
        player_state(House::Wood, 1, 10, 0),
        player_state(House::Wood, 1, 0, 0),
    ];
    players[0].supply.reed = 10;
    players[1].played_cards.push("E049".to_string());
    dispatch_room_build(&card_set, 0, 1, 2, House::Wood, &mut players, 10, 0);
    assert_eq!(
        players[1].supply.food, 1,
        "E049 any_player: owner gains food when opponent builds wood room"
    );
    assert_eq!(
        players[0].supply.food, 0,
        "builder without E049 gains nothing"
    );
}

#[test]
fn e049_clay_room_does_not_trigger() {
    let mut game = game_with_cards(3);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "E049");
    game.public.players[player].house = House::Clay;
    game.public.players[player].supply.clay = 10;
    game.public.players[player].supply.reed = 10;
    let before = game.public.players[player].supply.food;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.food, before,
        "E049 requires a wood room; clay room does not trigger"
    );
}

#[test]
fn e049_no_room_built_does_not_trigger() {
    let mut game = game_with_cards(4);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "E049");
    // FarmExpansion with no rooms: rooms_built == 0 -> early return
    let action = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![],
        },
    };
    assert!(game.apply(action).is_err(), "build needs at least one item");
    let before = game.public.players[player].supply.food;
    // Sanity: no rooms were built, so no food.
    assert_eq!(game.public.players[player].supply.food, before);
}

#[test]
fn a014_wood_two_rooms_rebate() {
    let mut game = game_with_cards(5);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A014");
    game.public.players[player].supply.wood = 40;
    game.public.players[player].supply.reed = 20;
    let before_wood = game.public.players[player].supply.wood;
    let before_reed = game.public.players[player].supply.reed;
    // 2 rooms at once: 2*wood5 + 2*reed2 paid, rebate 2 reed + 2 wood
    build_rooms(&mut game, player, vec![1, 2]);
    assert_eq!(
        game.public.players[player].supply.wood,
        before_wood - 10 + 2,
        "A014 wood house: 2 wood rebate"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 4 + 2,
        "A014: 2 reed rebate"
    );
}

#[test]
fn a014_stone_two_rooms_rebate() {
    let mut game = game_with_cards(6);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A014");
    game.public.players[player].house = House::Stone;
    game.public.players[player].supply.stone = 40;
    game.public.players[player].supply.reed = 20;
    let before_stone = game.public.players[player].supply.stone;
    let before_reed = game.public.players[player].supply.reed;
    // 2 rooms at once: 2*stone5 paid, rebate 2 reed + 4 stone (bga_checked).
    build_rooms(&mut game, player, vec![1, 2]);
    assert_eq!(
        game.public.players[player].supply.stone,
        before_stone - 10 + 4,
        "A014 stone house: 4 stone rebate"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 4 + 2,
        "A014: 2 reed rebate"
    );
}

#[test]
fn a014_clay_two_rooms_rebate() {
    let mut game = game_with_cards(15);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A014");
    game.public.players[player].house = House::Clay;
    game.public.players[player].supply.clay = 40;
    game.public.players[player].supply.reed = 20;
    let before_clay = game.public.players[player].supply.clay;
    let before_reed = game.public.players[player].supply.reed;
    build_rooms(&mut game, player, vec![1, 2]);
    assert_eq!(
        game.public.players[player].supply.clay,
        before_clay - 10 + 3,
        "A014 clay house: 3 clay rebate"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 4 + 2,
        "A014: 2 reed rebate"
    );
}

#[test]
fn a014_one_room_no_rebate() {
    let mut game = game_with_cards(7);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A014");
    game.public.players[player].supply.wood = 40;
    game.public.players[player].supply.reed = 20;
    let before_reed = game.public.players[player].supply.reed;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 2,
        "A014: single room -> 葦コスト2のみ、還元なし"
    );
}

#[test]
fn d015_clay_room_cost_replacement() {
    let mut game = game_with_cards(8);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "D015");
    game.public.players[player].house = House::Clay;
    game.public.players[player].supply.clay = 20;
    game.public.players[player].supply.reed = 20;
    game.public.players[player].supply.wood = 5;
    let before_clay = game.public.players[player].supply.clay;
    let before_reed = game.public.players[player].supply.reed;
    let before_wood = game.public.players[player].supply.wood;
    build_rooms(&mut game, player, vec![1]);
    // Standard clay-room cost is 5 clay + 2 reed; D015 replaces it with
    // brick2 wood1 reed1: rebate 3 clay + 1 reed and charge 1 extra wood.
    assert_eq!(
        game.public.players[player].supply.clay,
        before_clay - 5 + 3,
        "D015 clay room: 3 clay rebate"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 2 + 1,
        "D015 clay room: 1 reed rebate"
    );
    assert_eq!(
        game.public.players[player].supply.wood,
        before_wood - 1,
        "D015 clay room: 1 extra wood charged"
    );
}

#[test]
fn d015_two_rooms_rebate_scales_per_room() {
    let mut game = game_with_cards(16);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "D015");
    game.public.players[player].house = House::Clay;
    game.public.players[player].supply.clay = 40;
    game.public.players[player].supply.reed = 20;
    game.public.players[player].supply.wood = 5;
    let before_clay = game.public.players[player].supply.clay;
    let before_reed = game.public.players[player].supply.reed;
    let before_wood = game.public.players[player].supply.wood;
    build_rooms(&mut game, player, vec![1, 2]);
    assert_eq!(
        game.public.players[player].supply.clay,
        before_clay - 10 + 6,
        "D015: per-room clay rebate scales with rooms built"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 4 + 2,
        "D015: per-room reed rebate scales with rooms built"
    );
    assert_eq!(
        game.public.players[player].supply.wood,
        before_wood - 2,
        "D015: per-room extra wood scales with rooms built"
    );
}

#[test]
fn d015_extra_wood_unaffordable_keeps_standard_cost() {
    let mut game = game_with_cards(17);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "D015");
    game.public.players[player].house = House::Clay;
    game.public.players[player].supply.clay = 20;
    game.public.players[player].supply.reed = 20;
    game.public.players[player].supply.wood = 0;
    let before_clay = game.public.players[player].supply.clay;
    let before_reed = game.public.players[player].supply.reed;
    build_rooms(&mut game, player, vec![1]);
    // The discount is applied atomically: without the extra wood the
    // standard brick5 reed2 cost stands unchanged.
    assert_eq!(
        game.public.players[player].supply.clay,
        before_clay - 5,
        "D015: atomic skip keeps the standard clay cost"
    );
    assert_eq!(
        game.public.players[player].supply.reed,
        before_reed - 2,
        "D015: atomic skip keeps the standard reed cost"
    );
}

#[test]
fn d015_wood_room_no_clay_rebate() {
    let mut game = game_with_cards(9);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "D015");
    game.public.players[player].supply.wood = 20;
    game.public.players[player].supply.clay = 20;
    game.public.players[player].supply.reed = 20;
    let before_clay = game.public.players[player].supply.clay;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.clay, before_clay,
        "D015: wood room -> 粘土コストはかからず、粘土還元もなし"
    );
}

#[test]
fn a123_exchange_clay_for_wood() {
    let mut game = game_with_cards(10);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A123");
    game.public.players[player].supply.wood = 10;
    game.public.players[player].supply.clay = 2;
    game.public.players[player].supply.reed = 2;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.clay, 0,
        "A123: 2 clay paid"
    );
    assert_eq!(
        game.public.players[player].supply.wood,
        10 - 5 + 1,
        "A123: wood room cost 5, then +1 wood from exchange"
    );
}

#[test]
fn a123_not_enough_clay_no_exchange() {
    let mut game = game_with_cards(11);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A123");
    game.public.players[player].supply.wood = 10;
    game.public.players[player].supply.clay = 1;
    game.public.players[player].supply.reed = 2;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].supply.clay, 1,
        "A123: not enough clay -> no exchange"
    );
    assert_eq!(
        game.public.players[player].supply.wood,
        10 - 5,
        "A123: wood room cost only"
    );
}

#[test]
fn a093_spend_wood_and_grain_grants_family_growth() {
    let mut game = game_with_cards(12);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A093");
    game.public.players[player].supply.wood = 6;
    game.public.players[player].supply.grain = 1;
    game.public.players[player].supply.reed = 2;
    let family_before = game.public.players[player].family;
    let newborns_before = game.public.players[player].newborns;
    build_rooms(&mut game, player, vec![1]);
    // wood room cost 5, then spend 1 wood + 1 grain
    assert_eq!(
        game.public.players[player].supply.wood, 0,
        "A093: 5 wood for room + 1 wood spent"
    );
    assert_eq!(
        game.public.players[player].supply.grain, 0,
        "A093: 1 grain spent"
    );
    assert_eq!(
        game.public.players[player].family,
        family_before + 1,
        "A093: Family Growth granted after the build"
    );
    assert_eq!(
        game.public.players[player].newborns,
        newborns_before + 1,
        "A093: newborn recorded like the engine's grow"
    );
}

#[test]
fn a093_not_affordable_nothing_spent_or_granted() {
    let mut game = game_with_cards(13);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A093");
    game.public.players[player].supply.wood = 5;
    game.public.players[player].supply.grain = 1;
    game.public.players[player].supply.reed = 2;
    let family_before = game.public.players[player].family;
    build_rooms(&mut game, player, vec![1]);
    // wood room cost 5 -> wood 0; spend needs 1 wood (have 0) -> nothing spent
    assert_eq!(game.public.players[player].supply.wood, 0);
    assert_eq!(
        game.public.players[player].supply.grain, 1,
        "A093: grain not spent when wood unaffordable"
    );
    assert_eq!(
        game.public.players[player].family, family_before,
        "A093: no Family Growth when the spend is unaffordable"
    );
}

#[test]
fn a093_family_at_max_no_grant_no_spend() {
    let mut game = game_with_cards(18);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A093");
    game.public.players[player].family = 5;
    game.public.players[player].supply.wood = 6;
    game.public.players[player].supply.grain = 1;
    game.public.players[player].supply.reed = 2;
    build_rooms(&mut game, player, vec![1]);
    assert_eq!(
        game.public.players[player].family, 5,
        "A093: family stays at the maximum of 5"
    );
    assert_eq!(
        game.public.players[player].supply.grain, 1,
        "A093: no spend when growth is not permitted"
    );
    assert_eq!(
        game.public.players[player].supply.wood, 1,
        "A093: only the room cost was paid"
    );
}

#[test]
fn a111_place_markers_next_4_rounds() {
    let mut game = game_with_cards(14);
    let player = game.public.active_player;
    put_in_play(&mut game, player, "A111");
    game.public.round = 3;
    game.public.players[player].supply.wood = 10;
    game.public.players[player].supply.reed = 2;
    build_rooms(&mut game, player, vec![1]);
    let markers = &game.public.players[player].room_markers;
    assert_eq!(markers.get(&4), Some(&1), "A111: marker on round 4");
    assert_eq!(markers.get(&5), Some(&1), "A111: marker on round 5");
    assert_eq!(markers.get(&6), Some(&1), "A111: marker on round 6");
    assert_eq!(markers.get(&7), Some(&1), "A111: marker on round 7");
    assert_eq!(markers.len(), 4, "A111: exactly 4 round markers");
}

#[test]
fn a111_collect_markers_at_round_start() {
    let card_set = after_room_card_set();
    let mut players = vec![
        player_state(House::Wood, 1, 0, 0),
        player_state(House::Wood, 1, 0, 0),
    ];
    players[0].played_cards.push("A111".to_string());
    players[1].played_cards.push("A111".to_string());
    players[0].room_markers.insert(4, 1);
    players[1].room_markers.insert(4, 1);

    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut improvement_market: Vec<agricola_re_ai::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let round = 4;
    let used_spaces: BTreeSet<Space> = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut event_budget = DEFAULT_EVENT_BUDGET;
    let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
    let mut card_uses_game: BTreeMap<String, u32> = BTreeMap::new();
    let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let revealed_round_cards: Vec<agricola_re_ai::model::RoundCard> = vec![];

    let before0 = players[0].supply.food;
    let before1 = players[1].supply.food;
    dispatch_start_round(
        &card_set,
        &mut players,
        &mut cards,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &revealed_round_cards,
    )
    .unwrap();
    assert_eq!(
        players[0].supply.food,
        before0 + 1,
        "A111: collect marker due round 4"
    );
    assert_eq!(
        players[1].supply.food,
        before1 + 1,
        "A111: each owner collects own markers"
    );
    assert_eq!(
        players[0].room_markers.get(&4),
        None,
        "A111: marker consumed"
    );
}

// ========================================================================
// RED: direct dispatcher tests (full control of rooms_built / room_material)
// ========================================================================

#[test]
fn e049_direct_two_rooms_still_one_food_per_event() {
    let card_set = after_room_card_set();
    let mut players = vec![
        player_state(House::Wood, 1, 0, 0),
        player_state(House::Wood, 1, 0, 0),
    ];
    players[0].played_cards.push("E049".to_string());
    // builder (player 0) goes 1 -> 3 rooms (2 built at once); owner is player 0
    dispatch_room_build(&card_set, 0, 1, 3, House::Wood, &mut players, 0, 0);
    assert_eq!(
        players[0].supply.food, 1,
        "E049: one food per room-construction event, not per room"
    );
}

#[test]
fn a014_direct_requires_two_rooms() {
    let card_set = after_room_card_set();
    // 1 room built -> min_rooms_built 2 not met -> no rebate
    let mut players = vec![
        player_state(House::Wood, 1, 10, 0),
        player_state(House::Wood, 1, 0, 0),
    ];
    players[0].played_cards.push("A014".to_string());
    dispatch_room_build(&card_set, 0, 1, 2, House::Wood, &mut players, 10, 0);
    assert_eq!(players[0].supply.reed, 50, "A014: 1 room -> no reed rebate");
    assert_eq!(players[0].supply.wood, 10, "A014: 1 room -> no wood rebate");

    // 2 rooms built -> rebate
    let mut players2 = vec![
        player_state(House::Wood, 1, 10, 0),
        player_state(House::Wood, 1, 0, 0),
    ];
    players2[0].played_cards.push("A014".to_string());
    dispatch_room_build(&card_set, 0, 1, 3, House::Wood, &mut players2, 10, 0);
    assert_eq!(
        players2[0].supply.reed, 52,
        "A014: 2 rooms -> 2 reed rebate"
    );
    assert_eq!(
        players2[0].supply.wood, 12,
        "A014: 2 rooms -> 2 wood rebate"
    );
}

#[test]
fn registry_contains_all_six_cards() {
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    for id in ["A014", "A093", "A111", "A123", "D015", "E049"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must have a CardId"));
        let card = registry
            .get(card_id)
            .unwrap_or_else(|| panic!("{id} must be retrievable"));
        assert_eq!(card.external_id, id);
    }
}
