"""Regression tests for bidirectional test_case_ids validation in validate_bga_card_specs.py.

Verifies that when a card has a test contract file in data/bga-card-tests/<ID>.json:
- All existing specs pass bidirectional equality validation.
- An unreferenced (orphan) test case ID in the test file causes validation to fail.
- A missing test case ID referenced in spec.review.test_case_ids causes validation to fail.
"""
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

from validate_bga_card_specs import run as run_validator


class BidirectionalTestCaseIdValidationTests(unittest.TestCase):
    """Integration tests for bidirectional spec <-> test case ID consistency."""

    specs_dir = ROOT / "data" / "bga-card-specs"
    tests_dir = ROOT / "data" / "bga-card-tests"

    @staticmethod
    def _run_validator() -> tuple[int, str]:
        stream = StringIO()
        with redirect_stdout(stream), redirect_stderr(stream):
            code = run_validator()
        return code, stream.getvalue()

    @classmethod
    def _find_cards_with_test_files(cls) -> list[tuple[str, list[str]]]:
        found = []
        for test_path in sorted(cls.tests_dir.glob("*.json")):
            card_id = test_path.stem
            spec_path = cls.specs_dir / f"{card_id}.json"
            if not spec_path.exists():
                continue
            spec = json.loads(spec_path.read_text(encoding="utf-8"))
            case_ids = spec["review"]["test_case_ids"]
            if case_ids:
                found.append((card_id, list(case_ids)))
                if len(found) == 2:
                    break
        return found

    @classmethod
    def setUpClass(cls) -> None:
        cls.baseline = cls._run_validator()
        cards = cls._find_cards_with_test_files()
        if not cards:
            raise AssertionError("Expected at least one card with both spec and test file")
        cls.unreferenced_card, cls.unreferenced_cases = cards[0]
        cls.missing_card = cards[1][0] if len(cards) > 1 else cards[0][0]
        cls.dropped_id = cls.unreferenced_cases[-1]

        def run_mutations(mutations: list[tuple[Path, str]]) -> tuple[int, str]:
            originals: list[tuple[Path, str]] = []
            try:
                for path, text in mutations:
                    originals.append((path, path.read_text(encoding="utf-8")))
                    path.write_text(text, encoding="utf-8")
                return cls._run_validator()
            finally:
                for path, original in reversed(originals):
                    path.write_text(original, encoding="utf-8")

        unreferenced_path = cls.specs_dir / f"{cls.unreferenced_card}.json"
        unreferenced_spec = json.loads(unreferenced_path.read_text(encoding="utf-8"))
        unreferenced_spec["review"]["test_case_ids"] = cls.unreferenced_cases[:-1]
        unreferenced_text = json.dumps(unreferenced_spec, ensure_ascii=False, indent=2) + "\n"

        missing_path = cls.specs_dir / f"{cls.missing_card}.json"
        missing_spec = json.loads(missing_path.read_text(encoding="utf-8"))
        missing_spec["review"]["test_case_ids"] = list(
            missing_spec["review"]["test_case_ids"]
        ) + [f"{cls.missing_card}-nonexistent-case"]
        missing_text = json.dumps(missing_spec, ensure_ascii=False, indent=2) + "\n"

        if cls.unreferenced_card != cls.missing_card:
            cls.unreferenced_run = cls.missing_run = run_mutations(
                [(unreferenced_path, unreferenced_text), (missing_path, missing_text)]
            )
        else:
            cls.unreferenced_run = run_mutations([(unreferenced_path, unreferenced_text)])
            cls.missing_run = run_mutations([(missing_path, missing_text)])

    def test_existing_specs_pass_bidirectional_check(self) -> None:
        exit_code, output = self.baseline
        self.assertEqual(exit_code, 0, f"Existing specs should pass: {output}")
        payload = json.loads(output)
        self.assertEqual(payload["errors"], [])

    def test_unreferenced_test_case_fails_validation(self) -> None:
        exit_code, output = self.unreferenced_run
        self.assertNotEqual(exit_code, 0, "Unreferenced test case ID must fail validation")
        self.assertIn("unreferenced test cases in test file", output)
        self.assertIn(self.dropped_id, output)
        self.assertIn(self.unreferenced_card, output)

    def test_missing_referenced_test_case_fails_validation(self) -> None:
        exit_code, output = self.missing_run
        self.assertNotEqual(exit_code, 0, "Missing referenced test case ID must fail validation")
        self.assertIn("test case references are not present", output)
        self.assertIn(self.missing_card, output)


if __name__ == "__main__":
    unittest.main()
