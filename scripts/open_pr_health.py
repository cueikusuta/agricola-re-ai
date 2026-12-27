#!/usr/bin/env python3
"""Read-only open PR health report for agricola-re-ai.

Uses only the ``gh`` CLI and the Python standard library.  The report
reproduces the manual triage we ran on 2026-12-27: Draft/non-Draft, CI
state, review verdict, mergeability, age, and diff size for every open PR.

Usage::

    python scripts/open_pr_health.py
    python scripts/open_pr_health.py --json
    python scripts/open_pr_health.py --repo cueikusuta/agricola-re-ai --limit 200
"""
from __future__ import annotations

import argparse
import concurrent.futures
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[1]

FAILING_CONCLUSIONS = {
    "FAILURE",
    "TIMED_OUT",
    "STARTUP_FAILURE",
    "ACTION_REQUIRED",
    "CANCELLED",
    "ERROR",
}
PASS_CONCLUSIONS = {"SUCCESS", "SKIPPED", "NEUTRAL"}

REVIEW_PASS = re.compile(r"判定\s*[:：]\s*\*{0,2}合格")
REVIEW_FAIL = re.compile(r"判定\s*[:：]\s*\*{0,2}不合格")
REQUEST_CHANGES = re.compile(r"request[_ ]changes|REQUEST CHANGES|修正依頼")
ATELIER_APPROVE = re.compile(r'"verdict"\s*:\s*"approve"')
ATELIER_REJECT = re.compile(r'"verdict"\s*:\s*"request_changes"')

PR_FIELDS = (
    "number,title,isDraft,mergeable,mergeStateStatus,reviewDecision,labels,"
    "headRefOid,createdAt,updatedAt,author,files,statusCheckRollup,reviews,comments"
)


def gh_json(args: list[str], repo: str | None = None) -> Any:
    command = ["gh", *args]
    if repo and "--repo" not in command:
        command.extend(["--repo", repo])
    output = subprocess.check_output(command, cwd=ROOT)
    return json.loads(output or b"null")


def check_conclusion(check: dict[str, Any]) -> str:
    return str(check.get("conclusion") or check.get("state") or "").upper()


def classify_ci(checks: list[dict[str, Any]]) -> str:
    if not checks:
        return "no_checks"
    if any(check_conclusion(check) in FAILING_CONCLUSIONS for check in checks):
        return "failing"
    if any(
        str(check.get("status") or "").upper() not in ("", "COMPLETED")
        or str(check.get("state") or "").upper() in ("PENDING", "EXPECTED")
        for check in checks
    ):
        return "pending"
    required = next(
        (
            check
            for check in checks
            if (check.get("name") or check.get("context")) == "CI required"
        ),
        None,
    )
    if required is not None:
        return "green" if check_conclusion(required) == "SUCCESS" else "other"
    if all(check_conclusion(check) in PASS_CONCLUSIONS for check in checks):
        return "green_no_required"
    return "other"


def _event_time(item: dict[str, Any]) -> str:
    return str(
        item.get("submittedAt")
        or item.get("createdAt")
        or item.get("updatedAt")
        or ""
    )


def review_verdict(pr: dict[str, Any]) -> str:
    decision = str(pr.get("reviewDecision") or "").upper()
    if decision == "APPROVED":
        return "pass"
    if decision == "CHANGES_REQUESTED":
        return "fail"
    events: list[tuple[str, str]] = []
    for review in pr.get("reviews") or []:
        events.append((_event_time(review), str(review.get("body") or "")))
    for comment in pr.get("comments") or []:
        events.append((_event_time(comment), str(comment.get("body") or "")))
    events.sort(key=lambda item: item[0])
    verdict = "none"
    for _, body in events:
        is_fail = bool(
            REVIEW_FAIL.search(body)
            or REQUEST_CHANGES.search(body)
            or ATELIER_REJECT.search(body)
        )
        is_pass = bool(REVIEW_PASS.search(body) or ATELIER_APPROVE.search(body))
        if is_fail:
            verdict = "fail"
        elif is_pass:
            verdict = "pass"
    return verdict


def parse_iso(value: str) -> datetime:
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def age_days(created_at: str, now: datetime) -> float:
    return round(max(0.0, (now - parse_iso(created_at)).total_seconds() / 86400), 1)


def diff_stats(files: list[dict[str, Any]] | None) -> dict[str, int]:
    rows = files or []
    return {
        "changed_files": len(rows),
        "additions": sum(int(row.get("additions") or 0) for row in rows),
        "deletions": sum(int(row.get("deletions") or 0) for row in rows),
    }


def normalize_pr(pr: dict[str, Any], now: datetime) -> dict[str, Any]:
    checks = pr.get("statusCheckRollup") or []
    files = pr.get("files") or []
    stats = diff_stats(files)
    author = pr.get("author") or {}
    labels = pr.get("labels") or []
    return {
        "number": int(pr["number"]),
        "title": pr.get("title") or "",
        "author": author.get("login") if isinstance(author, dict) else str(author),
        "is_draft": bool(pr.get("isDraft")),
        "created_at": pr.get("createdAt") or "",
        "age_days": age_days(str(pr.get("createdAt") or "1970-01-01T00:00:00Z"), now),
        "ci": classify_ci(checks),
        "ci_required": next(
            (
                check_conclusion(check)
                for check in checks
                if (check.get("name") or check.get("context")) == "CI required"
            ),
            None,
        ),
        "review": review_verdict(pr),
        "mergeable": pr.get("mergeable") or "UNKNOWN",
        "merge_state": pr.get("mergeStateStatus") or "UNKNOWN",
        "labels": sorted(str(label.get("name")) for label in labels if label.get("name")),
        **stats,
    }


