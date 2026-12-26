"""Protected static status contracts must not be auto-updated."""
import unittest
from scripts.sync_card_ledger import preserve_status_contract


class StatusContractHold(unittest.TestCase):
    def test_c137_is_preserved_for_review(self):
        self.assertEqual(
            preserve_status_contract(
                "C137", "not_started", "not_started", "in_progress",
                "runtime_and_executed_test_evidence_unknown",
            ),
            ("not_started", "protected_status_contract"),
        )

    def test_unrelated_rows_keep_normal_synchronization(self):
        self.assertEqual(
            preserve_status_contract(
                "C138", "not_started", "not_started", "in_progress",
                "runtime_and_executed_test_evidence_unknown",
            ),
            ("in_progress", "runtime_and_executed_test_evidence_unknown"),
        )

    def test_conflicting_protected_contract_fails_closed(self):
        for ledger, spec in [("not_started", "in_progress"),
                             ("in_progress", "not_started"),
                             ("in_progress", "in_progress")]:
            with self.subTest(ledger=ledger, spec=spec):
                with self.assertRaisesRegex(ValueError, "c137.rs"):
                    preserve_status_contract(
                        "C137", ledger, spec, "in_progress", "explicit_hold",
                    )


if __name__ == "__main__":
    unittest.main()
