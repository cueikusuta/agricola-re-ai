//! Issue #2165 vocabulary scenarios: other-player stone-house renovation
//! and stone-room construction rewards.
//!
//! The printed reading pinned here is the one recorded for D163
//! 旅する壁職人 in `data/bga-card-specs/D163.json` and
//! `docs/rule-decisions.md` (2026-12-14 D162-D166 batch, plan A): another
//! player renovating TO the stone house (a direct wood -> stone
//! renovation included) fires once per renovation, and building stone
//! rooms fires once per room (Revised edition wording "builds a stone
//! room"). The vocabulary itself is generic — `house`/`good`/`amount` are
//! parameters — so the scenarios use synthetic watcher cards instead of
//! the D163 definition, which is outside this change's scope.
//!
//! Coverage: the clay-construction dispatcher scan, the real engine
//! Renovate and Build Rooms actions, and the pending granted Build Rooms
//! path (A149's extra action) that bypasses the clay-construction scan.

use std::collections::{BTreeMap, BTreeSet};

use crate::cards::{
    verified_band_a_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, House, Player, RoundCard, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};
use crate::policy::{DetailPolicy, SimpleDetails};

const WATCHER: &str = "X2165";
const CLAY_WATCHER: &str = "X2165B";

/// Stone watcher with the D163 printed shape (1 stone per stone
/// renovation, 1 stone per stone room) under a synthetic id.
fn watcher_card() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: WATCHER.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterOtherPlayerRenovationToHouseGain {
                house: House::Stone,
                good: Good::Stone,
                amount: 1,
            },
            CardEffect::AfterOtherPlayerRoomBuildGain {
                house: House::Stone,
                good: Good::Stone,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Clay watcher proving the vocabulary is parameterized (reed rewards per
/// clay renovation / clay room), not stone- or D163-specific.
fn clay_watcher_card() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CLAY_WATCHER.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterOtherPlayerRenovationToHouseGain {
                house: House::Clay,
                good: Good::Reed,
                amount: 2,
            },
            CardEffect::AfterOtherPlayerRoomBuildGain {
                house: House::Clay,
                good: Good::Reed,
                amount: 3,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn watcher_set() -> CardSet {
    CardSet {
        definitions: vec![watcher_card(), clay_watcher_card()],
    }
}

/// Run the clay-construction dispatch for `actor` with `owner` (seat 0)
/// holding the watcher cards, mirroring the scan the engine and the
/// paused-chain resume both reach.
fn run_clay_construction(
    set: &CardSet,
    actor: usize,
    previous_actor: &Player,
    after_actor: Player,
    owner_cards: &[&str],
) -> Vec<Player> {
    let mut owner = Player::new(0, 0);
    owner.played_cards = owner_cards.iter().map(|id| id.to_string()).collect();
    let mut players = vec![owner, Player::new(1, 0), Player::new(2, 0)];
    players[actor] = after_actor;
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    crate::card_events::dispatch_after_clay_construction(
        set,
        actor,
        previous_actor,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
    )
    .unwrap();
    players
}

fn roomed(player: &mut Player, cells: &[usize]) {
    for &cell in cells {
        player.farm[cell].tile = Tile::Room;
    }
}

#[test]
fn other_player_stone_renovation_fires_once_including_direct_wood_to_stone() {
    let set = watcher_set();

    // Clay -> stone: one firing, 1 stone.
    let mut prev = Player::new(1, 0);
    prev.house = House::Clay;
    let mut after = prev.clone();
    after.house = House::Stone;
    let players = run_clay_construction(&set, 1, &prev, after, &[WATCHER]);
    assert_eq!(
        players[0].supply.stone, 1,
        "clay->stone renovation pays once"
    );

    // Wood -> stone directly: still one firing (the gate is the
    // post-action house).
    let prev = Player::new(1, 0);
    let mut after = prev.clone();
    after.house = House::Stone;
    let players = run_clay_construction(&set, 1, &prev, after, &[WATCHER]);
    assert_eq!(players[0].supply.stone, 1, "direct wood->stone pays once");

    // Wood -> clay: a stone watcher never fires.
    let prev = Player::new(1, 0);
    let mut after = prev.clone();
    after.house = House::Clay;
    let players = run_clay_construction(&set, 1, &prev, after, &[WATCHER]);
    assert_eq!(
        players[0].supply.stone, 0,
        "clay renovation does not pay a stone watcher"
    );

    // The owner's own clay -> stone renovation never fires.
    let mut prev_owner = Player::new(0, 0);
    prev_owner.house = House::Clay;
    prev_owner.played_cards = vec![WATCHER.to_owned()];
    let mut after_owner = prev_owner.clone();
    after_owner.house = House::Stone;
    let mut players = vec![after_owner, Player::new(1, 0)];
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    crate::card_events::dispatch_after_clay_construction(
        &set,
        0,
        &prev_owner,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        &BTreeSet::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        players[0].supply.stone, 0,
        "own renovation never pays the owner"
    );
}

#[test]
fn other_player_stone_room_builds_pay_per_room() {
    let set = watcher_set();
    let mut prev = Player::new(1, 0);
    prev.house = House::Stone;

    // One stone room in a stone house: 1 stone.
    let mut after_one = prev.clone();
    roomed(&mut after_one, &[1]);
    let players = run_clay_construction(&set, 1, &prev, after_one, &[WATCHER]);
    assert_eq!(players[0].supply.stone, 1, "one stone room pays 1");

    // Two stone rooms in one action: 2 stone (per-room unit, plan A).
    let mut after_two = prev.clone();
    roomed(&mut after_two, &[1, 2]);
    let players = run_clay_construction(&set, 1, &prev, after_two, &[WATCHER]);
    assert_eq!(players[0].supply.stone, 2, "two stone rooms pay per room");

    // A clay room built by another player never pays a stone watcher.
    let mut prev_clay = Player::new(1, 0);
    prev_clay.house = House::Clay;
    let mut after_clay = prev_clay.clone();
    roomed(&mut after_clay, &[1]);
    let players = run_clay_construction(&set, 1, &prev_clay, after_clay, &[WATCHER]);
    assert_eq!(
        players[0].supply.stone, 0,
        "clay room does not pay a stone watcher"
    );

    // Same-action clay -> stone renovation plus a room delta: the
    // renovation fires once and the room half is gated out (rooms are
    // only attributed when both snapshots live in the watched house).
    let mut after_renovated_room = prev_clay.clone();
    after_renovated_room.house = House::Stone;
    roomed(&mut after_renovated_room, &[1]);
    let players = run_clay_construction(&set, 1, &prev_clay, after_renovated_room, &[WATCHER]);
    assert_eq!(
        players[0].supply.stone, 1,
        "same-action renovation pays once, never double-counts the rooms"
    );
}

#[test]
fn vocabulary_is_parameterized_by_house_good_and_amount() {
    let set = watcher_set();

    // Wood -> clay pays the clay watcher's printed 2 reed once.
    let prev = Player::new(1, 0);
    let mut after = prev.clone();
    after.house = House::Clay;
    let players = run_clay_construction(&set, 1, &prev, after, &[CLAY_WATCHER]);
    assert_eq!(
        players[0].supply.reed, 2,
        "clay renovation pays the clay watcher"
    );

    // Two clay rooms in a clay house pay 3 reed per room.
    let mut prev_clay = Player::new(1, 0);
    prev_clay.house = House::Clay;
    let mut after_two = prev_clay.clone();
    roomed(&mut after_two, &[1, 2]);
    let players = run_clay_construction(&set, 1, &prev_clay, after_two, &[CLAY_WATCHER]);
    assert_eq!(
        players[0].supply.reed, 6,
        "clay rooms pay per room at the printed amount"
    );
}

#[test]
fn pending_room_build_helper_awards_other_seats_per_room() {
    let set = watcher_set();
    let mut previous = Player::new(1, 0);
    previous.house = House::Stone;
    let mut actor_after = previous.clone();
    roomed(&mut actor_after, &[1, 2]);
    let mut owner = Player::new(0, 0);
    owner.played_cards = vec![WATCHER.to_owned()];
    let mut players = vec![owner, actor_after];
    let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    crate::card_events::dispatch_other_player_room_build_gains(
        &set,
        1,
        &previous,
        &mut players,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
    )
    .unwrap();
    assert_eq!(
        players[0].supply.stone, 2,
        "pending Build Rooms pays the other seat per room"
    );
    assert_eq!(
        players[1].supply.stone, 0,
        "the acting seat never pays itself"
    );
}

// ----- real-engine scenarios -------------------------------------------------

fn two_player_game() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified 2-player set");
    set.definitions.push(watcher_card());
    set.validate(2).expect("watcher set validates at 2 players");

    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 14 && minors.len() >= 14);
    let mut seat0_occ = vec![WATCHER.to_owned()];
    for id in &occupations {
        if seat0_occ.len() >= 7 {
            break;
        }
        if !seat0_occ.contains(id) {
            seat0_occ.push(id.clone());
        }
    }
    let seat1_occ: Vec<String> = occupations
        .iter()
        .filter(|id| !seat0_occ.contains(id))
        .take(7)
        .cloned()
        .collect();
    let mut hand0 = seat0_occ;
    hand0.extend(minors.iter().take(7).cloned());
    let mut hand1 = seat1_occ;
    hand1.extend(minors.iter().skip(7).take(7).cloned());
    assert_eq!(hand0.len(), 14);
    assert_eq!(hand1.len(), 14);

    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2165,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
        0,
    )
    .expect("two-player watcher game");
    // Owner (seat 0) holds the watcher in play by zone move, like the
    // scenario fixtures that seed played cards directly.
    game.cards.hands[0].retain(|id| id != WATCHER);
    game.public.players[0].played_cards.push(WATCHER.to_owned());
    // Reveal House Redevelopment in round 1 slot 0 (deck swap, as in the
    // renovation follow-up fixtures).
    if game.public.revealed[0] != RoundCard::HouseRedevelopment {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == RoundCard::HouseRedevelopment)
            .expect("House Redevelopment in the round deck");
        let original = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::HouseRedevelopment;
        game.hidden_round_deck[index] = original;
    }
    game
}