def summarize(records: list[dict[str, Any]]) -> dict[str, Any]:
    def counts(key: str) -> dict[str, int]:
        result: dict[str, int] = {}
        for record in records:
            value = str(record.get(key))
            result[value] = result.get(value, 0) + 1
        return dict(sorted(result.items()))

    clean = lambda r: r["mergeable"] == "MERGEABLE" and r["merge_state"] == "CLEAN"
    green = lambda r: r["ci"] in ("green", "green_no_required")

    return {
        "total": len(records),
        "drafts": sum(1 for r in records if r["is_draft"]),
        "non_drafts": sum(1 for r in records if not r["is_draft"]),
        "ci": counts("ci"),
        "review": counts("review"),
        "mergeable": counts("mergeable"),
        "merge_state": counts("merge_state"),
        "ready_clean": sorted(
            r["number"]
            for r in records
            if not r["is_draft"] and green(r) and r["review"] == "pass" and clean(r)
        ),
        "draft_ready_clean": sorted(
            r["number"]
            for r in records
            if r["is_draft"] and green(r) and r["review"] == "pass" and clean(r)
        ),
        "pass_conflicting": sorted(
            r["number"]
            for r in records
            if green(r) and r["review"] == "pass" and not clean(r)
        ),
        "green_unreviewed": sorted(
            r["number"] for r in records if green(r) and r["review"] == "none"
        ),
        "failing": sorted(r["number"] for r in records if r["ci"] == "failing"),
    }


def render_markdown(report: dict[str, Any], generated_at: datetime) -> str:
    summary = report["summary"]
    lines = [
        "# Open PR health",
        "",
        f"Generated: {generated_at.isoformat(timespec='seconds')}",
        "",
        f"- total: {summary['total']} (draft {summary['drafts']} / non-draft {summary['non_drafts']})",
        f"- CI: {summary['ci']}",
        f"- review: {summary['review']}",
        f"- mergeable: {summary['mergeable']}",
        f"- mergeStateStatus: {summary['merge_state']}",
        f"- pass + CI green + clean (non-draft): {summary['ready_clean']}",
        f"- pass + CI green + clean (draft): {summary['draft_ready_clean']}",
        f"- pass + CI green but not clean: {summary['pass_conflicting']}",
        f"- CI green and unreviewed: {len(summary['green_unreviewed'])}",
        f"- CI failing: {len(summary['failing'])}",
        "",
    ]
    by_number = {record["number"]: record for record in report["prs"]}

    def section(title: str, numbers: list[int]) -> None:
        lines.append(f"## {title}")
        if not numbers:
            lines.append("(none)")
            lines.append("")
            return
        for number in numbers:
            record = by_number[number]
            lines.append(
                f"- #{number} [{record['ci']}/{record['review']}/"
                f"{record['mergeable']}/{record['merge_state']}] "
                f"{record['age_days']}d +{record['additions']}/-{record['deletions']} "
                f"{record['title']}"
            )
        lines.append("")

    section("Pass + CI green + clean (non-draft)", summary["ready_clean"])
    section("Pass + CI green + clean (draft)", summary["draft_ready_clean"])
    section("Pass + CI green but not clean", summary["pass_conflicting"])
    section("CI green, review verdict not recorded", summary["green_unreviewed"])
    section("CI failing", summary["failing"])
    return "\n".join(lines).rstrip() + "\n"


def collect_open_prs(
    limit: int = 500, repo: str | None = None, workers: int = 6
) -> list[dict[str, Any]]:
    listing = gh_json(
        ["pr", "list", "--state", "open", "--limit", str(limit), "--json", "number"],
        repo=repo,
    )
    numbers = [int(row["number"]) for row in listing or []]

    def fetch(number: int) -> dict[str, Any]:
        return gh_json(["pr", "view", str(number), "--json", PR_FIELDS], repo=repo)

    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, workers)) as pool:
        return list(pool.map(fetch, numbers))


def build_report(
    raw_prs: list[dict[str, Any]], now: datetime | None = None
) -> dict[str, Any]:
    generated_at = now or datetime.now(timezone.utc)
    records = sorted(
        (normalize_pr(pr, generated_at) for pr in raw_prs),
        key=lambda row: row["number"],
    )
    return {
        "generated_at": generated_at.isoformat(timespec="seconds"),
        "summary": summarize(records),
        "prs": records,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", help="owner/repo (default: current gh repository)")
    parser.add_argument("--limit", type=int, default=500, help="max open PRs to fetch")
    parser.add_argument("--workers", type=int, default=6, help="parallel gh view workers")
    parser.add_argument("--json", action="store_true", help="emit JSON instead of Markdown")
    parser.add_argument(
        "--now",
        help="ISO timestamp used for age calculation (default: current UTC)",
    )
    args = parser.parse_args(argv)
    now = parse_iso(args.now) if args.now else datetime.now(timezone.utc)
    try:
        raw = collect_open_prs(args.limit, args.repo, args.workers)
    except (subprocess.CalledProcessError, OSError, ValueError) as error:
        print(f"open_pr_health: gh failed: {error}", file=sys.stderr)
        return 1
    report = build_report(raw, now=now)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
    else:
        print(render_markdown(report, now), end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
