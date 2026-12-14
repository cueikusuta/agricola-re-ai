//! End-to-end tests for the `operation: renovate` foundation (`CardEffect::OnPlayRenovate`,
//! `RenovateCost`, `PendingKind::Renovate`, `CardRequirement::HouseIs`,
//! `CardRequirement::ExactRoomCount`) and solo-unlock card A013 Renovation Company.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination, RenovateCost,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{House, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn card_set_with_a013() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("2p verified basic card set");
    let a013 = verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A013")
        .expect("A013 must be defined in verified_band_a_cards");
    set.definitions.push(a013);
    set
}

/// Move `card_id` into `player`'s hand while preserving the exact card-partition
/// invariant across `hands`, `undealt`, and `played_cards`.
fn move_to_hand(game: &mut Game, player: usize, card_id: &str) {
    if game.cards.hands[player].iter().any(|id| id == card_id) {
        return;
    }
    if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
        let id = game.cards.undealt.remove(pos);
        game.cards.hands[player].push(id);
        return;
    }
    for (other, hand) in game.cards.hands.iter_mut().enumerate() {
        if other == player {
            continue;
        }
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            let id = hand.remove(pos);
            game.cards.hands[player].push(id);
            return;
        }
    }
    panic!("card {card_id} not found in undealt or any player hand");
}

/// Move `card_id` into `player`'s played area while preserving card-partition
/// integrity.
fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    move_to_hand(game, player, card_id);
    game.cards.hands[player].retain(|id| id != card_id);
    game.public.players[player]
        .played_cards
        .push(card_id.to_owned());
}

fn setup_game_with_hand(set: CardSet, seed: u64, hand_cards: &[&str]) -> Game {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game creation should succeed");
    game.public.active_player = 0;
    for card_id in hand_cards {
        move_to_hand(&mut game, 0, card_id);
    }
    game
}

fn play_minor_action(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_owned(),
        },
    }
}

#[test]
fn a013_normal_confirms_free_renovation_after_gaining_three_clay() {
    let set = card_set_with_a013();
    // Find a natural seed where seat 0 is dealt A013 so full save_json / load_json
    // replay verification works from turn 0 with zero state mutation.
    let (mut game, owner) = (0..64)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            let g = Game::with_cards(config, set.clone()).ok()?;
            let owner = g
                .cards
                .hands
                .iter()
                .position(|h| h.iter().any(|id| id == "A013"))?;
            Some((g, owner))
        })
        .expect("A013 should be dealt in at least one seed");

    // Round 1: owner takes Forest (3 wood), opponent takes DayLaborer,
    // owner takes ReedBank, opponent takes ClayPit.
    // Round 2: owner takes Forest (3 more wood -> 6 wood), opponent takes DayLaborer,
    // owner plays A013 on MeetingPlace (costs 4 wood, gains 3 clay, offers free renovate).
    let other_spaces_r1 = [Space::DayLaborer, Space::ClayPit];
    let mut other_idx = 0;
    let mut owner_wood_turns = 0;
    while game.public.round == 1 {
        let p = game.public.active_player;
        if p == owner {
            let space = if owner_wood_turns == 0 {
                owner_wood_turns += 1;
                Space::Forest
            } else {
                Space::GrainSeeds
            };
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        } else {
            let space = other_spaces_r1[other_idx];
            other_idx += 1;
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    // Round 2: get Forest again for owner so wood == 6 (>= 4), then play A013.
    let mut other_r2 = 0;
    let other_spaces_r2 = [Space::DayLaborer, Space::ClayPit];
    let mut owner_took_forest_r2 = false;
    let transition = loop {
        let p = game.public.active_player;
        if p == owner {
            if !owner_took_forest_r2 {
                owner_took_forest_r2 = true;
                game.apply(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                })
                .unwrap();
            } else {
                assert_eq!(game.public.players[owner].house, House::Wood);
                assert_eq!(game.public.players[owner].rooms(), 2);
                assert_eq!(game.public.players[owner].supply.clay, 0);
                assert_eq!(game.public.players[owner].supply.reed, 0);
                break game
                    .apply_with_decisions(play_minor_action("A013"))
                    .expect("playing A013 should pause for optional renovation");
            }
        } else {
            let space = other_spaces_r2[other_r2];
            other_r2 += 1;
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    };

    let pending = match transition {
        Transition::Paused(pending) => pending,
        Transition::Completed => panic!("expected PendingKind::Renovate pause"),
    };
    assert_eq!(pending.player, owner);
    assert_eq!(
        pending.kind,
        PendingKind::Renovate {
            source_card: "A013".to_owned(),
            cost: RenovateCost::FreeBuildingResources,
            target_house: None,
        }
    );
    // Mid-action state: 4 wood paid (6 -> 2), 3 clay gained, still Wood until confirmed.
    assert_eq!(game.public.players[owner].supply.wood, 2);
    assert_eq!(game.public.players[owner].supply.clay, 3);
    assert_eq!(game.public.players[owner].supply.reed, 0);
    assert_eq!(game.public.players[owner].house, House::Wood);

    // Save/load round-trip while paused must preserve the state hash and replay cleanly.
    let saved = game.save_json().expect("save paused game");
    let mut restored = Game::load_json(&saved).expect("load paused game");
    assert_eq!(restored.state_hash(), game.state_hash());

    let done = restored
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .expect("confirming A013 renovation should succeed");
    assert_eq!(done, Transition::Completed);
    assert_eq!(restored.public.players[owner].house, House::Clay);
    assert_eq!(restored.public.players[owner].supply.clay, 3);
    assert_eq!(restored.public.players[owner].supply.reed, 0);
    assert_eq!(restored.public.players[owner].supply.wood, 2);
    assert!(restored.public.players[owner]
        .played_cards
        .iter()
        .any(|c| c == "A013"));
    restored.validate().expect("final state must be valid");

    // Post-resolution save/load must also replay cleanly.
    let saved_after = restored.save_json().expect("save resolved game");
    let reloaded_after = Game::load_json(&saved_after).expect("reload resolved game");
    assert_eq!(reloaded_after.state_hash(), restored.state_hash());
}

#[test]
fn a013_decline_keeps_wooden_house_and_three_clay() {
    let set = card_set_with_a013();
    let mut game = setup_game_with_hand(set, 7, &["A013"]);
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.clay = 0;

    let transition = game
        .apply_with_decisions(play_minor_action("A013"))
        .expect("playing A013 should pause");
    assert!(matches!(transition, Transition::Paused(_)));

    let done = game
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: false })
        .expect("declining A013 renovation should succeed");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.clay, 3);
    assert_eq!(game.public.players[0].supply.wood, 0);
    game.validate().expect("final state must be valid");
}

