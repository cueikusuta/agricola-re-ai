#!/usr/bin/env python3
"""Evaluate pre-merge ledger drift for the cards and shared paths a PR touches."""
from __future__ import annotations

import argparse
import contextlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SYNC_SCRIPT = ROOT / "scripts" / "sync_card_ledger.py"
OVERRIDE_LABEL = "ledger-sync:override"
OVERRIDE_SIGNATURE_PREFIX = "Agent: t3-integrator | model: "
OVERRIDE_FIELDS = {
    "head": re.compile(r"^Head:\s*([0-9a-f]{40})\s*$"),
    "base": re.compile(r"^Base:\s*([0-9a-f]{40})\s*$"),
    "reason": re.compile(r"^Ledger override:\s*(\S.*)$"),
    "tracking": re.compile(r"^Tracking:\s*#(\d+)\s*$"),
}


class GateError(RuntimeError):
    pass


def normalize_entries(payload: object) -> set[tuple[str, str, str, str]]:
    """Validate --report --json output and return normalized diff entries."""
    if not isinstance(payload, dict):
        raise GateError("report payload is not an object")
    entries: set[tuple[str, str, str, str]] = set()
    for kind in ("ledger", "spec"):
        rows = payload.get(kind)
        if not isinstance(rows, list):
            raise GateError(f"report payload missing {kind} list")
        for row in rows:
            if not isinstance(row, dict):
                raise GateError(f"report {kind} entry is not an object")
            card_id = row.get("card_id")
            before = row.get("before")
            after = row.get("after")
            if not (
                isinstance(card_id, str)
                and isinstance(before, str)
                and isinstance(after, str)
                and card_id
                and before
                and after
            ):
                raise GateError(f"report {kind} entry has invalid fields")
            entries.add((kind, card_id, before, after))
    review_queue = payload.get("review_queue")
    if not isinstance(review_queue, int) or review_queue < 0:
        raise GateError("report payload missing review_queue")
    return entries


def new_out_of_scope_entries(
    base_entries: set[tuple[str, str, str, str]],
    head_entries: set[tuple[str, str, str, str]],
    scope_cards: list[str],
) -> list[tuple[str, str, str, str]]:
    new_entries = head_entries - base_entries
    scope = set(scope_cards)
    return sorted(entry for entry in new_entries if entry[1] not in scope)


