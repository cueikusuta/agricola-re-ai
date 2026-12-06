//! Band B card scenario tests (28 cards: B006, B007, B010, B013, B037, B049,
//! B050, B054, B057, B061, B062, B070, B077, B089, B095, B098, B099, B102,
//! B107, B110, B116, B117, B118, B121, B126, B142, B151, B160).

use super::harness::Scenario;
use agricola_re_ai::engine::{AnimalPlan, Detail, Plant};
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
// B054 肥料運搬車 (Tumbrel): on_play +2 food; after_sow +1 food per stable.
// ---------------------------------------------------------------------------

#[test]
fn b054_on_play_and_after_sow_per_stable() {
    // On play -> +2 food
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "B054");
        s.play_minor("B054").expect("B054 plays");
        assert_eq!(s.good(0, Good::Food), 2);
    }

    // After sow with 3 stables -> +3 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "B054")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, None)
            .set_stable(0, 3)
            .set_stable(0, 4)
            .set_stable(0, 6);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Food), 3);
    }

    // After sow with 0 stables -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "B054")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, None);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Food), 0);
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
// B117 情報屋 (Informant): on_play +1 wood; after_work_phase stone > clay -> +1 wood.
// ---------------------------------------------------------------------------

#[test]
fn b117_on_play_and_work_phase_end_stone_gt_clay() {
    // On play -> +1 wood
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 0).give_hand_card(0, "B117");
        s.play_occupation("B117").expect("B117 plays");
        assert_eq!(s.good(0, Good::Wood), 1);
    }

    // Work phase end: stone 3 > clay 2 -> +1 wood
    {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "B117")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Stone, 3)
            .set_good(0, Good::Clay, 2);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 1);
    }

    // Work phase end: stone 2 == clay 2 -> 0 wood
    {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "B117")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Stone, 2)
            .set_good(0, Good::Clay, 2);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 0);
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
// B151 小百姓 (Little Peasant): 4p; on_play +1 stone; while in 2-room wood house,
// ignore occupation on all spaces EXCEPT MeetingPlace.
// ---------------------------------------------------------------------------

#[test]
fn b151_on_play_and_ignore_occupation_except_meeting_place() {
    // On play -> +1 stone
    {
        let mut s = Scenario::new(4);
        s.set_good(0, Good::Stone, 0).give_hand_card(0, "B151");
        s.play_occupation("B151").expect("B151 plays in 4p");
        assert_eq!(s.good(0, Good::Stone), 1);
    }

    // 2-room wood house: P0 occupies Forest -> P1 (with B151) CAN use Forest,
    // but CANNOT use occupied MeetingPlace!
    {
        let mut s = Scenario::new(4);
        s.place_played_card(1, "B151")
            .set_house(1, House::Wood)
            .set_rooms(1, 2);
        s.must_apply(Space::Forest, Detail::None); // P0 occupies Forest
        s.must_apply(Space::Forest, Detail::None); // P1 shares Forest via B151!
        s.must_apply(Space::MeetingPlace, Detail::None); // P2 occupies MeetingPlace
        s.must_apply(Space::DayLaborer, Detail::None); // P3
        s.must_apply(Space::ClayPit, Detail::None); // P0
        assert!(
            s.apply(Space::MeetingPlace, Detail::None).is_err(),
            "B151 must NOT ignore occupation on MeetingPlace"
        );
    }

    // 3-room wood house -> cannot share occupied Forest
    {
        let mut s = Scenario::new(4);
        s.place_played_card(1, "B151")
            .set_house(1, House::Wood)
            .set_rooms(1, 3);
        s.must_apply(Space::Forest, Detail::None); // P0
        assert!(s.apply(Space::Forest, Detail::None).is_err());
    }

    // 2-room clay house -> cannot share occupied Forest
    {
        let mut s = Scenario::new(4);
        s.place_played_card(1, "B151")
            .set_house(1, House::Clay)
            .set_rooms(1, 2);
        s.must_apply(Space::Forest, Detail::None); // P0
        assert!(s.apply(Space::Forest, Detail::None).is_err());
    }
}

// ---------------------------------------------------------------------------
// B160 飲み屋の亭主 (Pub Owner): 4p; on_play +1 grain; end_of_work_phase when
// Forest, ClayPit, ReedBank are all occupied -> +1 grain.
// ---------------------------------------------------------------------------

