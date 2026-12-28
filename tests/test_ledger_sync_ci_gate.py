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


EXPECTED = sorted(gate.expected_workflows([gate.LEDGER, gate.SPEC_PREFIX + "A001.json"]))


def snapshot(status="completed", conclusion="success", names=EXPECTED):
    rows = [
        {
            "id": index,
            "head_sha": HEAD,
            "head_branch": BRANCH,
            "event": "pull_request",
            "repository": {"full_name": REPO},
            "head_repository": {"full_name": REPO},
            "name": name,
            "status": status,
            "conclusion": conclusion if status == "completed" else None,
        }
        for index, name in enumerate(names, 1)
    ]
    return json.dumps({"total_count": len(rows), "workflow_runs": rows})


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

    def test_trigger_contract_uses_single_runtime_wake_and_schedule(self):
        self.assertIn('    workflows: ["Rust CI"]\n', WORKFLOW)
        self.assertIn("  schedule:\n", WORKFLOW)
        self.assertIn("cron: '0 */6 * * *'", WORKFLOW)
        self.assertNotIn("BGA Card Spec Contract\", \"Card and player audits\"", WORKFLOW)
        self.assertIn("  wake:\n", WORKFLOW)
        self.assertIn("SYNC_HEAD_MIN_INTERVAL_SECONDS: 1800", WORKFLOW)
        self.assertNotIn("SYNC_HEAD_MAX_WAIT_SECONDS", WORKFLOW)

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
            ("schedule", "", "", 0, "true"),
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

    def test_head_update_throttle_min_interval(self):
        body = shell_between(
            "          # Throttle sync PR head updates",
            "          if [ -n \"$pr_number\" ]; then\n            confirm_pr_identity",
        )
        stub = """set -euo pipefail
pr_number=12; old_sha=old
git() { printf "%s\\n" "$OLD_EPOCH"; }
date() { printf "%s\\n" "$NOW_EPOCH"; }
"""
        for age, should_continue in [(600, False), (1800, True)]:
            with self.subTest(age=age):
                result = run_shell(
                    stub + body + "\necho CONTINUE",
                    OLD_EPOCH="1000",
                    NOW_EPOCH=str(1000 + age),
                    SYNC_HEAD_MIN_INTERVAL_SECONDS="1800",
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual("CONTINUE" in result.stdout, should_continue)

    def test_actual_publish_shell_defers_active_and_incomplete_ci(self):
        body = shell_between(
            '          if [ -n "$pr_number" ]; then\n            confirm_pr_identity "$old_sha" "" || exit 1',
            '          new_sha="$(git rev-parse HEAD)"',
        )
        stub = f"""set -euo pipefail
pr_number=12; old_sha={HEAD}; repo={REPO}; branch={BRANCH}; SOURCE_SHA=main1; GITHUB_API_URL=https://api.github.com
confirm_pr_identity() {{ return 0; }}
exec 9< <(printf "%s\\n" "$SEQUENCE")
curl() {{
  local row
  if IFS= read -r -u 9 row && [ -n "$row" ]; then
    printf "%s" "$row"
  else
    printf "%s" "$SNAPSHOT"
  fi
}}
python3() {{ command python3 "$HELPER" "${{@:2}}"; }}
sleep() {{ :; }}
git() {{
  if [ "$1" = "diff" ]; then
    printf "%s\\0" data/bga-card-base-ledger.csv data/bga-card-specs/A001.json
  else
    printf "%s\\trefs/heads/main\\n" "$LIVE_MAIN"
  fi
}}
"""
        fast = snapshot(names=["Pipeline Gates"])
        complete = snapshot()
        queued = snapshot("queued")
        blocked = json.loads(complete)
        # Actual #3696 shape: one successful fast workflow, four completed
        # approval-required workflows. No branch update can reset approval.
        for row in blocked["workflow_runs"]:
            if row["name"] != "Script test suites":
                row["conclusion"] = "action_required"
        blocked = json.dumps(blocked)
        for response, sequence, live, expected, publish in [
            (snapshot("in_progress"), "", "main1", 0, False),
            (queued, "", "main1", 0, False),
            (complete, "", "main1", 0, True),
            (complete, "", "main2", 0, False),
            (blocked, "", "main1", 0, False),
            (fast, "", "main1", 1, False),
            (complete, fast + "\n" + complete, "main1", 0, True),
            (queued, fast + "\n" + queued, "main1", 0, False),
            (blocked, fast + "\n" + blocked, "main1", 0, False),
            ('{"total_count":0,"workflow_runs":[]}', "", "main1", 1, False),
            ('{"error":"rate limited"}', "", "main1", 1, False),
        ]:
            with self.subTest(response=response, sequence=sequence, live=live):
                result = run_shell(
                    stub + body + "\necho PUBLISH",
                    SNAPSHOT=response,
                    SEQUENCE=sequence,
                    HELPER=str(HELPER),
                    LIVE_MAIN=live,
                )
                self.assertEqual(result.returncode, expected, result.stderr)
                self.assertEqual("PUBLISH" in result.stdout, publish)

    def test_expected_workflow_coverage_of_ledger_paths(self):
        self.assertEqual(gate.expected_workflows([gate.LEDGER]),
                         gate.ALWAYS | {"Card and player audits"})
        self.assertEqual(gate.expected_workflows([gate.SPEC_PREFIX + "A001.json"]),
                         gate.ALWAYS | {"BGA Card Spec Contract"})
        for paths in [[], ["src/model.rs"], [gate.LEDGER, ".github/workflows/ci.yml"]]:
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                gate.expected_workflows(paths)

    def test_same_data_keeps_exact_pr_head(self):
        body = shell_between(
            '          if [ -n "$pr_number" ] && [ -n "$old_sha" ] && git diff --quiet',
            '          # Throttle sync PR head updates',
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
