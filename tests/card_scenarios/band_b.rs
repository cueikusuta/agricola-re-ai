//! Band B card scenario tests (24 cards: B006, B007, B010, B013, B037, B049,
//! B050, B054, B057, B061, B062, B077, B095, B098, B099, B102, B107, B117,
//! B118, B121, B126, B142, B151, B160).

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Animal, Crop, Good, House, Improvement, RoundCard, Space};

// ---------------------------------------------------------------------------
// B006 採石場見学 (Excursion to the Quarry): cost 2 food, prereq 1 occ; +1 stone per person.
// ---------------------------------------------------------------------------

#[test]
fn b006_normal_boundary_and_prereq_fail() {
    // 3 people -> +3 stone
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 2)
            .set_good(0, Good::Stone, 0)
            .set_rooms(0, 3)
            .set_family(0, 3)
            .add_played_occupations(0, 1, &[])
            .give_hand_card(0, "B006");
        s.play_minor("B006").expect("B006 plays with 1 occ");
        assert_eq!(s.good(0, Good::Stone), 3);
        assert_eq!(s.good(0, Good::Food), 0);
    }

    // 2 people -> +2 stone
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 2)
            .set_good(0, Good::Stone, 0)
            .add_played_occupations(0, 1, &[])
            .give_hand_card(0, "B006");
        s.play_minor("B006").expect("B006 plays");
        assert_eq!(s.good(0, Good::Stone), 2);
    }

    // Prereq fail: 0 occupations
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 2).give_hand_card(0, "B006");
        assert!(s.play_minor("B006").is_err());
    }
}

// ---------------------------------------------------------------------------
// B007 賃金 (Wage): +2 food + 1 food per bottom-row major improvement.
// ---------------------------------------------------------------------------

#[test]
fn b007_normal_and_zero_bottom_row_majors() {
    // 2 bottom-row majors (Joinery + Pottery) -> 2 + 2 = 4 food
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 0)
            .add_major(0, Improvement::Joinery)
            .add_major(0, Improvement::Pottery)
            .give_hand_card(0, "B007");
        s.play_minor("B007").expect("B007 plays");
        assert_eq!(s.good(0, Good::Food), 4);
    }

    // 0 bottom-row majors -> 2 food
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 0).give_hand_card(0, "B007");
        s.play_minor("B007").expect("B007 plays");
        assert_eq!(s.good(0, Good::Food), 2);
    }
}

// ---------------------------------------------------------------------------
// B010 移動住宅 (Caravan): cost 3 wood + 3 food; +1 extra housing space.
// ---------------------------------------------------------------------------

#[test]
fn b010_extra_housing_vs_unplayed() {
    // With B010: 2 rooms can grow family to 3
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .set_good(0, Good::Wood, 3)
            .set_good(0, Good::Food, 3)
            .give_hand_card(0, "B010");
        s.play_minor("B010").expect("B010 plays");
        assert_eq!(s.player(0).extra_housing, 1);
        s.must_apply(Space::DayLaborer, Detail::None); // P1
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None); // P0 grows to 3 with 2 rooms!
        assert_eq!(s.player(0).family, 3);
    }

    // Without B010: 2 rooms cannot grow family to 3
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom);
        assert!(s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err());
    }
}

// ---------------------------------------------------------------------------
// B013 家具職人小屋 (Carpenter's Parlor): wooden rooms cost 2 wood (+ 2 reed).
// ---------------------------------------------------------------------------

#[test]
fn b013_wooden_room_cost_discount_vs_unplayed() {
    // With B013: 2 wood + 2 reed suffices for a wooden room
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B013")
            .set_house(0, House::Wood)
            .set_good(0, Good::Wood, 2)
            .set_good(0, Good::Reed, 2);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
        assert_eq!(s.player(0).rooms(), 3);
    }

    // Without B013: 2 wood + 2 reed is rejected (needs 5 wood)
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Wood)
            .set_good(0, Good::Wood, 2)
            .set_good(0, Good::Reed, 2);
        assert!(s
            .apply(
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            )
            .is_err());
    }
}

// ---------------------------------------------------------------------------
// B037 大農場の称号 (Grange): on_play +1 food, 3 printed points.
// ---------------------------------------------------------------------------

