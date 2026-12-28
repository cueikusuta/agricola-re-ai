#!/usr/bin/env python3
"""Publish an override-triggered gate evaluation as the required check run.

`ledger-gate-override.yml` runs the same scope and required-mode gate
evaluation as the required `Ledger pre-merge gate` workflow on override
label/comment events. This helper verifies that the PR head, base SHA, and
current base ref still match the evaluated identity, then publishes the real
gate exit code to that exact head SHA through the Checks API under the
required check name. Only clean (rc=0) or valid-override (rc=3) gate results
become success; errors, stale bases, and drift become failure. A head/base
mismatch or unknown identity aborts without publishing a success to another
SHA.
"""

from __future__ import annotations

import argparse
import json
import subprocess

CHECK_NAME = "Ledger pre-merge gate"


class IdentityError(RuntimeError):
    pass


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
            "summary": (summary or f"Ledger gate rc={rc}") + f"\n\ngate_rc={rc}",
        },
    }
    subprocess.run(
        ["gh", "api", "-X", "POST", f"repos/{repo}/check-runs", "--input", "-"],
        input=json.dumps(payload),
        text=True,
        check=True,
    )


def verify_identity(
    repo: str, pr: int, head_sha: str, base_sha: str, base_ref: str
) -> None:
    if not head_sha or not base_sha or not base_ref:
        raise IdentityError("missing evaluated PR identity")
    pr_view = _gh_json(
        "pr", "view", str(pr), "--repo", repo, "--json", "headRefOid,baseRefOid,baseRefName"
    )
    if not isinstance(pr_view, dict):
        raise IdentityError("unexpected PR view payload")
    if (
        pr_view.get("headRefOid") != head_sha
        or pr_view.get("baseRefOid") != base_sha
        or pr_view.get("baseRefName") != base_ref
    ):
        raise IdentityError(
            "PR head/base changed since evaluation; refusing to publish a stale check"
        )
    current_base = _gh_json("api", f"repos/{repo}/git/ref/heads/{base_ref}")
    object_info = current_base.get("object") if isinstance(current_base, dict) else None
    if not isinstance(object_info, dict) or object_info.get("sha") != base_sha:
        raise IdentityError(
            "base branch advanced since evaluation; refusing to publish a stale check"
        )


def publish(
    repo: str,
    pr: int,
    rc: int,
    summary: str,
    head_sha: str,
    base_sha: str,
    base_ref: str,
) -> dict:
    try:
        verify_identity(repo, pr, head_sha, base_sha, base_ref)
    except Exception as exc:
        if head_sha:
            try:
                create_check_run(
                    repo,
                    head_sha,
                    2,
                    f"Identity verification failed; failing closed on evaluated head.\n{exc}",
                )
            except Exception:
                pass
        raise
    create_check_run(repo, head_sha, rc, summary)
    return {
        "action": conclusion_for_rc(rc),
        "head_sha": head_sha,
        "base_sha": base_sha,
        "rc": rc,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--rc", type=int, required=True)
    parser.add_argument("--head-sha", required=True)
    parser.add_argument("--base-sha", required=True)
    parser.add_argument("--base-ref", required=True)
    parser.add_argument("--summary", required=True)
    args = parser.parse_args(argv)
    summary = ""
    try:
        with open(args.summary, "r", encoding="utf-8", errors="replace") as handle:
            summary = handle.read()[-4000:]
    except OSError:
        summary = f"Ledger gate rc={args.rc}"
    result = publish(
        args.repo,
        args.pr,
        args.rc,
        summary,
        args.head_sha,
        args.base_sha,
        args.base_ref,
    )
    print(
        f"LEDGER_OVERRIDE_CHECK action={result['action']} rc={args.rc} "
        f"head_sha={result['head_sha']} base_sha={result['base_sha']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
