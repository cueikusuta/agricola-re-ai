"""Prepare Issue drafts, group open PRs and inspect a merge without checking out PR code."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import posixpath
import re
import subprocess
import sys

HOT = ("src/card_events", "src/engine", "src/cards/mod.rs", "src/policy.rs",
       "src/registry.rs", "src/model.rs", "data/bga-card-base-ledger.csv")


def nonempty(value):
    if not value.strip() or "\n" in value or "\r" in value:
        raise argparse.ArgumentTypeError("expected a non-empty single line")
    return value.strip()


def issue(args):
    labels = [f"atelier:tier-{args.tier}"]
    if any(posixpath.normpath(path.replace("\\", "/")).startswith(HOT) for path in args.allow):
        labels.append("atelier:serial")
    if args.cards:
        ids = {card.upper() for card in args.cards}
        if not all(re.fullmatch(r"[A-Z][0-9]{3}", card) for card in ids):
            raise ValueError("expected card IDs such as A001")
        if len(ids) != len(args.cards):
            raise ValueError("duplicate card ID")
    body = "\n\n".join([
        "### 完了条件\n" + "\n".join("- " + item for item in args.accept),
        "### 触る範囲・触ってはいけない範囲\n- 触る範囲: " + ", ".join(args.allow)
        + "\n- 触ってはいけない範囲: " + ", ".join(args.deny),
        "### 検証コマンド\n~~~\n" + "\n".join(args.check) + "\n~~~",
        f"### 難易度ラベル確認\n{labels[0]}",
        "### 背景・公式ルール典拠・依存関係\n" + args.context
        + ("\n対象カード " + ", ".join(sorted(ids)) if args.cards else ""),
    ])
    return dict(title=args.title, body=body, labels=labels)


def gh(endpoint, *options):
    data = subprocess.check_output(["gh", "api", "repos/{owner}/{repo}/" + endpoint, *options])
    return json.loads(data)


def outside_fences(body):
    """Keep top-level Markdown prose, separating it across code blocks."""
    prose = []
    fence = None
    for line in body.splitlines():
        if fence:
            closing = re.fullmatch(r" {0,3}(`{3,}|~{3,})[ \t]*", line)
            if closing and closing[1].startswith(fence):
                fence = None
            continue
        opening = re.fullmatch(r" {0,3}(`{3,}|~{3,})(.*)", line)
        if opening and (opening[1][0] == "~" or "`" not in opening[2]):
            fence = opening[1]
            # A blank line would still match the whitespace in "Closes #N".
            prose.append("---")
        else:
            prose.append(line)
    return "\n".join(prose)



def card_id(value):
    if not re.fullmatch(r"[A-Za-z][0-9]{3}", value):
        raise argparse.ArgumentTypeError("expected a card ID such as E126")
    return value.upper()


def declared_cards(body):
    for line in body.splitlines():
        match = re.match(r"(?i)^\s*card:\s*(.*)", line)
        if match and not match[1].startswith("<"):
            yield from re.findall(r"(?<![A-Z0-9_])[A-Z][0-9]{3}(?![A-Z0-9_])", match[1].upper())


def queue(rows):
    by_issue = defaultdict(list)
    replacements = defaultdict(list)
    tasks = {}
    for row in rows:
        if row.get("state", "").lower() != "open":
            continue
        number = int(row.get("number") or row["issue_number"])
        if number in tasks:
            raise ValueError(f"duplicate open PR #{number} in queue input; refresh the PR list and retry")
        body = outside_fences(re.sub(r"<!--.*?-->", " ", row.get("body") or "", flags=re.DOTALL))
        issues = sorted(set(map(int, re.findall(
            r"(?i)\b(?:clos(?:e[sd]?)|fix(?:e[sd])?|resolv(?:e[sd]?)):?\s+#(\d+)\b", body))))
        for target in issues:
            by_issue[target].append(number)
        for target in re.findall(r"(?im)^\s*supersedes\s+#(\d+)\b", body):
            replacements[int(target)].append(number)
        tasks[number] = dict(pr=number, title=row["title"], draft=row.get("draft"),
                             issues=issues, owners=[a["login"] for a in row.get("assignees") or []])
    for number, task in tasks.items():
        task["same_issue"] = sorted({n for i in task["issues"] for n in by_issue[i]} - {number})
        task["replaced_by"] = sorted(set(replacements[number]))
        task["next"] = ("check_overlap" if task["same_issue"] or task["replaced_by"]
                        else "wait_draft" if task["draft"] else "inspect")
    return sorted(tasks.values(), key=lambda t: t["pr"])


NEXT_STEPS = ("check_overlap", "wait_draft", "inspect")


def list_tasks(args):
    if args.input:
        rows = json.loads(args.input.read_text(encoding="utf-8-sig"))
    else:
        pages = gh("pulls?state=open&per_page=100", "--paginate", "--slurp")
        rows = [row for page in pages for row in page]
    # Compute links across the entire snapshot before selecting work.
    tasks = queue(rows)
    cards = set(args.card or [])
    card_prs = {
        int(row.get("number") or row["issue_number"]) for row in rows
        if row.get("state", "").lower() == "open"
        and not cards.isdisjoint(declared_cards(row.get("body") or ""))
    } if cards else None
    selected = [
        task for task in tasks
        if (not args.pr or task["pr"] in args.pr)
        and (card_prs is None or task["pr"] in card_prs)
        and (not args.issue or set(args.issue).intersection(task["issues"]))
        and (not args.step or task["next"] == args.step)
    ]
    if not args.summary:
        return selected
    return dict(open_prs=len(tasks), matched=len(selected), by_next={
        step: sum(t["next"] == step for t in selected) for step in NEXT_STEPS
    })


def git(*args, cwd=None):
    return subprocess.check_output(["git", *args], cwd=cwd).decode("utf-8")


def inspect(base, head, cwd=None):
    for sha in (base, head):
        if not re.fullmatch("[0-9a-f]{40}", sha):
            raise ValueError("full commit SHA required")
    # Include the deleted source path even when Git detects a rename.
    paths = git("diff", "--no-renames", "--name-only", "-z", base + "..." + head, cwd=cwd)
    result = subprocess.run(["git", "merge-tree", "--write-tree", "--name-only", "-z",
                             base, head], cwd=cwd, stdout=subprocess.PIPE)
    tree, _, rest = result.stdout.decode("utf-8").partition("\0")
    conflicts = rest.partition("\0\0")[0].split("\0") if result.returncode == 1 else []
    if result.returncode not in (0, 1) or not tree or (result.returncode and not conflicts[0]):
        raise ValueError("cannot compute merge, check commit availability and Git version")
    unchanged = not conflicts and tree == git("rev-parse", base + "^{tree}", cwd=cwd).strip()
    return dict(base=base, head=head, files=paths.split("\0")[:-1], conflicts=conflicts,
                next="resolve_and_retest" if conflicts else
                "verify_already_integrated" if unchanged else "independent_review")


def checks(pages, head):
    runs = [run for page in pages for run in page["check_runs"]]
    if not pages or any(page["total_count"] != len(runs) for page in pages):
        raise ValueError("incomplete check results")
    if len({r["id"] for r in runs}) != len(runs):
        raise ValueError("incomplete check results")
    if any(run["head_sha"] != head for run in runs):
        raise ValueError("stale checks")
    return [dict(name=r["name"], result=r["conclusion"] or r["status"],
                 url=r["html_url"]) for r in runs]


def live_refs(base_ref, pull_ref):
    output = git("ls-remote", "--refs", "origin", base_ref, pull_ref)
    refs = {ref: sha for sha, ref in (line.split("\t") for line in output.splitlines())}
    if set(refs) != {base_ref, pull_ref}:
        raise ValueError("missing or ambiguous remote refs")
    return refs[base_ref], refs[pull_ref]


def review(args):
    if args.commits:
        return dict(inspect(*args.commits), pr=args.pr, checks=None, source="offline")
    endpoint = f"pulls/{args.pr}"
    pr = gh(endpoint)
    if pr["state"] != "open":
        raise ValueError("PR is closed")
    base_ref = "refs/heads/" + pr["base"]["ref"]
    pull_ref = f"refs/pull/{args.pr}/head"
    base, head = live_refs(base_ref, pull_ref)
    if head != pr["head"]["sha"]:
        raise ValueError("PR head differs from origin")
    # Do not change local branches, remote tracking refs or another worker's FETCH_HEAD.
    subprocess.run(["git", "fetch", "--no-tags", "--no-write-fetch-head", "--refmap=",
                    "origin", pull_ref, base_ref],
                   check=True)
    report = inspect(base, head)
    pages = gh(f"commits/{head}/check-runs?per_page=100", "--paginate", "--slurp")
    latest = gh(endpoint)
    if (latest["state"] != "open" or latest["head"]["sha"] != head
            or latest["base"]["ref"] != pr["base"]["ref"]
            or live_refs(base_ref, pull_ref) != (base, head)):
        raise ValueError("PR changed during inspection")
    return dict(report, pr=args.pr, draft=latest["draft"], checks=checks(pages, head),
                source="github", branch=latest["head"]["ref"], base_branch=latest["base"]["ref"],
                owners=[a["login"] for a in latest["assignees"]])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    draft = commands.add_parser("issue", help="print a draft, without publishing or marking ready")
    for name in ("title", "context"):
        draft.add_argument("--" + name, type=nonempty, required=True)
    for name in ("accept", "allow", "deny", "check"):
        draft.add_argument("--" + name, type=nonempty, action="append", required=True)
    draft.add_argument("--tier", choices=("1", "2", "3"), required=True)
    draft.add_argument("--cards", nargs="+", help="one or more distinct card IDs, e.g. A001 B002")
    draft.set_defaults(run=issue)
    listing = commands.add_parser("queue", help="find possible duplicate work across open PRs")
    listing.add_argument("--input", type=Path, help="offline JSON array of PRs")
    listing.add_argument("--pr", type=int, nargs="+", help="select any of these PRs")
    listing.add_argument("--card", type=card_id, nargs="+", help="match any ID on Card: lines")
    listing.add_argument("--issue", type=int, nargs="+", help="select any of these closing issues")
    listing.add_argument("--next", dest="step", choices=NEXT_STEPS)
    listing.add_argument("--summary", action="store_true", help="return counts only")
    listing.set_defaults(run=list_tasks)
    detail = commands.add_parser("review", help="inspect changed paths, conflicts and check runs")
    detail.add_argument("pr", type=int)
    detail.add_argument("--commits", nargs=2, metavar=("BASE", "HEAD"), help="offline, no CI")
    detail.set_defaults(run=review)
    args = parser.parse_args(argv)
    try:
        print(json.dumps(args.run(args), ensure_ascii=False, indent=2))
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