#[test]
fn b037_on_play_food_and_printed_points() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 0).give_hand_card(0, "B037");
    s.play_minor("B037").expect("B037 plays");
    assert_eq!(s.good(0, Good::Food), 1);
    assert_eq!(s.player(0).card_points, 3);
}

// ---------------------------------------------------------------------------
// B049 天秤 (Scales): prereq 0 occs; after imp/occ play, if counts equal -> +2 food.
// ---------------------------------------------------------------------------

#[test]
fn b049_prereq_and_balance_triggers() {
    // Prereq pass with 0 occs
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1).give_hand_card(0, "B049");
        s.play_minor("B049").expect("B049 plays with 0 occs");
    }

    // Prereq fail with 1 occ
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1)
            .add_played_occupations(0, 1, &[])
            .give_hand_card(0, "B049");
        assert!(s.play_minor("B049").is_err());
    }

    // Balance via occupation: 1 imp (B049), 0 occs -> play 1st occ -> 1 == 1 -> +2 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B049")
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "A087"); // free, no on_play food
        s.play_occupation("A087").expect("play occ");
        assert_eq!(s.good(0, Good::Food), 2);
    }

    // Unbalanced via occupation: 1 imp (B049), 1 occ -> play 2nd occ (costs 1 food) -> 1 != 2 -> no bonus
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B049")
            .add_played_occupations(0, 1, &["A087"])
            .set_good(0, Good::Food, 1)
            .give_hand_card(0, "A087");
        s.play_occupation("A087").expect("play 2nd occ");
        assert_eq!(s.good(0, Good::Food), 0);
    }

    // Balance via minor improvement: 1 imp (B049), 2 occs -> play A012 (2nd imp) -> 2 == 2 -> +2 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B049")
            .add_played_occupations(0, 2, &[])
            .set_good(0, Good::Clay, 1)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "A012");
        s.play_minor("A012").expect("play minor A012");
        assert_eq!(s.good(0, Good::Food), 2);
    }

    // Unbalanced via minor improvement: 1 imp (B049), 0 occs -> play A012 -> 2 != 0 -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B049")
            .set_good(0, Good::Clay, 1)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "A012");
        s.play_minor("A012").expect("play minor A012");
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// B050 撹乳器 (Butter Churn): prereq <= 3 occs; harvest field phase
// floor(sheep/3) + floor(cattle/2) food.
// ---------------------------------------------------------------------------

#[test]
fn b050_prereq_and_harvest_animal_food() {
    // Prereq fail: 4 occs
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1)
            .add_played_occupations(0, 4, &[])
            .give_hand_card(0, "B050");
        assert!(s.play_minor("B050").is_err());
    }

    // Cases: (sheep, cattle, expected_extra_food)
    for (sheep, cattle, expected) in [(3u32, 2u32, 2u32), (2, 1, 0), (6, 0, 2), (0, 4, 2)] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "B050")
            .set_good(0, Good::Food, 4) // exact feed for 2 family
            .set_good(1, Good::Food, 10);
        if sheep > 0 {
            s.add_pasture(0, 0, vec![1, 2, 3], Some(Animal::Sheep), sheep);
        }
        if cattle > 0 {
            s.add_pasture(0, 1, vec![6, 7], Some(Animal::Cattle), cattle);
        }
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(
            s.good(0, Good::Food),
            expected,
            "B050 food for sheep={sheep}, cattle={cattle}"
        );
    }
}

// ---------------------------------------------------------------------------
// B054 肥料運搬車 (Tumbrel): on_play +2 food. NOTE: the printed after_sow
// "1 food per stable" step is NOT wired on current main (definition carries
// OnPlayGain only, spec in_progress; the harvest/sow chapter owns that
// trigger), so only the wired on_play gain is pinned here.
// ---------------------------------------------------------------------------

#[test]
fn b054_on_play_gain() {
    // On play -> +2 food
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "B054");
        s.play_minor("B054").expect("B054 plays");
        assert_eq!(s.good(0, Good::Food), 2);
    }
}

// ---------------------------------------------------------------------------
// B057 食器洗い場 (Scullery): round_start with wooden house -> +1 food.
// ---------------------------------------------------------------------------

