"""Tests for scripts/card_spec_diff.py."""

from __future__ import annotations

import contextlib
import csv
import io
import json
import tempfile
import unittest
from pathlib import Path

from scripts import card_spec_diff

LEDGER_FIELDS = [
    "card_id",
    "deck",
    "kind",
    "name_ja",
    "name_en",
    "action",
    "cost",
    "cost_alternative",
    "prerequisite",
    "printed_points",
    "ban",
    "base_2016",
    "bga_listed",
    "bga_playable",
    "eligible_2",
    "eligible_3",
    "eligible_4",
    "review_status",
    "implementation_status",
    "card_text",
]


def _ledger_row(card_id: str, **overrides: str) -> dict[str, str]:
    row = {
        "card_id": card_id,
        "deck": card_id[0],
        "kind": "minor_improvement",
        "name_ja": "テスト",
        "name_en": "Test Card",
        "action": "minor_improvement",
        "cost": "clay:1;reed:1",
        "cost_alternative": "none",
        "prerequisite": "none",
        "printed_points": "1",
        "ban": "none",
        "base_2016": "yes",
        "bga_listed": "yes",
        "bga_playable": "yes",
        "eligible_2": "yes",
        "eligible_3": "yes",
        "eligible_4": "yes",
        "review_status": "bga_checked",
        "implementation_status": "not_started",
        "card_text": "サンプル効果",
    }
    row.update(overrides)
    return row


def _spec_doc(card_id: str, **overrides: object) -> dict:
    doc: dict = {
        "schema_version": 1,
        "card_id": card_id,
        "identity": {
            "kind": "minor_improvement",
            "name_ja": "テスト",
            "name_en": "Test Card",
        },
        "bga": {
            "listed": "yes",
            "playable": "yes",
            "ban_status": "none",
            "base_2016": "yes",
            "eligibility": {"2": "yes", "3": "yes", "4": "yes"},
        },
        "play": {
            "action": "minor_improvement",
            "cost": [
                {"good": "reed", "amount": 1},
                {"good": "clay", "amount": 1},
            ],
            "prerequisites": [],
            "printed_points": 1,
        },
        "post_play": {"destination": "played_area"},
        "review": {
            "status": "bga_checked",
            "implementation_status": "not_started",
            "unresolved_fields": [],
            "notes": "ok",
        },
    }
    for key, val in overrides.items():
        if key in ("identity", "bga", "play", "review", "post_play") and isinstance(val, dict):
            doc[key].update(val)
        else:
            doc[key] = val
    return doc


def _write_fixture(root: Path, rows: list[dict[str, str]], specs: dict[str, dict]) -> tuple[Path, Path]:
    ledger = root / "ledger.csv"
    with ledger.open("w", encoding="utf-8", newline="") as fh:
        writer = csv.DictWriter(fh, fieldnames=LEDGER_FIELDS)
        writer.writeheader()
        writer.writerows(rows)
    specs_dir = root / "specs"
    specs_dir.mkdir()
    for cid, doc in specs.items():
        (specs_dir / f"{cid}.json").write_text(json.dumps(doc, ensure_ascii=False), encoding="utf-8")
    return ledger, specs_dir


def _run_cli(argv: list[str]) -> tuple[int, str, str]:
    out = io.StringIO()
    err = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        rc = card_spec_diff.main(argv)
    return rc, out.getvalue(), err.getvalue()


class CardSpecDiffTests(unittest.TestCase):
    def test_matching_card_order_independent_cost(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            ledger, specs = _write_fixture(
                Path(tmp),
                [_ledger_row("X001")],
                {"X001": _spec_doc("X001")},
            )
            rc, out, err = _run_cli(["x001", "--ledger", str(ledger), "--specs-dir", str(specs), "--check"])
            self.assertEqual(rc, 0, err)
            self.assertIn("=== X001:", out)
            self.assertIn("[OK]", out)

    def test_unknown_cost_with_cost_expr_matches(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            row = _ledger_row("X004", cost="unknown", cost_alternative="2 飯/1 小麦")
            doc = _spec_doc(
                "X004",
                play={
                    "cost": None,
                    "alternative_cost_notes": "2 飯/1 小麦",
                    "cost_expr": {"type": "one_of", "options": []},
                },
            )
            ledger, specs = _write_fixture(Path(tmp), [row], {"X004": doc})
            rc, out, _ = _run_cli(["X004", "--ledger", str(ledger), "--specs-dir", str(specs), "--check"])
            self.assertEqual(rc, 0)
            self.assertIn("spec.cost_expr", out)
            self.assertIn("spec.alternative_cost_notes", out)

    def test_detects_field_diffs_and_check_exits_one(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            row = _ledger_row(
                "X009",
                printed_points="2",
                cost="food:2",
                eligible_2="no",
                review_status="inventory_only",
                prerequisite="職業1",
            )
            doc = _spec_doc(
                "X009",
                play={"cost": [{"good": "food", "amount": 1}], "printed_points": 0, "prerequisites": []},
                bga={"eligibility": {"2": "yes", "3": "yes", "4": "yes"}},
                review={"status": "bga_checked"},
            )
            ledger, specs = _write_fixture(Path(tmp), [row], {"X009": doc})
            rc, out, _ = _run_cli(
                ["X009", "--ledger", str(ledger), "--specs-dir", str(specs), "--json", "--check"]
            )
            self.assertEqual(rc, 1)
            payload = json.loads(out)
            fields = {d["field"] for d in payload[0]["diffs"]}
            self.assertEqual(
                fields,
                {"printed_points", "cost", "eligible_2", "review_status", "prerequisite_presence"},
            )

    def test_missing_one_side_and_unknown_id(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            ledger, specs = _write_fixture(Path(tmp), [_ledger_row("X010")], {})
            rc, out, _ = _run_cli(
                ["X010", "--ledger", str(ledger), "--specs-dir", str(specs), "--only-diffs", "--check"]
            )
            self.assertEqual(rc, 1)
            self.assertIn("MISSING: spec", out)

            rc2, _, err2 = _run_cli(["Z999", "--ledger", str(ledger), "--specs-dir", str(specs)])
            self.assertEqual(rc2, 2)
            self.assertIn("Z999", err2)

    def test_only_diffs_output_and_multiple_ids(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            ledger, specs = _write_fixture(
                Path(tmp),
                [_ledger_row("X001"), _ledger_row("X002", printed_points="3")],
                {"X001": _spec_doc("X001"), "X002": _spec_doc("X002")},
            )
            rc, out, _ = _run_cli(
                ["X001", "X002", "--ledger", str(ledger), "--specs-dir", str(specs), "--only-diffs"]
            )
            self.assertEqual(rc, 0)
            self.assertIn("diffs: none", out)
            self.assertIn("printed_points", out)
            self.assertNotIn("post_play:", out)

    def test_smoke_on_repository_data(self) -> None:
        rc, out, err = _run_cli(["A001", "A002", "A004"])
        self.assertEqual(rc, 0, err)
        for cid in ("A001", "A002", "A004"):
            self.assertIn(f"=== {cid}:", out)


if __name__ == "__main__":
    unittest.main()
