#!/usr/bin/env python3
"""Mirror a validated ledger override into the required gate check run.

The required `Ledger pre-merge gate` workflow runs only on PR open, new commits,
and reopen. Override label/comment events are handled here instead so ordinary
label changes do not start the required workflow. A valid override creates a
successful check run named `Ledger pre-merge gate` on the current PR head SHA.
When a previously written override success is no longer backed by a valid
override, this script records a failing check run so the required context never
stays green on stale override state.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.ledger_premerge_gate import (  # noqa: E402
    OVERRIDE_LABEL,
    fetch_override_context,
    find_valid_override,
)

CHECK_NAME = "Ledger pre-merge gate"
OVERRIDE_TITLE = "Ledger gate override applied"


def _gh_json(*args: str) -> object:
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output)


def _api_post(path: str, payload: dict) -> None:
    subprocess.run(
        ["gh", "api", "-X", "POST", path, "--input", "-"],
        input=json.dumps(payload),
        text=True,
        check=True,
    )


def list_check_runs(repo: str, head_sha: str) -> list[dict]:
    data = _gh_json(
        "api",
        f"repos/{repo}/commits/{head_sha}/check-runs?check_name={CHECK_NAME.replace(' ', '%20')}&per_page=100",
    )
    runs = data.get("check_runs") if isinstance(data, dict) else None
    return [run for run in runs or [] if isinstance(run, dict) and run.get("name") == CHECK_NAME]


def _title(run: dict) -> str:
    output = run.get("output")
    return output.get("title", "") if isinstance(output, dict) else ""


def create_check_run(repo: str, head_sha: str, conclusion: str, title: str, summary: str) -> None:
    _api_post(
        f"repos/{repo}/check-runs",
        {
            "name": CHECK_NAME,
            "head_sha": head_sha,
            "status": "completed",
            "conclusion": conclusion,
            "output": {"title": title, "summary": summary},
        },
    )


def reconcile(repo: str, pr: int, allowed_actors: set[str]) -> dict:
    pr_view = _gh_json("pr", "view", str(pr), "--repo", repo, "--json", "headRefOid,baseRefOid")
    head_sha = pr_view.get("headRefOid")
    base_sha = pr_view.get("baseRefOid")
    if not isinstance(head_sha, str) or not isinstance(base_sha, str) or not head_sha or not base_sha:
        raise SystemExit("missing PR head/base sha")
    labels, comments = fetch_override_context(repo, pr)
    valid = find_valid_override(labels, comments, head_sha, base_sha, allowed_actors)
    runs = list_check_runs(repo, head_sha)
    runs.sort(key=lambda run: run.get("id", 0))
    latest = runs[-1] if runs else None
    if valid:
        create_check_run(
            repo,
            head_sha,
            "success",
            OVERRIDE_TITLE,
            f"Valid override by {valid['actor']} for head {head_sha} on base {base_sha}.",
        )
        return {"action": "success", "actor": valid["actor"], "head_sha": head_sha}
    if latest is not None and _title(latest) == OVERRIDE_TITLE and latest.get("conclusion") == "success":
        create_check_run(
            repo,
            head_sha,
            "failure",
            "Ledger gate override no longer valid",
            (
                "The override label or valid override comment for this head/base is no longer present. "
                "Push a new commit or restore a valid override to re-evaluate the required gate."
            ),
        )
        return {"action": "invalidate", "head_sha": head_sha}
    return {"action": "noop", "head_sha": head_sha}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--override-actors", default="")
    args = parser.parse_args(argv)
    allowed = {actor.strip() for actor in args.override_actors.split(",") if actor.strip()}
    result = reconcile(args.repo, args.pr, allowed)
    print(
        f"LEDGER_OVERRIDE_CHECK action={result['action']} head_sha={result['head_sha']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