fn renovate(game: &mut Game, actor: usize) {
    game.public.active_player = actor;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovation is legal");
}

#[test]
fn engine_renovations_pay_the_other_seat_watcher() {
    // Other player clay -> stone.
    let mut game = two_player_game();
    {
        let actor = &mut game.public.players[1];
        actor.house = House::Clay;
        actor.supply.stone = 2;
        actor.supply.reed = 1;
    }
    renovate(&mut game, 1);
    assert_eq!(game.public.players[1].house, House::Stone);
    assert_eq!(
        game.public.players[0].supply.stone, 1,
        "clay->stone pays the watcher once"
    );
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");

    // Other player wood -> stone directly. The engine only targets stone
    // from a wooden house when a played card grants the direct first
    // renovation (`first_renovation_stone`); seed that grant directly.
    let mut game = two_player_game();
    {
        let actor = &mut game.public.players[1];
        assert_eq!(actor.house, House::Wood);
        actor.first_renovation_stone = Some(crate::model::FirstRenovationStoneDiscount {
            min_wooden_rooms: 0,
            discount: 0,
            direct_to_stone: true,
        });
        actor.supply.stone = 2;
        actor.supply.reed = 1;
    }
    renovate(&mut game, 1);
    assert_eq!(game.public.players[1].house, House::Stone);
    assert_eq!(
        game.public.players[0].supply.stone, 1,
        "direct wood->stone pays the watcher once"
    );
    game.validate().expect("state stays valid");

    // Other player wood -> clay: no firing for a stone watcher.
    let mut game = two_player_game();
    {
        let actor = &mut game.public.players[1];
        actor.supply.clay = 2;
        actor.supply.reed = 1;
    }
    renovate(&mut game, 1);
    assert_eq!(game.public.players[1].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.stone, 0,
        "clay renovation does not pay"
    );
    game.validate().expect("state stays valid");

    // The owner's own clay -> stone renovation: pays 2 stone, gains none back.
    let mut game = two_player_game();
    {
        let owner = &mut game.public.players[0];
        owner.house = House::Clay;
        owner.supply.stone = 2;
        owner.supply.reed = 1;
    }
    renovate(&mut game, 0);
    assert_eq!(game.public.players[0].house, House::Stone);
    assert_eq!(
        game.public.players[0].supply.stone, 0,
        "own renovation never self-pays"
    );
    game.validate().expect("state stays valid");
}

