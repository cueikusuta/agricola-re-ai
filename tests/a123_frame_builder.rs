//! End-to-end and unit tests for A123 梁打ち (Frame Builder) and its
//! room-building / renovation cost-substitution scope (Issue #697).

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, ConstructionPayment, Detail};
use agricola_re_ai::model::{Config, Game, House, RoundCard, Space, Tile};

fn find_a123() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A123")
        .expect("A123 must be defined in verified_band_a_cards")
}

/// Build a 2-player game using `verified_basic_card_set(2)` + `A123` with
/// 7 minor improvements and 7 occupations dealt per seat, placing `A123` in
/// seat 0's occupation hand.
fn game_with_a123_dealt(seed: u64) -> Game {
    let basic = verified_basic_card_set(2).expect("verified basic card set");
    let mut definitions = basic.definitions;
    let a123 = find_a123();
    if !definitions.iter().any(|c| c.id == "A123") {
        definitions.push(a123);
    }

    let mut minors: Vec<String> = definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    let mut occs: Vec<String> = definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != "A123")
        .map(|c| c.id.clone())
        .collect();
    assert!(minors.len() >= 14, "need 14 minor improvements for 2 seats");
    assert!(occs.len() >= 13, "need 13 other occupations for 2 seats");

    let mut p0_hand: Vec<String> = minors.drain(..7).collect();
    let mut p1_hand: Vec<String> = minors.drain(..7).collect();

    p0_hand.push("A123".to_owned());
    p0_hand.extend(occs.drain(..6));
    p1_hand.extend(occs.drain(..7));

    let hands = vec![p0_hand, p1_hand];

    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, CardSet { definitions }, hands, 0)
            .expect("game setup with 7+7 hands and A123");
    game.public.active_player = 0;
    game
}

fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if game.public.revealed.contains(&card) {
        return;
    }
    if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
        let displaced = game.public.revealed[0];
        game.public.revealed[0] = card;
        game.hidden_round_deck[pos] = displaced;
    }
}

fn play_a123_on_lessons(game: &mut Game) {
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A123".to_owned(),
        },
    })
    .expect("playing A123 on Lessons must succeed");
    assert!(game.public.players[0].frame_builder_substitution);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A123"));
    assert_eq!(game.public.workers_placed[0], 1);
}

#[test]
fn a123_clay_room_construction_single_and_multi_room_with_stable() {
    let mut game = game_with_a123_dealt(101);
    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.reed = 2;

    // Before A123 is played, 3 clay + 1 wood cannot afford a 5-clay room.
    assert!(game
        .apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .is_err());

    play_a123_on_lessons(&mut game);
    game.public.active_player = 0;

    // With A123 active, 3 clay + 1 wood + 2 reed builds 1 clay room.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("A123 must allow 3 clay + 1 wood + 2 reed for 1 clay room");
    let p = &game.public.players[0];
    assert_eq!(p.rooms(), 3);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);

    // Building 2 clay rooms + 1 stable in one Farm Expansion action:
    // 8 clay + 3 wood + 4 reed -> 1 room uses A123 (3 clay + 1 wood),
    // 1 room pays normal (5 clay), 1 stable pays 2 wood.
    let mut game2 = game_with_a123_dealt(102);
    play_a123_on_lessons(&mut game2);
    game2.public.active_player = 0;
    game2.public.used.remove(&Space::FarmExpansion);
    game2.public.players[0].house = House::Clay;
    game2.public.players[0].supply.clay = 8;
    game2.public.players[0].supply.wood = 3;
    game2.public.players[0].supply.reed = 4;

    game2
        .apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 2],
                stables: vec![3],
            },
        })
        .expect("A123 must plan across 2 rooms + 1 stable");
    let p2 = &game2.public.players[0];
    assert_eq!(p2.rooms(), 4);
    assert!(p2.farm[3].stable);
    assert_eq!(p2.supply.clay, 0);
    assert_eq!(p2.supply.wood, 0);
    assert_eq!(p2.supply.reed, 0);
}

