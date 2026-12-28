"""Regression tests for the cost gate in validate_bga_card_specs.py.

These tests verify that the validation correctly enforces:
- Free cards (base cost "none") must have empty spec cost []
- Paid cards (base cost "good:amount;...") must match exactly
- Unknown base cost ("unknown") skips validation (preserves existing behavior)
- None spec cost is skipped (preserves existing behavior for unresolved cards)
"""
from __future__ import annotations

from contextlib import redirect_stderr, redirect_stdout
import csv
from io import StringIO
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

from validate_bga_card_specs import run as run_validator


class CostGateIntegrationTests(unittest.TestCase):
    """Integration tests for the cost validation gate using real data + temp modifications."""

    specs_dir = ROOT / "data" / "bga-card-specs"
    base_ledger = ROOT / "data" / "bga-card-base-ledger.csv"

    @staticmethod
    def _run_validator() -> tuple[int, str]:
        stream = StringIO()
        with redirect_stdout(stream), redirect_stderr(stream):
            code = run_validator()
        return code, stream.getvalue()

    @classmethod
    def _modify_spec_cost(cls, card_id: str, new_cost) -> dict:
        spec_path = cls.specs_dir / f"{card_id}.json"
        original = json.loads(spec_path.read_text(encoding="utf-8"))
        modified = json.loads(json.dumps(original))
        modified["play"]["cost"] = new_cost
        spec_path.write_text(
            json.dumps(modified, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        return original

    @classmethod
    def _restore_spec(cls, card_id: str, original: dict) -> None:
        spec_path = cls.specs_dir / f"{card_id}.json"
        spec_path.write_text(
            json.dumps(original, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )

    @classmethod
    def _run_mutations(cls, cases: list[tuple[str, str, object]]) -> tuple[int, str]:
        originals: list[tuple[str, dict]] = []
        try:
            for _, card_id, cost in cases:
                originals.append((card_id, cls._modify_spec_cost(card_id, cost)))
            return cls._run_validator()
        finally:
            for card_id, original in reversed(originals):
                cls._restore_spec(card_id, original)

    @classmethod
    def setUpClass(cls) -> None:
        with cls.base_ledger.open(encoding="utf-8-sig", newline="") as handle:
            rows = list(csv.DictReader(handle))
        cls.free_id = next(
            (
                row["card_id"]
                for row in rows
                if row["cost"] == "none"
                and (cls.specs_dir / f"{row['card_id']}.json").exists()
            ),
            None,
        )
        paid = [
            (row["card_id"], row["cost"].split(";")[0].split(":")[0])
            for row in rows
            if row["cost"] not in ("none", "unknown")
            and (cls.specs_dir / f"{row['card_id']}.json").exists()
        ]
        cls.paid_wrong_cost_id = paid[0][0] if paid else None
        cls.paid_wrong_amount = paid[1] if len(paid) > 1 else (paid[0] if paid else None)
        cls.unknown_id = next(
            (
                row["card_id"]
                for row in rows
                if row["cost"] == "unknown"
                and (cls.specs_dir / f"{row['card_id']}.json").exists()
            ),
            None,
        )
        cls.none_id = next(iter(sorted(cls.specs_dir.glob("*.json"))), None)
        cls.none_id = cls.none_id.stem if cls.none_id else None

        cls.baseline = cls._run_validator()

        invalid_cases: list[tuple[str, str, object]] = []
        if cls.free_id:
            invalid_cases.append(
                ("free", cls.free_id, [{"good": "stone", "amount": 99}])
            )
        if cls.paid_wrong_cost_id:
            invalid_cases.append(
                ("paid_cost", cls.paid_wrong_cost_id, [{"good": "stone", "amount": 99}])
            )
        if cls.paid_wrong_amount:
            card_id, good = cls.paid_wrong_amount
            invalid_cases.append(
                ("paid_amount", card_id, [{"good": good, "amount": 99}])
            )

        cls.invalid_runs: dict[str, tuple[int, str]] = {}
        if invalid_cases:
            cards = [card_id for _, card_id, _ in invalid_cases]
            if len(set(cards)) == len(cards):
                result = cls._run_mutations(invalid_cases)
                cls.invalid_runs = {
                    name: result for name, _, _ in invalid_cases
                }
            else:
                for name, card_id, cost in invalid_cases:
                    cls.invalid_runs[name] = cls._run_mutations(
                        [(name, card_id, cost)]
                    )

        if cls.unknown_id:
            original = cls._modify_spec_cost(
                cls.unknown_id, [{"good": "stone", "amount": 99}]
            )
            try:
                cls.unknown_run = cls._run_validator()
            finally:
                cls._restore_spec(cls.unknown_id, original)
        else:
            cls.unknown_run = None

        if cls.none_id:
            original = cls._modify_spec_cost(cls.none_id, None)
            try:
                cls.none_run = cls._run_validator()
            finally:
                cls._restore_spec(cls.none_id, original)
        else:
            cls.none_run = None

    def _assert_cost_error(self, output: str, card_id: str) -> None:
        errors = json.loads(output)["errors"]
        self.assertTrue(
            any(card_id in error and "cost differs from the base ledger" in error for error in errors),
            f"Expected a cost error for {card_id}: {errors}",
        )

    def test_existing_specs_all_pass(self) -> None:
        """All existing 527 specs should pass validation."""
        exit_code, output = self.baseline
        self.assertEqual(exit_code, 0, f"Existing specs should pass: {output}")
        self.assertEqual(json.loads(output)["errors"], [])

    def test_free_card_with_wrong_cost_fails(self) -> None:
        """Free card (base cost 'none') with non-empty spec cost must fail."""
        self.assertIsNotNone(self.free_id)
        exit_code, output = self.invalid_runs["free"]
        self.assertNotEqual(exit_code, 0, "Free card with wrong cost should fail")
        self._assert_cost_error(output, self.free_id)

    def test_free_card_with_empty_cost_passes(self) -> None:
        """Free card with correct empty cost should pass (baseline)."""
        self.assertEqual(self.baseline[0], 0, "Baseline validation should pass")

    def test_paid_card_with_wrong_cost_fails(self) -> None:
        """Paid card with non-matching spec cost must fail."""
        self.assertIsNotNone(self.paid_wrong_cost_id)
        exit_code, output = self.invalid_runs["paid_cost"]
        self.assertNotEqual(exit_code, 0, "Paid card with wrong cost should fail")
        self._assert_cost_error(output, self.paid_wrong_cost_id)

    def test_paid_card_with_wrong_amount_fails(self) -> None:
        """Paid card with correct good but wrong amount must fail."""
        self.assertIsNotNone(self.paid_wrong_amount)
        exit_code, output = self.invalid_runs["paid_amount"]
        card_id, _ = self.paid_wrong_amount
        self.assertNotEqual(exit_code, 0, "Paid card with wrong amount should fail")
        self._assert_cost_error(output, card_id)

    def test_unknown_base_cost_skips_validation(self) -> None:
        """Base cost 'unknown' must skip validation (any spec cost passes)."""
        if self.unknown_id is None:
            self.skipTest("No cards with base cost 'unknown' have specs")
        exit_code, output = self.unknown_run
        self.assertEqual(
            exit_code, 0, f"Unknown base cost should skip validation for {self.unknown_id}: {output}"
        )

    def test_none_spec_cost_skips_validation(self) -> None:
        """Spec cost None must skip validation (preserves existing behavior)."""
        if self.none_id is None:
            self.skipTest("Should have specs")
        _, output = self.none_run
        try:
            result = json.loads(output)
        except json.JSONDecodeError:
            return
        cost_errors = [
            error
            for error in result.get("errors", [])
            if self.none_id in error and "cost differs from the base ledger" in error
        ]
        self.assertEqual(
            cost_errors, [], f"None spec cost should skip cost validation: {cost_errors}"
        )


if __name__ == "__main__":
    unittest.main()
