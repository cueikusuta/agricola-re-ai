#!/usr/bin/env python3
"""Extract card scope from a PR's Card: lines and changed file paths."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

BODY_CARD_RE = re.compile(r"(?<![A-Z0-9_])[A-Z][0-9]{3}(?![A-Z0-9_])")
PATH_CARD_RE = re.compile(r"(?i)(?<![A-Z0-9])([A-E][0-9]{3})(?![A-Z0-9])")
SHARED_PREFIXES = ("src/", "tests/", "scripts/")
LEDGER_PATH = "data/bga-card-base-ledger.csv"


def cards_from_body(body: str) -> set[str]:
    cards: set[str] = set()
    for line in body.splitlines():
        match = re.match(r"(?i)^\s*card:\s*(.*)", line)
        if not match or match[1].startswith("<"):
            continue
        cards.update(BODY_CARD_RE.findall(match[1].upper()))
    return cards


def cards_from_changed_files(changed_files: list[str]) -> set[str]:
    cards: set[str] = set()
    for raw_path in changed_files:
        path = raw_path.strip()
        if not path:
            continue
        cards.update(match.upper() for match in PATH_CARD_RE.findall(path))
    return cards


def _is_shared_path(path: str) -> bool:
    normalized = path.strip().replace("\\", "/")
    if not normalized:
        return False
    if normalized == LEDGER_PATH:
        return True
    if normalized.startswith(SHARED_PREFIXES) and not PATH_CARD_RE.search(normalized):
        return True
    return False


def classify_scope(body: str, changed_files: list[str]) -> dict:
    cards = sorted(cards_from_body(body) | cards_from_changed_files(changed_files))
    shared = sorted({path.strip().replace("\\", "/") for path in changed_files if _is_shared_path(path)})
    if shared:
        kind = "shared"
    elif cards:
        kind = "cards"
    else:
        kind = "none"
    return {"kind": kind, "cards": cards, "shared_paths": shared}


def extract_cards(body: str, changed_files: list[str]) -> list[str]:
    return classify_scope(body, changed_files)["cards"]


def _gh_json(*args: str):
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output or "null")


def _gh_files(repo: str, pr: int) -> list[str]:
    pages = _gh_json(
        "api", "--paginate", "--slurp",
        f"repos/{repo}/pulls/{pr}/files?per_page=100",
    )
    if isinstance(pages, dict):
        pages = [pages]
    if not isinstance(pages, list):
        raise ValueError("unexpected files API response")
    files: list[str] = []
    for page in pages:
        if not isinstance(page, list):
            raise ValueError("unexpected files API page")
        for item in page:
            if not isinstance(item, dict) or not isinstance(item.get("filename"), str):
                raise ValueError("unexpected files API item")
            files.append(item["filename"])
    return files


def _write_output(path: Path, kind: str, cards: list[str]) -> None:
    with path.open("a", encoding="utf-8") as handle:
        handle.write(f"scope_kind={kind}\n")
        handle.write(f"cards={','.join(cards)}\n")


def _write_summary(path: Path | None, lines: list[str]) -> None:
    if path is None:
        return
    with path.open("a", encoding="utf-8") as handle:
        handle.write("\n".join(lines) + "\n")


def resolve_github_pr_scope(
    repo: str,
    pr: int,
    expected_head: str,
    github_output: Path | None,
    summary: Path | None,
) -> int:
    def error(reason: str) -> int:
        print(f"::warning title=Ledger scope extraction error::{reason} (report-only, non-blocking)")
        _write_summary(summary, [
            "### Ledger scope extraction error (report-only, non-blocking)",
            "",
            f"Reason: {reason}",
        ])
        if github_output is not None:
            _write_output(github_output, "error", [])
        return 0

    try:
        before = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(before, dict):
            return error("unexpected PR metadata response")
        head_before = (before.get("head") or {}).get("sha") or ""
        if head_before != expected_head:
            return error(f"PR head mismatch before fetching files ({head_before or 'missing'} != {expected_head})")
        changed_files = before.get("changed_files")
        if not isinstance(changed_files, int) or changed_files < 0:
            return error("PR metadata has no changed_files count")
        files = _gh_files(repo, pr)
        if len(files) != changed_files:
            return error(f"files API returned {len(files)} of {changed_files} changed files")
        after = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(after, dict):
            return error("unexpected PR metadata response after files fetch")
        head_after = (after.get("head") or {}).get("sha") or ""
        if head_after != expected_head:
            return error(f"PR head mismatch after fetching files ({head_after or 'missing'} != {expected_head})")
        body = before.get("body") or ""
        if not isinstance(body, str):
            return error("unexpected PR body")
        scope = classify_scope(body, files)
    except Exception as exc:
        return error(f"{type(exc).__name__}: {exc}")

    if github_output is not None:
        _write_output(github_output, scope["kind"], scope["cards"])
    summary_lines = [
        f"ledger scope kind: {scope['kind']}",
        f"ledger scope cards: {','.join(scope['cards']) or '(none)'}",
    ]
    if scope["shared_paths"]:
        summary_lines.append(f"ledger shared paths: {len(scope['shared_paths'])}")
        summary_lines.append(
            "shared/unknown scope: run full report-only check or route to T3 aggregation"
        )
    _write_summary(summary, summary_lines)
    print(json.dumps(scope, ensure_ascii=False))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--body-file", type=Path, help="file containing the PR body")
    parser.add_argument("--changed-files-file", type=Path, help="file with one changed path per line")
    parser.add_argument("--repo", help="owner/repo for GitHub PR scope resolution")
    parser.add_argument("--pr", type=int, help="PR number for GitHub PR scope resolution")
    parser.add_argument("--expected-head", help="expected PR head SHA")
    parser.add_argument("--github-output", type=Path, help="append step outputs here")
    parser.add_argument("--summary", type=Path, help="append a report-only summary here")
    parser.add_argument("--json", action="store_true", help="print structured scope JSON")
    args = parser.parse_args(argv)
    if args.repo or args.pr or args.expected_head:
        if not (args.repo and args.pr is not None and args.expected_head):
            parser.error("--repo, --pr, and --expected-head must be used together")
        return resolve_github_pr_scope(
            args.repo, args.pr, args.expected_head, args.github_output, args.summary
        )
    try:
        body = args.body_file.read_text(encoding="utf-8") if args.body_file else ""
        changed = (
            args.changed_files_file.read_text(encoding="utf-8").splitlines()
            if args.changed_files_file
            else []
        )
    except OSError as exc:
        print(f"failed to read scope input: {exc}", file=sys.stderr)
        return 2
    scope = classify_scope(body, changed)
    if args.json:
        print(json.dumps(scope, ensure_ascii=False))
    else:
        print(",".join(scope["cards"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
