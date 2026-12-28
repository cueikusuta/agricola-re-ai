"""Contract tests for the schedule-independent nightly gates fallback."""

from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import unittest
from unittest import mock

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

    def test_unknown_or_invalid_timestamps_fail_closed(self):
        with self.assertRaises(ValueError):
            fallback.is_due({"status": "completed", "createdAt": None}, self.NOW, self.INTERVAL)
        with self.assertRaises(ValueError):
            fallback.is_due(
                {"status": "completed", "createdAt": "2026-12-27T12:00:00"},
                self.NOW,
                self.INTERVAL,
            )
        with self.assertRaises(ValueError):
            fallback.is_due(self.run_at(self.NOW + timedelta(hours=1)), self.NOW, self.INTERVAL)
        with self.assertRaises(ValueError):
            fallback.is_due({"status": "", "createdAt": "2026-12-27T12:00:00Z"}, self.NOW, self.INTERVAL)

    def test_new_run_must_be_visible_and_is_not_an_old_id(self):
        runs = [
            {"databaseId": 3, "event": "workflow_dispatch"},
            {"databaseId": 2, "event": "push"},
        ]
        self.assertEqual(3, fallback.new_dispatched_run({1, 2}, runs)["databaseId"])
        self.assertIsNone(fallback.new_dispatched_run({1, 2, 3}, runs))
        self.assertIsNone(
            fallback.new_dispatched_run(
                {1},
                [{"databaseId": 2, "event": "push"}],
            )
        )

    def test_claim_tag_ref_is_utc_daily_and_idempotent(self):
        self.assertEqual(
            "refs/tags/ci-nightly-gates/g0-gate/2026-12-28",
            fallback.claim_tag_ref("g0-gate.yml", self.NOW),
        )
        self.assertEqual(
            "refs/tags/ci-nightly-gates/mode-verification/2026-12-28",
            fallback.claim_tag_ref("mode-verification.yml", self.NOW),
        )
        with self.assertRaises(ValueError):
            fallback.claim_tag("cueikusuta/agricola-re-ai", "g0-gate.yml", self.NOW, "bad-sha")

    def test_workflow_uses_main_rust_ci_and_dispatch_permissions(self):
        content = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn('workflows: ["Rust CI"]', content)
        self.assertIn("branches: [main]", content)
        self.assertIn("types: [completed]", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertIn("  contents: write", content)
        self.assertIn("  actions: write", content)
        self.assertIn("github.event.workflow_run.event == 'push'", content)
        self.assertIn("github.event.workflow_run.head_branch == 'main'", content)
        self.assertIn("github.event.workflow_run.conclusion == 'success'", content)
        self.assertIn("TARGET_SHA:", content)
        self.assertIn("MIN_INTERVAL_SECONDS: 86400", content)
        self.assertIn("VERIFY_TIMEOUT_SECONDS: 45", content)
        self.assertNotIn("  schedule:", content)

    def test_ledger_daily_check_counts_dispatch_and_schedule(self):
        self.assertEqual(
            ("workflow_dispatch", "schedule"),
            fallback.EVENT_FILTERS.get("ledger-daily-check.yml"),
        )
        self.assertEqual(
            ("workflow_dispatch", "schedule"),
            fallback.EVENT_FILTERS.get("web-e2e.yml"),
        )
        calls = []

        def fake_run(command, **kwargs):
            calls.append(command)
            event = command[command.index("--event") + 1] if "--event" in command else "push"
            rows = {
                "workflow_dispatch": [
                    {"databaseId": 2, "createdAt": "2026-12-27T07:00:00Z", "status": "completed", "conclusion": "success", "event": "workflow_dispatch"},
                ],
                "schedule": [
                    {"databaseId": 3, "createdAt": "2026-12-26T07:00:00Z", "status": "completed", "conclusion": "success", "event": "schedule"},
                ],
            }.get(event, [])
            return mock.Mock(stdout=json.dumps(rows))

        with mock.patch.object(fallback.subprocess, "run", side_effect=fake_run):
            runs = fallback.latest_runs("o/r", "ledger-daily-check.yml")
        self.assertEqual([2, 3], [run["databaseId"] for run in runs])
        self.assertEqual(
            {"workflow_dispatch", "schedule"},
            {c[c.index("--event") + 1] for c in calls},
        )

    def test_more_than_twenty_push_runs_still_finds_the_old_dispatch(self):
        def fake_run(command, **kwargs):
            event = command[command.index("--event") + 1]
            if event == "workflow_dispatch":
                return mock.Mock(stdout=json.dumps([
                    {"databaseId": 9, "createdAt": "2026-12-27T07:00:00Z", "status": "completed", "conclusion": "success", "event": "workflow_dispatch"},
                ]))
            return mock.Mock(stdout=json.dumps([]))

        with mock.patch.object(fallback.subprocess, "run", side_effect=fake_run):
            runs = fallback.latest_runs("o/r", "web-e2e.yml")
        self.assertEqual([9], [run["databaseId"] for run in runs])

    def test_active_main_run_blocks_a_second_dispatch(self):
        active = mock.Mock(stdout=json.dumps([
            {"databaseId": 4, "createdAt": "2026-12-28T07:00:00Z", "status": "in_progress", "conclusion": None, "event": "push"},
        ]))
        done = mock.Mock(stdout=json.dumps([
            {"databaseId": 4, "createdAt": "2026-12-28T07:00:00Z", "status": "completed", "conclusion": "success", "event": "push"},
        ]))
        with mock.patch.object(fallback.subprocess, "run", return_value=active):
            self.assertTrue(fallback.has_active_run("o/r", "web-e2e.yml"))
        with mock.patch.object(fallback.subprocess, "run", return_value=done):
            self.assertFalse(fallback.has_active_run("o/r", "web-e2e.yml"))

    def test_dispatcher_targets_both_heavy_gates(self):
        self.assertEqual(
            ("g0-gate.yml", "mode-verification.yml", "ledger-daily-check.yml", "web-e2e.yml"),
            fallback.WORKFLOW_FILES,
        )
        self.assertEqual(86400, fallback.DEFAULT_MIN_INTERVAL_SECONDS)


if __name__ == "__main__":
    unittest.main()
