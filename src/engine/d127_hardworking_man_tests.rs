//! D127 稼ぎ頭 (Hardworking Man) regression tests through the real engine
//! paths. In-src module (the `tests/` integration tree is a protected path
//! for this change).
//!
//! Printed effect (ledger transcription + data/bga-card-specs/D127.json): an
//! owner-only action space (3+ players), usable only while every other player
//! has strictly more rooms. It grants Day Laborer (+2 food without
//! Space::DayLaborer triggers), Build Room, and Major Improvement. The
//! sub-actions follow the ordinary action rules:
//! - rooms build at the round-based ordinary cost (C128 木の家増築士's
//!   5/4/3 staircase included),
//! - the major improvement purchase runs the ordinary purchase path:
//!   B067 手押し台車 before-bake gains fire before the purchase (the gained
//!   grain funds the instant bake) and E144 セールスマン fires after it.

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, Detail, PurchaseMode};
use crate::model::{Config, Game, Improvement, Space, Tile};

/// A 3-player game whose seat-0 hand starts with D127 (the real deal shape:
/// 7 occupations + 7 minors per seat).
fn d127_game() -> Game {
    let config = Config {
        players: 3,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(3, true);
    assert!(
        set.definition("D127").is_some(),
        "D127 must be in the three-player pool"
    );
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation
                && !matches!(card.id.as_str(), "D127" | "C128" | "E144")
        })
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B067")
        .map(|card| card.id.clone())
        .collect();
    assert!(
        occupations.len() >= 20 && minors.len() >= 21,
        "the three-player set must deal three full hands"
    );
    let hands = vec![
        [
            vec!["D127".to_owned()],
            occupations[..6].to_vec(),
            minors[..7].to_vec(),
        ]
        .concat(),
        [occupations[6..13].to_vec(), minors[7..14].to_vec()].concat(),
        [occupations[13..20].to_vec(), minors[14..21].to_vec()].concat(),
    ];
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("three-player game with D127 in seat 0's hand")
}

fn play_d127(game: &mut Game) {
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D127".to_owned(),
        },
    })
    .expect("D127 has no cost and plays through the Lessons route");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D127"));
}

/// Open the next work phase (resets workers, occupants and used spaces) so
/// seat 0 can place its next worker on the D127 personal space.
fn next_round(game: &mut Game) {
    game.start_round().expect("advance to the next work phase");
    assert_eq!(game.public.active_player, 0);
}

/// Give `player` a third room next to its initial two-room wooden house
/// (the default farm keeps rooms at cells 0 and 5; cell 1 is adjacent to
/// cell 0), so the D127 room-count gate opens for seat 0.
fn gain_third_room(game: &mut Game, player: usize) {
    game.public.players[player].farm[1].tile = Tile::Room;
}

/// Move a card from `undealt` into `seat`'s `played_cards` so the global card
/// location invariant remains valid across subsequent `game.apply` calls.
fn grant_played_card(game: &mut Game, seat: usize, card_id: &str) {
    game.cards.undealt.retain(|id| id != card_id);
    game.public.players[seat]
        .played_cards
        .push(card_id.to_owned());
}

/// C128 木の家増築士 replaces the ordinary wooden-room cost with the printed
/// round staircase (5 wood in rounds 1-5, 4 wood in rounds 6-7, 3 wood from
/// round 8). D127's Build Room sub-action must pay the same round price as
/// the ordinary Farm Expansion rooms.
#[test]
fn d127_room_build_pays_the_c128_round_price() {
    for (round, wood_cost) in [(6u8, 4u32), (8, 3)] {
        let mut game = d127_game();
        play_d127(&mut game);
        grant_played_card(&mut game, 0, "C128");
        gain_third_room(&mut game, 1);
        gain_third_room(&mut game, 2);
        while game.public.round < round {
            next_round(&mut game);
        }
        game.public.players[0].supply.wood = wood_cost;
        // C128 木の家増築士 also reduces wooden-room reed cost from 2 to 1.
        game.public.players[0].supply.reed = 1;
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::HardworkingMan,
            detail: Detail::HardworkingMan {
                rooms: vec![1],
                improvement: None,
                instant_bake: 0,
                mode: PurchaseMode::Auto,
            },
        })
        .unwrap_or_else(|e| panic!("round {round}: D127 room build failed: {e}"));
        let p0 = &game.public.players[0];
        assert_eq!(p0.rooms(), 3, "round {round}: the room must be built");
        assert_eq!(
            p0.supply.wood, 0,
            "round {round}: the C128 round price applies"
        );
        assert_eq!(p0.supply.reed, 0);
        assert_eq!(
            p0.supply.food,
            food_before + 2,
            "the Day Laborer grant stays"
        );
    }
}