#[test]
fn engine_stone_room_builds_pay_the_other_seat_per_room() {
    let mut game = two_player_game();
    {
        let actor = &mut game.public.players[1];
        actor.house = House::Stone;
        // Printed stone-room cost in the engine's house-cost table.
        actor.room_material_cost = Some(2);
        actor.supply.stone = 4;
        // The engine charges 2 reed per room built.
        actor.supply.reed = 4;
    }
    let rooms_before = game.public.players[1].rooms();
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 2],
            stables: vec![],
        },
    })
    .expect("two stone rooms are legal");
    assert_eq!(game.public.players[1].rooms(), rooms_before + 2);
    assert_eq!(game.public.players[1].house, House::Stone);
    assert_eq!(
        game.public.players[0].supply.stone, 2,
        "two stone rooms pay the watcher per room"
    );
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");
}

// ----- pending granted Build Rooms (A149) ------------------------------------

fn filler_card(kind: CardKind, prefix: &str, index: usize) -> CardDefinition {
    CardDefinition {
        id: format!("{prefix}_{index}"),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn advance_to_seat(game: &mut Game, seat: usize) {
    for _ in 0..128 {
        if game.public.active_player == seat {
            return;
        }
        let actor = game.public.active_player;
        let space = game
            .legal_spaces()
            .into_iter()
            .find(|space| {
                !matches!(
                    *space,
                    Space::Forest | Space::ReedBank | Space::TravelingPlayers
                )
            })
            .expect("a non-resource filler action remains available");
        let detail = SimpleDetails
            .produce(&game.observation(actor).unwrap(), space)
            .expect("valid filler-action detail")
            .detail;
        game.apply(Action { space, detail })
            .expect("filler action advances the turn");
    }
    panic!("seat {seat} did not become active within the bounded fixture");
}

#[test]
fn pending_a149_stone_room_builds_pay_the_other_seat_watcher() {
    let a149 = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A149")
        .expect("A149 definition");
    let mut definitions = vec![a149, watcher_card()];
    for index in 0..26 {
        definitions.push(filler_card(CardKind::Occupation, "X2165_OCC", index));
    }
    for index in 0..28 {
        definitions.push(filler_card(
            CardKind::MinorImprovement,
            "X2165_MINOR",
            index,
        ));
    }
    let set = CardSet { definitions };
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(occupations.len(), 28);
    assert_eq!(minors.len(), 28);
    // Seat 0 holds A149, seat 1 holds the watcher; the rest are fillers.
    let mut seat0_occ = vec!["A149".to_owned()];
    let mut seat1_occ = vec![WATCHER.to_owned()];
    for id in &occupations {
        if id == "A149" || id == WATCHER {
            continue;
        }
        if seat0_occ.len() < 7 {
            seat0_occ.push(id.clone());
        } else if seat1_occ.len() < 7 {
            seat1_occ.push(id.clone());
        }
    }
    let rest: Vec<String> = occupations
        .iter()
        .filter(|id| !seat0_occ.contains(id) && !seat1_occ.contains(id))
        .cloned()
        .collect();
    assert_eq!(rest.len(), 14);
    let hand = |occ: Vec<String>, minor_chunk: &[String]| {
        let mut hand = occ;
        hand.extend(minor_chunk.iter().cloned());
        hand
    };
    let hands = vec![
        hand(seat0_occ, &minors[0..7]),
        hand(seat1_occ, &minors[7..14]),
        hand(rest[0..7].to_vec(), &minors[14..21]),
        hand(rest[7..14].to_vec(), &minors[21..28]),
    ];
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 21650,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("valid four-player pending Build Rooms deck");
    // Seat 1 (the watcher owner) holds the synthetic card in play.
    game.cards.hands[1].retain(|id| id != WATCHER);
    game.public.players[1].played_cards.push(WATCHER.to_owned());

    // Seat 0 plays A149 (free at Lessons) and waits for its next turn.
    assert_eq!(game.public.active_player, 0);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A149".to_owned(),
        },
    })
    .expect("A149 is a free occupation");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card_id| card_id == "A149"));

    advance_to_seat(&mut game, 0);
    {
        let actor = &mut game.public.players[0];
        actor.house = House::Stone;
        // Printed stone-room cost in the engine's house-cost table.
        actor.room_material_cost = Some(2);
        actor.supply.wood = 10;
        actor.supply.reed = 4;
        actor.supply.stone = 6;
    }
    let rooms_before = game.public.players[0].rooms();
    let watcher_stone_before = game.public.players[1].supply.stone;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .unwrap();
    assert!(
        matches!(transition, Transition::Paused(_)),
        "A149 must pause for the granted Build Rooms action"
    );
    let valid_sites = match &game.pending().expect("A149 pending action").kind {
        PendingKind::BuildRooms { valid_sites, .. } => valid_sites.clone(),
        other => panic!("expected A149 BuildRooms pending, got {other:?}"),
    };
    assert!(valid_sites.len() >= 2, "two stone-room sites are offered");
    let resolved = game
        .resolve_pending_and_resume(PendingResolution::BuildRooms {
            sites: valid_sites[..2].to_vec(),
        })
        .unwrap();
    assert_eq!(resolved, Transition::Completed);
    assert_eq!(game.public.players[0].rooms(), rooms_before + 2);
    assert_eq!(
        game.public.players[1].supply.stone,
        watcher_stone_before + 2,
        "pending Build Rooms pays the other seat per stone room"
    );
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");
}

