"""Ledger daily read-only check contract after pre-merge gate adoption."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "scripts" / "ledger_sync_ci_gate.py"
WORKFLOW = (ROOT / ".github" / "workflows" / "ledger-sync.yml").read_text(encoding="utf-8")

spec = importlib.util.spec_from_file_location("ledger_sync_ci_gate", HELPER)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class LedgerDailyCheckWorkflowTests(unittest.TestCase):
    def test_gate_self_test(self):
        gate.self_test()

    def test_expected_workflow_coverage_of_ledger_paths(self):
        self.assertEqual(gate.expected_workflows([gate.LEDGER]),
                         gate.ALWAYS | {"Card and player audits"})
        self.assertEqual(gate.expected_workflows([gate.SPEC_PREFIX + "A001.json"]),
                         gate.ALWAYS | {"BGA Card Spec Contract"})
        for paths in [[], ["src/model.rs"], [gate.LEDGER, ".github/workflows/ci.yml"]]:
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                gate.expected_workflows(paths)

    def test_workflow_is_daily_read_only_without_auto_pr(self):
        self.assertIn("  schedule:\n", WORKFLOW)
        self.assertIn("cron: '0 15 * * *'", WORKFLOW)
        self.assertNotIn("push:", WORKFLOW)
        self.assertNotIn("workflow_run:", WORKFLOW)
        self.assertNotIn("create-github-app-token", WORKFLOW)
        self.assertNotIn("contents: write", WORKFLOW)
        self.assertNotIn("pull-requests: write", WORKFLOW)
        self.assertIn("concurrency:", WORKFLOW)
        self.assertIn("LEDGER_SYNC_DAILY_CHECK rc=$status", WORKFLOW)
        self.assertIn("--check", WORKFLOW)
        self.assertNotIn("git commit", WORKFLOW)
        self.assertNotIn("gh pr create", WORKFLOW)


if __name__ == "__main__":
    unittest.main()
