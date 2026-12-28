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
        cls.missing_card = cards[1][0] if len(cards) > 1 else None

        mutations: list[tuple[Path, str]] = []
        try:
            unreferenced_path = cls.specs_dir / f"{cls.unreferenced_card}.json"
            original_text = unreferenced_path.read_text(encoding="utf-8")
            mutations.append((unreferenced_path, original_text))
            modified = json.loads(original_text)
            cls.dropped_id = cls.unreferenced_cases[-1]
            modified["review"]["test_case_ids"] = cls.unreferenced_cases[:-1]
            unreferenced_path.write_text(
                json.dumps(modified, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )

            if cls.missing_card:
                missing_path = cls.specs_dir / f"{cls.missing_card}.json"
                missing_original = missing_path.read_text(encoding="utf-8")
                mutations.append((missing_path, missing_original))
                missing_spec = json.loads(missing_original)
                missing_spec["review"]["test_case_ids"] = list(
                    missing_spec["review"]["test_case_ids"]
                ) + [f"{cls.missing_card}-nonexistent-case"]
                missing_path.write_text(
                    json.dumps(missing_spec, ensure_ascii=False, indent=2) + "\n",
                    encoding="utf-8",
                )

            cls.invalid_run = cls._run_validator()
        finally:
            for path, original_text in reversed(mutations):
                path.write_text(original_text, encoding="utf-8")

    def test_existing_specs_pass_bidirectional_check(self) -> None:
        exit_code, output = self.baseline
        self.assertEqual(exit_code, 0, f"Existing specs should pass: {output}")
        payload = json.loads(output)
        self.assertEqual(payload["errors"], [])

    def test_unreferenced_test_case_fails_validation(self) -> None:
        exit_code, output = self.invalid_run
        self.assertNotEqual(exit_code, 0, "Unreferenced test case ID must fail validation")
        self.assertIn("unreferenced test cases in test file", output)
        self.assertIn(self.dropped_id, output)

    def test_missing_referenced_test_case_fails_validation(self) -> None:
        if self.missing_card is None:
            self.skipTest("Need at least two cards with specs and test files")
        exit_code, output = self.invalid_run
        self.assertNotEqual(exit_code, 0, "Missing referenced test case ID must fail validation")
        self.assertIn("test case references are not present", output)


if __name__ == "__main__":
    unittest.main()
