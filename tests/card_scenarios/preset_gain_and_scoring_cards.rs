//! Scenario tests for ten implemented cards that had no Rust scenario test.
//!
//! Covered cards (all `implementation_status: implemented` in
//! `data/bga-card-specs/`):
//!
//! - A067 穀物スコップ: using Grain Seeds also gains 1 grain.
//! - A116 木こり: using Forest / Copse / Grove also gains 1 wood.
//! - A119 薪集め: using Farmland / Grain Seeds / Grain Utilization /
//!   Cultivation also gains 1 wood.
//! - B077 粘土層の窪地: using Day Laborer also gains 3 clay (play needs at
//!   least 3 played occupations).
//! - A080 石ばさみ: using either quarry also gains 1 stone.
//! - A088 森の開拓者: each fence-building action has 3 fence segments free.
//! - A032 かいば桶: end-of-game bonus by total pasture area
//!   (6/7/8/10 squares -> 1/2/3/4 points).
//! - A098 厩建築士: 1 point per unfenced stable at game end.
//! - B098 有機農業者: 1 point per occupied pasture with at least 3 spare
//!   capacity at game end.
//! - B099 家庭教師: 1 point per own occupation played after this card.
//!
//! Each card is driven end to end through the real engine: the
//! after-worker cards go through `card_events::dispatch_after_worker` (the
//! same call the engine's post-work chain makes) and, where the action space
//! exists for two players, through `Game::apply` compared against a
//! card-less control game. The scoring cards are read through
//! `score_with_cards` (the `card_bonus` category). Boundary cases follow the
//! `data/bga-card-tests/<ID>.json` contracts (normal / not-triggered /
//! boundary / cap).

use super::harness::Scenario;
use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::can_play;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Animal, Crop, Good, RoundCard, Space};
use agricola_re_ai::pending::Transition;

/// Run the after-worker dispatch for `actor` on `space` against the
/// scenario's own game state, exactly as the engine does.
fn dispatch_after_worker_on(scenario: &mut Scenario, actor: usize, space: Space) -> Transition {
    let game = &mut scenario.game;
    // delayed_well is the private source of truth; well_food_schedule is its public mirror.
    // In tests we use a separate local for delayed_well and the public field for the mirror.
    let mut delayed_well = std::collections::BTreeMap::new();
    dispatch_after_worker(
        &game.card_set,
        actor,
        space,
        None, // sow_detail
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,                               // allow_choose_trigger_order_pause
        &mut game.public.well_food_schedule, // well_food_schedule (public mirror)
    )
    .expect("dispatch_after_worker must succeed")
}

/// The card-bonus part of the end-game score (the same category
/// `score_with_cards` exposes).
fn card_bonus(scenario: &Scenario, player: usize) -> i32 {
    scenario.score(player).categories["card_bonus"]
}

// ---------------------------------------------------------------------------
// A067 穀物スコップ
// ---------------------------------------------------------------------------

#[test]
fn a067_grain_seeds_use_grants_one_grain() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A067");
    let before = s.good(0, Good::Grain);

    let transition = dispatch_after_worker_on(&mut s, 0, Space::GrainSeeds);

    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(0, Good::Grain), before + 1);
    assert_eq!(s.good(1, Good::Grain), 0, "the non-owner gains nothing");
}

#[test]
fn a067_other_space_and_other_actor_do_not_trigger() {
    // The owner uses an unlisted space: no grain.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A067");
    let before = s.good(0, Good::Grain);
    let transition = dispatch_after_worker_on(&mut s, 0, Space::Forest);
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(0, Good::Grain), before);

    // Another player uses Grain Seeds: the owner's A067 stays silent.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A067");
    let transition = dispatch_after_worker_on(&mut s, 1, Space::GrainSeeds);
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.good(1, Good::Grain), 0);
}

#[test]
fn a067_engine_path_adds_one_grain_to_the_space_gain() {
    let mut with_card = Scenario::new(2);
    with_card.place_played_card(0, "A067");
    let mut control = Scenario::new(2);

    with_card.must_apply(Space::GrainSeeds, Detail::None);
    control.must_apply(Space::GrainSeeds, Detail::None);

    assert_eq!(
        with_card.good(0, Good::Grain),
        control.good(0, Good::Grain) + 1,
        "the engine must add the printed grain on top of the space gain"
    );
}

// ---------------------------------------------------------------------------
// A116 木こり
// ---------------------------------------------------------------------------

#[test]
fn a116_forest_use_grants_one_wood() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A116");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::Forest);

    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(0, Good::Wood), 1);
    assert_eq!(s.good(1, Good::Wood), 0);
}

#[test]
fn a116_each_wood_space_triggers_and_reed_bank_does_not() {
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A116");
        dispatch_after_worker_on(&mut s, 0, space);
        assert_eq!(s.good(0, Good::Wood), 1, "{space:?} must grant 1 wood");
    }

    let mut s = Scenario::new(2);
    s.place_played_card(0, "A116");
    dispatch_after_worker_on(&mut s, 0, Space::ReedBank);
    assert_eq!(s.good(0, Good::Wood), 0, "Reed Bank is not a wood space");
}

