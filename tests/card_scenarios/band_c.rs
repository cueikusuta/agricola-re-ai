//! Band C card scenario tests (11 cards: C004, C006, C013, C066, C067,
//! C076, C083, C106, C111, C141, C147).
//!
//! NOTE: C005 改修 has NO test here — its definition on current main
//! regressed in the 2026-12-07 #548 merge (minor improvements are now counted
//! as improvements and the printed pass-left step is gone; see the PR notes).

use super::harness::Scenario;
use agricola_re_ai::cards::CardKind;
use agricola_re_ai::engine::AnimalPlan;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Good, House, RoundCard, Space};

/// A free occupation with no effects from the pool, used as a neutral
/// Lessons placement so control scenarios consume the same fallback spaces
/// as the card-under-test scenario.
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
// C004 筆記板 (Writing Boards): cost 1 food; gain 1 wood per occupation; pass left.
// ---------------------------------------------------------------------------

#[test]
fn c004_gain_per_occupation() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .add_played_occupations(0, 3, &[])
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play");
    assert_eq!(s.good(0, Good::Wood), 3);
    assert_eq!(s.good(0, Good::Food), 0);
    // NOTE: the printed post-play pass-left step is NOT wired on current
    // main (definition lost its PostPlayPassLeft effect in the 2026-12-07
    // merge regression), so this test pins the wired gain only.
}

#[test]
fn c004_zero_occupations() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play with 0 occs");
    assert_eq!(s.good(0, Good::Wood), 0);
}

// NOTE: C005 改修 (Remodeling) has NO scenario test in this PR: its
// definition on current main regressed in the 2026-12-07 #548 merge — the
// improvement term now counts ALL played minor improvements instead of major
// improvements only, and the printed pass-left step is gone (both fixed by
// open PR #669's scope). Moved to that owner instead of pinning regressed
// behaviour.

// ---------------------------------------------------------------------------
// C013 木製スライドハンマー (Wood Slide Hammer): cost 1 wood; on first
// renovation with 5+ wooden rooms, renovate directly to stone for 2 less stone.
// ---------------------------------------------------------------------------

#[test]
fn c013_cost_and_direct_wood_to_stone_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .set_good(0, Good::Wood, 1)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 3) // 5 rooms - 2 discount = 3 stone
        .set_house(0, House::Wood)
        .set_rooms(0, 5)
        .give_hand_card(0, "C013");

    s.play_minor("C013").expect("C013 costs 1 wood");
    assert_eq!(s.good(0, Good::Wood), 0);

    // P1 takes a benign space so turn returns to P0
    s.must_apply(Space::DayLaborer, Detail::None);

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
    assert_eq!(s.good(0, Good::Reed), 0);
}

#[test]
fn c013_fewer_than_five_rooms_no_direct_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Wood)
        .set_rooms(0, 4)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Clay, 4)
        .set_good(0, Good::Stone, 2);

    // With 4 wooden rooms, normal renovation goes Wood -> Clay (not Stone).
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 2);
}

#[test]
fn c013_second_renovation_from_clay_no_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Clay)
        .set_rooms(0, 5)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 4); // Full 5 stone needed; 4 is insufficient

    let err = s.apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert!(
        err.is_err(),
        "clay->stone second renovation gets no C013 discount"
    );
}

// ---------------------------------------------------------------------------
// C066 永遠のライ麦畑 (Eternal Rye Cultivation): prereq 1 grain field;
// after harvest: 2 grain -> +1 food; 3+ grain -> +1 grain (or optional +1 food).
// ---------------------------------------------------------------------------

#[test]
fn c066_prereq_rejected_without_grain_field() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "C066");
    let err = s.play_minor("C066");
    assert!(err.is_err(), "C066 requires at least 1 grain field");
}

