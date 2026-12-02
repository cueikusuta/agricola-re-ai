"""Guards for ``scripts/audit_impl_status_crosscheck.py``.

The audit is only reproducible while three invariants hold: the ledger and the
spec snapshots describe the same 840 card ids, every card the ledger calls
``implemented`` is defined in a production card pool, and the classification
labels stay distinct.  A drift in any of them would silently change the report
this script is used to produce.
"""
from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "audit_impl_status_crosscheck.py"


def load_audit():
    spec = importlib.util.spec_from_file_location("audit_impl_status_crosscheck", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class AuditCrosscheckTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.audit = load_audit()
        cls.ledger = cls.audit.load_ledger()
        cls.specs = cls.audit.load_specs()
        cls.definitions = cls.audit.production_definitions()

    def test_ledger_and_specs_cover_the_same_ids(self) -> None:
        self.assertEqual(len(self.ledger), 840)
        self.assertEqual(len(self.specs), 840)
        self.assertEqual(set(self.ledger), set(self.specs))

    def test_ledger_implemented_cards_are_defined_in_code(self) -> None:
        implemented = sorted(
            card_id for card_id, status in self.ledger.items() if status == "implemented"
        )
        self.assertTrue(implemented)
        missing = [card_id for card_id in implemented if card_id not in self.definitions]
        self.assertEqual(missing, [], f"ledger implemented without a code definition: {missing}")

    def test_definition_sites_are_file_and_line(self) -> None:
        for sites in self.definitions.values():
            for site in sites:
                file_name, _, line = site.partition(":")
                self.assertTrue(file_name.endswith(".rs"), site)
                self.assertTrue(line.isdigit(), site)

    def test_category_labels_are_distinct(self) -> None:
        self.assertEqual(self.audit.category("implemented", "not_started"), "ledger_only")
        self.assertEqual(self.audit.category("not_started", "implemented"), "spec_only")
        for spec_status in ("tested", "in_progress", "not_started"):
            self.assertEqual(self.audit.category("not_started", spec_status), "other")
        self.assertEqual(self.audit.category("not_started", "tested"), "other")

    def test_exclusion_rules(self) -> None:
        self.assertIn("Named conflict", self.audit.excluded("A005", "implemented", "partial", True))
        self.assertIn(
            "ledger not_started",
            self.audit.excluded("A001", "not_started", "bga_checked", True),
        )
        self.assertIn(
            "review.status in_progress",
            self.audit.excluded("A001", "not_started", "in_progress", False),
        )
        self.assertEqual(self.audit.excluded("A001", "implemented", "bga_checked", True), "")


if __name__ == "__main__":
    unittest.main()
