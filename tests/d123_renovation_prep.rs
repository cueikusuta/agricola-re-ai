//! End-to-end integration tests for D123 改築準備 (Renovation Preparer).
//!
//! Covers all 8 test cases from `data/bga-card-tests/D123.json` plus registry
//! eligibility (2/3/4 players) and `verified_basic_card_set` preservation:
//! - D123-legal-play: occupation, no cost, no prerequisites, 0 printed points
//! - D123-wood-room: 1 wood room built -> +2 clay
//! - D123-clay-room: 1 clay room built -> +2 stone
//! - D123-two-wood-rooms: 2 wood rooms built -> +4 clay
//! - D123-two-clay-rooms: 2 clay rooms built -> +4 stone
//! - D123-stone-room: 1 stone room built -> no gain
//! - D123-other-player-wood-room: other player builds wood room -> owner gets 0
//! - D123-renovation-not-construction: renovating wood->clay or clay->stone -> no gain

use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::{
    verified_band_d_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, RoundCard, Space};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
use agricola_re_ai::registry::build_default_registry;

fn d123_definition() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D123")
        .expect("D123 definition")
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    let prefix = match kind {
        CardKind::Occupation => "D123_TEST_OCC",
        CardKind::MinorImprovement => "D123_TEST_MINOR",
    };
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

fn d123_two_player_card_set() -> CardSet {
    let mut definitions = vec![d123_definition()];
    let cards_per_kind = 7 * 2;
    let occupations = definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .count();
    for index in 0..(cards_per_kind - occupations) {
        definitions.push(filler_card(CardKind::Occupation, index));
    }
    for index in 0..cards_per_kind {
        definitions.push(filler_card(CardKind::MinorImprovement, index));
    }
    CardSet { definitions }
}

fn hands_with_d123_in_seat_zero(set: &CardSet) -> Vec<Vec<String>> {
    let occupations: Vec<_> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<_> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(occupations[0], "D123");

    (0..2)
        .map(|seat| {
            let mut hand = occupations[seat * 7..(seat + 1) * 7].to_vec();
            hand.extend_from_slice(&minors[seat * 7..(seat + 1) * 7]);
            hand
        })
        .collect()
}

fn work_action(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn new_game_with_d123_in_hand(seed: u64) -> Game {
    let card_set = d123_two_player_card_set();
    let hands = hands_with_d123_in_seat_zero(&card_set);
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
        hands,
        0,
    )
    .expect("valid two-player D123 game")
}

fn advance_to_owner(game: &mut Game) {
    for _ in 0..64 {
        if game.public.active_player == 0 {
            return;
        }
        let actor = game.public.active_player;
        let space = game
            .legal_spaces()
            .into_iter()
            .find(|space| !matches!(*space, Space::FarmExpansion | Space::HouseRedevelopment))
            .expect("filler action available for opponent");
        let detail = SimpleDetails
            .produce(&game.observation(actor).unwrap(), space)
            .expect("valid filler detail")
            .detail;
        game.apply(work_action(space, detail))
            .expect("opponent filler action succeeds");
    }
    panic!("did not return to owner turn");
}

fn game_with_d123_played(seed: u64) -> (Game, usize) {
    let mut game = new_game_with_d123_in_hand(seed);
    let owner = 0;
    game.apply(work_action(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D123".to_owned(),
        },
    ))
    .expect("D123 is a free occupation with no prerequisites");
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "D123"));
    advance_to_owner(&mut game);
    (game, owner)
}

fn reveal_house_redevelopment(game: &mut Game) {
    if game.public.revealed[0] != RoundCard::HouseRedevelopment {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == RoundCard::HouseRedevelopment)
            .expect("HouseRedevelopment must be in the round deck");
        let original = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::HouseRedevelopment;
        game.hidden_round_deck[index] = original;
    }
}

#[test]
fn d123_legal_play_no_cost_no_prereq_zero_points() {
    let def = d123_definition();
    assert_eq!(def.kind, CardKind::Occupation);
    assert!(def.cost.is_empty());
    assert_eq!(def.points, 0);

    let mut game = new_game_with_d123_in_hand(12301);
    let food_before = game.public.players[0].supply.food;
    game.apply(work_action(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D123".to_owned(),
        },
    ))
    .expect("first occupation is free to play");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D123"));
    assert_eq!(game.public.players[0].supply.food, food_before);
}

#[test]
fn d123_wood_room_grants_two_clay() {
    let (mut game, owner) = game_with_d123_played(12302);
    game.public.players[owner].house = House::Wood;
    game.public.players[owner].supply.wood = 5;
    game.public.players[owner].supply.reed = 2;
    game.public.players[owner].supply.clay = 0;
    game.public.players[owner].supply.stone = 0;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    ))
    .expect("building 1 wood room succeeds");

    assert_eq!(game.public.players[owner].rooms(), 3);
    assert_eq!(game.public.players[owner].supply.clay, 2);
    assert_eq!(game.public.players[owner].supply.stone, 0);
}