fn d077_game() -> Game {
    let mut game = two_player_game();
    let standard = crate::cards::card_set_for_game(2, true);
    let d077 = standard
        .definition("D077")
        .expect("normally dealt D077")
        .clone();
    assert!(game.card_set.definition("D077").is_none());
    let mut set = game.card_set.card_set().clone();
    set.definitions.push(d077);
    game.replace_card_set(set);
    game.public.players[0].played_cards.push("D077".to_string());
    game
}

#[test]
fn d077_real_stone_renovation_pays_real_rooms_for_self_or_other_seat() {
    for (actor, extra, want) in [(0, false, 2u32), (1, true, 3)] {
        let mut game = d077_game();
        let p = &mut game.public.players[actor];
        p.house = House::Clay;
        if extra {
            assert_ne!(p.farm[1].tile, Tile::Room);
            roomed(p, &[1]);
        }
        assert_eq!(p.rooms(), want as usize);
        p.supply.stone = want;
        p.supply.reed = 1;
        renovate(&mut game, actor);
        assert_eq!(game.public.players[actor].house, House::Stone);
        assert_eq!(game.public.players[0].supply.clay, want);
        assert_eq!(game.public.players[1].supply.clay, 0);
        game.validate().unwrap();
    }

    let mut game = d077_game();
    let p = &mut game.public.players[1];
    p.supply.clay = 2;
    p.supply.reed = 1;
    renovate(&mut game, 1);
    assert_eq!(game.public.players[1].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
}

#[test]
fn d077_counts_only_old_rooms_and_never_the_same_action_own_play() {
    let set = crate::cards::card_set_for_game(2, true);
    let mut before = Player::new(1, 0);
    before.house = House::Clay;
    let mut after = before.clone();
    after.house = House::Stone;
    assert_ne!(after.farm[1].tile, Tile::Room);
    roomed(&mut after, &[1]);
    let players = run_clay_construction(&set, 1, &before, after, &["D077"]);
    assert_eq!(players[0].supply.clay, before.rooms() as u32);

    let mut before = Player::new(0, 0);
    before.house = House::Clay;
    let mut after = before.clone();
    after.house = House::Stone;
    after.played_cards.push("D077".to_string());
    let mut players = vec![after];
    let mut budget = crate::model::DEFAULT_EVENT_BUDGET;
    crate::card_events::dispatch_other_player_renovation(
        &set,
        0,
        &before,
        &mut players,
        &mut budget,
        &mut BTreeMap::new(),
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(players[0].supply.clay, 0);
}

#[test]
fn d077_normal_registration_and_card_cost() {
    for players in 2..=4 {
        let set = crate::cards::card_set_for_game(players, true);
        let card = set.definition("D077").expect("D077 in the standard pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: crate::cards::CardRequirement::MinimumOccupations(3),
        }));
    }
}