#[test]
fn a123_once_per_room_allows_two_substitutions_on_two_rooms_and_stone_room() {
    let mut game = game_with_a123_dealt(103);
    play_a123_on_lessons(&mut game);
    game.public.active_player = 0;
    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.clay = 6;
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.reed = 4;

    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 2],
            stables: vec![],
        },
    })
    .expect("A123 applies once per room (6 clay + 2 wood + 4 reed for 2 clay rooms)");
    let p = &game.public.players[0];
    assert_eq!(p.rooms(), 4);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);

    // Stone room construction also uses A123 (3 stone + 1 wood + 2 reed).
    let mut stone_game = game_with_a123_dealt(104);
    play_a123_on_lessons(&mut stone_game);
    stone_game.public.active_player = 0;
    stone_game.public.players[0].house = House::Stone;
    stone_game.public.players[0].supply.stone = 3;
    stone_game.public.players[0].supply.wood = 1;
    stone_game.public.players[0].supply.reed = 2;

    stone_game
        .apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .expect("A123 applies to stone room construction");
    let ps = &stone_game.public.players[0];
    assert_eq!(ps.rooms(), 3);
    assert_eq!(ps.supply.stone, 0);
    assert_eq!(ps.supply.wood, 0);
    assert_eq!(ps.supply.reed, 0);
}

#[test]
fn a123_does_not_apply_to_wooden_room_construction() {
    let mut game = game_with_a123_dealt(105);
    play_a123_on_lessons(&mut game);
    game.public.active_player = 0;
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 2;

    assert!(game
        .apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .is_err());
}

