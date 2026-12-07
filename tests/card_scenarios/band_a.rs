//! Band A card scenario tests (31 cards: A008, A012, A025, A026, A032, A033,
//! A036, A038, A063, A067, A075, A078, A080, A085, A087, A088, A098, A110,
//! A112, A116, A118, A119, A125, A132, A133, A134, A135, A143, A145, A154, A155).

use super::harness::Scenario;
use agricola_re_ai::cards::verified_exchange_cards;
use agricola_re_ai::engine::{Detail, Plant};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Game, Good, House, Improvement, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

// ---------------------------------------------------------------------------
// A008 食材かご (Food Basket): cost 1 reed; prereq 2 occs + 2 imps; +1 grain, +1 veg.
// ---------------------------------------------------------------------------

#[test]
fn a008_normal_and_prereq_failures() {
    // Normal: 2 occs + 2 imps + 1 reed -> +1 grain, +1 vegetable
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Reed, 1)
            .set_good(0, Good::Grain, 0)
            .set_good(0, Good::Vegetable, 0)
            .add_played_occupations(0, 2, &[])
            .add_major(0, Improvement::Fireplace2)
            .add_major(0, Improvement::Well)
            .give_hand_card(0, "A008");
        s.play_minor("A008").expect("A008 should play");
        assert_eq!(s.good(0, Good::Reed), 0);
        assert_eq!(s.good(0, Good::Grain), 1);
        assert_eq!(s.good(0, Good::Vegetable), 1);
    }

    // Prereq fail: only 1 occupation
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Reed, 1)
            .add_played_occupations(0, 1, &[])
            .add_major(0, Improvement::Fireplace2)
            .add_major(0, Improvement::Well)
            .give_hand_card(0, "A008");
        assert!(s.play_minor("A008").is_err());
    }

    // Prereq fail: only 1 improvement
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Reed, 1)
            .add_played_occupations(0, 2, &[])
            .add_major(0, Improvement::Fireplace2)
            .give_hand_card(0, "A008");
        assert!(s.play_minor("A008").is_err());
    }
}

// ---------------------------------------------------------------------------
// A012 水飲み場 (Drinking Trough): each pasture holds +2 animals (ignore stables).
// ---------------------------------------------------------------------------

#[test]
fn a012_pasture_capacity_with_and_without_stable() {
    // 4-cell pasture without A012: base capacity = 8
    {
        let mut s = Scenario::new(2);
        s.add_pasture(0, 0, vec![2, 3, 7, 8], None, 0);
        let cap = s.player(0).pasture_capacity(&s.player(0).pastures[0]);
        assert_eq!(cap, 8);
    }

    // 4-cell pasture with A012: 8 + 2 = 10
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A012")
            .add_pasture(0, 0, vec![2, 3, 7, 8], None, 0);
        let cap = s.player(0).pasture_capacity(&s.player(0).pastures[0]);
        assert_eq!(cap, 10);
    }

    // 4-cell pasture with A012 + 1 stable: 8*2 + 2 = 18 (bonus NOT doubled)
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A012")
            .add_pasture(0, 0, vec![2, 3, 7, 8], None, 0)
            .set_stable(0, 2);
        let cap = s.player(0).pasture_capacity(&s.player(0).pastures[0]);
        assert_eq!(cap, 18);
    }
}

// ---------------------------------------------------------------------------
// A025 乳母車 (Bassinet): multi-turn work phase ordering — may use the first
// non-accumulating space used by another player while it holds 1 person.
// ---------------------------------------------------------------------------

#[test]
fn a025_first_non_accum_space_multi_turn_sequence() {
    // P1 takes Farmland first (1st non-accum space, 1 occupant) -> P0 (with A025) can also take Farmland
    {
        let mut s = Scenario::new(3);
        s.place_played_card(1, "A025");
        // P0 takes Forest (accumulating space -> does NOT set first_non_accum_space_used)
        s.must_apply(Space::Forest, Detail::None);
        // P1 takes DayLaborer (1st non-accumulating space!)
        s.must_apply(Space::DayLaborer, Detail::None);
        // P2 takes GrainSeeds (2nd non-accumulating space)
        s.must_apply(Space::GrainSeeds, Detail::None);
        // P0 takes ClayPit
        s.must_apply(Space::ClayPit, Detail::None);
        // P1 cannot enter GrainSeeds (not the 1st non-accum space)
        assert!(s.apply(Space::GrainSeeds, Detail::None).is_err());
        // P1 owns DayLaborer itself -> printed A025 allows self-share on the 1st non-accum space
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(
            *s.game
                .public
                .space_occupants
                .get(&Space::DayLaborer)
                .unwrap(),
            2
        );
        assert!(s.player(1).bassinet_first_occupied_used);
    }

    // P0 takes DayLaborer first -> P1 (with A025) CAN share DayLaborer; then P2 (with A025? no, crowded!)
    {
        let mut s = Scenario::new(3);
        s.place_played_card(1, "A025");
        s.must_apply(Space::DayLaborer, Detail::None); // P0 -> 1st non-accum, 1 occupant
                                                       // P1 has A025 -> allowed to share DayLaborer!
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(
            *s.game
                .public
                .space_occupants
                .get(&Space::DayLaborer)
                .unwrap(),
            2
        );
        // Now DayLaborer has 2 occupants -> even if P2 also had A025, crowded (2 occupants) is rejected
        s.place_played_card(2, "A025");
        assert!(
            s.apply(Space::DayLaborer, Detail::None).is_err(),
            "crowded space (2 occupants) must be rejected"
        );
    }
}

// ---------------------------------------------------------------------------
// A026 寝室 (Sleeping Corner): prereq 2 grain fields; Wish for Children usable
// when occupied by another player.
// ---------------------------------------------------------------------------

