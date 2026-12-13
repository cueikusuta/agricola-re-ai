//! End-to-end tests for the `predicate: other_player_only` foundation
//! (`AfterOtherPlayerWorkerGain`, `AfterOtherPlayerWorkerOptionalExchange`,
//! `AfterOtherPlayerRenovationGain`, `OnPlayGainIfPlayerCount`) and the
//! implemented cards:
//! - A160 リュート奏者 (Lutenist): 4p occupation; when another player uses
//!   Traveling Players, owner gains 1 food + 1 wood and may buy 1 vegetable
//!   for 2 food.
//! - C144 葦屋根の改装業者 (Reed Roof Renovator): 3-4p occupation; when another
//!   player renovates, owner gains 1 reed; in a 3p game, gains 1 reed on play.

use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_c_cards, verified_basic_card_set,
    CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{House, Improvement, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn dummy_cards(players: usize, extra: Vec<CardDefinition>) -> CardSet {
    let mut definitions = extra;
    let occ_have = definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count();
    let min_have = definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count();
    let need = players * 7;
    for i in occ_have..need {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("DUMMY_OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
        });
    }
    for i in min_have..need {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("DUMMY_MIN_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions }
}

fn find_a160() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A160")
        .expect("A160 must be in verified_band_a_cards")
}

fn find_c144() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C144")
        .expect("C144 must be in verified_band_c_cards")
}

fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if game.public.revealed.contains(&card) {
        return;
    }
    game.hidden_round_deck.retain(|&c| c != card);
    game.public.revealed.push(card);
    game.public.round = game.public.revealed.len() as u8;
}

fn setup_game_with_card_in_play(
    players: usize,
    card: CardDefinition,
    owner: usize,
    active: usize,
) -> (Config, CardSet, Game) {
    let config = Config {
        players,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let card_id = card.id.clone();
    let set = dummy_cards(players, vec![card]);
    let mut game = Game::with_cards(config.clone(), set.clone()).expect("game init");
    // Remove card from whichever hand it was dealt to and place it in owner's played_cards.
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != &card_id);
    }
    game.public.players[owner].played_cards.push(card_id);
    game.public.active_player = active;
    (config, set, game)
}

// ============================================================================
// A160 リュート奏者 (Lutenist)
// ============================================================================

#[test]
fn a160_other_player_traveling_players_normal_gain_no_pause_when_under_two_food() {
    // Contract A160-normal: setup food=0, wood=0 -> other player uses Traveling Players
    // -> owner gains +1 food, +1 wood; since owner only has 1 food (< 2), no pause.
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 1, 0);
    game.public.players[1].supply.food = 0;
    game.public.players[1].supply.wood = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("apply_with_decisions should succeed");

    assert!(
        matches!(transition, Transition::Completed),
        "owner has only 1 food after +1 food, so optional 2-food buy must not pause"
    );
    assert_eq!(game.public.players[1].supply.food, 1);
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.vegetable, 0);
}

#[test]
fn a160_other_player_traveling_players_confirm_buy_vegetable() {
    // Contract A160-buy: setup food=3 -> other player uses Traveling Players
    // -> owner gains +1 food (+1 wood) -> pays 2 food for 1 vegetable ->
    // net food_delta = -1 (food=2), wood_delta = +1, vegetable_delta = +1.
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 1, 0);
    game.public.players[1].supply.food = 3;
    game.public.players[1].supply.wood = 0;
    game.public.players[1].supply.vegetable = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("apply_with_decisions should pause for owner's optional vegetable buy");

    let Transition::Paused(pending) = transition else {
        panic!("expected Transition::Paused for A160 optional exchange");
    };
    assert_eq!(
        pending.player, 1,
        "decision_owner must be the A160 card owner (player 1), not the actor (player 0)"
    );
    assert!(matches!(
        pending.kind,
        PendingKind::Custom { ref source_card, .. } if source_card == "A160"
    ));
    // Mandatory gain (+1 food, +1 wood) already applied before optional exchange.
    assert_eq!(game.public.players[1].supply.food, 4);
    assert_eq!(game.public.players[1].supply.wood, 1);

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming A160 optional exchange should succeed");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(game.public.players[1].supply.food, 2);
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.vegetable, 1);
    assert!(game.public.used.contains(&Space::TravelingPlayers));
    assert_eq!(game.public.workers_placed[0], 1);
    assert_eq!(game.public.active_player, 1);
}

#[test]
fn a160_other_player_traveling_players_can_spend_newly_gained_food() {
    // Owner starts with 1 food; +1 food from A160 brings food to 2, enabling the 2-food buy.
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 2, 0);
    game.public.players[2].supply.food = 1;
    game.public.players[2].supply.wood = 0;
    game.public.players[2].supply.vegetable = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("should pause");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause when owner reaches 2 food via A160's mandatory +1 food");
    };
    assert_eq!(pending.player, 2);

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("resume should succeed");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(game.public.players[2].supply.food, 0);
    assert_eq!(game.public.players[2].supply.wood, 1);
    assert_eq!(game.public.players[2].supply.vegetable, 1);
}