#[test]
fn a013_headless_apply_auto_renovates_and_replays_cleanly() {
    let set = card_set_with_a013();
    let mut game = setup_game_with_hand(set, 11, &["A013"]);
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.clay = 0;
    game.public.players[0].supply.reed = 0;

    // One-shot apply uses default_resolution (confirmed: true) and logs both
    // the work event and the pending_resolution event.
    game.apply(play_minor_action("A013"))
        .expect("headless apply of A013 should succeed");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 3);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.pending.is_none());
    game.validate().expect("headless final state must be valid");
    assert!(
        game.log
            .events
            .iter()
            .any(|e| e.kind == "pending_resolution"),
        "headless apply must log pending_resolution for replay integrity"
    );
}

#[test]
fn a013_prerequisites_require_wooden_house_and_exactly_two_rooms() {
    let set = card_set_with_a013();

    // Already Clay house -> rejected.
    let mut clay_game = setup_game_with_hand(set.clone(), 7, &["A013"]);
    clay_game.public.players[0].supply.wood = 4;
    clay_game.public.players[0].house = House::Clay;
    assert!(
        clay_game.apply(play_minor_action("A013")).is_err(),
        "A013 must reject non-wooden house"
    );

    // 3 rooms (wood house) -> rejected.
    let mut three_room_game = setup_game_with_hand(set, 7, &["A013"]);
    three_room_game.public.players[0].supply.wood = 4;
    three_room_game.public.players[0].farm[2].tile = Tile::Room;
    assert_eq!(three_room_game.public.players[0].rooms(), 3);
    assert!(
        three_room_game.apply(play_minor_action("A013")).is_err(),
        "A013 must reject house with 3 rooms"
    );
}

