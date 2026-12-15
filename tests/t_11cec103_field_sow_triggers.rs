use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_d_three_plus_player_cards, verified_band_e_cards, verified_basic_card_set,
    CardSet,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Pasture, RoundCard, Space, Tile};

fn full_card_set() -> CardSet {
    let target_ids = [
        "A073", "A079", "A105", "C037", "C048", "C073", "C080", "D058", "D104", "E071", "E079",
        "E164",
    ];
    let mut defs = verified_basic_card_set(2).unwrap().definitions;
    defs.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_c_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_d_three_plus_player_cards())
            .chain(verified_band_e_cards())
            .filter(|c| target_ids.contains(&c.id.as_str())),
    );
    CardSet { definitions: defs }
}

fn new_game_with_played(played_p0: &[&str]) -> Game {
    let cfg = Config {
        players: 2,
        seed: 909,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, full_card_set()).unwrap();
    for id in played_p0 {
        g.cards.hands[0].retain(|c| c != id);
        g.public.players[0].played_cards.push((*id).to_owned());
    }
    g
}

fn reveal_round_card(g: &mut Game, card: RoundCard) {
    if let Some(pos) = g.hidden_round_deck.iter().position(|&c| c == card) {
        let popped = g.hidden_round_deck.remove(pos);
        g.public.revealed.push(popped);
        g.public.round = g.public.revealed.len() as u8;
    }
}

#[test]
fn a079_c073_d058_e071_e079_trigger_on_unconditional_sow() {
    let mut g = new_game_with_played(&["A079", "C073", "D058", "E071", "E079"]);
    reveal_round_card(&mut g, RoundCard::GrainUtilization);
    // Add a pasture at cell 7 (adjacent to cell 2) so E071 adds +1 crop on cell 2,
    // while fields at cells 2 and 3 remain orthogonally connected.
    g.public.players[0].farm[7].tile = Tile::Pasture { id: 1 };
    g.public.players[0]
        .fences
        .extend(agricola_re_ai::model::cell_edges(7));
    g.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![7],
        animal: None,
        quantity: 0,
    });
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    g.public.players[0].supply.vegetable = 1;
    let clay_before = g.public.players[0].supply.clay;
    let stone_before = g.public.players[0].supply.stone;
    let grain_before = g.public.players[0].supply.grain;
    let food_before = g.public.players[0].supply.food;

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Vegetable,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();

    // A079: +1 clay, +1 stone; E079: +1 stone -> stone +2
    assert_eq!(g.public.players[0].supply.clay, clay_before + 1);
    assert_eq!(g.public.players[0].supply.stone, stone_before + 2);
    // C073 (round <= 10): +1 grain
    assert_eq!(g.public.players[0].supply.grain, grain_before + 1);
    // D058: 2 vegetable fields (existing cell 4 + newly sown cell 2) -> +2 food
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
    // E071: cell 2 adjacent to pasture at cell 3 -> normal 2 veg + 1 extra = 3
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 3
        }
    );
}

#[test]
fn c073_gains_vegetable_from_round_11() {
    let mut g = new_game_with_played(&["C073"]);
    reveal_round_card(&mut g, RoundCard::GrainUtilization);
    g.public.round = 11;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;
    let veg_before = g.public.players[0].supply.vegetable;
    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.vegetable, veg_before + 1);
}

#[test]
fn a105_d104_e164_differentiate_per_field_vs_once_per_event() {
    let mut g = new_game_with_played(&["A105", "D104", "E164"]);
    g.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![10, 11],
        animal: None,
        quantity: 0,
    });
    let clay_before = g.public.players[0].supply.clay;
    let wood_before = g.public.players[0].supply.wood;
    let food_before = g.public.players[0].supply.food;

    // Simulate gaining 2 fields in one event:
    // A105 -> +2 clay, +2 food (per field)
    // D104 -> +1 wood, +1 food (once per event)
    // E164 -> +2 sheep (per field)
    g.dispatch_after_fields_gained(0, 2).unwrap();
    assert_eq!(g.public.players[0].supply.clay, clay_before + 2);
    assert_eq!(g.public.players[0].supply.wood, wood_before + 1);
    assert_eq!(g.public.players[0].supply.food, food_before + 3);
    assert_eq!(g.public.players[0].pastures[0].animal, Some(Animal::Sheep));
    assert_eq!(g.public.players[0].pastures[0].quantity, 2);
}

#[test]
fn c037_requires_food_on_field_placement_and_blocks_if_unaffordable() {
    let mut g = new_game_with_played(&["C037"]);
    g.public.players[0].supply.food = 0;
    assert!(g
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .is_err());

    g.public.players[0].supply.food = 1;
    g.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, 0);
}

#[test]
fn c048_gains_food_per_unused_farm_space_consumed() {
    let mut g = new_game_with_played(&["C048"]);
    let food_before = g.public.players[0].supply.food;
    g.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, food_before + 1);
}

#[test]
fn a073_and_c080_atomic_helpers_work() {
    let mut g = new_game_with_played(&["A073", "C080"]);
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;
    g.apply_a073_extra_sow(
        0,
        &[Plant {
            cell: 2,
            crop: Crop::Grain,
            extra: false,
        }],
    )
    .unwrap();
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );

    g.public.players[0].supply.food = 2;
    let stone_before = g.public.players[0].supply.stone;
    g.apply_c080_rocky_ground(0, 2).unwrap();
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_eq!(g.public.players[0].supply.stone, stone_before + 2);
}
