//! Review O1 Stage 1: spec JSON <-> Rust implementation reconciliation tests.
//!
//! Five gap-detection checks (a)-(e) plus an explicit allowance list of the
//! breaks that already exist at the start of this work. Any break NOT in the
//! allowance list fails; any allowance entry matching no real break fails.
//! No wildcards / prefixes: every entry is an exact card ID.
//!
//! (a) ID sets: registered vs spec JSON vs base ledger.
//! (b) spec implemented/tested => registered in code.
//! (c) spec eligibility vs Rust `CardReview::eligibility_at`.
//! (d) experimental pool contains no spec-ineligible card.
//! (e) spec `play.cost` vs Rust `RegisteredCard.cost` (null skipped, [] must
//!     be free, items must match as an aggregated multiset).

use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::card_spec::{load_card_specs, CardSpec, SpecCost, SpecElig};
use agricola_re_ai::cards::{card_set_for_game, default_registry};
use agricola_re_ai::model::Good;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("bga-card-specs")
}

fn ledger_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("bga-card-base-ledger.csv")
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
struct Break {
    test: char,
    card_id: String,
    player: Option<u8>,
    detail: String,
}

#[derive(Clone, Copy, Debug)]
struct AllowEntry {
    test: char,
    card_id: &'static str,
    player: Option<u8>,
    reason: &'static str,
}

