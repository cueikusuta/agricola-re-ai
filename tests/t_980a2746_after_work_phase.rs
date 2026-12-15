use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, verified_basic_card_set,
    CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, House, Space, Tile};

fn full_card_set(players: usize) -> CardSet {
    let mut defs = verified_basic_card_set(players).unwrap().definitions;
    if players < 3 {
        defs.extend(verified_band_c_cards().into_iter().filter(|c| {
            !matches!(
                c.id.as_str(),
                "C028"
                    | "C029"
                    | "C067"
                    | "C068"
                    | "C069"
                    | "C107"
                    | "C108"
                    | "C109"
                    | "C147"
                    | "C148"
                    | "C149"
            )
        }));
        defs.extend(verified_band_d_cards().into_iter().filter(|c| {
            !matches!(
                c.id.as_str(),
                "D028"
                    | "D029"
                    | "D067"
                    | "D068"
                    | "D069"
                    | "D107"
                    | "D108"
                    | "D109"
                    | "D147"
                    | "D148"
                    | "D149"
            )
        }));
        defs.extend(verified_band_e_cards().into_iter().filter(|c| {
            !matches!(
                c.id.as_str(),
                "E028"
                    | "E029"
                    | "E067"
                    | "E068"
                    | "E069"
                    | "E107"
                    | "E108"
                    | "E109"
                    | "E147"
                    | "E148"
                    | "E149"
            )
        }));
    } else {
        defs.extend(verified_band_c_cards());
        defs.extend(verified_band_d_cards());
        defs.extend(verified_band_e_cards());
    }
    CardSet { definitions: defs }
}

fn new_game_with_cards(players: usize, played_p0: &[&str]) -> Game {
    let cfg = Config {
        players,
        seed: 777,
        additional_action_space_enabled: false,
    };
    let hands = vec![vec![]; players];
    let mut g = Game::with_cards_and_hands(cfg, full_card_set(players), hands).unwrap();
    for id in played_p0 {
        g.cards.hands[0].retain(|c| c != id);
        g.public.players[0].played_cards.push((*id).to_owned());
    }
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
    let before = g.public.players[0].supply.food;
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
    // DayLaborer (+2) + B140 (+2) = +4
    assert_eq!(g.public.players[0].supply.food, before + 4);
}

#[test]
fn b140_does_not_trigger_without_farmyard_placement() {
    let mut g = new_game_with_cards(2, &["B140"]);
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
    assert_eq!(g.public.players[0].supply.food, before);
}

#[test]
fn b158_gains_five_food_when_forest_and_copse_both_occupied_in_4p() {
    let mut g = new_game_with_cards(4, &["B158"]);
    let before = g.public.players[0].supply.food;
    let spaces = [
        Space::Forest,
        Space::Copse,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::Fishing,
        Space::MeetingPlace,
    ];
    for sp in spaces {
        g.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .unwrap();
    }
    // B158 (+5 food) + GrainSeeds (0 food) = +5
    assert_eq!(g.public.players[0].supply.food, before + 5);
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
fn e143_gains_stone_and_food_from_round_3_when_clay_spaces_unoccupied() {
    let mut g = new_game_with_cards(2, &["E143"]);
    g.public.round = 3;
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
fn d130_builds_room_when_meeting_place_not_used_by_owner() {
    let mut g = new_game_with_cards(2, &["D130"]);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.reed = 2;
    g.apply_d130_recreational_carpenter(0, &[2]).unwrap();
    assert_eq!(g.public.players[0].farm[2].tile, Tile::Room);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // If owner used MeetingPlace, D130 is rejected.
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
