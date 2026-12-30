"""Fail-closed scoped evaluation for sync_card_ledger.py --cards."""
import contextlib
import csv
import importlib.util
import io
import json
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

    def test_report_with_cards_is_allowed_and_read_only(self):
        rows = [{"card_id": "A001", "implementation_status": "in_progress"}]
        self.assertEqual(_run_main(["--report", "--cards", "A001"], rows), 0)

    def test_report_json_emits_normalized_entries(self):
        rows = [{"card_id": "A001", "implementation_status": "in_progress"}]
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = _run_main(["--report", "--json"], rows)
        self.assertEqual(rc, 0)
        payload = json.loads(out.getvalue())
        self.assertEqual(
            payload["ledger"],
            [{"card_id": "A001", "before": "in_progress", "after": "not_started"}],
        )
        self.assertEqual(payload["spec"], [])
        self.assertEqual(payload["review_queue"], 0)

    def test_json_requires_report_mode(self):
        rows = [{"card_id": "A001", "implementation_status": "in_progress"}]
        with self.assertRaises(SystemExit) as raised:
            _run_main(["--check", "--json"], rows)
        self.assertEqual(raised.exception.code, 2)

    def test_cards_rejected_with_non_sync_modes(self):
        cases = [
            ["--self-test", "--cards", ""],
            ["--verify-generated-commit", "a" * 40, "--cards", "A001"],
            ["--verify-generated-pr-body", "body.md", "--cards", "A001"],
            ["--sign-generated-pr-body", "body.md", "--cards", "A001"],
            ["--generated-pr-body-head", "body.md", "a" * 40, "--cards", "A001"],
        ]
        for args in cases:
            with self.subTest(args=args):
                with self.assertRaises(SystemExit) as raised:
                    module.main(args)
                self.assertEqual(raised.exception.code, 2)

    def _write_fixture(self, base: Path):
        ledger = base / "ledger.csv"
        ledger.write_text(
            "card_id,implementation_status\nA001,in_progress\nB002,in_progress\n",
            encoding="utf-8",
        )
        specs = base / "specs"
        specs.mkdir()
        for card_id in ("A001", "B002"):
            (specs / f"{card_id}.json").write_text(
                json.dumps({"review": {"implementation_status": "in_progress", "status": "bga_checked"}}),
                encoding="utf-8",
            )
        return ledger, specs

    def test_write_scope_only_updates_selected_card_files(self):
        real_load_ledger = module.load_ledger
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            ledger, specs = self._write_fixture(base)
            before_b002 = (specs / "B002.json").read_bytes()
            patches = _patches([])[:4]
            with patches[0], patches[1], patches[2], patches[3], \
                    mock.patch.object(module, "LEDGER", ledger), \
                    mock.patch.object(module, "SPECS_DIR", specs), \
                    mock.patch.object(module, "load_ledger", side_effect=lambda: real_load_ledger(ledger)):
                self.assertEqual(module.main(["--cards", "A001"]), 0)
            written = list(csv.DictReader(io.StringIO(ledger.read_text(encoding="utf-8"))))
            self.assertEqual(
                {row["card_id"]: row["implementation_status"] for row in written},
                {"A001": "not_started", "B002": "in_progress"},
            )
            self.assertEqual(
                json.loads((specs / "A001.json").read_text(encoding="utf-8"))["review"]["implementation_status"],
                "not_started",
            )
            self.assertEqual((specs / "B002.json").read_bytes(), before_b002)

    def test_invalid_scope_leaves_files_unchanged(self):
        real_load_ledger = module.load_ledger
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            ledger, specs = self._write_fixture(base)
            before = {
                "ledger": ledger.read_bytes(),
                "A001": (specs / "A001.json").read_bytes(),
                "B002": (specs / "B002.json").read_bytes(),
            }
            patches = _patches([])[:4]
            with patches[0], patches[1], patches[2], patches[3], \
                    mock.patch.object(module, "LEDGER", ledger), \
                    mock.patch.object(module, "SPECS_DIR", specs), \
                    mock.patch.object(module, "load_ledger", side_effect=lambda: real_load_ledger(ledger)):
                self.assertEqual(module.main(["--cards", "ZZZ"]), 2)
            self.assertEqual(ledger.read_bytes(), before["ledger"])
            self.assertEqual((specs / "A001.json").read_bytes(), before["A001"])
            self.assertEqual((specs / "B002.json").read_bytes(), before["B002"])


if __name__ == "__main__":
    unittest.main()
