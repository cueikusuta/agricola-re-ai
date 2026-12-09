//! Integration tests for A003 ペーパーナイフ (Paper Knife), A006 納屋
//! (Storage Barn), and A007 園芸用ナイフ (Gardener's Knife), ported from
//! PR #389 onto the modular `src/cards/` layout.

use agricola_re_ai::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, Improvement, Space, Tile};

fn band_a_card(id: &str) -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id} must exist in verified_band_a_cards"))
}

fn dummy_occ(id: &str, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects,
    }
}

fn dummy_minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
    }
}

fn setup_two_player_game(
    seat0_minors: Vec<CardDefinition>,
    seat0_occs: Vec<CardDefinition>,
) -> Game {
    let mut definitions = Vec::new();
    let mut hand0 = Vec::new();
    let mut hand1 = Vec::new();

    for c in seat0_minors {
        hand0.push(c.id.clone());
        definitions.push(c);
    }
    let mut m_idx = 0;
    while hand0.len() < 7 {
        let id = format!("DM0_{m_idx}");
        m_idx += 1;
        hand0.push(id.clone());
        definitions.push(dummy_minor(&id));
    }

    let mut occ_count = 0;
    for c in seat0_occs {
        hand0.push(c.id.clone());
        definitions.push(c);
        occ_count += 1;
    }
    let mut o_idx = 0;
    while occ_count < 7 {
        let id = format!("DO0_{o_idx}");
        o_idx += 1;
        hand0.push(id.clone());
        definitions.push(dummy_occ(&id, vec![]));
        occ_count += 1;
    }

    for i in 0..7 {
        let m_id = format!("DM1_{i}");
        hand1.push(m_id.clone());
        definitions.push(dummy_minor(&m_id));
        let o_id = format!("DO1_{i}");
        hand1.push(o_id.clone());
        definitions.push(dummy_occ(&o_id, vec![]));
    }

    let set = CardSet { definitions };
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
        0,
    )
    .expect("valid 2-player card game")
}

#[test]
fn a003_plays_one_free_occupation_from_hand_and_passes_left() {
    let occ_a = dummy_occ(
        "AOCC_A",
        vec![CardEffect::OnPlayGain {
            good: Good::Clay,
            amount: 2,
        }],
    );
    let occ_b = dummy_occ("AOCC_B", vec![]);
    let occ_c = dummy_occ("AOCC_C", vec![]);
    let mut game = setup_two_player_game(vec![band_a_card("A003")], vec![occ_a, occ_b, occ_c]);

    // Round 1: seat 0 takes Forest (3 wood) to pay A003's 1 wood cost, seat 1 takes ClayPit.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    let wood_before = game.public.players[0].supply.wood;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A003".into(),
        },
    })
    .unwrap();

    // Paid 1 wood for A003, 0 food for the occupation, gained 2 clay from AOCC_A's on-play.
    assert_eq!(game.public.players[0].supply.wood, wood_before - 1);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"AOCC_A".to_string()));
    assert!(!game.cards.hands[0].contains(&"AOCC_A".to_string()));

    // A003 passed to left neighbor (seat 1) hand, not in seat 0's played_cards.
    assert!(!game.public.players[0]
        .played_cards
        .contains(&"A003".to_string()));
    assert!(game.cards.hands[1].contains(&"A003".to_string()));

    // Save / load / replay round-trip preserves exact state hash.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
}

