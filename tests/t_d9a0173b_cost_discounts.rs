use agricola_re_ai::cards::{verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Crop, Game, House, Improvement, Pasture, Space, Tile};
use agricola_re_ai::score::score;

fn set_with(players: usize, extra_ids: &[&str]) -> CardSet {
    let mut base = verified_basic_card_set(players).unwrap();
    for id in extra_ids {
        assert!(
            base.definition(id).is_some(),
            "missing card {id} in verified_basic_card_set({players})"
        );
    }
    base.definitions
        .retain(|d| extra_ids.contains(&d.id.as_str()));
    base
}

fn setup_game(players: usize, card_id: &str) -> Game {
    let set = set_with(players, &[card_id]);
    let mut hands = vec![vec![]; players];
    assert!(set.definition(card_id).is_some(), "card exists");
    hands[0].push(card_id.to_string());
    let cfg = Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards_and_hands(cfg, set, hands).expect("game init");
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

#[test]
fn c014_straw_thatched_roof_waives_reed_on_room_and_renovation() {
    let mut game = setup_game(2, "C014");
    for idx in [1, 2, 3] {
        game.public.players[0].farm[idx].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
    }
    game.public.players[0].supply.food = 10;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Minor {
            card: "C014".into(),
        },
    })
    .expect("play C014");

    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 0;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    })
    .expect("build room with 0 reed under C014");
    assert_eq!(game.public.players[0].rooms(), 3);

    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 0;
    game.public.round_cards.push(Space::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovate with 0 reed under C014");
    assert_eq!(game.public.players[0].house, House::Clay);
}

#[test]
fn c088_carpenters_apprentice_discounts_rooms_stables_and_late_fences() {
    let mut game = setup_game(2, "C088");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "C088".into(),
        },
    })
    .expect("play C088");

    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.reed = 2;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    })
    .expect("wooden room costs 3 wood");
    assert_eq!(game.public.players[0].supply.wood, 0);

    game.public.players[0].farm[1].stable = true;
    game.public.players[0].farm[2].stable = true;
    game.public.players[0].supply.wood = 2;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.public.occupied.remove(&Space::FarmExpansion);
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![3, 4],
        },
    })
    .expect("3rd and 4th stables cost 1 wood each");
    assert_eq!(game.public.players[0].supply.wood, 0);

    for i in 0..11 {
        game.public.players[0].fences.insert((100 + i, 101 + i));
    }
    game.public.players[0].supply.wood = 1;
    game.public.round_cards.push(Space::Fencing);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fences {
            pastures: vec![vec![14]],
        },
    })
    .expect("13th-15th fences free");
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn c122_bricklayer_discounts_clay_improvements_rooms_and_renovation() {
    let mut game = setup_game(2, "C122");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "C122".into(),
        },
    })
    .expect("play C122");

    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.reed = 1;
    game.public.round_cards.push(Space::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("clay renovation discounted by 1 clay");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);

    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 2;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    })
    .expect("clay room discounted by 2 clay");
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(game.public.players[0].supply.clay, 0);

    game.public.players[0].supply.clay = 1;
    game.public.round_cards.push(Space::MajorImprovement);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Improvement {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    })
    .expect("major improvement discounted by 1 clay");
    assert_eq!(game.public.players[0].supply.clay, 0);
}

#[test]
fn c128_wooden_hut_extender_scales_by_round() {
    let mut game = setup_game(3, "C128");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "C128".into(),
        },
    })
    .expect("play C128");

    game.public.round = 8;
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.reed = 1;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    })
    .expect("wooden room in round 8 costs 3 wood + 1 reed");
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
}

#[test]
fn d082_hunting_trophy_boar_cost_and_redevelopment_discounts() {
    let mut game = setup_game(2, "D082");
    game.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![14],
        animal: Some(Animal::Boar),
        quantity: 1,
    });
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Minor {
            card: "D082".into(),
        },
    })
    .expect("play D082 by returning 1 boar");
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);

    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 1;
    game.public.round_cards.push(Space::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: Some(Improvement::Fireplace2),
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("HouseRedevelopment improvement discounted by 1");
    assert_eq!(game.public.players[0].supply.clay, 0);

    game.public.players[0].supply.stone = 2;
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.wood = 1;
    game.public.round_cards.push(Space::FarmRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![vec![14]],
        },
    })
    .expect("FarmRedevelopment fences discounted by 3 wood");
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn d088_millwright_gains_grain_and_substitutes_building_resources() {
    let mut game = setup_game(2, "D088");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "D088".into(),
        },
    })
    .expect("play D088");
    assert_eq!(game.public.players[0].supply.grain, 1);

    game.public.players[0].supply.wood = 1;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![1],
        },
    })
    .expect("stable paid with 1 wood + 1 grain via D088");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn d121_clay_plasterer_sets_clay_renovation_and_room_costs() {
    let mut game = setup_game(2, "D121");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "D121".into(),
        },
    })
    .expect("play D121");

    game.public.players[0].farm[10].tile = Tile::Room;
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.reed = 1;
    game.public.round_cards.push(Space::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("clay renovation costs 1 clay + 1 reed");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);

    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 2;
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![11],
            stables: vec![],
        },
    })
    .expect("clay room costs 3 clay + 2 reed");
    assert_eq!(game.public.players[0].rooms(), 4);
}

#[test]
fn d154_chimney_sweep_discounts_stone_renovation_and_scores_other_stone_houses() {
    let mut game = setup_game(4, "D154");
    game.apply(Action {
        space: Space::Lessons1,
        detail: Detail::Occupation {
            card: "D154".into(),
        },
    })
    .expect("play D154");

    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.stone = 0;
    game.public.players[0].supply.reed = 1;
    game.public.round_cards.push(Space::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.players[0].workers_left = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("stone renovation discounted by 2 stone");
    assert_eq!(game.public.players[0].house, House::Stone);

    let base_score = score(&game.public.players[0]).total;
    game.public.players[1].house = House::Stone;
    game.public.players[2].house = House::Stone;
    let bonuses = agricola_re_ai::cards::compute_cross_player_end_game_bonuses(
        &game.public.players,
        &game.card_set.definitions,
    );
    assert_eq!(bonuses[0], 2);
    assert_eq!(base_score + bonuses[0], base_score + 2);
}
