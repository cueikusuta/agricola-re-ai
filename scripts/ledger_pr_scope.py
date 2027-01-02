#!/usr/bin/env python3
"""Extract card scope from a PR's Card: lines and changed file paths."""
from __future__ import annotations

import argparse
import csv
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys

BODY_CARD_RE = re.compile(r"(?<![A-Z0-9_])[A-Z][0-9]{3}(?![A-Z0-9_])")
PATH_CARD_RE = re.compile(r"(?i)(?<![A-Z0-9])([A-E][0-9]{3})(?![A-Z0-9])")
SHARED_PREFIXES = ("src/", "tests/", "scripts/", "web/")
LEDGER_PATH = "data/bga-card-base-ledger.csv"
LEDGER_CARD_COLUMN_RE = re.compile(r"^([A-E][0-9]{3}),")
SPEC_PATH_RE = re.compile(r"(?i)^data/bga-card-specs/([a-e][0-9]{3})\.json$")
LEDGER_RELEVANT_PREFIXES = (
    "data/bga-card-specs/",
    "src/cards/",
    "src/registry/",
    "tests/card_scenarios/",
)
LEDGER_RELEVANT_PATHS = frozenset({
    LEDGER_PATH,
    "src/registry.rs",
    "scripts/sync_card_ledger.py",
    "scripts/card_impl_diff.py",
    "scripts/check_bga_card_status_consistency.py",
    "scripts/ledger_pr_scope.py",
    "scripts/ledger_premerge_gate.py",
})


def ledger_ids_from_patch(patch: str) -> list[str]:
    """Return card IDs touched by a ledger CSV unified diff patch."""
    ids: set[str] = set()
    for line in patch.splitlines():
        if not line or line[0] not in "+-":
            continue
        body = line[1:].strip()
        match = LEDGER_CARD_COLUMN_RE.match(body)
        if match:
            ids.add(match.group(1))
    return sorted(ids)


def ledger_ids_from_csv_diff(base_text: str, head_text: str) -> list[str]:
    """Return card IDs whose ledger row differs between two CSV snapshots."""
    def rows_by_id(text: str) -> dict[str, dict[str, str]]:
        reader = csv.DictReader(io.StringIO(text, newline=""))
        fields = list(reader.fieldnames or [])
        if "card_id" not in fields:
            raise ValueError("ledger snapshot has no card_id column")
        rows: dict[str, dict[str, str]] = {}
        for row in reader:
            card_id = row.get("card_id", "")
            if not re.fullmatch(r"[A-E][0-9]{3}", card_id):
                raise ValueError("ledger snapshot has an invalid card id")
            rows[card_id] = row
        return rows

    base = rows_by_id(base_text)
    head = rows_by_id(head_text)
    return sorted(
        card_id
        for card_id in set(base) | set(head)
        if base.get(card_id) != head.get(card_id)
    )


def _gh_raw(repo: str, path: str, ref: str) -> str:
    return subprocess.check_output(
        [
            "gh",
            "api",
            f"repos/{repo}/contents/{path}?ref={ref}",
            "-H",
            "Accept: application/vnd.github.raw",
        ],
        text=True,
        encoding="utf-8",
    )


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


def ledger_relevant_paths(changed_files: list[str]) -> list[str]:
    """Paths whose change can alter the ledger pre-merge gate verdict."""
    hits: set[str] = set()
    for raw_path in changed_files:
        path = raw_path.strip().replace("\\", "/")
        if not path:
            continue
        if (
            PATH_CARD_RE.search(path)
            or path in LEDGER_RELEVANT_PATHS
            or path.startswith(LEDGER_RELEVANT_PREFIXES)
        ):
            hits.add(path)
    return sorted(hits)


def _is_shared_path(path: str) -> bool:
    normalized = path.strip().replace("\\", "/")
    if not normalized:
        return False
    if normalized == LEDGER_PATH:
        return True
    if normalized.startswith(SHARED_PREFIXES) and not PATH_CARD_RE.search(normalized):
        return True
    return False