#[test]
fn a160_other_player_traveling_players_decline_buy_vegetable() {
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 1, 0);
    game.public.players[1].supply.food = 3;
    game.public.players[1].supply.wood = 0;
    game.public.players[1].supply.vegetable = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("should pause");
    assert!(matches!(transition, Transition::Paused(_)));

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining A160 optional exchange should succeed");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(game.public.players[1].supply.food, 4);
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.vegetable, 0);
}

#[test]
fn a160_owner_uses_traveling_players_does_not_trigger() {
    // Contract A160-not-triggered: when the owner themselves uses Traveling Players,
    // A160 does NOT trigger (other_player_only).
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 0, 0);
    let tp_food = *game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .unwrap_or(&0);
    game.public.players[0].supply.food = 5;
    game.public.players[0].supply.wood = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("owner using Traveling Players should complete without A160 trigger");

    assert!(matches!(transition, Transition::Completed));
    assert_eq!(game.public.players[0].supply.food, 5 + tp_food);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
}

#[test]
fn a160_other_player_uses_other_space_does_not_trigger() {
    let (_config, _set, mut game) = setup_game_with_card_in_play(4, find_a160(), 1, 0);
    game.public.players[1].supply.food = 3;
    game.public.players[1].supply.wood = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("other space should not trigger A160");

    assert!(matches!(transition, Transition::Completed));
    assert_eq!(game.public.players[1].supply.food, 3);
    assert_eq!(game.public.players[1].supply.wood, 0);
}

#[test]
fn a160_requires_four_players_and_absent_from_2p_preset() {
    assert!(card_set_for_game(2, true).definition("A160").is_none());
    assert!(card_set_for_game(3, true).definition("A160").is_none());
    assert!(card_set_for_game(4, true).definition("A160").is_some());

    let preset_2p = verified_basic_card_set(2).expect("2p preset");
    assert!(
        preset_2p.definition("A160").is_none(),
        "A160 is 4p-only and must not be in verified_basic_card_set(2)"
    );
}

#[test]
fn a160_pause_resume_save_load_and_replay_preserve_state_hash() {
    let config = Config {
        players: 4,
        seed: 11,
        additional_action_space_enabled: false,
    };
    let set = dummy_cards(4, vec![find_a160()]);
    let mut game = Game::with_cards(config.clone(), set.clone()).expect("init");
    let owner = game
        .cards
        .hands
        .iter()
        .position(|h| h.iter().any(|id| id == "A160"))
        .expect("A160 dealt to some player");

    // Advance turns until it's `owner`'s turn, then play A160 on Lessons.
    let filler_spaces = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
    ];
    let mut filler_idx = 0;
    while game.public.active_player != owner {
        game.apply(Action {
            space: filler_spaces[filler_idx],
            detail: Detail::None,
        })
        .expect("filler work");
        filler_idx += 1;
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A160".into(),
        },
    })
    .expect("owner plays A160");

    // Next player is guaranteed != owner; player 0 starts with 2 food, players 1..3 start with 3.
    let actor = game.public.active_player;
    assert_ne!(actor, owner);
    let food_before = game.public.players[owner].supply.food;
    assert!(food_before >= 2);

    let t = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("TravelingPlayers should pause for A160 owner");
    assert!(matches!(t, Transition::Paused(_)));

    // Save/load while paused preserves hash.
    let saved_paused = game.save_json().expect("save paused");
    let restored_paused = Game::load_json(&saved_paused).expect("load paused");
    assert_eq!(restored_paused.state_hash(), game.state_hash());

    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("resume");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(game.public.players[owner].supply.food, food_before - 1);
    assert_eq!(game.public.players[owner].supply.wood, 1);
    assert_eq!(game.public.players[owner].supply.vegetable, 1);

    let saved = game.save_json().expect("save");
    let restored = Game::load_json(&saved).expect("load");
    assert_eq!(restored.state_hash(), game.state_hash());

    let replayed = Game::replay_with_cards(config, set, &game.log.events).expect("replay");
    assert_eq!(replayed.state_hash(), game.state_hash());
}

// ============================================================================
// C144 葦屋根の改装業者 (Reed Roof Renovator)
// ============================================================================

#[test]
fn c144_other_player_renovates_grants_owner_one_reed() {
    // Contract C144-other-renovation: when another player renovates (Wood->Clay
    // and Clay->Stone), C144's owner immediately gains 1 reed.
    let (_config, _set, mut game) = setup_game_with_card_in_play(3, find_c144(), 1, 0);
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);
    game.public.players[1].supply.reed = 0;

    // Actor (player 0) renovates Wood -> Clay (2 rooms -> 2 clay + 1 reed).
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("player 0 Wood->Clay renovation should succeed");

    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[1].supply.reed, 1,
        "C144 owner must gain 1 reed when another player renovates Wood->Clay"
    );

    // Also verify Clay -> Stone renovation by another player (player 2).
    reveal_round_card(&mut game, RoundCard::FarmRedevelopment);
    game.public.active_player = 2;
    game.public.players[2].house = House::Clay;
    game.public.players[2].supply.stone = 2;
    game.public.players[2].supply.reed = 1;

    game.apply(Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("player 2 Clay->Stone renovation should succeed");

    assert_eq!(game.public.players[2].house, House::Stone);
    assert_eq!(
        game.public.players[1].supply.reed, 2,
        "C144 owner must gain +1 reed when another player renovates Clay->Stone"
    );
}

