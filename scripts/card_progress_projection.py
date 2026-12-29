#!/usr/bin/env python3
"""Read-only six-state card progress projection; never writes the ledger or GitHub."""
from __future__ import annotations

import argparse
import base64
import csv
import io
import json
import re
import subprocess
import sys
from collections import Counter
from datetime import datetime, timezone

STATES = ("未着手", "実装中", "PR提出済", "部分実装済", "実装完了", "検証完了")
MAIN_STATES = {
    "in_progress": "部分実装済",
    "implemented": "実装完了",
    "tested": "検証完了",
}
# ASCII identifier boundaries permit card IDs next to Japanese text, but
# never match the middle of a longer ASCII identifier or number.
CARD_RE = re.compile(r"(?<![A-Za-z0-9_])[A-E][0-9]{3}(?![A-Za-z0-9_])")
CARD_PATH = re.compile(r"src/cards/per_card/([A-Ea-e][0-9]{3})\.rs\Z")
CARD_DECLARATION = re.compile(r"^[- ]*(?:Card|Cards)\s*[:：]", re.I)
SUBMITTED_REVIEW_STATES = {"COMMENTED", "APPROVED", "CHANGES_REQUESTED"}
SHA_RE = re.compile(r"[0-9a-f]{40}\Z")
VERDICT = re.compile(r"^[- ]*判定[:：]\s*(不合格|合格|対象外)(?:\s|$|[（(])", re.M)
SIGNATURE = re.compile(r"^Agent:\s*([^|\n]+)\|")
TARGET_HEAD = re.compile(r"^[- ]*対象\s*HEAD\s*[:：]\s*`?([0-9a-f]{40})`?(?=\s|$|[（(])", re.M | re.I)
SUPERSEDED = "atelier:superseded"


def labels(item):
    if not isinstance(item.get("labels"), list):
        raise ValueError("label inventory missing")
    return sorted(label["name"] for label in item["labels"])


def claims(item):
    return [label for label in labels(item) if label.startswith("claim:")]


def held(item):
    return any(label in {"atelier:hold", "atelier:failed", "atelier:needs-decision"}
               for label in labels(item))


def sha(value):
    if not isinstance(value, str) or not SHA_RE.fullmatch(value):
        raise ValueError("missing or invalid commit identity")
    return value


def gh_json(*args):
    return json.loads(subprocess.check_output(["gh", "api", *args], text=True, timeout=90))


def pages(endpoint):
    result = gh_json("--paginate", "--slurp", endpoint)
    if not isinstance(result, list) or any(not isinstance(page, list) for page in result):
        raise ValueError(f"incomplete page data: {endpoint}")
    return [row for page in result for row in page]


def object_page(endpoint, key):
    result = gh_json("--paginate", "--slurp", endpoint)
    if not isinstance(result, list) or not result:
        raise ValueError(f"missing page data: {endpoint}")
    rows = [row for page in result for row in page[key]]
    if any(page["total_count"] != len(rows) for page in result):
        raise ValueError(f"incomplete object pagination: {endpoint}")
    return rows


def main_sha(repo):
    return sha(gh_json(f"repos/{repo}/git/ref/heads/main")["object"]["sha"])


def open_prs(repo):
    result = pages(f"repos/{repo}/pulls?state=open&per_page=100")
    if len({p["number"] for p in result}) != len(result):
        raise ValueError("duplicate PR pagination")
    return result


def open_issues(repo):
    result = pages(f"repos/{repo}/issues?state=open&per_page=100")
    if len({p["number"] for p in result}) != len(result):
        raise ValueError("duplicate Issue pagination")
    return [row for row in result if "pull_request" not in row]


def fingerprint(items):
    return sorted((p["number"], p.get("updated_at"), labels(p),
                   p.get("head", {}).get("sha"), p.get("base", {}).get("sha"),
                   p.get("draft"), p.get("title")) for p in items)


