//! End-to-end Rust scenario tests for the 11 endgame-scoring cards:
//! A136, B039, B133, C133, C135, D029, D033, D154, D157, E154, E159.
//!
//! Each card covers boundary conditions (0, upper bound/cap, ties) and key
//! cross-card or engine interactions (C133+Joinery, B133+C135, E159+C135,
//! D157 non-retroactive + tie, E154 pre/post-stone, D154 renovation-only discount).

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Good, House, Improvement, RoundCard, Space};
use agricola_re_ai::score::{score_with_cards_in_state, standings_with_cards_in_state};

/// Populate player `p`'s farmyard so every base scoring category is >= 0 and unused = 0.
fn make_zero_negative_farm(s: &mut Scenario, p: usize) {
    // Rooms already at cells 0 and 5.
    s.set_field(p, 1, Some((Crop::Grain, 1)));
    s.set_field(p, 2, Some((Crop::Vegetable, 1)));
    s.add_pasture(p, 0, vec![3, 4, 8, 9], Some(Animal::Sheep), 1);
    s.add_pasture(p, 1, vec![6, 7, 11, 12], Some(Animal::Boar), 1);
    s.add_pasture(p, 2, vec![10, 13, 14], Some(Animal::Cattle), 1);
}

#[test]
fn a136_remaining_rounds_on_play_and_all_players_building_thresholds() {
    // Play-time remaining rounds: 14 - round -> 3/6/9 => 2/3/4 wood (single tier), <3 => 0.
    for (round, expected_wood) in [(12, 0), (11, 2), (8, 3), (5, 4)] {
        let mut s = Scenario::new(3);
        s.set_round(round);
        s.set_good(0, Good::Wood, 0);
        s.give_hand_card(0, "A136");
        s.play_occupation("A136").expect("A136 plays in 3p");
        assert_eq!(
            s.good(0, Good::Wood),
            expected_wood,
            "A136 at round {round} (remaining {})",
            14 - round
        );
    }

    // End-game scoring applies to ALL players: 0 / 1 / 2 / 3+ of each building resource -> 0 / 1 / 3 / 5.
    let mut s = Scenario::new(3);
    s.place_played_card(0, "A136");
    // P0: 0 of stone -> 0 pts
    s.set_good(0, Good::Wood, 3);
    s.set_good(0, Good::Clay, 3);
    s.set_good(0, Good::Reed, 3);
    s.set_good(0, Good::Stone, 0);
    // P1 (non-owner): 2 of each -> 3 pts
    s.set_good(1, Good::Wood, 2);
    s.set_good(1, Good::Clay, 5);
    s.set_good(1, Good::Reed, 2);
    s.set_good(1, Good::Stone, 4);
    // P2 (non-owner): 3+ of each -> 5 pts (cap)
    s.set_good(2, Good::Wood, 4);
    s.set_good(2, Good::Clay, 3);
    s.set_good(2, Good::Reed, 6);
    s.set_good(2, Good::Stone, 3);

    let st = standings_with_cards_in_state(&s.game.public, &s.game.card_set);
    assert_eq!(st.scores[0].categories["card_bonus"], 0);
    assert_eq!(st.scores[1].categories["card_bonus"], 3);
    assert_eq!(st.scores[2].categories["card_bonus"], 5);
}

