use agricola_re_ai::accum_hetero_ops::good_on_space;
use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, verified_basic_card_set,
    CardKind,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn field_count(game: &Game, player_id: usize) -> usize {
    game.public.players[player_id]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count()
}

fn setup_game(players: usize, target_ids: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_c_cards()
        .into_iter()
        .chain(verified_band_d_cards())
        .chain(verified_band_e_cards())
    {
        if set.definition(&def.id).is_none()
            && (players > 2 || target_ids.contains(&def.id.as_str()))
        {
            set.definitions.push(def);
        }
    }
    let mut hands = vec![Vec::new(); players];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !target_ids.contains(&c.id.as_str()));
        for hand in &mut hands {
            for _ in 0..7 {
                if let Some(c) = cards.next() {
                    hand.push(c.id.clone());
                }
            }
        }
    }
    let mut occ_idx = 0usize;
    let mut minor_idx = 7usize;
    for &id in target_ids {
        let kind = set.definition(id).unwrap().kind;
        if kind == CardKind::Occupation {
            hands[0][occ_idx] = id.to_owned();
            occ_idx += 1;
        } else {
            hands[0][minor_idx] = id.to_owned();
            minor_idx += 1;
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn d019_crusher_plow_places_clay_and_plows_field_atomically() {
    let mut game = setup_game(4, &["D019"]);
    game.public.players[0].played_cards.push("D019".into());
    game.public.players[0].supply.clay = 2;
    game.public.accumulations.insert(Space::ClayPit, 0);
    game.public.accumulations.insert(Space::Hollow, 0);
    let fields_before = field_count(&game, 0);

    // Works on ClayPit.
    game.apply_d019_crusher_plow(0, Space::ClayPit).unwrap();
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(field_count(&game, 0), fields_before + 1);
    assert_eq!(
        good_on_space(&game.public, 4, Space::ClayPit, Good::Clay),
        1
    );

    // Works on Hollow (4-player clay accumulation space).
    game.apply_d019_crusher_plow(0, Space::Hollow).unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(field_count(&game, 0), fields_before + 2);
    assert_eq!(good_on_space(&game.public, 4, Space::Hollow, Good::Clay), 1);

    // Rejects non-clay space and insufficient clay without mutating state.
    assert!(game.apply_d019_crusher_plow(0, Space::Forest).is_err());
    assert!(game.apply_d019_crusher_plow(0, Space::ClayPit).is_err());
    assert_eq!(
        good_on_space(&game.public, 4, Space::ClayPit, Good::Clay),
        1
    );
}

#[test]
fn d068_small_basket_exchanges_reed_for_vegetable_and_places_on_4p() {
    // 2-player game: reed goes to general supply (not placed on ReedBank).
    let mut game_2p = setup_game(2, &["D068"]);
    game_2p.public.players[0].played_cards.push("D068".into());
    game_2p.public.players[0].supply.reed = 1;
    game_2p.public.accumulations.insert(Space::ReedBank, 0);

    game_2p.apply_d068_small_basket(0, Space::ReedBank).unwrap();
    assert_eq!(game_2p.public.players[0].supply.reed, 0);
    assert_eq!(game_2p.public.players[0].supply.vegetable, 1);
    assert_eq!(
        good_on_space(&game_2p.public, 2, Space::ReedBank, Good::Reed),
        0
    );

    // 4-player game: paid reed is placed back onto ReedBank.
    let mut game_4p = setup_game(4, &["D068"]);
    game_4p.public.players[0].played_cards.push("D068".into());
    game_4p.public.players[0].supply.reed = 1;
    game_4p.public.accumulations.insert(Space::ReedBank, 0);

    game_4p.apply_d068_small_basket(0, Space::ReedBank).unwrap();
    assert_eq!(game_4p.public.players[0].supply.reed, 0);
    assert_eq!(game_4p.public.players[0].supply.vegetable, 1);
    assert_eq!(
        good_on_space(&game_4p.public, 4, Space::ReedBank, Good::Reed),
        1
    );

    // Rejects wrong space.
    assert!(game_4p.apply_d068_small_basket(0, Space::Forest).is_err());
}

#[test]
fn d101_confectioner_places_food_on_grain_utilization_for_next_user() {
    let mut game = setup_game(2, &["D101"]);
    if let Some(pos) = game
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::GrainUtilization)
    {
        let card = game.hidden_round_deck.remove(pos);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }
    game.cards.hands[0].retain(|c| c != "D101");
    game.cards.hands[0].retain(|c| c != "D101");
    game.public.players[0].played_cards.push("D101".into());
    game.public.players[0].supply.food = 3;
    let p1_food_before = game.public.players[1].supply.food;

    game.apply_d101_confectioner(0, Space::GrainUtilization)
        .unwrap();
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].bonus_points, 1);
    assert_eq!(
        good_on_space(&game.public, 2, Space::GrainUtilization, Good::Food),
        1
    );

    // Next player using GrainUtilization receives the placed food automatically.
    game.public.players[1].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[1].supply.grain = 1;
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: agricola_re_ai::model::Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[1].supply.food, p1_food_before + 1);
    assert_eq!(
        good_on_space(&game.public, 2, Space::GrainUtilization, Good::Food),
        0
    );
}

#[test]
fn d019_production_dispatch_offers_pay_clay_to_plow() {
    let mut game = setup_game(4, &["D019"]);
    game.public.players[0].played_cards.push("D019".into());
    game.public.players[0].supply.clay = 0;
    let fields_before = field_count(&game, 0);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("D019 must be offered after ClayPit");
    };
    assert!(matches!(
        &offer.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "D019" && payload["action"] == "space_return_or_place_exchange"
    ));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    })
    .unwrap();
    assert_eq!(field_count(&game, 0), fields_before + 1);
    assert_eq!(
        good_on_space(&game.public, 4, Space::ClayPit, Good::Clay),
        1
    );
}

#[test]
fn d068_production_dispatch_offers_reed_for_vegetable() {
    let mut game = setup_game(4, &["D068"]);
    game.public.players[0].played_cards.push("D068".into());
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("D068 must be offered after ReedBank");
    };
    assert!(matches!(
        &offer.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "D068" && payload["action"] == "space_return_or_place_exchange"
    ));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    assert_eq!(
        good_on_space(&game.public, 4, Space::ReedBank, Good::Reed),
        1
    );
}

#[test]
fn d101_production_dispatch_offers_food_for_bonus_point() {
    let mut game = setup_game(2, &["D101"]);
    if let Some(pos) = game
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::GrainUtilization)
    {
        let card = game.hidden_round_deck.remove(pos);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }
    game.public.players[0].played_cards.push("D101".into());
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 2;
    game.public.players[0].bonus_points = 0;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: agricola_re_ai::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .unwrap()
    else {
        panic!("D101 must be offered after GrainUtilization");
    };
    assert!(matches!(
        &offer.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "D101" && payload["action"] == "space_return_or_place_exchange"
    ));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].bonus_points, 1);
    assert_eq!(
        good_on_space(&game.public, 2, Space::GrainUtilization, Good::Food),
        1
    );
}