def classify_scope(
    body: str,
    changed_files: list[str],
    ledger_ids: list[str] | None = None,
) -> dict:
    cards = sorted(cards_from_body(body) | cards_from_changed_files(changed_files))
    shared: list[str] = []
    for raw_path in changed_files:
        path = raw_path.strip().replace("\\", "/")
        if not path:
            continue
        if path == LEDGER_PATH:
            continue
        if SPEC_PATH_RE.match(path):
            continue
        if _is_shared_path(path):
            shared.append(path)
    shared = sorted(set(shared))
    ledger_list = sorted(set(ledger_ids or []))
    error = None
    if ledger_ids is not None:
        out_of_scope = sorted(set(ledger_list) - set(cards))
        if out_of_scope:
            error = f"ledger rows for out-of-scope card id(s): {', '.join(out_of_scope)}"
        elif not ledger_list and LEDGER_PATH in {
            p.strip().replace("\\", "/") for p in changed_files
        }:
            error = "ledger CSV modified without changed card rows"
    if error:
        kind = "error"
    elif shared:
        kind = "shared"
    elif cards:
        kind = "cards"
    else:
        kind = "none"
    scope = {
        "kind": kind,
        "cards": cards,
        "shared_paths": shared,
        "ledger_ids": ledger_list,
    }
    if error:
        scope["error"] = error
    return scope


def extract_cards(body: str, changed_files: list[str]) -> list[str]:
    return classify_scope(body, changed_files)["cards"]


def _gh_json(*args: str):
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output or "null")


def _gh_files(repo: str, pr: int) -> list[dict]:
    pages = _gh_json(
        "api", "--paginate", "--slurp",
        f"repos/{repo}/pulls/{pr}/files?per_page=100",
    )
    if isinstance(pages, dict):
        pages = [pages]
    if not isinstance(pages, list):
        raise ValueError("unexpected files API response")
    files: list[dict] = []
    for page in pages:
        if not isinstance(page, list):
            raise ValueError("unexpected files API page")
        for item in page:
            if not isinstance(item, dict) or not isinstance(item.get("filename"), str):
                raise ValueError("unexpected files API item")
            files.append(item)
    return files


def _write_output(path: Path, kind: str, cards: list[str], ledger_relevant: bool) -> None:
    with path.open("a", encoding="utf-8") as handle:
        handle.write(f"scope_kind={kind}\n")
        handle.write(f"cards={','.join(cards)}\n")
        handle.write(f"ledger_relevant={'true' if ledger_relevant else 'false'}\n")


def _write_summary(path: Path | None, lines: list[str]) -> None:
    if path is None:
        return
    with path.open("a", encoding="utf-8") as handle:
        handle.write("\n".join(lines) + "\n")


def _scope_marker(kind: str, cards: list[str], expected_head: str) -> str:
    run_id = os.environ.get("GITHUB_RUN_ID", "0")
    attempt = os.environ.get("GITHUB_RUN_ATTEMPT", "0")
    card_text = ",".join(cards) if cards else "-"
    return f"LEDGER_SYNC_SCOPE kind={kind} cards={card_text} head={expected_head} run={run_id} attempt={attempt}"


def _base_identity_error(
    base_ref: str,
    base_sha: str,
    expected_base_ref: str,
    expected_base_sha: str,
    when: str,
    allow_stale_pr_base: bool,
) -> str | None:
    if base_ref != expected_base_ref:
        return (
            f"PR base mismatch {when} ({base_ref}@{base_sha} != "
            f"{expected_base_ref}@{expected_base_sha})"
        )
    if not allow_stale_pr_base and base_sha != expected_base_sha:
        return (
            f"PR base mismatch {when} ({base_ref}@{base_sha} != "
            f"{expected_base_ref}@{expected_base_sha})"
        )
    return None


