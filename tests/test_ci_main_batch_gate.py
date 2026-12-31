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

    def test_superseded_push_skips_without_lookup(self):
        looked_up = []
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "b" * 40,
            lambda ref: looked_up.append(ref) or False,
        )
        self.assertFalse(due)
        self.assertIn("superseded", reason)
        self.assertEqual([], looked_up)

    def test_unverified_bucket_runs_and_reports_ref(self):
        looked_up = []
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "a" * 40,
            lambda ref: looked_up.append(ref) or False,
        )
        self.assertTrue(due)
        self.assertIn("pending", reason)
        self.assertEqual(["refs/tags/ci-main-batch/2026-12-31T12"], looked_up)

    def test_verified_bucket_skips(self):
        due, reason = gate.evaluate(
            "a" * 40,
            self.NOW,
            lambda: "a" * 40,
            lambda ref: True,
        )
        self.assertFalse(due)
        self.assertIn("already verified", reason)

    def test_api_errors_fail_open_to_verify(self):
        def boom():
            raise RuntimeError("head lookup failed")

        due, reason = gate.evaluate("a" * 40, self.NOW, boom, lambda ref: False)
        self.assertTrue(due)
        self.assertIn("head check failed", reason)

        def lookup_boom(ref):
            raise RuntimeError("tag lookup failed")

        due, reason = gate.evaluate("a" * 40, self.NOW, lambda: "a" * 40, lookup_boom)
        self.assertTrue(due)
        self.assertIn("bucket lookup failed", reason)


class RecordTests(unittest.TestCase):
    def test_record_creates_tag_and_ignores_failures(self):
        created = []
        self.assertEqual("created", gate.record("refs/tags/ci-main-batch/x", "a" * 40, lambda r, s: created.append((r, s)) or "created"))
        self.assertEqual([("refs/tags/ci-main-batch/x", "a" * 40)], created)

        def fail(ref, sha):
            raise RuntimeError("api down")

        self.assertEqual("error", gate.record("refs/tags/ci-main-batch/x", "a" * 40, fail))
        self.assertEqual("skipped", gate.record("", "a" * 40, fail))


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
            text = out.read_text(encoding="utf-8")
            self.assertIn("due=true", text)
            self.assertIn("bucket_ref=refs/tags/ci-main-batch/2026-12-31T12", text)

    def test_record_mode_without_ref_exits_cleanly(self):
        result = subprocess.run(
            [sys.executable, "scripts/ci_main_batch_gate.py", "--record"],
            env={"PATH": os.environ.get("PATH", "")},
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(0, result.returncode, result.stderr)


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
        self.assertIn("main_batch_ref: ${{ steps.main_batch.outputs.bucket_ref }}", changes)
        self.assertNotIn("contents: write", changes)

    def test_heavy_main_jobs_wait_for_batch_gate(self):
        for job in ("lint", "test-unit"):
            self.assertIn("main_verify_due == 'true'", self.job_block(job))
        self.assertIn("steps.main_batch.outputs.due", self.job_block("changes"))
        gate_block = self.job_block("gate")
        self.assertIn("MAIN_VERIFY_DUE: ${{ needs.changes.outputs.main_verify_due }}", gate_block)

    def test_gate_records_bucket_tag_only_on_successful_main_verification(self):
        self.assertNotIn("\n  record-main-batch:\n", self.workflow)
        gate = self.job_block("gate")
        self.assertIn("permissions:\n      contents: write", gate)
        self.assertIn("name: Record main batch verification", gate)
        self.assertIn('if [[ "${MAIN_PUSH:-}" != true || "${RUST:-}" != true || "${MAIN_VERIFY_DUE:-}" != true ]]; then', gate)
        self.assertIn("gh api -X POST \"repos/$GITHUB_REPOSITORY/git/refs\"", gate)
        self.assertIn("MAIN_BATCH_REF: ${{ needs.changes.outputs.main_batch_ref }}", gate)


if __name__ == "__main__":
    unittest.main()