#[test]
fn d123_clay_room_grants_two_stone() {
    let (mut game, owner) = game_with_d123_played(12303);
    game.public.players[owner].house = House::Clay;
    game.public.players[owner].supply.clay = 5;
    game.public.players[owner].supply.reed = 2;
    game.public.players[owner].supply.stone = 0;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    ))
    .expect("building 1 clay room succeeds");

    assert_eq!(game.public.players[owner].rooms(), 3);
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.stone, 2);
}

#[test]
fn d123_two_wood_rooms_grant_four_clay() {
    let (mut game, owner) = game_with_d123_played(12304);
    game.public.players[owner].house = House::Wood;
    game.public.players[owner].supply.wood = 10;
    game.public.players[owner].supply.reed = 4;
    game.public.players[owner].supply.clay = 0;
    game.public.players[owner].supply.stone = 0;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1, 2],
            stables: vec![],
        },
    ))
    .expect("building 2 wood rooms succeeds");

    assert_eq!(game.public.players[owner].rooms(), 4);
    assert_eq!(game.public.players[owner].supply.clay, 4);
    assert_eq!(game.public.players[owner].supply.stone, 0);
}

#[test]
fn d123_two_clay_rooms_grant_four_stone() {
    let (mut game, owner) = game_with_d123_played(12305);
    game.public.players[owner].house = House::Clay;
    game.public.players[owner].supply.clay = 10;
    game.public.players[owner].supply.reed = 4;
    game.public.players[owner].supply.stone = 0;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1, 2],
            stables: vec![],
        },
    ))
    .expect("building 2 clay rooms succeeds");

    assert_eq!(game.public.players[owner].rooms(), 4);
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.stone, 4);
}

#[test]
fn d123_stone_room_does_not_trigger() {
    let (mut game, owner) = game_with_d123_played(12306);
    game.public.players[owner].house = House::Stone;
    game.public.players[owner].supply.stone = 5;
    game.public.players[owner].supply.reed = 2;
    game.public.players[owner].supply.clay = 0;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    ))
    .expect("building 1 stone room succeeds");

    assert_eq!(game.public.players[owner].rooms(), 3);
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.stone, 0);
}

#[test]
fn d123_other_player_wood_room_does_not_trigger() {
    let mut game = new_game_with_d123_in_hand(12307);
    let owner = 0;
    let opponent = 1;
    game.apply(work_action(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D123".to_owned(),
        },
    ))
    .expect("owner plays D123");
    assert_eq!(game.public.active_player, opponent);

    game.public.players[owner].supply.clay = 0;
    game.public.players[owner].supply.stone = 0;
    game.public.players[opponent].house = House::Wood;
    game.public.players[opponent].supply.wood = 5;
    game.public.players[opponent].supply.reed = 2;

    game.apply(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    ))
    .expect("opponent builds 1 wood room");

    assert_eq!(game.public.players[opponent].rooms(), 3);
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.stone, 0);
}

#[test]
fn d123_renovation_does_not_trigger() {
    // Wood -> Clay renovation must not trigger D123.
    let (mut game, owner) = game_with_d123_played(12308);
    reveal_house_redevelopment(&mut game);
    game.public.players[owner].house = House::Wood;
    game.public.players[owner].supply.clay = 2;
    game.public.players[owner].supply.reed = 1;
    game.public.players[owner].supply.stone = 0;

    game.apply(work_action(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    ))
    .expect("wood->clay renovation succeeds");

    assert_eq!(game.public.players[owner].house, House::Clay);
    assert_eq!(game.public.players[owner].rooms(), 2);
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.stone, 0);

    // Clay -> Stone renovation must also not trigger D123.
    let (mut game_clay, owner_clay) = game_with_d123_played(12309);
    reveal_house_redevelopment(&mut game_clay);
    game_clay.public.players[owner_clay].house = House::Clay;
    game_clay.public.players[owner_clay].supply.stone = 2;
    game_clay.public.players[owner_clay].supply.reed = 1;
    game_clay.public.players[owner_clay].supply.clay = 0;

    game_clay
        .apply(work_action(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        ))
        .expect("clay->stone renovation succeeds");

    assert_eq!(game_clay.public.players[owner_clay].house, House::Stone);
    assert_eq!(game_clay.public.players[owner_clay].rooms(), 2);
    assert_eq!(game_clay.public.players[owner_clay].supply.clay, 0);
    assert_eq!(game_clay.public.players[owner_clay].supply.stone, 0);
}

#[test]
fn d123_registered_for_2_3_4_players_and_absent_from_basic_preset() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .iter()
        .find(|c| c.external_id == "D123")
        .expect("D123 must be registered in default registry");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.review.eligible_at_2, Eligibility::Yes);
    assert_eq!(card.review.eligible_at_3, Eligibility::Yes);
    assert_eq!(card.review.eligible_at_4, Eligibility::Yes);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::AfterBuildRoomGain {
                house: House::Wood,
                good: Good::Clay,
                amount: 2,
            },
            CardEffect::AfterBuildRoomGain {
                house: House::Clay,
                good: Good::Stone,
                amount: 2,
            },
        ]
    );

    let basic = verified_basic_card_set(2).expect("basic 2p set");
    assert!(
        !basic.definitions.iter().any(|c| c.id == "D123"),
        "D123 must stay out of verified_basic_card_set(2) to preserve MCTS digests"
    );
}
