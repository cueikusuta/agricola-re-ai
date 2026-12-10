"""Regression tests for the cost gate in validate_bga_card_specs.py.

These tests verify that the validation correctly enforces:
- Free cards (base cost "none") must have empty spec cost []
- Paid cards (base cost "good:amount;...") must match exactly
- Unknown base cost ("unknown") skips validation (preserves existing behavior)
- None spec cost is skipped (preserves existing behavior for unresolved cards)
"""
from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import sys
import unittest
from pathlib import Path


class CostGateIntegrationTests(unittest.TestCase):
    """Integration tests for the cost validation gate using real data + temp modifications."""

    def setUp(self) -> None:
        self.root = Path(__file__).resolve().parents[1]
        self.specs_dir = self.root / "data" / "bga-card-specs"
        self.tests_dir = self.root / "data" / "bga-card-tests"
        self.base_ledger = self.root / "data" / "bga-card-base-ledger.csv"

    def _run_validator(self, root=None) -> tuple[int, str]:
        """Run the validator and return (exit_code, stdout)."""
        root = root or self.root
        result = subprocess.run(
            [sys.executable, str(root / "scripts" / "validate_bga_card_specs.py")],
            capture_output=True,
            text=True,
            cwd=root,
        )
        return result.returncode, result.stdout + result.stderr

    def _validate_cost(self, card_id, cost):
        """Validate one changed spec against the real ledgers in a private fixture."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for relative in (
                "scripts/validate_bga_card_specs.py", "scripts/validate_json_schema.py",
                "schemas/bga-card-spec.schema.json", "schemas/bga-card-test.schema.json",
                "docs/card-catalog-ae-preliminary.csv", "data/bga-card-base-ledger.csv",
            ):
                destination = root / relative
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(self.root / relative, destination)

            filename = f"{card_id}.json"
            contract = self.tests_dir / filename
            if contract.exists():
                (root / "data/bga-card-tests").mkdir()
                shutil.copyfile(contract, root / "data/bga-card-tests" / filename)
            spec = json.loads((self.specs_dir / filename).read_text(encoding="utf-8"))
            spec["play"]["cost"] = cost
            specs = root / "data/bga-card-specs"
            specs.mkdir()
            (specs / filename).write_text(json.dumps(spec, ensure_ascii=False), encoding="utf-8")
            return self._run_validator(root)

    def test_existing_specs_all_pass(self) -> None:
        """All existing 527 specs should pass validation."""
        exit_code, output = self._run_validator()
        self.assertEqual(exit_code, 0, f"Existing specs should pass: {output}")
        # Verify no errors in output
        import json as json_lib
        result = json_lib.loads(output)
        self.assertEqual(result["errors"], [])

    def test_free_card_with_wrong_cost_fails(self) -> None:
        """Free card (base cost 'none') with non-empty spec cost must fail."""
        # Find a free card (cost == "none") that has a spec
        free_cards = []
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            reader = csv.DictReader(f)
            for row in reader:
                if row["cost"] == "none" and (self.specs_dir / f"{row['card_id']}.json").exists():
                    free_cards.append(row["card_id"])
        self.assertTrue(free_cards, "Should have at least one free card with spec")

        card_id = free_cards[0]  # e.g., A088
        exit_code, output = self._validate_cost(card_id, [{"good": "stone", "amount": 99}])
        self.assertNotEqual(exit_code, 0, "Free card with wrong cost should fail")
        self.assertIn("cost differs from the base ledger", output)

    def test_free_card_with_empty_cost_passes(self) -> None:
        """Free card with correct empty cost should pass (baseline)."""
        exit_code, output = self._run_validator()
        self.assertEqual(exit_code, 0, "Baseline validation should pass")

    def test_paid_card_with_wrong_cost_fails(self) -> None:
        """Paid card with non-matching spec cost must fail."""
        # Find a paid card (cost != "none" and != "unknown") that has a spec
        paid_cards = []
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            reader = csv.DictReader(f)
            for row in reader:
                if row["cost"] not in ("none", "unknown") and (self.specs_dir / f"{row['card_id']}.json").exists():
                    paid_cards.append((row["card_id"], row["cost"]))
        self.assertTrue(paid_cards, "Should have at least one paid card with spec")

        card_id, base_cost = paid_cards[0]
        # Create a wrong cost (different good)
        wrong_cost = [{"good": "stone", "amount": 99}]
        exit_code, output = self._validate_cost(card_id, wrong_cost)
        self.assertNotEqual(exit_code, 0, f"Paid card {card_id} with wrong cost should fail")
        self.assertIn("cost differs from the base ledger", output)

    def test_paid_card_with_wrong_amount_fails(self) -> None:
        """Paid card with correct good but wrong amount must fail."""
        paid_cards = []
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            reader = csv.DictReader(f)
            for row in reader:
                if row["cost"] not in ("none", "unknown") and (self.specs_dir / f"{row['card_id']}.json").exists():
                    # Parse base cost to get the good
                    parts = row["cost"].split(";")
                    first_good = parts[0].split(":")[0]
                    paid_cards.append((row["card_id"], first_good))
                    break  # just need one
        self.assertTrue(paid_cards, "Should have at least one paid card with spec")

        card_id, good = paid_cards[0]
        # Use same good but wrong amount (99 instead of actual)
        wrong_cost = [{"good": good, "amount": 99}]
        exit_code, output = self._validate_cost(card_id, wrong_cost)
        self.assertNotEqual(exit_code, 0, f"Paid card {card_id} with wrong amount should fail")
        self.assertIn("cost differs from the base ledger", output)

    def test_unknown_base_cost_skips_validation(self) -> None:
        """Base cost 'unknown' must skip validation (any spec cost passes)."""
        # Find a card with base cost "unknown" that has a spec
        unknown_cards = []
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            reader = csv.DictReader(f)
            for row in reader:
                if row["cost"] == "unknown" and (self.specs_dir / f"{row['card_id']}.json").exists():
                    unknown_cards.append(row["card_id"])
        if not unknown_cards:
            self.skipTest("No cards with base cost 'unknown' have specs")

        card_id = unknown_cards[0]
        exit_code, output = self._validate_cost(card_id, [{"good": "stone", "amount": 99}])
        self.assertEqual(exit_code, 0, f"Unknown base cost should skip validation for {card_id}")

    def test_none_spec_cost_skips_validation(self) -> None:
        """Spec cost None must skip validation (preserves existing behavior)."""
        # Find any card with a spec
        cards_with_specs = list(self.specs_dir.glob("*.json"))
        self.assertTrue(cards_with_specs, "Should have specs")
        card_id = cards_with_specs[0].stem

        exit_code, output = self._validate_cost(card_id, None)
        result = json.loads(output)
        cost_errors = [e for e in result["errors"] if "cost differs from the base ledger" in e]
        self.assertEqual(cost_errors, [])


    def test_play_action_mismatch_fails(self) -> None:
        """A spec may not re-label the ledger's play action.

        Regression for the multi_type conflict: D025 魔女の踊り場 is
        ``action: special`` in ``data/bga-card-base-ledger.csv`` (a
        field / occupation / oven multi-role card, playable only via the
        minor-improvement action). A Phase 3 candidate spec wrote
        ``play.action: minor_improvement`` and passed the snapshot gate,
        because the gate compared identity, cost and points but never the
        action column. Pin the action so that regression is caught here.
        """
        card_id = "D025"
        spec_path = self.specs_dir / f"{card_id}.json"
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            rows = {row["card_id"]: row for row in csv.DictReader(f)}
        self.assertEqual(rows[card_id]["action"], "special")

        # Restore the exact committed bytes: re-serializing would silently
        # rewrite the file (trailing newline, key order) as a test side effect.
        original_text = spec_path.read_text(encoding="utf-8")
        modified = json.loads(original_text)
        modified["play"]["action"] = "minor_improvement"
        with spec_path.open("w", encoding="utf-8") as f:
            json.dump(modified, f, ensure_ascii=False, indent=2)
        try:
            exit_code, output = self._run_validator()
            self.assertNotEqual(exit_code, 0, "action re-labelling must fail the gate")
            self.assertIn("play.action differs from the base ledger", output)
        finally:
            spec_path.write_text(original_text, encoding="utf-8")

    def test_every_committed_spec_matches_the_ledger_action(self) -> None:
        """Baseline: all 840 committed specs already agree with the ledger."""
        with self.base_ledger.open(encoding="utf-8-sig", newline="") as f:
            import csv
            rows = {row["card_id"]: row for row in csv.DictReader(f)}
        mismatches = []
        for path in sorted(self.specs_dir.glob("*.json")):
            spec = json.loads(path.read_text(encoding="utf-8"))
            ledger_action = rows[spec["card_id"]]["action"]
            if spec["play"]["action"] != ledger_action:
                mismatches.append((spec["card_id"], spec["play"]["action"], ledger_action))
        self.assertEqual(mismatches, [], "spec play.action must equal the base ledger action")

if __name__ == "__main__":
    unittest.main()
