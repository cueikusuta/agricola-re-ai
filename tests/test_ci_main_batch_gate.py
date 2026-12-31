"""Tests for the main push Rust CI 4-hour bucket gate."""

from datetime import datetime, timedelta, timezone
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

from scripts import ci_main_batch_gate as gate


class BucketTests(unittest.TestCase):
    def test_bucket_boundaries_use_utc_four_hour_slots(self):
        cases = [
            (0, 0, "2026-12-31T00"),
            (3, 59, "2026-12-31T00"),
            (4, 0, "2026-12-31T04"),
            (7, 30, "2026-12-31T04"),
            (8, 0, "2026-12-31T08"),
            (12, 0, "2026-12-31T12"),
            (16, 0, "2026-12-31T16"),
            (19, 59, "2026-12-31T16"),
            (20, 0, "2026-12-31T20"),
            (23, 59, "2026-12-31T20"),
        ]
        for hour, minute, expected in cases:
            now = datetime(2026, 12, 31, hour, minute, tzinfo=timezone.utc)
            self.assertEqual(expected, gate.bucket_name(now))

    def test_bucket_uses_utc_for_non_utc_input(self):
        tokyo = timezone(timedelta(hours=9))
        now = datetime(2026, 12, 31, 3, 0, tzinfo=tokyo)
        self.assertEqual("2026-12-30T16", gate.bucket_name(now))
        self.assertEqual("refs/tags/ci-main-batch/2026-12-30T16", gate.tag_ref(now))


class EvaluateTests(unittest.TestCase):
    NOW = datetime(2026, 12, 31, 12, 5, tzinfo=timezone.utc)

    def test_superseded_push_skips_without_claiming(self):
        claimed = []
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "b" * 40,
            lambda ref: claimed.append(ref) or "claimed",
        )
        self.assertFalse(due)
        self.assertIn("superseded", reason)
        self.assertEqual([], claimed)

    def test_first_push_in_bucket_claims_and_runs(self):
        claimed = []
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "a" * 40,
            lambda ref: claimed.append(ref) or "claimed",
        )
        self.assertTrue(due)
        self.assertIn("claimed", reason)
        self.assertEqual(["refs/tags/ci-main-batch/2026-12-31T12"], claimed)

    def test_existing_bucket_tag_skips(self):
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "a" * 40,
            lambda ref: "exists",
        )
        self.assertFalse(due)
        self.assertIn("already claimed", reason)

    def test_api_errors_fail_open_to_verify(self):
        def boom():
            raise RuntimeError("head lookup failed")

        due, reason = gate.evaluate("a" * 40, self.NOW, boom, lambda ref: "claimed")
        self.assertTrue(due)
        self.assertIn("head check failed", reason)

        def claim_boom(ref):
            raise RuntimeError("tag create failed")

        due, reason = gate.evaluate("a" * 40, self.NOW, lambda: "a" * 40, claim_boom)
        self.assertTrue(due)
        self.assertIn("bucket claim failed", reason)


class MainTests(unittest.TestCase):
    def test_missing_environment_fails_open_and_writes_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out.txt"
            env = {
                key: value
                for key, value in os.environ.items()
                if key
                not in (
                    "GITHUB_SHA",
                    "GITHUB_REPOSITORY",
                    "GH_TOKEN",
                    "GITHUB_TOKEN",
                    "GITHUB_OUTPUT",
                )
            }
            env["GITHUB_OUTPUT"] = str(out)
            env["GITHUB_SHA"] = "a" * 40
            result = subprocess.run(
                [sys.executable, "scripts/ci_main_batch_gate.py", "--now", "2026-12-31T12:05:00Z"],
                env=env,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            self.assertIn("due=true", result.stdout)
            self.assertIn("due=true", out.read_text(encoding="utf-8"))


class WorkflowContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = Path(".github/workflows/ci.yml").read_text(encoding="utf-8")

    def job_block(self, name):
        marker = f"\n  {name}:\n"
        start = self.workflow.index(marker) + len(marker)
        next_job = re.search(r"\n  [a-zA-Z0-9_-]+:\n", self.workflow[start:])
        end = start + next_job.start() if next_job else len(self.workflow)
        return self.workflow[start:end]

    def test_workflow_runs_gate_only_on_main_push_with_rust_changes(self):
        changes = self.job_block("changes")
        self.assertIn("run: python3 scripts/ci_main_batch_gate.py", changes)
        self.assertIn(
            "if: ${{ github.event_name == 'push' && github.ref == 'refs/heads/main' && (steps.filter.outputs.rust == 'true' || steps.special.outputs.embedded == 'true') }}",
            changes,
        )
        self.assertIn("main_verify_due: ${{ steps.main_batch.outputs.due || 'true' }}", changes)
        self.assertIn("contents: write", changes)

    def test_heavy_main_jobs_wait_for_batch_gate(self):
        for job in ("format-check", "lint", "test-unit"):
            self.assertIn("main_verify_due == 'true'", self.job_block(job))
        gate_block = self.job_block("gate")
        self.assertIn("MAIN_VERIFY_DUE: ${{ needs.changes.outputs.main_verify_due }}", gate_block)


if __name__ == "__main__":
    unittest.main()
