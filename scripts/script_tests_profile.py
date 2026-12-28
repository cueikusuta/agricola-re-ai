#!/usr/bin/env python3
"""Pick the Script test suites profile (card or full) from a PR's changed files.

`card` is selected only when every changed file is inside the explicit card-path
allowlist and the PR file listing is complete and matches the event head. Any
other outcome (mixed paths, unknown path, empty list, API error, count mismatch,
head mismatch) falls back to `full` so verification coverage is never reduced by
accident.
"""
from __future__ import annotations

import argparse
import fnmatch
import json
from pathlib import Path
import subprocess
import sys

CARD_PATH_PATTERNS = (
    "data/**",
    "src/cards/**",
    "src/registry.rs",
    "src/registry/**",
    "docs/card-catalog-ae-*.csv",
    "build.rs",
)


def classify_profile(changed_files: list[str]) -> tuple[str, list[str]]:
    files = [path.strip().replace("\\", "/") for path in changed_files if path.strip()]
    if not files:
        return "full", ["no changed files"]
    outside = sorted(
        path
        for path in files
        if not any(fnmatch.fnmatchcase(path, pattern) for pattern in CARD_PATH_PATTERNS)
    )
    if outside:
        return "full", outside
    return "card", []


def _gh_json(*args: str):
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output or "null")


def _gh_files(repo: str, pr: int) -> list[str]:
    pages = _gh_json("api", "--paginate", "--slurp", f"repos/{repo}/pulls/{pr}/files?per_page=100")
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


def resolve_profile(repo: str, pr: int, expected_head: str) -> tuple[str, str]:
    try:
        before = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(before, dict):
            return "full", "unexpected PR metadata response"
        head_before = (before.get("head") or {}).get("sha") or ""
        if head_before != expected_head:
            return "full", f"PR head mismatch before fetching files ({head_before or 'missing'})"
        changed_files = before.get("changed_files")
        if not isinstance(changed_files, int) or changed_files <= 0:
            return "full", f"PR metadata has no positive changed_files count ({changed_files!r})"
        files = _gh_files(repo, pr)
        if len(files) != changed_files:
            return "full", f"files API returned {len(files)} of {changed_files} changed files"
        after = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(after, dict):
            return "full", "unexpected PR metadata response after files fetch"
        head_after = (after.get("head") or {}).get("sha") or ""
        if head_after != expected_head:
            return "full", f"PR head mismatch after fetching files ({head_after or 'missing'})"
        if after.get("changed_files") != changed_files:
            return "full", "PR changed_files count changed while fetching files"
    except Exception as exc:
        return "full", f"{type(exc).__name__}: {exc}"
    profile, outside = classify_profile(files)
    if profile == "full":
        return "full", "outside card allowlist: " + ", ".join(outside)
    return profile, ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", help="owner/repo")
    parser.add_argument("--pr", type=int, help="pull request number")
    parser.add_argument("--expected-head", help="expected PR head SHA")
    parser.add_argument("--github-output", type=Path, help="append step outputs here")
    parser.add_argument("--changed-files-file", type=Path, help="local file listing paths (tests)")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    if args.changed_files_file is not None:
        files = args.changed_files_file.read_text(encoding="utf-8").splitlines()
        profile, reason = classify_profile(files)
    else:
        if not (args.repo and args.pr is not None and args.expected_head):
            parser.error("--repo, --pr, and --expected-head are required")
        profile, reason = resolve_profile(args.repo, args.pr, args.expected_head)
    print(f"script-tests profile={profile} reason={reason or 'card allowlist only'}")
    if args.github_output is not None:
        with args.github_output.open("a", encoding="utf-8") as handle:
            handle.write(f"profile={profile}\n")
            handle.write(f"reason={reason}\n")
    if args.json:
        print(json.dumps({"profile": profile, "reason": reason}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
