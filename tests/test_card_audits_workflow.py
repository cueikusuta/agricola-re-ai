from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
CARD_AUDITS = ROOT / ".github" / "workflows" / "card-audits.yml"
SCRIPT_TESTS = ROOT / ".github" / "workflows" / "script-tests.yml"
RUN_SCRIPT_TESTS = ROOT / "scripts" / "run_script_tests.py"
UNIT_TESTS = [
    "test_player_model_growth.py",
    "test_card_reachability.py",
    "test_card_status_drift.py",
]


def paths_after(lines: list[str], marker: str) -> list[str]:
    start = next(i for i, line in enumerate(lines) if line.strip() == marker)
    indent = len(lines[start]) - len(lines[start].lstrip())
    found: list[str] = []
    for line in lines[start + 1:]:
        if not line.strip():
            continue
        if len(line) - len(line.lstrip()) <= indent:
            break
        stripped = line.strip()
        if stripped.startswith("- '") and stripped.endswith("'"):
            found.append(stripped[3:-1])
    return found


class CardAuditsWorkflowTests(unittest.TestCase):
    def test_duplicate_unit_tests_require_same_pr_tree_script_suite_success(self):
        content = CARD_AUDITS.read_text(encoding="utf-8")
        self.assertEqual(content.count("steps.script_suite.outputs.triggered != 'true'"), 3)
        self.assertIn("  checks: read\n", content)
        self.assertIn("  actions: read\n", content)
        self.assertIn("scripts/card_audit_script_suite_proof.py", content)
        self.assertIn("github.event.pull_request.head.sha", content)
        self.assertIn("github.event.pull_request.base.sha", content)
        self.assertIn("verified=false", content)
        for filename in UNIT_TESTS:
            self.assertIn(
                f"python3 -m unittest discover -s tests -p {filename} -v",
                content,
            )
            self.assertTrue((ROOT / "tests" / filename).is_file())
        self.assertTrue((ROOT / "scripts" / "card_audit_script_suite_proof.py").is_file())

    def test_script_test_suites_cover_the_delegated_python_changes(self):
        script_lines = SCRIPT_TESTS.read_text(encoding="utf-8").splitlines()
        script_paths = set(paths_after(script_lines, "paths:"))
        for required in ("scripts/**", "tests/**", "data/**", ".github/workflows/**"):
            self.assertIn(required, script_paths)
        self.assertIn("python3 scripts/run_script_tests.py -v", "\n".join(script_lines))
        runner = RUN_SCRIPT_TESTS.read_text(encoding="utf-8")
        self.assertIn('tests.rglob("test_*.py")', runner)

    def test_report_only_steps_remain_on_pull_requests(self):
        content = CARD_AUDITS.read_text(encoding="utf-8")
        self.assertIn(
            "      - name: Report ledger vs code-evidence drift (non-blocking)\n"
            "        continue-on-error: true\n",
            content,
        )
        self.assertIn(
            "      - name: Report sync_card_ledger status (pre-merge tracking, non-blocking)\n"
            "        run: |\n",
            content,
        )

    def test_schedule_and_workflow_dispatch_are_available(self):
        content = CARD_AUDITS.read_text(encoding="utf-8")
        self.assertIn("  schedule:\n", content)
        self.assertIn("  workflow_dispatch:\n", content)


if __name__ == "__main__":
    unittest.main()