#[test]
fn c066_after_harvest_one_two_three_and_decline_grain() {
    // 1 grain -> no bonus
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        // Set workers already placed so finish_round runs harvest immediately via DayLaborer/Fishing
        let food_before = s.good(0, Good::Food);
        s.finish_round();
        // P0 eats 4 food (2 family); check no grain gained
        assert_eq!(s.good(0, Good::Grain), 1);
        assert!(s.good(0, Good::Food) >= food_before - 4);
    }

    // 2 grain -> +1 food (use non-food fallback check by placing P0 on ClayPit/ReedBank)
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 2)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1 -> harvest!
                                                       // P0 started with 4 food, fed 4 food, gained +1 food from C066 -> 1 food
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 2);
    }

    // 3 grain -> default +1 grain instead of food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
        assert_eq!(s.good(0, Good::Grain), 4);
    }

    // 3 grain -> optional decline grain (`c066_take_food_instead: true`) -> +1 food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        let p0_plan = FeedingPlan {
            c066_take_food_instead: true,
            ..Default::default()
        };
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![p0_plan, FeedingPlan::default()],
        )
        .expect("harvest with C066 take food instead");
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 3);
    }

    // Playable when grain field exists
    {
        let mut s = Scenario::new(2);
        s.set_field(0, 2, Some((Crop::Grain, 2)))
            .give_hand_card(0, "C066");
        s.play_minor("C066").expect("C066 plays with 1 grain field");
    }
}

// ---------------------------------------------------------------------------
// C076 木材荷車 (Wood Cart): cost 3 wood, prereq 3 occs; Forest/Copse/Grove -> +2 wood.
// ---------------------------------------------------------------------------

#[test]
fn c076_prereq_rejected_below_three_occupations() {
    let mut s = Scenario::new(4);
    s.set_good(0, Good::Wood, 3)
        .add_played_occupations(0, 2, &[])
        .give_hand_card(0, "C076");
    let err = s.play_minor("C076");
    assert!(err.is_err(), "C076 requires 3 occupations");
}

#[test]
fn c076_forest_copse_grove_and_non_matching_space() {
    // Forest (+3 base + 2 C076 = +5)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Forest).unwrap();
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Copse (4p: +1 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Copse).unwrap();
        s.must_apply(Space::Copse, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Grove (4p: +2 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Grove).unwrap();
        s.must_apply(Space::Grove, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // ClayPit (non-matching -> 0 extra wood)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

// ---------------------------------------------------------------------------
// C006 石取り作業 (Stone Taking): cost 1 food, prereq 1 occupation; on play
// place 1 stone on EVERY empty field (each counts as cultivated), and the
// next field phase harvests the stones into the supply (1 stone per field).
// ---------------------------------------------------------------------------

#[test]
fn c006_stone_on_empty_fields_and_harvest() {
    // On play: both empty fields receive 1 stone each.
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 2)
        .set_good(0, Good::Stone, 0)
        .set_field(0, 2, None)
        .set_field(0, 3, None)
        .set_field(0, 4, Some((Crop::Grain, 1))) // occupied field is untouched
        .add_played_occupations(0, 1, &[])
        .give_hand_card(0, "C006");
    s.play_minor("C006")
        .expect("C006 should play for 1 food with 1 occupation");
    assert_eq!(s.good(0, Good::Food), 1, "the 1-food cost is paid");
    assert_eq!(s.player(0).farm[2].field_stones, 1);
    assert_eq!(s.player(0).farm[3].field_stones, 1);
    assert_eq!(
        s.player(0).farm[4].field_stones,
        0,
        "non-empty fields get nothing"
    );
    // Printed pass-left: the card moves to the left neighbour's hand.
    assert!(
        s.hand(1).iter().any(|id| id == "C006"),
        "C006 passes to the left neighbour after play"
    );

    // Reach the round-4 harvest: the stones are harvested into the supply.
    // Control run (same setup, without C006) isolates the stone harvest.
    let mut control = Scenario::new(2);
    control
        .set_good(0, Good::Food, 1)
        .set_good(0, Good::Stone, 0)
        .set_field(0, 2, None)
        .set_field(0, 3, None)
        .set_field(0, 4, Some((Crop::Grain, 1)));
    while s.game.public.round < 5 && !s.game.public.finished {
        s.finish_round();
    }
    while control.game.public.round < 5 && !control.game.public.finished {
        control.finish_round();
    }
    assert_eq!(s.game.public.round, control.game.public.round);
    let stone_delta = s.good(0, Good::Stone) as i64 - control.good(0, Good::Stone) as i64;
    assert_eq!(stone_delta, 2, "C006 harvests 1 stone per prepared field");
}

// ---------------------------------------------------------------------------
// C067 ミネラルフィーダー (Mineral Feeder): cost 1 reed, 1 point; at the
// start of each round that does NOT end with a harvest, if the owner keeps
// at least 1 sheep in a pasture, gain 1 grain.
// ---------------------------------------------------------------------------

#[test]
fn c067_round_start_grain_with_sheep_on_non_harvest_rounds() {
    // Non-harvest round 1 -> 2 with 1 sheep: +1 grain at the round-2 start.
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Reed, 1)
            .set_good(0, Good::Grain, 0)
            .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 1)
            .give_hand_card(0, "C067");
        s.play_minor("C067").expect("C067 should play for 1 reed");
        s.finish_round();
        assert_eq!(s.game.public.round, 2);
        assert_eq!(
            s.good(0, Good::Grain),
            1,
            "round 2 has no harvest -> +1 grain"
        );
    }

    // No sheep -> no grain (dispatch-level to keep fallback gains out).
    {
        use agricola_re_ai::card_events::dispatch_start_round;
        use agricola_re_ai::cards::{card_set_full_catalog, CardState};
        use agricola_re_ai::model::Player;

        let set = card_set_full_catalog();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("C067".into());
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
            players[0].supply.grain, 0,
            "without a sheep C067 grants nothing"
        );
    }
}

