use agricola_re_ai::cards::{
    card_set_for_game, verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, House, Space, Tile};

fn full_card_set(players: usize, extra_ids: &[&str]) -> CardSet {
    let mut defs = card_set_for_game(players, true).definitions;
    let existing: std::collections::HashSet<String> = defs.iter().map(|c| c.id.clone()).collect();
    defs.extend(
        verified_band_c_cards()
            .into_iter()
            .chain(verified_band_d_cards())
            .chain(verified_band_e_cards())
            .filter(|c| extra_ids.contains(&c.id.as_str()) && !existing.contains(&c.id)),
    );
    CardSet { definitions: defs }
}

fn new_game_with_cards(players: usize, played_p0: &[&str]) -> Game {
    let cfg = Config {
        players,
        seed: 777,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, full_card_set(players, played_p0)).unwrap();
    for id in played_p0 {
        for hand in g.cards.hands.iter_mut() {
            hand.retain(|c| c != id);
        }
        g.cards.undealt.retain(|c| c != id);
        g.public.players[0].played_cards.push((*id).to_owned());
    }
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

fn finish_2p_round(g: &mut Game, actions: [Action; 4]) {
    for act in actions {
        g.apply(act).unwrap();
    }
}

#[test]
fn b140_gains_food_when_owner_placed_non_animal_on_farmyard() {
    let mut g = new_game_with_cards(2, &["B140"]);
    // Pre-plow a field so we can sow in the work phase
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    // Give player grain to sow
    g.public.players[0].supply.grain = 1;
    let before = g.public.players[0].supply.food;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![crate::engine::Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            },
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
        ],
    );
    // DayLaborer (+2) + B140 (+2) = +4
    assert_eq!(g.public.players[0].supply.food, before + 4);
}

#[test]
fn b140_does_not_trigger_for_plowing_or_building() {
    let mut g = new_game_with_cards(2, &["B140"]);
    let before = g.public.players[0].supply.food;
    // Plowing a field does NOT place goods, so B140 should not trigger
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
        ],
    );
    // Only DayLaborer (+2), no B140
    assert_eq!(g.public.players[0].supply.food, before + 2);
}

#[test]
fn d142_gains_vegetable_when_owner_on_clay_pit_and_reed_bank_unoccupied() {
    let mut g = new_game_with_cards(2, &["D142"]);
    let before = g.public.players[0].supply.vegetable;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g.public.players[0].supply.vegetable, before + 1);
}

#[test]
fn d142_gains_vegetable_when_owner_on_reed_bank_and_clay_pit_unoccupied() {
    let mut g = new_game_with_cards(2, &["D142"]);
    let before = g.public.players[0].supply.vegetable;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g.public.players[0].supply.vegetable, before + 1);
}

#[test]
fn d142_no_vegetable_when_both_occupied_or_both_free() {
    let mut g = new_game_with_cards(2, &["D142"]);
    let before = g.public.players[0].supply.vegetable;
    // Both occupied -> no gain
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g.public.players[0].supply.vegetable, before);

    // Neither occupied -> no gain
    let mut g2 = new_game_with_cards(2, &["D142"]);
    let before2 = g2.public.players[0].supply.vegetable;
    finish_2p_round(
        &mut g2,
        [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g2.public.players[0].supply.vegetable, before2);
}

#[test]
fn e143_gains_stone_and_food_from_round_3_when_clay_spaces_unoccupied() {
    let mut g = new_game_with_cards(2, &["E143"]);
    for _ in 0..2 {
        finish_2p_round(
            &mut g,
            [
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                Action {
                    space: Space::ReedBank,
                    detail: Detail::None,
                },
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                },
                Action {
                    space: Space::Fishing,
                    detail: Detail::None,
                },
            ],
        );
    }
    assert_eq!(g.public.round, 3);
    let stone_before = g.public.players[0].supply.stone;
    let food_before = g.public.players[0].supply.food;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g.public.players[0].supply.stone, stone_before + 1);
    assert_eq!(g.public.players[0].supply.food, food_before + 1);
}

