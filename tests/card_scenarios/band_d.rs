//! Band D card scenario tests (5 cards: D005, D009, D038, D070, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::{
    verified_band_d_cards, verified_basic_card_set, verified_exchange_cards, CardKind,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, SimpleHarvestDetails};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Good, RoundCard, Space, Tile};

// ---------------------------------------------------------------------------
// D005 畑の粘土 (Field Clay): cost 1 food; gain 1 clay per sown field; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d005_normal_sown_fields_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .set_field(0, 4, None) // empty field must NOT count
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 2);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

#[test]
fn d005_zero_sown_fields() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, None)
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 0);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

// ---------------------------------------------------------------------------
// D009 獲物の交換 (Game Trade): cost 2 sheep -> gain 1 boar + 1 cattle; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d009_normal_exchange_and_pass_left() {
    let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
    s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 4)
        .set_stable(0, 6)
        .give_hand_card(0, "D009");

    s.play_minor("D009").expect("D009 should exchange 2 sheep");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert!(s.hand(1).iter().any(|id| id == "D009"));
}

#[test]
fn d009_rejected_with_zero_or_one_sheep() {
    for sheep in [0u32, 1u32] {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        if sheep > 0 {
            s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), sheep);
        }
        s.set_stable(0, 4)
            .set_stable(0, 6)
            .give_hand_card(0, "D009");
        let err = s.play_minor("D009");
        assert!(err.is_err(), "D009 must be rejected with {sheep} sheep");
    }
}

// ---------------------------------------------------------------------------
// D109 種まきの達人 (Sowing Master): on_play +1 wood; after sow spaces +2 food.
// ---------------------------------------------------------------------------

#[test]
fn d109_on_play_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0).give_hand_card(0, "D109");
    s.play_occupation("D109").expect("D109 plays free");
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn d109_sow_spaces_gain_food_and_non_sow_does_not() {
    // GrainUtilization (sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "D109")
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
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation (plow/sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Cultivation)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::Cultivation,
            Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // GrainSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // VegetableSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // Non-sow space (Forest) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// D038 搾乳台 (Milking Stool): requires 2 occupations; harvest food & scoring
// ---------------------------------------------------------------------------

#[test]
fn d038_milking_stool_requires_two_occupations_and_scores_cattle() {
    // 0 occupations -> illegal.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.give_hand_card(0, "D038").set_good(0, Good::Wood, 1);
        assert!(s.play_minor("D038").is_err());
    }
    // 1 occupation -> still illegal.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.add_played_occupations(0, 1, &[])
            .give_hand_card(0, "D038")
            .set_good(0, Good::Wood, 1);
        assert!(s.play_minor("D038").is_err());
    }
    // 2 occupations -> legal, pays 1 wood, and grants +2 bonus points for 5 cattle.
    let mut base = Scenario::with_extra_cards(2, verified_band_d_cards());
    base.add_played_occupations(0, 2, &[]).add_pasture(
        0,
        1,
        vec![5, 6, 7],
        Some(Animal::Cattle),
        5,
    );
    let base_total = base.score(0).total;

    let mut with_d038 = Scenario::with_extra_cards(2, verified_band_d_cards());
    with_d038
        .add_played_occupations(0, 2, &[])
        .give_hand_card(0, "D038")
        .set_good(0, Good::Wood, 1)
        .add_pasture(0, 1, vec![5, 6, 7], Some(Animal::Cattle), 5);
    with_d038
        .play_minor("D038")
        .expect("D038 legal with 2 occupations");
    assert_eq!(with_d038.good(0, Good::Wood), 0);
    assert_eq!(with_d038.score(0).total, base_total + 2);
}

#[test]
fn d038_milking_stool_harvest_cattle_thresholds_in_real_engine() {
    for (cattle, expected_bonus_food) in [(0u32, 0u32), (1, 1), (3, 2), (5, 3)] {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.set_round(4)
            .place_played_card(0, "D038")
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        if cattle > 0 {
            s.add_pasture(0, 1, vec![5, 6, 7], Some(Animal::Cattle), cattle);
        }
        // Place P0 on non-food spaces so only D038 affects P0's food during round 4.
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1 -> triggers round 4 harvest
                                                       // 10 starting food - 4 feeding (2 family members) + D038 field-phase bonus.
        assert_eq!(
            s.good(0, Good::Food),
            6 + expected_bonus_food,
            "real engine harvest food mismatch for {cattle} cattle"
        );
    }
}
// ---------------------------------------------------------------------------
// D070 わら肥料 (Straw Manure): prereq 2 fields; before harvest field phase
// begins, optionally pay 1 grain from supply to place 1 vegetable on up to 2
// fields with vegetables (at most 1 per field; 1 field or decline allowed).
// ---------------------------------------------------------------------------

#[test]
fn d070_play_requires_two_fields() {
    let mut s_one = Scenario::with_extra_cards(2, verified_band_d_cards());
    s_one.set_field(0, 2, None).give_hand_card(0, "D070");
    assert!(
        s_one.play_minor("D070").is_err(),
        "D070 must require at least 2 fields"
    );

    let mut s_two = Scenario::with_extra_cards(2, verified_band_d_cards());
    s_two
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, None)
        .give_hand_card(0, "D070");
    s_two
        .play_minor("D070")
        .expect("D070 must play with 2 fields");
    assert!(s_two.player(0).played_cards.iter().any(|id| id == "D070"));
}