// ---------------------------------------------------------------------------
// C083 若牛 (Early Cattle): minor improvement, -3 printed points, on play
// gain 2 cattle (auto-placed into capacity).
// ---------------------------------------------------------------------------

#[test]
fn c083_on_play_two_cattle_and_negative_points() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 0)
        .add_pasture(0, 0, vec![2, 3, 4], None, 0)
        .give_hand_card(0, "C083");
    s.play_minor("C083").expect("C083 has no cost");
    assert_eq!(
        s.player(0).animal_count(Animal::Cattle),
        2,
        "2 cattle gained"
    );
    assert_eq!(
        s.player(0).card_points,
        -3,
        "printed -3 points apply on play"
    );
}

// ---------------------------------------------------------------------------
// C106 じゃがいも収穫者 (Potato Harvester): occupation, free; on play +3 food,
// and each harvest field phase pays 1 extra food per vegetable harvested.
// ---------------------------------------------------------------------------

#[test]
fn c106_on_play_food_and_harvest_vegetable_bonus() {
    // On play -> +3 food.
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 0).give_hand_card(0, "C106");
        s.play_occupation("C106").expect("C106 plays for free");
        assert_eq!(s.good(0, Good::Food), 3);
    }

    // Harvest with 2 vegetable fields: the control-minus delta isolates the
    // C106 contributions (3 on-play food + 2 field-phase food = 5). The
    // control plays a neutral filler occupation at Lessons so both scenarios
    // consume the same fallback spaces.
    let mut with = Scenario::new(2);
    with.set_good(0, Good::Food, 0)
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .give_hand_card(0, "C106");
    with.play_occupation("C106").expect("C106 plays");
    let mut base = Scenario::new(2);
    let filler = filler_occupation_id(&base);
    base.set_good(0, Good::Food, 0)
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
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
    assert_eq!(
        delta, 5,
        "3 on-play food + 1 food per harvested vegetable field"
    );
}

