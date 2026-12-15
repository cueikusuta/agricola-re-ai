use agricola_re_ai::alt_action_access::{
    can_afford_occupation_with_substitution, ActionSourceKind,
};
use agricola_re_ai::card_special_ops::{DeclineImprovementChoice, ImprovementActionTier};
use agricola_re_ai::cards::{
    major_via_minor_allowed, verified_b_afterworker_simple_cards, verified_band_b_cards,
    verified_band_c_cards, verified_band_d_cards, verified_band_d_three_plus_player_cards,
    verified_band_e_cards, verified_basic_card_set, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, Space, Tile};

fn full_card_set() -> CardSet {
    let mut defs = verified_basic_card_set(2).unwrap().definitions;
    let existing: std::collections::HashSet<String> = defs.iter().map(|d| d.id.clone()).collect();
    defs.extend(
        verified_band_b_cards()
            .into_iter()
            .chain(verified_b_afterworker_simple_cards())
            .chain(verified_band_c_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_d_three_plus_player_cards())
            .chain(verified_band_e_cards())
            .filter(|c| {
                !existing.contains(&c.id)
                    && ["B103", "C027", "C096", "C140", "D021", "D131", "E060"]
                        .contains(&c.id.as_str())
            }),
    );
    CardSet { definitions: defs }
}

fn new_game_with_hand_p0(card_ids: &[&str]) -> Game {
    let cfg = Config {
        players: 2,
        seed: 888,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, full_card_set()).unwrap();
    g.public.start_player = 0;
    g.public.active_player = 0;
    for id in card_ids {
        if !g.cards.hands[0].iter().any(|c| c == id) {
            g.cards.hands[0].push((*id).to_owned());
        }
    }
    g
}

#[test]
fn b103_grants_wood_reed_on_play_and_registers_decline_rule() {
    let mut g = new_game_with_hand_p0(&["B103"]);
    let wood_before = g.public.players[0].supply.wood;
    let reed_before = g.public.players[0].supply.reed;
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B103".into(),
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.wood, wood_before + 1);
    assert_eq!(g.public.players[0].supply.reed, reed_before + 1);

    let food_before = g.public.players[0].supply.food;
    g.apply_decline_improvement_grants(
        0,
        &DeclineImprovementChoice {
            tier: ImprovementActionTier::MinorOnly,
            declined: true,
            activate_card_ids: None,
        },
    )
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, food_before + 1);

    let veg_before = g.public.players[0].supply.vegetable;
    g.apply_decline_improvement_grants(
        0,
        &DeclineImprovementChoice {
            tier: ImprovementActionTier::MajorOrMinor,
            declined: true,
            activate_card_ids: None,
        },
    )
    .unwrap();
    assert_eq!(g.public.players[0].supply.vegetable, veg_before + 1);
}

#[test]
fn c027_allows_workshops_via_minor_with_stone_discount() {
    let mut g = new_game_with_hand_p0(&["C027"]);
    g.public.players[0].supply.food = 1;
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C027".into(),
        },
    })
    .unwrap();
    assert!(major_via_minor_allowed(
        &g.card_set,
        &g.public.players[0].played_cards,
        Improvement::Joinery
    ));
    assert!(!major_via_minor_allowed(
        &g.card_set,
        &g.public.players[0].played_cards,
        Improvement::Fireplace2
    ));
}

#[test]
fn c096_allows_extra_major_improvement_for_one_food() {
    let mut g = new_game_with_hand_p0(&["C096"]);
    g.public.players[0].played_cards.push("C096".into());
    g.public.used.insert(Space::MajorImprovement);
    g.public
        .space_occupant_owner
        .insert(Space::MajorImprovement, 0);
    g.public.players[0].supply.food = 1;
    g.public.players[0].supply.clay = 2;
    g.apply_c096_extra_major_improvement(0, Improvement::Fireplace2)
        .unwrap();
    assert_eq!(g.public.players[0].supply.food, 0);
    assert!(g.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
}

#[test]
fn c140_gains_grain_on_play_and_registers_alternative_action_rule() {
    let mut g = new_game_with_hand_p0(&["C140"]);
    let grain_before = g.public.players[0].supply.grain;
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C140".into(),
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.grain, grain_before + 1);
    assert_eq!(g.public.players[0].alternative_action_rules.len(), 1);
    assert_eq!(
        g.public.players[0].alternative_action_rules[0].trigger,
        ActionSourceKind::MinorImprovement
    );
}

#[test]
fn d021_grants_family_growth_when_minor_declined_with_empty_room() {
    let mut g = new_game_with_hand_p0(&["D021"]);
    g.public.players[0].played_cards.push("D021".into());
    // Without empty room, rejected.
    assert!(g.apply_d021_after_minor_declined(0).is_err());
    // Add 3rd room so an empty room exists.
    g.public.players[0].farm[2].tile = Tile::Room;
    let people_before = g.public.players[0].family;
    g.apply_d021_after_minor_declined(0).unwrap();
    assert_eq!(g.public.players[0].family, people_before + 1);
}

#[test]
fn d131_gains_stone_on_play_and_allows_five_bottom_row_majors_via_minor() {
    let mut g = new_game_with_hand_p0(&["D131"]);
    let stone_before = g.public.players[0].supply.stone;
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D131".into(),
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.stone, stone_before + 1);
    assert_eq!(g.public.players[0].major_access_rules.len(), 1);
    for imp in [
        Improvement::ClayOven,
        Improvement::StoneOven,
        Improvement::Joinery,
        Improvement::Pottery,
        Improvement::Basketry,
    ] {
        assert!(major_via_minor_allowed(
            &g.card_set,
            &g.public.players[0].played_cards,
            imp
        ));
    }
    assert!(!major_via_minor_allowed(
        &g.card_set,
        &g.public.players[0].played_cards,
        Improvement::Well
    ));
}

#[test]
fn e060_gains_food_on_play_and_registers_occupation_substitution() {
    let mut g = new_game_with_hand_p0(&["E060"]);
    let food_before = g.public.players[0].supply.food;
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E060".into(),
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, food_before + 1);
    assert_eq!(g.public.players[0].occupation_cost_substitutions.len(), 1);
    g.public.players[0].supply.food = 0;
    g.public.players[0].supply.wood = 1;
    assert!(can_afford_occupation_with_substitution(
        &g.public.players[0],
        2
    ));
}