// Existing breaks at the start of this work. Exact card IDs only, no
// wildcards/prefixes. Every entry must match a real break (provision (ii)),
// and every real break must be listed (provision (i)).
//
// Re-evaluated against current main (PR #422 review P2): the nine test-'a'
// entries from the original #422 base are resolved (all 840 spec JSONs now
// exist and match the ledger), and B102@4 is resolved (merge_card_variants
// now marks B102 eligible at 2/3/4). They are removed. Newly detected breaks
// on current main are listed below.
const ALLOWANCE: &[AllowEntry] = &[
    // test (b): spec says implemented/tested but the card is not registered.
    // A036/D009 live in verified_exchange_cards (src/cards/presets.rs), which
    // build_default_registry does not collect.
    AllowEntry {
        test: 'b',
        card_id: "A036",
        player: None,
        reason: "spec implementation_status=implemented but not in default_registry(): A036 is defined in verified_exchange_cards which build_default_registry does not collect; implemented but unregistered, left as allowance entry",
    },
    // test (c): spec eligibility vs Rust eligibility_at. Each card below has
    // no MinimumPlayers/MaximumPlayers prerequisite, so Rust treats it as
    // eligible at every player count while the spec restricts it.
    AllowEntry {
        test: 'c',
        card_id: "A145",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: A145 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "A146",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: A146 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "A157",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: A157 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "A157",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at(3)=Yes: A157 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "A163",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: A163 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "A163",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at(3)=Yes: A163 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "B132",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: B132 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "B161",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: B161 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "B161",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at(3)=Yes: B161 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "B162",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: B162 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "B162",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at(3)=Yes: B162 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "C141",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: C141 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "C147",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: C147 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "D140",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: D140 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "D143",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: D143 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "D146",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: D146 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "D164",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at(2)=Yes: D164 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    AllowEntry {
        test: 'c',
        card_id: "D164",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at(3)=Yes: D164 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry",
    },
    // test (d): spec-ineligible card present in the experimental pool. The
    // experimental pool is exactly the cards with Rust eligibility_at(p)=Yes,
    // so these are the pool-membership consequences of the test-(c) gaps.
    AllowEntry {
        test: 'd',
        card_id: "A145",
        player: Some(2),
        reason: "spec eligibility 2=no but A145 present in experimental pool at 2 players; pool-membership consequence of the A145 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A146",
        player: Some(2),
        reason: "spec eligibility 2=no but A146 present in experimental pool at 2 players; pool-membership consequence of the A146 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A157",
        player: Some(2),
        reason: "spec eligibility 2=no but A157 present in experimental pool at 2 players; pool-membership consequence of the A157 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A157",
        player: Some(3),
        reason: "spec eligibility 3=no but A157 present in experimental pool at 3 players; pool-membership consequence of the A157 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A163",
        player: Some(2),
        reason: "spec eligibility 2=no but A163 present in experimental pool at 2 players; pool-membership consequence of the A163 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A163",
        player: Some(3),
        reason: "spec eligibility 3=no but A163 present in experimental pool at 3 players; pool-membership consequence of the A163 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B132",
        player: Some(2),
        reason: "spec eligibility 2=no but B132 present in experimental pool at 2 players; pool-membership consequence of the B132 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B161",
        player: Some(2),
        reason: "spec eligibility 2=no but B161 present in experimental pool at 2 players; pool-membership consequence of the B161 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B161",
        player: Some(3),
        reason: "spec eligibility 3=no but B161 present in experimental pool at 3 players; pool-membership consequence of the B161 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B162",
        player: Some(2),
        reason: "spec eligibility 2=no but B162 present in experimental pool at 2 players; pool-membership consequence of the B162 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B162",
        player: Some(3),
        reason: "spec eligibility 3=no but B162 present in experimental pool at 3 players; pool-membership consequence of the B162 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C141",
        player: Some(2),
        reason: "spec eligibility 2=no but C141 present in experimental pool at 2 players; pool-membership consequence of the C141 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C147",
        player: Some(2),
        reason: "spec eligibility 2=no but C147 present in experimental pool at 2 players; pool-membership consequence of the C147 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D140",
        player: Some(2),
        reason: "spec eligibility 2=no but D140 present in experimental pool at 2 players; pool-membership consequence of the D140 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D143",
        player: Some(2),
        reason: "spec eligibility 2=no but D143 present in experimental pool at 2 players; pool-membership consequence of the D143 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D146",
        player: Some(2),
        reason: "spec eligibility 2=no but D146 present in experimental pool at 2 players; pool-membership consequence of the D146 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D164",
        player: Some(2),
        reason: "spec eligibility 2=no but D164 present in experimental pool at 2 players; pool-membership consequence of the D164 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D164",
        player: Some(3),
        reason: "spec eligibility 3=no but D164 present in experimental pool at 3 players; pool-membership consequence of the D164 spec-vs-Rust eligibility gap (also listed under test c)",
    },
    // PR #812 merge (origin/main conflict resolution): the stacked branch's
    // mechanism-pool cards (test b), delta/main cards registered without
    // MinimumPlayers guards (tests c/d), and cost divergences already pinned
    // as hard findings by tests/test_card_impl_diff.py (test e) enter as
    // allowance entries. D009's stale entry is removed (its main spec status
    // is in_progress, so test b no longer breaks on it).
    AllowEntry {
        test: 'b',
        card_id: "B030",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: B030 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "B038",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: B038 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "B100",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: B100 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "B149",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: B149 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "C016",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: C016 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "C035",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: C035 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "C117",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: C117 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "C132",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: C132 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "D036",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: D036 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'b',
        card_id: "E096",
        player: None,
        reason: "spec implementation_status=implemented but not registered in code: E096 is defined in new_mechanism_card_definitions (src/cards/mod.rs), which build_default_registry does not collect; implemented but unregistered, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A138",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: A138 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A142",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: A142 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A147",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: A147 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A148",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: A148 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A148",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: A148 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A160",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: A160 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "A160",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: A160 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B146",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: B146 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B147",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: B147 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B148",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: B148 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B148",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: B148 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B166",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: B166 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "B166",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: B166 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "C148",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: C148 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "C148",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: C148 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "C164",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: C164 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "C164",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: C164 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "D148",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: D148 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "D148",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: D148 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "D158",
        player: Some(2),
        reason: "spec eligibility 2=no but Rust eligibility_at says yes: D158 has no MinimumPlayers guard so Rust treats it as 2p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'c',
        card_id: "D158",
        player: Some(3),
        reason: "spec eligibility 3=no but Rust eligibility_at says yes: D158 has no MinimumPlayers guard so Rust treats it as 3p-eligible; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A138",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: A138 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A142",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: A142 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A147",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: A147 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A148",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: A148 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A160",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: A160 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B146",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: B146 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B147",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: B147 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B148",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: B148 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B166",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: B166 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C148",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: C148 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C164",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: C164 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D148",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: D148 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D158",
        player: Some(2),
        reason: "spec eligibility 2=no but card present in experimental pool: D158 has no MinimumPlayers guard so the experimental pool includes it at 2 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A148",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: A148 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "A160",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: A160 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B148",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: B148 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "B166",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: B166 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C148",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: C148 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "C164",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: C164 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D148",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: D148 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'd',
        card_id: "D158",
        player: Some(3),
        reason: "spec eligibility 3=no but card present in experimental pool: D158 has no MinimumPlayers guard so the experimental pool includes it at 3 players; existing spec-vs-Rust gap, left as allowance entry (PR #812 merge)",
    },
    AllowEntry {
        test: 'e',
        card_id: "B021",
        player: None,
        reason: "spec cost differs from Rust cost: B021 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "B055",
        player: None,
        reason: "spec cost differs from Rust cost: B055 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "C075",
        player: None,
        reason: "spec cost differs from Rust cost: C075 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "C120",
        player: None,
        reason: "spec cost differs from Rust cost: C120 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "D020",
        player: None,
        reason: "spec cost differs from Rust cost: D020 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "E031",
        player: None,
        reason: "spec cost differs from Rust cost: E031 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "E051",
        player: None,
        reason: "spec cost differs from Rust cost: E051 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "E052",
        player: None,
        reason: "spec cost differs from Rust cost: E052 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },
    AllowEntry {
        test: 'e',
        card_id: "E056",
        player: None,
        reason: "spec cost differs from Rust cost: E056 cost divergence between the main spec and the stacked-branch definition carried through the PR #812 merge; tracked by the impl-diff hard-findings pin, left as allowance entry",
    },

];

fn load_specs() -> Vec<CardSpec> {
    load_card_specs(&specs_dir()).expect("spec JSON directory must load without parse errors")
}

fn load_ledger_ids() -> BTreeSet<String> {
    let text = std::fs::read_to_string(ledger_path()).expect("ledger must be readable");
    let text = text.trim_start_matches('\u{FEFF}');
    let mut ids = BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        // Only the first column (`card_id`) is needed. It never contains a
        // comma or a quote, so taking the text before the first comma is
        // exact; free-text columns later in the row may contain commas and
        // must not be counted (PR #422 review P2).
        let card_id = line.split(',').next().unwrap_or("");
        if card_id.is_empty() {
            continue;
        }
        ids.insert(card_id.to_owned());
    }
    ids
}

fn check(test: char, breaks: &[Break]) {
    let mut problems: Vec<String> = Vec::new();
    for b in breaks {
        let allowlisted = ALLOWANCE
            .iter()
            .any(|a| a.test == test && a.card_id == b.card_id && a.player == b.player);
        if !allowlisted {
            problems.push(format!(
                "  unallowlisted break test={test} card={} player={:?}: {}",
                b.card_id, b.player, b.detail
            ));
        }
    }
    for a in ALLOWANCE.iter().filter(|a| a.test == test) {
        if a.reason.is_empty() {
            problems.push(format!(
                "  allowance entry test={test} card={} player={:?} has empty reason",
                a.card_id, a.player
            ));
        } else if !breaks
            .iter()
            .any(|b| b.card_id == a.card_id && b.player == a.player)
        {
            problems.push(format!(
                "  allowance entry test={test} card={} player={:?} matches no break: {}",
                a.card_id, a.player, a.reason
            ));
        }
    }
    if !problems.is_empty() {
        panic!(
            "test {test} allowance/breaks mismatch:\n{}",
            problems.join("\n")
        );
    }
}

#[test]
fn specs_load_all_and_unique() {
    let specs = load_specs();
    assert!(!specs.is_empty(), "specs must be non-empty");
    let ids: BTreeSet<&str> = specs.iter().map(|s| s.card_id.as_str()).collect();
    assert_eq!(ids.len(), specs.len(), "spec card_id must be unique");
}

#[test]
fn t_a_id_sets() {
    let specs = load_specs();
    let spec_ids: BTreeSet<&str> = specs.iter().map(|s| s.card_id.as_str()).collect();
    let reg_ids: BTreeSet<String> = default_registry()
        .iter()
        .map(|rc| rc.external_id.clone())
        .collect();
    let ledger_ids = load_ledger_ids();

    let mut breaks: Vec<Break> = Vec::new();
    // A1: registered in code but no spec JSON at all.
    for id in &reg_ids {
        if !spec_ids.contains(id.as_str()) {
            breaks.push(Break {
                test: 'a',
                card_id: id.clone(),
                player: None,
                detail: "registered in code but no spec JSON".to_owned(),
            });
        }
    }
    // A2: spec JSON with no base ledger row.
    for card_id in &spec_ids {
        if !ledger_ids.contains(*card_id) {
            breaks.push(Break {
                test: 'a',
                card_id: card_id.to_string(),
                player: None,
                detail: "spec JSON has no base ledger row".to_owned(),
            });
        }
    }
    check('a', &breaks);
}

#[test]
fn t_b_implemented_is_registered() {
    let specs = load_specs();
    let reg_ids: BTreeSet<String> = default_registry()
        .iter()
        .map(|rc| rc.external_id.clone())
        .collect();

    let mut breaks: Vec<Break> = Vec::new();
    // spec implementation_status == implemented (or tested) => must be registered.
    for s in &specs {
        if (s.implementation_status == "implemented" || s.implementation_status == "tested")
            && !reg_ids.contains(&s.card_id)
        {
            breaks.push(Break {
                test: 'b',
                card_id: s.card_id.clone(),
                player: None,
                detail: format!(
                    "spec implementation_status={} but not registered in code",
                    s.implementation_status
                ),
            });
        }
    }
    check('b', &breaks);
}

#[test]
fn t_c_eligibility_vs_minimum_players() {
    let specs = load_specs();
    let spec_map: BTreeMap<&str, &CardSpec> =
        specs.iter().map(|s| (s.card_id.as_str(), s)).collect();
    let registry = default_registry();

    let mut breaks: Vec<Break> = Vec::new();
    // Rust-side eligibility is `CardReview::eligibility_at`, which is compiled
    // from the card's `MinimumPlayers`/`MaximumPlayers` prerequisites by
    // `registry::merge_card_variants`.
    for rc in registry.iter() {
        let Some(spec) = spec_map.get(rc.external_id.as_str()) else {
            continue;
        };
        for p in [2u8, 3, 4] {
            let se = spec.eligible_at(p.into()).expect("2/3/4");
            let re = rc.review.eligibility_at(p.into()).expect("2/3/4");
            match (se, re) {
                (SpecElig::No, Eligibility::Yes) => {
                    breaks.push(Break {
                        test: 'c',
                        card_id: rc.external_id.clone(),
                        player: Some(p),
                        detail: format!("spec eligibility {p}=no but Rust eligibility_at says yes"),
                    });
                }
                (SpecElig::Yes, Eligibility::No) => {
                    breaks.push(Break {
                        test: 'c',
                        card_id: rc.external_id.clone(),
                        player: Some(p),
                        detail: format!("spec eligibility {p}=yes but Rust eligibility_at says no"),
                    });
                }
                _ => {}
            }
        }
    }
    check('c', &breaks);
}

#[test]
fn t_d_experimental_pool_no_ineligible() {
    let specs = load_specs();
    let spec_map: BTreeMap<&str, &CardSpec> =
        specs.iter().map(|s| (s.card_id.as_str(), s)).collect();

    let mut breaks: Vec<Break> = Vec::new();
    for p in [2u8, 3, 4] {
        let pool = card_set_for_game(p.into(), true);
        for def in &pool.definitions {
            let Some(spec) = spec_map.get(def.id.as_str()) else {
                continue;
            };
            if spec.eligible_at(p.into()) == Some(SpecElig::No) {
                breaks.push(Break {
                    test: 'd',
                    card_id: def.id.clone(),
                    player: Some(p),
                    detail: format!(
                        "spec eligibility {p}=no but card present in experimental pool"
                    ),
                });
            }
        }
    }
    check('d', &breaks);
}

#[test]
fn cost_distinguishes_null_from_empty() {
    let specs = load_specs();
    let mut null_seen = false;
    let mut free_seen = false;
    for s in &specs {
        match s.cost {
            SpecCost::Unconfirmed => null_seen = true,
            SpecCost::Free => free_seen = true,
            SpecCost::Items(_) => {}
        }
    }
    assert!(
        null_seen,
        "expect at least one spec with cost == null (unconfirmed)"
    );
    assert!(free_seen, "expect at least one spec with cost == [] (free)");
}

/// Map a spec JSON `good` name (lowercase) to the Rust `model::Good`.
/// Returns `None` for names that are not goods (e.g. animals such as
/// "sheep"), which must surface as a break rather than being dropped.
fn spec_good_to_good(name: &str) -> Option<Good> {
    match name {
        "wood" => Some(Good::Wood),
        "clay" => Some(Good::Clay),
        "reed" => Some(Good::Reed),
        "stone" => Some(Good::Stone),
        "food" => Some(Good::Food),
        "grain" => Some(Good::Grain),
        "vegetable" => Some(Good::Vegetable),
        _ => None,
    }
}

/// Aggregate a cost list into a good -> amount multiset (order-insensitive,
/// duplicate goods summed).
fn normalize_cost(cost: &[(Good, u32)]) -> BTreeMap<Good, u32> {
    let mut map: BTreeMap<Good, u32> = BTreeMap::new();
    for (good, amount) in cost {
        *map.entry(*good).or_insert(0) += *amount;
    }
    map
}

/// Compare one spec's declared cost against the Rust `RegisteredCard.cost`.
/// Returns `Some(detail)` when they diverge, `None` when they agree (or when
/// the spec cost is unconfirmed and no assertion can be made).
///
/// - `Unconfirmed` (spec `null`): skipped, no assertion.
/// - `Free` (spec `[]`): the Rust cost must be empty.
/// - `Items`: the aggregated multiset must equal the Rust cost multiset.
///   An unknown spec good name is a break (never silently dropped).
fn cost_break(spec: &CardSpec, rust_cost: &[(Good, u32)]) -> Option<String> {
    match &spec.cost {
        SpecCost::Unconfirmed => None,
        SpecCost::Free => {
            if rust_cost.is_empty() {
                None
            } else {
                Some(format!(
                    "spec cost is free ([]) but Rust cost is {:?}",
                    normalize_cost(rust_cost)
                ))
            }
        }
        SpecCost::Items(items) => {
            let mut spec_map: BTreeMap<Good, u32> = BTreeMap::new();
            for (good, amount) in items {
                match spec_good_to_good(good) {
                    Some(g) => {
                        *spec_map.entry(g).or_insert(0) += *amount;
                    }
                    None => {
                        return Some(format!(
                            "spec cost names unknown good {good:?} (not a model::Good)"
                        ));
                    }
                }
            }
            let rust_map = normalize_cost(rust_cost);
            if spec_map == rust_map {
                None
            } else {
                Some(format!("spec cost {spec_map:?} != Rust cost {rust_map:?}"))
            }
        }
    }
}

#[test]
fn t_e_cost_vs_rust() {
    let specs = load_specs();
    let spec_map: BTreeMap<&str, &CardSpec> =
        specs.iter().map(|s| (s.card_id.as_str(), s)).collect();
    let registry = default_registry();

    let mut breaks: Vec<Break> = Vec::new();
    // Reconcile the spec-declared cost against the Rust RegisteredCard.cost
    // for every registered card that has a spec. (Cards with no spec are
    // covered by test (a); implemented-but-unregistered cards by test (b).)
    for rc in registry.iter() {
        let Some(spec) = spec_map.get(rc.external_id.as_str()) else {
            continue;
        };
        if let Some(detail) = cost_break(spec, &rc.cost) {
            breaks.push(Break {
                test: 'e',
                card_id: rc.external_id.clone(),
                player: None,
                detail,
            });
        }
    }
    check('e', &breaks);
}

/// Demonstrates that test (e) actually detects a cost divergence: a
/// deliberately broken spec fixture (wrong cost for a real registered card)
/// must be flagged by `cost_break`. This guards against the comparison
/// silently passing (e.g. if the normalization collapsed every cost to the
/// same value).
#[test]
fn t_e_detects_intentionally_broken_cost() {
    let registry = default_registry();
    // Pick a registered card with a non-empty Rust cost.
    let rc = registry
        .iter()
        .find(|c| !c.cost.is_empty())
        .expect("registry must contain a card with a non-empty cost");

    // Fixture 1: spec claims the card is free, but Rust charges for it.
    let free_spec = CardSpec {
        card_id: rc.external_id.clone(),
        eligible_2: SpecElig::Yes,
        eligible_3: SpecElig::Yes,
        eligible_4: SpecElig::Yes,
        cost: SpecCost::Free,
        implementation_status: "implemented".to_owned(),
    };
    assert!(
        cost_break(&free_spec, &rc.cost).is_some(),
        "Free spec vs non-empty Rust cost must be flagged for {}",
        rc.external_id
    );

    // Fixture 2: spec charges the wrong amount for the right good.
    let (good, amount) = rc.cost[0];
    let wrong_amount = amount + 1;
    let wrong_spec = CardSpec {
        card_id: rc.external_id.clone(),
        eligible_2: SpecElig::Yes,
        eligible_3: SpecElig::Yes,
        eligible_4: SpecElig::Yes,
        cost: SpecCost::Items(vec![(format!("{good:?}").to_lowercase(), wrong_amount)]),
        implementation_status: "implemented".to_owned(),
    };
    assert!(
        cost_break(&wrong_spec, &rc.cost).is_some(),
        "Items spec with wrong amount must be flagged for {}",
        rc.external_id
    );

    // Fixture 3: spec names a good that is not a model::Good (e.g. an
    // animal). Must be flagged, never silently dropped.
    let animal_spec = CardSpec {
        card_id: rc.external_id.clone(),
        eligible_2: SpecElig::Yes,
        eligible_3: SpecElig::Yes,
        eligible_4: SpecElig::Yes,
        cost: SpecCost::Items(vec![("sheep".to_owned(), 2)]),
        implementation_status: "implemented".to_owned(),
    };
    assert!(
        cost_break(&animal_spec, &rc.cost).is_some(),
        "Items spec with unknown good must be flagged for {}",
        rc.external_id
    );

    // Sanity: the exact Rust cost expressed as a spec must NOT be flagged.
    let exact_items: Vec<(String, u32)> = rc
        .cost
        .iter()
        .map(|(g, n)| (format!("{g:?}").to_lowercase(), *n))
        .collect();
    let exact_spec = CardSpec {
        card_id: rc.external_id.clone(),
        eligible_2: SpecElig::Yes,
        eligible_3: SpecElig::Yes,
        eligible_4: SpecElig::Yes,
        cost: SpecCost::Items(exact_items),
        implementation_status: "implemented".to_owned(),
    };
    assert!(
        cost_break(&exact_spec, &rc.cost).is_none(),
        "exact spec cost must not be flagged for {}",
        rc.external_id
    );
}
