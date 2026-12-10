import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

from pr_brief import summarize_checks


class CheckSummaryTests(unittest.TestCase):
    def test_optional_checks_do_not_count_as_success(self):
        summary, notable = summarize_checks(
            [
                {"name": "rustfmt", "conclusion": "SKIPPED"},
                {"name": "cargo test", "conclusion": "NEUTRAL"},
            ]
        )

        self.assertEqual(summary, "P:0 F:0 W:0 S:1 N:1 | CI required: missing")
        self.assertEqual(notable, [])

    def test_reports_required_success_and_optional_failures(self):
        failed = {"name": "Python", "conclusion": "FAILURE"}
        summary, notable = summarize_checks(
            [{"context": "CI required", "state": "SUCCESS"}, failed]
        )

        self.assertEqual(summary, "P:1 F:1 W:0 S:0 N:0 | CI required: pass")
        self.assertEqual(notable, [failed])

    def test_pending_required_check_takes_priority_over_an_earlier_success(self):
        pending = {"name": "CI required", "status": "IN_PROGRESS"}
        summary, notable = summarize_checks(
            [{"name": "CI required", "conclusion": "SUCCESS"}, pending]
        )

        self.assertEqual(summary, "P:1 F:0 W:1 S:0 N:0 | CI required: pending")
        self.assertEqual(notable, [pending])

    def test_skipped_required_check_is_visible(self):
        skipped = {"name": "CI required", "conclusion": "SKIPPED"}
        summary, notable = summarize_checks([skipped])

        self.assertEqual(summary, "P:0 F:0 W:0 S:1 N:0 | CI required: skip")
        self.assertEqual(notable, [skipped])

    def test_empty_rollup_marks_required_check_missing(self):
        self.assertEqual(summarize_checks([]), ("none | CI required: missing", []))