def collect(repo):
    """Collect authoritative read-only GitHub inputs; fail on an unstable inventory."""
    before = main_sha(repo)
    ledger = gh_json(f"repos/{repo}/contents/data/bga-card-base-ledger.csv?ref={before}")
    if ledger.get("encoding") != "base64":
        raise ValueError("ledger content unavailable at immutable main")
    csv_text = base64.b64decode(ledger["content"]).decode("utf-8-sig")
    prs, issues = open_prs(repo), open_issues(repo)
    collected = []
    for pr in prs:
        number = pr["number"]
        detail = gh_json(f"repos/{repo}/pulls/{number}")
        if fingerprint([pr]) != fingerprint([detail]):
            raise ValueError(f"PR #{number} changed during collection")
        files = pages(f"repos/{repo}/pulls/{number}/files?per_page=100")
        if len(files) != detail["changed_files"] or len({f["filename"] for f in files}) != len(files):
            raise ValueError(f"incomplete changed files for PR #{number}")
        production = any(CARD_PATH.fullmatch(f["filename"]) and f["status"] != "removed" for f in files)
        reviews, checks = [], []
        if production and SUPERSEDED not in labels(pr):
            reviews = pages(f"repos/{repo}/pulls/{number}/reviews?per_page=100")
            checks = object_page(f"repos/{repo}/commits/{sha(pr['head']['sha'])}/check-runs?per_page=100&filter=all", "check_runs")
        detail.update(files=files, reviews=reviews, checks=checks)
        collected.append(detail)
    if before != main_sha(repo) or fingerprint(prs) != fingerprint(open_prs(repo)) or fingerprint(issues) != fingerprint(open_issues(repo)):
        raise ValueError("main, PR or Issue inventory changed during collection; retry")
    return {"main": before, "repo": repo, "observed_at": datetime.now(timezone.utc).isoformat(),
            "ledger": csv_text, "prs": collected, "issues": issues}


def review_states(pr):
    """Exact-head formal text records only; old reviews and generic comments are not evidence."""
    latest = {}
    head = sha(pr["head"]["sha"])
    if not isinstance(pr.get("reviews"), list):
        raise ValueError(f"review inventory missing for PR #{pr.get('number')}")
    for review in pr["reviews"]:
        body = str(review.get("body") or "")
        match = VERDICT.search(body)
        signature = SIGNATURE.match(body)
        if (review.get("commit_id") != head
                or review.get("state") not in SUBMITTED_REVIEW_STATES
                or not match or not signature):
            continue
        # Pending drafts have no submitted_at; malformed timestamps or
        # identity cannot constitute a publicly submitted review record.
        submitted_at = review.get("submitted_at")
        login = (review.get("user") or {}).get("login")
        review_id = review.get("id")
        if not isinstance(submitted_at, str) or not isinstance(login, str) or not login.strip():
            continue
        if type(review_id) is not int or review_id <= 0:
            continue
        try:
            submitted = datetime.fromisoformat(submitted_at.replace("Z", "+00:00"))
            if submitted.tzinfo is None:
                continue
            submitted_at = submitted.astimezone(timezone.utc).isoformat()
        except ValueError:
            continue
        # GitHub's review commit identity alone does not authenticate a
        # stale copied verdict. Require exactly one matching target line.
        targets = {target.lower() for target in TARGET_HEAD.findall(body)}
        if targets != {head}:
            continue
        if not any(heading in body for heading in ("## 独立レビュー判定", "## 独立再レビュー判定", "## 自己レビュー判定（Persistent 専用例外）")):
            continue
        actor = signature.group(1).strip()
        if not actor:
            continue
        identity = (login, actor)
        record = {"id": review_id, "actor": actor, "verdict": match.group(1), "at": submitted_at}
        if identity not in latest or (record["at"], record["id"]) > (latest[identity]["at"], latest[identity]["id"]):
            latest[identity] = record
    return sorted(latest.values(), key=lambda item: (item["at"], item["id"]))