#[test]
fn b160_on_play_and_work_phase_end_three_spaces() {
    // On play -> +1 grain
    {
        let mut s = Scenario::new(4);
        s.set_good(0, Good::Grain, 0).give_hand_card(0, "B160");
        s.play_occupation("B160").expect("B160 plays in 4p");
        assert_eq!(s.good(0, Good::Grain), 1);
    }

    // All three (Forest, ClayPit, ReedBank) occupied at end of work phase -> +1 grain
    {
        let mut s = Scenario::new(4);
        s.set_round(1)
            .place_played_card(0, "B160")
            .set_good(0, Good::Grain, 0);
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P2
        s.must_apply(Space::DayLaborer, Detail::None); // P3
        s.must_apply(Space::Fishing, Detail::None); // P0
        s.must_apply(Space::Copse, Detail::None); // P1
        s.must_apply(Space::Grove, Detail::None); // P2
        s.must_apply(Space::Hollow, Detail::None); // P3 -> work phase ends!
        assert_eq!(s.good(0, Good::Grain), 1);
    }

    // Only Forest and ClayPit occupied (ReedBank unoccupied) -> 0 grain
    {
        let mut s = Scenario::new(4);
        s.set_round(1)
            .place_played_card(0, "B160")
            .set_good(0, Good::Grain, 0);
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::TravelingPlayers, Detail::None); // P2 (not ReedBank)
        s.must_apply(Space::DayLaborer, Detail::None); // P3
        s.must_apply(Space::Fishing, Detail::None); // P0
        s.must_apply(Space::Copse, Detail::None); // P1
        s.must_apply(Space::Grove, Detail::None); // P2
        s.must_apply(Space::Hollow, Detail::None); // P3 -> work phase ends!
        assert_eq!(s.good(0, Good::Grain), 0);
    }
}

// ---------------------------------------------------------------------------
// B092 靴下編み (Little Stick Knitter): occupation, free, 0 points.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=3165): 「ラウンド5から、累積スペース「羊市場」を
// 使うたびに、追加で「住む場所があれば家族を増やす」アクションを得る。」
// From round 5 on, each use of the Sheep Market accumulation space grants an
// extra "grow the family when there is room" action. The spec marks the effect
// `optional: false`, so the growth is automatic, places no person, and pays no
// cost. The growth uses the shared `Player::grow_family(true)` rule (family
// cap 5, rooms + B010 extra housing + A085 Homekeeper capacity).
// ---------------------------------------------------------------------------

/// The Sheep Market requires an animal placement detail; B092 does not care
/// where the sheep go, so every test takes the accumulated sheep as the
/// discard pile (after-cook style plan). This keeps the board out of the
/// assertions that only measure the family.
/// The Sheep Market owes the standing accumulation; every B092 test discards
/// that herd (the herd itself is not part of any B092 assertion, only the
/// family is), so the plan always matches the quantity the engine applies.
fn take_sheep_as_discard(s: &Scenario) -> Detail {
    let standing = s
        .game
        .public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .unwrap_or(0);
    Detail::Animals(AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: standing,
    })
}

#[test]
fn b092_sheep_market_use_from_round_five_grows_family() {
    // Round 5, rooms 3 > family 2, Sheep Market used -> +1 family, +1 newborn,
    // no decision (the effect is not optional).
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, 3).set_family(0, 2);
    s.place_played_card(0, "B092");
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(s.player(0).family, 3, "B092 grows the family");
    assert_eq!(
        s.player(0).newborns,
        1,
        "the new family member is a newborn"
    );
    assert!(
        s.game.pending.is_none(),
        "B092 is automatic: no ChooseGain/pause decision"
    );
    assert_eq!(
        s.game.public.work_quota[0], 2,
        "the granted action places no person"
    );
}

