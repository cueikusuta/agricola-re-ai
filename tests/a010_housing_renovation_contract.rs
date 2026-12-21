//! A010 板張りの小屋 (Wooden Shed) vocab contract — Issue #2276 (旧Issue #2205 分割 1/2)
//!
//! Scope (issue): the housing-capacity and renovation-eligibility decision path and
//! its tests. The A010 card definition itself is NOT registered in this change.
//!
//! Contract (per `data/bga-card-specs/A010.json` + `data/bga-card-tests/A010.json`):
//! - +1 person housing capacity contributed by the card without changing room count /
//!   room scoring (`housing_capacity: 3` with 2 rooms).
//! - After playing the card, renovation is no longer allowed
//!   (`renovation_allowed: false`) — enforced at the shared renovation gate.
//! - Normal room building is unaffected: building rooms raises capacity by exactly the
//!   number of rooms and does NOT double-apply the card latch.
//!
//! OSS / official reference consultation (recorded during implementation):
//! - Official rule book (Lookout GmbH, 2016 revised edition): https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
//!   Rooms = family capacity; renovation is all-or-nothing ("You can only ever renovate a
//!   complete hut"). Adopted: a single capacity derivation and a single renovation gate.
//! - Third-party rule summary: https://pedia.games/en/games/agricola/rules/agricola-lookout-team ("Renovation — Rebuilding the whole house at once")
//!   and https://lehi-innovation.github.io/boardgame-rules/rules/agricola/ (Building Actions: "Renovate: Upgrade house material"; "Build Rooms: extend your house").
//! - Fan-made full-card implementation (cross-check only, NOT authoritative):
//!   https://github.com/titanxxh/open-agricola — rooms/capacity are player-board derived
//!   values while renovation is a whole-house action. Same separation as this repo.
//! - https://github.com/e2crawfo/agricola — work-in-progress AI-training implementation;
//!   uses separate components for house materials, not a unified "capacity" object.
//!
//! Adopted: (a) capacity derived from `rooms()` + explicit extra slots (extra_housing /
//! homekeeper / card latch) in ONE definition (`Player::housing_capacity`), (b) renovation
//! prohibition enforced in ONE gate (`renovation_target`) so legality / execution /
//! evaluation stay consistent, (c) room building and renovation stay distinct rules.
//! Not adopted (with reason): (a) a flat `max_family` second capacity source (the official
//! rules derive capacity from rooms; duplicating it would drift), (b) per-card-key
//! dedicated `Player` boolean fields for latches (violates the idempotency/serde-default
//! pattern — use `card_housing_latches: BTreeSet<String>` instead), (c) treating the
//! card latch as room scoring (rooms must stay 2 for scoring; the latch is capacity only).

use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PassiveRule,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, House, RoundCard, Space};
use agricola_re_ai::Game;

fn game_with_a010_like_card(seed: u64) -> Game {
    let definitions_base = verified_basic_card_set(2).expect("2p verified basic card set");
    let mut definitions = definitions_base.definitions;
    let a010_like = CardDefinition {
        use_limit: None,
        id: "T_A010_LIKE".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Passive {
                rule: PassiveRule::ForbidRenovation,
            },
            CardEffect::Passive {
                rule: PassiveRule::CardHousingLatch,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    };
    definitions.retain(|c| c.id != "T_A010_LIKE");
    definitions.push(a010_like);
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, CardSet { definitions }).expect("game creation");
    game.public.active_player = 0;
    game
}

fn ensure_in_hand(game: &mut Game, player: usize, card_id: &str) {
    if game.cards.hands[player].iter().any(|c| c == card_id) {
        return;
    }
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != card_id);
    }
    game.cards.undealt.retain(|c| c != card_id);
    for p in &mut game.public.players {
        p.played_cards.retain(|c| c != card_id);
    }
    game.cards.hands[player].push(card_id.to_owned());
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

fn play_a010_like_card(game: &mut Game) {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_A010_LIKE".to_owned(),
        },
    })
    .expect("playing the A010-like card should succeed");
    game.public.active_player = 0;
}

#[test]
fn a010_contract_adds_one_person_housing_capacity() {
    let mut game = game_with_a010_like_card(42);
    ensure_in_hand(&mut game, 0, "T_A010_LIKE");

    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].housing_capacity(), 2);

    play_a010_like_card(&mut game);

    let player = &game.public.players[0];
    assert_eq!(player.rooms(), 2, "rooms must not change from the card");
    assert_eq!(
        player.housing_capacity(),
        3,
        "card latch must add exactly one person housing slot"
    );
    assert!(
        player.renovation_forbidden,
        "A010-like card must latch renovation forbidding"
    );
}

#[test]
fn a010_contract_blocks_renovation() {
    let mut game = game_with_a010_like_card(43);
    ensure_in_hand(&mut game, 0, "T_A010_LIKE");
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);

    game.public.players[0].supply.clay = 10;
    game.public.players[0].supply.stone = 10;
    game.public.players[0].supply.reed = 5;

    assert!(
        game.legal_spaces().contains(&Space::HouseRedevelopment),
        "before playing the card, HouseRedevelopment should be legal"
    );

    play_a010_like_card(&mut game);

    assert!(
        !game.legal_spaces().contains(&Space::HouseRedevelopment),
        "after the A010-like card, HouseRedevelopment must not be legal"
    );

    let err = game
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect_err("wood -> clay renovation must be rejected after the A010-like card");
    assert!(
        err.contains("renovat") || err.contains("legal") || err.contains("forbid"),
        "unexpected error: {err}"
    );
    assert_eq!(game.public.players[0].house, House::Wood);
}

#[test]
fn a010_normal_room_building_does_not_change_card_latch_capacity() {
    let mut game = game_with_a010_like_card(44);
    ensure_in_hand(&mut game, 0, "T_A010_LIKE");

    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 4;

    // Baseline before playing the card: capacity tracks rooms only.
    let rooms_before = game.public.players[0].rooms();
    assert_eq!(rooms_before, 2);
    assert_eq!(game.public.players[0].housing_capacity(), 2);

    play_a010_like_card(&mut game);
    // Latch is active: capacity = rooms (2) + latch (1) = 3.
    assert_eq!(game.public.players[0].housing_capacity(), 3);

    // Normal room building must not double-apply the latch: capacity must rise
    // by exactly the number of rooms, and the latch contribution stays +1.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("building a wooden room must succeed after the A010-like card");

    let player = &game.public.players[0];
    assert_eq!(
        player.rooms(),
        3,
        "room count must increase by the built room"
    );
    assert_eq!(
        player.housing_capacity(),
        4,
        "capacity must be 3 rooms + 1 card latch (not 3 + 2)"
    );
}

#[test]
fn a010_normal_room_building_without_card_keeps_capacity_room_per_room() {
    let mut game = game_with_a010_like_card(45);
    // Do NOT play the card; only normal room building.
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 4;

    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].housing_capacity(), 2);

    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("building a wooden room must succeed");

    let player = &game.public.players[0];
    assert_eq!(player.rooms(), 3);
    assert_eq!(
        player.housing_capacity(),
        3,
        "without any card latch, capacity must equal room count"
    );
    assert!(
        !player.card_housing_latches.contains("T_A010_LIKE"),
        "normal room building must not latch anything"
    );
}