#[test]
fn b039_cost_prereq_field_phase_and_sheep_triplets_scoring() {
    // Prereq: 2+ occupations; Cost: 2 wood (verified Lookout/BGA #42953).
    let mut blocked_occ = Scenario::new(2);
    blocked_occ.add_played_occupations(0, 1, &[]);
    blocked_occ.set_good(0, Good::Wood, 2);
    blocked_occ.give_hand_card(0, "B039");
    assert!(
        blocked_occ.play_minor("B039").is_err(),
        "B039 requires 2 occupations"
    );

    let mut blocked_cost = Scenario::new(2);
    blocked_cost.add_played_occupations(0, 2, &[]);
    blocked_cost.set_good(0, Good::Wood, 1);
    blocked_cost.give_hand_card(0, "B039");
    assert!(
        blocked_cost.play_minor("B039").is_err(),
        "B039 costs 2 wood, not 1"
    );

    let mut ok = Scenario::new(2);
    ok.add_played_occupations(0, 2, &[]);
    ok.set_good(0, Good::Wood, 2);
    ok.give_hand_card(0, "B039");
    ok.play_minor("B039")
        .expect("B039 plays with 2 occ + 2 wood");
    assert_eq!(ok.good(0, Good::Wood), 0);
    assert_eq!(ok.player(0).card_points, 1);

    // Field phase: 0/1/3/4/6/7/10 sheep -> 0/1/1/2/2/3/3 food.
    let mut base = Scenario::new(2);
    base.set_round(4);
    base.set_good(0, Good::Food, 10);
    base.set_good(1, Good::Food, 10);
    base.finish_round();
    let baseline_food = base.good(0, Good::Food);

    for (sheep, expected_food_gain) in [(0, 0), (1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (10, 3)] {
        let mut s = Scenario::new(2);
        s.set_round(4);
        s.place_played_card(0, "B039");
        // Give enough pasture capacity for up to 10 sheep (cells 1..=4, 6..=9 => 8 cells = cap 16).
        if sheep > 0 {
            s.add_pasture(
                0,
                0,
                vec![1, 2, 3, 4, 6, 7, 8, 9],
                Some(Animal::Sheep),
                sheep,
            );
        }
        s.set_good(0, Good::Food, 10);
        s.set_good(1, Good::Food, 10);
        s.finish_round();
        assert_eq!(
            s.good(0, Good::Food),
            baseline_food + expected_food_gain,
            "B039 field phase with {sheep} sheep"
        );
    }

    // End-game scoring: 1 bonus pt per 3 sheep (truncated).
    for (sheep, expected_bonus) in [(0, 0), (2, 0), (3, 1), (5, 1), (6, 2), (9, 3)] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B039");
        if sheep > 0 {
            s.add_pasture(
                0,
                0,
                vec![1, 2, 3, 4, 6, 7, 8, 9],
                Some(Animal::Sheep),
                sheep,
            );
        }
        let sc = score_with_cards_in_state(&s.game.public, 0, &s.game.card_set);
        assert_eq!(
            sc.categories["card_bonus"], expected_bonus,
            "B039 scoring with {sheep} sheep"
        );
    }
}

#[test]
fn b133_start_of_scoring_vegetables_bounds_and_c135_interaction() {
    // 0 case: min(0 majors, 2 minors, 2 occs) = 0 -> vegetables stays -1.
    let mut s0 = Scenario::new(3);
    s0.place_played_card(0, "B133");
    s0.add_played_minors(0, 2, &[]);
    let sc0 = score_with_cards_in_state(&s0.game.public, 0, &s0.game.card_set);
    assert_eq!(sc0.categories["vegetables"], -1);

    // Cap case: min(5, 5, 5) = 5 vegetables -> capped at 4 points in vegetables category.
    let mut s_cap = Scenario::new(3);
    s_cap.place_played_card(0, "B133");
    s_cap.add_played_occupations(0, 4, &[]); // + B133 = 5 occs
    s_cap.add_played_minors(0, 5, &[]);
    for imp in [
        Improvement::Fireplace2,
        Improvement::Hearth4,
        Improvement::ClayOven,
        Improvement::StoneOven,
        Improvement::Well,
    ] {
        s_cap.add_major(0, imp);
    }
    let sc_cap = score_with_cards_in_state(&s_cap.game.public, 0, &s_cap.game.card_set);
    assert_eq!(sc_cap.categories["vegetables"], 4);

    // Interaction with C135: B133 turns -1 vegetables into +1 BEFORE C135 zero-negative check.
    let mut s_int = Scenario::new(3);
    make_zero_negative_farm(&mut s_int, 0);
    s_int.set_field(0, 2, None); // remove vegetable so base vegetables = -1
    s_int.place_played_card(0, "B133");
    s_int.add_played_minors(0, 1, &[]);
    s_int.add_major(0, Improvement::Fireplace2);
    s_int.place_played_card(1, "C135");

    let sc_int = score_with_cards_in_state(&s_int.game.public, 0, &s_int.game.card_set);
    assert_eq!(sc_int.categories["vegetables"], 1);
    assert_eq!(sc_int.categories["card_bonus"], 3);
}