def latest_checks(checks):
    latest = {}
    for check in checks:
        app = (check.get("app") or {}).get("id")
        key = (app, check["name"])
        if key not in latest or int(check.get("id", 0)) >= int(latest[key].get("id", 0)):
            latest[key] = check
    return list(latest.values())


def project(snapshot):
    """Project status, never infer acceptance from PR CI or mutate main records."""
    main = sha(snapshot["main"])
    raw = list(csv.DictReader(io.StringIO(snapshot["ledger"])))
    ids = [row["card_id"] for row in raw]
    if len(ids) != 840 or len(set(ids)) != 840 or any(not CARD_RE.fullmatch(cid) for cid in ids):
        raise ValueError("expected exactly 840 unique valid card IDs")
    if any(row["implementation_status"] not in {"not_started", *MAIN_STATES} for row in raw):
        raise ValueError("unknown legacy ledger status; migrate reader explicitly")
    prs = snapshot["prs"]
    issues = snapshot["issues"]
    if len({p["number"] for p in prs}) != len(prs) or len({p["number"] for p in issues}) != len(issues):
        raise ValueError("duplicate inventory")
    by_card = {cid: [] for cid in ids}
    issue_claims = {cid: [] for cid in ids}
    unclassified = []
    for pr in prs:
        if pr.get("state") != "open":
            raise ValueError("non-open PR in open snapshot")
        head = sha(pr["head"]["sha"])
        if (not isinstance(pr.get("files"), list)
                or len(pr["files"]) != pr["changed_files"]
                or len({f["filename"] for f in pr["files"]}) != len(pr["files"])):
            raise ValueError("incomplete or duplicate file inventory")
        if not isinstance(pr.get("reviews"), list) or not isinstance(pr.get("checks"), list):
            raise ValueError(f"review/check inventory missing for PR #{pr.get('number')}")
        # A named Card/Cards field is the explicit target contract. Only
        # fall back to title mentions if there is no explicit field at all.
        declaration_lines = [line for line in str(pr.get("body") or "").splitlines()
                             if CARD_DECLARATION.match(line)]
        declared = ({cid for line in declaration_lines for cid in CARD_RE.findall(line)}
                    if declaration_lines else set(CARD_RE.findall(pr["title"])))
        # A new production per-card source is direct candidate evidence;
        # a modified existing card file may merely be a supporting test.
        card_ids = {match.group(1).upper() for f in pr["files"]
                    if f["status"] != "removed" and (match := CARD_PATH.fullmatch(f["filename"]))
                    and (f["status"] == "added" or match.group(1).upper() in declared)}
        if not card_ids:
            unclassified.append(pr["number"])
        records = review_states(pr)
        # Only exact-head check runs can describe current CI. An absent or
        # foreign head is shown as unverified, not success/failure/pending.
        current_checks = latest_checks([c for c in pr["checks"] if c.get("head_sha") == head])
        unverified_checks = sorted({c["name"] for c in pr["checks"] if c.get("head_sha") != head})
        negative = [r for r in records if r["verdict"] == "不合格"]
        positive = [r for r in records if r["verdict"] == "合格"]
        result = "要修正" if negative else ("合格記録あり" if positive else "未確認")
        item = {"number": pr["number"], "head": head, "base": sha(pr["base"]["sha"]),
                "title": pr["title"], "draft": bool(pr["draft"]), "claims": claims(pr),
                "hold": held(pr), "superseded": SUPERSEDED in labels(pr),
                "mergeable_state": pr.get("mergeable_state"), "review": result, "reviews": records,
                "checks_pending": sorted({c["name"] for c in current_checks if c["status"] != "completed"}),
                "checks_failed": sorted({c["name"] for c in current_checks if c["conclusion"] in {"failure", "timed_out", "cancelled"}}),
                "checks_unverified": unverified_checks}
        for cid in card_ids:
            if cid not in by_card:
                raise ValueError(f"unknown per-card source ID: {cid}")
            # An added production file is direct candidate evidence even if
            # omitted from a PR's explicit Card list, but do not transfer the
            # PR's verdict to a card explicitly outside that review scope.
            card_item = item if not declaration_lines or cid in declared else {
                **item, "review": "未確認", "reviews": []
            }
            by_card[cid].append(card_item)
    for issue in issues:
        if issue.get("state") != "open":
            raise ValueError("non-open Issue in open snapshot")
        if not claims(issue) or held(issue):
            continue
        for cid in set(CARD_RE.findall(issue["title"])):
            if cid in issue_claims:
                issue_claims[cid].append({"number": issue["number"], "claims": claims(issue)})
    result = []
    for row in raw:
        cid, legacy = row["card_id"], row["implementation_status"]
        candidates = sorted(by_card[cid], key=lambda p: -p["number"])
        active = [p for p in candidates if not p["superseded"]]
        # A main-merged partial/complete status never moves backward because a PR opens.
        status = MAIN_STATES.get(legacy, "PR提出済" if active else ("実装中" if issue_claims[cid] else "未着手"))
        negatives = [p["number"] for p in active if p["review"] == "要修正"]
        positives = [p["number"] for p in active if p["review"] == "合格記録あり"]
        result.append({"card_id": cid, "name": row.get("name_ja", ""), "main_status": legacy,
                       "status": status, "needs_fix": bool(negatives) and not bool(positives), "fix_scope": "candidate_pr",
                       "negative_review_prs": negatives, "positive_review_prs": positives,
                       "candidates": candidates, "issue_claims": issue_claims[cid]})
    count = Counter(row["status"] for row in result)
    return {"main": main, "repo": snapshot["repo"], "observed_at": snapshot["observed_at"],
            "counts": dict.fromkeys(STATES, 0) | dict(count),
            "needs_fix_count": sum(row["needs_fix"] for row in result),
            "open_pr_count": len(prs), "unclassified_prs": unclassified, "cards": result}


