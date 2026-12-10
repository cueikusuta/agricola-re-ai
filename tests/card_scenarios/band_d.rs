//! Band D card scenario tests (5 cards: D005, D009, D061, D081, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::{verified_exchange_cards, CardKind};
use agricola_re_ai::engine::{Detail, PurchaseMode};
use agricola_re_ai::model::{Animal, Crop, Good, House, Improvement, RoundCard, Space};

/// A score-only occupation from the pool, used as a neutral Lessons placement
/// so control scenarios consume the same fallback spaces.
fn filler_occupation_id(s: &Scenario) -> String {
    s.game
        .card_set
        .definitions
        .iter()
        .find(|d| {
            d.kind == CardKind::Occupation
                && d.points == 0
                && d.effects
                    .iter()
                    .all(|e| matches!(e, agricola_re_ai::cards::CardEffect::EndGameBonus { .. }))
        })
        .map(|d| d.id.clone())
        .expect("a score-only occupation in the pool")
}

// ---------------------------------------------------------------------------
// D005 畑の粘土 (Field Clay): cost 1 food; gain 1 clay per sown field. NOTE:
// the printed post-play pass-left step is NOT wired on current main (the
// definition lost its PostPlayPassLeft effect in the 2026-12-07 merge
// regression), so only the wired gain is pinned here.
// ---------------------------------------------------------------------------

#[test]
fn d005_clay_per_sown_field() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .set_field(0, 4, None) // empty field must NOT count
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 2);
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
    // GrainSeeds -> +2 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // VegetableSeeds -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation -> +2 food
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
    // Non-sow space (Forest) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// D061 わらのたわら (Straw Stack): minor improvement, free; at the start of
// each harvest, if the owner cultivates at least 3 grain fields, gain 2 food.
// The control-minus delta isolates the D061 grant from the identical feeding.
// ---------------------------------------------------------------------------

#[test]
fn d061_harvest_start_food_with_three_grain_fields() {
    // 3 grain fields -> +2 food at the round-4 harvest start.
    let mut with = Scenario::new(2);
    with.set_good(0, Good::Food, 10)
        .set_field(0, 2, Some((Crop::Grain, 1)))
        .set_field(0, 3, Some((Crop::Grain, 1)))
        .set_field(0, 4, Some((Crop::Grain, 1)))
        .give_hand_card(0, "D061");
    with.play_minor("D061").expect("D061 has no cost");
    let mut base = Scenario::new(2);
    let filler = filler_occupation_id(&base);
    base.set_good(0, Good::Food, 10)
        .set_field(0, 2, Some((Crop::Grain, 1)))
        .set_field(0, 3, Some((Crop::Grain, 1)))
        .set_field(0, 4, Some((Crop::Grain, 1)))
        .give_hand_card(0, &filler);
    base.play_occupation(&filler).expect("filler plays");
    while base.game.public.round < 5 && !base.game.public.finished {
        base.finish_round();
    }
    while with.game.public.round < base.game.public.round && !with.game.public.finished {
        with.finish_round();
    }
    assert_eq!(with.game.public.round, base.game.public.round);
    let delta = with.good(0, Good::Food) as i64 - base.good(0, Good::Food) as i64;
    assert_eq!(delta, 2, "D061 pays 2 food at the harvest start");

    // Only 2 grain fields -> no grant.
    let mut with2 = Scenario::new(2);
    with2
        .set_good(0, Good::Food, 10)
        .set_field(0, 2, Some((Crop::Grain, 1)))
        .set_field(0, 3, Some((Crop::Grain, 1)))
        .give_hand_card(0, "D061");
    with2.play_minor("D061").expect("D061 has no cost");
    let mut base2 = Scenario::new(2);
    let filler2 = filler_occupation_id(&base2);
    base2
        .set_good(0, Good::Food, 10)
        .set_field(0, 2, Some((Crop::Grain, 1)))
        .set_field(0, 3, Some((Crop::Grain, 1)))
        .give_hand_card(0, &filler2);
    base2.play_occupation(&filler2).expect("filler plays");
    while base2.game.public.round < 5 && !base2.game.public.finished {
        base2.finish_round();
    }
    while with2.game.public.round < base2.game.public.round && !with2.game.public.finished {
        with2.finish_round();
    }
    let delta2 = with2.good(0, Good::Food) as i64 - base2.good(0, Good::Food) as i64;
    assert_eq!(delta2, 0, "2 grain fields are below the threshold");
}

// ---------------------------------------------------------------------------
// D081 屋根梯子 (Roof Ladder): cost 1 wood; every renovation pays 1 less reed
// (passive) and at the end of each renovation the owner gains 1 stone.
// ---------------------------------------------------------------------------

#[test]
fn d081_reed_discount_and_stone_after_renovation() {
    // Wood -> clay with 2 rooms: printed cost 1 reed + 2 clay; with D081 the
    // reed is waived and the renovation ends with +1 stone.
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .set_good(0, Good::Wood, 1)
        .set_good(0, Good::Clay, 2)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 0)
        .set_house(0, House::Wood)
        .set_rooms(0, 2)
        .give_hand_card(0, "D081");
    s.play_minor("D081").expect("D081 should play for 1 wood");
    assert_eq!(s.good(0, Good::Wood), 0);
    s.must_apply(Space::DayLaborer, Detail::None); // P1 filler placement
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(
        s.good(0, Good::Reed),
        1,
        "the printed 1 reed is waived by the passive discount"
    );
    assert_eq!(s.good(0, Good::Clay), 0, "2 clay for 2 rooms");
    assert_eq!(s.good(0, Good::Stone), 1, "+1 stone at the renovation tail");
}

