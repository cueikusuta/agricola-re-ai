//! Scenario tests for the Bureaucrat / Reeve / Overseer shared foundation
//! (`OnPlayGainByUnstartedRounds` + `AllPlayerEndGameBonus`) and its applied
//! cards: A136 監督官 (Drudgery Reeve), B136 執事 (House Steward),
//! C135 村長 (Constable), and C136 牧場長 (Ranch Provost).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    all_player_end_game_bonuses, lookup_unstarted_rounds_tier, unstarted_rounds_remaining,
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Crop, Pasture, Player, Tile};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::{score_with_cards, standings_with_cards};
use std::collections::{BTreeMap, BTreeSet};

fn combined_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_c_cards());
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
    // Cells 0, 5 are starting rooms. Fill the remaining 13 cells:
    // Cells 1, 2: grain field & vegetable field (2 fields => +1, grain 1 => +1, veg 1 => +1)
    p.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    // Cells 3..=14 (excluding 5 which is Room): 3 pastures covering all remaining 11 cells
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
    let expected_1369 = [
        (1, 4),
        (5, 4),
        (6, 3),
        (8, 3),
        (9, 2),
        (11, 2),
        (12, 1),
        (13, 1),
        (14, 0),
    ];
    for (round, expected) in expected_1369 {
        assert_eq!(
            lookup_unstarted_rounds_tier(round, &tier_1369),
            expected,
            "1/3/6/9 tier mismatch at round {round}"
        );
    }

    let tier_369 = [(3, 2), (6, 3), (9, 4)];
    let expected_369 = [
        (1, 4),
        (5, 4),
        (6, 3),
        (8, 3),
        (9, 2),
        (11, 2),
        (12, 0),
        (13, 0),
        (14, 0),
    ];
    for (round, expected) in expected_369 {
        assert_eq!(
            lookup_unstarted_rounds_tier(round, &tier_369),
            expected,
            "3/6/9 tier mismatch at round {round}"
        );
    }
}

#[test]
fn all_four_cards_registered_and_gated_to_three_plus_players() {
    let registry = build_default_registry().expect("default registry must build");

    for id in ["A136", "B136", "C135", "C136"] {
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
fn on_play_wood_gain_boundaries_for_a136_b136_c135_and_c136() {
    let set = combined_set();

    // A136 (BGA priority), B136, C135: 1/3/6/9 -> 1/2/3/4 wood (non-cumulative)
    for id in ["A136", "B136", "C135"] {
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

    // C136: 3/6/9 -> 2/3/4 wood (non-cumulative; 0 at round 12/13/14)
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
        let p = dispatch_card_at_round(&set, "C136", round);
        assert_eq!(
            p.supply.wood, expected_wood,
            "C136 at round {round} should grant {expected_wood} wood"
        );
    }
}

#[test]
fn a136_drudgery_reeve_scores_all_players_by_building_resource_thresholds() {
    let set = combined_set();
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("A136".to_owned());
    // Owner has 1 of each building resource -> +1
    p0.supply.wood = 1;
    p0.supply.clay = 2;
    p0.supply.reed = 3;
    p0.supply.stone = 1;

    // Opponent 1 has 3 of each building resource -> +5 (even though P0 played A136!)
    let mut p1 = Player::new(1, 0);
    p1.supply.wood = 3;
    p1.supply.clay = 4;
    p1.supply.reed = 3;
    p1.supply.stone = 5;

    // Opponent 2 has 2 of each -> +3
    let mut p2 = Player::new(2, 0);
    p2.supply.wood = 2;
    p2.supply.clay = 2;
    p2.supply.reed = 2;
    p2.supply.stone = 2;

    // Opponent 3 is missing stone -> 0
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
    // Opponent 1 (+5) beats P2 (+3), P0 (+1), P3 (0)
    assert_eq!(st.rank[1], 1);
    assert_eq!(st.rank[2], 2);
    assert_eq!(st.rank[0], 3);
    assert_eq!(st.rank[3], 4);
}

#[test]
fn b136_house_steward_awards_three_points_to_all_tied_most_rooms() {
    let set = combined_set();

    // Unique leader (opponent 1 has 4 rooms, owner has 3, opponent 2 has 2)
    let mut p0 = Player::new(0, 0);
    p0.played_cards.push("B136".to_owned());
    p0.farm[1].tile = Tile::Room; // 3 rooms

    let mut p1 = Player::new(1, 0);
    p1.farm[1].tile = Tile::Room;
    p1.farm[2].tile = Tile::Room; // 4 rooms

    let p2 = Player::new(2, 0); // 2 rooms

    let players = [p0.clone(), p1.clone(), p2.clone()];
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![0, 3, 0]);

    // 2-way tie at 4 rooms: both p0 and p1 get +3, p2 gets 0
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
    // Add a synthetic negative-printed-point card to verify negative printed points disqualify.
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "TEST_NEG_CARD".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: -1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });

    // P0: plays C135, zero negative points -> +3
    let mut p0 = zero_negative_player(0);
    p0.played_cards.push("C135".to_owned());

    // P1: opponent, zero negative points -> +3
    let p1 = zero_negative_player(1);

    // P2: has 1 begging card -> 0
    let mut p2 = zero_negative_player(2);
    p2.begging = 1;

    // P3: has 0 vegetables (-1 category) -> 0
    let mut p3 = zero_negative_player(3);
    p3.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };

    // P4: has a negative printed point card (even if offset by positive card_points) -> 0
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

    // Case 1: nobody has any pasture -> nobody gets +3
    let mut empty0 = Player::new(0, 0);
    empty0.played_cards.push("C136".to_owned());
    let empty1 = Player::new(1, 0);
    let empty2 = Player::new(2, 0);
    assert_eq!(
        all_player_end_game_bonuses(&set, &[empty0, empty1, empty2]),
        vec![0, 0, 0]
    );

    // Case 2: single-pasture capacity (not total farm capacity!)
    // P0 (owner): two separate 2-cell pastures (capacity 4 each -> max single = 4, total = 8)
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

    // P1 (opponent): one 2-cell pasture with 1 stable inside (capacity = 2*2*2 = 8 -> max single = 8)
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

    // P2 (opponent): one 4-cell pasture with no stable (capacity = 4*2 = 8 -> ties P1!)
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
fn multiple_all_player_bonus_cards_stack_cleanly_in_standings() {
    let set = combined_set();

    // P0 plays B136 (most rooms +3) and has 3 rooms + zero negatives
    let mut p0 = zero_negative_player(0);
    p0.played_cards.push("B136".to_owned());
    p0.farm[10].tile = Tile::Room; // replace 1 pasture cell with a 3rd room
    p0.pastures[2].cells = vec![13, 14];

    // P1 plays C135 (no negative points +3) and has 2 rooms + zero negatives
    let mut p1 = zero_negative_player(1);
    p1.played_cards.push("C135".to_owned());

    // P2 has 2 rooms + 1 begging card (loses both)
    let mut p2 = zero_negative_player(2);
    p2.begging = 1;

    let players = [p0, p1, p2];
    // P0 gets +3 (B136) + 3 (C135) = +6; P1 gets +3 (C135); P2 gets 0
    assert_eq!(all_player_end_game_bonuses(&set, &players), vec![6, 3, 0]);
    let st = standings_with_cards(&players, &set);
    assert_eq!(st.scores[0].categories["card_bonus"], 6);
    assert_eq!(st.scores[1].categories["card_bonus"], 3);
    assert_eq!(st.scores[2].categories["card_bonus"], 0);
}
