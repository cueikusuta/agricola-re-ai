//! Scenario tests for the Bureaucrat / Reeve / Overseer shared foundation
//! (`OnPlayGainByUnstartedRounds` + `AllPlayerEndGameBonus`) and its 7 applied
//! cards: A136 監督官 (Drudgery Reeve), B136 執事 (House Steward),
//! C135 村長 (Constable), C136 牧場長 (Ranch Provost),
//! D135 園芸事務長 (Gardening Head Official), D136 家畜活動家 (Animal Activist),
//! and E135 ピクルス作り (Pickler).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    all_player_end_game_bonuses, lookup_unstarted_rounds_tier, unstarted_rounds_remaining,
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    CardState, PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Crop, Pasture, Player, Tile};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::{score_with_cards, standings_with_cards};
use std::collections::{BTreeMap, BTreeSet};

fn combined_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_c_cards());
    definitions.extend(verified_band_d_cards());
    definitions.extend(verified_band_e_cards());
    CardSet { definitions }
}

fn dispatch_card_at_round(set: &CardSet, card_id: &str, round: u8) -> Player {
    let mut cards = CardState {
        hands: vec![vec![card_id.to_owned()], vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
    players[0].played_cards.push(card_id.to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        card_id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("dispatch_play must succeed");
    assert!(
        pending.is_none(),
        "{card_id} must not create a pending decision"
    );
    players[0].clone()
}

/// Build a player whose base scoring has ZERO negative points:
/// - 2 rooms (wood = 0), 2 fields (grain + veg = 1 each), 3 pastures (holding sheep/boar/cattle)
/// - Every farmyard space used (no unused spaces)
/// - 0 begging cards
fn zero_negative_player(id: usize) -> Player {
    let mut p = Player::new(id, 0);
    p.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let p0_cells = vec![3, 4, 8, 9];
    let p1_cells = vec![6, 7, 11, 12];
    let p2_cells = vec![10, 13, 14];
    for &c in &p0_cells {
        p.farm[c].tile = Tile::Pasture { id: 0 };
    }
    for &c in &p1_cells {
        p.farm[c].tile = Tile::Pasture { id: 1 };
    }
    for &c in &p2_cells {
        p.farm[c].tile = Tile::Pasture { id: 2 };
    }
    p.pastures = vec![
        Pasture {
            id: 0,
            cells: p0_cells,
            animal: Some(Animal::Sheep),
            quantity: 1,
        },
        Pasture {
            id: 1,
            cells: p1_cells,
            animal: Some(Animal::Boar),
            quantity: 1,
        },
        Pasture {
            id: 2,
            cells: p2_cells,
            animal: Some(Animal::Cattle),
            quantity: 1,
        },
    ];
    p
}

#[test]
fn unstarted_rounds_helper_matches_revised_edition_boundaries() {
    assert_eq!(unstarted_rounds_remaining(1), 13);
    assert_eq!(unstarted_rounds_remaining(5), 9);
    assert_eq!(unstarted_rounds_remaining(6), 8);
    assert_eq!(unstarted_rounds_remaining(8), 6);
    assert_eq!(unstarted_rounds_remaining(9), 5);
    assert_eq!(unstarted_rounds_remaining(11), 3);
    assert_eq!(unstarted_rounds_remaining(12), 2);
    assert_eq!(unstarted_rounds_remaining(13), 1);
    assert_eq!(unstarted_rounds_remaining(14), 0);

    let tier_1369 = [(1, 1), (3, 2), (6, 3), (9, 4)];
    for (round, expected) in [
        (1, 4),
        (5, 4),
        (6, 3),
        (8, 3),
        (9, 2),
        (11, 2),
        (12, 1),
        (13, 1),
        (14, 0),
    ] {
        assert_eq!(
            lookup_unstarted_rounds_tier(round, &tier_1369),
            expected,
            "1/3/6/9 tier mismatch at round {round}"
        );
    }

    let tier_369 = [(3, 2), (6, 3), (9, 4)];
    for (round, expected) in [
        (1, 4),
        (5, 4),
        (6, 3),
        (8, 3),
        (9, 2),
        (11, 2),
        (12, 0),
        (13, 0),
        (14, 0),
    ] {
        assert_eq!(
            lookup_unstarted_rounds_tier(round, &tier_369),
            expected,
            "3/6/9 tier mismatch at round {round}"
        );
    }
}

#[test]
fn all_seven_cards_registered_and_gated_to_three_plus_players() {
    let registry = build_default_registry().expect("default registry must build");

    for id in ["A136", "B136", "C135", "C136", "D135", "D136", "E135"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must be present in default registry"));
        let card = registry.get(card_id).expect("card must be retrievable");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )),
            "{id} must declare MinimumPlayers(3) prerequisite"
        );
        assert!(
            card.effects
                .iter()
                .any(|e| matches!(e, CardEffect::OnPlayGainByUnstartedRounds { .. })),
            "{id} must carry OnPlayGainByUnstartedRounds"
        );
        assert!(
            card.effects
                .iter()
                .any(|e| matches!(e, CardEffect::AllPlayerEndGameBonus { .. })),
            "{id} must carry AllPlayerEndGameBonus"
        );
    }
}

