//! Reusable Rust scenario tests for implemented Agricola Revised Edition cards.
//!
//! Each module tests cards end-to-end through the real `Game` engine
//! (`Game::apply`, `Game::resolve_pending_and_resume`, `score_with_cards`,
//! etc.) using the shared `Scenario` harness.
//!
//! Card test functions follow the `fn <card_id>_<case>()` naming convention
//! (e.g. `fn b060_normal_confirmed_pays_and_schedules_six_rounds()`) so
//! `scripts/validate_bga_card_specs.py` and `scripts/build_bga_card_specs.py`
//! can detect cards migrated out of `data/bga-card-tests/`.
//!
//! The band_a..band_d modules restore the scenario suite lost in the
//! 2026-12-07 PR #548 merge (adapted to the current main API) and add
//! coverage for the requested 48 cards; the trimmed modules restored
//! separately on main (#848/#931/#942) remain declared alongside them.

mod card_scenarios {
    mod a031_debt_security;
    mod a110_b121_scenarios;
    mod b060_brewing_water;
    mod band_a;
    mod band_b;
    mod band_c;
    mod band_d;
    mod c030_stone_house_bonus;
    mod d051_archway;
    pub mod harness;
}
