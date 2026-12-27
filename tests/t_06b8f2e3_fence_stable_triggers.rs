use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, RoundCard, Space, Tile};

fn setup_game(seed: u64, played_p0: &[&str]) -> Game {
    let mut defs = verified_basic_card_set(2).unwrap().definitions;
    defs.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_band_c_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_e_cards())
            .filter(|c| played_p0.contains(&c.id.as_str())),
    );
    let mut g = Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet { definitions: defs },
    )
    .unwrap();
    for &id in played_p0 {
        for hand in g.cards.hands.iter_mut() {
            hand.retain(|c| c != id);
        }
        g.cards.undealt.retain(|c| c != id);
        g.public.players[0].played_cards.push(id.to_owned());
    }
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

#[test]
fn a083_and_b124_trigger_on_new_pastures_with_min_spaces() {
    let mut g = setup_game(101, &["A083", "B124"]);
    g.public.players[0].supply.wood = 12;
    g.public.players[0].supply.stone = 0;
    g.public
        .revealed
        .push(agricola_re_ai::model::RoundCard::Fencing);

    // Fence a 4-space pasture (cells 1, 2, 6, 7): A083 places 2 sheep, B124 grants 2 stone.
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![1, 2, 6, 7]],
        },
    })
    .unwrap();

    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(g.public.players[0].supply.stone, 2);
}

fn setup_three_player_game(seed: u64, played_p1: &[&str]) -> Game {
    let mut defs = verified_basic_card_set(3).unwrap().definitions;
    defs.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_band_c_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_e_cards())
            .filter(|c| played_p1.contains(&c.id.as_str())),
    );
    let mut g = Game::with_cards(
        Config {
            players: 3,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet { definitions: defs },
    )
    .unwrap();
    for &id in played_p1 {
        for hand in g.cards.hands.iter_mut() {
            hand.retain(|c| c != id);
        }
        g.cards.undealt.retain(|c| c != id);
        g.public.players[1].played_cards.push(id.to_owned());
    }
    g
}

fn reveal_fencing(g: &mut Game) {
    if g.public.revealed.contains(&RoundCard::Fencing) {
        return;
    }
    let at = g
        .hidden_round_deck
        .iter()
        .position(|&card| card == RoundCard::Fencing)
        .expect("Fencing in the hidden round deck");
    let old = g.public.revealed[0];
    g.public.revealed[0] = RoundCard::Fencing;
    g.hidden_round_deck[at] = old;
}

#[test]
fn b124_triggers_once_per_work_phase_with_a130_space_reuse() {
    let mut g = setup_three_player_game(103, &["A130", "B124"]);
    g.public.players[1].family = 4;
    g.public.start_player = 0;
    g.start_round()
        .expect("open the round with seat 1's four workers");
    reveal_fencing(&mut g);
    g.public.players[1].supply.wood = 20;
    g.public.players[1].supply.stone = 0;
    let work = |g: &mut Game, space: Space, detail: Detail| {
        g.apply(Action { space, detail }).expect("action applies");
    };

    work(&mut g, Space::Forest, Detail::None);
    work(&mut g, Space::DayLaborer, Detail::None);
    work(&mut g, Space::ClayPit, Detail::None);
    work(&mut g, Space::ReedBank, Detail::None);
    work(
        &mut g,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![1]],
        },
    );
    assert_eq!(g.public.players[1].supply.stone, 2);
    work(&mut g, Space::GrainSeeds, Detail::None);

    // A130 ママっ子 lets seat 1's 3rd person reuse its 2nd-person Fencing
    // space in the same work phase. The second pasture is legal, but B124
    // has already paid its once-per-work-phase stone.
    work(
        &mut g,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![2]],
        },
    );
    assert_eq!(g.public.players[1].supply.stone, 2);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:1"),
        Some(&1)
    );
}

#[test]
fn b124_resets_at_next_work_phase() {
    let mut g = setup_game(104, &["B124"]);
    g.public.players[0].supply.wood = 20;
    g.public.players[0].supply.stone = 0;
    g.public.revealed.push(RoundCard::Fencing);

    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![1]],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, 2);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:0"),
        Some(&1)
    );

    g.start_round().expect("advance to the next work phase");
    assert!(!g
        .public
        .card_uses
        .contains_key("B124:once_per_work_phase:0"));
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2]],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, 4);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:0"),
        Some(&1)
    );
}