#[test]
fn a013_renovation_triggers_after_renovation_cards_only_when_confirmed() {
    let set = card_set_with_a013();

    // Confirming A013 renovation triggers D081 Roof Ladder (+1 stone after renovation).
    let mut confirm_game = setup_game_with_hand(set.clone(), 7, &["A013"]);
    move_to_played(&mut confirm_game, 0, "D081");
    confirm_game.public.players[0].supply.wood = 4;
    confirm_game.public.players[0].supply.stone = 0;
    let t = confirm_game
        .apply_with_decisions(play_minor_action("A013"))
        .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    confirm_game
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .unwrap();
    assert_eq!(confirm_game.public.players[0].house, House::Clay);
    assert_eq!(
        confirm_game.public.players[0].supply.stone, 1,
        "D081 must award 1 stone when A013 renovation is confirmed"
    );
    confirm_game.validate().expect("valid state after D081");

    // Declining A013 renovation must NOT trigger D081.
    let mut decline_game = setup_game_with_hand(set, 7, &["A013"]);
    move_to_played(&mut decline_game, 0, "D081");
    decline_game.public.players[0].supply.wood = 4;
    decline_game.public.players[0].supply.stone = 0;
    let t = decline_game
        .apply_with_decisions(play_minor_action("A013"))
        .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    decline_game
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: false })
        .unwrap();
    assert_eq!(decline_game.public.players[0].house, House::Wood);
    assert_eq!(
        decline_game.public.players[0].supply.stone, 0,
        "D081 must NOT fire when A013 renovation is declined"
    );
    decline_game.validate().expect("valid state after decline");
}

#[test]
fn renovate_cost_modes_normal_and_discount_one_building_resource() {
    let mandatory_normal = CardDefinition {
        use_limit: None,
        id: "T_REN_NORM".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayRenovate {
            cost: RenovateCost::Normal,
            optional: false,
            target_house: None,
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let optional_discount = CardDefinition {
        use_limit: None,
        id: "T_REN_DISC".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayRenovate {
            cost: RenovateCost::DiscountOneBuildingResource,
            optional: true,
            target_house: Some(House::Clay),
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut set = verified_basic_card_set(2).expect("2p verified basic card set");
    set.definitions.push(mandatory_normal);
    set.definitions.push(optional_discount);

    // Mandatory normal renovation fails cleanly when resources are insufficient.
    let mut fail_game = setup_game_with_hand(set.clone(), 7, &["T_REN_NORM"]);
    fail_game.public.players[0].supply.clay = 1;
    fail_game.public.players[0].supply.reed = 1;
    assert!(fail_game.apply(play_minor_action("T_REN_NORM")).is_err());
    assert_eq!(fail_game.public.players[0].house, House::Wood);

    // Mandatory normal renovation succeeds with 2 clay + 1 reed for a 2-room wood house.
    let mut ok_game = setup_game_with_hand(set.clone(), 7, &["T_REN_NORM"]);
    ok_game.public.players[0].supply.clay = 2;
    ok_game.public.players[0].supply.reed = 1;
    ok_game.apply(play_minor_action("T_REN_NORM")).unwrap();
    assert_eq!(ok_game.public.players[0].house, House::Clay);
    assert_eq!(ok_game.public.players[0].supply.clay, 0);
    assert_eq!(ok_game.public.players[0].supply.reed, 0);

    // DiscountOneBuildingResource: 1 clay + 1 reed suffices (1 clay discounted).
    let mut disc_clay = setup_game_with_hand(set.clone(), 7, &["T_REN_DISC"]);
    disc_clay.public.players[0].supply.clay = 1;
    disc_clay.public.players[0].supply.reed = 1;
    disc_clay.apply(play_minor_action("T_REN_DISC")).unwrap();
    assert_eq!(disc_clay.public.players[0].house, House::Clay);
    assert_eq!(disc_clay.public.players[0].supply.clay, 0);
    assert_eq!(disc_clay.public.players[0].supply.reed, 0);

    // DiscountOneBuildingResource: 2 clay + 0 reed also suffices (1 reed discounted).
    let mut disc_reed = setup_game_with_hand(set.clone(), 7, &["T_REN_DISC"]);
    disc_reed.public.players[0].supply.clay = 2;
    disc_reed.public.players[0].supply.reed = 0;
    disc_reed.apply(play_minor_action("T_REN_DISC")).unwrap();
    assert_eq!(disc_reed.public.players[0].house, House::Clay);
    assert_eq!(disc_reed.public.players[0].supply.clay, 0);
    assert_eq!(disc_reed.public.players[0].supply.reed, 0);

    // target_house: Some(House::Clay) does not offer renovation when already Clay.
    let mut already_clay = setup_game_with_hand(set, 7, &["T_REN_DISC"]);
    already_clay.public.players[0].house = House::Clay;
    already_clay.public.players[0].supply.stone = 5;
    already_clay.public.players[0].supply.reed = 5;
    let t = already_clay
        .apply_with_decisions(play_minor_action("T_REN_DISC"))
        .unwrap();
    assert_eq!(t, Transition::Completed);
    assert_eq!(already_clay.public.players[0].house, House::Clay);
}
