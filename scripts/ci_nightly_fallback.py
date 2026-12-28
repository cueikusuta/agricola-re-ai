"""Fallback dispatcher for the schedule-dependent heavy gates.

GitHub Actions `schedule` is not firing for this repository. This script is
called from a `workflow_run`-triggered workflow and dispatches each heavy gate
again only when its last completed main-branch run is at least the configured
interval old. The gates themselves remain manually dispatchable.
"""

from datetime import datetime, timezone
import json
import os
import subprocess
import sys


WORKFLOW_FILES = ("g0-gate.yml", "mode-verification.yml")
DEFAULT_MIN_INTERVAL_SECONDS = 24 * 60 * 60


def parse_timestamp(value):
    if not value:
        return None
    try:
        return datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None


def is_due(last_run, now, min_interval_seconds):
    if not last_run:
        return True
    if last_run.get("status") != "completed":
        return False
    created_at = parse_timestamp(last_run.get("createdAt"))
    if created_at is None:
        return True
    return (now - created_at).total_seconds() >= min_interval_seconds


def latest_run(repo, workflow):
    command = [
        "gh", "run", "list",
        "--repo", repo,
        "--workflow", workflow,
        "--branch", "main",
        "--limit", "1",
        "--json", "databaseId,createdAt,status,conclusion",
    ]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    runs = json.loads(result.stdout)
    return runs[0] if runs else None


def dispatch(repo, workflow):
    command = ["gh", "workflow", "run", workflow, "--repo", repo, "--ref", "main"]
    return subprocess.run(command, capture_output=True, text=True, check=False)


def main():
    repo = os.environ.get("GITHUB_REPOSITORY")
    if not repo:
        raise SystemExit("GITHUB_REPOSITORY is required")
    now = datetime.now(timezone.utc)
    min_interval = int(os.environ.get("MIN_INTERVAL_SECONDS", DEFAULT_MIN_INTERVAL_SECONDS))
    failed = []
    for workflow in WORKFLOW_FILES:
        run = latest_run(repo, workflow)
        if is_due(run, now, min_interval):
            print(f"dispatch {workflow}: no completed run within {min_interval}s")
            result = dispatch(repo, workflow)
            if result.returncode != 0:
                print(result.stderr, file=sys.stderr)
                failed.append(workflow)
        else:
            state = run.get("status") if run else "missing"
            print(f"skip {workflow}: latest main run is {state} and within {min_interval}s")
    if failed:
        raise SystemExit(f"failed to dispatch: {', '.join(failed)}")


if __name__ == "__main__":
    main()