// ---------------------------------------------------------------------------
// D127 稼ぎ頭 (Hardworking Man): 3+ players occupation. Personal action space
// only the owner can use. Usable only when every other player has strictly
// more rooms than the owner. Grants Day Laborer (+2 food, without triggering
// Space::DayLaborer combos), Build Room, and Major Improvement (major only).
// ---------------------------------------------------------------------------

#[test]
fn d127_condition_met_take_all_three() {
    let mut s = Scenario::new(3);
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 3)
        .set_good(0, Good::Food, 0)
        .set_good(0, Good::Wood, 5)
        .set_good(0, Good::Reed, 2)
        .set_good(0, Good::Clay, 2)
        .give_hand_card(0, "D127");
    s.play_occupation("D127").expect("D127 should play in a 3-player game");
    // P1 and P2 take filler actions so turn returns to P0.
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);

    assert!(
        s.game.legal_spaces().contains(&Space::HardworkingMan),
        "D127 personal space should be legal when all other players have strictly more rooms"
    );

    s.must_apply(
        Space::HardworkingMan,
        Detail::HardworkingMan {
            rooms: vec![1],
            improvement: Some(Improvement::Fireplace2),
            instant_bake: 0,
            mode: PurchaseMode::Auto,
        },
    );

    assert_eq!(s.good(0, Good::Food), 2, "Day Laborer sub-action grants +2 food");
    assert_eq!(s.player(0).rooms(), 3, "Build Room sub-action adds 1 room");
    assert_eq!(s.good(0, Good::Wood), 0, "5 wood spent for the wooden room");
    assert_eq!(s.good(0, Good::Reed), 0, "2 reed spent for the wooden room");
    assert!(
        s.player(0).improvements.contains(&Improvement::Fireplace2),
        "Major Improvement sub-action buys Fireplace2"
    );
    assert_eq!(s.good(0, Good::Clay), 0, "2 clay spent for Fireplace2");
}

#[test]
fn d127_condition_not_met_and_owner_exclusive() {
    let mut s = Scenario::new(3);
    // P0 has 2 rooms, P1 has 3 rooms, P2 has 2 rooms (equal -> not strictly more).
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 2)
        .give_hand_card(0, "D127");
    s.play_occupation("D127").expect("D127 should play in a 3-player game");
    // P1 and P2 take filler actions.
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);

    assert!(
        !s.game.legal_spaces().contains(&Space::HardworkingMan),
        "D127 must not be legal when any other player has equal or fewer rooms"
    );
    assert!(
        s.apply(Space::HardworkingMan, Detail::None).is_err(),
        "applying D127 when condition is not met must fail"
    );

    // Owner-exclusive check: even if P1 has fewer rooms than P0 and P2, P1
    // cannot use P0's D127 personal action space.
    s.must_apply(Space::GrainSeeds, Detail::None); // P0 finishes turn -> P1 active
    s.set_rooms(0, 3).set_rooms(1, 2).set_rooms(2, 3);
    assert!(
        !s.game.legal_spaces().contains(&Space::HardworkingMan),
        "non-owner P1 must not see D127 in legal_spaces"
    );
    assert!(
        s.apply(Space::HardworkingMan, Detail::None).is_err(),
        "non-owner P1 must not be able to use P0's D127 action space"
    );
}

#[test]
fn d127_no_day_laborer_combo_and_rejects_minor_improvement() {
    let mut s = Scenario::new(3);
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 3)
        .set_good(0, Good::Food, 5)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "D127")
        .give_hand_card(0, "D144") // D144 Water Worker: +1 reed after Space::DayLaborer
        .give_hand_card(0, "D061"); // D061 minor improvement (0 cost)
    // Round 1: P0 plays D127 (Lessons) and D144 (ExtraLessons); P1 & P2 take
    // non-start-player spaces so P0 remains start player in Round 2.
    s.play_occupation("D127").expect("D127 plays");
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "D144".to_owned(),
        },
    );
    s.must_apply(Space::ReedBank, Detail::None);
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.game.public.round, 2);
    assert_eq!(s.game.public.active_player, 0);

    // Round 2: P0 is active with D127 + D144 in play and fewer rooms than P1/P2.
    let food_before = s.good(0, Good::Food);
    let reed_before = s.good(0, Good::Reed);

    // Minor Improvement is NOT allowed on D127 (Major Improvement only).
    assert!(
        s.apply(
            Space::HardworkingMan,
            Detail::PlayMinor {
                card_id: "D061".to_owned(),
            },
        )
        .is_err(),
        "D127 must reject Minor Improvement plays"
    );

    // Using D127 grants +2 food without triggering D144's Day Laborer combo.
    s.must_apply(Space::HardworkingMan, Detail::None);
    assert_eq!(s.good(0, Good::Food), food_before + 2);
    assert_eq!(
        s.good(0, Good::Reed),
        reed_before,
        "D127 must not trigger Space::DayLaborer combos such as D144"
    );
}
