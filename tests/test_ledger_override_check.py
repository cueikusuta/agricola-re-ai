import unittest
from unittest import mock

from scripts import ledger_override_check as module

HEAD = "a" * 40


class PublishTests(unittest.TestCase):
    def test_only_clean_or_valid_override_gate_result_is_success(self):
        for rc, expected in ((0, "success"), (3, "success"), (1, "failure"), (2, "failure"), (-1, "failure")):
            with self.subTest(rc=rc):
                self.assertEqual(module.conclusion_for_rc(rc), expected)

    def test_publish_uses_pr_head_and_gate_rc(self):
        with mock.patch.object(
            module, "_gh_json", return_value={"headRefOid": HEAD}
        ), mock.patch.object(module, "create_check_run") as create:
            result = module.publish("o/r", 7, 3, "summary")
        self.assertEqual(result["action"], "success")
        self.assertEqual(result["head_sha"], HEAD)
        create.assert_called_once_with("o/r", HEAD, 3, "summary")

    def test_publish_rejects_missing_head_sha(self):
        with mock.patch.object(module, "_gh_json", return_value={}):
            with self.assertRaises(SystemExit):
                module.publish("o/r", 7, 0, "summary")

    def test_workflow_runs_real_gate_and_publishes_rc(self):
        from pathlib import Path

        root = Path(__file__).resolve().parents[1]
        text = (root / ".github" / "workflows" / "ledger-gate-override.yml").read_text(
            encoding="utf-8"
        )
        self.assertIn("python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("rc=0\n          python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("python3 scripts/ledger_premerge_gate.py", text)
        self.assertIn("--rc \"$rc\"", text)
        self.assertIn("checks: write", text)
        self.assertIn("types: [labeled, unlabeled]", text)


if __name__ == "__main__":
    unittest.main()
