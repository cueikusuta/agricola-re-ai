"""Run Python support tests with the same collection checks locally and in CI."""
import argparse
import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]

# Tests that read card data, card specs, the card ledger, or src/cards. They are
# the complete verification surface for card-path-only PRs (data/**, src/cards/**,
# src/registry**, docs/card-catalog-ae-*.csv, build.rs); any change to scripts/**,
# tests/**, tests_harness/**, Cargo.toml, or .github/** runs the full suite.
CARD_PROFILE = (
    "ai_tasks",
    "analyze_card_unlocks_strip",
    "audit_ops_modules",
    "bga_card_batch1_review",
    "bga_card_batch2_timing",
    "bga_card_eligibility",
    "bga_card_review_semantics",
    "bga_card_spec_bidirectional_tests",
    "bga_card_spec_cost_gate",
    "bga_card_specs_builder",
    "bga_card_vocabulary",
    "card_catalog_validator",
    "card_impl_diff",
    "card_inventory_report",
    "card_progress_projection",
    "card_reachability",
    "card_spec_diff",
    "card_status_drift",
    "card_test_statuses",
    "card_verification_blockers",
    "card_zone_vocabulary_contract",
    "ci_data_specs_unit_tests",
    "ci_lightweight_main",
    "evidence_definition_alignment",
    "ledger_data_dispatch_guard",
    "ledger_override_check",
    "ledger_premerge_gate",
    "ledger_premerge_report_only",
    "ledger_pr_scope",
    "ledger_sync_ci_gate",
    "legacy_effect_coverage",
    "per_card_hygiene",
    "player_model_growth",
    "pre_pr_gate",
    "progress_report",
    "run_spec_tests",
    "sync_card_ledger",
    "sync_card_ledger_scope",
    "sync_status_contract_hold",
    "workflow_push_contract",
)

# Every other tests/test_*.py module is full-only. Keeping the reason explicit
# means a newly added test module cannot silently vanish from PR runs: the card
# profile fails closed until the module is classified.
FULL_ONLY_REASONS = {
    "ci_adaptive_shards": "CI shard planner tooling (scripts/ci_adaptive_shards.py)",
    "ci_arena_ordering": "arena/* CI ordering gate workflow contract",
    "ci_main_batch": "CI scheduled main-batch guard",
    "ci_main_batch_gate": "main push Rust CI 4-hour bucket gate (scripts/ci_main_batch_gate.py)",
    "ci_metrics": "CI metrics aggregation (scripts/ci_metrics.py)",
    "ci_nightly_fallback": "nightly Gates fallback dispatcher tooling",
    "e2e_schedule": "web E2E duration-aware shard scheduling",
    "e2e_selection_inventory": "web E2E selection and duration table inventory",
    "episode_dataset": "episode dataset scripts",
    "eval_ablation": "AI evaluation ablation reporting",
    "eval_compare": "AI evaluation comparison reporting",
    "eval_report": "AI evaluation report tooling",
    "g0_evidence": "G0 workflow evidence tooling",
    "g0_workflow_contract": "G0 workflow contract",
    "integration_test_bundles": "Rust integration-test bundle layout",
    "m13_direct_workflow": "M13 direct-evaluation workflow contract",
    "m8_detail_matrix": "M8 evidence detail matrix",
    "m8_evidence": "M8 evidence tooling",
    "mass_batch_smoke": "mass-batch smoke workflow",
    "mode_verify_summary": "mode verification summary",
    "open_pr_health": "PR triage helper (scripts/ai_tasks.py)",
    "paired_eval_stats": "paired-eval statistics",
    "perf_merge": "performance merge tooling",
    "script_collection": "script-test collection contract itself",
    "script_tests_profile": "script-tests profile selection itself",
    "web_decision_types": "web decision serde conversion",
    "web_e2e_selection": "web E2E test selection tooling",
    "workflow_hygiene_contract": "temporary workflow hygiene contract",
}


def unclassified_modules(names):
    known = set(CARD_PROFILE) | set(FULL_ONLY_REASONS)
    return sorted(name for name in names if name not in known)


def card_profile_modules(tests):
    discovered = sorted(tests.rglob("test_*.py"))
    names = [path.stem[5:] for path in discovered]
    unknown = unclassified_modules(names)
    if unknown:
        raise ValueError(
            "unclassified test modules for the card profile: "
            f"{unknown}; add them to CARD_PROFILE or FULL_ONLY_REASONS"
        )
    missing = sorted(set(CARD_PROFILE) - set(names))
    if missing:
        raise ValueError(f"card profile module missing: {missing}")
    return sorted(tests / f"test_{name}.py" for name in CARD_PROFILE)


def collect(root, minimum=40, profile="full"):
    misplaced = sorted((root / "scripts").rglob("test_*.py"))
    if misplaced:
        raise ValueError(f"move tests into tests/: {misplaced}")
    tests = root / "tests"
    if profile == "card":
        modules = card_profile_modules(tests)
    else:
        modules = sorted(tests.rglob("test_*.py"))
    suite = unittest.TestSuite()
    for path in modules:
        if path.parent != tests or not path.stem.isidentifier():
            raise ValueError(f"expected tests/test_<name>.py: {path}")
        cases = unittest.TestLoader().discover(str(tests), pattern=path.name)
        if not cases.countTestCases():
            raise ValueError(f"no tests collected: {path}")
        suite.addTests(cases)
    count = suite.countTestCases()
    if count < minimum:
        raise ValueError(f"only {count} tests collected, expected at least {minimum}")
    return suite


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--verbose", action="store_true")
    parser.add_argument(
        "--profile",
        choices=("full", "card"),
        default="full",
        help="card runs only the card-data verification modules; full runs every tests/test_*.py",
    )
    args = parser.parse_args()
    os.chdir(ROOT)
    sys.path.insert(0, str(ROOT))
    try:
        suite = collect(ROOT, profile=args.profile)
    except ValueError as error:
        parser.error(str(error))
    result = unittest.TextTestRunner(verbosity=2 if args.verbose else 1).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