#[test]
fn on_play_wood_gain_boundaries_for_all_seven_cards() {
    let set = combined_set();

    // B136, C135, E135: 1/3/6/9 -> 1/2/3/4 wood (non-cumulative)
    for id in ["B136", "C135", "E135"] {
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 1),
            (13, 1),
            (14, 0),
        ] {
            let p = dispatch_card_at_round(&set, id, round);
            assert_eq!(
                p.supply.wood, expected_wood,
                "{id} at round {round} should grant {expected_wood} wood"
            );
        }
    }

    // A136, C136, D135, D136: 3/6/9 -> 2/3/4 wood (non-cumulative; 0 at round 12/13/14)
    for id in ["A136", "C136", "D135", "D136"] {
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 0),
            (13, 0),
            (14, 0),
        ] {
            let p = dispatch_card_at_round(&set, id, round);
            assert_eq!(
                p.supply.wood, expected_wood,
                "{id} at round {round} should grant {expected_wood} wood"
            );
        }
    }
}

#[test]
fn a136_drudgery_reeve_scores_all_players_by_building_resource_thresholds() {
    let set = combined_set();
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("A136".to_owned());
    p0.supply.wood = 1;
    p0.supply.clay = 2;
    p0.supply.reed = 3;
    p0.supply.stone = 1;

    let mut p1 = Player::new(1, 0);
    p1.supply.wood = 3;
    p1.supply.clay = 4;
    p1.supply.reed = 3;
    p1.supply.stone = 5;

    let mut p2 = Player::new(2, 0);
    p2.supply.wood = 2;
    p2.supply.clay = 2;
    p2.supply.reed = 2;
    p2.supply.stone = 2;

    let mut p3 = Player::new(3, 0);
    p3.supply.wood = 5;
    p3.supply.clay = 5;
    p3.supply.reed = 5;
    p3.supply.stone = 0;

    let players = [p0, p1, p2, p3];
    assert_eq!(
        all_player_end_game_bonuses(&set, &players),
        vec![1, 5, 3, 0]
    );

    let st = standings_with_cards(&players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 1);
    assert_eq!(st.scores[1].categories["card_bonus"], 5);
    assert_eq!(st.scores[2].categories["card_bonus"], 3);
    assert_eq!(st.scores[3].categories["card_bonus"], 0);
    assert_eq!(st.rank[1], 1);
    assert_eq!(st.rank[2], 2);
    assert_eq!(st.rank[0], 3);
    assert_eq!(st.rank[3], 4);
}