#[test]
fn a026_prereq_and_occupied_wish_for_children() {
    // Prereq failure: only 1 grain field
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 1)
            .set_field(0, 2, Some((Crop::Grain, 2)))
            .give_hand_card(0, "A026");
        assert!(s.play_minor("A026").is_err());
    }

    // P0 occupies FamilyGrowthWithRoom -> P1 (with A026 and 3 rooms) can ALSO use it,
    // but cannot use another occupied space like Farmland.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .set_rooms(0, 3)
            .set_rooms(1, 3)
            .place_played_card(1, "A026");
        // P0 uses FamilyGrowthWithRoom
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
        // P1 uses FamilyGrowthWithRoom despite P0's worker!
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
        assert_eq!(s.player(1).family, 3);
        // P0 uses DayLaborer -> P1 cannot share DayLaborer
        s.must_apply(Space::DayLaborer, Detail::None);
        assert!(s.apply(Space::DayLaborer, Detail::None).is_err());
    }

    // Own worker on FamilyGrowthWithRoom -> owner cannot re-enter own space
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .set_rooms(0, 4)
            .place_played_card(0, "A026");
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1
        assert!(
            s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err(),
            "A026 must not allow re-entering own occupied FamilyGrowthWithRoom"
        );
    }
}

// ---------------------------------------------------------------------------
// A032 かいば桶 (Manger): end_scoring pasture area thresholds 6->1, 7->2, 8->3, 10->4.
// ---------------------------------------------------------------------------

#[test]
fn a032_pasture_area_thresholds() {
    let cases: &[(usize, i32)] = &[(5, 0), (6, 1), (7, 2), (8, 3), (9, 3), (10, 4)];
    for &(area, expected_bonus) in cases {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "A032");

        // Build one contiguous pasture of `area` cells (using cells 1..=4, 6..=9, 10..=14)
        let pool: Vec<usize> = vec![1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14];
        let cells = pool[..area].to_vec();
        base.add_pasture(0, 0, cells.clone(), None, 0);
        with_card.add_pasture(0, 0, cells, None, 0);

        let diff = with_card.score(0).total - base.score(0).total;
        assert_eq!(
            diff, expected_bonus,
            "A032 bonus for pasture_area={area} should be {expected_bonus}"
        );
    }
}

// ---------------------------------------------------------------------------
// A033 新しい土地 (Big Country): cost none, 0 printed points, prereq all 15
// farmyard spaces used. On play, immediately gain 1 bonus point and 2 food per
// complete round not yet started (`14 - round`).
// ---------------------------------------------------------------------------

fn fill_farmyard_mixed(s: &mut Scenario, player: usize) {
    // Starting rooms are cells 0 and 5; add cell 1 as a 3rd room.
    // Fields on 2, 3, 4; fenced pasture on 6, 7, 8, 11, 12, 13;
    // unfenced stables on 9, 10, 14 -> all 15 spaces used.
    s.set_room_cells(player, &[0, 1, 5])
        .set_field(player, 2, None)
        .set_field(player, 3, Some((Crop::Grain, 2)))
        .set_field(player, 4, None)
        .add_pasture(player, 0, vec![6, 7, 8, 11, 12, 13], None, 0)
        .set_stable(player, 9)
        .set_stable(player, 10)
        .set_stable(player, 14);
}

#[test]
fn a033_registry_definition_and_prereq_boundary() {
    use agricola_re_ai::cards::{
        card_set_for_game, CardEffect, CardKind, CardRequirement, CountKind,
    };

    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A033").expect("A033 must be registered");
    let card = registry.get(card_id).expect("A033 must be retrievable");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    let prereq = CardEffect::Prerequisite {
        rule: CardRequirement::FarmyardAllUsed,
    };
    let pts = CardEffect::OnPlayGainPointsPerRemainingRound {
        points_per_round: 1,
    };
    let food = CardEffect::OnPlayGainPerCount {
        count_kind: CountKind::RemainingRounds,
        good: Good::Food,
        amount: 2,
    };
    assert!(card.effects.contains(&prereq));
    assert!(card.effects.contains(&pts));
    assert!(card.effects.contains(&food));

    // Eligible at 2, 3, and 4 players.
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        assert!(set.definition("A033").is_some(), "{players}p");
    }

    // Prereq failure: 14 of 15 spaces used (cell 14 left empty without stable).
    {
        let mut s = Scenario::new(2);
        fill_farmyard_mixed(&mut s, 0);
        s.game.public.players[0].farm[14].stable = false;
        s.set_round(10).give_hand_card(0, "A033");
        assert!(
            s.play_minor("A033").is_err(),
            "A033 must be rejected when even 1 farmyard space is unused"
        );
    }

    // Prereq failure: starting empty farmyard (2 rooms, 13 unused spaces).
    {
        let mut s = Scenario::new(2);
        s.set_round(1).give_hand_card(0, "A033");
        assert!(s.play_minor("A033").is_err());
    }
}

#[test]
fn a033_scales_bonus_points_and_food_across_round_boundaries() {
    use agricola_re_ai::cards::remaining_rounds;

    // Verify the shared helper and every single round 1..=14 through the real
    // engine play path (`MeetingPlace` -> `PlayMinor`), including key specs:
    // - R1 (13 left) -> +13 bonus pts, +26 food
    // - R9 (5 left, A033-normal) -> +5 bonus pts, +10 food
    // - R12 (2 left, BGA wiki note) -> +2 bonus pts, +4 food
    // - R13 (1 left, boundary before final round) -> +1 bonus pt, +2 food
    // - R14 (0 left, A033-boundary) -> 0 bonus pts, 0 food
    for round in 1..=14u8 {
        let expected_remaining = 14 - round;
        assert_eq!(remaining_rounds(round), expected_remaining);

        let mut s = Scenario::new(2);
        fill_farmyard_mixed(&mut s, 0);
        s.set_round(round)
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Wood, 0)
            .give_hand_card(0, "A033");

        s.play_minor("A033")
            .unwrap_or_else(|e| panic!("A033 must play cleanly in round {round}: {e}"));

        let expected_points = i32::from(expected_remaining);
        let expected_food = u32::from(expected_remaining) * 2;
        assert_eq!(
            s.player(0).bonus_points,
            expected_points,
            "round {round} (remaining {expected_remaining}) bonus_points"
        );
        assert_eq!(
            s.player(0).card_points,
            0,
            "round {round} printed card_points must remain 0"
        );
        assert_eq!(
            s.good(0, Good::Food),
            expected_food,
            "round {round} (remaining {expected_remaining}) food"
        );
        assert_eq!(s.good(0, Good::Wood), 0, "wood unchanged");
        assert_eq!(
            s.score(0).categories.get("bonus_points").copied(),
            Some(expected_points),
            "round {round} score breakdown must include bonus_points"
        );
    }

    // Serialized round-trip preserves A033's bonus_points and food after round-12 play.
    let mut s = Scenario::new(2);
    fill_farmyard_mixed(&mut s, 0);
    s.set_round(12)
        .set_good(0, Good::Food, 0)
        .give_hand_card(0, "A033");
    s.play_minor("A033").expect("A033 plays in round 12");
    let json = serde_json::to_string(&s.game).expect("serialize game");
    let restored: Game = serde_json::from_str(&json).expect("deserialize game");
    restored.validate().expect("restored game validates");
    assert_eq!(restored.state_hash(), s.game.state_hash());
    assert_eq!(restored.public.players[0].bonus_points, 2);
    assert_eq!(restored.public.players[0].supply.food, 4);
}

