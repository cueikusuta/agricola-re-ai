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


def _is_ambiguous_path(path: str) -> bool:
    if not path or path != path.strip():
        return True
    if "\\" in path or path.startswith("/"):
        return True
    if any(ch.isspace() or ord(ch) < 0x20 or ord(ch) == 0x7F for ch in path):
        return True
    return ".." in path.split("/")


def classify_profile(changed_files: list[str]) -> tuple[str, list[str]]:
    files = list(changed_files)
    if not any(files):
        return "full", ["no changed files"]
    malformed = sorted({path for path in files if _is_ambiguous_path(path)})
    if malformed:
        return "full", [json.dumps(path) for path in malformed]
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


def _gh_entries(repo: str, pr: int) -> list[dict]:
    pages = _gh_json("api", "--paginate", "--slurp", f"repos/{repo}/pulls/{pr}/files?per_page=100")
    if isinstance(pages, dict):
        pages = [pages]
    if not isinstance(pages, list):
        raise ValueError("unexpected files API response")
    entries: list[dict] = []
    for page in pages:
        if not isinstance(page, list):
            raise ValueError("unexpected files API page")
        for item in page:
            if not isinstance(item, dict) or not isinstance(item.get("filename"), str):
                raise ValueError("unexpected files API item")
            previous = item.get("previous_filename")
            if previous is not None and not isinstance(previous, str):
                raise ValueError("unexpected files API previous_filename")
            if item.get("status") == "renamed" and not previous:
                raise ValueError("renamed file entry has no previous_filename")
            entries.append(item)
    return entries


def _changed_paths(entries: list[dict]) -> list[str]:
    paths: list[str] = []
    for item in entries:
        previous = item.get("previous_filename")
        if previous:
            paths.append(previous)
        paths.append(item["filename"])
    return paths


def resolve_profile(
    repo: str,
    pr: int,
    expected_head: str,
    expected_base_sha: str,
    expected_base_ref: str,
) -> tuple[str, str]:
    try:
        before = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(before, dict):
            return "full", "unexpected PR metadata response"
        head_before = (before.get("head") or {}).get("sha") or ""
        if head_before != expected_head:
            return "full", f"PR head mismatch before fetching files ({head_before or 'missing'})"
        base_before = before.get("base") or {}
        base_sha_before = base_before.get("sha") or ""
        base_ref_before = base_before.get("ref") or ""
        if base_sha_before != expected_base_sha or base_ref_before != expected_base_ref:
            return "full", "PR base mismatch before fetching files"
        changed_files = before.get("changed_files")
        if not isinstance(changed_files, int) or changed_files <= 0:
            return "full", f"PR metadata has no positive changed_files count ({changed_files!r})"
        entries = _gh_entries(repo, pr)
        if len(entries) != changed_files:
            return "full", f"files API returned {len(entries)} of {changed_files} changed files"
        files = _changed_paths(entries)
        after = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(after, dict):
            return "full", "unexpected PR metadata response after files fetch"
        head_after = (after.get("head") or {}).get("sha") or ""
        if head_after != expected_head:
            return "full", f"PR head mismatch after fetching files ({head_after or 'missing'})"
        base_after = after.get("base") or {}
        base_sha_after = base_after.get("sha") or ""
        base_ref_after = base_after.get("ref") or ""
        if base_sha_after != expected_base_sha or base_ref_after != expected_base_ref:
            return "full", "PR base mismatch after fetching files"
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
    parser.add_argument("--expected-base-sha", help="expected PR base SHA")
    parser.add_argument("--expected-base-ref", help="expected PR base ref")
    parser.add_argument("--github-output", type=Path, help="append step outputs here")
    parser.add_argument("--changed-files-file", type=Path, help="local file listing paths (tests)")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    if args.changed_files_file is not None:
        files = args.changed_files_file.read_text(encoding="utf-8").splitlines()
        profile, reason = classify_profile(files)
    else:
        if not (
            args.repo
            and args.pr is not None
            and args.expected_head
            and args.expected_base_sha
            and args.expected_base_ref
        ):
            parser.error(
                "--repo, --pr, --expected-head, --expected-base-sha, and --expected-base-ref are required"
            )
        profile, reason = resolve_profile(
            args.repo, args.pr, args.expected_head, args.expected_base_sha, args.expected_base_ref
        )
    log_reason = reason or "card allowlist only"
    print(json.dumps({"profile": profile, "reason": log_reason}, ensure_ascii=False))
    if args.github_output is not None:
        # Only the strict enum is written as a step output. Free-form reasons
        # may contain repository paths or exception text and stay in the log.
        with args.github_output.open("a", encoding="utf-8") as handle:
            handle.write(f"profile={profile}\n")
    if args.json:
        print(json.dumps({"profile": profile, "reason": log_reason}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
