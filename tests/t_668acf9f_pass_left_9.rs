use agricola_re_ai::cards::{
    play as play_card, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardDefinition,
    CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Crop, Game, House, Pasture, Space, Tile};

fn set_with(extra: Vec<CardDefinition>) -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    let mut seen: std::collections::HashSet<String> =
        set.definitions.iter().map(|d| d.id.clone()).collect();
    for def in extra.into_iter().chain(
        verified_band_a_cards()
            .into_iter()
            .filter(|d| matches!(d.id.as_str(), "A016" | "A084")),
    ) {
        if seen.insert(def.id.clone()) {
            set.definitions.push(def);
        }
    }
    set
}

fn start_game(
    set: CardSet,
    players: usize,
    seed: u64,
    minor_hands: [Vec<String>; 2],
    occ_hands: [Vec<String>; 2],
) -> Game {
    let mut seen_cards = std::collections::HashSet::new();
    let requested: Vec<Vec<String>> = minor_hands
        .into_iter()
        .zip(occ_hands)
        .map(|(m, o)| {
            let mut combined = Vec::new();
            for id in m.into_iter().chain(o) {
                if set.definition(&id).is_some() && seen_cards.insert(id.clone()) {
                    combined.push(id);
                }
            }
            combined
        })
        .collect();
    let cfg = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, set).expect("game");
    for (seat, cards) in requested.into_iter().enumerate() {
        for id in cards {
            g.cards.undealt.retain(|c| c != &id);
            for h in &mut g.cards.hands {
                h.retain(|c| c != &id);
            }
            if seat < g.cards.hands.len() {
                g.cards.hands[seat].push(id);
            }
        }
    }
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

fn find_card(cards: Vec<CardDefinition>, id: &str) -> CardDefinition {
    cards
        .into_iter()
        .find(|c| c.id == id)
        .expect("card present")
}

#[test]
fn a004_baseboards_alternative_cost_and_room_wood_bonus() {
    let set = set_with(vec![find_card(verified_band_a_cards(), "A004")]);
    let hand0 = vec!["A004".to_string(); 7];
    let occ0 = vec!["A084".to_string(); 7];
    let hand1 = vec!["A016".to_string(); 7];
    let occ1 = vec!["A084".to_string(); 7];
    let mut game = start_game(set, 2, 1, [hand0, hand1], [occ0, occ1]);
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorChoice {
            card_id: "A004".into(),
            option: 1,
        },
    })
    .expect("play A004 with 1 grain");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.wood, 4);
    assert!(game.cards.hands[1].iter().any(|c| c == "A004"));
}

#[test]
fn a009_young_animal_market_exchanges_sheep_for_cattle_and_passes_left() {
    let set = set_with(vec![find_card(verified_band_a_cards(), "A009")]);
    let mut game = start_game(
        set,
        2,
        1,
        [vec!["A009".to_string(); 7], vec!["A016".to_string(); 7]],
        [vec!["A084".to_string(); 7], vec!["A084".to_string(); 7]],
    );
    game.public.players[0]
        .fences
        .extend(agricola_re_ai::model::cell_edges(1));
    game.public.players[0].farm[1].tile = agricola_re_ai::model::Tile::Pasture { id: 0 };
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![1],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A009".into(),
        },
    })
    .expect("play A009");
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
    assert!(game.cards.hands[1].iter().any(|c| c == "A009"));
}

#[test]
fn b001_and_b004_play_and_pass_left() {
    let set = set_with(vec![
        find_card(verified_band_b_cards(), "B001"),
        find_card(verified_band_b_cards(), "B004"),
    ]);
    let mut game = start_game(
        set,
        2,
        1,
        [
            vec![
                "B001".to_string(),
                "B004".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
            ],
            vec!["A016".to_string(); 7],
        ],
        [vec!["A084".to_string(); 7], vec!["A084".to_string(); 7]],
    );
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P0 Forest");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("P1 DayLaborer");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B004".into(),
        },
    })
    .expect("P0 B004");
    assert_eq!(game.public.players[0].supply.wood, 4);
    assert!(game.cards.hands[1].iter().any(|c| c == "B004"));

    let b001_set = set_with(vec![find_card(verified_band_b_cards(), "B001")]);
    let mut hand = vec!["B001".to_string()];
    let mut p = game.public.players[0].clone();
    p.supply.wood = 3;
    p.supply.clay = 0;
    play_card(
        &b001_set,
        &mut hand,
        &mut p,
        "B001",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("play B001");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 5);
}