#[test]
fn d077_normal_play_and_both_stone_renovations_replay_from_initial_hands() {
    let registry = crate::cards::card_set_for_game(2, true);
    let recycled = registry
        .definition("D077")
        .expect("registered D077")
        .clone();
    // Inert, legal occupations let the owner meet the printed prerequisite
    // without unrelated card effects. No setup injects a played card, room,
    // good, material, round, or worker position into the actual Game.
    let filler = |kind, id: String| CardDefinition {
        use_limit: None,
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: crate::cards::CardRequirement::MinimumPlayers(2),
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut definitions = vec![recycled];
    let mut hands = vec![vec!["D077".to_owned()], vec![]];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for i in 0..7 {
            let id = format!("D077O{seat}{i}");
            definitions.push(filler(CardKind::Occupation, id.clone()));
            hand.push(id);
        }
        for i in 0..(if seat == 0 { 6 } else { 7 }) {
            let id = format!("D077M{seat}{i}");
            definitions.push(filler(CardKind::MinorImprovement, id.clone()));
            hand.push(id);
        }
    }
    let set = CardSet { definitions };
    let cfg = Config {
        players: 2,
        seed: 2371,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(cfg.clone(), set.clone(), hands.clone(), 0)
            .expect("legal initial deal");
    let mut observed = [false; 2];
    for _ in 0..56 {
        if game.public.finished || observed == [true, true] {
            break;
        }
        let seat = game.public.active_player;
        let actor = &game.public.players[seat];
        let holds_d077 = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D077");
        let food = actor.supply.food;
        let n_rooms = u32::try_from(actor.rooms()).unwrap();
        let spaces = game.available_spaces();
        let available = |space| spaces.contains(&space);
        let gathered = |space| game.public.accumulations.get(&space).copied().unwrap_or(0);
        let renovate = available(Space::HouseRedevelopment).then_some(Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        });
        let needed_occupation = game.cards.hands[0]
            .iter()
            .find(|id| id.starts_with("D077O"));
        let action = if seat == 0
            && !holds_d077
            && actor.played_cards.len() < 3
            && food >= 1
            && available(Space::Lessons)
        {
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: needed_occupation
                        .expect("three occupations in hand")
                        .clone(),
                },
            }
        } else if seat == 0
            && !holds_d077
            && actor.played_cards.len() >= 3
            && food >= 1
            && available(Space::MeetingPlace)
        {
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D077".to_owned(),
                },
            }
        } else if let Some(detail) = renovate.filter(|_| {
            actor.supply.reed >= 1
                && ((actor.house == House::Wood && actor.supply.clay >= n_rooms)
                    || (holds_d077 && actor.house == House::Clay && actor.supply.stone >= n_rooms))
        }) {
            Action {
                space: Space::HouseRedevelopment,
                detail,
            }
        } else {
            let mut priorities = Vec::new();
            if food < 3 {
                priorities.extend([Space::Fishing, Space::DayLaborer]);
            }
            if actor.house != House::Stone && actor.supply.reed < 2 && gathered(Space::ReedBank) > 0
            {
                priorities.push(Space::ReedBank);
            }
            if actor.house == House::Wood
                && actor.supply.clay < n_rooms
                && gathered(Space::ClayPit) > 0
            {
                priorities.push(Space::ClayPit);
            }
            if actor.house != House::Stone && actor.supply.stone < n_rooms {
                for quarry in [Space::WesternQuarry, Space::EasternQuarry] {
                    if gathered(quarry) > 0 {
                        priorities.push(quarry);
                    }
                }
            }
            priorities.extend([
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
            ]);
            let space = priorities
                .into_iter()
                .find(|&space| available(space))
                .expect("ordinary legal resource or feeding action");
            Action {
                space,
                detail: Detail::None,
            }
        };
        let pays = holds_d077
            && actor.house == House::Clay
            && matches!(&action.detail, Detail::Renovate { .. });
        let clay_before = game.public.players[0].supply.clay;
        game.apply(action.clone())
            .unwrap_or_else(|e| panic!("real R{} seat {seat} {action:?}: {e}", game.public.round));
        if pays {
            assert_eq!(game.public.players[seat].house, House::Stone);
            assert_eq!(game.public.players[0].supply.clay, clay_before + n_rooms);
            observed[seat] = true;
        }
    }
    assert_eq!(
        observed,
        [true, true],
        "both normal stone renovations must occur"
    );
    let hands = Some(hands);
    let replay =
        Game::replay_with_setup_and_start_player(cfg, set, hands, Some(0), &game.log.events)
            .expect("replay from initial unedited hands and authentic actions");
    assert_eq!(replay.public, game.public);
    assert_eq!(replay.state_hash(), game.state_hash());
}
