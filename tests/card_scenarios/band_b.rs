//! Band B card scenario tests (25 cards: B006, B007, B010, B013, B019, B037,
//! B049, B050, B054, B057, B061, B062, B077, B095, B098, B099, B102, B107,
//! B117, B118, B121, B126, B142, B151, B160).

use super::harness::Scenario;
use agricola_re_ai::engine::{Detail, Plant};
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
    for cell in [1, 2, 3, 4, 6, 7] {
        s.set_field(0, cell, None);
    }
    s.add_pasture(0, 0, vec![8, 9], Some(Animal::Sheep), 1)
        .add_pasture(0, 1, vec![10, 11], Some(Animal::Boar), 1)
        .add_pasture(0, 2, vec![12, 13], Some(Animal::Cattle), 1);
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
                    extra: false,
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
                    extra: false,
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

#[test]
fn b061_three_field_rotation_includes_fields_declared_by_cards() {
    use agricola_re_ai::card_field::{
        register_card_field, sow_card_field, CardFieldCrop, CardFieldSpec,
    };
    for (declared_fields, marked_crop) in [
        (1u32, Some(CardFieldCrop::Vegetable)),
        (0, Some(CardFieldCrop::Vegetable)),
        (1, None),
        (0, None),
    ] {
        let mut scenario = Scenario::new(2);
        scenario
            .set_round(4)
            .place_played_card(0, "B061")
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10)
            .set_field(0, 2, Some((Crop::Grain, 2)))
            .set_field(0, 3, marked_crop.is_none().then_some((Crop::Vegetable, 2)));
        let owner = &mut scenario.game.public.players[0];
        if declared_fields == 1 {
            register_card_field(owner, CardFieldSpec::standard("TEST_B061_CARD_FIELD")).unwrap();
            if let Some(crop) = marked_crop {
                owner.supply.vegetable += 1;
                sow_card_field(owner, "TEST_B061_CARD_FIELD", 0, crop, false).unwrap();
            }
        } else if marked_crop.is_some() {
            // A vegetable in personal supply is not a vegetable field.
            owner.supply.vegetable += 1;
        }
        scenario.must_apply(Space::Forest, Detail::None);
        scenario.must_apply(Space::ClayPit, Detail::None);
        scenario.must_apply(Space::ReedBank, Detail::None);
        scenario.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(scenario.good(0, Good::Food), 3 * declared_fields);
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
// B019 突き鋤 (Moldboard Plow): place 2 field tiles on the card; each Farmland
// use may plow 1 additional field from the card (max 1 per use, and every
// placed extra field spends one parked tile). Rebuilt from PR #2957: its
// use_limit fix (Some(2) -> None) is already on main (#2901 — the two tiles
// are the natural lifetime limit), so these tests pin the current optional
// plow semantics: the offer is a PlowFields pending; a headless apply
// auto-accepts the first offered site, and a declined offer leaves the tile
// parked on the card.
// ---------------------------------------------------------------------------

/// Helper to read the field-tile counter on the owner's B019 card.
fn b019_tiles_on_card(s: &Scenario, player: usize) -> Option<u32> {
    s.game
        .public
        .card_accumulations
        .get(&player)
        .and_then(|by_card| by_card.get("B019"))
        .and_then(|by_good| by_good.get(&Good::Food))
        .copied()
}

/// Play B019 for P0 with the prerequisite occupation met and enough workers
/// for the multi-use scenarios (all placements stay in round 1, so no harvest
/// interferes).
fn b019_played_scenario() -> Scenario {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 1, &[])
        .set_good(0, Good::Wood, 2)
        .give_hand_card(0, "B019");
    s.play_minor("B019").expect("B019 must be playable");
    s
}

/// B019-normal: playing the card stores 2 field tiles on it.
#[test]
fn b019_play_stores_two_field_tiles_on_card() {
    let s = b019_played_scenario();

    assert_eq!(
        b019_tiles_on_card(&s, 0),
        Some(2),
        "two field tiles are stored on the card"
    );
    assert_eq!(
        s.player(0).fields(),
        0,
        "no field reaches the farm at play time"
    );
}

/// B019 main effect: after the card is played, the owner's Farmland use
/// offers 1 extra plow. A headless apply auto-accepts the first offered site,
/// consuming one parked tile (max 1 per use) on top of the base Farmland plow.
#[test]
fn b019_owner_farmland_use_consumes_one_tile_and_plows_extra_field() {
    let mut s = b019_played_scenario();
    assert_eq!(b019_tiles_on_card(&s, 0), Some(2));

    // P1 passes through Day Laborer, then the owner uses Farmland.
    assert_eq!(s.game.public.active_player, 1);
    s.must_apply(Space::DayLaborer, Detail::None);
    assert_eq!(s.game.public.active_player, 0);
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });

    // One tile consumed from the card (2 -> 1).
    assert_eq!(
        b019_tiles_on_card(&s, 0),
        Some(1),
        "Farmland use consumes 1 tile from the card (max 1 per use)"
    );
    // Two fields on farm: 1 base Farmland + 1 extra from B019.
    assert_eq!(
        s.player(0).fields(),
        2,
        "base Farmland plow + 1 extra from B019"
    );
}

