//! Engine-level integration tests for `E132` 野菜愛好家 (Veggie Lover).
//! Verifies that the harvest conversion (`SpendResource` at `HarvestStart`)
//! and the end-scoring exchange (`HarvestFinalBonusExchange` at
//! `AfterFinalHarvest`) are wired into the harvest flow and produce the
//! documented results: 1 grain + 1 vegetable -> 6 food once per harvest;
//! 1/2/3 grain+vegetable pairs -> 2/4/6 bonus points at final scoring.

use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use card_scenarios::harness::Scenario;

const ID: &str = "E132";

fn feeding_with_conversion() -> FeedingPlan {
    let mut plan = FeedingPlan::default();
    plan.spend_choices.insert(ID.to_owned(), 0);
    plan
}

/// Harvest: optionally spend 1 grain + 1 vegetable to gain 6 food (once per
/// harvest). Player 0 chooses the conversion; player 1 declines.
#[test]
fn e132_harvest_conversion_pays_crops_for_food() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_round(4);
    // Complete all but the active player's last placement so the action below
    // triggers the harvest.
    s.game.public.workers_placed = vec![1, 0];
    s.game.public.work_quota = vec![2, 2];

    s.place_played_card(0, ID);
    s.set_good(0, Good::Grain, 1);
    s.set_good(0, Good::Vegetable, 1);
    s.set_good(0, Good::Food, 20);
    s.set_good(1, Good::Food, 20);

    let plans = vec![feeding_with_conversion(), FeedingPlan::default()];

    s.apply_with_feeding(Space::ReedBank, Detail::None, plans)
        .expect("round 4 harvest with E132 conversion");

    let p = s.player(0);
    assert_eq!(
        p.supply.grain, 0,
        "grain should be spent by E132 conversion"
    );
    assert_eq!(
        p.supply.vegetable, 0,
        "vegetable should be spent by E132 conversion"
    );
    // 20 food + 6 conversion - 2 feeding = 24 (at least the 6 gained).
    assert!(
        p.supply.food >= 20,
        "food should increase by the E132 conversion gain"
    );
}

/// End scoring: convert 1/2/3 grain+vegetable pairs to 2/4/6 bonus points.
#[test]
fn e132_scoring_exchange_pairs_for_points() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_round(14);
    s.game.public.workers_placed = vec![1, 2];
    s.game.public.work_quota = vec![2, 2];

    s.place_played_card(0, ID);
    s.set_good(0, Good::Grain, 3);
    s.set_good(0, Good::Vegetable, 3);
    s.set_good(0, Good::Food, 20);
    s.set_good(1, Good::Food, 20);

    let transition = s
        .apply_with_decisions(Space::ReedBank, Detail::None)
        .expect("round 14 work action should succeed");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause for final harvest bonus, got {transition:?}");
    };
    assert_eq!(pending.player, 0);
    assert!(
        matches!(
            pending.kind,
            PendingKind::FinalHarvestBonus { card_id, .. } if card_id == ID
        ),
        "E132 should offer a final harvest bonus exchange"
    );

    // 3 pairs -> 6 points, spending 3 grain and 3 vegetable.
    let transition = s
        .resolve_pending(PendingResolution::FinalHarvestBonus { count: 3 })
        .expect("resolve 3 pairs");
    assert_eq!(transition, Transition::Completed);

    let p = s.player(0);
    assert_eq!(p.bonus_points, 6, "3 pairs should yield 6 bonus points");
    assert_eq!(p.supply.grain, 0, "all 3 grain should be spent");
    assert_eq!(p.supply.vegetable, 0, "all 3 vegetable should be spent");
}

/// End scoring: declining the exchange yields no points and spends nothing.
#[test]
fn e132_scoring_exchange_decline_spends_nothing() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_round(14);
    s.game.public.workers_placed = vec![1, 2];
    s.game.public.work_quota = vec![2, 2];

    s.place_played_card(0, ID);
    s.set_good(0, Good::Grain, 3);
    s.set_good(0, Good::Vegetable, 3);
    s.set_good(0, Good::Food, 20);
    s.set_good(1, Good::Food, 20);

    let transition = s
        .apply_with_decisions(Space::ReedBank, Detail::None)
        .expect("round 14 work action should succeed");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause for final harvest bonus, got {transition:?}");
    };
    assert_eq!(pending.player, 0);

    // Decline: count 0.
    let transition = s
        .resolve_pending(PendingResolution::FinalHarvestBonus { count: 0 })
        .expect("resolve decline");
    assert_eq!(transition, Transition::Completed);

    let p = s.player(0);
    assert_eq!(p.bonus_points, 0, "declining yields no points");
    assert_eq!(p.supply.grain, 3, "declining spends no grain");
    assert_eq!(p.supply.vegetable, 3, "declining spends no vegetable");
}

/// End scoring: requesting more than the cap (3) is rejected.
#[test]
fn e132_scoring_exchange_exceeds_cap_is_rejected() {
    let mut s = Scenario::with_full_catalog(2);
    s.set_round(14);
    s.game.public.workers_placed = vec![1, 2];
    s.game.public.work_quota = vec![2, 2];

    s.place_played_card(0, ID);
    s.set_good(0, Good::Grain, 3);
    s.set_good(0, Good::Vegetable, 3);
    s.set_good(0, Good::Food, 20);
    s.set_good(1, Good::Food, 20);

    let transition = s
        .apply_with_decisions(Space::ReedBank, Detail::None)
        .expect("round 14 work action should succeed");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause for final harvest bonus, got {transition:?}");
    };
    assert_eq!(pending.player, 0);

    // 4 pairs exceeds the cap of 3.
    let result = s.resolve_pending(PendingResolution::FinalHarvestBonus { count: 4 });
    assert!(result.is_err(), "4 pairs should exceed the cap of 3");
    // The pause state is preserved on rejection.
    assert!(s.game.pending().is_some());
}