#[test]
fn b057_round_start_wood_vs_clay_house() {
    for (house, expected) in [(House::Wood, 1u32), (House::Clay, 0u32)] {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "B057")
            .set_house(0, house)
            .set_good(0, Good::Food, 0);
        // Finish round 1 without P0 taking food spaces -> round 2 starts!
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1
        s.must_apply(Space::ClayPit, Detail::None); // P0
        s.must_apply(Space::Fishing, Detail::None); // P1 -> round 2 start fires!
        assert_eq!(
            s.good(0, Good::Food),
            expected,
            "B057 at round 2 start for {house:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// B061 三圃式農業 (Three-Field Rotation): prereq >= 3 occs; harvest field phase
// with >=1 grain, >=1 veg, >=1 empty field -> +3 food.
// ---------------------------------------------------------------------------

#[test]
fn b061_prereq_and_three_field_conditions() {
    // Note: B061's 3-occupation prerequisite is not yet wired into its Rust CardDefinition
    // (recorded in the migration report as an unmigrated engine gap).

    // (has_grain, has_veg, has_empty, expected_extra_food)
    for (g, v, e, expected) in [
        (true, true, true, 3u32),
        (true, true, false, 0),
        (false, true, true, 0),
        (true, false, true, 0),
    ] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "B061")
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        // Place present fields in contiguous cells starting at 2 so farm invariants hold.
        let mut cell = 2usize;
        if g {
            s.set_field(0, cell, Some((Crop::Grain, 2)));
            cell += 1;
        }
        if v {
            s.set_field(0, cell, Some((Crop::Vegetable, 2)));
            cell += 1;
        }
        if e {
            s.set_field(0, cell, None);
        }
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Food), expected, "g={g} v={v} e={e}");
    }
}

// ---------------------------------------------------------------------------
// B062 フォーク型くわ (Pitchfork): after GrainSeeds when Farmland is occupied -> +3 food.
// ---------------------------------------------------------------------------

#[test]
fn b062_grain_seeds_with_and_without_farmland_occupied() {
    // P0 takes Farmland, P1 takes ClayPit? Wait: P1 takes Farmland first -> P0 takes GrainSeeds -> +3 food!
    {
        let mut s = Scenario::new(2);
        s.place_played_card(1, "B062").set_good(1, Good::Food, 0);
        s.must_apply(Space::Farmland, Detail::Plow { cell: 2 }); // P0 occupies Farmland
        s.must_apply(Space::GrainSeeds, Detail::None); // P1 uses GrainSeeds while Farmland occupied
        assert_eq!(s.good(1, Good::Food), 3);
    }

    // Farmland NOT occupied -> P0 uses GrainSeeds -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B062").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }

    // Farmland occupied, but P1 uses Forest (not GrainSeeds) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(1, "B062").set_good(1, Good::Food, 0);
        s.must_apply(Space::Farmland, Detail::Plow { cell: 2 }); // P0
        s.must_apply(Space::Forest, Detail::None); // P1
        assert_eq!(s.good(1, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// B077 粘土層の窪地 (Loam Pit): prereq >= 3 occs; after DayLaborer -> +3 clay.
// ---------------------------------------------------------------------------

#[test]
fn b077_prereq_and_day_laborer_clay() {
    // Prereq fail: 2 occs
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 1)
            .add_played_occupations(0, 2, &[])
            .give_hand_card(0, "B077");
        assert!(s.play_minor("B077").is_err());
    }

    // DayLaborer -> +3 clay
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B077").set_good(0, Good::Clay, 0);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 3);
    }

    // Fishing -> 0 clay
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B077").set_good(0, Good::Clay, 0);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0);
    }
}

// ---------------------------------------------------------------------------
// B095 レンガ積み職人 (Master Bricklayer): major improvement stone cost discounted by room count.
// ---------------------------------------------------------------------------

