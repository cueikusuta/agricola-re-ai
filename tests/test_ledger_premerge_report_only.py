"""Contract: pre-merge ledger sync check stays report-only during migration."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = (ROOT / ".github" / "workflows" / "card-audits.yml").read_text(encoding="utf-8")
DOC = (ROOT / "docs" / "agents" / "ai-tasks.md").read_text(encoding="utf-8")
SPEC = importlib.util.spec_from_file_location("sync_card_ledger_for_test", ROOT / "scripts" / "sync_card_ledger.py")
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


def _sync_patches(ledger_status: str):
    class FakeIndex:
        tested = set()
        defined = set()

    def fake_ledger():
        return (
            ["card_id", "implementation_status"],
            [{"card_id": "A001", "implementation_status": ledger_status}],
            "\n",
        )

    def fake_specs():
        return {"A001": (Path("dummy.json"), b'{"review": {}}', "not_started")}

    return [
        mock.patch.object(module, "collect_sources", return_value=[]),
        mock.patch.object(module, "index_cards", return_value=({}, None)),
        mock.patch.object(module, "parse_unwired_rule", return_value=(set(), set(), set(), set())),
        mock.patch.object(module, "SourceIndex", FakeIndex),
        mock.patch.object(module, "load_ledger", side_effect=fake_ledger),
        mock.patch.object(module, "load_spec_statuses", side_effect=fake_specs),
    ]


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
        self.assertIn('args=(--check --cards "$LEDGER_CARDS")', script)
        self.assertIn('python3 scripts/sync_card_ledger.py "${args[@]}"', script)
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
                        LEDGER_SCOPE_KIND="cards",
                        LEDGER_CARDS="A001",
                        PR_HEAD_SHA="a" * 40,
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

    def test_sync_card_ledger_main_classifies_clean_and_drift(self):
        for ledger_status, expected in [("not_started", 0), ("in_progress", 1)]:
            patches = _sync_patches(ledger_status)
            with self.subTest(ledger_status=ledger_status):
                with patches[0], patches[1], patches[2], patches[3], patches[4], patches[5]:
                    self.assertEqual(module.main(["--check"]), expected)

    def test_sync_card_ledger_main_returns_error_for_missing_input_and_exception(self):
        patches = _sync_patches("not_started")
        with patches[0], patches[1], patches[2], patches[3], patches[4]:
            with mock.patch.object(module, "load_spec_statuses", side_effect=FileNotFoundError("missing")):
                self.assertEqual(module.main(["--check"]), 2)
        with mock.patch.object(module, "collect_sources", side_effect=RuntimeError("boom")):
            self.assertEqual(module.main(["--check"]), 2)

    def test_workflow_extracts_pr_scope_before_scoped_check(self):
        self.assertIn("id: ledger-scope", WORKFLOW)
        self.assertIn("scripts/ledger_pr_scope.py", WORKFLOW)
        self.assertIn('--expected-head "${{ github.event.pull_request.head.sha }}"', WORKFLOW)
        self.assertIn("outputs.scope_kind == 'cards'", WORKFLOW)
        self.assertIn("outputs.scope_kind == 'shared'", WORKFLOW)
        self.assertIn('--cards "$LEDGER_CARDS"', WORKFLOW)
        self.assertIn('LEDGER_SYNC_SCOPE_RESULT', WORKFLOW)
        self.assertIn("pull-requests: read", WORKFLOW)

    def test_docs_describe_read_only_measurement_and_ownership_gate(self):
        for text in ("--report", "report-only", "無関係", "必須化", "自動PR停止"):
            self.assertIn(text, DOC)
        self.assertIn("--report は常に rc=0", DOC)
        self.assertIn("checker error は rc=2 以上", DOC)


if __name__ == "__main__":
    unittest.main()