// ---------------------------------------------------------------------------
// A036 ファサード彫刻 (Facades Carving): cost 2 clay; exchange food -> points
// up to completed harvests.
// ---------------------------------------------------------------------------

#[test]
fn a036_normal_capped_and_zero_harvests() {
    // Round 14 (5 completed harvests), food 3 -> exchange 3 (-3 food, +3 points)
    {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        s.set_round(14)
            .set_good(0, Good::Clay, 2)
            .set_good(0, Good::Food, 3)
            .give_hand_card(0, "A036");
        s.dispatch_play_card(0, "A036")
            .expect("A036 play in round 14");
        assert_eq!(s.good(0, Good::Food), 0);
        assert_eq!(s.player(0).card_points, 3);
    }

    // Round 8 (2 completed harvests), food 3 -> capped at 2 (-2 food, +2 points)
    {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        s.set_round(8)
            .set_good(0, Good::Clay, 2)
            .set_good(0, Good::Food, 3)
            .give_hand_card(0, "A036");
        s.dispatch_play_card(0, "A036")
            .expect("A036 play in round 8");
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.player(0).card_points, 2);
    }

    // Round 2 (0 completed harvests), food 3 -> 0 exchanged
    {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        s.set_round(2)
            .set_good(0, Good::Clay, 2)
            .set_good(0, Good::Food, 3)
            .give_hand_card(0, "A036");
        s.dispatch_play_card(0, "A036")
            .expect("A036 play in round 2");
        assert_eq!(s.good(0, Good::Food), 3);
        assert_eq!(s.player(0).card_points, 0);
    }
}

// ---------------------------------------------------------------------------
// A038 羊の毛布 (Wool Blankets): prereq 5 sheep; end_scoring wood +3, clay +2, stone +0.
// ---------------------------------------------------------------------------

#[test]
fn a038_prereq_and_house_material_scoring() {
    // Prereq fail: 4 sheep
    {
        let mut s = Scenario::new(2);
        s.add_pasture(0, 0, vec![2, 3, 7], Some(Animal::Sheep), 4)
            .give_hand_card(0, "A038");
        assert!(s.play_minor("A038").is_err());
    }

    // Scoring by house material
    for (house, expected) in [(House::Wood, 3), (House::Clay, 2), (House::Stone, 0)] {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        base.set_house(0, house);
        with_card.set_house(0, house).place_played_card(0, "A038");
        let diff = with_card.score(0).total - base.score(0).total;
        assert_eq!(
            diff, expected,
            "A038 bonus for {house:?} should be {expected}"
        );
    }
}

// ---------------------------------------------------------------------------
// A063 オランダ式風車 (Dutch Windmill): after bake bread in round right after
// harvest (5, 8, 10, 12, 14) -> +3 food; other rounds -> 0.
// ---------------------------------------------------------------------------

#[test]
fn a063_bake_after_harvest_round_vs_other_round() {
    // Round 5 (after round 4 harvest): Fireplace2 bakes 1 grain -> 2 food + 3 A063 = 5 food
    {
        let mut s = Scenario::new(2);
        s.set_round(5)
            .reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "A063")
            .add_major(0, Improvement::Fireplace2)
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        );
        assert_eq!(s.good(0, Good::Food), 5);
    }

    // Round 6 (not right after harvest): Fireplace2 bakes 1 grain -> 2 food only
    {
        let mut s = Scenario::new(2);
        s.set_round(6)
            .reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "A063")
            .add_major(0, Improvement::Fireplace2)
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
}

// ---------------------------------------------------------------------------
// A067 穀物スコップ (Corn Scoop): after GrainSeeds -> +1 grain.
// ---------------------------------------------------------------------------

#[test]
fn a067_grain_seeds_vs_other_space() {
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A067").set_good(0, Good::Grain, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Grain), 2); // 1 base + 1 A067
    }
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A067").set_good(0, Good::Grain, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Grain), 0);
    }
}

// ---------------------------------------------------------------------------
// A075 木挽水車 (Lumber Mill): prereq <= 3 occs; -1 wood on improvements only.
// ---------------------------------------------------------------------------

#[test]
fn a075_prereq_discount_floor_and_non_improvement() {
    // Prereq fail: 4 occupations
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Stone, 2)
            .add_played_occupations(0, 4, &[])
            .give_hand_card(0, "A075");
        assert!(s.play_minor("A075").is_err());
    }

    // Improvement wood discount: Joinery costs 2 wood + 2 stone -> with A075 costs 1 wood + 2 stone
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .place_played_card(0, "A075")
            .set_good(0, Good::Wood, 2)
            .set_good(0, Good::Stone, 2);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 1);
    }

    // Without A075: Joinery costs full 2 wood
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .set_good(0, Good::Wood, 2)
            .set_good(0, Good::Stone, 2);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
    }

    // Wood cost 0 improvement (Fireplace2: 2 clay) -> wood stays 0 (no negative cost)
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .place_played_card(0, "A075")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Clay, 2);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
    }

    // Non-improvement (building a wooden room): pays full 5 wood
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A075")
            .set_good(0, Good::Wood, 5)
            .set_good(0, Good::Reed, 2);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

// ---------------------------------------------------------------------------
// A078 カヌー (Canoe): prereq >= 1 occ; after Fishing -> +1 food, +1 reed.
// ---------------------------------------------------------------------------

