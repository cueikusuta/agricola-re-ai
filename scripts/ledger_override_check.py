#!/usr/bin/env python3
"""Publish an override-triggered gate evaluation as the required check run.

`ledger-gate-override.yml` runs the same scope and gate evaluation as the
required `Ledger pre-merge gate` workflow on override label/comment events.
This helper publishes the real gate exit code to the PR head SHA through the
Checks API under the required check name. Only clean (rc=0) or valid-override
(rc=3) gate results become success; any error, stale base, or drift result
becomes failure.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys

CHECK_NAME = "Ledger pre-merge gate"


def conclusion_for_rc(rc: int) -> str:
    return "success" if rc in (0, 3) else "failure"


def title_for_rc(rc: int) -> str:
    if rc == 0:
        return "Ledger pre-merge gate passed"
    if rc == 3:
        return "Ledger gate override applied"
    if rc == 1:
        return "Ledger pre-merge gate failed"
    return f"Ledger pre-merge gate error (rc={rc})"


def _gh_json(*args: str) -> object:
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output)


def create_check_run(repo: str, head_sha: str, rc: int, summary: str) -> None:
    payload = {
        "name": CHECK_NAME,
        "head_sha": head_sha,
        "status": "completed",
        "conclusion": conclusion_for_rc(rc),
        "output": {
            "title": title_for_rc(rc),
            "summary": summary or f"Ledger gate rc={rc}",
        },
    }
    subprocess.run(
        ["gh", "api", "-X", "POST", f"repos/{repo}/check-runs", "--input", "-"],
        input=json.dumps(payload),
        text=True,
        check=True,
    )


def publish(repo: str, pr: int, rc: int, summary: str) -> dict:
    pr_view = _gh_json("pr", "view", str(pr), "--repo", repo, "--json", "headRefOid")
    head_sha = pr_view.get("headRefOid")
    if not isinstance(head_sha, str) or not head_sha:
        raise SystemExit("missing PR head sha")
    create_check_run(repo, head_sha, rc, summary)
    return {"action": conclusion_for_rc(rc), "head_sha": head_sha, "rc": rc}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--rc", type=int, required=True)
    parser.add_argument("--summary", required=True)
    args = parser.parse_args(argv)
    summary = ""
    try:
        with open(args.summary, "r", encoding="utf-8", errors="replace") as handle:
            summary = handle.read()[-4000:]
    except OSError:
        summary = f"Ledger gate rc={args.rc}"
    result = publish(args.repo, args.pr, args.rc, summary)
    print(
        f"LEDGER_OVERRIDE_CHECK action={result['action']} rc={args.rc} head_sha={result['head_sha']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