// ---------------------------------------------------------------------------
// C111 小動物飼育員 (Small Animal Breeder): occupation, free; at each round
// start, if the owner's food stock is at least the current round number,
// gain 1 food.
// ---------------------------------------------------------------------------

#[test]
fn c111_round_start_food_threshold_tracks_the_round() {
    // Round 1 -> 2: food 5 >= 2 -> +1 food. The control plays a neutral
    // filler occupation at Lessons so the fallback gains cancel out.
    {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Food, 5).give_hand_card(0, "C111");
        s.play_occupation("C111").expect("C111 plays for free");
        let mut base = Scenario::new(2);
        let filler = filler_occupation_id(&base);
        base.set_good(0, Good::Food, 5).give_hand_card(0, &filler);
        base.play_occupation(&filler).expect("filler plays");
        s.finish_round();
        base.finish_round();
        assert_eq!(s.game.public.round, base.game.public.round);
        let delta = s.good(0, Good::Food) as i64 - base.good(0, Good::Food) as i64;
        assert_eq!(delta, 1, "round 2: 5 >= 2 -> +1 food");
    }

    // Below the round number -> nothing (dispatch-level).
    {
        use agricola_re_ai::card_events::dispatch_start_round;
        use agricola_re_ai::cards::{card_set_full_catalog, CardState};
        use agricola_re_ai::model::Player;

        let set = card_set_full_catalog();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("C111".into());
        players[0].supply.food = 1; // round 2 requires 2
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
        assert_eq!(players[0].supply.food, 1, "1 food < round 2 -> no gain");
    }
}

// ---------------------------------------------------------------------------
// C141 羊の世話人 (Sheep Keeper): occupation, free; whenever ANY player uses
// the Sheep Market, the owner gains 1 grain.
// ---------------------------------------------------------------------------

fn sheep_market_plan() -> AnimalPlan {
    agricola_re_ai::engine::AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![(0, 1)],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
    }
}

#[test]
fn c141_sheep_market_any_player_grains_the_owner() {
    // Another player uses the Sheep Market: the owner gains 1 grain.
    {
        let mut s = Scenario::new(3);
        s.add_pasture(1, 0, vec![6, 7], None, 0)
            .set_good(0, Good::Grain, 0)
            .set_good(1, Good::Grain, 0)
            .reveal_round_card(RoundCard::SheepMarket)
            .give_hand_card(0, "C141");
        s.game
            .public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        s.play_occupation("C141").expect("C141 plays for free"); // P0 Lessons
        s.must_apply(Space::SheepMarket, Detail::Animals(sheep_market_plan())); // P1
        assert_eq!(s.good(0, Good::Grain), 1, "owner gains 1 grain");
        assert_eq!(s.good(1, Good::Grain), 0, "the using player gains none");
    }

    // The owner's own use counts too (C141 is 3+ players only).
    {
        let mut s = Scenario::new(3);
        s.add_pasture(0, 0, vec![2, 3], None, 0)
            .set_good(0, Good::Grain, 0)
            .reveal_round_card(RoundCard::SheepMarket)
            .give_hand_card(0, "C141");
        s.game
            .public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        s.play_occupation("C141").expect("C141 plays for free"); // P0 Lessons
        s.must_apply(Space::DayLaborer, Detail::None); // P1
        s.must_apply(Space::Fishing, Detail::None); // P2
        s.must_apply(Space::SheepMarket, Detail::Animals(sheep_market_plan())); // P0 (2nd)
        assert_eq!(s.good(0, Good::Grain), 1, "the owner's own use fires C141");
    }
}

// ---------------------------------------------------------------------------
// C147 牛の飼育士 (Cowherd): occupation, free; each time the OWNER uses the
// Cattle Market, gain 1 additional cattle (the market's standing cattle still
// come from the space itself).
// ---------------------------------------------------------------------------

fn sheep_market_plan_for_cattle() -> AnimalPlan {
    AnimalPlan {
        animal: Animal::Cattle,
        to_pastures: vec![(0, 1)],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
    }
}

