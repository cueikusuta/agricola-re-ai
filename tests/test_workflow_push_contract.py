"""Regression contract: bot pushes must not create approval-gated pull_request runs."""
from pathlib import Path
import re
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW_DIR = ROOT / ".github" / "workflows"
PUSH_MARKER = "git push"
SAFE_PATTERNS = {
    "skip-ci": re.compile(r"\[skip ci\]"),
    "app-token": re.compile(r"create-github-app-token"),
    "secret-token": re.compile(r"secrets\.[A-Z0-9_]*TOKEN\b"),
}


def pushing_workflows():
    result = {}
    for path in sorted(WORKFLOW_DIR.glob("*.yml")):
        text = path.read_text(encoding="utf-8")
        if PUSH_MARKER in text:
            result[path.name] = text
    return result


class WorkflowPushContract(unittest.TestCase):
    def test_known_bot_push_workflows_are_scanned(self):
        names = set(pushing_workflows())
        self.assertIn("ledger-sync.yml", names)
        self.assertIn("rustfmt-autofix.yml", names)

    def test_every_pushing_workflow_uses_skip_ci_or_app_token(self):
        offenders = [
            name
            for name, text in pushing_workflows().items()
            if not any(pattern.search(text) for pattern in SAFE_PATTERNS.values())
        ]
        self.assertEqual(
            [],
            offenders,
            "workflows push commits without [skip ci], a GitHub App token, or a bot PAT",
        )

    def test_rustfmt_autofix_commits_with_skip_ci_for_github_token_path(self):
        text = (WORKFLOW_DIR / "rustfmt-autofix.yml").read_text(encoding="utf-8")
        self.assertRegex(
            text,
            r"git commit -m ['\"]chore\(fmt\): apply rustfmt \[skip ci\]['\"]",
        )
        self.assertIn(
            "startsWith(github.event.workflow_run.head_commit.message, 'chore(fmt): apply rustfmt')",
            text,
        )

    def test_rustfmt_autofix_is_gated_after_a_same_repo_failed_pr_run(self):
        workflow = yaml.safe_load(
            (WORKFLOW_DIR / "rustfmt-autofix.yml").read_text(encoding="utf-8")
        )
        # YAML 1.1 loads the `on:` key as True.
        triggers = workflow.get("on", workflow.get(True))
        self.assertIn("workflow_run", triggers)
        self.assertEqual(["Rust CI"], triggers["workflow_run"]["workflows"])
        condition = workflow["jobs"]["rustfmt"]["if"]
        for required in (
            "github.event_name == 'workflow_run'",
            "github.event.workflow_run.event == 'pull_request'",
            "github.event.workflow_run.conclusion == 'failure'",
            "github.event.workflow_run.head_repository.full_name == github.repository",
        ):
            self.assertIn(required, condition)
        # A fork run with the same branch name must not cancel the real PR run.
        group = workflow["concurrency"]["group"]
        self.assertIn("github.event.workflow_run.head_repository.full_name", group)
        self.assertIn("github.repository", group)

    def test_every_workflow_declares_concurrency(self):
        missing = [
            path.name
            for path in sorted(WORKFLOW_DIR.glob("*.yml"))
            if "concurrency:" not in path.read_text(encoding="utf-8")
        ]
        self.assertEqual([], missing)

    def test_ledger_sync_uses_github_app_token(self):
        text = (WORKFLOW_DIR / "ledger-sync.yml").read_text(encoding="utf-8")
        self.assertIn("actions/create-github-app-token", text)
        self.assertIn("LEDGER_SYNC_APP_CLIENT_ID", text)


if __name__ == "__main__":
    unittest.main()
