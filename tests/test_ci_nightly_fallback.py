"""Contract tests for the schedule-independent nightly gates fallback."""

from datetime import datetime, timedelta, timezone
from pathlib import Path
import unittest

from scripts import ci_nightly_fallback as fallback


ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "nightly-gates-fallback.yml"


class NightlyFallbackTests(unittest.TestCase):
    NOW = datetime(2026, 12, 28, 12, 0, tzinfo=timezone.utc)
    INTERVAL = 24 * 60 * 60

    def run_at(self, created_at, status="completed"):
        return {
            "status": status,
            "createdAt": created_at.isoformat().replace("+00:00", "Z"),
        }

    def test_missing_old_and_active_runs(self):
        self.assertTrue(fallback.is_due(None, self.NOW, self.INTERVAL))
        self.assertTrue(
            fallback.is_due(
                self.run_at(self.NOW - timedelta(seconds=self.INTERVAL)),
                self.NOW,
                self.INTERVAL,
            )
        )
        self.assertFalse(
            fallback.is_due(
                self.run_at(self.NOW - timedelta(hours=1)),
                self.NOW,
                self.INTERVAL,
            )
        )
        self.assertFalse(
            fallback.is_due(
                self.run_at(self.NOW - timedelta(hours=25), status="in_progress"),
                self.NOW,
                self.INTERVAL,
            )
        )

    def test_workflow_uses_main_rust_ci_and_dispatch_permissions(self):
        content = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn('workflows: ["Rust CI"]', content)
        self.assertIn("branches: [main]", content)
        self.assertIn("types: [completed]", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertIn("  actions: write", content)
        self.assertIn("github.event.workflow_run.event == 'push'", content)
        self.assertIn("github.event.workflow_run.head_branch == 'main'", content)
        self.assertIn("MIN_INTERVAL_SECONDS: 86400", content)
        self.assertNotIn("  schedule:", content)

    def test_dispatcher_targets_both_heavy_gates(self):
        self.assertEqual(
            ("g0-gate.yml", "mode-verification.yml"),
            fallback.WORKFLOW_FILES,
        )
        self.assertEqual(86400, fallback.DEFAULT_MIN_INTERVAL_SECONDS)


if __name__ == "__main__":
    unittest.main()
