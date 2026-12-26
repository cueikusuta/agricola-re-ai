"""Ledger Sync regression: fixed-head gating and coalesced wake behavior."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import textwrap
import unittest

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "scripts" / "ledger_sync_ci_gate.py"
WORKFLOW = (ROOT / ".github" / "workflows" / "ledger-sync.yml").read_text(encoding="utf-8")

spec = importlib.util.spec_from_file_location("ledger_sync_ci_gate", HELPER)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

HEAD = "a" * 40
REPO = "owner/repo"
BRANCH = "ledger-sync/auto"


def snapshot(status):
    row = {
        "id": 1,
        "head_sha": HEAD,
        "head_branch": BRANCH,
        "event": "pull_request",
        "repository": {"full_name": REPO},
        "head_repository": {"full_name": REPO},
        "status": status,
    }
    return json.dumps({"total_count": 1, "workflow_runs": [row]})


def shell_between(first, following):
    start = WORKFLOW.index(first)
    end = WORKFLOW.index(following, start + len(first))
    return textwrap.dedent(WORKFLOW[start:end])


def run_shell(body, **environment):
    return subprocess.run(
        ["bash", "-c", body],
        capture_output=True,
        text=True,
        env=dict(os.environ, **environment),
        check=False,
    )


class LedgerCiHeadGateTests(unittest.TestCase):
    def test_exact_workflow_snapshot_classifier(self):
        gate.self_test()

    def test_current_head_wake_rejects_stale_before_writer_queue(self):
        body = shell_between(
            "          set -euo pipefail\n          if [ \"$GITHUB_EVENT_NAME\"",
            "  sync:\n",
        )
        stub = (
            'git() { printf "%s\\trefs/heads/ledger-sync/auto\\n" "$CURRENT"; }\n'
        )
        for event, completed, current, result, mode in [
            ("push", "", "", 0, "true"),
            ("workflow_dispatch", "", "", 0, "true"),
            ("workflow_run", HEAD, HEAD, 0, "true"),
            ("workflow_run", HEAD, "b" * 40, 0, "false"),
            ("workflow_run", HEAD, "", 0, "false"),
            ("workflow_run", "bad", "", 1, None),
        ]:
            with self.subTest(event=event, current=current, completed=completed):
                result_obj = run_shell(
                    stub + body,
                    GITHUB_EVENT_NAME=event,
                    COMPLETED_SHA=completed,
                    CURRENT=current,
                    GITHUB_OUTPUT="/dev/stdout",
                    GITHUB_REPOSITORY=REPO,
                )
                self.assertEqual(result_obj.returncode, result, result_obj.stderr)
                if mode is not None:
                    self.assertIn("proceed=" + mode, result_obj.stdout)

    def test_actual_publish_shell_defers_active_and_incomplete_ci(self):
        body = shell_between(
            '          if [ -n "$pr_number" ]; then\n            confirm_pr_identity "$old_sha" "" || exit 1',
            '          new_sha="$(git rev-parse HEAD)"',
        )
        stub = f"""set -euo pipefail
pr_number=12; old_sha={HEAD}; repo={REPO}; branch={BRANCH}; SOURCE_SHA=main1; GITHUB_API_URL=https://api.github.com
confirm_pr_identity() {{ return 0; }}
curl() {{ printf "%s" "$SNAPSHOT"; }}
python3() {{ command python3 "$HELPER" "$2" "$3" "$4"; }}
sleep() {{ :; }}
git() {{ printf "%s\\trefs/heads/main\\n" "$LIVE_MAIN"; }}
"""
        for response, live, expected, publish in [
            (snapshot("in_progress"), "main1", 0, False),
            (snapshot("queued"), "main1", 0, False),
            (snapshot("completed"), "main1", 0, True),
            (snapshot("completed"), "main2", 0, False),
            ('{"total_count":0,"workflow_runs":[]}', "main1", 1, False),
            ('{"error":"rate limited"}', "main1", 1, False),
        ]:
            with self.subTest(response=response, live=live):
                result = run_shell(
                    stub + body + "\necho PUBLISH",
                    SNAPSHOT=response,
                    HELPER=str(HELPER),
                    LIVE_MAIN=live,
                )
                self.assertEqual(result.returncode, expected, result.stderr)
                self.assertEqual("PUBLISH" in result.stdout, publish)

    def test_same_data_keeps_exact_pr_head(self):
        body = shell_between(
            '          if [ -n "$pr_number" ] && [ -n "$old_sha" ] && git diff --quiet',
            '          if [ -n "$pr_number" ]; then\n            confirm_pr_identity',
        )
        stub = """set -euo pipefail
pr_number=12; old_sha=old; SOURCE_SHA=main1
git() { if [ "$1" = "diff" ]; then return 0; else printf "main1\\trefs/heads/main\\n"; fi; }
repair_pr_body() { echo HOLD_SAME_HEAD; }
"""
        result = run_shell(stub + body + "\necho PUBLISH")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("HOLD_SAME_HEAD", result.stdout)
        self.assertNotIn("PUBLISH", result.stdout)


if __name__ == "__main__":
    unittest.main()
