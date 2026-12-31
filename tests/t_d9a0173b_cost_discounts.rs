use agricola_re_ai::cards::{
    card_set_for_game, verified_band_c_cards, verified_band_d_cards,
    verified_band_d_three_plus_player_cards, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, House, Improvement, Pasture, RoundCard, Space, Tile,
};
use agricola_re_ai::score::score;

fn set_with(players: usize, extra_ids: &[&str]) -> CardSet {
    let mut base = card_set_for_game(players, true);
    let mut seen: std::collections::HashSet<String> =
        base.definitions.iter().map(|d| d.id.clone()).collect();
    for def in verified_band_c_cards()
        .into_iter()
        .chain(verified_band_d_cards())
        .chain(verified_band_d_three_plus_player_cards())
    {
        if extra_ids.contains(&def.id.as_str()) && seen.insert(def.id.clone()) {
            base.definitions.push(def);
        }
    }
    for id in extra_ids {
        assert!(
            base.definition(id).is_some(),
            "missing card {id} in verified card sets ({players} players)"
        );
    }
    base
}

fn setup_game(players: usize, card_id: &str) -> Game {
    let set = set_with(players, &[card_id]);
    assert!(set.definition(card_id).is_some(), "card exists");
    let cfg = Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, set).expect("game init");
    g.cards.undealt.retain(|id| id != card_id);
    for h in &mut g.cards.hands {
        h.retain(|id| id != card_id);
    }
    g.cards.hands[0].push(card_id.to_string());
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
        detail: Detail::PlayMinor {
            card_id: "C014".into(),
        },
    })
    .expect("play C014");

    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 0;
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C088".into(),
        },
    })
    .expect("play C088");

    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.reed = 2;
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.workers_placed[0] = 0;
    game.public.used.remove(&Space::FarmExpansion);
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![3, 4],
        },
    })
    .expect("3rd and 4th stables cost 1 wood each");
    assert_eq!(game.public.players[0].supply.wood, 0);

    game.public.players[0].supply.wood = 11;
    game.public.revealed.push(RoundCard::Fencing);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![6, 7, 11, 12], vec![8]],
        },
    })
    .expect("initial 11 fences");
    assert_eq!(game.public.players[0].fences.len(), 11);
    assert_eq!(game.public.players[0].supply.wood, 0);

    game.public.players[0].supply.wood = 1;
    game.public.used.remove(&Space::Fencing);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![6, 7, 11, 12], vec![8], vec![13, 14]],
        },
    })
    .expect("13th-15th fences free");
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn c122_bricklayer_discounts_clay_improvements_rooms_and_renovation() {
    let mut game = setup_game(2, "C122");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C122".into(),
        },
    })
    .expect("play C122");

    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.reed = 1;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.workers_placed[0] = 0;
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
    game.public.revealed.push(RoundCard::MajorImprovement);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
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
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C128".into(),
        },
    })
    .expect("play C128");

    game.public.round = 8;
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.reed = 1;
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.players[0]
        .fences
        .extend(agricola_re_ai::model::cell_edges(4));
    game.public.players[0].farm[4].tile = agricola_re_ai::model::Tile::Pasture { id: 0 };
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![4],
        animal: Some(Animal::Boar),
        quantity: 1,
    });
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D082".into(),
        },
    })
    .expect("play D082 by returning 1 boar");
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);

    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 1;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.players[0].supply.wood = 2;
    game.public.revealed.push(RoundCard::FarmRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.apply(Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![vec![9, 14]],
        },
    })
    .expect("FarmRedevelopment fences discounted by 3 wood");
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn d088_millwright_gains_grain_and_substitutes_building_resources() {
    let mut game = setup_game(2, "D088");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D088".into(),
        },
    })
    .expect("play D088");
    assert_eq!(game.public.players[0].supply.grain, 1);

    game.public.players[0].supply.wood = 1;
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D121".into(),
        },
    })
    .expect("play D121");

    game.public.players[0].farm[10].tile = Tile::Room;
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.reed = 1;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    game.public.workers_placed[0] = 0;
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

/// A clay house reached through the canonical actions: play D121 at Lessons,
/// then renovate the wooden house at House Redevelopment.
fn clay_house_with_d121() -> Game {
    let mut game = setup_game(2, "D121");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D121".into(),
        },
    })
    .expect("play D121");
    {
        let p = &mut game.public.players[0];
        p.supply.clay = 20;
        p.supply.reed = 10;
        p.supply.wood = 10;
        p.supply.food = 20;
    }
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("clay renovation with D121");
    assert_eq!(game.public.players[0].house, House::Clay);
    game
}

#[test]
fn d121_clay_plasterer_charges_each_clay_room_in_one_action() {
    let mut game = clay_house_with_d121();
    let rooms = game.public.players[0].rooms();
    let (clay_before, reed_before) = (
        game.public.players[0].supply.clay,
        game.public.players[0].supply.reed,
    );
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    // Two clay rooms in one Farm Expansion action pay the overridden bundle
    // twice: 3 clay + 2 reed per room, never one action-level override.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 2],
            stables: vec![],
        },
    })
    .expect("two clay rooms at 3 clay + 2 reed each");
    assert_eq!(game.public.players[0].rooms(), rooms + 2);
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before - 6,
        "two rooms cost 3 clay each"
    );
    assert_eq!(
        game.public.players[0].supply.reed,
        reed_before - 4,
        "two rooms cost 2 reed each"
    );
    assert_eq!(game.public.players[0].farm[1].tile, Tile::Room);
    assert_eq!(game.public.players[0].farm[2].tile, Tile::Room);
    game.validate().expect("state stays valid");
}

#[test]
fn d121_clay_plasterer_keeps_the_stable_price_separate() {
    let mut game = clay_house_with_d121();
    let rooms = game.public.players[0].rooms();
    let (clay_before, reed_before, wood_before) = (
        game.public.players[0].supply.clay,
        game.public.players[0].supply.reed,
        game.public.players[0].supply.wood,
    );
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    // A room and a stable in the same action keep independent prices: the
    // room pays D121's 3 clay + 2 reed, the stable its printed 2 wood.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![11],
        },
    })
    .expect("clay room plus stable in one action");
    assert_eq!(game.public.players[0].rooms(), rooms + 1);
    assert_eq!(game.public.players[0].supply.clay, clay_before - 3);
    assert_eq!(game.public.players[0].supply.reed, reed_before - 2);
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before - 2,
        "D121 never discounts the stable"
    );
    assert!(game.public.players[0].farm[11].stable);
    game.validate().expect("state stays valid");
}

#[test]
fn d154_chimney_sweep_discounts_stone_renovation_and_scores_other_stone_houses() {
    let mut game = setup_game(4, "D154");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D154".into(),
        },
    })
    .expect("play D154");

    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.stone = 0;
    game.public.players[0].supply.reed = 1;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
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
    let bonuses = agricola_re_ai::cards::compute_cross_player_end_game_bonuses(&agricola_re_ai::score::scoring_inputs_for_game(&game).unwrap(), &game.card_set.definitions);
    assert_eq!(bonuses[0], 2);
    assert_eq!(base_score + bonuses[0], base_score + 2);
}
