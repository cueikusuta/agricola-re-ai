use agricola_re_ai::cards::{
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardKind,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundCard, Space};

fn setup_game(target_ids: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_d_cards()
        .into_iter()
        .chain(verified_band_e_cards())
    {
        if target_ids.contains(&def.id.as_str()) && set.definition(&def.id).is_none() {
            set.definitions.push(def);
        }
    }
    let mut hands = vec![Vec::new(); 2];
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
            players: 2,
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
fn d138_leaves_single_animal_and_grants_food_and_grain() {
    let mut game = setup_game(&["D138"]);
    game.public.revealed.push(RoundCard::SheepMarket);
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    let food_before = game.public.players[0].supply.food;
    let grain_before = game.public.players[0].supply.grain;

    game.apply(Action {
        space: Space::LessonA,
        detail: Detail::PlayOccupation {
            card_id: "D138".into(),
        },
    })
    .unwrap();

    // Player 1 takes DayLaborer so turn returns to player 0.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }),
    })
    .unwrap();

    // 1 sheep left on SheepMarket, 1 sheep taken as pet, +3 food, +1 grain.
    assert_eq!(
        game.public
            .animal_accumulations
            .get(&Space::SheepMarket)
            .copied(),
        Some(1)
    );
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.public.players[0].supply.food, food_before + 3);
    assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
}

#[test]
fn e015_places_stone_on_wood_space_and_builds_fences_then_next_visitor_collects() {
    let mut game = setup_game(&["E015"]);
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.wood = 4;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E015".into(),
        },
    })
    .unwrap();

    // Place 1 stone on Forest and fence cell 4 (4 fences).
    game.apply_e015_nail_basket(0, Space::Forest, &[vec![4]])
        .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].pastures.len(), 1);
    assert_eq!(
        agricola_re_ai::accum_hetero_ops::extra_goods_on_space(&game.public, Space::Forest)
            .get(&Good::Stone)
            .copied(),
        Some(1)
    );

    // Player 1 visits Forest and automatically collects the placed stone!
    let p1_stone_before = game.public.players[1].supply.stone;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[1].supply.stone, p1_stone_before + 1);
}

#[test]
fn e152_places_food_on_traveling_players_and_plays_minor() {
    let mut game = setup_game(&["E152", "E015"]);
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.reed = 1;

    game.apply(Action {
        space: Space::LessonA,
        detail: Detail::PlayOccupation {
            card_id: "E152".into(),
        },
    })
    .unwrap();

    let tp_food_before = agricola_re_ai::accum_hetero_ops::good_on_space(
        &game.public,
        2,
        Space::TravelingPlayers,
        Good::Food,
    );
    game.apply_e152_bargain_hunter(0, "E015").unwrap();
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "E015"));
    assert_eq!(
        agricola_re_ai::accum_hetero_ops::good_on_space(
            &game.public,
            2,
            Space::TravelingPlayers,
            Good::Food
        ),
        tp_food_before + 1
    );
}

#[test]
fn e166_moves_food_between_fishing_and_traveling_players_for_cattle() {
    let mut game = setup_game(&["E166"]);
    game.apply(Action {
        space: Space::LessonA,
        detail: Detail::PlayOccupation {
            card_id: "E166".into(),
        },
    })
    .unwrap();

    let fishing_before = agricola_re_ai::accum_hetero_ops::good_on_space(
        &game.public,
        2,
        Space::Fishing,
        Good::Food,
    );
    let tp_before = agricola_re_ai::accum_hetero_ops::good_on_space(
        &game.public,
        2,
        Space::TravelingPlayers,
        Good::Food,
    );
    assert!(fishing_before >= 1);

    game.apply_e166_roastmaster(
        0,
        Space::Fishing,
        &AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        },
    )
    .unwrap();

    assert_eq!(
        agricola_re_ai::accum_hetero_ops::good_on_space(
            &game.public,
            2,
            Space::Fishing,
            Good::Food
        ),
        fishing_before - 1
    );
    assert_eq!(
        agricola_re_ai::accum_hetero_ops::good_on_space(
            &game.public,
            2,
            Space::TravelingPlayers,
            Good::Food
        ),
        tp_before + 1
    );
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
}
