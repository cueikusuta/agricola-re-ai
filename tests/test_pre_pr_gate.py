"""Regression tests for the card worker pre-PR checks."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from subprocess import CompletedProcess
import unittest
from unittest.mock import patch

from scripts import pre_pr_gate


class PrePrGateTests(unittest.TestCase):
    @patch.object(pre_pr_gate.subprocess, "run")
    def test_python_only(self, run):
        run.return_value = CompletedProcess([], 0)
        with redirect_stdout(StringIO()) as out:
            self.assertEqual(pre_pr_gate.main(["a006_storage_barn"]), 0)
        self.assertIn("Rust unverified", out.getvalue())
        self.assertEqual([call.args[0] for call in run.call_args_list], [
            [pre_pr_gate.sys.executable, f"scripts/{script}.py"]
            for script in ("validate_bga_card_specs", "card_verification_blockers", "validate_card_catalog")
        ])

    @patch.object(pre_pr_gate.subprocess, "run")
    def test_first_failure_stops(self, run):
        run.return_value = CompletedProcess([], 7)
        self.assertEqual(pre_pr_gate.main(["mcts"]), 7)
        run.assert_called_once()

    def test_option_is_not_a_successful_gate(self):
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit) as raised:
            pre_pr_gate.main(["--help"])
        self.assertEqual(raised.exception.code, 2)

    def test_no_pr_artifact_uploads(self):
        for name in ("ci", "pipeline-gates", "card-catalog-audit", "web-e2e", "web-full-game"):
            workflow = pre_pr_gate.ROOT / ".github/workflows" / f"{name}.yml"
            self.assertNotIn("actions/upload-artifact", workflow.read_text(encoding="utf-8"))