def _run_report_json(cwd: Path) -> set[tuple[str, str, str, str]]:
    result = subprocess.run(
        [sys.executable, str(cwd / "scripts" / "sync_card_ledger.py"), "--report", "--json"],
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if result.returncode != 0:
        raise GateError(
            f"sync_card_ledger --report --json failed with rc={result.returncode}: "
            f"{result.stderr.strip()[:500]}"
        )
    try:
        payload = json.loads(result.stdout.strip())
    except json.JSONDecodeError as exc:
        raise GateError(f"invalid --report --json output: {exc}") from exc
    return normalize_entries(payload)


def _run_sync_check(cards: list[str], cwd: Path = ROOT) -> int:
    result = subprocess.run(
        [
            sys.executable,
            str(cwd / "scripts" / "sync_card_ledger.py"),
            "--check",
            "--cards",
            ",".join(cards),
        ],
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return result.returncode


def _ensure_commit(sha: str) -> None:
    check = subprocess.run(
        ["git", "cat-file", "-e", f"{sha}^{{commit}}"],
        cwd=ROOT,
        capture_output=True,
    )
    if check.returncode == 0:
        return
    fetch = subprocess.run(
        ["git", "fetch", "--no-tags", "--depth=1", "origin", sha],
        cwd=ROOT,
        capture_output=True,
    )
    if fetch.returncode != 0:
        raise GateError(f"cannot fetch base commit {sha}")


@contextlib.contextmanager
def _tree_at(sha: str, copy_sync: bool = True):
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise GateError(f"invalid sha: {sha}")
    _ensure_commit(sha)
    with tempfile.TemporaryDirectory() as temp_dir:
        worktree = Path(temp_dir) / "wt"
        add = subprocess.run(
            ["git", "worktree", "add", "--detach", str(worktree), sha],
            cwd=ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        if add.returncode != 0:
            raise GateError(f"git worktree add failed: {add.stderr.strip()[:300]}")
        try:
            if copy_sync:
                shutil.copyfile(SYNC_SCRIPT, worktree / "scripts" / "sync_card_ledger.py")
            yield worktree
        finally:
            subprocess.run(
                ["git", "worktree", "remove", "--force", str(worktree)],
                cwd=ROOT,
                capture_output=True,
            )


def _report_entries_at(sha: str) -> set[tuple[str, str, str, str]]:
    with _tree_at(sha) as worktree:
        return _run_report_json(worktree)


def check_up_to_date(repo: str, pr: int, base_sha: str, head_sha: str) -> tuple[bool, str]:
    pr_output = subprocess.check_output(
        ["gh", "api", f"repos/{repo}/pulls/{pr}"],
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    pr_data = json.loads(pr_output)
    pr_head = ((pr_data.get("head") or {}).get("sha")) or ""
    base_ref = ((pr_data.get("base") or {}).get("ref")) or ""
    if pr_head != head_sha:
        raise GateError(
            f"PR head changed since the check snapshot ({pr_head or 'missing'} != {head_sha})"
        )
    if not base_ref:
        raise GateError("PR metadata has no base ref")
    ref_output = subprocess.check_output(
        [
            "gh", "api",
            f"repos/{repo}/git/ref/heads/{base_ref}",
            "--jq", "{sha:.object.sha}",
        ],
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    current_base = (json.loads(ref_output) or {}).get("sha") or ""
    if current_base != base_sha:
        return True, current_base
    compare_output = subprocess.check_output(
        [
            "gh", "api",
            f"repos/{repo}/compare/{base_sha}...{head_sha}",
            "--jq", "{status:.status,behind_by:.behind_by}",
        ],
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    data = json.loads(compare_output)
    if data.get("behind_by") != 0 or data.get("status") not in ("ahead", "identical"):
        raise GateError(
            "PR head is not up to date with base "
            f"(status={data.get('status')}, behind_by={data.get('behind_by')}); "
            "update the branch before merging"
        )
    return False, current_base


def fetch_pr_base_state(
    repo: str, pr: int, head_sha: str, expected_base_ref: str | None = None
) -> tuple[str, str, str, int, str]:
    pr_data = json.loads(
        subprocess.check_output(
            ["gh", "api", f"repos/{repo}/pulls/{pr}"],
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    )
    pr_head = ((pr_data.get("head") or {}).get("sha")) or ""
    base_ref = ((pr_data.get("base") or {}).get("ref")) or ""
    if pr_head != head_sha:
        raise GateError(
            f"PR head changed since the check snapshot ({pr_head or 'missing'} != {head_sha})"
        )
    if not base_ref:
        raise GateError("PR metadata has no base ref")
    if expected_base_ref and base_ref != expected_base_ref:
        raise GateError(
            f"PR base ref changed ({base_ref} != {expected_base_ref}); refusing retry"
        )
    ref_data = json.loads(
        subprocess.check_output(
            [
                "gh", "api",
                f"repos/{repo}/git/ref/heads/{base_ref}",
                "--jq", "{sha:.object.sha}",
            ],
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    )
    current_base = (ref_data or {}).get("sha") or ""
    compare = json.loads(
        subprocess.check_output(
            [
                "gh", "api",
                f"repos/{repo}/compare/{current_base}...{head_sha}",
                "--jq",
                "{status:.status,behind_by:.behind_by,"
                "merge_base_sha:(.merge_base_commit.sha // \"\")}",
            ],
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    )
    return (
        base_ref,
        current_base,
        str(compare.get("status") or ""),
        int(compare.get("behind_by") or 0),
        str(compare.get("merge_base_sha") or ""),
    )


def _commit_tree(sha: str) -> str:
    tree = subprocess.run(
        ["git", "rev-parse", f"{sha}^{{tree}}"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if tree.returncode != 0:
        raise GateError(f"cannot resolve tree for {sha}: {tree.stderr.strip()[:300]}")
    value = tree.stdout.strip()
    if not re.fullmatch(r"[0-9a-f]{40}", value):
        raise GateError(f"invalid tree sha for {sha}")
    return value


def _shallow_wrapper_commit(tree_sha: str, parent_sha: str) -> str:
    content = (
        f"tree {tree_sha}\n"
        f"parent {parent_sha}\n"
        "author Capy Gate <gate@example.invalid> 0 +0000\n"
        "committer Capy Gate <gate@example.invalid> 0 +0000\n"
        "\n"
        "gate merge base wrapper\n"
    )
    written = subprocess.run(
        ["git", "hash-object", "-w", "-t", "commit", "--stdin"],
        cwd=ROOT,
        input=content.encode("utf-8"),
        capture_output=True,
    )
    if written.returncode != 0:
        raise GateError(
            "cannot write merge base wrapper commit: "
            f"{written.stderr.decode('utf-8', errors='replace').strip()[:300]}"
        )
    wrapper_sha = written.stdout.decode("utf-8", errors="replace").strip()
    if not re.fullmatch(r"[0-9a-f]{40}", wrapper_sha):
        raise GateError("hash-object did not return a valid wrapper sha")
    return wrapper_sha


def create_synthetic_merge_head(
    base_sha: str, head_sha: str, merge_base_sha: str | None = None
) -> str:
    _ensure_commit(base_sha)
    _ensure_commit(head_sha)
    base_tip = base_sha
    head_tip = head_sha
    if merge_base_sha:
        _ensure_commit(merge_base_sha)
        base_tip = _shallow_wrapper_commit(_commit_tree(base_sha), merge_base_sha)
        head_tip = _shallow_wrapper_commit(_commit_tree(head_sha), merge_base_sha)
    merged = subprocess.run(
        ["git", "merge-tree", "--write-tree", "--no-messages", base_tip, head_tip],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if merged.returncode != 0:
        raise GateError(
            "base and head cannot be merged cleanly for re-evaluation: "
            f"{merged.stderr.strip()[:300]}"
        )
    tree = merged.stdout.strip().splitlines()[0].strip() if merged.stdout.strip() else ""
    if not re.fullmatch(r"[0-9a-f]{40}", tree):
        raise GateError("merge-tree did not return a valid tree sha")
    content = (
        f"tree {tree}\n"
        f"parent {head_sha}\n"
        f"parent {base_sha}\n"
        "author Capy Gate <gate@example.invalid> 0 +0000\n"
        "committer Capy Gate <gate@example.invalid> 0 +0000\n"
        "\n"
        "synthetic gate evaluation merge\n"
    )
    written = subprocess.run(
        ["git", "hash-object", "-w", "-t", "commit", "--stdin"],
        cwd=ROOT,
        input=content.encode("utf-8"),
        capture_output=True,
    )
    if written.returncode != 0:
        raise GateError(
            "cannot write temporary merge commit: "
            f"{written.stderr.decode('utf-8', errors='replace').strip()[:300]}"
        )
    merge_sha = written.stdout.decode("utf-8", errors="replace").strip()
    if not re.fullmatch(r"[0-9a-f]{40}", merge_sha):
        raise GateError("hash-object did not return a valid commit sha")
    return merge_sha


def refresh_scope_for_retry(
    repo: str, pr: int, base_ref: str, base_sha: str, head_sha: str
) -> dict:
    sys.path.insert(0, str(ROOT))
    from scripts.ledger_pr_scope import resolve_github_pr_scope

    with tempfile.TemporaryDirectory() as temp_dir:
        root = Path(temp_dir)
        body_file = root / "body.md"
        body_file.write_text("", encoding="utf-8")
        scope_json = root / "scope.json"
        summary = root / "summary.md"
        resolve_github_pr_scope(
            repo,
            pr,
            head_sha,
            base_sha,
            base_ref,
            body_file,
            None,
            summary,
            scope_json,
            allow_stale_pr_base=True,
        )
        if not scope_json.exists():
            raise GateError("scope refresh did not produce a scope payload")
        return json.loads(scope_json.read_text(encoding="utf-8"))


def evaluate_with_retry(scope: dict, args: argparse.Namespace, max_retries: int = 3) -> tuple[int, dict]:
    if not getattr(args, "base_ref", None):
        raise GateError("retry policy requires --base-ref")
    head_sha = args.head_sha or ""
    base_sha = args.base_sha or ""
    for _ in range(max_retries + 1):
        base_ref, current_base, status, behind_by, merge_base_sha = fetch_pr_base_state(
            args.repo, args.pr, head_sha, getattr(args, "base_ref", None)
        )
        if (
            current_base != base_sha
            or status not in ("ahead", "identical")
            or behind_by != 0
        ):
            base_sha = current_base
            eval_head_sha = create_synthetic_merge_head(
                base_sha, head_sha, merge_base_sha or None
            )
        else:
            eval_head_sha = None
        eval_scope = refresh_scope_for_retry(
            args.repo, args.pr, base_ref, base_sha, head_sha
        )
        if eval_scope.get("kind") == "error" or eval_scope.get("error"):
            latest_ref, latest_base, _, _, _ = fetch_pr_base_state(
                args.repo, args.pr, head_sha, getattr(args, "base_ref", None)
            )
            if latest_ref == base_ref and latest_base != base_sha:
                base_sha = latest_base
                continue
            raise GateError(
                f"scope refresh failed for latest base/head: {eval_scope.get('error')}"
            )
        args.evaluate_head_sha = eval_head_sha
        rc, verdict = evaluate(eval_scope, args)
        latest_ref, latest_base, _, _, _ = fetch_pr_base_state(
            args.repo, args.pr, head_sha, getattr(args, "base_ref", None)
        )
        if latest_ref == base_ref and latest_base == base_sha:
            return rc, verdict
    raise GateError(
        f"base branch kept advancing after {max_retries} retries; failing closed"
    )


def validate_override_text(body: str, head_sha: str, base_sha: str) -> bool:
    lines = body.splitlines()
    if not lines or not lines[0].startswith(OVERRIDE_SIGNATURE_PREFIX):
        return False
    if not lines[0][len(OVERRIDE_SIGNATURE_PREFIX):].strip():
        return False
    values: dict[str, str] = {}
    for raw in lines[1:]:
        line = raw.strip()
        for key, pattern in OVERRIDE_FIELDS.items():
            match = pattern.match(line)
            if match:
                values[key] = match.group(1).strip()
    if set(values) != set(OVERRIDE_FIELDS):
        return False
    return values["head"] == head_sha and values["base"] == base_sha


def find_valid_override(
    labels: list[str],
    comments: list[dict],
    head_sha: str,
    base_sha: str,
    allowed_actors: set[str],
) -> dict | None:
    if OVERRIDE_LABEL not in labels:
        return None
    for comment in comments:
        user = (comment.get("user") or {}).get("login")
        body = comment.get("body")
        if not isinstance(user, str) or user not in allowed_actors:
            continue
        if not isinstance(body, str):
            continue
        if validate_override_text(body, head_sha, base_sha):
            return {"actor": user, "comment_id": comment.get("id")}
    return None


def _gh_json(*args: str) -> object:
    output = subprocess.check_output(["gh", *args], text=True)
    return json.loads(output)


def fetch_override_context(repo: str, pr: int) -> tuple[list[str], list[dict]]:
    pr_view = _gh_json("pr", "view", str(pr), "--repo", repo, "--json", "labels")
    labels = [label.get("name", "") for label in (pr_view.get("labels") or [])]
    comments = _gh_json(
        "api",
        "--paginate",
        "--slurp",
        f"repos/{repo}/issues/{pr}/comments?per_page=100",
    )
    flat: list[dict] = []
    for page in comments if isinstance(comments, list) else [comments]:
        if isinstance(page, list):
            flat.extend(item for item in page if isinstance(item, dict))
    return labels, flat


def load_scope(args: argparse.Namespace) -> dict:
    if args.scope_json:
        return json.loads(args.scope_json.read_text(encoding="utf-8"))
    sys.path.insert(0, str(ROOT))
    from scripts.ledger_pr_scope import classify_scope

    body = args.body_file.read_text(encoding="utf-8") if args.body_file else ""
    changed = (
        args.changed_files_file.read_text(encoding="utf-8").splitlines()
        if args.changed_files_file
        else []
    )
    ledger_ids = None
    if args.ledger_ids_file:
        ledger_ids = [
            line.strip()
            for line in args.ledger_ids_file.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
    scope = classify_scope(body, changed, ledger_ids=ledger_ids)
    scope.setdefault("head_sha", args.head_sha)
    scope.setdefault("base_sha", args.base_sha)
    return scope


def evaluate(scope: dict, args: argparse.Namespace) -> tuple[int, dict]:
    if not isinstance(scope, dict):
        raise GateError("scope payload is not an object")
    if scope.get("kind") == "error" or scope.get("error"):
        raise GateError(str(scope.get("error") or "scope extraction error"))
    cards = scope.get("cards")
    shared_paths = scope.get("shared_paths")
    if not isinstance(cards, list) or not all(isinstance(card, str) for card in cards):
        raise GateError("scope cards must be a list of card ids")
    if not isinstance(shared_paths, list) or not all(isinstance(path, str) for path in shared_paths):
        raise GateError("scope shared_paths must be a list of paths")
    base_sha = scope.get("base_sha") or args.base_sha
    head_sha = scope.get("head_sha") or args.head_sha
    if not base_sha or not head_sha:
        raise GateError("base and head sha are required")

    verdict: dict = {
        "cards": cards,
        "shared_paths": shared_paths,
        "base_sha": base_sha,
        "head_sha": head_sha,
        "new_out_of_scope": [],
        "scoped_rc": None,
    }
    rc = 0
    use_head_worktree = bool(getattr(args, "evaluate_head_worktree", False))
    evaluate_head_sha = getattr(args, "evaluate_head_sha", None) or head_sha
    with contextlib.ExitStack() as stack:
        head_dir = (
            stack.enter_context(_tree_at(evaluate_head_sha))
            if use_head_worktree
            else ROOT
        )
        if cards:
            scoped_rc = _run_sync_check(cards, head_dir)
            verdict["scoped_rc"] = scoped_rc
            if scoped_rc == 1:
                rc = 1
            elif scoped_rc != 0:
                # Any non-zero/non-1 result (including negative signal exits) is an error.
                rc = 2
        if shared_paths:
            base_entries = _report_entries_at(base_sha)
            head_entries = _run_report_json(head_dir)
            outside = new_out_of_scope_entries(base_entries, head_entries, cards)
            verdict["new_out_of_scope"] = [
                {"kind": kind, "card_id": card_id, "before": before, "after": after}
                for kind, card_id, before, after in outside
            ]
            if outside and rc == 0:
                rc = 1
    return rc, verdict


def _write_summary(path: Path | None, lines: list[str]) -> None:
    if path is None:
        return
    with path.open("a", encoding="utf-8") as handle:
        handle.write("\n".join(lines) + "\n")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("report", "required"), default="report")
    parser.add_argument("--scope-json", type=Path)
    parser.add_argument("--body-file", type=Path)
    parser.add_argument("--changed-files-file", type=Path)
    parser.add_argument("--ledger-ids-file", type=Path)
    parser.add_argument("--base-sha")
    parser.add_argument("--head-sha")
    parser.add_argument("--base-ref")
    parser.add_argument("--repo")
    parser.add_argument("--pr", type=int)
    parser.add_argument("--override-actors", default=os.environ.get("LEDGER_OVERRIDE_ACTORS", ""))
    parser.add_argument("--verify-checkout", action="store_true")
    parser.add_argument("--evaluate-head-worktree", action="store_true")
    parser.add_argument("--require-up-to-date", action="store_true")
    parser.add_argument(
        "--base-advanced-policy",
        choices=("fail", "retry"),
        default="fail",
    )
    parser.add_argument("--summary", type=Path)
    args = parser.parse_args(argv)

    override_status = "none"
    verdict: dict = {}
    rc = 2
    error = None
    base_advanced = False
    base_advanced_sha = ""
    try:
        if args.verify_checkout:
            head_result = subprocess.run(
                ["git", "rev-parse", "HEAD"],
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            actual_head = head_result.stdout.strip() if head_result.returncode == 0 else ""
            if not args.head_sha or actual_head != args.head_sha:
                raise GateError(
                    f"checked out tree HEAD {actual_head or 'unknown'} does not match head sha "
                    f"{args.head_sha or 'missing'}"
                )
        if args.require_up_to_date:
            if not args.repo or args.pr is None or not args.base_sha or not args.head_sha:
                raise GateError(
                    "--require-up-to-date needs --repo, --pr, --base-sha, and --head-sha"
                )
            if args.base_advanced_policy == "retry":
                scope = load_scope(args)
                rc, verdict = evaluate_with_retry(scope, args)
            else:
                base_advanced, base_advanced_sha = check_up_to_date(
                    args.repo, args.pr, args.base_sha, args.head_sha
                )
                if base_advanced:
                    raise GateError(
                        f"base branch advanced ({args.base_sha} -> {base_advanced_sha or 'unknown'}); "
                        "update the branch and re-run before merging"
                    )
                scope = load_scope(args)
                rc, verdict = evaluate(scope, args)
        else:
            scope = load_scope(args)
            rc, verdict = evaluate(scope, args)
    except (GateError, OSError, ValueError, json.JSONDecodeError, subprocess.SubprocessError) as exc:
        error = f"{type(exc).__name__}: {exc}"
        rc = 2

    if rc == 1:
        allowed = {actor.strip() for actor in args.override_actors.split(",") if actor.strip()}
        if args.repo and args.pr:
            try:
                labels, comments = fetch_override_context(args.repo, args.pr)
                match = find_valid_override(
                    labels,
                    comments,
                    verdict.get("head_sha") or args.head_sha or "",
                    verdict.get("base_sha") or args.base_sha or "",
                    allowed,
                )
                if match:
                    override_status = "valid"
                    rc = 3
                elif OVERRIDE_LABEL in labels:
                    override_status = "invalid"
            except (OSError, ValueError, json.JSONDecodeError, subprocess.SubprocessError):
                if override_status == "none":
                    override_status = "invalid"

    kind = "error" if error else (
        "cards" if verdict.get("cards") and not verdict.get("shared_paths")
        else "shared" if verdict.get("shared_paths")
        else "cards" if verdict.get("cards")
        else "none"
    )
    cards_label = ",".join(verdict.get("cards") or []) or "-"
    base_sha = verdict.get("base_sha") or args.base_sha or "0" * 40
    head_sha = verdict.get("head_sha") or args.head_sha or "0" * 40
    marker_rc = rc
    exit_rc = 0 if args.mode == "report" else rc
    if override_status == "valid":
        marker_rc = 3
        exit_rc = 0
    print(
        f"LEDGER_PR_GATE_RESULT mode={args.mode} kind={kind} cards={cards_label} "
        f"rc={marker_rc} base_sha={base_sha} head_sha={head_sha} override={override_status}"
    )
    summary_lines = [
        f"### Ledger pre-merge gate ({args.mode})",
        "",
        f"kind: {kind}",
        f"cards: {cards_label}",
        f"result rc: {marker_rc}",
        f"override: {override_status}",
    ]
    if error:
        summary_lines.append(f"error: {error}")
    if verdict.get("scoped_rc") is not None:
        summary_lines.append(f"scoped check rc: {verdict['scoped_rc']}")
    outside = verdict.get("new_out_of_scope") or []
    if outside:
        summary_lines.append("new out-of-scope drift:")
        for entry in outside[:80]:
            summary_lines.append(
                f"- {entry['kind']} {entry['card_id']}: {entry['before']} -> {entry['after']}"
            )
    _write_summary(args.summary, summary_lines)
    if error:
        print(f"::error::{error}")
    return exit_rc


if __name__ == "__main__":
    raise SystemExit(main())
