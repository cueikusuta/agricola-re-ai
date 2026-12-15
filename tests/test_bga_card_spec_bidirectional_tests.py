"""Regression tests for bidirectional test_case_ids validation in validate_bga_card_specs.py.

Verifies that when a card has a test contract file in data/bga-card-tests/<ID>.json:
- All existing specs pass bidirectional equality validation.
- An unreferenced (orphan) test case ID in the test file causes validation to fail.
- A missing test case ID referenced in spec.review.test_case_ids causes validation to fail.
"""
from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path


class BidirectionalTestCaseIdValidationTests(unittest.TestCase):
    """Integration tests for bidirectional spec <-> test case ID consistency."""

    def setUp(self) -> None:
        self.root = Path(__file__).resolve().parents[1]
        self.script = self.root / "scripts" / "validate_bga_card_specs.py"
        self.specs_dir = self.root / "data" / "bga-card-specs"
        self.tests_dir = self.root / "data" / "bga-card-tests"

    def _run_validator(self) -> tuple[int, str]:
        result = subprocess.run(
            [sys.executable, str(self.script)],
            capture_output=True,
            text=True,
            cwd=self.root,
        )
        return result.returncode, result.stdout + result.stderr

    def _find_card_with_test_file(self) -> tuple[str, list[str]]:
        for test_path in sorted(self.tests_dir.glob("*.json")):
            card_id = test_path.stem
            spec_path = self.specs_dir / f"{card_id}.json"
            if not spec_path.exists():
                continue
            spec = json.loads(spec_path.read_text(encoding="utf-8"))
            case_ids = spec["review"]["test_case_ids"]
            if case_ids:
                return card_id, list(case_ids)
        self.fail("Expected at least one card with both spec and test file")

    def test_existing_specs_pass_bidirectional_check(self) -> None:
        exit_code, output = self._run_validator()
        self.assertEqual(exit_code, 0, f"Existing specs should pass: {output}")
        payload = json.loads(output)
        self.assertEqual(payload["errors"], [])

    def test_unreferenced_test_case_fails_validation(self) -> None:
        card_id, case_ids = self._find_card_with_test_file()
        spec_path = self.specs_dir / f"{card_id}.json"
        original_text = spec_path.read_text(encoding="utf-8")
        try:
            modified = json.loads(original_text)
            dropped_id = case_ids[-1]
            modified["review"]["test_case_ids"] = case_ids[:-1]
            spec_path.write_text(
                json.dumps(modified, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )
            exit_code, output = self._run_validator()
            self.assertNotEqual(
                exit_code, 0, "Unreferenced test case ID must fail validation"
            )
            self.assertIn("unreferenced test cases in test file", output)
            self.assertIn(dropped_id, output)
        finally:
            spec_path.write_text(original_text, encoding="utf-8")

    def test_missing_referenced_test_case_fails_validation(self) -> None:
        card_id, case_ids = self._find_card_with_test_file()
        spec_path = self.specs_dir / f"{card_id}.json"
        original_text = spec_path.read_text(encoding="utf-8")
        try:
            modified = json.loads(original_text)
            modified["review"]["test_case_ids"] = case_ids + [
                f"{card_id}-nonexistent-case"
            ]
            spec_path.write_text(
                json.dumps(modified, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )
            exit_code, output = self._run_validator()
            self.assertNotEqual(
                exit_code, 0, "Missing referenced test case ID must fail validation"
            )
            self.assertIn("test case references are not present", output)
        finally:
            spec_path.write_text(original_text, encoding="utf-8")


if __name__ == "__main__":
    unittest.main()