/// B019 second use: another Farmland use consumes the last tile.
#[test]
fn b019_second_farmland_use_consumes_last_tile() {
    let mut s = b019_played_scenario();

    // First Farmland use (Round 1: P1 passes first, then finishes the round).
    s.must_apply(Space::DayLaborer, Detail::None);
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });
    assert_eq!(b019_tiles_on_card(&s, 0), Some(1));
    assert_eq!(s.player(0).fields(), 2);

    // Finish Round 1 so Farmland resets for Round 2 (P0 remains starting player).
    s.must_apply(Space::Fishing, Detail::None); // P1

    // Second Farmland use (Round 2).
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });

    // Last tile consumed, counter entry removed entirely.
    assert_eq!(
        b019_tiles_on_card(&s, 0),
        None,
        "second Farmland use consumes the last tile; ledger entry drops"
    );
    // Two more fields: 1 base + 1 extra = 4 total.
    assert_eq!(
        s.player(0).fields(),
        4,
        "second use adds base + extra = 2 more fields"
    );
}

/// B019 exhausted: no tiles left on card -> Farmland use only plows base field.
#[test]
fn b019_exhausted_farmland_only_plows_base_field() {
    let mut s = b019_played_scenario();

    // Exhaust both tiles across Rounds 1 and 2.
    s.must_apply(Space::DayLaborer, Detail::None); // P1 (R1)
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell }); // P0 (R1)
    s.must_apply(Space::Fishing, Detail::None); // P1 (R1 ends -> R2)

    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell }); // P0 (R2)
    assert_eq!(b019_tiles_on_card(&s, 0), None);
    assert_eq!(s.player(0).fields(), 4);

    // Finish Round 2 so Farmland resets for Round 3 (P0 remains starting player).
    s.must_apply(Space::DayLaborer, Detail::None); // P1 (R2)
    s.must_apply(Space::Fishing, Detail::None); // P0 (R2)
    s.must_apply(Space::Forest, Detail::None); // P1 (R2 ends -> R3)

    // Third Farmland use (Round 3): no tiles left, only base plow (no offer at all).
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });
    assert_eq!(b019_tiles_on_card(&s, 0), None, "card stays exhausted");
    assert_eq!(
        s.player(0).fields(),
        5,
        "only base Farmland plow (no extra from exhausted card)"
    );
}

/// B019 boundaries: the tile stock is only consumed when the OWNER uses
/// Farmland. Another player's Farmland use leaves the owner's tiles alone,
/// and the owner's own non-Farmland placement leaves them alone too.
#[test]
fn b019_tiles_stay_when_space_or_owner_does_not_match() {
    let mut s = b019_played_scenario();

    // Opponent's Farmland use must not touch the owner's stock.
    assert_eq!(s.game.public.active_player, 1);
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(1))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });
    assert_eq!(
        b019_tiles_on_card(&s, 0),
        Some(2),
        "P1's Farmland use is not B019's trigger"
    );
    assert_eq!(s.player(1).fields(), 1, "P1 plows their own base field");
    assert_eq!(s.player(0).fields(), 0, "the owner gains no field");

    // Owner's own non-Farmland placement does not consume either.
    s.must_apply(Space::Fishing, Detail::None); // P0
    assert_eq!(
        b019_tiles_on_card(&s, 0),
        Some(2),
        "only owner's Farmland uses consume the parked tiles"
    );
    assert_eq!(s.player(0).fields(), 0);
}

/// B019 optional: the extra plow is optional in the printed rules ("置くことが
/// できる" = may place). The engine models the decision as a `PlowFields`
/// pending offer (#2901): a declined offer keeps the tile parked and plows
/// only the base Farmland field, and the card offers again on the next
/// Farmland use. (Supersedes PR #2957's auto-consume pin, which predated the
/// wired decision hook.)
#[test]
fn b019_declined_offer_keeps_tile_for_a_later_farmland_use() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    let mut s = b019_played_scenario();

    // P1 passes, then the owner's Farmland use pauses on the B019 offer.
    s.must_apply(Space::DayLaborer, Detail::None);
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    let transition = s
        .apply_with_decisions(Space::Farmland, Detail::Plow { cell })
        .unwrap();
    let Transition::Paused(pending) = transition else {
        panic!("B019 must offer the extra plow")
    };
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        ..
    } = &pending.kind
    else {
        panic!("expected a B019 PlowFields offer")
    };
    assert_eq!(source_card, "B019");
    assert!(!valid_sites.is_empty());
    s.resolve_pending(PendingResolution::PlowFields {
        site_indices: vec![],
    })
    .unwrap();

    // Declined: the tile stays parked and only the base field was plowed.
    assert_eq!(
        b019_tiles_on_card(&s, 0),
        Some(2),
        "declining keeps the tile on the card"
    );
    assert_eq!(
        s.player(0).fields(),
        1,
        "declined offer plows the base field only"
    );

    // Finish Round 1 so Farmland resets for Round 2 (P0 remains starting player).
    s.must_apply(Space::Fishing, Detail::None); // P1 (R1 ends -> R2)

    // The card offers again on the next Farmland use; accepting then spends
    // the parked tile.
    let cell = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(s.player(0))[0];
    s.must_apply(Space::Farmland, Detail::Plow { cell });
    assert_eq!(b019_tiles_on_card(&s, 0), Some(1));
    assert_eq!(s.player(0).fields(), 3);
}