#[test]
fn b136_house_steward_awards_three_points_to_all_tied_most_rooms() {
    let set = combined_set();

    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("B136".to_owned());
    p0.farm[1].tile = Tile::Room; // 3 rooms

    let mut p1 = Player::new(1, 0);
    p1.farm[1].tile = Tile::Room;
    p1.farm[2].tile = Tile::Room; // 4 rooms

    let p2 = Player::new(2, 0); // 2 rooms

    let players = [p0.clone(), p1.clone(), p2.clone()];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![0, 3, 0]);

    p0.farm[2].tile = Tile::Room; // now 4 rooms
    let tied_players = [p0, p1, p2];
    assert_eq!(
        all_player_end_game_bonuses(&set, &tied_players),
        vec![3, 3, 0]
    );
    let st = standings_with_cards(&tied_players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 3);
    assert_eq!(st.scores[1].categories["card_bonus"], 3);
    assert_eq!(st.scores[2].categories["card_bonus"], 0);
}

#[test]
fn c135_constable_awards_three_points_only_with_zero_negative_points() {
    let mut set = combined_set();
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "TEST_NEG_CARD".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: -1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });

    let mut p0 = zero_negative_player(0);
    p0.played_cards.push("C135".to_owned());

    let p1 = zero_negative_player(1);

    let mut p2 = zero_negative_player(2);
    p2.begging = 1;

    let mut p3 = zero_negative_player(3);
    p3.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };

    let mut p4 = zero_negative_player(4);
    p4.played_cards.push("TEST_NEG_CARD".to_owned());
    p4.card_points = 5;

    let players = [p0, p1, p2, p3, p4];
    assert_eq!(
        all_player_end_game_bonuses(&set, &players),
        vec![3, 3, 0, 0, 0]
    );

    let st = standings_with_cards(&players, &set);
    assert_eq!(
        st.scores[0].total,
        score_with_cards(&players[0], &set).total + 3
    );
    assert_eq!(
        st.scores[1].total,
        score_with_cards(&players[1], &set).total + 3
    );
    assert_eq!(
        st.scores[2].total,
        score_with_cards(&players[2], &set).total
    );
    assert_eq!(
        st.scores[3].total,
        score_with_cards(&players[3], &set).total
    );
    assert_eq!(
        st.scores[4].total,
        score_with_cards(&players[4], &set).total
    );
}

#[test]
fn c136_ranch_provost_compares_highest_single_pasture_capacity_and_requires_pasture() {
    let set = combined_set();

    let mut empty0 = Player::new(0, 0);
    empty0.played_cards.push("C136".to_owned());
    let empty1 = Player::new(1, 0);
    let empty2 = Player::new(2, 0);
    assert_eq!(
        all_player_end_game_bonuses(&set, &[empty0, empty1, empty2]),
        vec![0, 0, 0]
    );

    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("C136".to_owned());
    p0.pastures = vec![
        Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: None,
            quantity: 0,
        },
        Pasture {
            id: 1,
            cells: vec![3, 4],
            animal: None,
            quantity: 0,
        },
    ];

    let mut p1 = Player::new(1, 0);
    p1.farm[1].tile = Tile::Pasture { id: 0 };
    p1.farm[1].stable = true;
    p1.farm[2].tile = Tile::Pasture { id: 0 };
    p1.pastures = vec![Pasture {
        id: 0,
        cells: vec![1, 2],
        animal: None,
        quantity: 0,
    }];

    let mut p2 = Player::new(2, 0);
    p2.pastures = vec![Pasture {
        id: 0,
        cells: vec![1, 2, 3, 4],
        animal: None,
        quantity: 0,
    }];

    let players = [p0, p1, p2];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![0, 3, 3]);
}

#[test]
fn d135_gardening_head_official_scores_most_field_vegetables_including_all_zero_tie() {
    let set = combined_set();

    // Case 1: all players have 0 vegetables in fields (even if supply has vegetables) -> all tie -> +2 each
    let mut z0 = Player::new(0, 0);
    z0.played_cards.push("D135".to_owned());
    z0.supply.vegetable = 5; // supply vegetables do NOT count for D135!
    let z1 = Player::new(1, 0);
    let z2 = Player::new(2, 0);
    assert_eq!(
        all_player_end_game_bonuses(&set, &[z0, z1, z2]),
        vec![2, 2, 2]
    );

    // Case 2: P1 and P2 tie at 2 field vegetables, P0 has 1 field vegetable (+ 4 in supply)
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("D135".to_owned());
    p0.supply.vegetable = 4;
    p0.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    let mut p1 = Player::new(1, 0);
    p1.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    let mut p2 = Player::new(2, 0);
    p2.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p2.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    let players = [p0, p1, p2];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![0, 2, 2]);
    let st = standings_with_cards(&players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 0);
    assert_eq!(st.scores[1].categories["card_bonus"], 2);
    assert_eq!(st.scores[2].categories["card_bonus"], 2);
}

