"""Regression tests for the card worker pre-PR checks."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from subprocess import CompletedProcess
import unittest
from unittest.mock import patch

from scripts import pre_pr_gate


class PrePrGateTests(unittest.TestCase):
    def run_gate(self, target, summary, code=0):
        def run(command, **kwargs):
            if command[:2] == ["cargo", "test"]:
                return CompletedProcess(command, code, summary)
            return CompletedProcess(command, 0)

        with patch.object(pre_pr_gate.subprocess, "run", side_effect=run) as runner, \
                redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            status = pre_pr_gate.main([target])
        return status, [call.args[0] for call in runner.call_args_list]

    def test_integration_target_runs_all_checks(self):
        status, commands = self.run_gate("a006_storage_barn", b"test result: ok. 12 passed; 0 failed;\r\n")
        self.assertEqual(status, 0)
        self.assertEqual(commands[2][-2:], ["--test", "a006_storage_barn"])
        self.assertEqual([cmd[1] for cmd in commands[3:]], [
            "scripts/validate_bga_card_specs.py",
            "scripts/card_verification_blockers.py",
            "scripts/validate_card_catalog.py",
        ])

    def test_option_is_not_a_successful_gate(self):
        with self.assertRaises(SystemExit) as raised:
            self.run_gate("--help", b"")
        self.assertEqual(raised.exception.code, 2)

    def test_library_filter(self):
        status, commands = self.run_gate("mcts::tests", b"running 1 test\ntest result: ok. 1 passed; 0 failed;")
        self.assertEqual(status, 0)
        self.assertEqual(commands[2][-2:], ["--lib", "mcts::tests"])

    def test_no_confirmed_pass_stops_before_python_checks(self):
        for summary in (b"test result: ok. 0 passed; 0 failed; 707 filtered out;",
                        b"test result: ok. 0 passed; 0 failed; 1 ignored;", b""):
            with self.subTest(summary=summary):
                status, commands = self.run_gate("missing", summary)
                self.assertEqual(status, 1)
                self.assertEqual(len(commands), 3)

    def test_cargo_failure_takes_priority(self):
        status, commands = self.run_gate("broken", b"test result: FAILED. 1 passed; 1 failed;", 101)
        self.assertEqual(status, 101)
        self.assertEqual(len(commands), 3)