fn setup_b124_organic_game() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B124".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B124");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .ok()?;
            game.public
                .revealed
                .contains(&RoundCard::Fencing)
                .then_some(game)
        })
        .expect("a seed that reveals Fencing in round 1")
}

#[test]
fn b124_saved_work_phase_cap_must_match_replay() {
    let mut g = setup_b124_organic_game();
    let work = |g: &mut Game, space: Space, detail: Detail| {
        g.apply(Action { space, detail }).expect("action applies");
    };

    work(
        &mut g,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B124".into(),
        },
    );
    work(&mut g, Space::ClayPit, Detail::None);
    work(&mut g, Space::Forest, Detail::None);
    work(&mut g, Space::ReedBank, Detail::None);
    assert_eq!(g.public.round, 2);
    work(&mut g, Space::Forest, Detail::None);
    work(&mut g, Space::ClayPit, Detail::None);
    work(&mut g, Space::DayLaborer, Detail::None);
    work(&mut g, Space::ReedBank, Detail::None);
    assert_eq!(g.public.round, 3);
    work(
        &mut g,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![1]],
        },
    );
    assert_eq!(g.public.players[0].supply.stone, 2);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:0"),
        Some(&1)
    );

    let baseline = g.save_json().expect("save");
    assert_eq!(Game::load_json(&baseline).expect("load").public, g.public);

    let mut deleted = g.clone();
    deleted
        .public
        .card_uses
        .remove("B124:once_per_work_phase:0");
    assert_eq!(deleted.state_hash(), g.state_hash());
    let error = Game::load_json(&deleted.save_json().unwrap()).unwrap_err();
    assert!(
        error.contains("saved B124 work-phase cap"),
        "deleting the B124 cap key must be rejected: {error}"
    );

    let mut inserted = g.clone();
    inserted
        .public
        .card_uses
        .insert("B124:once_per_work_phase:1".to_owned(), 1);
    assert_eq!(inserted.state_hash(), g.state_hash());
    let error = Game::load_json(&inserted.save_json().unwrap()).unwrap_err();
    assert!(
        error.contains("saved B124 work-phase cap"),
        "inserting another seat's B124 cap key must be rejected: {error}"
    );

    let mut increased = g.clone();
    increased
        .public
        .card_uses
        .insert("B124:once_per_work_phase:0".to_owned(), 2);
    assert_eq!(increased.state_hash(), g.state_hash());
    let error = Game::load_json(&increased.save_json().unwrap()).unwrap_err();
    assert!(
        error.contains("saved B124 work-phase cap"),
        "changing the B124 cap count must be rejected: {error}"
    );
}

#[test]
fn c056_uses_clay_for_one_stable_and_grants_food_with_3_on_fourth() {
    let mut g = setup_game(202, &["C056"]);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.wood = 6;
    g.public.players[0].supply.food = 0;

    // Build 4 stables: 1st uses 1 clay, 2nd-4th use 6 wood; food = 1 + 1 + 1 + 3 = 6.
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![1, 2, 3, 4],
        },
    })
    .unwrap();

    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.food, 6);
}

#[test]
fn d166_grants_one_cattle_when_building_2_or_more_stables_same_turn() {
    let mut g = setup_game(303, &["D166"]);
    g.public.players[0].supply.wood = 8;
    g.public.players[0].farm[10].tile = Tile::Empty;

    // Build 1 stable first -> no cattle.
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![1],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 0);

    // P1 takes a turn, then both players finish round 1 so FarmExpansion reopens in round 2.
    g.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    // P0 builds 3 stables in one turn -> still grants exactly 1 cattle.
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![2, 3, 4],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
}

#[test]
fn d168_and_e114_grant_ordinal_rewards_non_retroactively() {
    let mut g = setup_game(404, &["D168", "E114"]);
    g.public.players[0].farm[1].stable = true; // 1st stable already built before play
    g.public.players[0].supply.wood = 6;
    g.public.players[0].supply.grain = 0;
    g.public.players[0].supply.vegetable = 0;

    // Build 2nd, 3rd, 4th stables:
    // E114: 2nd -> +1 grain, 3rd -> +1 veg, 4th -> +1 veg (total: 1 grain, 2 veg)
    // D168: 2nd -> +1 cattle, 3rd -> +1 boar, 4th -> +1 sheep
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![2, 3, 4],
        },
    })
    .unwrap();

    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.vegetable, 2);
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(g.public.players[0].animal_count(Animal::Boar), 1);
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
}
