#!/usr/bin/env python3
"""Compact, token-efficient GitHub PR & CI status summary via `gh`.

Usage:
  python scripts/pr_brief.py                 # Compact table of open PRs (default limit 15)
  python scripts/pr_brief.py --limit 10      # Custom limit (capped at 30)
  python scripts/pr_brief.py 123             # Compact digest of PR #123
  python scripts/pr_brief.py 123 --watch     # Wait for checks in 1 command, then print digest
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from collections import Counter


def run_gh(args: list[str]) -> tuple[int, str, str]:
    proc = subprocess.run(
        ["gh", *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return proc.returncode, proc.stdout, proc.stderr


def summarize_checks(rollup: list[dict] | None) -> tuple[str, list[dict]]:
    if not rollup:
        return "none | CI required: missing", []
    counts: Counter[str] = Counter()
    notable: list[dict] = []
    required_states: set[str] = set()
    for item in rollup:
        state = (item.get("conclusion") or item.get("state") or item.get("status") or "UNKNOWN").upper()
        if state == "SUCCESS":
            result = "pass"
        elif state == "SKIPPED":
            result = "skip"
        elif state == "NEUTRAL":
            result = "neutral"
        elif state in ("FAILURE", "ERROR", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"):
            result = "fail"
        else:
            result = "pending"
        counts[result] += 1
        is_required = (item.get("name") or item.get("context")) == "CI required"
        if is_required:
            required_states.add(result)
        if result in ("fail", "pending") or (is_required and result != "pass"):
            notable.append(item)
    required = next(
        (state for state in ("fail", "pending", "skip", "neutral", "pass") if state in required_states),
        "missing",
    )
    summary = (
        f"P:{counts['pass']} F:{counts['fail']} W:{counts['pending']} "
        f"S:{counts['skip']} N:{counts['neutral']} | CI required: {required}"
    )
    return summary, notable


def one_line(text: str, max_len: int = 220) -> str:
    compact = " ".join((text or "").split())
    if len(compact) <= max_len:
        return compact
    return compact[: max_len - 1] + "…"


def list_prs(limit: int, state: str) -> int:
    capped = max(1, min(limit, 30))
    fields = (
        "number,title,state,isDraft,headRefName,baseRefName,"
        "mergeable,reviewDecision,updatedAt,statusCheckRollup"
    )
    rc, out, err = run_gh(["pr", "list", "--state", state, "--limit", str(capped), "--json", fields])
    if rc != 0:
        sys.stderr.write(err or f"gh pr list failed (exit {rc})\n")
        return rc
    prs = json.loads(out or "[]")
    if not prs:
        print(f"No {state} PRs.")
        return 0
    print("#PR   | Merge     | Review          | Checks (P=pass F=fail W=waiting S=skip N=neutral) | Branch -> Base | Title")
    print("-" * 100)
    for pr in prs:
        num = pr.get("number")
        draft = "DRAFT" if pr.get("isDraft") else pr.get("state", "")
        mergeable = pr.get("mergeable") or "?"
        if draft == "DRAFT":
            mergeable = f"DRAFT/{mergeable}"
        review = pr.get("reviewDecision") or "-"
        chk_str, _ = summarize_checks(pr.get("statusCheckRollup"))
        head = (pr.get("headRefName") or "")[:28]
        base = (pr.get("baseRefName") or "")[:12]
        title = one_line(pr.get("title") or "", 64)
        print(f"#{num:<4} | {mergeable:<9} | {review:<15} | {chk_str:<15} | {head} -> {base} | {title}")
    return 0


def view_pr(pr_number: int, watch: bool) -> int:
    if watch:
        proc = subprocess.run(["gh", "pr", "checks", str(pr_number), "--watch", "--interval", "15"])
        if proc.returncode not in (0, 1):
            print(f"[watch exited with code {proc.returncode}]")
    fields = (
        "number,title,url,state,isDraft,headRefName,baseRefName,headRefOid,"
        "mergeable,mergeStateStatus,reviewDecision,additions,deletions,changedFiles,"
        "files,statusCheckRollup,comments,reviews"
    )
    rc, out, err = run_gh(["pr", "view", str(pr_number), "--json", fields])
    if rc != 0:
        sys.stderr.write(err or f"gh pr view failed (exit {rc})\n")
        return rc
    pr = json.loads(out)
    chk_str, notable = summarize_checks(pr.get("statusCheckRollup"))
    sha = (pr.get("headRefOid") or "")[:10]
    print(f"PR #{pr.get('number')}: {pr.get('title')}")
    print(f"URL: {pr.get('url')}")
    print(
        f"State: {pr.get('state')} (draft={pr.get('isDraft')}) | "
        f"{pr.get('headRefName')} ({sha}) -> {pr.get('baseRefName')}"
    )
    print(
        f"Merge: {pr.get('mergeable')}/{pr.get('mergeStateStatus')} | "
        f"Review: {pr.get('reviewDecision') or '-'} | "
        f"Diff: +{pr.get('additions', 0)}/-{pr.get('deletions', 0)} ({pr.get('changedFiles', 0)} files)"
    )
    print(f"Checks: {chk_str}")
    if notable:
        print("Non-passing checks:")
        for item in notable[:15]:
            name = item.get("name") or item.get("context") or "check"
            st = item.get("conclusion") or item.get("state") or item.get("status") or "?"
            url = item.get("detailsUrl") or item.get("targetUrl") or ""
            print(f"  - [{st}] {name} {url}")
    files = pr.get("files") or []
    if files:
        print(f"Changed files (showing up to 25 of {len(files)}):")
        for f in files[:25]:
            print(f"  - {f.get('path')} (+{f.get('additions', 0)}/-{f.get('deletions', 0)})")
    reviews = pr.get("reviews") or []
    if reviews:
        print(f"Recent reviews (last 3 of {len(reviews)}):")
        for rv in reviews[-3:]:
            author = (rv.get("author") or {}).get("login") or "?"
            print(f"  - {author} [{rv.get('state')}]: {one_line(rv.get('body') or '', 180)}")
    comments = pr.get("comments") or []
    if comments:
        print(f"Recent comments (last 3 of {len(comments)}):")
        for cm in comments[-3:]:
            author = (cm.get("author") or {}).get("login") or "?"
            print(f"  - {author}: {one_line(cm.get('body') or '', 180)}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Compact PR & CI summary via gh.")
    parser.add_argument("pr", nargs="?", type=int, help="Optional PR number to inspect")
    parser.add_argument("--limit", type=int, default=15, help="Max PRs to list (default 15, max 30)")
    parser.add_argument("--state", choices=["open", "closed", "merged", "all"], default="open")
    parser.add_argument("--watch", action="store_true", help="Wait for PR checks to finish before printing digest")
    args = parser.parse_args()
    if args.pr is not None:
        return view_pr(args.pr, args.watch)
    return list_prs(args.limit, args.state)


if __name__ == "__main__":
    raise SystemExit(main())