#[test]
fn c133_wood_stone_pairs_and_joinery_exclusion_optimization() {
    // Without Joinery: min(wood, stone) pairs.
    for (wood, stone, expected) in [(0, 5, 0), (3, 0, 0), (3, 2, 2), (4, 4, 4)] {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "C133");
        s.set_good(0, Good::Wood, wood);
        s.set_good(0, Good::Stone, stone);
        let sc = score_with_cards_in_state(&s.game.public, 0, &s.game.card_set);
        assert_eq!(sc.categories["card_bonus"], expected);
    }

    // With Joinery (3/5/7 wood -> 1/2/3 craft_bonus):
    // 5 wood + 2 stone: base Joinery = 2. Best split: k=2 pairs -> 2 Soldier + Joinery(3 wood)=1 = 3 total (+1 card_bonus).
    let mut s1 = Scenario::new(3);
    s1.place_played_card(0, "C133");
    s1.add_major(0, Improvement::Joinery);
    s1.set_good(0, Good::Wood, 5);
    s1.set_good(0, Good::Stone, 2);
    let sc1 = score_with_cards_in_state(&s1.game.public, 0, &s1.game.card_set);
    assert_eq!(sc1.categories["craft_bonus"], 2);
    assert_eq!(sc1.categories["card_bonus"], 1);

    // 7 wood + 1 stone with Joinery: k=0 gives Joinery 3 + Soldier 0 = 3; k=1 gives Joinery 2 + Soldier 1 = 3 -> card_bonus = 0.
    let mut s2 = Scenario::new(3);
    s2.place_played_card(0, "C133");
    s2.add_major(0, Improvement::Joinery);
    s2.set_good(0, Good::Wood, 7);
    s2.set_good(0, Good::Stone, 1);
    let sc2 = score_with_cards_in_state(&s2.game.public, 0, &s2.game.card_set);
    assert_eq!(sc2.categories["craft_bonus"], 3);
    assert_eq!(sc2.categories["card_bonus"], 0);
}

#[test]
fn c135_remaining_rounds_and_zero_negative_all_players_with_e159() {
    // On play: 1/3/6/9 remaining rounds -> 1/2/3/4 wood (single tier), round 14 (0 left) -> 0 wood.
    for (round, expected_wood) in [(14, 0), (13, 1), (11, 2), (8, 3), (5, 4)] {
        let mut s = Scenario::new(3);
        s.set_round(round);
        s.set_good(0, Good::Wood, 0);
        s.give_hand_card(0, "C135");
        s.play_occupation("C135").expect("C135 plays in 3p");
        assert_eq!(s.good(0, Good::Wood), expected_wood);
    }

    // All players with zero negative points get +3; begging card disqualifies; E159 family-rate does NOT disqualify.
    let mut s = Scenario::new(4);
    s.place_played_card(0, "C135");
    make_zero_negative_farm(&mut s, 0); // P0: zero negatives -> +3
    make_zero_negative_farm(&mut s, 1);
    s.game.public.players[1].begging = 1; // P1: begging -> 0
    make_zero_negative_farm(&mut s, 2);
    s.place_played_card(2, "E159"); // P2: E159 (-2 family rate adj) + C135 (+3) = +1 card_bonus
                                    // P3: empty farm (has negatives) -> 0

    let st = standings_with_cards_in_state(&s.game.public, &s.game.card_set);
    assert_eq!(st.scores[0].categories["card_bonus"], 3);
    assert_eq!(st.scores[1].categories["card_bonus"], 0);
    assert_eq!(st.scores[2].categories["card_bonus"], 3 - 2);
    assert_eq!(st.scores[3].categories["card_bonus"], 0);
}