#[test]
fn c144_owner_renovates_does_not_trigger() {
    // Contract C144-owner-renovation: when the owner themselves renovates,
    // C144 does NOT grant reed (other_player_only).
    let (_config, _set, mut game) = setup_game_with_card_in_play(3, find_c144(), 0, 0);
    reveal_round_card(&mut game, RoundCard::HouseRedevelopment);
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("owner renovation should succeed");

    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.reed, 0,
        "owner paid 1 reed for renovation and must gain 0 reed from own C144"
    );
}

#[test]
fn c144_other_player_major_improvement_without_renovation_does_not_trigger() {
    let (_config, _set, mut game) = setup_game_with_card_in_play(3, find_c144(), 1, 0);
    reveal_round_card(&mut game, RoundCard::MajorImprovement);
    game.public.players[0].supply.clay = 2;
    game.public.players[1].supply.reed = 0;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    })
    .expect("major improvement purchase should succeed");

    assert_eq!(
        game.public.players[1].supply.reed, 0,
        "buying a major improvement without renovating must not trigger C144"
    );
}

#[test]
fn c144_on_play_grants_reed_in_3p_and_zero_in_4p() {
    // Contract C144-three-player: playing C144 in a 3-player game grants +1 reed.
    let config_3p = Config {
        players: 3,
        seed: 5,
        additional_action_space_enabled: false,
    };
    let set_3p = dummy_cards(3, vec![find_c144()]);
    let mut game_3p = Game::with_cards(config_3p.clone(), set_3p.clone()).expect("3p init");
    let owner_3p = game_3p
        .cards
        .hands
        .iter()
        .position(|h| h.iter().any(|id| id == "C144"))
        .expect("C144 dealt in 3p");
    game_3p.public.active_player = owner_3p;
    game_3p.public.players[owner_3p].supply.reed = 0;

    game_3p
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C144".into(),
            },
        })
        .expect("play C144 in 3p");
    assert_eq!(
        game_3p.public.players[owner_3p].supply.reed, 1,
        "C144 must grant +1 reed on play in a 3-player game"
    );

    // Contract C144-two-or-four-player: playing C144 in a 4-player game grants 0 reed.
    let config_4p = Config {
        players: 4,
        seed: 5,
        additional_action_space_enabled: false,
    };
    let set_4p = dummy_cards(4, vec![find_c144()]);
    let mut game_4p = Game::with_cards(config_4p, set_4p).expect("4p init");
    let owner_4p = game_4p
        .cards
        .hands
        .iter()
        .position(|h| h.iter().any(|id| id == "C144"))
        .expect("C144 dealt in 4p");
    game_4p.public.active_player = owner_4p;
    game_4p.public.players[owner_4p].supply.reed = 0;

    game_4p
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C144".into(),
            },
        })
        .expect("play C144 in 4p");
    assert_eq!(
        game_4p.public.players[owner_4p].supply.reed, 0,
        "C144 must grant 0 reed on play in a 4-player game"
    );
}

#[test]
fn c144_requires_three_players_and_absent_from_2p_preset() {
    assert!(card_set_for_game(2, true).definition("C144").is_none());
    assert!(card_set_for_game(3, true).definition("C144").is_some());
    assert!(card_set_for_game(4, true).definition("C144").is_some());

    let preset_2p = verified_basic_card_set(2).expect("2p preset");
    assert!(
        preset_2p.definition("C144").is_none(),
        "C144 is 3-4p and must not be in verified_basic_card_set(2)"
    );
}

#[test]
fn c144_save_load_and_replay_preserve_state_hash() {
    let config = Config {
        players: 3,
        seed: 19,
        additional_action_space_enabled: false,
    };
    let set = dummy_cards(3, vec![find_c144()]);
    let mut game = Game::with_cards(config.clone(), set.clone()).expect("init");
    let owner = game
        .cards
        .hands
        .iter()
        .position(|h| h.iter().any(|id| id == "C144"))
        .expect("C144 dealt");

    // Advance to owner's turn and play C144 on Lessons (3p -> +1 reed).
    let filler_spaces = [Space::Forest, Space::ClayPit, Space::ReedBank];
    let mut idx = 0;
    while game.public.active_player != owner {
        game.apply(Action {
            space: filler_spaces[idx],
            detail: Detail::None,
        })
        .expect("filler");
        idx += 1;
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C144".into(),
        },
    })
    .expect("play C144");
    assert_eq!(game.public.players[owner].supply.reed, 1);

    let saved = game.save_json().expect("save");
    let restored = Game::load_json(&saved).expect("load");
    assert_eq!(restored.state_hash(), game.state_hash());

    let replayed = Game::replay_with_cards(config, set, &game.log.events).expect("replay");
    assert_eq!(replayed.state_hash(), game.state_hash());
}