#[test]
fn a003_with_fewer_than_three_occupations_and_zero_occupations_in_hand() {
    let mut game = setup_two_player_game(
        vec![band_a_card("A003")],
        vec![dummy_occ("AOCC_ONLY", vec![])],
    );
    // Remove other dummy occupations from seat 0's hand so only 1 occupation remains (< sample_size 3).
    let moved0: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| id.starts_with("DO0_"))
        .cloned()
        .collect();
    game.cards.hands[0].retain(|id| !id.starts_with("DO0_"));
    game.public.players[0].played_cards.extend(moved0);
    game.public.players[0].supply.wood = 1;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A003".into(),
        },
    })
    .unwrap();

    assert!(game.public.players[0]
        .played_cards
        .contains(&"AOCC_ONLY".to_string()));
    assert!(game.cards.hands[1].contains(&"A003".to_string()));

    // Zero-occupation edge case: seat 1 now has A003 in hand; clear seat 1's occupations and play A003.
    let moved1: Vec<String> = game.cards.hands[1]
        .iter()
        .filter(|id| id.starts_with("DO1_"))
        .cloned()
        .collect();
    game.cards.hands[1].retain(|id| !id.starts_with("DO1_"));
    game.public.players[1].played_cards.extend(moved1);
    game.public.players[1].supply.wood = 1;
    // Finish round 1 and play A003 as seat 1 in round 2 via MajorImprovement/MeetingPlace.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    // Round 2: seat 0 is start player; seat 0 takes Forest, then seat 1 plays A003 with 0 occupations.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let played_before = game.public.players[1].played_cards.len();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A003".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[1].played_cards.len(), played_before);
    assert!(game.cards.hands[0].contains(&"A003".to_string()));
}

#[test]
fn a006_gains_matching_resources_for_owned_majors_and_zero_when_none() {
    // Normal case: owns Well (stone) + Pottery (clay) -> +1 stone, +1 clay, 0 wood, 0 reed.
    let mut game = setup_two_player_game(vec![band_a_card("A006")], vec![]);
    game.public
        .improvement_market
        .retain(|i| *i != Improvement::Well && *i != Improvement::Pottery);
    game.public.players[0].improvements.push(Improvement::Well);
    game.public.players[0]
        .improvements
        .push(Improvement::Pottery);

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A006".into(),
        },
    })
    .unwrap();

    assert_eq!(game.public.players[0].supply.stone, 1);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.cards.hands[1].contains(&"A006".to_string()));

    // Zero case: no matching major improvements owned -> 0 gains, still passes left.
    let mut game_zero = setup_two_player_game(vec![band_a_card("A006")], vec![]);
    game_zero
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A006".into(),
            },
        })
        .unwrap();
    assert_eq!(game_zero.public.players[0].supply.stone, 0);
    assert_eq!(game_zero.public.players[0].supply.wood, 0);
    assert_eq!(game_zero.public.players[0].supply.clay, 0);
    assert_eq!(game_zero.public.players[0].supply.reed, 0);
    assert!(game_zero.cards.hands[1].contains(&"A006".to_string()));

    // Save/load round-trip on the zero game (unmodified setup).
    let loaded = Game::load_json(&game_zero.save_json().expect("save")).expect("load");
    assert_eq!(loaded.state_hash(), game_zero.state_hash());
}

#[test]
fn a007_gains_food_per_grain_field_and_grain_per_vegetable_field_and_zero_when_empty() {
    // Normal case: 2 grain fields + 1 vegetable field + 1 empty field -> +2 food, +1 grain.
    let mut game = setup_two_player_game(vec![band_a_card("A007")], vec![]);
    game.public.players[0].supply.wood = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    game.public.players[0].farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    let food_before = game.public.players[0].supply.food;
    let grain_before = game.public.players[0].supply.grain;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A007".into(),
        },
    })
    .unwrap();

    // MeetingPlace gives +1 food; A007 adds +2 food (2 grain fields) and +1 grain (1 veg field).
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
    assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
    assert!(game.cards.hands[1].contains(&"A007".to_string()));

    // Zero case: no sown fields -> +0 bonus food, +0 grain, still pays 1 wood and passes left.
    let mut game_zero = setup_two_player_game(vec![band_a_card("A007")], vec![]);
    game_zero
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    game_zero
        .apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    let food_before_z = game_zero.public.players[0].supply.food;
    game_zero
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A007".into(),
            },
        })
        .unwrap();
    assert_eq!(game_zero.public.players[0].supply.food, food_before_z);
    assert_eq!(game_zero.public.players[0].supply.grain, 0);
    assert!(game_zero.cards.hands[1].contains(&"A007".to_string()));

    let loaded = Game::load_json(&game_zero.save_json().expect("save")).expect("load");
    assert_eq!(loaded.state_hash(), game_zero.state_hash());
}