#[test]
fn d029_species_in_single_unfenced_stable_bounds() {
    // 0 unfenced stables -> 0 pts.
    let mut s0 = Scenario::new(2);
    s0.place_played_card(0, "D029");
    assert_eq!(
        score_with_cards_in_state(&s0.game.public, 0, &s0.game.card_set).categories["card_bonus"],
        0
    );

    // 1 unfenced stable each for sheep, boar, cattle -> cap 3 pts.
    let mut s_max = Scenario::new(2);
    s_max.place_played_card(0, "D029");
    for (cell, animal) in [(1, Animal::Sheep), (2, Animal::Boar), (3, Animal::Cattle)] {
        s_max.set_stable(0, cell);
        s_max.game.public.players[0].farm[cell].stable_animal = Some(animal);
    }
    assert_eq!(
        score_with_cards_in_state(&s_max.game.public, 0, &s_max.game.card_set).categories
            ["card_bonus"],
        3
    );

    // 2 unfenced stables with sheep -> sheep disqualifies (scores 0); fenced pasture stable ignored.
    let mut s_dup = Scenario::new(2);
    s_dup.place_played_card(0, "D029");
    s_dup.set_stable(0, 1);
    s_dup.game.public.players[0].farm[1].stable_animal = Some(Animal::Sheep);
    s_dup.set_stable(0, 2);
    s_dup.game.public.players[0].farm[2].stable_animal = Some(Animal::Sheep);
    // Boar in 1 unfenced stable -> +1 pt.
    s_dup.set_stable(0, 3);
    s_dup.game.public.players[0].farm[3].stable_animal = Some(Animal::Boar);
    // Cattle in a FENCED pasture with a stable -> does not count as unfenced.
    s_dup.add_pasture(0, 0, vec![4], Some(Animal::Cattle), 1);
    s_dup.set_stable(0, 4);
    assert_eq!(
        score_with_cards_in_state(&s_dup.game.public, 0, &s_dup.game.card_set).categories
            ["card_bonus"],
        1
    );
}

#[test]
fn d033_wood_house_prereq_and_stone_house_adjacent_unused_spaces() {
    // Prereq: must be Wood house.
    let mut blocked = Scenario::new(2);
    blocked.set_house(0, House::Clay);
    blocked.set_good(0, Good::Wood, 3);
    blocked.set_good(0, Good::Stone, 1);
    blocked.give_hand_card(0, "D033");
    assert!(
        blocked.play_minor("D033").is_err(),
        "D033 cannot be played from a Clay house"
    );

    let mut ok = Scenario::new(2);
    ok.set_house(0, House::Wood);
    ok.set_good(0, Good::Wood, 3);
    ok.set_good(0, Good::Stone, 1);
    ok.give_hand_card(0, "D033");
    ok.play_minor("D033")
        .expect("D033 plays from Wood house with 3 wood + 1 stone");
    assert_eq!(ok.good(0, Good::Wood), 0);
    assert_eq!(ok.good(0, Good::Stone), 0);

    // Scoring in Clay house -> 0 bonus.
    ok.set_house(0, House::Clay);
    assert_eq!(
        score_with_cards_in_state(&ok.game.public, 0, &ok.game.card_set).categories["card_bonus"],
        0
    );

    // Scoring in Stone house: rooms at cells 0 and 5 (row 0 col 0, row 1 col 0).
    // Orthogonally adjacent cells to {0, 5} are: 1, 6, 10 (3 cells).
    // Put a field on cell 1 -> remaining unused adjacent cells = {6, 10} = 2 cells -> +4 bonus pts.
    // Diagonal cell 11 is unused but NOT orthogonally adjacent.
    ok.set_house(0, House::Stone);
    ok.set_field(0, 1, None);
    let sc = score_with_cards_in_state(&ok.game.public, 0, &ok.game.card_set);
    assert_eq!(sc.categories["card_bonus"], 4);
    assert_eq!(sc.categories["unused"], -12);
}

#[test]
fn d154_stone_renovation_discount_and_other_players_stone_houses() {
    let mut s = Scenario::new(4);
    s.set_round(5);
    s.reveal_round_card(RoundCard::HouseRedevelopment);
    s.set_house(0, House::Clay);
    s.set_rooms(0, 3); // 3 rooms -> normally 3 stone + 1 reed to renovate to Stone
    s.set_good(0, Good::Stone, 1);
    s.set_good(0, Good::Reed, 1);
    s.give_hand_card(0, "D154");
    s.play_occupation("D154").expect("D154 plays in 4p");

    // Advance back to player 0's turn to renovate Clay -> Stone paying only 1 stone (3 - 2 = 1).
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(Space::ReedBank, Detail::None);
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Stone);
    assert_eq!(s.good(0, Good::Stone), 0);

    // Scoring: +1 per OTHER player in a stone house (0 / 2 / 3; own stone house does not count).
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        0
    );
    s.set_house(1, House::Stone);
    s.set_house(2, House::Stone);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        2
    );
    s.set_house(3, House::Stone);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        3
    );
}