#[test]
fn c009_automatic_water_trough_buys_boar_for_one_food() {
    let set = set_with(vec![find_card(verified_band_c_cards(), "C009")]);
    let mut game = start_game(
        set,
        2,
        1,
        [vec!["C009".to_string(); 7], vec!["A016".to_string(); 7]],
        [vec!["A084".to_string(); 7], vec!["A084".to_string(); 7]],
    );
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 1;
    game.public.players[0]
        .fences
        .extend(agricola_re_ai::model::cell_edges(1));
    game.public.players[0].farm[1].tile = agricola_re_ai::model::Tile::Pasture { id: 0 };
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![1],
        animal: None,
        quantity: 0,
    });
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorChoice {
            card_id: "C009".into(),
            option: 2,
        },
    })
    .expect("play C009");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    assert!(game.cards.hands[1].iter().any(|c| c == "C009"));
}

#[test]
fn d006_and_d008_play_and_pass_left() {
    let set = set_with(vec![
        find_card(verified_band_d_cards(), "D006"),
        find_card(verified_band_d_cards(), "D008"),
    ]);
    let mut game = start_game(
        set,
        2,
        1,
        [
            vec![
                "D006".to_string(),
                "D008".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
            ],
            vec!["A016".to_string(); 7],
        ],
        [vec!["A084".to_string(); 7], vec!["A084".to_string(); 7]],
    );
    let occ_ids: Vec<String> = game
        .cards
        .undealt
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .take(2)
        .cloned()
        .collect();
    assert_eq!(occ_ids.len(), 2);
    game.cards.undealt.retain(|id| !occ_ids.contains(id));
    game.public.players[0].played_cards.extend(occ_ids);
    game.public.players[0].supply.wood = 3;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorChoice {
            card_id: "D006".into(),
            option: 2,
        },
    })
    .expect("play D006");
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.stone, 2);
    assert!(game.cards.hands[1].iter().any(|c| c == "D006"));

    game.public.players[1].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[1].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[1].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut hand = vec!["D008".to_string()];
    play_card(
        &game.card_set,
        &mut hand,
        &mut game.public.players[1],
        "D008",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("play D008");
    assert_eq!(game.public.players[1].supply.food, 5);
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(
        game.public.players[1].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

#[test]
fn e002_and_e009_play_and_pass_left() {
    let set = set_with(vec![
        find_card(verified_band_e_cards(), "E002"),
        find_card(verified_band_e_cards(), "E009"),
    ]);
    let mut game = start_game(
        set,
        2,
        1,
        [
            vec![
                "E002".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
            ],
            vec![
                "E009".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
                "A016".to_string(),
            ],
        ],
        [vec!["A084".to_string(); 7], vec!["A084".to_string(); 7]],
    );
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E002".into(),
        },
    })
    .expect("play E002");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.cards.hands[1].iter().any(|c| c == "E002"));

    game.public.players[1].supply.wood = 1;
    game.public.players[1].supply.stone = 1;
    game.public.players[1]
        .fences
        .extend(agricola_re_ai::model::cell_edges(1));
    game.public.players[1].farm[1].tile = agricola_re_ai::model::Tile::Pasture { id: 0 };
    game.public.players[1].pastures.push(Pasture {
        id: 0,
        cells: vec![1],
        animal: None,
        quantity: 0,
    });
    if !game
        .public
        .revealed
        .contains(&agricola_re_ai::model::RoundCard::MajorImprovement)
    {
        game.hidden_round_deck
            .retain(|&c| c != agricola_re_ai::model::RoundCard::MajorImprovement);
        game.public
            .revealed
            .push(agricola_re_ai::model::RoundCard::MajorImprovement);
        game.public.round = game.public.revealed.len() as u8;
    }
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "E009".into(),
            option: 1,
        },
    })
    .expect("play E009");
    assert_eq!(game.public.players[1].supply.wood, 0);
    assert_eq!(game.public.players[1].supply.stone, 0);
    assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 1);
    assert!(game.cards.hands[0].iter().any(|c| c == "E009"));
}
