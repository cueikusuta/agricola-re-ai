"""Per-card web/simulator test execution status fields."""
from __future__ import annotations

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

from check_card_test_status import (  # noqa: E402
    TEST_STATUSES,
    TEST_STATUS_FIELDS,
    check,
    simulator_test_evidence,
    web_test_evidence,
)
from sync_card_ledger import (  # noqa: E402
    status_only_csv,
    status_only_spec,
    TEST_STATUS_FIELDS as SYNC_FIELDS,
)
from validate_bga_card_specs import run as run_validator  # noqa: E402


def _fixture_row(card_id: str, web: str, simulator: str) -> dict:
    return {
        "card_id": card_id,
        "web_test_status": web,
        "simulator_test_status": simulator,
    }


def _fixture_spec(card_id: str, web: str, simulator: str) -> dict:
    return {
        "card_id": card_id,
        "review": {
            "web_test_status": web,
            "simulator_test_status": simulator,
        },
    }


class CardTestStatusFieldsTest(unittest.TestCase):
    def test_ledger_and_specs_carry_valid_matching_statuses(self) -> None:
        import csv

        with (ROOT / "data" / "bga-card-base-ledger.csv").open(
            encoding="utf-8", newline=""
        ) as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual(len(rows), 840)
        specs = {}
        for path in (ROOT / "data" / "bga-card-specs").glob("*.json"):
            spec = json.loads(path.read_text(encoding="utf-8"))
            specs[spec["card_id"]] = spec
        for row in rows:
            for field in TEST_STATUS_FIELDS:
                self.assertIn(row[field], TEST_STATUSES, row["card_id"])
                self.assertEqual(
                    row[field],
                    specs[row["card_id"]]["review"][field],
                    row["card_id"],
                )

    def test_validator_accepts_current_records(self) -> None:
        stream = StringIO()
        with redirect_stdout(stream), redirect_stderr(stream):
            code = run_validator()
        self.assertEqual(code, 0, stream.getvalue())
        payload = json.loads(stream.getvalue())
        self.assertEqual(payload["errors"], [])
        for field in TEST_STATUS_FIELDS:
            self.assertEqual(
                payload["base_test_status"][field],
                payload["spec_by_test_status"][field],
            )

    def test_only_evidence_backed_cards_are_passed(self) -> None:
        import csv

        with (ROOT / "data" / "bga-card-base-ledger.csv").open(
            encoding="utf-8", newline=""
        ) as handle:
            rows = list(csv.DictReader(handle))
        specs = {
            row["card_id"]: _fixture_spec(
                row["card_id"], row["web_test_status"], row["simulator_test_status"]
            )
            for row in rows
        }
        result = check(
            rows,
            specs,
            web_evidence=web_test_evidence(),
            simulator_evidence=simulator_test_evidence(),
        )
        self.assertEqual(result["errors"], [])
        passed_web = {row["card_id"] for row in rows if row["web_test_status"] == "passed"}
        self.assertTrue(passed_web <= web_test_evidence())
        passed_sim = {
            row["card_id"] for row in rows if row["simulator_test_status"] == "passed"
        }
        self.assertTrue(passed_sim <= simulator_test_evidence())


class CardTestStatusValidationTest(unittest.TestCase):
    def test_invalid_values_fail(self) -> None:
        rows = [_fixture_row("A001", "unknown", "not_run")]
        specs = {"A001": _fixture_spec("A001", "unknown", "not_run")}
        result = check(rows, specs, web_evidence=set(), simulator_evidence=set())
        self.assertTrue(any("invalid ledger web_test_status" in e for e in result["errors"]))
        self.assertTrue(any("invalid spec web_test_status" in e for e in result["errors"]))

    def test_ledger_and_spec_must_agree(self) -> None:
        rows = [_fixture_row("A001", "not_run", "not_run")]
        specs = {"A001": _fixture_spec("A001", "passed", "not_run")}
        result = check(rows, specs, web_evidence={"A001"}, simulator_evidence=set())
        self.assertTrue(
            any("ledger web_test_status is 'not_run'" in e for e in result["errors"])
        )

    def test_passed_requires_evidence(self) -> None:
        rows = [_fixture_row("A001", "passed", "passed")]
        specs = {"A001": _fixture_spec("A001", "passed", "passed")}
        result = check(rows, specs, web_evidence=set(), simulator_evidence=set())
        messages = "\n".join(result["errors"])
        self.assertIn("passed without web_test_status evidence", messages)
        self.assertIn("passed without simulator_test_status evidence", messages)

    def test_passed_with_evidence_and_other_vocabulary_accept(self) -> None:
        rows = [_fixture_row("A001", "passed", "failed")]
        specs = {"A001": _fixture_spec("A001", "passed", "failed")}
        result = check(rows, specs, web_evidence={"A001"}, simulator_evidence=set())
        self.assertEqual(result["errors"], [])


class CardTestStatusSyncTest(unittest.TestCase):
    def test_status_only_spec_allows_test_status_changes(self) -> None:
        before = (
            b'{"review":{"implementation_status":"tested",'
            b'"web_test_status":"not_run","simulator_test_status":"not_run"}}'
        )
        after = before.replace(b'"web_test_status":"not_run"', b'"web_test_status":"passed"')
        self.assertTrue(status_only_spec(before, after))
        self.assertFalse(status_only_spec(before, before))

    def test_status_only_csv_allows_test_status_changes(self) -> None:
        before = (
            b"card_id,implementation_status,web_test_status,simulator_test_status,name\n"
            b"A001,tested,not_run,not_run,foo\n"
        )
        after = before.replace(b",not_run,not_run,", b",passed,not_run,")
        self.assertTrue(status_only_csv(before, after))
        self.assertFalse(status_only_csv(before, before))
        renamed = after.replace(b"foo", b"bar")
        self.assertFalse(status_only_csv(before, renamed))

    def test_sync_field_constants_match(self) -> None:
        self.assertEqual(tuple(SYNC_FIELDS), tuple(TEST_STATUS_FIELDS))


if __name__ == "__main__":
    unittest.main()