#[test]
fn a078_prereq_and_fishing_bonus() {
    // Prereq fail: 0 occupations
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Wood, 2).give_hand_card(0, "A078");
        assert!(s.play_minor("A078").is_err());
    }

    // Fishing -> base food + 1 food, +1 reed
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A078")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Reed, 0);
        let accum = *s.game.public.accumulations.get(&Space::Fishing).unwrap();
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Food), accum + 1);
        assert_eq!(s.good(0, Good::Reed), 1);
    }

    // DayLaborer -> no A078 bonus (only base 2 food, 0 reed)
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A078")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Reed, 0);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Food), 2);
        assert_eq!(s.good(0, Good::Reed), 0);
    }
}

// ---------------------------------------------------------------------------
// A080 石ばさみ (Stone Tongs): WesternQuarry or EasternQuarry -> +1 stone.
// ---------------------------------------------------------------------------

#[test]
fn a080_western_eastern_quarry_and_non_quarry() {
    for (card, space) in [
        (RoundCard::WesternQuarry, Space::WesternQuarry),
        (RoundCard::EasternQuarry, Space::EasternQuarry),
    ] {
        let mut s = Scenario::new(2);
        s.reveal_round_card(card)
            .place_played_card(0, "A080")
            .set_good(0, Good::Stone, 0);
        s.game.public.accumulations.insert(space, 1);
        s.must_apply(space, Detail::None);
        assert_eq!(
            s.good(0, Good::Stone),
            2,
            "A080 must add +1 stone on {space:?}"
        );
    }

    let mut s = Scenario::new(2);
    s.place_played_card(0, "A080").set_good(0, Good::Stone, 0);
    s.must_apply(Space::ClayPit, Detail::None);
    assert_eq!(s.good(0, Good::Stone), 0);
}

// ---------------------------------------------------------------------------
// A085 家政婦 (Homekeeper): 3x5 grid orthogonal adjacency — at most 1 clay/stone
// room orthogonally adjacent to BOTH a field and a pasture holds +1 person.
// ---------------------------------------------------------------------------

#[test]
fn a085_grid_orthogonal_vs_diagonal_adjacency_and_cap() {
    // 3x5 grid indices:
    //  0  1  2  3  4
    //  5  6  7  8  9
    // 10 11 12 13 14
    // Starting rooms are at 0 and 5.

    // Clay room at 5 orthogonally adjacent to field at 6 and pasture at 10 -> can grow to 3 with 2 rooms!
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Clay)
            .set_field(0, 6, None)
            .add_pasture(0, 0, vec![10], None, 0);
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
        assert_eq!(s.player(0).family, 3);
    }

    // Stone room qualifies identically
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Stone)
            .set_field(0, 6, None)
            .add_pasture(0, 0, vec![10], None, 0);
        s.must_apply(Space::FamilyGrowthWithRoom, Detail::None);
        assert_eq!(s.player(0).family, 3);
    }

    // Wood house never qualifies
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Wood)
            .set_field(0, 6, None)
            .add_pasture(0, 0, vec![10], None, 0);
        assert!(s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err());
    }

    // Diagonal adjacency only (field at 6 orthogonal to 5, pasture at 11 diagonal to 5) -> does NOT qualify!
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Clay)
            .set_field(0, 6, None)
            .add_pasture(0, 0, vec![11], None, 0);
        assert!(
            s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err(),
            "diagonal pasture must not satisfy A085 orthogonal adjacency"
        );
    }

    // Pasture only (no field adjacent) -> does NOT qualify
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Clay)
            .add_pasture(0, 0, vec![10], None, 0);
        assert!(s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err());
    }

    // Cap at 1 extra person even if TWO rooms qualify (room 0 adj field 1 & pasture 5? no, rooms 0,5;
    // field at 1 & 6, pasture at 10? Put rooms at 1 & 6, field at 2 & 7, pasture at 0 & 5 -> both rooms qualify!)
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::FamilyGrowthWithRoom)
            .place_played_card(0, "A085")
            .set_house(0, House::Clay)
            .set_room_cells(0, &[1, 6])
            .set_field(0, 2, None)
            .set_field(0, 7, None)
            .add_pasture(0, 0, vec![0, 5], None, 0)
            .set_family(0, 3); // already at 2 rooms + 1 bonus = 3
        assert!(
            s.apply(Space::FamilyGrowthWithRoom, Detail::None).is_err(),
            "at most 1 room gains +1 person (cannot grow to 4 with 2 rooms)"
        );
    }
}

// ---------------------------------------------------------------------------
// A087 修理屋 (Conservator): renovate wooden house directly to stone at normal stone cost.
// ---------------------------------------------------------------------------

#[test]
fn a087_wood_to_stone_direct_and_cost_checks() {
    // With A087: 3 wooden rooms + 1 reed + 3 stone -> renovates directly to stone
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "A087")
            .set_house(0, House::Wood)
            .set_rooms(0, 3)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Stone, 3)
            .set_good(0, Good::Clay, 0);
        s.must_apply(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        assert_eq!(s.player(0).house, House::Stone);
        assert_eq!(s.good(0, Good::Reed), 0);
        assert_eq!(s.good(0, Good::Stone), 0);
    }

    // Without A087: 0 clay, 3 stone -> cannot renovate wood directly to stone
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .set_house(0, House::Wood)
            .set_rooms(0, 3)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Stone, 3)
            .set_good(0, Good::Clay, 0);
        assert!(s
            .apply(
                Space::HouseRedevelopment,
                Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            )
            .is_err());
    }

    // With A087 but only 2 stone for 3 rooms -> still rejected
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "A087")
            .set_house(0, House::Wood)
            .set_rooms(0, 3)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Stone, 2)
            .set_good(0, Good::Clay, 0);
        assert!(s
            .apply(
                Space::HouseRedevelopment,
                Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            )
            .is_err());
    }
}

// ---------------------------------------------------------------------------
// A088 生け垣管理人 (Hedge Keeper): up to 3 free fences per fence-building action.
// ---------------------------------------------------------------------------