def resolve_github_pr_scope(
    repo: str,
    pr: int,
    expected_head: str,
    expected_base_sha: str,
    expected_base_ref: str,
    body_file: Path | None,
    github_output: Path | None,
    summary: Path | None,
    scope_json: Path | None = None,
    allow_stale_pr_base: bool = False,
) -> int:
    def error(reason: str) -> int:
        print(f"::warning title=Ledger scope extraction error::{reason} (report-only, non-blocking)")
        print(_scope_marker("error", [], expected_head))
        _write_summary(summary, [
            "### Ledger scope extraction error (report-only, non-blocking)",
            "",
            f"Reason: {reason}",
        ])
        if github_output is not None:
            _write_output(github_output, "error", [], True)
        if scope_json is not None:
            scope_json.write_text(
                json.dumps(
                    {
                        "kind": "error",
                        "cards": [],
                        "shared_paths": [],
                        "ledger_ids": [],
                        "error": reason,
                        "head_sha": expected_head,
                        "base_sha": expected_base_sha,
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
        return 0

    try:
        if body_file is None:
            return error("event PR body snapshot file is missing")
        body = body_file.read_text(encoding="utf-8")
        before = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(before, dict):
            return error("unexpected PR metadata response")
        head_before = (before.get("head") or {}).get("sha") or ""
        base_before = before.get("base") or {}
        base_sha_before = base_before.get("sha") or ""
        base_ref_before = base_before.get("ref") or ""
        if head_before != expected_head:
            return error(f"PR head mismatch before fetching files ({head_before or 'missing'} != {expected_head})")
        base_error = _base_identity_error(
            base_ref_before,
            base_sha_before,
            expected_base_ref,
            expected_base_sha,
            "before fetching files",
            allow_stale_pr_base,
        )
        if base_error:
            return error(base_error)
        changed_files = before.get("changed_files")
        if not isinstance(changed_files, int) or changed_files < 0:
            return error("PR metadata has no changed_files count")
        file_items = _gh_files(repo, pr)
        if len(file_items) != changed_files:
            return error(f"files API returned {len(file_items)} of {changed_files} changed files")
        files = [item["filename"] for item in file_items]
        ledger_ids: list[str] | None = None
        ledger_items = [item for item in file_items if item["filename"] == LEDGER_PATH]
        if ledger_items:
            patches = [item.get("patch") for item in ledger_items]
            if any(not isinstance(patch, str) for patch in patches):
                try:
                    base_text = _gh_raw(repo, LEDGER_PATH, base_sha_before)
                    head_text = _gh_raw(repo, LEDGER_PATH, head_before)
                    ledger_ids = ledger_ids_from_csv_diff(base_text, head_text)
                except Exception:
                    return error("ledger CSV changed without a full diff patch")
                if not ledger_ids:
                    return error("ledger CSV snapshot diff contains no card rows")
            else:
                ledger_ids = sorted({
                    card_id
                    for patch in patches
                    for card_id in ledger_ids_from_patch(patch)
                })
                if not ledger_ids:
                    return error("ledger CSV patch contains no card rows")
        after = _gh_json("api", f"repos/{repo}/pulls/{pr}")
        if not isinstance(after, dict):
            return error("unexpected PR metadata response after files fetch")
        head_after = (after.get("head") or {}).get("sha") or ""
        base_after = after.get("base") or {}
        base_sha_after = base_after.get("sha") or ""
        base_ref_after = base_after.get("ref") or ""
        if head_after != expected_head:
            return error(f"PR head mismatch after fetching files ({head_after or 'missing'} != {expected_head})")
        base_error = _base_identity_error(
            base_ref_after,
            base_sha_after,
            expected_base_ref,
            expected_base_sha,
            "after fetching files",
            allow_stale_pr_base,
        )
        if base_error:
            return error(base_error)
        if (before.get("changed_files") != after.get("changed_files")):
            return error("PR changed_files count changed while fetching files")
        scope = classify_scope(body, files, ledger_ids=ledger_ids)
        relevant = ledger_relevant_paths(files)
        scope["head_sha"] = expected_head
        scope["base_sha"] = expected_base_sha
        if allow_stale_pr_base and base_sha_before != expected_base_sha:
            scope["base_advanced_from"] = base_sha_before
        if scope["kind"] == "error":
            return error(scope.get("error", "scope classification error"))
    except Exception as exc:
        return error(f"{type(exc).__name__}: {exc}")

    if github_output is not None:
        _write_output(github_output, scope["kind"], scope["cards"], bool(relevant))
    if scope_json is not None:
        scope_json.write_text(json.dumps(scope, ensure_ascii=False), encoding="utf-8")
    summary_lines = [
        f"ledger scope kind: {scope['kind']}",
        f"ledger scope cards: {','.join(scope['cards']) or '(none)'}",
        f"ledger scope ledger ids: {','.join(scope.get('ledger_ids', [])) or '(none)'}",
        f"ledger relevant paths: {len(relevant) or '(none)'}",
    ]
    if scope["shared_paths"]:
        summary_lines.append(f"ledger shared paths: {len(scope['shared_paths'])}")
        summary_lines.append(
            "shared/unknown scope: run full report-only check or route to T3 aggregation"
        )
    _write_summary(summary, summary_lines)
    print(_scope_marker(scope["kind"], scope["cards"], expected_head))
    print(json.dumps(scope, ensure_ascii=False))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--body-file", type=Path, help="file containing the PR body")
    parser.add_argument("--changed-files-file", type=Path, help="file with one changed path per line")
    parser.add_argument("--repo", help="owner/repo for GitHub PR scope resolution")
    parser.add_argument("--pr", type=int, help="PR number for GitHub PR scope resolution")
    parser.add_argument("--expected-head", help="expected PR head SHA")
    parser.add_argument("--expected-base-sha", help="expected PR base SHA")
    parser.add_argument("--expected-base-ref", help="expected PR base ref")
    parser.add_argument("--github-output", type=Path, help="append step outputs here")
    parser.add_argument("--scope-json", type=Path, help="write the full scope JSON to this file")
    parser.add_argument("--ledger-ids-file", type=Path, help="file with one changed ledger card id per line")
    parser.add_argument("--summary", type=Path, help="append a report-only summary here")
    parser.add_argument("--json", action="store_true", help="print structured scope JSON")
    parser.add_argument(
        "--allow-stale-pr-base",
        action="store_true",
        help="accept PR API base.sha lagging behind the live base ref tip",
    )
    args = parser.parse_args(argv)
    if args.repo or args.pr or args.expected_head or args.expected_base_sha or args.expected_base_ref:
        if not (
            args.repo
            and args.pr is not None
            and args.expected_head
            and args.expected_base_sha
            and args.expected_base_ref
        ):
            parser.error(
                "--repo, --pr, --expected-head, --expected-base-sha, and --expected-base-ref "
                "must be used together"
            )
        return resolve_github_pr_scope(
            args.repo,
            args.pr,
            args.expected_head,
            args.expected_base_sha,
            args.expected_base_ref,
            args.body_file,
            args.github_output,
            args.summary,
            args.scope_json,
            allow_stale_pr_base=args.allow_stale_pr_base,
        )
    try:
        body = args.body_file.read_text(encoding="utf-8") if args.body_file else ""
        changed = (
            args.changed_files_file.read_text(encoding="utf-8").splitlines()
            if args.changed_files_file
            else []
        )
        ledger_ids = (
            [line.strip() for line in args.ledger_ids_file.read_text(encoding="utf-8").splitlines() if line.strip()]
            if args.ledger_ids_file
            else None
        )
    except OSError as exc:
        print(f"failed to read scope input: {exc}", file=sys.stderr)
        return 2
    scope = classify_scope(body, changed, ledger_ids=ledger_ids)
    if args.scope_json:
        args.scope_json.write_text(json.dumps(scope, ensure_ascii=False), encoding="utf-8")
    if args.json:
        print(json.dumps(scope, ensure_ascii=False))
    else:
        print(",".join(scope["cards"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