#[test]
fn d157_non_retroactive_five_people_trigger_once_and_sole_five_scoring() {
    let mut s = Scenario::new(4);
    s.set_round(12);
    s.reveal_round_card(RoundCard::FamilyGrowthNoRoom);
    s.reveal_round_card(RoundCard::FamilyGrowthWithRoom);
    // P1 ALREADY has 5 people before D157 is played (must NOT retroactively trigger).
    s.set_family(1, 5);
    s.set_rooms(2, 5);
    s.set_family(2, 4);
    s.set_rooms(3, 5);
    s.set_family(3, 4);
    s.set_good(0, Good::Food, 0);
    s.give_hand_card(0, "D157");
    s.play_occupation("D157").expect("D157 plays in 4p");
    assert_eq!(s.good(0, Good::Food), 0, "must not fire retroactively");

    // P1 takes Forest; P2 grows 4 -> 5 (triggers D157 for +8 food); P3 grows 4 -> 5 (already used -> +0).
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
    assert_eq!(s.player(2).family, 5);
    assert_eq!(s.good(0, Good::Food), 8);

    s.must_apply(Space::FamilyGrowthNoRoom, Detail::None);
    assert_eq!(s.player(3).family, 5);
    assert_eq!(s.good(0, Good::Food), 8, "D157 triggers at most once");

    // End-game scoring: tied at 5 -> 0 pts; sole 5 -> +3 pts; 4 people -> 0 pts.
    s.set_family(0, 5);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        0,
        "tie at 5 scores 0"
    );
    s.set_family(1, 4);
    s.set_family(2, 4);
    s.set_family(3, 4);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        3,
        "sole 5 scores +3"
    );
    s.set_family(0, 4);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        0
    );
}

#[test]
fn e154_margrave_renovation_food_and_wood_or_clay_scoring() {
    let mut s = Scenario::new(4);
    s.set_round(14);
    s.reveal_round_card(RoundCard::HouseRedevelopment);
    s.reveal_round_card(RoundCard::FarmRedevelopment);
    s.place_played_card(0, "E154");
    s.set_house(0, House::Clay);
    s.set_good(0, Good::Food, 0);
    s.set_good(0, Good::Stone, 2);
    s.set_good(0, Good::Reed, 1);
    // P1 is in Wood and has 2 clay + 1 reed to renovate Wood -> Clay.
    s.set_good(1, Good::Clay, 2);
    s.set_good(1, Good::Reed, 1);

    // P0 renovates Clay -> Stone: now lives in Stone house -> +2 food on own renovation to stone.
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Stone);
    assert_eq!(s.good(0, Good::Food), 2);

    // P1 renovates Wood -> Clay while P0 is in Stone house -> P0 gets +2 food (total 4).
    s.must_apply(
        Space::FarmRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(1).house, House::Clay);
    assert_eq!(s.good(0, Good::Food), 4);

    // Scoring: P0 in Stone; P1=Clay, P2=Wood, P3=Wood -> 3 wood/clay players -> +3 bonus.
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        3
    );
    // If P0 is NOT in Stone -> 0 bonus.
    s.set_house(0, House::Clay);
    assert_eq!(
        score_with_cards_in_state(&s.game.public, 0, &s.game.card_set).categories["card_bonus"],
        0
    );
}

#[test]
fn e159_old_miser_feeding_discount_and_two_point_family_scoring() {
    let mut s = Scenario::new(4);
    s.set_round(4);
    s.set_rooms(0, 4);
    s.set_family(0, 4);
    s.game.public.players[0].newborns = 1; // 3 adults + 1 newborn => normal 7 food, with E159 => 3*1 + 1*0 = 3 food
    s.set_good(0, Good::Food, 5);
    for p in 1..4 {
        s.set_good(p, Good::Food, 10);
    }
    s.give_hand_card(0, "E159");
    s.play_occupation("E159").expect("E159 plays in 4p");

    let plans = vec![FeedingPlan::default(); 4];
    s.finish_round_with_feeding(plans);
    // 5 food - 3 owed = 2 food remaining, 0 begging.
    assert_eq!(s.good(0, Good::Food), 2);
    assert_eq!(s.player(0).begging, 0);

    // End-game scoring: 4 family members -> base family = 12, card_bonus = -4 (net 8 = 2 pts/person).
    let sc = score_with_cards_in_state(&s.game.public, 0, &s.game.card_set);
    assert_eq!(sc.categories["family"], 12);
    assert_eq!(sc.categories["card_bonus"], -4);
}