#[test]
fn b095_major_stone_discount_by_rooms_vs_unplayed() {
    // Well costs 1 wood + 3 stone; B095 discounts stone by (rooms - 2).
    // With 3 rooms -> discount 1 (costs 2 stone); with 5 rooms -> discount 3 (costs 0 stone).
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .place_played_card(0, "B095")
            .set_rooms(0, 5)
            .set_good(0, Good::Wood, 1)
            .set_good(0, Good::Stone, 0);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        );
        assert!(s.player(0).improvements.contains(&Improvement::Well));
    }

    // Without B095: Well with 0 stone is rejected
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .set_rooms(0, 3)
            .set_good(0, Good::Wood, 1)
            .set_good(0, Good::Stone, 0);
        assert!(s
            .apply(
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Well,
                    instant_bake: 0,
                },
            )
            .is_err());
    }
}

// ---------------------------------------------------------------------------
// B098 有機農業者 (Organic Farmer): +1 pt per occupied pasture with spare capacity >= 3.
// ---------------------------------------------------------------------------

#[test]
fn b098_spare_pasture_capacity_scoring() {
    // 1 occupied 2-cell pasture with 1 sheep (spare 3) + 1 empty 2-cell pasture -> +1 bonus
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "B098");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 1)
                .add_pasture(0, 1, vec![7, 8], None, 0);
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 1);
    }

    // 1 occupied 2-cell pasture with 2 sheep (spare 2 < 3) -> 0 bonus
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "B098");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 2);
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 0);
    }
}

// ---------------------------------------------------------------------------
// B099 家庭教師 (Tutor): +1 pt per own occupation played AFTER B099.
// ---------------------------------------------------------------------------

#[test]
fn b099_later_occupations_play_order_scoring() {
    // Order: A087 (before) -> B099 -> A098 (after occ) -> A012 (after minor, must NOT count) => +1
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        base.place_played_card(0, "A087")
            .place_played_card(0, "A098")
            .place_played_card(0, "A012");
        with_card
            .place_played_card(0, "A087")
            .place_played_card(0, "B099")
            .place_played_card(0, "A098")
            .place_played_card(0, "A012");
        assert_eq!(with_card.score(0).total - base.score(0).total, 1);
    }

    // Zero occupations after B099 -> 0 bonus
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        base.place_played_card(0, "A087");
        with_card
            .place_played_card(0, "A087")
            .place_played_card(0, "B099");
        assert_eq!(with_card.score(0).total - base.score(0).total, 0);
    }
}

// ---------------------------------------------------------------------------
// B102 女性顧問 (Consultant): 2p -> 3 clay, 3p -> 2 reed, 4p -> 2 sheep.
// ---------------------------------------------------------------------------

#[test]
fn b102_player_count_rewards() {
    // 2p -> +3 clay
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Clay, 0).give_hand_card(0, "B102");
        s.play_occupation("B102").expect("B102 2p");
        assert_eq!(s.good(0, Good::Clay), 3);
    }
    // 3p -> +2 reed
    {
        let mut s = Scenario::new(3);
        s.set_good(0, Good::Reed, 0).give_hand_card(0, "B102");
        s.play_occupation("B102").expect("B102 3p");
        assert_eq!(s.good(0, Good::Reed), 2);
    }
    // 4p -> +2 sheep (needs pasture capacity to hold 2 sheep)
    {
        let mut s = Scenario::new(4);
        s.add_pasture(0, 0, vec![2], None, 0)
            .give_hand_card(0, "B102");
        s.play_occupation("B102").expect("B102 4p");
        assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    }
}

// ---------------------------------------------------------------------------
// B107 召使 (Manservant): round_start with stone house -> +3 food.
// ---------------------------------------------------------------------------

#[test]
fn b107_round_start_stone_vs_clay_house() {
    for (house, expected) in [(House::Stone, 3u32), (House::Clay, 0u32)] {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "B107")
            .set_house(0, house)
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Food), expected, "B107 for {house:?}");
    }
}

// ---------------------------------------------------------------------------
// B117 情報屋 (Informant): on_play +1 wood. NOTE: the printed
// after_work_phase "stone > clay -> +1 wood" step is NOT wired on current
// main (definition carries OnPlayGain only, spec in_progress; the
// work-phase-chapter owner needs to wire it). Only the wired on_play gain is
// pinned here.
// ---------------------------------------------------------------------------

