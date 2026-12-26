#!/usr/bin/env python3
"""Fail-closed classification of the public workflow-run snapshot for one sync head.

This helper never obtains a token, calls the API, or changes a repository.
The caller must request the whole first page of the exact SHA/event query.
"""
import json
import re
import sys


def classify(snapshot, head_sha, repository, branch):
    """Return active/idle/empty; reject incomplete or unrelated evidence."""
    if not re.fullmatch(r"[0-9a-f]{40}", head_sha):
        raise ValueError("invalid head SHA")
    if not isinstance(snapshot, dict):
        raise ValueError("invalid workflow-run snapshot")
    rows = snapshot.get("workflow_runs")
    total = snapshot.get("total_count")
    if (
        not isinstance(rows, list)
        or type(total) is not int
        or total != len(rows)
        or not 0 <= total <= 100
    ):
        raise ValueError("incomplete workflow-run snapshot")
    run_ids = set()
    active = False
    for row in rows:
        if (
            not isinstance(row, dict)
            or row.get("head_sha") != head_sha
            or row.get("head_branch") != branch
            or row.get("event") != "pull_request"
            or (row.get("repository") or {}).get("full_name") != repository
            or (row.get("head_repository") or {}).get("full_name") != repository
            or not isinstance(row.get("status"), str)
            or type(row.get("id")) is not int
            or row["id"] in run_ids
        ):
            raise ValueError("workflow-run identity mismatch")
        run_ids.add(row["id"])
        # Unknown statuses cannot prove that a run is finished.
        active |= row["status"] != "completed"
    if not rows:
        return "empty"
    return "active" if active else "idle"


def self_test():
    head = "a" * 40
    repo = "owner/repo"
    branch = "ledger-sync/auto"

    def row(run_id=1, status="completed", **changes):
        data = {
            "id": run_id,
            "head_sha": head,
            "head_branch": branch,
            "event": "pull_request",
            "repository": {"full_name": repo},
            "head_repository": {"full_name": repo},
            "status": status,
        }
        data.update(changes)
        return data

    def state(rows):
        return classify({"total_count": len(rows), "workflow_runs": rows}, head, repo, branch)

    assert state([]) == "empty"
    assert state([row(conclusion="action_required")]) == "idle"
    for status in ["queued", "in_progress", "waiting", "pending", "requested", "unknown"]:
        assert state([row(1), row(2, status)]) == "active"
    assert state([row(1, conclusion="success"), row(2, conclusion="failure")]) == "idle"

    for bad in [
        {"total_count": 2, "workflow_runs": [row()]},
        {"total_count": 101, "workflow_runs": [row(i) for i in range(101)]},
        {"total_count": 1, "workflow_runs": [row(head_sha="b" * 40)]},
        {"total_count": 1, "workflow_runs": [row(head_branch="other")]},
        {"total_count": 1, "workflow_runs": [row(event="push")]},
        {"total_count": 1, "workflow_runs": [row(head_repository={"full_name": "fork/repo"})]},
        {"total_count": 2, "workflow_runs": [row(), row()]},
        {"total_count": 1, "workflow_runs": [row(status=None)]},
    ]:
        try:
            classify(bad, head, repo, branch)
        except ValueError:
            continue
        raise AssertionError("malformed snapshot accepted")


def main():
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        print("ledger CI gate self-test passed")
        return 0
    if len(sys.argv) != 4:
        return 2
    try:
        print(classify(json.load(sys.stdin), *sys.argv[1:]))
    except (ValueError, TypeError, AttributeError):
        print("invalid or incomplete workflow-run evidence; retain sync head", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
