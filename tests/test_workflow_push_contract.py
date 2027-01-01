"""Regression contract: bot pushes must not create approval-gated pull_request runs."""
from pathlib import Path
import re
import unittest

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
        self.assertNotIn("ledger-daily-check.yml", names)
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
            "git log -1 --format=%s | grep -q '^chore(fmt): apply rustfmt'",
            text,
        )

    def test_rustfmt_autofix_is_a_reusable_workflow_called_only_on_lint_failure(self):
        text = (WORKFLOW_DIR / "rustfmt-autofix.yml").read_text(encoding="utf-8")
        self.assertNotIn("workflow_run:", text)
        self.assertIn("  workflow_call:", text)
        self.assertIn("      head_ref:", text)
        self.assertIn("      head_sha:", text)
        self.assertIn("if: ${{ inputs.head_ref != '' && inputs.head_sha != '' }}", text)
        self.assertNotIn("\nconcurrency:\n", text)
        self.assertIn("    needs: resolve\n", text)
        self.assertIn("if: needs.resolve.outputs.eligible == 'true'", text)
        group = next(
            line
            for line in text.splitlines()
            if line.strip().startswith("group: rustfmt-autofix-")
        )
        self.assertIn("github.repository", group)
        self.assertIn("inputs.head_ref", group)
        self.assertIn("inputs.head_sha", group)
        ci = (WORKFLOW_DIR / "ci.yml").read_text(encoding="utf-8")
        self.assertIn("  rustfmt-autofix:\n", ci)
        self.assertIn("    needs: [changes, lint, lint-parallel]\n", ci)
        self.assertIn("needs.lint.result == 'failure'", ci)
        self.assertIn("github.event.pull_request.head.repo.full_name == github.repository", ci)
        self.assertIn("uses: ./.github/workflows/rustfmt-autofix.yml", ci)
        self.assertIn("      contents: write\n", ci)
        self.assertIn("      actions: write\n", ci)
        self.assertIn("secrets: inherit\n", ci)

    def test_lint_autofix_applies_machine_applicable_clippy_fixes(self):
        text = (WORKFLOW_DIR / "rustfmt-autofix.yml").read_text(encoding="utf-8")
        self.assertIn(
            "cargo clippy --fix --locked --allow-dirty --allow-staged --all-targets --all-features",
            text,
        )
        self.assertIn("cargo fmt --all -- --check >/dev/null 2>&1", text)
        fix_step = text.split("Apply rustfmt or clippy fixes")[1].split(
            "Commit and push lint fixes"
        )[0]
        self.assertLess(
            fix_step.index("cargo fmt --all"),
            fix_step.index("cargo clippy --fix"),
        )
        self.assertIn(
            "git commit -m 'chore(clippy): apply clippy fixes [skip ci]'",
            text,
        )
        self.assertIn("FIX_KIND: ${{ steps.fmt.outputs.kind }}", text)
        self.assertIn(
            'if [ "$FIX_KIND" = "fmt" ] && git log -1 --format=%s | grep -q \'^chore(fmt): apply rustfmt\'; then',
            text,
        )
        self.assertIn(
            'if [ "$FIX_KIND" = "clippy" ] && git log -1 --format=%s | grep -q \'^chore(clippy): apply clippy fixes\'; then',
            text,
        )

    def test_rust_ci_defers_draft_prs_until_ready_for_review(self):
        ci = (WORKFLOW_DIR / "ci.yml").read_text(encoding="utf-8")
        self.assertIn(
            "  pull_request:\n    types: [opened, synchronize, reopened, ready_for_review]",
            ci,
        )
        self.assertIn(
            "if: ${{ !(github.event_name == 'pull_request' && github.event.pull_request.draft == true) }}",
            ci,
        )
        self.assertIn(
            "if: ${{ always() && !(github.event_name == 'pull_request' && github.event.pull_request.draft == true) }}",
            ci,
        )

    def test_every_workflow_declares_concurrency(self):
        missing = [
            path.name
            for path in sorted(WORKFLOW_DIR.glob("*.yml"))
            if "concurrency:" not in path.read_text(encoding="utf-8")
        ]
        self.assertEqual([], missing)

    def test_ledger_sync_is_read_only_daily_check(self):
        text = (WORKFLOW_DIR / "ledger-daily-check.yml").read_text(encoding="utf-8")
        self.assertNotIn("actions/create-github-app-token", text)
        self.assertNotIn("LEDGER_SYNC_APP_CLIENT_ID", text)
        self.assertIn("LEDGER_SYNC_DAILY_CHECK", text)
        self.assertIn("contents: read", text)


if __name__ == "__main__":
    unittest.main()