#[test]
fn a088_fence_wood_discount_and_unplayed() {
    // 1-cell pasture needs 4 fences -> with A088 costs 1 wood (4 - 3)
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Fencing)
            .place_played_card(0, "A088")
            .set_good(0, Good::Wood, 4);
        s.must_apply(
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![2]],
                clay_segments: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 3);
    }

    // Without A088: 1-cell pasture (4 fences) costs full 4 wood
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Fencing)
            .set_good(0, Good::Wood, 4);
        s.must_apply(
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![2]],
                clay_segments: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
    }

    // Extending existing pasture by 1 cell needs 3 new fences -> with A088 costs 0 wood!
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Fencing)
            .place_played_card(0, "A088")
            .add_pasture(0, 0, vec![2], None, 0)
            .set_good(0, Good::Wood, 0);
        s.must_apply(
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![2], vec![3]],
                clay_segments: 0,
            },
        );
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

// ---------------------------------------------------------------------------
// A098 厩建築士 (Stable Architect): +1 point per unfenced stable at scoring.
// ---------------------------------------------------------------------------

#[test]
fn a098_unfenced_vs_fenced_stables_scoring() {
    // 2 unfenced stables + 1 fenced stable -> +2 bonus points
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "A098");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2], None, 0)
                .set_stable(0, 2) // fenced
                .set_stable(0, 3) // unfenced
                .set_stable(0, 4); // unfenced
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 2);
    }

    // 0 unfenced + 2 fenced stables -> 0 bonus points
    {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "A098");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2, 3], None, 0)
                .set_stable(0, 2)
                .set_stable(0, 3);
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 0);
    }
}

// ---------------------------------------------------------------------------
// A110 仕立屋 (Roughcaster): +3 food after building clay room or renovating clay->stone.
// ---------------------------------------------------------------------------

#[test]
fn a110_clay_room_renovate_clay_to_stone_and_non_triggers() {
    // Build clay room -> +3 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A110")
            .set_house(0, House::Clay)
            .set_good(0, Good::Clay, 5)
            .set_good(0, Good::Reed, 2)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 3);
    }

    // Renovate clay -> stone -> +3 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "A110")
            .set_house(0, House::Clay)
            .set_good(0, Good::Stone, 2)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 3);
    }

    // Build wooden room -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A110")
            .set_house(0, House::Wood)
            .set_good(0, Good::Wood, 5)
            .set_good(0, Good::Reed, 2)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 0);
    }

    // Renovate wood -> clay -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "A110")
            .set_house(0, House::Wood)
            .set_good(0, Good::Clay, 2)
            .set_good(0, Good::Reed, 1)
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// A112 大鎌使い (Scythe Worker): on_play +1 grain; harvest field phase +1 grain per grain field.
// ---------------------------------------------------------------------------

#[test]
fn a112_on_play_and_harvest_extra_grain() {
    // On play -> +1 grain
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Grain, 0).give_hand_card(0, "A112");
        s.play_occupation("A112").expect("A112 plays free");
        assert_eq!(s.good(0, Good::Grain), 1);
    }

    // Harvest with 2 grain fields -> 2 base + 2 A112 = 4 grain
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "A112")
            .set_good(0, Good::Grain, 0)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10)
            .set_field(0, 2, Some((Crop::Grain, 2)))
            .set_field(0, 3, Some((Crop::Grain, 2)));
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Grain), 4);
    }

    // Harvest with 0 grain fields -> 0 grain
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "A112")
            .set_good(0, Good::Grain, 0)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Grain), 0);
    }
}

// ---------------------------------------------------------------------------
// A116 木こり (Wood Cutter): Forest / Copse / Grove -> +1 wood.
// ---------------------------------------------------------------------------

#[test]
fn a116_forest_copse_grove_and_non_wood_space() {
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "A116").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&space).unwrap();
        s.must_apply(space, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 1, "A116 on {space:?}");
    }

    let mut s = Scenario::new(4);
    s.place_played_card(0, "A116").set_good(0, Good::Wood, 0);
    s.must_apply(Space::ReedBank, Detail::None);
    assert_eq!(s.good(0, Good::Wood), 0);
}

// ---------------------------------------------------------------------------
// A118 樹木庭師 (Treegardener): field phase +1 wood; optional buy up to 2 wood
// for 1 food each (0, 1, 2, and rejected 3).
// ---------------------------------------------------------------------------

#[test]
fn a118_harvest_mandatory_wood_and_optional_buys() {
    for (buys, expected_wood, expected_food_spent) in [(0u32, 1u32, 0u32), (1, 2, 1), (2, 3, 2)] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "A118")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        let p0_plan = FeedingPlan {
            a118_wood_buys: buys,
            ..Default::default()
        };
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![p0_plan, FeedingPlan::default()],
        )
        .expect("harvest with A118 buys");
        assert_eq!(s.good(0, Good::Wood), expected_wood, "buys={buys}");
        // P0 started with 10 food, fed 4 food + spent `expected_food_spent`
        assert_eq!(
            s.good(0, Good::Food),
            10 - 4 - expected_food_spent,
            "buys={buys}"
        );
    }

    // Buying 3 exceeds the cap of 2 -> plan validation rejects
    let bad_plan = FeedingPlan {
        a118_wood_buys: 3,
        ..Default::default()
    };
    assert!(
        bad_plan.validate().is_err(),
        "a118_wood_buys > 2 must fail validation"
    );
}

// ---------------------------------------------------------------------------
// A119 薪集め (Firewood Collector): Farmland / GrainSeeds / GrainUtilization /
// Cultivation -> +1 wood.
// ---------------------------------------------------------------------------

#[test]
fn a119_all_four_spaces_and_non_matching() {
    // Farmland
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A119").set_good(0, Good::Wood, 0);
        s.must_apply(Space::Farmland, Detail::Plow { cell: 2 });
        assert_eq!(s.good(0, Good::Wood), 1);
    }
    // GrainSeeds
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A119").set_good(0, Good::Wood, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 1);
    }
    // GrainUtilization
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "A119")
            .set_good(0, Good::Wood, 0)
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
        assert_eq!(s.good(0, Good::Wood), 1);
    }
    // Cultivation
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Cultivation)
            .place_played_card(0, "A119")
            .set_good(0, Good::Wood, 0);
        s.must_apply(
            Space::Cultivation,
            Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Wood), 1);
    }
    // Non-matching (Fishing)
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A119").set_good(0, Good::Wood, 0);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