#[test]
fn a116_engine_path_adds_one_wood_to_the_forest_accumulation() {
    let mut with_card = Scenario::new(2);
    with_card.place_played_card(0, "A116");
    let mut control = Scenario::new(2);

    with_card.must_apply(Space::Forest, Detail::None);
    control.must_apply(Space::Forest, Detail::None);

    assert_eq!(
        with_card.good(0, Good::Wood),
        control.good(0, Good::Wood) + 1
    );
}

// ---------------------------------------------------------------------------
// A119 薪集め
// ---------------------------------------------------------------------------

#[test]
fn a119_each_listed_space_grants_one_wood() {
    for space in [
        Space::Farmland,
        Space::GrainSeeds,
        Space::GrainUtilization,
        Space::Cultivation,
    ] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A119");
        dispatch_after_worker_on(&mut s, 0, space);
        assert_eq!(s.good(0, Good::Wood), 1, "{space:?} must grant 1 wood");
    }
}

#[test]
fn a119_unlisted_space_and_other_actor_do_not_trigger() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A119");
    dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert_eq!(s.good(0, Good::Wood), 0, "Fishing is not a listed space");

    let mut s = Scenario::new(2);
    s.place_played_card(0, "A119");
    dispatch_after_worker_on(&mut s, 1, Space::Farmland);
    assert_eq!(s.good(0, Good::Wood), 0, "the non-owner gains nothing");
    assert_eq!(s.good(1, Good::Wood), 0);
}

#[test]
fn a119_engine_path_grain_seeds_adds_one_wood() {
    let mut with_card = Scenario::new(2);
    with_card.place_played_card(0, "A119");
    let mut control = Scenario::new(2);

    with_card.must_apply(Space::GrainSeeds, Detail::None);
    control.must_apply(Space::GrainSeeds, Detail::None);

    assert_eq!(
        with_card.good(0, Good::Wood),
        control.good(0, Good::Wood) + 1
    );
}

// ---------------------------------------------------------------------------
// B077 粘土層の窪地
// ---------------------------------------------------------------------------

#[test]
fn b077_day_laborer_use_grants_three_clay() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B077");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::DayLaborer);

    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.good(0, Good::Clay), 3);
    assert_eq!(s.good(1, Good::Clay), 0);
}

#[test]
fn b077_unlisted_space_and_other_actor_do_not_trigger() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B077");
    dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert_eq!(s.good(0, Good::Clay), 0, "Fishing is not Day Laborer");

    let mut s = Scenario::new(2);
    s.place_played_card(0, "B077");
    dispatch_after_worker_on(&mut s, 1, Space::DayLaborer);
    assert_eq!(s.good(0, Good::Clay), 0, "the non-owner gains nothing");
}

#[test]
fn b077_requires_three_played_occupations_to_play() {
    let s = Scenario::new(2);
    let definition = s
        .game
        .card_set
        .definition("B077")
        .expect("B077 must be in the card set")
        .clone();
    let mut player = s.player(0).clone();
    // The printed cost is 1 food; the only remaining gate is the prerequisite.
    player.supply.set(Good::Food, 1);

    assert!(
        !can_play(&s.game.card_set, &definition, &player, 1, 0),
        "no occupation played: B077 is not playable"
    );
    player.played_cards = vec!["A116".into(), "A119".into()];
    assert!(
        !can_play(&s.game.card_set, &definition, &player, 1, 0),
        "two occupations are below the printed three"
    );
    player.played_cards.push("A122".into());
    assert!(
        can_play(&s.game.card_set, &definition, &player, 1, 0),
        "three occupations meet the prerequisite"
    );
}

#[test]
fn b077_engine_path_adds_three_clay_to_the_day_laborer_gain() {
    let mut with_card = Scenario::new(2);
    with_card.place_played_card(0, "B077");
    let mut control = Scenario::new(2);

    with_card.must_apply(Space::DayLaborer, Detail::None);
    control.must_apply(Space::DayLaborer, Detail::None);

    assert_eq!(
        with_card.good(0, Good::Clay),
        control.good(0, Good::Clay) + 3
    );
}

// ---------------------------------------------------------------------------
// A080 石ばさみ
// ---------------------------------------------------------------------------

#[test]
fn a080_both_quarries_grant_one_stone() {
    for space in [Space::WesternQuarry, Space::EasternQuarry] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A080");
        dispatch_after_worker_on(&mut s, 0, space);
        assert_eq!(s.good(0, Good::Stone), 1, "{space:?} must grant 1 stone");
    }
}

#[test]
fn a080_clay_pit_and_other_actor_do_not_trigger() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A080");
    dispatch_after_worker_on(&mut s, 0, Space::ClayPit);
    assert_eq!(s.good(0, Good::Stone), 0, "Clay Pit is not a quarry");

    let mut s = Scenario::new(2);
    s.place_played_card(0, "A080");
    dispatch_after_worker_on(&mut s, 1, Space::WesternQuarry);
    assert_eq!(s.good(0, Good::Stone), 0, "the non-owner gains nothing");
}

// ---------------------------------------------------------------------------
// A088 森の開拓者
// ---------------------------------------------------------------------------