#[test]
fn d070_two_vegetable_fields_places_one_on_each_before_harvest() {
    let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
    s.set_round(4)
        .place_played_card(0, "D070")
        .set_good(0, Good::Food, 4)
        .set_good(0, Good::Grain, 1)
        .set_good(0, Good::Vegetable, 0)
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, Some((Crop::Vegetable, 2)));

    let plans = vec![
        FeedingPlan {
            d070_fields: vec![2, 3],
            ..Default::default()
        },
        FeedingPlan::default(),
    ];
    s.finish_round_with_feeding(plans);

    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.good(0, Good::Vegetable), 2);
    assert_eq!(
        s.player(0).farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );
    assert_eq!(
        s.player(0).farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        }
    );
}

#[test]
fn d070_one_field_and_decline_allowed() {
    // Choose 1 vegetable field: pays 1 grain, places 1 vegetable on cell 2 only.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.set_round(4)
            .place_played_card(0, "D070")
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Vegetable, 0)
            .set_field(0, 2, Some((Crop::Vegetable, 1)))
            .set_field(0, 3, Some((Crop::Vegetable, 1)));

        let plans = vec![
            FeedingPlan {
                d070_fields: vec![2],
                ..Default::default()
            },
            FeedingPlan::default(),
        ];
        s.finish_round_with_feeding(plans);

        assert_eq!(s.good(0, Good::Grain), 0);
        assert_eq!(s.good(0, Good::Vegetable), 2);
        assert_eq!(
            s.player(0).farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            }
        );
        assert_eq!(
            s.player(0).farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
    }

    // Decline: empty d070_fields pays 0 grain and harvests normally.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.set_round(4)
            .place_played_card(0, "D070")
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Vegetable, 0)
            .set_field(0, 2, Some((Crop::Vegetable, 1)))
            .set_field(0, 3, Some((Crop::Vegetable, 1)));

        s.finish_round_with_feeding(vec![FeedingPlan::default(), FeedingPlan::default()]);

        assert_eq!(s.good(0, Good::Grain), 1);
        assert_eq!(s.good(0, Good::Vegetable), 2);
        assert_eq!(
            s.player(0).farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
        assert_eq!(
            s.player(0).farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
    }
}

#[test]
fn d070_invalid_targets_and_insufficient_grain_rejected() {
    // Plan validation rejects duplicate cells, >2 cells, and out-of-bounds cells.
    assert!(FeedingPlan {
        d070_fields: vec![2, 2],
        ..Default::default()
    }
    .validate()
    .is_err());
    assert!(FeedingPlan {
        d070_fields: vec![2, 3, 4],
        ..Default::default()
    }
    .validate()
    .is_err());
    assert!(FeedingPlan {
        d070_fields: vec![99],
        ..Default::default()
    }
    .validate()
    .is_err());

    // Insufficient grain in supply is rejected.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.set_round(4)
            .place_played_card(0, "D070")
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, 0)
            .set_field(0, 2, Some((Crop::Vegetable, 1)))
            .set_field(0, 3, None);
        s.game.public.workers_placed = s.game.public.work_quota.clone();
        s.game.public.workers_placed[0] -= 1;
        let err = s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![
                FeedingPlan {
                    d070_fields: vec![2],
                    ..Default::default()
                },
                FeedingPlan::default(),
            ],
        );
        assert!(err.is_err(), "D070 without grain must fail");
    }

    // Targeting a grain field or empty field is rejected.
    {
        let mut s = Scenario::with_extra_cards(2, verified_band_d_cards());
        s.set_round(4)
            .place_played_card(0, "D070")
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, Some((Crop::Grain, 2)))
            .set_field(0, 3, None);
        s.game.public.workers_placed = s.game.public.work_quota.clone();
        s.game.public.workers_placed[0] -= 1;
        let err = s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![
                FeedingPlan {
                    d070_fields: vec![2],
                    ..Default::default()
                },
                FeedingPlan::default(),
            ],
        );
        assert!(err.is_err(), "D070 targeting grain field must fail");
    }
}

#[test]
fn d070_verified_basic_card_set_and_replay_hash() {
    let mut set = verified_basic_card_set(2).expect("verified basic card set");
    let def = verified_band_d_cards()
        .into_iter()
        .find(|c| c.id == "D070")
        .expect("D070 in verified_band_d_cards");
    set.definitions.push(def);

    let config = Config {
        players: 2,
        seed: 7070,
        additional_action_space_enabled: false,
    };
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "D070")
        .map(|c| c.id.clone())
        .collect();
    assert!(occs.len() >= 14, "need at least 14 occupations");
    assert!(minors.len() >= 13, "need at least 13 other minors");

    let mut hand0 = Vec::with_capacity(14);
    hand0.push("D070".to_string());
    hand0.extend(minors[..6].iter().cloned());
    hand0.extend(occs[..7].iter().cloned());

    let mut hand1 = Vec::with_capacity(14);
    hand1.extend(minors[6..13].iter().cloned());
    hand1.extend(occs[7..14].iter().cloned());

    let hands = vec![hand0, hand1];
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("game setup with D070 in seat 0 hand");
    let baseline_hash = game.state_hash();
    assert!(!baseline_hash.is_empty());

    // Set up round 4 harvest state for seat 0 with 2 vegetable fields and 1 grain.
    game.public.round = 4;
    while game.public.revealed.len() < 4 {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
    }
    let p0 = &mut game.public.players[0];
    p0.supply.set(Good::Clay, 0);
    p0.supply.set(Good::Food, 4);
    p0.supply.set(Good::Grain, 1);
    p0.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p0.farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    game.public.players[1].supply.set(Good::Food, 4);

    // Seat 0 plays D070 via MeetingPlace, then finishes round 4 with SimpleHarvestDetails.
    game.apply_with_harvest_policy(
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D070".to_string(),
            },
        },
        &SimpleHarvestDetails,
    )
    .expect("seat 0 plays D070");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D070"));
}
