"""Ledger daily read-only check contract after pre-merge gate adoption."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "scripts" / "ledger_sync_ci_gate.py"
WORKFLOW = (ROOT / ".github" / "workflows" / "ledger-daily-check.yml").read_text(encoding="utf-8")

spec = importlib.util.spec_from_file_location("ledger_sync_ci_gate", HELPER)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class LedgerDailyCheckWorkflowTests(unittest.TestCase):
    def test_gate_self_test(self):
        gate.self_test()

    def test_expected_workflow_coverage_of_ledger_paths(self):
        self.assertEqual(gate.expected_workflows([gate.LEDGER]),
                         gate.ALWAYS | {"Card and player audits"})
        self.assertEqual(gate.expected_workflows([gate.SPEC_PREFIX + "A001.json"]),
                         gate.ALWAYS | {"BGA Card Spec Contract"})
        for paths in [[], ["src/model.rs"], [gate.LEDGER, ".github/workflows/ci.yml"]]:
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                gate.expected_workflows(paths)

    def test_workflow_is_daily_read_only_without_auto_pr(self):
        self.assertIn("  schedule:\n", WORKFLOW)
        self.assertIn("cron: '0 15 * * *'", WORKFLOW)
        self.assertNotIn("push:", WORKFLOW)
        self.assertNotIn("workflow_run:", WORKFLOW)
        self.assertNotIn("create-github-app-token", WORKFLOW)
        self.assertNotIn("contents: write", WORKFLOW)
        self.assertNotIn("pull-requests: write", WORKFLOW)
        self.assertIn("concurrency:", WORKFLOW)
        self.assertIn("LEDGER_SYNC_DAILY_CHECK rc=$status", WORKFLOW)
        self.assertIn("--check", WORKFLOW)
        self.assertNotIn("git commit", WORKFLOW)
        self.assertNotIn("gh pr create", WORKFLOW)
    def _step_script(self):
        marker = "      - name: Report ledger drift (read-only)\n"
        after = WORKFLOW.split(marker, 1)[1]
        body = after.split("        run: |\n", 1)[1]
        lines = []
        for line in body.splitlines():
            if line.startswith("          "):
                lines.append(line[10:])
            elif not line.strip():
                lines.append("")
            else:
                break
        return "\n".join(lines)

    def test_daily_check_shell_pass_fail_and_error_without_writes(self):
        script = self._step_script()
        for rc, expected_rc, marker in [
            (0, 0, "clean (rc=0)"),
            (1, 1, "drift detected"),
            (2, 1, "check error"),
        ]:
            with self.subTest(rc=rc), tempfile.TemporaryDirectory() as temp_dir:
                temp = Path(temp_dir)
                summary = temp / "summary.md"
                stub = (
                    "set -euo pipefail\n"
                    f"python3() {{ echo \"mock rc={rc}\"; return {rc}; }}\n"
                )
                result = subprocess.run(
                    ["bash", "-c", stub + script],
                    capture_output=True,
                    text=True,
                    env=dict(
                        os.environ,
                        RUNNER_TEMP=temp.as_posix(),
                        GITHUB_STEP_SUMMARY=summary.as_posix(),
                    ),
                    check=False,
                )
                self.assertEqual(result.returncode, expected_rc, result.stderr)
                self.assertIn(f"LEDGER_SYNC_DAILY_CHECK rc={rc}", result.stdout)
                self.assertIn(marker, summary.read_text(encoding="utf-8"))
                written = sorted(p.name for p in temp.iterdir())
                self.assertEqual(written, ["ledger-check.txt", "summary.md"])



if __name__ == "__main__":
    unittest.main()
