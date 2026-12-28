"""Fail-closed scoped evaluation for sync_card_ledger.py --cards."""
import csv
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("sync_card_ledger_scope_test", ROOT / "scripts" / "sync_card_ledger.py")
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class FakeIndex:
    tested = set()
    defined = set()


def _patches(rows):
    def fake_ledger():
        return ["card_id", "implementation_status"], [dict(row) for row in rows], "\n"

    def fake_specs():
        return {
            row["card_id"]: (Path(f"{row['card_id']}.json"), b'{"review": {}}', "not_started")
            for row in rows
        }

    return [
        mock.patch.object(module, "collect_sources", return_value=[]),
        mock.patch.object(module, "index_cards", return_value=({}, None)),
        mock.patch.object(module, "parse_unwired_rule", return_value=(set(), set(), set(), set())),
        mock.patch.object(module, "SourceIndex", FakeIndex),
        mock.patch.object(module, "load_ledger", side_effect=fake_ledger),
        mock.patch.object(module, "load_spec_statuses", side_effect=fake_specs),
    ]


def _run_main(args, rows):
    patches = _patches(rows)
    with patches[0], patches[1], patches[2], patches[3], patches[4], patches[5]:
        return module.main(args)


class SyncCardLedgerScopeTests(unittest.TestCase):
    def test_empty_duplicate_and_unknown_card_ids_fail_closed(self):
        rows = [
            {"card_id": "A001", "implementation_status": "not_started"},
            {"card_id": "B002", "implementation_status": "not_started"},
        ]
        for args in (
            ["--check", "--cards", ""],
            ["--check", "--cards", "A001,A001"],
            ["--check", "--cards", "A001", "--cards", "A001"],
            ["--check", "--cards", "ZZZ"],
        ):
            with self.subTest(args=args):
                self.assertEqual(_run_main(args, rows), 2)

    def test_check_scope_ignores_out_of_scope_drift(self):
        rows = [
            {"card_id": "A001", "implementation_status": "not_started"},
            {"card_id": "B002", "implementation_status": "in_progress"},
        ]
        self.assertEqual(_run_main(["--check", "--cards", "A001"], rows), 0)
        self.assertEqual(_run_main(["--check", "--cards", "B002"], rows), 1)
        self.assertEqual(_run_main(["--check"], rows), 1)

    def test_write_scope_only_updates_selected_card(self):
        rows = [
            {"card_id": "A001", "implementation_status": "in_progress"},
            {"card_id": "B002", "implementation_status": "in_progress"},
        ]
        patches = _patches(rows)
        with tempfile.TemporaryDirectory() as temp_dir:
            ledger = Path(temp_dir) / "ledger.csv"
            with patches[0], patches[1], patches[2], patches[3], patches[4], patches[5], \
                    mock.patch.object(module, "LEDGER", ledger):
                self.assertEqual(module.main(["--cards", "A001"]), 0)
            written = list(csv.DictReader(io.StringIO(ledger.read_text(encoding="utf-8"))))
            self.assertEqual({row["card_id"]: row["implementation_status"] for row in written},
                             {"A001": "not_started", "B002": "in_progress"})


if __name__ == "__main__":
    unittest.main()
