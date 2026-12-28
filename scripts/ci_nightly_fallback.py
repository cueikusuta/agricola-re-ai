"""Fallback dispatcher for the schedule-dependent gates (including ledger check).

GitHub Actions `schedule` is not firing for this repository. This script is
called from a `workflow_run`-triggered workflow and dispatches each heavy gate
again only when its latest main-branch run is completed and at least the
configured interval old. A dispatch is confirmed by observing its run id in the
Actions API before the job exits; an unknown or malformed timestamp fails closed.
"""

from datetime import datetime, timedelta, timezone
import json
import os
import re
import subprocess
import sys
import time


WORKFLOW_FILES = ("g0-gate.yml", "mode-verification.yml", "ledger-daily-check.yml", "web-e2e.yml")
# The daily ledger check file was introduced after the auto-PR stop. Count all
# its read-only triggers (schedule and workflow_dispatch) so a future schedule
# recovery does not cause a duplicate dispatch within the same 24h window.
EVENT_FILTERS = {
    "ledger-daily-check.yml": ("workflow_dispatch", "schedule"),
    "web-e2e.yml": ("workflow_dispatch", "schedule"),
}
TAG_PREFIX = "ci-nightly-gates"
DEFAULT_MIN_INTERVAL_SECONDS = 24 * 60 * 60
DEFAULT_VERIFY_TIMEOUT_SECONDS = 45
VERIFY_POLL_SECONDS = 3


def claim_tag_ref(workflow, now):
    stem = workflow.removesuffix(".yml")
    day = now.astimezone(timezone.utc).date().isoformat()
    return f"refs/tags/{TAG_PREFIX}/{stem}/{day}"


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


def list_runs(repo, workflow, limit=20, event=None):
    command = [
        "gh", "run", "list",
        "--repo", repo,
        "--workflow", workflow,
        "--branch", "main",
        "--limit", str(limit),
        "--json", "databaseId,createdAt,status,conclusion,event",
    ]
    if event:
        command.extend(["--event", event])
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    return json.loads(result.stdout)


def latest_runs(repo, workflow, limit=20):
    allowed_events = EVENT_FILTERS.get(workflow)
    if allowed_events:
        if isinstance(allowed_events, str):
            allowed_events = (allowed_events,)
        runs = []
        for event in allowed_events:
            runs.extend(list_runs(repo, workflow, limit, event=event))
    else:
        runs = list_runs(repo, workflow, limit)
    return sorted(
        runs,
        key=lambda run: parse_timestamp(run.get("createdAt")),
        reverse=True,
    )


def has_active_run(repo, workflow, limit=20):
    """A push-triggered main run with cancel-in-progress would be cancelled."""
    return any(
        run.get("status") != "completed"
        for run in list_runs(repo, workflow, limit)
    )


def new_dispatched_run(before_ids, runs):
    for run in runs:
        if run.get("databaseId") in before_ids:
            continue
        if run.get("event") == "workflow_dispatch":
            return run
    return None


def claim_tag(repo, workflow, now, sha):
    if not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("TARGET_SHA must be a full 40-character commit SHA")
    ref = claim_tag_ref(workflow, now)
    command = [
        "gh", "api", "-X", "POST", f"repos/{repo}/git/refs",
        "-f", f"ref={ref}", "-f", f"sha={sha}",
    ]
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode == 0:
        return ref
    output = f"{result.stdout}\n{result.stderr}".lower()
    if "already exists" in output:
        return None
    raise RuntimeError(f"tag claim failed for {ref}: {output.strip()}")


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
                f"{timeout_seconds}s; the claim tag was kept to prevent a duplicate"
            )
        time.sleep(VERIFY_POLL_SECONDS)


def main():
    repo = os.environ.get("GITHUB_REPOSITORY")
    if not repo:
        raise SystemExit("GITHUB_REPOSITORY is required")
    target_sha = os.environ.get("TARGET_SHA", "")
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
            if has_active_run(repo, workflow):
                print(f"skip {workflow}: a main run is already in progress")
                continue
            claim = claim_tag(repo, workflow, now, target_sha)
            if claim is None:
                print(f"skip {workflow}: claim tag already exists for today's UTC date")
                continue
            before_ids = {run.get("databaseId") for run in runs}
            print(f"dispatch {workflow}: no completed run within {min_interval}s; claimed {claim}")
            dispatch_and_confirm(repo, workflow, before_ids, verify_timeout)
        except (RuntimeError, ValueError, subprocess.CalledProcessError) as error:
            print(f"{workflow}: {error}", file=sys.stderr)
            failed.append(workflow)
    if failed:
        raise SystemExit(f"failed to dispatch or confirm: {', '.join(failed)}")


if __name__ == "__main__":
    main()
