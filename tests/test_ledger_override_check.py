import unittest
from pathlib import Path
from unittest import mock

from scripts import ledger_override_check as module

HEAD = "a" * 40
BASE = "b" * 40
NEW_HEAD = "c" * 40


class PublishTests(unittest.TestCase):
    def test_only_clean_or_valid_override_gate_result_is_success(self):
        for rc, expected in ((0, "success"), (3, "success"), (1, "failure"), (2, "failure"), (-1, "failure")):
            with self.subTest(rc=rc):
                self.assertEqual(module.conclusion_for_rc(rc), expected)

    def _identity(self, **overrides):
        view = {
            "headRefOid": HEAD,
            "baseRefOid": BASE,
            "baseRefName": "main",
        }
        view.update(overrides)
        return view, {"object": {"sha": view["baseRefOid"]}}

    def test_publish_verifies_identity_and_uses_evaluated_head(self):
        view, ref = self._identity()
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            result = module.publish("o/r", 7, 3, "summary", HEAD, BASE, "main")
        self.assertEqual(result["action"], "success")
        self.assertEqual(result["head_sha"], HEAD)
        create.assert_called_once_with("o/r", HEAD, 3, "summary")

    def test_publish_records_failure_on_evaluated_head_when_head_changed(self):
        view, ref = self._identity(headRefOid=NEW_HEAD)
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            with self.assertRaises(module.IdentityError):
                module.publish("o/r", 7, 0, "summary", HEAD, BASE, "main")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[1], HEAD)
        self.assertEqual(create.call_args.args[2], 2)

    def test_publish_records_failure_when_base_advanced(self):
        view, ref = self._identity()
        ref = {"object": {"sha": NEW_HEAD}}
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            with self.assertRaises(module.IdentityError):
                module.publish("o/r", 7, 0, "summary", HEAD, BASE, "main")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[2], 2)

    def test_publish_fails_closed_on_api_error_without_success(self):
        with mock.patch.object(module, "_gh_json", side_effect=RuntimeError("api")), mock.patch.object(
            module, "create_check_run"
        ) as create:
            with self.assertRaises(RuntimeError):
                module.publish("o/r", 7, 0, "summary", HEAD, BASE, "main")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[2], 2)

    def test_workflow_runs_real_gate_and_publishes_rc(self):
        root = Path(__file__).resolve().parents[1]
        text = (root / ".github" / "workflows" / "ledger-gate-override.yml").read_text(
            encoding="utf-8"
        )
        self.assertIn("python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("python3 scripts/ledger_premerge_gate.py", text)
        self.assertIn("--rc \"$rc\"", text)
        self.assertIn("--head-sha \"$HEAD_SHA\"", text)
        self.assertIn("--base-sha \"$BASE_SHA\"", text)
        self.assertIn("--base-ref \"$BASE_REF\"", text)
        self.assertIn("rc=0\n          python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("LEDGER_GATE_MODE: required", text)
        self.assertIn("vars.LEDGER_PRE_MERGE_REQUIRED == 'true'", text)
        self.assertIn("marker_rc", text)
        self.assertIn("checks: write", text)
        self.assertIn("types: [labeled, unlabeled]", text)
        self.assertIn("    concurrency:", text)
        self.assertNotIn("\nconcurrency:", text)
        self.assertIn(
            "group: ledger-premerge-gate-${{ github.event.pull_request.number || github.event.issue.number }}",
            text,
        )
        required = (root / ".github" / "workflows" / "ledger-premerge-gate.yml").read_text(
            encoding="utf-8"
        )
        self.assertIn(
            "group: ledger-premerge-gate-${{ github.event.pull_request.number }}", required
        )


if __name__ == "__main__":
    unittest.main()