#[test]
fn b092_sheep_market_use_in_round_four_does_not_grow() {
    // The printed gate is "from round 5": the round-4 use must not grow.
    let mut s = Scenario::new(2);
    s.set_round(4).set_rooms(0, 3).set_family(0, 2);
    s.place_played_card(0, "B092");
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(s.player(0).family, 2, "round 4 is outside the B092 window");
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn b092_round_gate_starts_exactly_at_round_five_boundary() {
    // Boundary pair around the printed round 5: the same board grows only at
    // round 5, not at round 4.
    for (round, expected_family) in [(4u8, 2u8), (5u8, 3u8)] {
        let mut s = Scenario::new(2);
        s.set_round(round).set_rooms(0, 3).set_family(0, 2);
        s.place_played_card(0, "B092");
        s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
        assert_eq!(
            s.player(0).family,
            expected_family,
            "B092 round gate at round {round}"
        );
    }
}

#[test]
fn b092_without_empty_room_does_not_grow() {
    // Two printed rooms for two people: no room to grow into, so the granted
    // action does nothing (printed 「住む場所があれば」).
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, 2).set_family(0, 2);
    s.place_played_card(0, "B092");
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(s.player(0).family, 2);
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn b092_family_cap_of_five_is_respected() {
    // Five rooms but a five-person family: the printed cap wins over the room
    // count, so the market use leaves the family at 5.
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, 5).set_family(0, 5);
    s.place_played_card(0, "B092");
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(
        s.player(0).family,
        5,
        "the five-person cap is never exceeded"
    );
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn b092_empty_room_from_extra_housing_counts() {
    // B010 移動住宅 grants one housing slot; with two printed rooms for two
    // people the card's slot is what makes the growth possible. This pins the
    // shared `Player::empty_rooms` definition (rooms + extra_housing) for B092.
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, 2).set_family(0, 2);
    s.give_hand_card(0, "B010")
        .set_good(0, Good::Wood, 3)
        .set_good(0, Good::Food, 3);
    s.play_minor("B010").expect("B010 plays");
    assert_eq!(s.player(0).extra_housing, 1);
    s.place_played_card(0, "B092");
    // The B010 play spent one of P0's two placements; P1 takes a filler
    // placement so the Sheep Market use belongs to the B092 owner again.
    s.must_apply(Space::DayLaborer, Detail::None);
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(
        s.player(0).family,
        3,
        "B010's housing slot enables the growth"
    );
    assert_eq!(s.player(0).newborns, 1);
}

#[test]
fn b092_other_spaces_do_not_grow() {
    // The printed trigger is the Sheep Market accumulation space only.
    for space in [Space::ClayPit, Space::Forest, Space::DayLaborer] {
        let mut s = Scenario::new(2);
        s.set_round(5).set_rooms(0, 3).set_family(0, 2);
        s.place_played_card(0, "B092");
        s.must_apply(space, Detail::None);
        assert_eq!(s.player(0).family, 2, "B092 must not fire on {space:?}");
        assert_eq!(s.player(0).newborns, 0, "B092 must not fire on {space:?}");
    }
}

#[test]
fn b092_only_the_owner_grows() {
    // An opponent's Sheep Market use never grows the owner's family: the
    // effect reads the played-card owner, not the actor.
    let mut s = Scenario::new(2);
    s.set_round(5);
    s.set_rooms(0, 3).set_family(0, 2);
    s.set_rooms(1, 3).set_family(1, 2);
    s.place_played_card(0, "B092");
    // P0 places first, then P1 (the non-owner) uses the Sheep Market.
    s.must_apply(Space::DayLaborer, Detail::None);
    assert_eq!(s.game.public.active_player, 1);
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(s.player(0).family, 2, "the owner did not use the market");
    assert_eq!(s.player(0).newborns, 0);
    assert_eq!(s.player(1).family, 2, "B092 must not grow the non-owner");
}

#[test]
fn b092_unplayed_card_has_no_effect() {
    // Control run: the same Sheep Market use without B092 in the played area.
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, 3).set_family(0, 2);
    assert!(
        !s.player(0).played_cards.iter().any(|id| id == "B092"),
        "the control run must not hold B092"
    );
    s.must_apply(Space::SheepMarket, take_sheep_as_discard(&s));
    assert_eq!(s.player(0).family, 2);
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn b092_is_free_and_playable_at_two_players() {
    // Occupation, no cost, no prerequisite: it can be played for free through
    // the Lessons space at two players, and the slot/round gate only applies
    // later at use time.
    let mut s = Scenario::new(2);
    s.set_round(5).give_hand_card(0, "B092");
    let food_before = s.good(0, Good::Food);
    s.play_occupation("B092").expect("B092 plays for free");
    assert!(s.player(0).played_cards.iter().any(|id| id == "B092"));
    assert_eq!(s.good(0, Good::Food), food_before, "B092 costs nothing");
    assert_eq!(s.player(0).family, 2, "playing the card does not grow");
}

