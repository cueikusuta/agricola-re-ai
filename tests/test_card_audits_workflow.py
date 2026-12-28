from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
CARD_AUDITS = ROOT / ".github" / "workflows" / "card-audits.yml"
SCRIPT_TESTS = ROOT / ".github" / "workflows" / "script-tests.yml"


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
    def test_script_duplicate_filter_matches_script_test_suite_paths(self):
        script_lines = SCRIPT_TESTS.read_text(encoding="utf-8").splitlines()
        card_lines = CARD_AUDITS.read_text(encoding="utf-8").splitlines()
        script_paths = paths_after(script_lines, "paths:")
        card_filter_paths = paths_after(card_lines, "triggered:")
        self.assertEqual(set(card_filter_paths), set(script_paths))
        self.assertIn("python3 scripts/run_script_tests.py -v", "\n".join(script_lines))

    def test_duplicate_unit_tests_run_only_when_script_suite_did_not_trigger(self):
        content = CARD_AUDITS.read_text(encoding="utf-8")
        self.assertEqual(content.count("steps.script_suite.outputs.triggered != 'true'"), 3)

    def test_report_only_steps_are_not_run_for_pull_requests(self):
        content = CARD_AUDITS.read_text(encoding="utf-8")
        self.assertEqual(content.count("github.event_name != 'pull_request'"), 2)
        self.assertIn("  schedule:", content)
        self.assertIn("  workflow_dispatch:", content)


if __name__ == "__main__":
    unittest.main()