#[test]
fn d136_animal_activist_scores_most_fenced_stables_including_all_zero_tie() {
    let set = combined_set();

    // Case 1: all players have 0 fenced stables (unfenced stables don't count!) -> all tie -> +2 each
    let mut z0 = Player::new(0, 0);
    z0.played_cards.push("D136".to_owned());
    z0.farm[1].stable = true; // unfenced!
    let z1 = Player::new(1, 0);
    let z2 = Player::new(2, 0);
    assert_eq!(
        all_player_end_game_bonuses(&set, &[z0, z1, z2]),
        vec![2, 2, 2]
    );

    // Case 2: P0 has 1 fenced + 1 unfenced, P1 has 2 fenced, P2 has 2 fenced -> P1 & P2 get +2
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("D136".to_owned());
    p0.farm[1].tile = Tile::Pasture { id: 0 };
    p0.farm[1].stable = true;
    p0.farm[2].stable = true; // unfenced

    let mut p1 = Player::new(1, 0);
    p1.farm[1].tile = Tile::Pasture { id: 0 };
    p1.farm[1].stable = true;
    p1.farm[2].tile = Tile::Pasture { id: 0 };
    p1.farm[2].stable = true;

    let mut p2 = Player::new(2, 0);
    p2.farm[1].tile = Tile::Pasture { id: 0 };
    p2.farm[1].stable = true;
    p2.farm[3].tile = Tile::Pasture { id: 1 };
    p2.farm[3].stable = true;

    let players = [p0, p1, p2];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![0, 2, 2]);
}

#[test]
fn e135_pickler_scores_most_total_vegetables_including_all_zero_tie() {
    let set = combined_set();

    // Case 1: all players have 0 vegetables -> all tie -> +3 each
    let mut z0 = Player::new(0, 0);
    z0.played_cards.push("E135".to_owned());
    let z1 = Player::new(1, 0);
    let z2 = Player::new(2, 0);
    assert_eq!(
        all_player_end_game_bonuses(&set, &[z0, z1, z2]),
        vec![3, 3, 3]
    );

    // Case 2: P0 has 2 in field + 1 in supply = 3; P1 has 3 in supply = 3; P2 has 2 in field = 2
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("E135".to_owned());
    p0.supply.vegetable = 1;
    p0.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    let mut p1 = Player::new(1, 0);
    p1.supply.vegetable = 3;

    let mut p2 = Player::new(2, 0);
    p2.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    let players = [p0, p1, p2];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![3, 3, 0]);
    let st = standings_with_cards(&players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 3);
    assert_eq!(st.scores[1].categories["card_bonus"], 3);
    assert_eq!(st.scores[2].categories["card_bonus"], 0);
}

#[test]
fn multiple_all_player_bonus_cards_stack_cleanly_in_standings() {
    let set = combined_set();

    let mut p0 = zero_negative_player(0);
    p0.played_cards.push("B136".to_owned());
    p0.farm[10].tile = Tile::Room; // 3rd room
    p0.pastures[2].cells = vec![13, 14];

    let mut p1 = zero_negative_player(1);
    p1.played_cards.push("C135".to_owned());

    let mut p2 = zero_negative_player(2);
    p2.begging = 1;

    let players = [p0, p1, p2];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![6, 3, 0]);
    let st = standings_with_cards(&players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 6);
    assert_eq!(st.scores[1].categories["card_bonus"], 3);
    assert_eq!(st.scores[2].categories["card_bonus"], 0);
}
