"""Protected static status contracts must not be auto-updated."""
import contextlib
import io
import json
from pathlib import Path
import unittest
from unittest.mock import patch, Mock
from scripts import sync_card_ledger as sync_module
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


class StatusContractSyncIntegration(unittest.TestCase):
    def sync_two_rows(self, c137_status, *, report_only):
        rows = [
            {"card_id": "C137", "implementation_status": "not_started"},
            {"card_id": "C138", "implementation_status": "not_started"},
        ]
        specs = {}
        for card, status in [("C137", c137_status), ("C138", "not_started")]:
            specs[card] = (
                Mock(spec=Path),
                json.dumps({"review": {"implementation_status": status}}).encode(),
                status,
            )
        definitions = [
            {"card_id": card, "in_default_registry": True, "variants": []}
            for card in specs
        ]
        index = Mock(defined=set(specs), tested=set(specs))
        ledger_path = Mock(spec=Path)
        output = io.StringIO()
        errors = io.StringIO()
        with contextlib.ExitStack() as stack:
            for name, value in [
                ("collect_sources", Mock(return_value=[])),
                ("index_cards", Mock(return_value=(definitions, {}))),
                ("parse_unwired_rule", Mock(return_value=(set(), set(), set(), set()))),
                ("REGISTRY_RS", Mock(spec=Path)),
                ("SourceIndex", Mock(return_value=index)),
                ("load_ledger", Mock(return_value=(
                    ["card_id", "implementation_status"], rows, "\n",
                ))),
                ("load_spec_statuses", Mock(return_value=specs)),
                ("LEDGER", ledger_path),
            ]:
                stack.enter_context(patch.object(sync_module, name, value))
            stack.enter_context(contextlib.redirect_stdout(output))
            stack.enter_context(contextlib.redirect_stderr(errors))
            result = sync_module.sync(check=False, report_only=report_only)
        ledger_path.write_bytes.assert_not_called()
        for path, _, _ in specs.values():
            path.write_bytes.assert_not_called()
        return result, rows, output.getvalue(), errors.getvalue()

    def test_actual_sync_reports_c137_hold_and_other_status_change(self):
        result, rows, output, _ = self.sync_two_rows("not_started", report_only=True)
        self.assertEqual(result, 0)
        self.assertEqual(rows[0]["implementation_status"], "not_started")
        self.assertEqual(rows[1]["implementation_status"], "in_progress")
        self.assertIn("要確認 C137: static=tested reason=protected_status_contract", output)
        self.assertNotIn("仕様 C137:", output)
        self.assertIn("仕様 C138: not_started -> in_progress", output)

    def test_actual_sync_conflict_aborts_without_writing(self):
        result, _, _, errors = self.sync_two_rows("in_progress", report_only=False)
        self.assertEqual(result, 2)
        self.assertIn("C137", errors)
        self.assertIn("c137.rs", errors)


if __name__ == "__main__":
    unittest.main()
