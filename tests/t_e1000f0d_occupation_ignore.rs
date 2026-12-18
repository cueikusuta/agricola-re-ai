use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_e_cards, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, House, Pasture, RoundCard, Space, Tile};

fn card_set_with_targets(players: usize) -> CardSet {
    let target_ids = ["A028", "B129", "C129", "E021", "E129", "E150"];
    let mut defs = card_set_for_game(players, true).definitions;
    let existing: std::collections::HashSet<String> = defs.iter().map(|c| c.id.clone()).collect();
    defs.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_band_c_cards())
            .chain(verified_band_e_cards())
            .filter(|c| target_ids.contains(&c.id.as_str()) && !existing.contains(&c.id)),
    );
    CardSet { definitions: defs }
}

fn new_game(players: usize, seed: u64) -> Game {
    let cfg = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, card_set_with_targets(players)).unwrap();
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

#[test]
fn a028_ignores_lessons_occupation_and_substitutes_wood_for_occupation_food() {
    let mut g = new_game(2, 101);
    g.public.players[0].played_cards.push("A028".to_owned());
    agricola_re_ai::cards::apply_on_play_effects(&g.card_set, &mut g.public.players[0], "A028")
        .unwrap();
    g.public.players[0].supply.wood = 2;
    g.public.players[0].supply.food = 0;
    g.cards.hands[0].push("E150".to_owned());
    // An already-played occupation (B129; guaranteed in the set by the helper
    // at every player count) makes the Lessons fee 1 food, which A028 then
    // pays with 1 wood instead.
    g.public.players[0].played_cards.push("B129".to_owned());

    g.public.active_player = 1;
    let p1_occ = g.cards.hands[1]
        .iter()
        .find(|id| {
            g.card_set
                .definition(id)
                .is_some_and(|d| d.kind == agricola_re_ai::cards::CardKind::Occupation)
        })
        .cloned()
        .unwrap();
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: p1_occ },
    })
    .unwrap();

    assert!(g.legal_spaces().contains(&Space::Lessons));
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E150".to_owned(),
        },
    })
    .unwrap();
    assert!(g.public.players[0]
        .played_cards
        .contains(&"E150".to_owned()));
    assert_eq!(g.public.players[0].supply.wood, 1);
}

#[test]
fn b129_ignores_round_13_occupation_only_when_neighbors_occupy() {
    let mut g = new_game(4, 202);
    g.public.players[0].played_cards.push("B129".to_owned());
    while g.public.revealed.len() < 12 {
        let next = g.hidden_round_deck.remove(0);
        g.public.revealed.push(next);
    }
    if let Some(pos) = g
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::FamilyGrowthNoRoom)
    {
        let card = g.hidden_round_deck.remove(pos);
        g.public.revealed.push(card);
    } else {
        let next = g.hidden_round_deck.remove(0);
        g.public.revealed.push(next);
    }
    g.public.round = 13;
    let r13_space = Space::from(g.public.revealed[12]);

    g.public.used.insert(r13_space);
    *g.public.space_occupants.entry(r13_space).or_default() += 1;
    let _ = g.public.space_occupancy_ledger.place_worker(
        r13_space,
        1,
        agricola_re_ai::worker_placement_ops::WorkerTokenKind::RegularFamily,
        false,
    );
    g.public.active_player = 0;
    assert!(g.legal_spaces().contains(&r13_space));

    let _ = g.public.space_occupancy_ledger.place_worker(
        r13_space,
        2,
        agricola_re_ai::worker_placement_ops::WorkerTokenKind::RegularFamily,
        true,
    );
    *g.public.space_occupants.entry(r13_space).or_default() += 1;
    assert!(!g.legal_spaces().contains(&r13_space));
}

#[test]
fn c129_ignores_urgent_wish_only_when_occupied_by_first_person_of_round() {
    let mut g = new_game(3, 303);
    g.public.players[0].played_cards.push("C129".to_owned());
    if !g.public.revealed.contains(&RoundCard::FamilyGrowthNoRoom) {
        g.public.revealed.push(RoundCard::FamilyGrowthNoRoom);
    }
    g.public.round = 12;

    g.public.active_player = 1;
    g.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .unwrap();
    g.public.active_player = 0;
    assert!(g.legal_spaces().contains(&Space::FamilyGrowthNoRoom));

    // An occupant who already placed elsewhere this round (player 2's second
    // person on the space) blocks the share again.
    let mut g = new_game(3, 303);
    g.public.players[0].played_cards.push("C129".to_owned());
    if !g.public.revealed.contains(&RoundCard::FamilyGrowthNoRoom) {
        g.public.revealed.push(RoundCard::FamilyGrowthNoRoom);
    }
    g.public.round = 12;

    g.public.active_player = 2;
    g.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .unwrap();
    g.public.active_player = 0;
    assert!(!g.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
}

#[test]
fn e021_requires_4_sheep_pays_1_and_ignores_wish_for_children() {
    let mut g = new_game(2, 404);
    g.cards.hands[0].push("E021".to_owned());
    g.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 3,
    });
    assert!(agricola_re_ai::cards::play(
        &g.card_set,
        &mut g.cards.hands[0],
        &mut g.public.players[0],
        "E021",
        agricola_re_ai::cards::CardKind::MinorImprovement,
        1,
        0,
    )
    .is_err());

    g.public.players[0].pastures[0].quantity = 4;
    agricola_re_ai::cards::play(
        &g.card_set,
        &mut g.cards.hands[0],
        &mut g.public.players[0],
        "E021",
        agricola_re_ai::cards::CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 3);

    g.public.players[0].farm[1].tile = Tile::Room;
    g.public.players[1].farm[1].tile = Tile::Room;
    if !g.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom) {
        g.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    }
    g.public.round = 5;
    g.public.active_player = 1;
    g.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    assert!(g.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
}

#[test]
fn e129_requires_person_on_day_laborer_and_ignores_non_accum_r1_to_9() {
    let mut g = new_game(2, 505);
    g.cards.hands[0].push("E129".to_owned());
    assert!(g
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E129".to_owned(),
            },
        })
        .is_err());

    g.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    g.public.active_player = 0;
    g.public.players[0].played_cards.push("E129".to_owned());
    g.public.round = 5;
    assert!(g.legal_spaces().contains(&Space::Farmland));
    g.public.round = 10;
    assert!(!g.legal_spaces().contains(&Space::Farmland));
}

#[test]
fn e150_ignores_resource_market_and_discounts_stone_rooms() {
    let mut g = new_game(3, 606);
    let mut hand = vec!["E150".to_owned()];
    agricola_re_ai::cards::play(
        &g.card_set,
        &mut hand,
        &mut g.public.players[0],
        "E150",
        agricola_re_ai::cards::CardKind::Occupation,
        1,
        0,
    )
    .unwrap();
    assert_eq!(g.public.players[0].stone_room_cost_discount, 2);

    g.public.active_player = 1;
    g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::MarketChoice(Good::Stone),
    })
    .unwrap();
    g.public.active_player = 0;
    assert!(g.legal_spaces().contains(&Space::ResourceMarket));

    g.public.players[0].house = House::Stone;
    g.public.players[0].supply.stone = 3;
    g.public.players[0].supply.reed = 2;
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);
}