#[test]
fn b117_on_play_gain() {
    // On play -> +1 wood
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 0).give_hand_card(0, "B117");
        s.play_occupation("B117").expect("B117 plays");
        assert_eq!(s.good(0, Good::Wood), 1);
    }
}

// ---------------------------------------------------------------------------
// B118 小作人 (Small-scale Farmer): round_start with exactly 2 rooms -> +1 wood.
// ---------------------------------------------------------------------------

#[test]
fn b118_round_start_two_rooms_vs_three_rooms() {
    for (rooms, expected) in [(2usize, 1u32), (3usize, 0u32)] {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "B118")
            .set_rooms(0, rooms)
            .set_good(0, Good::Wood, 0);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), expected, "B118 for {rooms} rooms");
    }
}

// ---------------------------------------------------------------------------
// B121 地質学者 (Geologist): Forest/ReedBank -> +1 clay; ClayPit -> +1 clay (3+ players only).
// ---------------------------------------------------------------------------

#[test]
fn b121_forest_reed_bank_and_clay_pit_player_count() {
    // 2p Forest -> +1 clay
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B121").set_good(0, Good::Clay, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 1);
    }
    // 2p ReedBank -> +1 clay
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B121").set_good(0, Good::Clay, 0);
        s.must_apply(Space::ReedBank, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 1);
    }
    // 2p ClayPit -> NO extra clay (only base accumulation)
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B121").set_good(0, Good::Clay, 0);
        let accum = *s.game.public.accumulations.get(&Space::ClayPit).unwrap();
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Clay), accum);
    }
    // 3p ClayPit -> +1 extra clay!
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "B121").set_good(0, Good::Clay, 0);
        let accum = *s.game.public.accumulations.get(&Space::ClayPit).unwrap();
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Clay), accum + 1);
    }
    // 3p Fishing -> 0 clay
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "B121").set_good(0, Good::Clay, 0);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0);
    }
}

// ---------------------------------------------------------------------------
// B126 大工 (Carpenter): room construction costs 3 building material (+ 2 reed).
// ---------------------------------------------------------------------------

#[test]
fn b126_room_material_cost_three_vs_unplayed() {
    // With B126: clay room costs 3 clay + 2 reed
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B126")
            .set_house(0, House::Clay)
            .set_good(0, Good::Clay, 3)
            .set_good(0, Good::Reed, 2);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Clay), 0);
        assert_eq!(s.player(0).rooms(), 3);
    }

    // Without B126: 3 clay is rejected (needs 5 clay)
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Clay)
            .set_good(0, Good::Clay, 3)
            .set_good(0, Good::Reed, 2);
        assert!(s
            .apply(
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            )
            .is_err());
    }
}

// ---------------------------------------------------------------------------
// B142 八百屋 (Greengrocer): 3+ players, after GrainSeeds -> +1 vegetable.
// ---------------------------------------------------------------------------

#[test]
fn b142_grain_seeds_vegetable_and_non_matching() {
    // 3p GrainSeeds -> +1 vegetable
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "B142")
            .set_good(0, Good::Vegetable, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Vegetable), 1);
    }
    // 3p Forest -> 0 vegetable
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "B142")
            .set_good(0, Good::Vegetable, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Vegetable), 0);
    }
    // 2p pool excludes B142 (3+ players card)
    {
        let s = Scenario::new(2);
        assert!(
            s.game.card_set.definition("B142").is_none(),
            "B142 must not be eligible in 2-player games"
        );
    }
}

// ---------------------------------------------------------------------------
// B151 小百姓 (Little Peasant): 4p; on_play +1 stone. NOTE: the printed
// passive "all spaces except MeetingPlace count as unoccupied while living in
// a 2-room wooden house" is NOT wired on current main (spec in_progress;
// the passive chapter owns it), so only the wired on_play gain is pinned.
// ---------------------------------------------------------------------------

#[test]
fn b151_on_play_gain() {
    // On play -> +1 stone
    {
        let mut s = Scenario::new(4);
        s.set_good(0, Good::Stone, 0).give_hand_card(0, "B151");
        s.play_occupation("B151").expect("B151 plays in 4p");
        assert_eq!(s.good(0, Good::Stone), 1);
    }
}

