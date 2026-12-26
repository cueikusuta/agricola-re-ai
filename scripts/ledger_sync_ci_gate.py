#!/usr/bin/env python3
"""Fail-closed classification of the public workflow-run snapshot for one sync head.

This helper never obtains a token, calls the API, or changes a repository.
The caller must request the whole first page of the exact SHA/event query.
"""
import json
import re
import sys


# All status-only data PRs use these repository workflows. Match the two
# path-specific workflows against the actual already-verified bot commit,
# not the new generated tree or the subset of runs visible so far.
ALWAYS = frozenset({"Rust CI", "Pipeline Gates", "Script test suites"})
TERMINAL = frozenset({"success", "failure", "neutral", "cancelled", "skipped", "stale", "timed_out"})
LEDGER = "data/bga-card-base-ledger.csv"
SPEC_PREFIX = "data/bga-card-specs/"


def expected_workflows(paths):
    paths = set(paths)
    if not paths or any(
        path != LEDGER
        and not (path.startswith(SPEC_PREFIX) and path.endswith(".json"))
        for path in paths
    ):
        raise ValueError("unexpected sync commit paths")
    expected = set(ALWAYS)
    if LEDGER in paths:
        expected.add("Card and player audits")
    if any(path.startswith(SPEC_PREFIX) for path in paths):
        expected.add("BGA Card Spec Contract")
    return expected


def classify(snapshot, head_sha, repository, branch, expected):
    """Return active/approval_required/registration_pending/idle; reject bad evidence."""
    if not re.fullmatch(r"[0-9a-f]{40}", head_sha):
        raise ValueError("invalid head SHA")
    if not isinstance(expected, (set, frozenset)) or not ALWAYS < expected <= (
        ALWAYS | {"Card and player audits", "BGA Card Spec Contract"}
    ):
        raise ValueError("invalid expected workflows")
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
    visible = set()
    active = False
    approval = False
    for row in rows:
        if (
            not isinstance(row, dict)
            or row.get("head_sha") != head_sha
            or row.get("head_branch") != branch
            or row.get("event") != "pull_request"
            or (row.get("repository") or {}).get("full_name") != repository
            or (row.get("head_repository") or {}).get("full_name") != repository
            or not isinstance(row.get("status"), str)
            or not isinstance(row.get("name"), str)
            or not row["name"]
            or type(row.get("id")) is not int
            or row["id"] in run_ids
        ):
            raise ValueError("workflow-run identity mismatch")
        run_ids.add(row["id"])
        visible.add(row["name"])
        # GITHUB_TOKEN-created pull_request runs may report completed with
        # action_required while still awaiting human approval. Keep that
        # very head until the pending approval/run has actually finished.
        if row["status"] == "action_required" or row.get("conclusion") == "action_required":
            approval = True
        elif row["status"] != "completed":
            active = True
        elif row.get("conclusion") not in TERMINAL:
            # An unknown/missing completed conclusion does not prove idle.
            active = True

    if approval:
        return "approval_required"
    if active:
        return "active"
    # One fast workflow can complete before another is registered. Missing
    # expected names cannot prove idle, even with a nonempty API response.
    if not expected <= visible:
        return "registration_pending"
    return "idle"


def self_test():
    head = "a" * 40
    repo = "owner/repo"
    branch = "ledger-sync/auto"
    expected = expected_workflows([LEDGER, SPEC_PREFIX + "A001.json"])
    assert expected == ALWAYS | {"Card and player audits", "BGA Card Spec Contract"}
    assert expected_workflows([LEDGER]) == ALWAYS | {"Card and player audits"}
    assert expected_workflows([SPEC_PREFIX + "A001.json"]) == ALWAYS | {"BGA Card Spec Contract"}

    def row(run_id=1, status="completed", name="Rust CI", **changes):
        data = {
            "id": run_id,
            "head_sha": head,
            "head_branch": branch,
            "event": "pull_request",
            "repository": {"full_name": repo},
            "head_repository": {"full_name": repo},
            "status": status,
            "name": name,
            "conclusion": "success" if status == "completed" else None,
        }
        data.update(changes)
        return data

    def state(rows):
        return classify({"total_count": len(rows), "workflow_runs": rows}, head, repo, branch, expected)

    complete = [row(i, name=name) for i, name in enumerate(sorted(expected), 1)]
    assert state([]) == "registration_pending"
    assert state([row()]) == "registration_pending"
    assert state(complete[:-1]) == "registration_pending"
    assert state(complete) == "idle"
    assert state([row(conclusion="action_required")]) == "approval_required"
    assert state(complete + [row(99, status="action_required")]) == "approval_required"
    assert state(complete + [row(99, conclusion="action_required")]) == "approval_required"
    for status in ["queued", "in_progress", "waiting", "pending", "requested", "unknown"]:
        assert state(complete + [row(99, status)]) == "active"
    assert state(complete + [row(99, conclusion=None)]) == "active"
    assert state(complete + [row(99, conclusion="failure")]) == "idle"

    for bad in [
        {"total_count": 2, "workflow_runs": [row()]},
        {"total_count": 101, "workflow_runs": [row(i) for i in range(101)]},
        {"total_count": 1, "workflow_runs": [row(head_sha="b" * 40)]},
        {"total_count": 1, "workflow_runs": [row(head_branch="other")]},
        {"total_count": 1, "workflow_runs": [row(event="push")]},
        {"total_count": 1, "workflow_runs": [row(head_repository={"full_name": "fork/repo"})]},
        {"total_count": 2, "workflow_runs": [row(), row()]},
        {"total_count": 1, "workflow_runs": [row(status=None)]},
        {"total_count": 1, "workflow_runs": [row(name=None)]},
    ]:
        try:
            classify(bad, head, repo, branch, expected)
        except ValueError:
            continue
        raise AssertionError("malformed snapshot accepted")


def main():
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        print("ledger CI gate self-test passed")
        return 0
    try:
        if sys.argv[1:] == ["--expected-workflows"]:
            raw = sys.stdin.buffer.read()
            if not raw.endswith(b"\0"):
                raise ValueError("invalid path list")
            paths = raw[:-1].decode("utf-8").split("\0")
            print(json.dumps(sorted(expected_workflows(paths))))
            return 0
        if len(sys.argv) != 5:
            return 2
        names = json.loads(sys.argv[4])
        if not isinstance(names, list) or not all(isinstance(name, str) for name in names):
            raise ValueError("invalid expected list")
        print(classify(json.load(sys.stdin), *sys.argv[1:4], set(names)))
    except (ValueError, TypeError, AttributeError):
        print("invalid or incomplete workflow-run evidence; retain sync head", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