#[test]
fn e158_gains_one_food_per_non_empty_stone_space() {
    let mut g = new_game_with_cards(2, &["E158"]);
    // Reveal both stone spaces (WesternQuarry is Stage 2, EasternQuarry is Stage 4)
    // In a 2-player game, we need to advance rounds to reveal them.
    // For simplicity, directly insert into revealed and accumulations.
    g.public
        .revealed
        .push(crate::model::RoundCard::WesternQuarry);
    g.public
        .revealed
        .push(crate::model::RoundCard::EasternQuarry);
    g.public.accumulations.insert(Space::WesternQuarry, 2);
    g.public.accumulations.insert(Space::EasternQuarry, 1);
    let before = g.public.players[0].supply.food;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    assert_eq!(g.public.players[0].supply.food, before + 2);
}

#[test]
fn e158_only_counts_revealed_stone_spaces() {
    let mut g = new_game_with_cards(2, &["E158"]);
    // Only reveal WesternQuarry, not EasternQuarry
    g.public
        .revealed
        .push(crate::model::RoundCard::WesternQuarry);
    g.public.accumulations.insert(Space::WesternQuarry, 2);
    g.public.accumulations.insert(Space::EasternQuarry, 3); // Has stone but not revealed
    let before = g.public.players[0].supply.food;
    finish_2p_round(
        &mut g,
        [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
        ],
    );
    // Only WesternQuarry counts (revealed with stone), EasternQuarry not revealed
    assert_eq!(g.public.players[0].supply.food, before + 1);
}

#[test]
fn d130_builds_room_when_meeting_place_not_used_by_owner() {
    let mut g = new_game_with_cards(2, &["D130"]);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.reed = 2;
    g.apply_d130_recreational_carpenter(0, &[1]).unwrap();
    assert_eq!(g.public.players[0].farm[1].tile, Tile::Room);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // If owner used MeetingPlace, D130 is rejected.
    if g.public.used_by_player.len() < 2 {
        g.public.used_by_player.resize_with(2, Default::default);
    }
    g.public.used.insert(Space::MeetingPlace);
    g.public.used_by_player[0].insert(Space::MeetingPlace);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.reed = 2;
    assert!(g.apply_d130_recreational_carpenter(0, &[3]).is_err());
}

#[test]
fn e020_plows_when_owner_occupies_grain_and_vegetable_seeds() {
    let mut g = new_game_with_cards(2, &["E020"]);
    assert!(g.apply_e020_iron_hoe(0).is_err());
    if g.public.used_by_player.len() < 2 {
        g.public.used_by_player.resize_with(2, Default::default);
    }
    g.public.used.insert(Space::GrainSeeds);
    g.public.used_by_player[0].insert(Space::GrainSeeds);
    g.public.used.insert(Space::VegetableSeeds);
    g.public.used_by_player[0].insert(Space::VegetableSeeds);
    g.apply_e020_iron_hoe(0).unwrap();
    let fields = g.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    assert_eq!(fields, 1);
}

#[test]
fn e023_sows_single_crop_on_one_field() {
    let mut g = new_game_with_cards(2, &["E023"]);
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;
    g.apply_e023_apiary(0, 2, Crop::Grain).unwrap();
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

#[test]
fn e026_sows_only_in_rounds_7_and_9() {
    let mut g = new_game_with_cards(2, &["E026"]);
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;
    g.public.round = 6;
    assert!(g.apply_e026_sundial(0, &[(2, Crop::Grain)]).is_err());
    g.public.round = 7;
    g.apply_e026_sundial(0, &[(2, Crop::Grain)]).unwrap();
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

#[test]
fn e087_renovates_discounted_only_in_rounds_7_and_9() {
    let mut g = new_game_with_cards(2, &["E087"]);
    // 2 wooden rooms -> normally 2 clay + 1 reed; discounted -> 1 clay + 1 reed.
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.reed = 1;
    g.public.round = 8;
    assert!(g.apply_e087_master_renovator(0).is_err());
    g.public.round = 9;
    g.apply_e087_master_renovator(0).unwrap();
    assert_eq!(g.public.players[0].house, House::Clay);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);
}
