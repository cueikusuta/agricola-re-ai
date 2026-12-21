//! Integration tests for the generic post-room-construction reaction
//! vocabulary (Issue #2694).
//!
//! A player's `room_renovation_triggers` are registered on the `Player`
//! state and fire when ANY player completes a room-construction action
//! (through the engine's post-room-build dispatch path,
//! `Game::dispatch_room_build_rewards`). Only non-optional follow-ups are
//! applied automatically; optional follow-ups are deferred to a future
//! decision-window pass.
//!
//! Representative card: E049 Twibil (両頭つるはし) — printed behavior (spec
//! `data/bga-card-specs/E049.json`): after any player builds at least one
//! wooden room, the owner gains 1 food, once per successful action.

use crate::model::{Config, Game, Good, House, Tile};
use crate::room_renovation_events::{
    register_room_renovation_trigger, EventAudience, HouseMaterialFilter, OptionalFollowUpKind,
    RoomRenovationEventKind, RoomRenovationTriggerRule, TriggerFrequency,
};

/// E049-like rule: any player building >= 1 wooden room -> owner gains 1 food.
fn twibil_rule(_owner: usize) -> RoomRenovationTriggerRule {
    RoomRenovationTriggerRule {
        card_id: "E049".to_string(),
        event_kind: RoomRenovationEventKind::RoomConstruction,
        audience: EventAudience::AnyPlayer,
        frequency: TriggerFrequency::OncePerAction,
        material_filter: HouseMaterialFilter::Wood,
        renovation_from_filter: None,
        min_rooms_built: 1,
        min_total_rooms: 0,
        round_range: None,
        optional: false,
        follow_up: OptionalFollowUpKind::GainResources {
            resources: vec![(Good::Food, 1)],
        },
    }
}

#[test]
fn e049_any_player_wood_room_rule_fires_owner_via_engine_post_work_path() {
    let mut game = Game::new(Config::default());
    assert_eq!(game.public.players.len(), 2, "default two-player game");

    register_room_renovation_trigger(&mut game.public.players[1], twibil_rule(1));
    assert_eq!(game.public.players[1].room_renovation_triggers.len(), 1);

    let before = game.public.players[0].clone();
    let before_food = game.public.players[1].supply.food;

    // Actor (seat 0) builds a wooden room in this action (cell 1 is empty).
    game.public.players[0].farm[1].tile = Tile::Room;

    game.dispatch_room_build_rewards(0, &before)
        .expect("post-room-build dispatch must succeed");

    assert_eq!(
        game.public.players[1].supply.food,
        before_food + 1,
        "E049-like rule: owner gains 1 food after any player builds a wood room"
    );
}

#[test]
fn owner_rule_fires_only_when_other_player_builds() {
    let mut game = Game::new(Config::default());
    let mut rule = twibil_rule(0);
    rule.audience = EventAudience::OtherPlayersOnly;
    register_room_renovation_trigger(&mut game.public.players[0], rule);

    let before = game.public.players[0].clone();
    let before_food = game.public.players[0].supply.food;

    // Actor (seat 0) builds a wood room; OtherPlayersOnly must NOT fire.
    game.public.players[0].farm[1].tile = Tile::Room;
    game.dispatch_room_build_rewards(0, &before)
        .expect("dispatch must succeed");
    assert_eq!(game.public.players[0].supply.food, before_food);

    // Now seat 0 (unchanged) and seat 1 builds a wood room: rule fires.
    let before = game.public.players[1].clone();
    let before_food = game.public.players[0].supply.food;
    game.public.players[1].farm[1].tile = Tile::Room;
    game.dispatch_room_build_rewards(1, &before)
        .expect("dispatch must succeed");
    assert_eq!(game.public.players[0].supply.food, before_food + 1);
}

#[test]
fn optional_follow_up_is_never_auto_applied() {
    let mut game = Game::new(Config::default());
    let mut rule = twibil_rule(1);
    rule.optional = true;
    register_room_renovation_trigger(&mut game.public.players[1], rule);

    let before = game.public.players[0].clone();
    let before_food = game.public.players[1].supply.food;

    game.public.players[0].farm[1].tile = Tile::Room;
    game.dispatch_room_build_rewards(0, &before)
        .expect("dispatch must succeed");

    assert_eq!(
        game.public.players[1].supply.food, before_food,
        "optional follow-up must be deferred, never auto-applied"
    );
}

#[test]
fn clay_and_stone_rooms_do_not_match_wood_only_rule() {
    let mut game = Game::new(Config::default());
    register_room_renovation_trigger(&mut game.public.players[1], twibil_rule(1));

    let before = game.public.players[0].clone();
    // Switch the actor to a clay house; the rule only matches wood rooms.
    game.public.players[0].house = House::Clay;
    game.public.players[0].farm[1].tile = Tile::Room;
    let before_food = game.public.players[1].supply.food;

    game.dispatch_room_build_rewards(0, &before)
        .expect("dispatch must succeed");

    assert_eq!(game.public.players[1].supply.food, before_food);
}

#[test]
fn no_room_built_means_no_reaction() {
    let mut game = Game::new(Config::default());
    register_room_renovation_trigger(&mut game.public.players[1], twibil_rule(1));

    let before = game.public.players[0].clone();
    let before_food = game.public.players[1].supply.food;

    // Actor does nothing; no new room built.
    game.dispatch_room_build_rewards(0, &before)
        .expect("dispatch must succeed");

    assert_eq!(game.public.players[1].supply.food, before_food);
}

#[test]
fn per_room_frequency_scales_gain_per_room() {
    let mut game = Game::new(Config::default());
    let mut rule = twibil_rule(1);
    rule.frequency = TriggerFrequency::PerRoomBuilt;
    rule.follow_up = OptionalFollowUpKind::GainResources {
        resources: vec![(Good::Food, 1)],
    };
    register_room_renovation_trigger(&mut game.public.players[1], rule);

    let before = game.public.players[0].clone();
    let before_food = game.public.players[1].supply.food;

    // Actor builds two wood rooms in one action.
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].farm[2].tile = Tile::Room;

    game.dispatch_room_build_rewards(0, &before)
        .expect("dispatch must succeed");

    assert_eq!(
        game.public.players[1].supply.food,
        before_food + 2,
        "PerRoomBuilt rule grants 1 food per wood room built"
    );
}
