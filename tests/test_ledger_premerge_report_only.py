"""Contract: pre-merge ledger sync check stays report-only during migration."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = (ROOT / ".github" / "workflows" / "card-audits.yml").read_text(encoding="utf-8")
DOC = (ROOT / "docs" / "agents" / "ai-tasks.md").read_text(encoding="utf-8")


def _step_script() -> str:
    marker = "      - name: Report sync_card_ledger status (pre-merge tracking, non-blocking)\n"
    after = WORKFLOW.split(marker, 1)[1]
    run_marker = "        run: |\n"
    body = after.split(run_marker, 1)[1]
    lines = []
    for line in body.splitlines():
        if line.startswith("          "):
            lines.append(line[10:])
        elif not line.strip():
            lines.append("")
        else:
            break
    return "\n".join(lines)


class LedgerPremergeReportOnlyTests(unittest.TestCase):
    def test_card_audits_classifies_clean_drift_and_checker_error(self):
        script = _step_script()
        self.assertIn("python3 scripts/sync_card_ledger.py --check", script)
        for rc, expected, forbidden in [
            (0, None, "::warning"),
            (1, "Ledger sync drift", "Ledger sync check error"),
            (2, "Ledger sync check error", "Ledger sync drift"),
        ]:
            with self.subTest(rc=rc), tempfile.TemporaryDirectory() as temp_dir:
                temp = Path(temp_dir).as_posix()
                summary = Path(temp_dir) / "summary.md"
                stub = f"set -euo pipefail\npython3() {{ echo mock; return {rc}; }}\n"
                result = subprocess.run(
                    ["bash", "-c", stub + script],
                    capture_output=True,
                    text=True,
                    env=dict(
                        os.environ,
                        RUNNER_TEMP=temp,
                        GITHUB_STEP_SUMMARY=summary.as_posix(),
                    ),
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                if expected is None:
                    self.assertNotIn(forbidden, result.stdout)
                    self.assertIn("clean (rc=0)", summary.read_text(encoding="utf-8"))
                else:
                    self.assertIn(expected, result.stdout)
                    self.assertNotIn(forbidden, result.stdout)
                    text = summary.read_text(encoding="utf-8")
                    self.assertIn("### " + expected, text)
                    self.assertIn(f"Exit code: {rc}", text)

    def test_docs_describe_read_only_measurement_and_ownership_gate(self):
        for text in ("--report", "report-only", "無関係", "必須化", "自動PR停止"):
            self.assertIn(text, DOC)


if __name__ == "__main__":
    unittest.main()