#[test]
fn a088_three_of_six_fence_segments_are_free() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A088");
    s.reveal_round_card(RoundCard::Fencing);
    assert_eq!(s.player(0).free_fence_wood, 3);
    s.set_good(0, Good::Wood, 3);

    s.must_apply(
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![2, 3]],
        },
    );

    assert_eq!(
        s.good(0, Good::Wood),
        0,
        "six segments minus three free segments cost three wood"
    );
    assert_eq!(s.player(0).pastures.len(), 1);
}

#[test]
fn a088_free_segments_do_not_pay_for_more_than_three() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A088");
    s.reveal_round_card(RoundCard::Fencing);
    s.set_good(0, Good::Wood, 4);

    let result = s.apply(
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![2, 3, 7, 8]],
        },
    );

    assert!(
        result.is_err(),
        "a 2x2 pasture costs eight segments; five must be paid"
    );
    assert_eq!(s.good(0, Good::Wood), 4, "a rejected action pays nothing");
}

#[test]
fn a088_without_the_card_the_same_fencing_costs_more() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::Fencing);
    s.set_good(0, Good::Wood, 3);
    let result = s.apply(
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![2, 3]],
        },
    );
    assert!(
        result.is_err(),
        "without A088 three wood cannot pay for six segments"
    );

    // The same three wood is enough once the card is played.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A088");
    s.reveal_round_card(RoundCard::Fencing);
    s.set_good(0, Good::Wood, 3);
    s.must_apply(
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![2, 3]],
        },
    );
    assert_eq!(s.good(0, Good::Wood), 0);
}

// ---------------------------------------------------------------------------
// A032 かいば桶
// ---------------------------------------------------------------------------

#[test]
fn a032_pasture_area_thresholds() {
    let cases = [(5usize, 0i32), (6, 1), (7, 2), (8, 3), (9, 3), (10, 4)];
    for (cells, expected) in cases {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "A032");
        let region: Vec<usize> = (2..2 + cells).collect();
        s.add_pasture(0, 0, region, None, 0);
        assert_eq!(
            card_bonus(&s, 0),
            expected,
            "{cells} pasture squares must score {expected} bonus points"
        );
    }
}

#[test]
fn a032_without_the_card_scores_no_bonus() {
    let mut s = Scenario::new(2);
    let region: Vec<usize> = (2..12).collect();
    s.add_pasture(0, 0, region, None, 0);
    assert_eq!(card_bonus(&s, 0), 0);
}

// ---------------------------------------------------------------------------
// A098 厩建築士
// ---------------------------------------------------------------------------

#[test]
fn a098_counts_only_unfenced_stables() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A098");
    // Unfenced stable on an empty space.
    s.set_stable(0, 2);
    // Unfenced stable on a field.
    s.set_field(0, 9, Some((Crop::Grain, 1)));
    s.set_stable(0, 9);
    // Fenced stable inside a pasture: excluded.
    s.add_pasture(0, 0, vec![7, 8], Some(Animal::Sheep), 2);
    s.set_stable(0, 7);

    assert_eq!(card_bonus(&s, 0), 2);
}

#[test]
fn a098_fenced_stables_alone_score_zero() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A098");
    s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 2);
    s.set_stable(0, 2);

    assert_eq!(card_bonus(&s, 0), 0);
}

// ---------------------------------------------------------------------------
// B098 有機農業者
// ---------------------------------------------------------------------------

#[test]
fn b098_bonus_boundary_is_three_spare_capacity() {
    // 3-cell pasture = capacity 6. Quantity 3 leaves exactly 3 spare.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B098");
    s.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Sheep), 3);
    assert_eq!(card_bonus(&s, 0), 1);

    // One more animal leaves 2 spare: below the threshold.
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B098");
    s.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Sheep), 4);
    assert_eq!(card_bonus(&s, 0), 0);
}

#[test]
fn b098_empty_pastures_do_not_score() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B098");
    s.add_pasture(0, 0, vec![2, 3, 4], None, 0);
    assert_eq!(card_bonus(&s, 0), 0);
}

#[test]
fn b098_counts_each_qualifying_pasture() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B098");
    s.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Sheep), 1);
    s.add_pasture(0, 1, vec![7, 8, 9], Some(Animal::Cattle), 1);
    assert_eq!(card_bonus(&s, 0), 2);
}

// ---------------------------------------------------------------------------
// B099 家庭教師
// ---------------------------------------------------------------------------

#[test]
fn b099_counts_only_occupations_played_after_it() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B099");
    s.place_played_card(0, "A116");
    s.place_played_card(0, "A119");

    assert_eq!(card_bonus(&s, 0), 2);
}

#[test]
fn b099_earlier_occupations_and_later_minors_do_not_count() {
    let mut s = Scenario::new(2);
    // Played before B099: does not count.
    s.place_played_card(0, "A116");
    s.place_played_card(0, "B099");
    // Played after B099 but a minor improvement: does not count.
    s.place_played_card(0, "A067");
    // Played after B099 and an occupation: counts.
    s.place_played_card(0, "A119");

    assert_eq!(card_bonus(&s, 0), 1);
}
