//! End-to-end tests for the housing & renovation exceptions foundation
//! (`docs/vocab-design/housing-and-renovation-exceptions.md`):
//! - D-1: `PassiveRule::ForbidRenovation` + `Player.renovation_forbidden`
//! - D-3: `Player::housing_capacity()` unified across family growth checks
//! - D-4: `PassiveRule::CardHousingLatch` + `Player.card_housing_latches`

use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PassiveRule,
    PostPlayDestination, RenovateCost,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, House, Player, RoundCard, Space, Tile};
use agricola_re_ai::score::score;
use agricola_re_ai::Game;

fn game_with_extra_cards(seed: u64, extra: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("2p verified basic card set")
        .definitions;
    for card in extra {
        if !definitions.iter().any(|existing| existing.id == card.id) {
            definitions.push(card);
        }
    }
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

fn forbid_renovation_card(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ForbidRenovation,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn card_housing_latch_card(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::CardHousingLatch,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[test]
fn forbid_renovation_blocks_wood_to_clay_and_clay_to_stone() {
    let mut game = game_with_extra_cards(11, vec![forbid_renovation_card("T_NO_RENOV")]);
    ensure_in_hand(&mut game, 0, "T_NO_RENOV");
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);

    // Give player 0 ample resources to renovate Wood -> Clay.
    game.public.players[0].supply.clay = 10;
    game.public.players[0].supply.stone = 10;
    game.public.players[0].supply.reed = 5;
    assert!(
        game.legal_spaces().contains(&Space::HouseRedevelopment),
        "before playing ForbidRenovation, HouseRedevelopment should be legal"
    );

    // Play the ForbidRenovation card via MeetingPlace.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_NO_RENOV".to_owned(),
        },
    })
    .expect("playing ForbidRenovation card should succeed");
    assert!(game.public.players[0].renovation_forbidden);

    // Switch back to player 0 for the renovation check (Wood -> Clay).
    game.public.active_player = 0;
    assert!(
        !game.legal_spaces().contains(&Space::HouseRedevelopment),
        "HouseRedevelopment must be excluded from legal_spaces once renovation is forbidden"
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
        .expect_err("Wood -> Clay renovation must be rejected");
    assert!(
        err.contains("renovation") || err.contains("legal") || err.contains("forbid"),
        "unexpected error: {err}"
    );
    assert_eq!(game.public.players[0].house, House::Wood);

    // Also verify Clay -> Stone and FarmRedevelopment are blocked.
    game.public.players[0].house = House::Clay;
    reveal_round_card(&mut game, RoundCard::FarmRedevelopment);
    assert!(
        !game.legal_spaces().contains(&Space::FarmRedevelopment),
        "FarmRedevelopment must be excluded when renovation is forbidden"
    );
    assert!(game
        .apply(Action {
            space: Space::FarmRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .is_err());
    assert_eq!(game.public.players[0].house, House::Clay);
}

#[test]
fn forbid_renovation_overrides_conservator_wood_to_stone() {
    let mut game = game_with_extra_cards(12, vec![forbid_renovation_card("T_NO_RENOV")]);
    ensure_in_hand(&mut game, 0, "T_NO_RENOV");
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);

    game.public.players[0].has_conservator = true;
    game.public.players[0].supply.stone = 10;
    game.public.players[0].supply.reed = 5;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_NO_RENOV".to_owned(),
        },
    })
    .expect("play should succeed");

    game.public.active_player = 0;
    assert!(
        !game.legal_spaces().contains(&Space::HouseRedevelopment),
        "ForbidRenovation must block Conservator Wood -> Stone direct renovation"
    );
    assert!(game
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .is_err());
    assert_eq!(game.public.players[0].house, House::Wood);
}

#[test]
fn forbid_renovation_blocks_card_driven_renovate_operation() {
    let forced_clay_renovate = CardDefinition {
        use_limit: None,
        id: "T_CARD_RENOV".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayRenovate {
            cost: RenovateCost::Normal,
            optional: false,
            target_house: Some(House::Clay),
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = game_with_extra_cards(
        13,
        vec![forbid_renovation_card("T_NO_RENOV"), forced_clay_renovate],
    );
    ensure_in_hand(&mut game, 0, "T_NO_RENOV");
    ensure_in_hand(&mut game, 0, "T_CARD_RENOV");

    game.public.players[0].supply.clay = 10;
    game.public.players[0].supply.reed = 5;
    game.public.players[0].renovation_forbidden = true;

    let err = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "T_CARD_RENOV".to_owned(),
            },
        })
        .expect_err("card-driven OnPlayRenovate with explicit target_house must be blocked");
    assert!(
        err.contains("renovat") || err.contains("forbid"),
        "unexpected error: {err}"
    );
    assert_eq!(game.public.players[0].house, House::Wood);
}

