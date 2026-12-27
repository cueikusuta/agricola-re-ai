use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Space, Tile};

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

#[test]
fn b124_triggers_once_per_work_phase_and_resets_next_round() {
    let mut g = setup_game(102, &["B124"]);
    g.public.players[0].supply.wood = 40;
    g.public.players[0].supply.stone = 0;
    g.public
        .revealed
        .push(agricola_re_ai::model::RoundCard::Fencing);

    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![1, 2, 6, 7]],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, 2);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:0"),
        Some(&1)
    );

    // A second valid pasture in the same work phase (reopened fencing action)
    // must not grant the stone again.
    g.public.used.remove(&Space::Fencing);
    g.public.workers_placed[0] -= 1;
    g.public.space_occupants.remove(&Space::Fencing);
    g.public.space_occupant_owner.remove(&Space::Fencing);
    g.public.active_player = 0;
    g.validate().unwrap();
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![3, 4, 8, 9]],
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
    g.public.players[0].supply.wood = 40;
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![10, 11, 12, 13]],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, 4);
    assert_eq!(
        g.public.card_uses.get("B124:once_per_work_phase:0"),
        Some(&1)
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