#[test]
fn c147_owner_cattle_market_extra_cattle() {
    // Owner uses the Cattle Market: market cattle + 1 extra. The C147 grant
    // always pauses on a ChooseAnimalPlacement decision, which the one-shot
    // `Game::apply` cannot represent, so the owner-use case is driven through
    // the public after-worker dispatcher plus `resolve_pending_and_resume`.
    {
        use agricola_re_ai::card_events::dispatch_after_worker;
        use agricola_re_ai::pending::{PendingResolution, Transition};

        let mut s = Scenario::new(2);
        s.add_pasture(0, 0, vec![2, 3, 7, 8], None, 0)
            .reveal_round_card(RoundCard::CattleMarket)
            .give_hand_card(0, "C147");
        s.game
            .public
            .animal_accumulations
            .insert(Space::CattleMarket, 1);
        s.play_occupation("C147").expect("C147 plays for free"); // P0 Lessons

        // Take the market's standing cattle into the owner's pasture (the
        // engine's execute_work part of the Cattle Market use).
        s.game
            .public
            .animal_accumulations
            .remove(&Space::CattleMarket);
        agricola_re_ai::engine::place_animals(
            &mut s.game.public.players[0],
            &sheep_market_plan_for_cattle(),
            1,
        )
        .expect("market cattle placement");
        assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);

        // The after-worker phase of the same placement: C147 pauses for the
        // bonus cattle's placement choice.
        let mut market = s.game.public.improvement_market.clone();
        let mut delayed_well = s.game.public.well_food_schedule.clone();
        let used = s.game.public.used.clone();
        let accumulations = s.game.public.accumulations.clone();
        let animal_accumulations = s.game.public.animal_accumulations.clone();
        let mut budget = 100u32;
        let mut card_uses = s.game.public.card_uses.clone();
        let mut card_uses_game = s.game.public.card_uses_game.clone();
        let limits = s.game.card_use_limits.clone();
        let mut pending = None;
        let transition = dispatch_after_worker(
            &s.game.card_set,
            0,
            Space::CattleMarket,
            &mut s.game.cards,
            &mut s.game.public.players,
            &mut market,
            &mut delayed_well,
            s.game.public.round,
            s.game.public.start_player,
            &used,
            &accumulations,
            &animal_accumulations,
            &mut budget,
            &mut card_uses,
            &mut card_uses_game,
            &limits,
            &mut pending,
            false,
        )
        .expect("after-worker dispatch");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "C147 must pause for the bonus placement, got {transition:?}"
        );
        let pending = pending.expect("pause carries the decision");
        s.game.pending = Some(pending);
        let hash = s.game.state_hash();
        if let Some(p) = s.game.pending.as_mut() {
            p.state_hash_before = hash;
        }
        s.game
            .resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
                plan: sheep_market_plan_for_cattle(),
            })
            .expect("place the bonus cattle");
        assert_eq!(
            s.player(0).animal_count(Animal::Cattle),
            2,
            "1 market cattle + 1 C147 bonus"
        );
    }

    // Another player's use grants the extra cattle to nobody.
    {
        let mut s = Scenario::new(3);
        s.add_pasture(1, 0, vec![6, 7], None, 0)
            .add_pasture(2, 0, vec![11, 12], None, 0)
            .reveal_round_card(RoundCard::CattleMarket)
            .give_hand_card(0, "C147");
        s.game
            .public
            .animal_accumulations
            .insert(Space::CattleMarket, 1);
        s.play_occupation("C147").expect("C147 plays for free"); // P0 Lessons
        s.must_apply(
            Space::CattleMarket,
            Detail::Animals(sheep_market_plan_for_cattle()),
        ); // P1
        assert_eq!(
            s.player(0).animal_count(Animal::Cattle),
            0,
            "owner gains nothing"
        );
        assert_eq!(
            s.player(1).animal_count(Animal::Cattle),
            1,
            "only the market cattle"
        );
    }
}