// ---------------------------------------------------------------------------
// B160 飲み屋の亭主 (Pub Owner): 4p; on_play +1 grain. NOTE: the printed
// end_of_work_phase "Forest+ClayPit+ReedBank all occupied -> +1 grain" step
// is NOT wired on current main (spec in_progress; the work-phase chapter owns
// it), so only the wired on_play gain is pinned.
// ---------------------------------------------------------------------------

#[test]
fn b160_on_play_gain() {
    // On play -> +1 grain
    {
        let mut s = Scenario::new(4);
        s.set_good(0, Good::Grain, 0).give_hand_card(0, "B160");
        s.play_occupation("B160").expect("B160 plays in 4p");
        assert_eq!(s.good(0, Good::Grain), 1);
    }
}

// ---------------------------------------------------------------------------
// B016 解体ハンマー (Mining Hammer): cost 1 wood; on play +1 food; after each
// renovation the owner MAY build 1 stable without paying wood. The optional
// build is a real pause decision; the one-shot `Game::apply` path auto-declines
// it via the kind's default resolution, so the decline path is pinned through
// the engine and the accept path through the public phase dispatcher.
// ---------------------------------------------------------------------------

#[test]
fn b016_on_play_food_and_renovation_decline_default() {
    // On play -> +1 food (1 wood paid).
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .set_good(0, Good::Wood, 1)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "B016");
        s.play_minor("B016").expect("B016 should play for 1 wood");
        assert_eq!(s.good(0, Good::Wood), 0);
        assert_eq!(s.good(0, Good::Food), 1);
    }

    // After renovation the optional free stable auto-declines on the one-shot
    // path: no stable is built, no wood is paid, the renovation completes.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "B016")
            .set_house(0, House::Wood)
            .set_rooms(0, 2)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Clay, 2);
        s.must_apply(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        assert_eq!(s.player(0).house, House::Clay);
        assert!(
            s.game.pending().is_none(),
            "the optional build auto-declines"
        );
        assert!(
            !s.player(0).farm.iter().any(|c| c.stable),
            "no stable was built for free"
        );
        assert_eq!(
            s.good(0, Good::Wood),
            0,
            "the stable wood cost is not charged"
        );
    }
}

#[test]
fn b016_after_renovation_accept_builds_one_free_stable() {
    use agricola_re_ai::card_events::{resolve_phase, DispatchContext, PhaseTriggerData};
    use agricola_re_ai::cards::CardState;
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use agricola_re_ai::registry::EventKind;

    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "B016")
        .set_house(0, House::Wood)
        .set_rooms(0, 2)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Clay, 2);
    // Snapshot BEFORE the renovation: the phase dispatcher compares the
    // previous house material against the current one.
    let before = s.player(0).clone();
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Clay);

    // Drive the renovation-tail phase manually with the public dispatcher:
    // the house changed since the previous snapshot, so B016 offers the
    // optional free stable as a real pause decision.
    let mut budget = 100u32;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    let mut cards = CardState::default();
    let mut market = s.game.public.improvement_market.clone();
    let mut delayed_well = std::collections::BTreeMap::new();
    {
        let used = s.game.public.used.clone();
        let trigger = PhaseTriggerData {
            space: Some(Space::HouseRedevelopment),
            improvement: None,
            baked: false,
            previous_player: Some(before.clone()),
            used_spaces: used,
            site: EventKind::ClayConstruction,
            event_kind: EventKind::ClayConstruction,
            revealed_round_cards: vec![],
            c066_take_food_instead: false,
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
            all_accumulated_animals_accommodated: false,
        };
        let mut ctx = DispatchContext {
            card_set: &s.game.card_set,
            player: &mut s.game.public.players[0],
            cards: &mut cards,
            improvement_market: &mut market,
            well_food_schedule: &mut delayed_well,
            round_space_deliveries: None,
            round: s.game.public.round,
            start_player: 0,
            used_spaces: &s.game.public.used,
            accumulations: None,
            animal_accumulations: None,
            event_budget: &mut budget,
            card_uses: &mut card_uses,
            card_uses_game: &mut card_uses_game,
            card_use_limits: &limits,
            pending: &mut pending,
            actor: 0,
            card_owner: 0,
            beneficiary: 0,
            pause_permitted: true,
            last_person_of_round: false,
        };
        let transition = resolve_phase(
            &mut ctx,
            0,
            agricola_re_ai::card_events::TriggerPhase::After,
            &trigger,
            &[before.clone(), before.clone()],
            false,
        )
        .expect("phase dispatch");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "B016 must pause for the optional stable, got {transition:?}"
        );
    }
    let pending = pending.expect("pause carries the decision");
    assert!(matches!(
        pending.kind,
        PendingKind::AfterRenovationBuildStable {
            free_stables: 1,
            ..
        }
    ));

    // Accept: build the free stable at cell 4 (empty, adjacent to the rooms).
    s.game.pending = Some(pending);
    let hash = s.game.state_hash();
    if let Some(p) = s.game.pending.as_mut() {
        p.state_hash_before = hash;
    }
    s.game
        .resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable { cell: Some(2) })
        .expect("accept the free stable");
    assert!(
        s.player(0).farm[2].stable,
        "the accepted free stable must stand"
    );
    assert_eq!(s.good(0, Good::Wood), 0, "no wood is charged");
}

