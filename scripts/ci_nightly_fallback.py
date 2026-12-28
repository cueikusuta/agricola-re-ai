"""Fallback dispatcher for the schedule-dependent heavy gates.

GitHub Actions `schedule` is not firing for this repository. This script is
called from a `workflow_run`-triggered workflow and dispatches each heavy gate
again only when its latest main-branch run is completed and at least the
configured interval old. A dispatch is confirmed by observing its run id in the
Actions API before the job exits; an unknown or malformed timestamp fails closed.
"""

from datetime import datetime, timedelta, timezone
import json
import os
import subprocess
import sys
import time


WORKFLOW_FILES = ("g0-gate.yml", "mode-verification.yml")
DEFAULT_MIN_INTERVAL_SECONDS = 24 * 60 * 60
DEFAULT_VERIFY_TIMEOUT_SECONDS = 45
VERIFY_POLL_SECONDS = 3


def parse_timestamp(value):
    if not isinstance(value, str) or not value:
        raise ValueError("run timestamp is missing")
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as error:
        raise ValueError(f"invalid run timestamp: {value!r}") from error
    if parsed.tzinfo is None:
        raise ValueError(f"run timestamp has no timezone offset: {value!r}")
    return parsed


def is_due(last_run, now, min_interval_seconds):
    if not last_run:
        return True
    status = last_run.get("status")
    if not isinstance(status, str) or not status:
        raise ValueError("latest run status is missing")
    if status != "completed":
        return False
    created_at = parse_timestamp(last_run.get("createdAt"))
    if created_at > now:
        raise ValueError(
            f"latest run has a future timestamp: {last_run.get('createdAt')!r}"
        )
    return (now - created_at) >= timedelta(seconds=min_interval_seconds)


def latest_runs(repo, workflow, limit=20):
    command = [
        "gh", "run", "list",
        "--repo", repo,
        "--workflow", workflow,
        "--branch", "main",
        "--limit", str(limit),
        "--json", "databaseId,createdAt,status,conclusion,event",
    ]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    runs = json.loads(result.stdout)
    return sorted(
        runs,
        key=lambda run: parse_timestamp(run.get("createdAt")),
        reverse=True,
    )


def new_dispatched_run(before_ids, runs):
    for run in runs:
        if run.get("databaseId") in before_ids:
            continue
        if run.get("event") == "workflow_dispatch":
            return run
    return None


def dispatch(repo, workflow):
    command = ["gh", "workflow", "run", workflow, "--repo", repo, "--ref", "main"]
    return subprocess.run(command, capture_output=True, text=True, check=False)


def dispatch_and_confirm(repo, workflow, before_ids, timeout_seconds):
    result = dispatch(repo, workflow)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or "gh workflow run failed")
    deadline = time.monotonic() + timeout_seconds
    while True:
        run = new_dispatched_run(before_ids, latest_runs(repo, workflow))
        if run is not None:
            print(
                f"dispatched {workflow}: workflow_dispatch run "
                f"{run.get('databaseId')} ({run.get('createdAt')})"
            )
            return
        if time.monotonic() >= deadline:
            raise RuntimeError(
                f"dispatched {workflow}, but the new run was not visible within "
                f"{timeout_seconds}s"
            )
        time.sleep(VERIFY_POLL_SECONDS)


def main():
    repo = os.environ.get("GITHUB_REPOSITORY")
    if not repo:
        raise SystemExit("GITHUB_REPOSITORY is required")
    now = datetime.now(timezone.utc)
    min_interval = int(os.environ.get("MIN_INTERVAL_SECONDS", DEFAULT_MIN_INTERVAL_SECONDS))
    verify_timeout = int(
        os.environ.get("VERIFY_TIMEOUT_SECONDS", DEFAULT_VERIFY_TIMEOUT_SECONDS)
    )
    failed = []
    for workflow in WORKFLOW_FILES:
        try:
            runs = latest_runs(repo, workflow)
            latest = runs[0] if runs else None
            if not is_due(latest, now, min_interval):
                state = latest.get("status") if latest else "missing"
                print(f"skip {workflow}: latest main run is {state} and within {min_interval}s")
                continue
            before_ids = {run.get("databaseId") for run in runs}
            print(f"dispatch {workflow}: no completed run within {min_interval}s")
            dispatch_and_confirm(repo, workflow, before_ids, verify_timeout)
        except (RuntimeError, ValueError, subprocess.CalledProcessError) as error:
            print(f"{workflow}: {error}", file=sys.stderr)
            failed.append(workflow)
    if failed:
        raise SystemExit(f"failed to dispatch or confirm: {', '.join(failed)}")


if __name__ == "__main__":
    main()