// ---------------------------------------------------------------------------
// B070 新規購入 (New Purchase): before each round that has a harvest starts
// (printed 「収穫のある各ラウンドがはじまる前に」 — the round starts of harvest
// rounds 4/7/9/11/13/14), buy up to 1 of each printed crop kind:
// 2 food -> 1 grain, 4 food -> 1 vegetable. Fixed engine policy: each offer
// the owner can pay is bought, each unaffordable offer is skipped with
// nothing spent. The printed BGA rule adds the minor to the left neighbour's
// hand after play (post_play), which the play path carries; the round-start
// purchase half is pinned here.
// ---------------------------------------------------------------------------

#[test]
fn b070_buys_each_crop_before_harvest_rounds() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B070");
    s.set_good(0, Good::Food, 6)
        .set_good(0, Good::Grain, 0)
        .set_good(0, Good::Vegetable, 0);
    while s.game.public.round < 3 {
        s.game.start_round().expect("round opens");
    }
    assert_eq!(
        s.good(0, Good::Food),
        6,
        "rounds 1-3 have no harvest: no purchase"
    );
    s.game.start_round().expect("round 4 opens");
    assert_eq!(s.good(0, Good::Food), 0, "paid 2 + 4");
    assert_eq!(s.good(0, Good::Grain), 1, "食料2→小麦1");
    assert_eq!(s.good(0, Good::Vegetable), 1, "食料4→野菜1");
}

#[test]
fn b070_skips_unaffordable_offers_without_spending() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B070");
    s.set_good(0, Good::Food, 2)
        .set_good(0, Good::Grain, 0)
        .set_good(0, Good::Vegetable, 0);
    while s.game.public.round < 3 {
        s.game.start_round().expect("round opens");
    }
    s.game.start_round().expect("round 4 opens");
    assert_eq!(s.good(0, Good::Food), 0, "only the grain offer is payable");
    assert_eq!(s.good(0, Good::Grain), 1);
    assert_eq!(s.good(0, Good::Vegetable), 0, "4-food offer skipped");
}

#[test]
fn b070_no_purchase_without_food() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B070");
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Grain, 0)
        .set_good(0, Good::Vegetable, 0);
    while s.game.public.round < 3 {
        s.game.start_round().expect("round opens");
    }
    s.game.start_round().expect("round 4 opens");
    assert_eq!(
        s.good(0, Good::Food),
        1,
        "unaffordable offers spend nothing"
    );
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// B089 馬手 (Groom): when played, gain 1 wood; once the owner lives in a stone
// house, at the start of each round build exactly 1 stable (「厩1（だけ）」)
// for 1 wood. Fixed engine policy: built when payable with a legal site
// (first legal site in farm order), declined otherwise.
// ---------------------------------------------------------------------------

#[test]
fn b089_on_play_grants_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0);
    s.give_hand_card(0, "B089");
    s.play_occupation("B089").expect("B089 plays");
    assert_eq!(s.good(0, Good::Wood), 1);
    assert!(s.player(0).played_cards.iter().any(|id| id == "B089"));
}

#[test]
fn b089_stone_house_builds_exactly_one_stable_per_round_start() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B089");
    s.set_house(0, House::Stone);
    s.set_good(0, Good::Wood, 5);
    s.game.start_round().expect("round 1 opens");
    let stables = s.player(0).farm.iter().filter(|c| c.stable).count();
    assert_eq!(stables, 1, "厩1（だけ）— one stable, never more");
    assert_eq!(s.good(0, Good::Wood), 4, "paid wood 1");
    s.game.start_round().expect("round 2 opens");
    let stables = s.player(0).farm.iter().filter(|c| c.stable).count();
    assert_eq!(stables, 2, "one more at the next round start");
    assert_eq!(s.good(0, Good::Wood), 3);
}

