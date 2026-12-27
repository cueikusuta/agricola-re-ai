"""Read-only progress dashboard for the agricola-re-ai project.

Prints one Markdown page (or JSON with ``--json``) from ``gh`` read queries and
local files.  Nothing is written to GitHub.  The metrics follow the 2026-12-26
analysis (AGRI-3/4/5):

* open PR classification: draft / hold / replacement_found / needs_decision /
  changes_requested / ci_fix / active, plus DIRTY (conflict) counts
* flow: merged PRs per day and createdAt -> mergedAt latency
* CI: conclusion mix, duration median and failed job names of the Rust CI
* issues: has_open_pr / ready / in_progress / needs_spec / needs_decision /
  failed / hold / external / unlabeled
* cards: ledger ``implementation_status`` vs. #202 source evidence
* AI gates: G0 gate and mode-wide verification runs, G1 issue states

Usage::

    python scripts/progress_report.py                    # last 7 days
    python scripts/progress_report.py --days 14
    python scripts/progress_report.py --since 2026-12-19 --until 2026-12-26
    python scripts/progress_report.py --json
    python scripts/progress_report.py --save-input snapshot.json
    python scripts/progress_report.py --input snapshot.json   # offline rerun
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from datetime import date, datetime, timedelta, timezone
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
JST = timezone(timedelta(hours=9))

CLOSING = re.compile(
    r"(?i)\b(?:clos(?:e[sd]?)|fix(?:e[sd])?|resolv(?:e[sd]?))\s+#(\d+)\b")
SUPERSEDES = re.compile(
    r"(?im)^\s*(?:supersedes|replaces|replacement\s+for)\s+#(\d+)\b")

PR_KINDS = ("active", "ci_fix", "changes_requested", "draft", "hold",
            "replacement_found", "needs_decision")
FAILING_CHECKS = {"FAILURE", "TIMED_OUT", "STARTUP_FAILURE"}
MERGE_STATES_KNOWN = {"CLEAN", "DIRTY", "BLOCKED", "UNSTABLE", "BEHIND", "HAS_HOOKS", "DRAFT"}

ISSUE_KINDS = ("has_open_pr", "ready", "in_progress", "needs_spec",
               "needs_decision", "failed", "hold", "external", "unlabeled", "other")

CARD_STATUSES = ("not_started", "in_progress", "implemented", "tested")


def gh_json(*args):
    output = subprocess.check_output(["gh", *args], cwd=ROOT)
    return json.loads(output or b"null")


def merge_state_is_known(pr):
    return (pr.get("mergeStateStatus") or "").upper() in MERGE_STATES_KNOWN


def refresh_merge_states(open_prs, batch=50):
    """Re-read UNKNOWN mergeStateStatus values through GraphQL; returns how many resolved."""
    unknown = [int(pr["number"]) for pr in open_prs if not merge_state_is_known(pr)]
    if not unknown:
        return 0
    try:
        repo = (gh_json("repo", "view", "--json", "nameWithOwner") or {}).get("nameWithOwner") or ""
    except (subprocess.CalledProcessError, OSError, ValueError):
        return 0
    if "/" not in repo:
        return 0
    owner, name = repo.split("/", 1)
    by_number = {int(pr["number"]): pr for pr in open_prs}
    resolved = 0
    for start in range(0, len(unknown), batch):
        chunk = unknown[start:start + batch]
        fields = " ".join(f"p{n}: pullRequest(number: {n}) {{ number mergeStateStatus }}"
                          for n in chunk)
        query = f'query {{ repository(owner: "{owner}", name: "{name}") {{ {fields} }} }}'
        try:
            data = gh_json("api", "graphql", "-f", f"query={query}")
        except (subprocess.CalledProcessError, OSError, ValueError):
            break
        repository = ((data or {}).get("data") or {}).get("repository") or {}
        for node in repository.values():
            if not isinstance(node, dict):
                continue
            state = (node.get("mergeStateStatus") or "").upper()
            pr = by_number.get(int(node.get("number") or 0))
            if pr is not None and state in MERGE_STATES_KNOWN:
                pr["mergeStateStatus"] = state
                resolved += 1
    return resolved


def parse_time(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def label_names(row):
    return {label["name"] if isinstance(label, dict) else label
            for label in row.get("labels") or []}


def percentile(values, fraction):
    ordered = sorted(values)
    if not ordered:
        return None
    index = max(0, min(len(ordered) - 1, int(round(fraction * (len(ordered) - 1)))))
    return ordered[index]


def median(values):
    return statistics.median(values) if values else None


# --- PR classification ------------------------------------------------------


def classify_pull_requests(open_prs):
    superseded_by = defaultdict(list)
    for pr in open_prs:
        for target in SUPERSEDES.findall(pr.get("body") or ""):
            superseded_by[int(target)].append(int(pr["number"]))
    kinds = {}
    for pr in open_prs:
        number = int(pr["number"])
        labels = label_names(pr)
        failing = [check for check in pr.get("statusCheckRollup") or []
                   if (check.get("conclusion") or "").upper() in FAILING_CHECKS]
        if pr.get("isDraft", pr.get("draft")):
            kind = "draft"
        elif labels & {"atelier:hold", "atelier:rebuild"}:
            kind = "hold"
        elif number in superseded_by:
            kind = "replacement_found"
        elif "atelier:needs-decision" in labels:
            kind = "needs_decision"
        elif (pr.get("reviewDecision") or "").upper() == "CHANGES_REQUESTED":
            kind = "changes_requested"
        elif failing:
            kind = "ci_fix"
        else:
            kind = "active"
        kinds[number] = kind
    counts = Counter(kinds.values())
    dirty = Counter(int(pr["number"]) for pr in open_prs
                    if (pr.get("mergeStateStatus") or "").upper() == "DIRTY")
    dirty_by_kind = Counter(kinds[number] for number in dirty if number in kinds)
    unknown_merge = sum(1 for pr in open_prs if not merge_state_is_known(pr))
    actionable = counts["active"] + counts["ci_fix"] + counts["changes_requested"]
    return {
        "total": len(open_prs),
        "counts": {kind: counts.get(kind, 0) for kind in PR_KINDS},
        "actionable": actionable,
        "dirty_total": len(dirty),
        "dirty_by_kind": {kind: dirty_by_kind.get(kind, 0) for kind in PR_KINDS},
        "merge_state_unknown": unknown_merge,
        "rebuild": sum("atelier:rebuild" in label_names(pr) for pr in open_prs),
        "superseded": {str(target): sorted(by) for target, by in sorted(superseded_by.items())},
        "numbers": {kind: sorted((n for n, k in kinds.items() if k == kind), reverse=True)
                    for kind in PR_KINDS},
    }


# --- issue classification ---------------------------------------------------


def classify_issues(issues, open_prs):
    linked = set()
    for pr in open_prs:
        linked.update(int(number) for number in CLOSING.findall(pr.get("body") or ""))
    counts = Counter()
    for issue in issues:
        labels = label_names(issue)
        number = int(issue["number"])
        if number in linked:
            kind = "has_open_pr"
        elif "atelier:external" in labels:
            kind = "external"
        elif "atelier:in-progress" in labels:
            kind = "in_progress"
        elif "atelier:hold" in labels:
            kind = "hold"
        elif "atelier:needs-spec" in labels:
            kind = "needs_spec"
        elif "atelier:needs-decision" in labels:
            kind = "needs_decision"
        elif "atelier:failed" in labels:
            kind = "failed"
        elif "atelier:ready" in labels:
            kind = "ready"
        elif not any(label.startswith("atelier:") for label in labels):
            kind = "unlabeled"
        else:
            kind = "other"
        counts[kind] += 1
    return {
        "total": len(issues),
        "counts": {kind: counts.get(kind, 0) for kind in ISSUE_KINDS},
        "linked_by_open_pr": len(linked),
    }


# --- flow / CI --------------------------------------------------------------


def flow_metrics(merged_prs, since, until):
    per_day = Counter()
    hours = []
    for pr in merged_prs:
        merged_at = pr.get("mergedAt")
        created_at = pr.get("createdAt")
        if not merged_at or not created_at:
            continue
        merged = parse_time(merged_at)
        if not (since <= merged.date() <= until):
            continue
        per_day[merged.date()] += 1
        hours.append((merged - parse_time(created_at)).total_seconds() / 3600)
    days = []
    current = since
    while current <= until:
        days.append(current)
        current += timedelta(days=1)
    total = sum(per_day.values())
    return {
        "total": total,
        "days": len(days),
        "per_day_mean": round(total / len(days), 1) if days else 0.0,
        "per_day": {day.isoformat(): per_day.get(day, 0) for day in days},
        "median_hours": round(median(hours), 2) if hours else None,
        "p90_hours": round(percentile(hours, 0.9), 2) if hours else None,
    }


def ci_metrics(runs, failed_jobs):
    conclusions = Counter()
    durations = []
    success_durations = []
    for run in runs:
        conclusion = (run.get("conclusion") or "in_progress").lower()
        conclusions[conclusion] += 1
        started, updated = run.get("startedAt"), run.get("updatedAt")
        if conclusion in ("success", "failure") and started and updated:
            seconds = (parse_time(updated) - parse_time(started)).total_seconds()
            durations.append(seconds)
            if conclusion == "success":
                success_durations.append(seconds)
    job_counts = Counter()
    for names in failed_jobs.values():
        job_counts.update(names)
    return {
        "total": len(runs),
        "capped": len(runs) >= 1000,
        "conclusions": dict(conclusions),
        "median_seconds": round(median(durations)) if durations else None,
        "p90_seconds": round(percentile(durations, 0.9)) if durations else None,
        "success_median_seconds": round(median(success_durations)) if success_durations else None,
        "failure_jobs": dict(job_counts.most_common()),
        "failure_samples": len(failed_jobs),
    }


# --- cards ------------------------------------------------------------------


def card_crosstab(pairs):
    crosstab = {ledger: Counter() for ledger in CARD_STATUSES}
    ledger_counts = Counter()
    certified_counts = Counter()
    ahead = behind = unknown = 0
    for ledger, certified in pairs:
        if ledger not in CARD_STATUSES or certified not in CARD_STATUSES:
            unknown += 1
            continue
        crosstab[ledger][certified] += 1
        ledger_counts[ledger] += 1
        certified_counts[certified] += 1
        if CARD_STATUSES.index(certified) > CARD_STATUSES.index(ledger):
            ahead += 1
        elif CARD_STATUSES.index(certified) < CARD_STATUSES.index(ledger):
            behind += 1
    return {
        "total": len(pairs),
        "crosstab": {ledger: {certified: crosstab[ledger].get(certified, 0)
                              for certified in CARD_STATUSES}
                     for ledger in CARD_STATUSES},
        "ledger": {status: ledger_counts.get(status, 0) for status in CARD_STATUSES},
        "certified": {status: certified_counts.get(status, 0) for status in CARD_STATUSES},
        "drift_ahead": ahead,
        "drift_behind": behind,
        "unknown": unknown,
    }


def card_summary():
    try:
        from scripts import check_bga_card_status_consistency as checker
    except ImportError:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import check_bga_card_status_consistency as checker
    index = checker.SourceIndex()
    specs = checker.load_specs()
    pairs = []
    for row in checker.load_ledger():
        spec = specs.get(row["card_id"])
        certified = checker.evidence(spec, index)["certified"] if spec else "no_spec"
        pairs.append((row.get("implementation_status", ""), certified))
    return card_crosstab(pairs)


# --- gates ------------------------------------------------------------------


def summarize_gate(runs):
    done = [run for run in runs
            if (run.get("conclusion") or "").lower() in ("success", "failure")]
    fallback = [run for run in runs
                if (run.get("conclusion") or "").lower() not in ("", "action_required", "cancelled")]
    latest = (done or fallback or runs or [None])[0]
    return {
        "total": len(runs),
        "success": sum((run.get("conclusion") or "").lower() == "success" for run in runs),
        "failure": sum((run.get("conclusion") or "").lower() == "failure" for run in runs),
        "latest": None if not latest else {
            "conclusion": latest.get("conclusion"),
            "created_at": latest.get("createdAt"),
            "url": latest.get("url"),
        },
    }


# --- collection -------------------------------------------------------------


def workflow_runs(workflow, limit=50):
    return gh_json("run", "list", "--workflow", workflow, "--limit", str(limit),
                   "--json", "databaseId,conclusion,status,createdAt,updatedAt,url")


def issue_state(number):
    data = gh_json("api", "repos/{owner}/{repo}/issues/" + str(number))
    return {"number": int(number), "state": data.get("state"),
            "labels": sorted(label_names(data)), "title": data.get("title")}


def collect(since, until, failure_samples=10):
    open_prs = gh_json("pr", "list", "--state", "open", "--limit", "500", "--json",
                       "number,title,isDraft,mergeStateStatus,labels,createdAt,updatedAt,"
                       "reviewDecision,statusCheckRollup,body")
    refresh_merge_states(open_prs)
    merged = gh_json("pr", "list", "--state", "merged",
                     "--search", f"merged:{since}..{until}", "--limit", "2000",
                     "--json", "number,title,createdAt,mergedAt,headRefName")
    issues = gh_json("issue", "list", "--state", "open", "--limit", "500", "--json",
                     "number,title,labels,createdAt,updatedAt")
    ci_runs = gh_json("run", "list", "--workflow", "ci.yml", "--created", f">={since}",
                      "--limit", "1000", "--json",
                      "databaseId,conclusion,status,createdAt,startedAt,updatedAt,url")
    failed_jobs = {}
    failed = [run for run in ci_runs if (run.get("conclusion") or "").lower() == "failure"]
    for run in failed[:failure_samples]:
        pages = gh_json("api",
                        f"repos/{{owner}}/{{repo}}/actions/runs/{run['databaseId']}/jobs?per_page=100",
                        "--paginate", "--slurp")
        failed_jobs[str(run["databaseId"])] = [
            job.get("name", "")
            for page in pages for job in page.get("jobs", [])
            if (job.get("conclusion") or "").lower() == "failure"]
    return {
        "collected_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "open_pull_requests": open_prs,
        "merged_pull_requests": merged,
        "issues": issues,
        "ci_runs": ci_runs,
        "ci_failed_jobs": failed_jobs,
        "gates": {
            "g0": workflow_runs("g0-gate.yml"),
            "mode_verification": workflow_runs("mode-verification.yml"),
            "g1_issues": [issue_state(221), issue_state(222)],
        },
        "cards": card_summary(),
    }


# --- report building --------------------------------------------------------


def build_report(raw, since, until):
    open_prs = raw.get("open_pull_requests") or []
    issues = raw.get("issues") or []
    gates = raw.get("gates") or {}
    return {
        "collected_at": raw.get("collected_at"),
        "window": {"since": since.isoformat(), "until": until.isoformat()},
        "prs": classify_pull_requests(open_prs),
        "flow": flow_metrics(raw.get("merged_pull_requests") or [], since, until),
        "ci": ci_metrics(raw.get("ci_runs") or [], raw.get("ci_failed_jobs") or {}),
        "issues": classify_issues(issues, open_prs),
        "cards": raw.get("cards"),
        "gates": {
            "g0": summarize_gate(gates.get("g0") or []),
            "mode_verification": summarize_gate(gates.get("mode_verification") or []),
            "g1_issues": gates.get("g1_issues") or [],
        },
    }


# --- presentation -----------------------------------------------------------

PR_LABELS = {
    "active": "active（レビュー待ち・着手可）",
    "ci_fix": "CI修正",
    "changes_requested": "changes_requested",
    "draft": "draft",
    "hold": "hold（atelier:hold / atelier:rebuild）",
    "replacement_found": "replacement_found（後継PRあり）",
    "needs_decision": "needs_decision",
}

ISSUE_LABELS = {
    "has_open_pr": "has_open_pr",
    "ready": "ready",
    "in_progress": "in-progress",
    "needs_spec": "needs-spec",
    "needs_decision": "needs-decision",
    "failed": "failed",
    "hold": "hold",
    "external": "external",
    "unlabeled": "未ラベル",
    "other": "その他",
}


def format_hours(value):
    if value is None:
        return "-"
    if value < 1:
        return f"{round(value * 60)}分"
    return f"{value:.1f}時間"


def format_seconds(value):
    if value is None:
        return "-"
    if value < 120:
        return f"{value}秒"
    return f"{value}秒（{value / 60:.1f}分）"


def format_jst(text):
    if not text:
        return "-"
    return parse_time(text).astimezone(JST).strftime("%Y-%m-%d %H:%M JST")


def render_markdown(report):
    lines = []
    add = lines.append
    window = report["window"]
    add("# 進捗ダッシュボード")
    add("")
    add(f"- 期間: {window['since']} 〜 {window['until']}（UTC日付、{report['flow']['days']}日）")
    add(f"- 取得: {format_jst(report.get('collected_at'))}（GitHub 読み取りのみ・書き込みなし）")
    add("")

    prs = report["prs"]
    add(f"## PR（open {prs['total']} 件）")
    add("")
    add("| 分類 | 件数 | うち DIRTY |")
    add("| --- | ---: | ---: |")
    for kind in PR_KINDS:
        add(f"| {PR_LABELS[kind]} | {prs['counts'][kind]} | {prs['dirty_by_kind'][kind]} |")
    add(f"| **合計** | **{prs['total']}** | **{prs['dirty_total']}** |")
    add("")
    add(f"- 要対応（active + CI修正 + changes_requested）: {prs['actionable']} 件")
    unknown_merge = prs.get("merge_state_unknown", 0)
    if unknown_merge:
        add(f"- 競合（mergeStateStatus=DIRTY）: {prs['dirty_total']} 件"
            f"（**計測不能: mergeStateStatus が UNKNOWN の PR が {unknown_merge} 件。"
            "DIRTY は過小の可能性**）")
    else:
        add(f"- 競合（mergeStateStatus=DIRTY）: {prs['dirty_total']} 件")
    add(f"- atelier:rebuild 付き: {prs['rebuild']} 件")
    if prs["superseded"]:
        links = ", ".join(f"#{target}←{'/'.join('#' + str(n) for n in by)}"
                          for target, by in list(prs["superseded"].items())[:10])
        add(f"- 後継PR参照（Supersedes/Replaces）: {links}")
    add(f"- 注意: 分類は ラベル・reviewDecision・check結論・本文の Supersedes から機械判定した近似。"
        "旧 Hermes 分類とは境界が異なる。")
    if unknown_merge:
        add(f"- **注意: mergeStateStatus が UNKNOWN の PR が {unknown_merge} 件あるため、"
            "DIRTY 列の数値は計測不能（過小）です。**")
    add("")

    flow = report["flow"]
    add(f"## 流量（{flow['days']}日）")
    add("")
    add(f"- マージ: {flow['total']} 件（1日平均 {flow['per_day_mean']} 件）")
    add(f"- 作成→マージ: 中央値 {format_hours(flow['median_hours'])}"
        f"（p90 {format_hours(flow['p90_hours'])}）")
    add("")
    add("| 日（UTC） | マージ |")
    add("| --- | ---: |")
    for day, count in flow["per_day"].items():
        add(f"| {day} | {count} |")
    add("")

    ci = report["ci"]
    suffix = "・上限1000件に達したため直近サンプル" if ci.get("capped") else ""
    add(f"## CI（ci.yml、{ci['total']} run{suffix}）")
    add("")
    outcome = ", ".join(f"{key} {value}" for key, value in sorted(ci["conclusions"].items()))
    add(f"- 結論: {outcome or '-'}")
    add(f"- 所要時間: 中央値 {format_seconds(ci['median_seconds'])}"
        f" / p90 {format_seconds(ci['p90_seconds'])}"
        f"（成功のみ中央値 {format_seconds(ci['success_median_seconds'])}）")
    if ci["failure_jobs"]:
        top = ", ".join(f"{name} {count}" for name, count in list(ci["failure_jobs"].items())[:8])
        add(f"- 失敗ジョブ（直近 {ci['failure_samples']} 件の failed run）: {top}")
    else:
        add("- 失敗ジョブ: なし")
    add("")

    issues = report["issues"]
    add(f"## Issue（open {issues['total']} 件）")
    add("")
    add("| 状態 | 件数 |")
    add("| --- | ---: |")
    for kind in ISSUE_KINDS:
        add(f"| {ISSUE_LABELS[kind]} | {issues['counts'][kind]} |")
    add("")
    add(f"- いずれかの open PR から Closes/Fixes/Resolves で参照: {issues['linked_by_open_pr']} 件")
    add("- 注意: 各件は1つに分類（優先順: has_open_pr > external > in_progress > hold > "
        "needs_spec > needs_decision > failed > ready > 未ラベル > その他）。")
    add("")

    cards = report.get("cards")
    if cards:
        add(f"## カード（台帳 {cards['total']} 枚 × #202 コード証拠）")
        add("")
        add("| 台帳 \\ 証拠 | " + " | ".join(CARD_STATUSES) + " |")
        add("| --- | " + " | ".join("---:" for _ in CARD_STATUSES) + " |")
        for ledger in CARD_STATUSES:
            row = cards["crosstab"][ledger]
            add(f"| {ledger} | " + " | ".join(str(row[status]) for status in CARD_STATUSES) + " |")
        add("")
        add(f"- コードが台帳より先行（乖離）: {cards['drift_ahead']} 枚"
            f" / 台帳が先行: {cards['drift_behind']} 枚")
        add(f"- 証拠（#202）: tested {cards['certified']['tested']} / "
            f"implemented {cards['certified']['implemented']} / "
            f"not_started {cards['certified']['not_started']}")
        add(f"- 台帳: tested {cards['ledger']['tested']} / "
            f"implemented {cards['ledger']['implemented']} / "
            f"in_progress {cards['ledger']['in_progress']} / "
            f"not_started {cards['ledger']['not_started']}")
        add("")

    gates = report["gates"]
    add("## AI/評価ゲート（簡易）")
    add("")
    add("| ゲート | 直近結果 | 件数（直近サンプル） | 根拠 |")
    add("| --- | --- | --- | --- |")
    for key, label in (("g0", "G0 gate (real data)"),
                       ("mode_verification", "M8 mode-wide verification")):
        gate = gates.get(key) or {}
        latest = gate.get("latest")
        if latest:
            result = f"{latest['conclusion']}（{format_jst(latest['created_at'])}）"
            counts = f"success {gate['success']} / failure {gate['failure']} / 直近{gate['total']}件"
            link = latest["url"] or "-"
        else:
            result, counts, link = "-", "-", "-"
        add(f"| {label} | {result} | {counts} | {link} |")
    for issue in gates.get("g1_issues") or []:
        labels = ", ".join(issue.get("labels") or []) or "ラベルなし"
        add(f"| G1 Issue #{issue['number']} | {issue['state']} | {labels} | {issue.get('title') or '-'} |")
    add("| G2 / G3 | このレポートでは自動判定しない | - | docs/roadmap-m7-onward.md |")
    add("")
    return "\n".join(lines)


# --- CLI --------------------------------------------------------------------


def resolve_window(args, now=None):
    now = now or datetime.now(timezone.utc)
    until = date.fromisoformat(args.until) if args.until else now.date()
    if args.since:
        since = date.fromisoformat(args.since)
    else:
        since = until - timedelta(days=max(1, args.days) - 1)
    if since > until:
        raise ValueError("since must not be after until")
    return since, until


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--days", type=int, default=7, help="window length ending at --until")
    parser.add_argument("--since", help="first day (UTC, YYYY-MM-DD)")
    parser.add_argument("--until", help="last day (UTC, YYYY-MM-DD), defaults to today")
    parser.add_argument("--input", type=Path, help="offline raw snapshot written by --save-input")
    parser.add_argument("--save-input", type=Path, help="write the raw snapshot JSON")
    parser.add_argument("--failure-samples", type=int, default=10,
                        help="failed CI runs to inspect for job names")
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    args = parser.parse_args(argv)
    try:
        since, until = resolve_window(args)
        if args.input:
            raw = json.loads(args.input.read_text(encoding="utf-8-sig"))
        else:
            raw = collect(since, until, failure_samples=args.failure_samples)
        if args.save_input:
            args.save_input.write_text(json.dumps(raw, ensure_ascii=False, indent=2),
                                       encoding="utf-8")
        report = build_report(raw, since, until)
        print(json.dumps(report, ensure_ascii=False, indent=2) if args.json
              else render_markdown(report))
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError,
            subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