// ---------------------------------------------------------------------------
// A125 聖職者 (Priest): on_play with 2-room clay house -> +3 clay, +2 reed, +2 stone.
// ---------------------------------------------------------------------------

#[test]
fn a125_clay_two_rooms_vs_three_rooms_and_wood_house() {
    // Clay + 2 rooms -> +3 clay, +2 reed, +2 stone
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Clay)
            .set_good(0, Good::Clay, 0)
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Stone, 0)
            .give_hand_card(0, "A125");
        s.play_occupation("A125").expect("A125 plays");
        assert_eq!(s.good(0, Good::Clay), 3);
        assert_eq!(s.good(0, Good::Reed), 2);
        assert_eq!(s.good(0, Good::Stone), 2);
    }

    // Clay + 3 rooms -> 0
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Clay)
            .set_rooms(0, 3)
            .set_good(0, Good::Clay, 0)
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Stone, 0)
            .give_hand_card(0, "A125");
        s.play_occupation("A125").expect("A125 plays");
        assert_eq!(s.good(0, Good::Clay), 0);
        assert_eq!(s.good(0, Good::Reed), 0);
        assert_eq!(s.good(0, Good::Stone), 0);
    }

    // Wood + 2 rooms -> 0
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Wood)
            .set_good(0, Good::Clay, 0)
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Stone, 0)
            .give_hand_card(0, "A125");
        s.play_occupation("A125").expect("A125 plays");
        assert_eq!(s.good(0, Good::Clay), 0);
        assert_eq!(s.good(0, Good::Reed), 0);
        assert_eq!(s.good(0, Good::Stone), 0);
    }
}

// ---------------------------------------------------------------------------
// A133 ほら吹き (Braggart): end_scoring improvement_count 4->0, 5->2, 6->3, 7->4, 8->5, 9->7, 10->9.
// ---------------------------------------------------------------------------

#[test]
fn a133_improvement_count_thresholds() {
    let cases: &[(usize, i32)] = &[(4, 0), (5, 2), (6, 3), (7, 4), (8, 5), (9, 7), (10, 9)];
    for &(imps, expected) in cases {
        let mut base = Scenario::new(3);
        let mut with_card = Scenario::new(3);
        with_card.place_played_card(0, "A133");
        base.add_played_minors(0, imps, &[]);
        with_card.add_played_minors(0, imps, &[]);
        // Subtract printed card_points difference (both have the exact same minors, A133 has 0 printed pts)
        let diff = with_card.score(0).total - base.score(0).total;
        assert_eq!(diff, expected, "A133 bonus for {imps} improvements");
    }
}

// ---------------------------------------------------------------------------
// A134 満載畜産家 (Full Farmer): on_play +1 wood, +1 clay; end_scoring +1 pt per full pasture.
// ---------------------------------------------------------------------------

#[test]
fn a134_on_play_and_full_pasture_scoring() {
    // On play -> +1 wood, +1 clay
    {
        let mut s = Scenario::new(3);
        s.set_good(0, Good::Wood, 0)
            .set_good(0, Good::Clay, 0)
            .give_hand_card(0, "A134");
        s.play_occupation("A134").expect("A134 plays");
        assert_eq!(s.good(0, Good::Wood), 1);
        assert_eq!(s.good(0, Good::Clay), 1);
    }

    // 2 full pastures -> +2 bonus points
    {
        let mut base = Scenario::new(3);
        let mut with_card = Scenario::new(3);
        with_card.place_played_card(0, "A134");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2], Some(Animal::Sheep), 2)
                .add_pasture(0, 1, vec![3], Some(Animal::Boar), 2);
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 2);
    }

    // 0 full pastures (partially filled) -> 0 bonus points
    {
        let mut base = Scenario::new(3);
        let mut with_card = Scenario::new(3);
        with_card.place_played_card(0, "A134");
        for sc in [&mut base, &mut with_card] {
            sc.add_pasture(0, 0, vec![2], Some(Animal::Sheep), 1);
        }
        assert_eq!(with_card.score(0).total - base.score(0).total, 0);
    }
}

// ---------------------------------------------------------------------------
// A135 家畜官 (Animal Reeve): 3+ players occupation, cost none, 0 printed pts.
// On play: cumulative tier table by complete rounds not yet started (`14 - r`):
//   9+ left (R1..=R5)  -> 4 wood
//   6..=8   (R6..=R8)  -> 3 wood
//   3..=5   (R9..=R11) -> 2 wood
//   1..=2   (R12..=R13)-> 1 wood
//   0       (R14)      -> 0 wood
// End scoring: 1/3/5 bonus points for 2+/3+/4+ of each animal type (sheep,
// wild boar, cattle). Note: printed text awards every qualifying player;
// currently evaluated for the owner only pending cross-player scoring support
// (PR #726 / Issue #576).
// ---------------------------------------------------------------------------

