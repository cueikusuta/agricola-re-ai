//! Reusable Rust scenario tests for implemented Agricola Revised Edition cards.
//!
//! Each band module tests cards end-to-end through the real `Game` engine
//! (`Game::apply`, `Game::apply_with_decisions`, `Game::apply_with_harvest_policy`,
//! `score_with_cards`, etc.) using the shared `Scenario` harness.
//!
//! Card test functions follow the `fn <card_id>_<case>()` naming convention
//! (e.g. `fn a008_normal_and_prereq_failures()`) so `scripts/validate_bga_card_specs.py`
//! and `scripts/build_bga_card_specs.py` can detect cards migrated out of
//! `data/bga-card-tests/`.
//!
//! Alongside the band modules, this branch keeps the scenario modules added
//! by PR #941 (`preset_mix_scenarios`), #942 (`a031_debt_security`), #931
//! (`a110_b121_scenarios`) and the `b060_brewing_water` module.

mod card_scenarios {
    mod a031_debt_security;
    mod a110_b121_scenarios;
    mod b060_brewing_water;
    mod band_a;
    mod band_b;
    mod band_c;
    mod band_d;
    mod band_e;
    mod c129_second_spouse;
    pub mod harness;
    mod preset_gain_and_scoring_cards;
    mod preset_mix_scenarios;
}