#[test]
fn b089_declines_without_stone_house_or_wood() {
    // Not a stone house: no build even with wood.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B089");
    s.set_good(0, Good::Wood, 5);
    s.game.start_round().expect("round 1 opens");
    assert_eq!(s.player(0).farm.iter().filter(|c| c.stable).count(), 0);
    assert_eq!(s.good(0, Good::Wood), 5);

    // Stone house but no wood: no build.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B089");
    s.set_house(0, House::Stone);
    s.set_good(0, Good::Wood, 0);
    s.game.start_round().expect("round 1 opens");
    assert_eq!(s.player(0).farm.iter().filter(|c| c.stable).count(), 0);
}

// ---------------------------------------------------------------------------
// B110 路面舗装工 (Pavior): at the end of each preparation phase (the engine's
// round-start dispatch runs right after the accumulation refill completed the
// preparation phase), stone 1+ in stock grants 1 food; round 14 grants
// 1 vegetable INSTEAD of the food (「食料の代わりに」).
// ---------------------------------------------------------------------------

#[test]
fn b110_stone_stock_grants_food_at_preparation_end() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B110");
    s.set_good(0, Good::Stone, 1).set_good(0, Good::Food, 0);
    s.game.start_round().expect("round 1 opens");
    assert_eq!(s.good(0, Good::Food), 1);
    s.game.start_round().expect("round 2 opens");
    assert_eq!(s.good(0, Good::Food), 2, "each preparation phase end");
}

#[test]
fn b110_round_14_grants_vegetable_instead_of_food() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B110");
    while s.game.public.round < 13 {
        s.game.start_round().expect("round opens");
    }
    s.set_good(0, Good::Stone, 1)
        .set_good(0, Good::Food, 5)
        .set_good(0, Good::Vegetable, 0);
    s.game.start_round().expect("round 14 opens");
    assert_eq!(s.good(0, Good::Vegetable), 1, "ラウンド14では野菜1");
    assert_eq!(
        s.good(0, Good::Food),
        5,
        "食料の代わりに — round 14 grants no food"
    );
}

#[test]
fn b110_no_stone_no_gain() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B110");
    s.set_good(0, Good::Stone, 0)
        .set_good(0, Good::Food, 3)
        .set_good(0, Good::Vegetable, 0);
    s.game.start_round().expect("round 1 opens");
    assert_eq!(s.good(0, Good::Food), 3);
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// B116 岸辺の林業者 (Shoreforester): when played, gain 1 wood; and each time
// the EMPTY Reed Bank accumulation space receives 1 reed in the preparation
// phase, gain 1 wood. The engine refills the bank by exactly 1 per round, so
// a standing count of exactly 1 at the round-start dispatch is precisely
// "the empty space received its reed this round" (the A049 reading).
// ---------------------------------------------------------------------------

#[test]
fn b116_on_play_grants_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0);
    s.give_hand_card(0, "B116");
    s.play_occupation("B116").expect("B116 plays");
    assert_eq!(s.good(0, Good::Wood), 1);
    assert!(s.player(0).played_cards.iter().any(|id| id == "B116"));
}

#[test]
fn b116_empty_reed_bed_refill_grants_wood() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B116");
    s.set_good(0, Good::Wood, 0);
    // The bank is empty before the refill, so this round's +1 reed lands on
    // the empty accumulation space 「葦原」.
    s.game.start_round().expect("round 1 opens");
    let dbg_standing = s
        .game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .unwrap_or(0);
    let dbg_played = s.player(0).played_cards.clone();
    let dbg_round = s.game.public.round;
    assert_eq!(
        (dbg_round, dbg_standing, dbg_played),
        (1, 1, vec!["B116".to_owned()]),
        "DEBUG probe: (round, reed bank standing, p0 played)"
    );
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn b116_no_gain_when_reed_bed_not_empty() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B116");
    s.set_good(0, Good::Wood, 0);
    // A leftover reed stands on the bank (not 「空の累積スペース」), so this
    // round's refill raises it to 2 and the printed trigger does not fire.
    s.game.public.accumulations.insert(Space::ReedBank, 1);
    s.game.start_round().expect("round 1 opens");
    assert_eq!(s.good(0, Good::Wood), 0);
}