#[test]
fn a135_eligibility_and_on_play_round_tier_boundaries() {
    use agricola_re_ai::cards::{card_set_for_game, remaining_rounds, remaining_rounds_gain};

    // 3+ players only.
    assert!(card_set_for_game(2, true).definition("A135").is_none());
    assert!(card_set_for_game(3, true).definition("A135").is_some());
    assert!(card_set_for_game(4, true).definition("A135").is_some());

    // (round, remaining = 14 - round, expected wood):
    // R1..=R5 (9+ left) -> 4, R6..=R8 (6..=8) -> 3 (R8 = A135-normal),
    // R9..=R11 (3..=5) -> 2, R12..=R13 (1..=2) -> 1, R14 (0 left) -> 0.
    let expected_by_round: [(u8, u8, u32); 14] = [
        (1, 13, 4),
        (2, 12, 4),
        (3, 11, 4),
        (4, 10, 4),
        (5, 9, 4),
        (6, 8, 3),
        (7, 7, 3),
        (8, 6, 3),
        (9, 5, 2),
        (10, 4, 2),
        (11, 3, 2),
        (12, 2, 1),
        (13, 1, 1),
        (14, 0, 0),
    ];
    let rows = [(1, 1), (3, 2), (6, 3), (9, 4)];

    for (round, expected_rem, expected_wood) in expected_by_round {
        assert_eq!(remaining_rounds(round), expected_rem);
        assert_eq!(remaining_rounds_gain(&rows, expected_rem), expected_wood);

        let mut s = Scenario::new(3);
        s.set_round(round)
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Clay, 0)
            .set_good(0, Good::Food, 0)
            .give_hand_card(0, "A135");
        s.play_occupation("A135")
            .unwrap_or_else(|e| panic!("A135 should play in round {round}: {e}"));

        assert_eq!(
            s.good(0, Good::Wood),
            expected_wood,
            "round {round} (remaining {expected_rem}) wood should be {expected_wood} (non-stacking)"
        );
        assert_eq!(s.good(0, Good::Clay), 0, "clay unchanged");
        assert_eq!(s.player(0).card_points, 0);
    }

    // Serialized round-trip after round-8 play (6 remaining -> 3 wood).
    let mut s = Scenario::new(3);
    s.set_round(8)
        .set_good(0, Good::Wood, 0)
        .set_good(0, Good::Food, 0)
        .give_hand_card(0, "A135");
    s.play_occupation("A135").expect("A135 plays in round 8");
    let json = serde_json::to_string(&s.game).expect("serialize game");
    let restored: Game = serde_json::from_str(&json).expect("deserialize game");
    restored.validate().expect("restored game validates");
    assert_eq!(restored.state_hash(), s.game.state_hash());
    assert_eq!(restored.public.players[0].supply.wood, 3);
}

#[test]
fn a135_end_scoring_all_animal_thresholds() {
    // (sheep, boar, cattle, expected bonus): covers min 0, 1 (<2), 2 (incl.
    // A135-not-triggered 2/3/3), 3 (incl. A135-score 3/3/3), 4, and cap 5/6/4.
    let cases = [
        (0, 0, 0, 0),
        (1, 3, 3, 0),
        (2, 2, 2, 1),
        (2, 3, 3, 1),
        (3, 3, 3, 3),
        (3, 4, 4, 3),
        (4, 4, 4, 5),
        (5, 6, 4, 5),
    ];
    for (sheep, boar, cattle, expected_bonus) in cases {
        let mut base = Scenario::new(3);
        let mut with_card = Scenario::new(3);
        with_card.place_played_card(0, "A135");
        for sc in [&mut base, &mut with_card] {
            if sheep > 0 {
                sc.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Sheep), sheep);
            }
            if boar > 0 {
                sc.add_pasture(0, 1, vec![7, 8, 9], Some(Animal::Boar), boar);
            }
            if cattle > 0 {
                sc.add_pasture(0, 2, vec![12, 13, 14], Some(Animal::Cattle), cattle);
            }
        }
        let diff = with_card.score(0).total - base.score(0).total;
        assert_eq!(
            diff, expected_bonus,
            "A135 end-scoring for ({sheep}, {boar}, {cattle}) should be {expected_bonus}"
        );
    }
}

// ---------------------------------------------------------------------------
// A143 石切り (Stonecutter): -1 stone on improvements, stone rooms, and stone renovation.
// ---------------------------------------------------------------------------

#[test]
fn a143_stone_discount_improvements_rooms_renovation() {
    // Improvement (Joinery: 2 wood, 2 stone -> pays 1 stone)
    {
        let mut s = Scenario::new(3);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .place_played_card(0, "A143")
            .set_good(0, Good::Wood, 2)
            .set_good(0, Good::Stone, 2);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Stone), 1);
    }

    // Floor at 0 (Fireplace2 costs 0 stone -> stone remains 0)
    {
        let mut s = Scenario::new(3);
        s.reveal_round_card(RoundCard::MajorImprovement)
            .place_played_card(0, "A143")
            .set_good(0, Good::Clay, 2)
            .set_good(0, Good::Stone, 0);
        s.must_apply(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Stone), 0);
    }

    // Stone room construction (5 stone -> pays 4 stone)
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "A143")
            .set_house(0, House::Stone)
            .set_good(0, Good::Stone, 5)
            .set_good(0, Good::Reed, 2);
        s.must_apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Stone), 1);
    }

    // Stone renovation (3 clay rooms -> normally 3 stone, pays 2 stone)
    {
        let mut s = Scenario::new(3);
        s.reveal_round_card(RoundCard::HouseRedevelopment)
            .place_played_card(0, "A143")
            .set_house(0, House::Clay)
            .set_rooms(0, 3)
            .set_good(0, Good::Stone, 3)
            .set_good(0, Good::Reed, 1);
        s.must_apply(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        assert_eq!(s.player(0).house, House::Stone);
        assert_eq!(s.good(0, Good::Stone), 1);
    }
}

// ---------------------------------------------------------------------------
// A145 綱作り (Ropemaker): after each harvest -> +1 reed.
// ---------------------------------------------------------------------------

#[test]
fn a145_after_harvest_vs_non_harvest_round() {
    // Harvest round (round 4) -> +1 reed
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "A145")
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Reed), 1);
    }

    // Non-harvest round (round 1) -> 0 reed
    {
        let mut s = Scenario::new(2);
        s.set_round(1)
            .place_played_card(0, "A145")
            .set_good(0, Good::Reed, 0);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        assert_eq!(s.good(0, Good::Reed), 0);
    }
}

// ---------------------------------------------------------------------------
// A155 奇術師 (Conjurer): 4p TravelingPlayers -> +1 wood, +1 grain.
// ---------------------------------------------------------------------------

#[test]
fn a155_traveling_players_vs_forest() {
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "A155")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Grain, 0);
        s.must_apply(Space::TravelingPlayers, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 1);
        assert_eq!(s.good(0, Good::Grain), 1);
    }

    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "A155")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Grain, 0);
        let accum = *s.game.public.accumulations.get(&Space::Forest).unwrap();
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum);
        assert_eq!(s.good(0, Good::Grain), 0);
    }
}

// ---------------------------------------------------------------------------
// A132 居酒屋の店主 (Publican): owner may give 1 grain before another player's
// unconditional Sow; the grain gift and bonus point resolve exactly once.
// ---------------------------------------------------------------------------

