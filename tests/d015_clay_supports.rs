//! D015 レンガの柱 (Clay Supports): brick/clay room construction may pay
//! clay 2 + wood 1 + reed 1 instead of clay 5 + reed 2.
//!
//! The definition and the direct charge-site tests live in
//! src/cards/per_card/d015.rs (Issue #3551). The scenarios here drive the
//! card through the ordinary game path instead: the card is played on the
//! Meeting Place (Space::MeetingPlace / Detail::PlayMinor) and the room is
//! built on Space::FarmExpansion (Detail::Build), so the charge goes through
//! the same construction charge path production uses.
//!
//! Boundaries pinned here:
//! - with only the substitute bundle affordable, the clay room is built and
//!   exactly clay 2 + wood 1 + reed 1 leaves the supply;
//! - without the played card, the same supply cannot build the room;
//! - when the standard cost (clay 5 + reed 2) is affordable it is paid
//!   instead (the substitution is optional) and no wood is spent;
//! - a wooden room never uses the substitute bundle.
//!
//! Contract: data/bga-card-tests/D015.json (D015-normal, D015-not-clay-room,
//! D015-decline). Ledger card_text (data/bga-card-base-ledger.csv row D015):
//! 「レンガの部屋を建設するたび、レンガ5葦2の代わりにレンガ2木材1葦1を支払ってもよい。」
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space, Tile};

const CARD: &str = "D015";

fn carded_game() -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed: 15,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("carded game setup")
}

/// Move D015 into seat 0's hand, removing it from whichever zone holds it so
/// the one-zone-per-card invariant stays intact.
fn ensure_d015_in_hand(game: &mut Game, player: usize) {
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != CARD);
    }
    game.cards.undealt.retain(|c| c != CARD);
    for p in &mut game.public.players {
        p.played_cards.retain(|c| c != CARD);
    }
    game.cards.hands[player].push(CARD.to_owned());
}

fn play_d015(game: &mut Game) {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    })
    .expect("playing D015 on MeetingPlace must succeed");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD),
        "D015 stays in the played area"
    );
    game.public.active_player = 0;
    game.public.used.remove(&Space::FarmExpansion);
}

fn build_one_room(game: &mut Game) -> Result<(), String> {
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
}

/// Contract D015-normal: with only the substitute bundle affordable, the
/// clay room is built paying clay 2 + wood 1 + reed 1 through Game::apply.
#[test]
fn d015_normal_substitute_cost_through_game_apply() {
    let mut game = carded_game();
    ensure_d015_in_hand(&mut game, 0);
    game.public.active_player = 0;
    let p = &mut game.public.players[0];
    p.house = House::Clay;
    p.supply.wood = 3;
    p.supply.clay = 2;
    p.supply.reed = 1;
    let rooms_before = p.rooms();

    play_d015(&mut game);
    assert_eq!(game.public.players[0].supply.wood, 1, "D015 cost 2 wood paid");

    build_one_room(&mut game).expect("D015 substitute pays for the clay room");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 0, "substitute clay 2 paid");
    assert_eq!(p.supply.wood, 0, "substitute wood 1 paid");
    assert_eq!(p.supply.reed, 0, "substitute reed 1 paid");
    assert_eq!(p.rooms(), rooms_before + 1);
    assert!(matches!(p.farm[1].tile, Tile::Room));
    game.validate().expect("valid state after D015 clay room");
}

/// Without the played card the same supply cannot build the clay room: the
/// substitute bundle is the card's effect, not a general discount.
#[test]
fn d015_not_played_substitute_bundle_does_not_build_clay_room() {
    let mut game = carded_game();
    game.public.active_player = 0;
    let p = &mut game.public.players[0];
    p.house = House::Clay;
    p.supply.wood = 1;
    p.supply.clay = 2;
    p.supply.reed = 1;
    let rooms_before = p.rooms();

    assert!(
        build_one_room(&mut game).is_err(),
        "clay 2 + wood 1 + reed 1 must be rejected without D015"
    );
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 2);
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.rooms(), rooms_before);
    game.validate().expect("rejected build leaves a valid state");
}

/// Contract D015-decline: the substitution is optional, so when the standard
/// cost (clay 5 + reed 2) is affordable the ordinary charge pays it and no
/// wood is spent on the room.
#[test]
fn d015_decline_pays_standard_cost_through_game_apply() {
    let mut game = carded_game();
    ensure_d015_in_hand(&mut game, 0);
    game.public.active_player = 0;
    let p = &mut game.public.players[0];
    p.house = House::Clay;
    p.supply.wood = 3;
    p.supply.clay = 5;
    p.supply.reed = 2;

    play_d015(&mut game);
    build_one_room(&mut game).expect("standard clay room cost pays");

    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 0, "standard clay 5 paid");
    assert_eq!(p.supply.reed, 0, "standard reed 2 paid");
    assert_eq!(p.supply.wood, 1, "no wood spent on the standard cost");
    assert!(matches!(p.farm[1].tile, Tile::Room));
    game.validate().expect("valid state after standard clay room");
}

/// Contract D015-not-clay-room: the override only applies to clay-room
/// construction. A wooden room keeps its standard cost (wood 5 + reed 2) and
/// cannot be paid with the D015 bundle.
#[test]
fn d015_does_not_apply_to_wood_room_through_game_apply() {
    let mut game = carded_game();
    ensure_d015_in_hand(&mut game, 0);
    game.public.active_player = 0;
    let p = &mut game.public.players[0];
    p.house = House::Wood;
    p.supply.wood = 3;
    p.supply.clay = 2;
    p.supply.reed = 1;
    let rooms_before = p.rooms();

    play_d015(&mut game);
    assert!(
        build_one_room(&mut game).is_err(),
        "the substitute bundle must not pay for a wooden room"
    );
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.clay, 2);
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.rooms(), rooms_before);
    game.validate().expect("rejected build leaves a valid state");
}