#[test]
fn a123_renovation_wood_to_clay_and_clay_to_stone_and_once_per_action_cap() {
    // 1. Wood -> Clay renovation (2 rooms: 0 clay + 1 wood + 1 reed).
    let mut game = game_with_a123_dealt(106);
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);
    play_a123_on_lessons(&mut game);
    game.public.active_player = 0;
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.clay = 0;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.reed = 1;

    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("A123 must allow Wood -> Clay renovation with 0 clay + 1 wood + 1 reed");
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Clay);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);

    // 2. Clay -> Stone renovation (3 rooms: 1 stone + 1 wood + 1 reed).
    let mut game_stone = game_with_a123_dealt(107);
    reveal_round_card(&mut game_stone, RoundCard::FarmRedevelopment);
    play_a123_on_lessons(&mut game_stone);
    game_stone.public.active_player = 0;
    game_stone.public.players[0].house = House::Clay;
    game_stone.public.players[0].farm[1].tile = Tile::Room;
    assert_eq!(game_stone.public.players[0].rooms(), 3);
    game_stone.public.players[0].supply.stone = 1;
    game_stone.public.players[0].supply.wood = 1;
    game_stone.public.players[0].supply.reed = 1;

    game_stone
        .apply(Action {
            space: Space::FarmRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("A123 must allow Clay -> Stone renovation with 1 stone + 1 wood + 1 reed");
    let ps = &game_stone.public.players[0];
    assert_eq!(ps.house, House::Stone);
    assert_eq!(ps.supply.stone, 0);
    assert_eq!(ps.supply.wood, 0);
    assert_eq!(ps.supply.reed, 0);

    // 3. Once-per-action cap on renovation: 4 rooms with 0 stone + 2 wood + 1 reed must fail.
    let mut game_cap = game_with_a123_dealt(108);
    reveal_round_card(&mut game_cap, RoundCard::HouseRedevelopment);
    play_a123_on_lessons(&mut game_cap);
    game_cap.public.active_player = 0;
    game_cap.public.players[0].house = House::Clay;
    game_cap.public.players[0].farm[1].tile = Tile::Room;
    game_cap.public.players[0].farm[2].tile = Tile::Room;
    assert_eq!(game_cap.public.players[0].rooms(), 4);
    game_cap.public.players[0].supply.stone = 0;
    game_cap.public.players[0].supply.wood = 2;
    game_cap.public.players[0].supply.reed = 1;

    assert!(game_cap
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .is_err());

    // 4. Material cost < 2 cannot trigger A123 ("exactly 2 clay or 2 stone").
    let mut game_lt2 = game_with_a123_dealt(109);
    reveal_round_card(&mut game_lt2, RoundCard::HouseRedevelopment);
    play_a123_on_lessons(&mut game_lt2);
    game_lt2.public.active_player = 0;
    game_lt2.public.players[0].house = House::Wood;
    game_lt2.public.players[0].farm[5].tile = Tile::Empty;
    assert_eq!(game_lt2.public.players[0].rooms(), 1);
    game_lt2.public.players[0].supply.clay = 0;
    game_lt2.public.players[0].supply.wood = 1;
    game_lt2.public.players[0].supply.reed = 1;

    assert!(game_lt2
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .is_err());
}

#[test]
fn a123_preserves_log_version_5_state_hash_and_serde_skip_serializing() {
    let basic_config = Config {
        players: 2,
        seed: 777,
        additional_action_space_enabled: false,
    };
    let basic_game = Game::with_cards(basic_config, verified_basic_card_set(2).unwrap()).unwrap();
    let baseline_json = serde_json::to_string(&basic_game.public.players[0]).unwrap();
    assert!(!baseline_json.contains("frame_builder_substitution"));

    let mut game_a123 = game_with_a123_dealt(777);
    let hash_before = game_a123.state_hash();
    game_a123.public.players[0].frame_builder_substitution = true;
    assert_eq!(game_a123.state_hash(), hash_before);
}

#[test]
fn a123_explicit_frame_builder_requires_the_card_applicability_and_wood() {
    let renovate = || Detail::WithConstructionPayment {
        detail: Box::new(Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        }),
        payment: ConstructionPayment::RenovationFrameBuilder,
    };

    // Without A123 in play, the explicit A123 payment must fail rather than
    // fall back to the ordinary renovation payment.
    let mut game = game_with_a123_dealt(110);
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.reed = 1;
    let before = serde_json::to_value(&game.public.players[0]).unwrap();
    assert!(game
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: renovate(),
        })
        .is_err());
    assert_eq!(serde_json::to_value(&game.public.players[0]).unwrap(), before);

    // With A123 played, 2 rooms cost 2 clay + 1 reed normally; the explicit
    // A123 payment instead spends 1 wood + 1 reed and keeps both clay.
    play_a123_on_lessons(&mut game);
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: renovate(),
    })
    .expect("A123 explicit renovation payment is legal when the card applies");
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Clay);
    assert_eq!(p.supply.clay, 2);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);

    // Material due below 2 cannot use the printed 2-for-1 substitution.
    let mut one_room = game_with_a123_dealt(111);
    reveal_round_card(&mut one_room, RoundCard::HouseRedevelopment);
    play_a123_on_lessons(&mut one_room);
    one_room.public.active_player = 0;
    one_room.public.players[0].house = House::Wood;
    one_room.public.players[0].farm[5].tile = Tile::Empty;
    assert_eq!(one_room.public.players[0].rooms(), 1);
    one_room.public.players[0].supply.clay = 0;
    one_room.public.players[0].supply.wood = 1;
    one_room.public.players[0].supply.reed = 1;
    assert!(one_room
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: renovate(),
        })
        .is_err());

    // Owning the card is not enough when no wood is available to pay.
    let mut no_wood = game_with_a123_dealt(112);
    reveal_round_card(&mut no_wood, RoundCard::HouseRedevelopment);
    play_a123_on_lessons(&mut no_wood);
    no_wood.public.active_player = 0;
    no_wood.public.players[0].house = House::Wood;
    no_wood.public.players[0].supply.clay = 0;
    no_wood.public.players[0].supply.wood = 0;
    no_wood.public.players[0].supply.reed = 1;
    assert!(no_wood
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: renovate(),
        })
        .is_err());
}