/// Without C128 the same build still pays the ordinary 5 wood, so a 4-wood
/// supply cannot fund the room and the whole action rolls back.
#[test]
fn d127_room_build_without_c128_pays_the_ordinary_price() {
    let mut game = d127_game();
    play_d127(&mut game);
    gain_third_room(&mut game, 1);
    gain_third_room(&mut game, 2);
    next_round(&mut game);
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.reed = 2;
    let food_before = game.public.players[0].supply.food;
    assert!(
        game.apply(Action {
            space: Space::HardworkingMan,
            detail: Detail::HardworkingMan {
                rooms: vec![1],
                improvement: None,
                instant_bake: 0,
                mode: PurchaseMode::Auto,
            },
        })
        .is_err(),
        "4 wood cannot fund an ordinary 5-wood room"
    );
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "the rejected action rolls back"
    );
}

/// E144 セールスマン fires on the D127 major-improvement purchase: Joinery
/// converts wood to food, so every player owning E144 gains 1 of that
/// building resource and 1 reed.
#[test]
fn d127_major_purchase_fires_the_wares_salesman() {
    let mut game = d127_game();
    play_d127(&mut game);
    gain_third_room(&mut game, 1);
    gain_third_room(&mut game, 2);
    grant_played_card(&mut game, 1, "E144");
    next_round(&mut game);
    let p1_wood_before = game.public.players[1].supply.wood;
    let p1_reed_before = game.public.players[1].supply.reed;
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::HardworkingMan,
        detail: Detail::HardworkingMan {
            rooms: vec![],
            improvement: Some(Improvement::Joinery),
            instant_bake: 0,
            mode: PurchaseMode::Auto,
        },
    })
    .expect("a funded Joinery purchase through D127 must succeed");
    let p0 = &game.public.players[0];
    assert!(p0.improvements.contains(&Improvement::Joinery));
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::Joinery));
    assert_eq!(p0.supply.wood, 0);
    assert_eq!(p0.supply.stone, 0);
    assert_eq!(
        p0.supply.food,
        food_before + 2,
        "the Day Laborer grant stays"
    );
    let p1 = &game.public.players[1];
    assert_eq!(
        p1.supply.wood,
        p1_wood_before + 1,
        "E144 pays the converted resource"
    );
    assert_eq!(p1.supply.reed, p1_reed_before + 1, "E144 pays 1 reed");
}

/// B067 手押し台車 fires BEFORE the D127 purchase: its mandatory before-bake
/// gain (1 grain per own worker on an accumulation space) lands before the
/// ClayOven instant bake, so the gained grain is what gets baked.
#[test]
fn d127_instant_bake_gains_before_bake_grain_first() {
    let mut game = d127_game();
    play_d127(&mut game);
    gain_third_room(&mut game, 1);
    gain_third_room(&mut game, 2);
    grant_played_card(&mut game, 0, "B067");
    next_round(&mut game);
    // One of seat 0's workers occupies Forest (an extra-worker placement),
    // so B067's before-bake gain is 1 grain.
    game.public.space_occupant_owner.insert(Space::Forest, 0);
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.stone = 1;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::HardworkingMan,
        detail: Detail::HardworkingMan {
            rooms: vec![],
            improvement: Some(Improvement::ClayOven),
            instant_bake: 1,
            mode: PurchaseMode::Auto,
        },
    })
    .expect("B067's before-bake grain must fund the ClayOven instant bake");
    let p0 = &game.public.players[0];
    assert!(p0.improvements.contains(&Improvement::ClayOven));
    assert_eq!(p0.supply.grain, 0, "the gained grain is baked");
    assert_eq!(p0.supply.clay, 0);
    assert_eq!(p0.supply.stone, 0);
    assert_eq!(
        p0.supply.food,
        food_before + 7,
        "+2 Day Laborer and 1 grain x 5 from the ClayOven"
    );
}
