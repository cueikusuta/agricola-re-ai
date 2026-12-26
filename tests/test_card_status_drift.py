"""scripts/card_status_drift.py の乖離判定の単体テスト。"""
from __future__ import annotations

from collections import defaultdict
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts import card_status_drift as drift  # noqa: E402
from scripts import check_bga_card_status_consistency as checker  # noqa: E402


def fixture_index(defined=(), tested=()) -> checker.SourceIndex:
    source = checker.SourceIndex.__new__(checker.SourceIndex)
    source.defined = defaultdict(list, {card_id: ["src/cards/x.rs"] for card_id in defined})
    source.tested = defaultdict(list, {card_id: ["tests/x.rs::fixture"] for card_id in tested})
    return source


def fixture_spec(card_id: str, status: str) -> dict:
    return {"card_id": card_id, "review": {"implementation_status": status}}


class DriftReportTest(unittest.TestCase):
    def test_reports_code_ahead_of_ledger(self):
        report = drift.drift_report(
            [
                {"card_id": "A001", "implementation_status": "not_started"},
                {"card_id": "A002", "implementation_status": "implemented"},
            ],
            {
                "A001": fixture_spec("A001", "not_started"),
                "A002": fixture_spec("A002", "implemented"),
            },
            fixture_index(["A001", "A002"], ["A001"]),
        )
        self.assertEqual(report["drifted"], 1)
        self.assertEqual(report["transitions"], {"not_started->tested": 1})
        self.assertEqual(report["cards"][0]["card_id"], "A001")
        self.assertEqual(report["cards"][0]["certified"], "tested")

    def test_matching_records_are_not_drift(self):
        report = drift.drift_report(
            [{"card_id": "A001", "implementation_status": "tested"}],
            {"A001": fixture_spec("A001", "tested")},
            fixture_index(["A001"], ["A001"]),
        )
        self.assertEqual(report["drifted"], 0)
        self.assertEqual(report["transitions"], {})

    def test_ledger_ahead_is_left_to_the_blocking_check(self):
        report = drift.drift_report(
            [{"card_id": "A001", "implementation_status": "tested"}],
            {"A001": fixture_spec("A001", "tested")},
            fixture_index(),
        )
        self.assertEqual(report["drifted"], 0)

    def test_skips_unknown_status_and_missing_spec(self):
        report = drift.drift_report(
            [
                {"card_id": "A001", "implementation_status": "done"},
                {"card_id": "A002", "implementation_status": "not_started"},
            ],
            {"A001": fixture_spec("A001", "done")},
            fixture_index(["A001"], ["A001"]),
        )
        self.assertEqual(report["drifted"], 0)

    def test_summary_lines_name_the_count_and_sample(self):
        report = drift.drift_report(
            [{"card_id": "A001", "implementation_status": "not_started"}],
            {"A001": fixture_spec("A001", "not_started")},
            fixture_index(["A001"], ["A001"]),
        )
        lines = drift.summary_lines(report)
        self.assertIn("1 / 1", lines[0])
        self.assertIn("A001(not_started→tested)", lines[-1])


if __name__ == "__main__":
    unittest.main()
