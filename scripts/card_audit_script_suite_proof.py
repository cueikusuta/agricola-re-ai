"""Verify that Script test suites already passed on this pull request merge tree."""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from typing import Any, Callable

SCRIPT_WORKFLOW_PATH = ".github/workflows/script-tests.yml"
CHECK_NAME = "Python unittest discovery"
DETAILS_PATTERN = re.compile(r"/actions/runs/(\d+)/job/(\d+)")


def gh_api(repo: str, endpoint: str) -> Any:
    result = subprocess.run(
        ["gh", "api", f"repos/{repo}/{endpoint}"],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(result.stdout)


def matching_run(run: dict[str, Any], pr: str, head: str, base: str) -> bool:
    if run.get("event") != "pull_request":
        return False
    if run.get("path") != SCRIPT_WORKFLOW_PATH:
        return False
    if run.get("head_sha") != head:
        return False
    if run.get("status") != "completed" or run.get("conclusion") != "success":
        return False
    return any(
        str(item.get("number")) == str(pr)
        and item.get("head", {}).get("sha") == head
        and item.get("base", {}).get("sha") == base
        for item in run.get("pull_requests", [])
    )


def matching_job(job: dict[str, Any], job_id: str, head: str) -> bool:
    return (
        str(job.get("id")) == job_id
        and job.get("name") == CHECK_NAME
        and job.get("head_sha") == head
        and job.get("status") == "completed"
        and job.get("conclusion") == "success"
    )


def verified(
    repo: str,
    pr: str,
    head: str,
    base: str,
    api: Callable[[str, str], Any] = gh_api,
) -> bool:
    try:
        checks = api(
            repo,
            f"commits/{head}/check-runs?check_name=Python%20unittest%20discovery&per_page=100",
        )
        for check in checks.get("check_runs", []):
            if (
                check.get("name") != CHECK_NAME
                or check.get("status") != "completed"
                or check.get("conclusion") != "success"
            ):
                continue
            match = DETAILS_PATTERN.search(str(check.get("details_url", "")))
            if not match:
                continue
            run_id, job_id = match.groups()
            run = api(repo, f"actions/runs/{run_id}")
            if not matching_run(run, pr, head, base):
                continue
            jobs = api(repo, f"actions/runs/{run_id}/jobs?per_page=100")
            if any(
                matching_job(job, job_id, head) for job in jobs.get("jobs", [])
            ):
                return True
    except Exception:
        return False
    return False


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr", required=True)
    parser.add_argument("--head", required=True)
    parser.add_argument("--base", required=True)
    args = parser.parse_args(argv)
    try:
        result = verified(args.repo, args.pr, args.head, args.base)
    except Exception:
        result = False
    print("true" if result else "false")
    return 0


if __name__ == "__main__":
    sys.exit(main())