def display(report):
    print(f"main {report['main']} / {report['observed_at']} / open PR {report['open_pr_count']}")
    print("source:", report.get("source", "fixture"))
    print(" / ".join(f"{k} {v}" for k, v in report["counts"].items()))
    print(f"要修正（exact review、不合格候補あり・合格候補なし）: {report['needs_fix_count']}")
    print("カード\t状態\t要修正\tPR（head/判定・失敗/進行中）")
    for row in report["cards"]:
        if row["main_status"] == "tested" and not row["needs_fix"]:
            continue
        candidates = [p for p in row["candidates"] if not p["superseded"]]
        detail = "; ".join(f"#{p['number']} {p['head'][:8]} {p['review']}"
                           + (" HOLD" if p["hold"] else "")
                           + (" CI失敗:" + ",".join(p["checks_failed"]) if p["checks_failed"] else "")
                           + (" CI中:" + ",".join(p["checks_pending"]) if p["checks_pending"] else "")
                           + (" CI対象HEAD未確認:" + ",".join(p["checks_unverified"]) if p["checks_unverified"] else "")
                           for p in candidates)
        print(f"{row['card_id']} {row['name']}\t{row['status']}\t{'要修正' if row['needs_fix'] else '—'}\t{detail}")
    print("未分類PR（per_card実pathなし。推測でカードに対応させない）:", report["unclassified_prs"])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default="cueikusuta/agricola-re-ai")
    parser.add_argument("--snapshot", help="read-only snapshot JSON path; '-' for stdin")
    parser.add_argument("--json", action="store_true", help="emit all 840 cards")
    args = parser.parse_args(argv)
    try:
        if args.snapshot == "-":
            snapshot = json.load(sys.stdin)
        elif args.snapshot:
            with open(args.snapshot, encoding="utf-8") as handle:
                snapshot = json.load(handle)
        else:
            snapshot = collect(args.repo)
        result = project(snapshot)
        result["source"] = "provided-snapshot (not live-verified by this run)" if args.snapshot else "github-read-only"
        if args.json:
            print(json.dumps(result, ensure_ascii=False))
        else:
            display(result)
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as exc:
        print(f"UNKNOWN: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