#[test]
fn a132_accept_gift_can_fund_the_sow_and_roundtrips_pending() {
    let mut s = Scenario::new(3);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .set_good(1, Good::Grain, 1)
        .set_field(0, 2, None)
        .place_played_card(1, "A132");

    let transition = s
        .apply_with_decisions(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        )
        .expect("the Publican choice should pause before Sow");
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(s.game.pending().expect("owner choice").player, 1);
    assert_eq!(
        s.good(0, Good::Grain),
        0,
        "Sow has not run before the choice"
    );
    assert!(matches!(
        s.player(0).farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));

    // Scenario setters create a test-only initial state outside the replay
    // log, so round-trip the serialized Game directly here (the public
    // save_json/load_json pair additionally verifies replay from setup).
    let save = serde_json::to_string(&s.game).expect("serialize pending Publican decision");
    s.game = serde_json::from_str::<Game>(&save).expect("restore pending Publican continuation");
    let transition = s
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true}),
        })
        .expect("resolve the owner's gift");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(1, Good::Grain), 0);
    assert_eq!(s.good(0, Good::Grain), 0, "the gifted grain was sown");
    assert_eq!(s.player(1).bonus_points, 1);
    assert_eq!(s.player(1).card_points, 0);
    assert!(matches!(
        s.player(0).farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));
}

#[test]
fn a132_declined_gift_leaves_resources_and_points_unchanged_but_sow_resolves() {
    let mut s = Scenario::new(3);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .set_good(0, Good::Vegetable, 1)
        .set_good(1, Good::Grain, 1)
        .set_field(0, 2, None)
        .place_played_card(1, "A132");

    let transition = s
        .apply_with_decisions(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Vegetable,
                }],
                bake: 0,
            },
        )
        .expect("the Publican choice should pause before Sow");
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(s.game.pending().expect("owner choice").player, 1);
    let transition = s
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("decline and continue Sow");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(1, Good::Grain), 1);
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.player(1).bonus_points, 0);
    assert!(matches!(
        s.player(0).farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            ..
        }
    ));
}

#[test]
fn a132_decline_cancels_a_sow_that_needs_the_gift_so_the_actor_can_reselect() {
    let mut s = Scenario::new(3);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .set_good(1, Good::Grain, 1)
        .set_field(0, 2, None)
        .place_played_card(1, "A132");

    let transition = s
        .apply_with_decisions(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        )
        .expect("the Publican choice can supply the actor's missing grain");
    assert!(matches!(transition, Transition::Paused(_)));
    let transition = s
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining leaves the invalid Sow uncommitted for reselection");
    assert!(matches!(transition, Transition::Completed));
    assert!(s.game.pending().is_none());
    assert_eq!(s.game.public.active_player, 0);
    assert_eq!(s.game.public.workers_placed[0], 0);
    assert!(!s.game.public.used.contains(&Space::GrainUtilization));
    assert_eq!(s.good(1, Good::Grain), 1);
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.player(1).bonus_points, 0);
    assert!(matches!(
        s.player(0).farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));

    let transition = s
        .apply_with_decisions(Space::DayLaborer, Detail::None)
        .expect("the active player can submit a different action");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.game.public.workers_placed[0], 1);
}

// ---------------------------------------------------------------------------
// A154 主計官 (Paymaster): food accumulations only, never Sow.
// ---------------------------------------------------------------------------

#[test]
fn a154_food_accumulation_spaces_offer_grain_for_one_bonus_point() {
    for space in [Space::Fishing, Space::MeetingPlace, Space::TravelingPlayers] {
        let mut s = Scenario::new(4);
        s.place_played_card(1, "A154").set_good(1, Good::Grain, 1);
        s.game.public.accumulations.insert(space, 3);
        let food_before = s.good(0, Good::Food);

        let transition = s
            .apply_with_decisions(space, Detail::None)
            .expect("another player's food accumulation should prompt Paymaster");
        assert!(matches!(transition, Transition::Paused(_)), "{space:?}");
        assert_eq!(s.game.pending().expect("owner choice").player, 1);
        assert_eq!(
            s.good(0, Good::Food),
            food_before + 3,
            "the food accumulation resolves before the choice"
        );
        assert!(
            !s.game.public.accumulations.contains_key(&space),
            "the chosen food accumulation has been emptied"
        );

        let transition = s
            .resolve_pending(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true}),
            })
            .expect("accept the Paymaster exchange");
        assert!(matches!(transition, Transition::Completed), "{space:?}");
        assert_eq!(s.good(1, Good::Grain), 0, "{space:?}");
        assert_eq!(s.good(0, Good::Grain), 1, "{space:?}");
        assert_eq!(s.player(1).bonus_points, 1, "{space:?}");
        assert_eq!(s.good(0, Good::Food), food_before + 3, "{space:?}");
    }
}

#[test]
fn a154_declined_gift_still_resolves_food_accumulation_without_transfer() {
    let mut s = Scenario::new(4);
    s.place_played_card(1, "A154").set_good(1, Good::Grain, 1);
    s.game.public.accumulations.insert(Space::Fishing, 2);
    let food_before = s.good(0, Good::Food);
    let transition = s
        .apply_with_decisions(Space::Fishing, Detail::None)
        .expect("another player's food accumulation should prompt Paymaster");
    assert!(matches!(transition, Transition::Paused(_)));
    let transition = s
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("decline the Paymaster exchange");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(1, Good::Grain), 1);
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.player(1).bonus_points, 0);
    assert_eq!(s.good(0, Good::Food), food_before + 2);
}

#[test]
fn a154_does_not_trigger_on_another_players_sow() {
    let mut s = Scenario::new(4);
    s.reveal_round_card(RoundCard::GrainUtilization)
        .set_good(0, Good::Grain, 1)
        .set_good(1, Good::Grain, 1)
        .set_field(0, 2, None)
        .place_played_card(1, "A154");

    let transition = s
        .apply_with_decisions(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        )
        .expect("Sow is not a Paymaster food-accumulation trigger");
    assert!(matches!(transition, Transition::Completed));
    assert!(s.game.pending().is_none());
    assert_eq!(s.good(1, Good::Grain), 1);
    assert_eq!(s.player(1).bonus_points, 0);
    assert_eq!(s.good(0, Good::Grain), 0);
}