#[test]
fn forbid_renovation_still_allows_building_rooms() {
    let mut game = game_with_extra_cards(14, vec![forbid_renovation_card("T_NO_RENOV")]);
    game.public.players[0].renovation_forbidden = true;
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;

    assert!(
        game.legal_spaces().contains(&Space::FarmExpansion),
        "building rooms must remain legal when renovation is forbidden"
    );
    // Cell 1 is adjacent to the initial room at cell 0 and is empty.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("building a wooden room must succeed even when renovation is forbidden");
    assert_eq!(game.public.players[0].rooms(), 3);
}

#[test]
fn housing_capacity_and_card_housing_latch_work_across_family_growth_and_scoring() {
    let mut game = game_with_extra_cards(15, vec![card_housing_latch_card("T_LATCH")]);
    ensure_in_hand(&mut game, 0, "T_LATCH");
    reveal_round_card(&mut game, RoundCard::FamilyGrowthWithRoom);

    // Initially: 2 rooms, 2 family members -> FamilyGrowthWithRoom is not legal.
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].housing_capacity(), 2);
    assert!(
        !game.legal_spaces().contains(&Space::FamilyGrowthWithRoom),
        "without extra housing, 2-room / 2-family player cannot take FamilyGrowthWithRoom"
    );

    // Playing a CardHousingLatch card grants +1 housing capacity without changing room count.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_LATCH".to_owned(),
        },
    })
    .expect("playing CardHousingLatch card should succeed");

    game.public.active_player = 0;
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].housing_capacity(), 3);
    assert!(
        game.legal_spaces().contains(&Space::FamilyGrowthWithRoom),
        "with CardHousingLatch active, FamilyGrowthWithRoom must be legal"
    );

    // Idempotency: granting the same card latch twice must not stack capacity.
    game.public.players[0].grant_card_housing("T_LATCH");
    assert_eq!(game.public.players[0].housing_capacity(), 3);

    // Room scoring is unaffected by card housing latches.
    let base_player = Player::new(0, 0);
    let mut latched_player = Player::new(0, 0);
    latched_player.grant_card_housing("T_LATCH");
    assert_eq!(score(&base_player), score(&latched_player));
    assert_eq!(score(&base_player).total, score(&latched_player).total);

    // Grow family using the card housing slot.
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .expect("FamilyGrowthWithRoom should succeed with card housing slot");
    assert_eq!(game.public.players[0].family, 3);

    // Revoking the latch drops capacity back to 2; second revoke returns false.
    assert!(game.public.players[0].revoke_card_housing("T_LATCH"));
    assert!(!game.public.players[0].revoke_card_housing("T_LATCH"));
    assert_eq!(game.public.players[0].housing_capacity(), 2);
}

#[test]
fn housing_capacity_combines_rooms_extra_homekeeper_and_latches() {
    let mut p = Player::new(0, 0);
    assert_eq!(p.housing_capacity(), 2);

    p.extra_housing = 1;
    assert_eq!(p.housing_capacity(), 3);

    // Homekeeper adds +1 only when player has a clay/stone room adjacent to
    // both a field and a pasture. Without that layout, no bonus.
    p.has_homekeeper = true;
    assert_eq!(p.housing_capacity(), 3);
    p.house = House::Clay;
    assert_eq!(p.housing_capacity(), 3);

    // Set up homekeeper layout: room at cell 1, field at cell 2, pasture at cell 6.
    // Cell 1 is adjacent to cell 0 (existing room), cell 2, and cell 6.
    p.farm[1].tile = Tile::Room;
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[6].tile = Tile::Pasture { id: 1 };
    // rooms() = 3 (cells 0, 1, 5), extra_housing = 1, homekeeper = 1 → total = 5
    assert_eq!(p.housing_capacity(), 5);

    p.grant_card_housing("CARD_A");
    p.grant_card_housing("CARD_B");
    // rooms() = 3, extra_housing = 1, homekeeper = 1, latches = 2 → total = 7
    assert_eq!(p.housing_capacity(), 7);
}

#[test]
fn serde_roundtrip_omits_defaults_and_preserves_non_defaults() {
    let default_player = Player::new(0, 0);
    let default_json = serde_json::to_string(&default_player).expect("serialize default player");
    assert!(!default_json.contains("renovation_forbidden"));
    assert!(!default_json.contains("card_housing_latches"));

    let mut modified = Player::new(0, 0);
    modified.renovation_forbidden = true;
    modified.grant_card_housing("T_LATCH");
    let modified_json = serde_json::to_string(&modified).expect("serialize modified player");
    let decoded: Player = serde_json::from_str(&modified_json).expect("deserialize player");
    assert!(decoded.renovation_forbidden);
    assert!(decoded.card_housing_latches.contains("T_LATCH"));
    assert_eq!(decoded.housing_capacity(), 3);
}