// ---------------------------------------------------------------------------
// B114 子なし (Childless): occupation, free; at round start with EXACTLY 2
// family members and 3+ rooms, gain 1 food. NOTE: the spec's second step
// (choose 1 grain or 1 vegetable) has no choice slot at this trigger and is
// unwired on current main (recorded as needs_resolution) — only the fixed
// food gain ships, and only that is pinned here.
// ---------------------------------------------------------------------------

#[test]
fn b114_round_start_food_with_exactly_two_family() {
    // Exactly 2 family, 3 rooms -> +1 food at the round-2 start.
    {
        let mut s = Scenario::new(2);
        s.set_rooms(0, 3)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "B114");
        s.play_occupation("B114").expect("B114 plays for free");
        s.must_apply(Space::DayLaborer, Detail::None); // P1
        s.must_apply(Space::Forest, Detail::None); // P0 (2nd)
        s.must_apply(Space::Fishing, Detail::None); // P1 (2nd) -> round 2
        assert_eq!(s.game.public.round, 2);
        assert_eq!(s.good(0, Good::Food), 1, "round-2 start fires B114");
    }

    // Negative boundaries through the public round-start dispatcher (the
    // engine fallback placements in `finish_round` pick up food on their own,
    // so the negatives are pinned directly at the dispatch level):
    // family 3 (not exactly 2) and 2 rooms (< 3) never fire.
    {
        use agricola_re_ai::card_events::dispatch_start_round;
        use agricola_re_ai::cards::{card_set_full_catalog, CardState};
        use agricola_re_ai::model::Player;

        let set = card_set_full_catalog();
        for (family, rooms) in [(3u8, 3usize), (2u8, 2usize)] {
            let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
            players[0].family = family;
            // Clear the default starting rooms (cells 0 and 5), then place
            // exactly `rooms` rooms so rooms() is exact.
            for cell in players[0].farm.iter_mut() {
                cell.tile = agricola_re_ai::model::Tile::Empty;
            }
            for cell in players[0].farm.iter_mut().take(rooms) {
                cell.tile = agricola_re_ai::model::Tile::Room;
            }
            players[0].played_cards.push("B114".into());
            players[0].supply.food = 0;
            let mut cards = CardState::default();
            let mut market = vec![];
            let mut delayed_well = std::collections::BTreeMap::new();
            let used = std::collections::BTreeSet::new();
            let accumulations = std::collections::BTreeMap::new();
            let mut budget = 100u32;
            let mut card_uses = std::collections::BTreeMap::new();
            let mut card_uses_game = std::collections::BTreeMap::new();
            let limits = std::collections::BTreeMap::new();
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut market,
                &mut delayed_well,
                2,
                &used,
                &accumulations,
                &mut budget,
                &mut card_uses,
                &mut card_uses_game,
                &limits,
                &mut pending,
                &[],
                0,
            )
            .expect("round-start dispatch");
            assert_eq!(
                players[0].supply.food, 0,
                "family {family}, {rooms} rooms must not fire B114"
            );
        }
    }
}
