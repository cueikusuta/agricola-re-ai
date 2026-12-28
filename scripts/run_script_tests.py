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
    "card_reachability",
    "card_spec_diff",
    "card_status_drift",
    "card_verification_blockers",
    "card_zone_vocabulary_contract",
    "ci_data_specs_unit_tests",
    "evidence_definition_alignment",
    "ledger_data_dispatch_guard",
    "ledger_premerge_report_only",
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


def collect(root, minimum=40, profile="full"):
    misplaced = sorted((root / "scripts").rglob("test_*.py"))
    if misplaced:
        raise ValueError(f"move tests into tests/: {misplaced}")
    tests = root / "tests"
    if profile == "card":
        modules = []
        for name in CARD_PROFILE:
            path = tests / f"test_{name}.py"
            if not path.is_file():
                raise ValueError(f"card profile module missing: {path}")
            modules.append(path)
        modules.sort()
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
