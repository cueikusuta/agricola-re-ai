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
//! Restored after the PR #548 rollback in trimmed form: only the modules this
//! PR ships are declared. The other bands rejoin as their owning PRs land
//! (open PRs #775/#780 and others carry their own band modules).

mod card_scenarios {
    mod b060_brewing_water;
    pub mod harness;
    mod preset_gain_and_scoring_cards;
}
