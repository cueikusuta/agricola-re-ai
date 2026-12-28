"""Aggregate GitHub Actions CI metrics for a time window.

Collects workflow runs through the Actions Runs API (``gh api``) and prints a
Markdown (or ``--json``) report with:

* per-workflow run counts, success rate, failure/cancel/skip splits, average
  and total runner minutes, cancel rate and bot-origin run counts
* overall event and bot-origin breakdown
* PR critical path: the wall-clock span from the first Actions run created for
  a pull request's final head commit to the completion of the last run on that
  commit

Metric definitions and the measurement procedure live in
``docs/ci-metrics.md``.  The script is read-only: it never writes to GitHub.

Usage::

    python scripts/ci_metrics.py                      # last 24 hours
    python scripts/ci_metrics.py --include-skipped-in-critical-path
    python scripts/ci_metrics.py --hours 48
    python scripts/ci_metrics.py --since 2026-12-27T00:00:00Z --until 2026-12-28T00:00:00Z
    python scripts/ci_metrics.py --json
    python scripts/ci_metrics.py --save-input snapshot.json
    python scripts/ci_metrics.py --input snapshot.json
"""
from __future__ import annotations

import argparse
from collections import defaultdict
import json
import math
from datetime import datetime, timedelta, timezone
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
JST = timezone(timedelta(hours=9))

SCHEMA_VERSION = 1
FAILED_CONCLUSIONS = {"failure", "timed_out", "startup_failure"}
BOT_SUFFIX = "[bot]"
CI_WORKFLOW_PATH = ".github/workflows/ci.yml"


def parse_ts(value: str | None) -> datetime | None:
    if not value:
        return None
    text = value.strip()
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    stamp = datetime.fromisoformat(text)
    if stamp.tzinfo is None:
        stamp = stamp.replace(tzinfo=timezone.utc)
    return stamp.astimezone(timezone.utc)


def iso(stamp: datetime) -> str:
    return stamp.astimezone(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def normalize_run(raw: dict) -> dict:
    """Reduce one Actions runs-API object to the fields the metrics need."""
    pull_requests = []
    for link in raw.get("pull_requests") or []:
        number = link.get("number") if isinstance(link, dict) else None
        if number is not None:
            pull_requests.append(int(number))
    created_at = raw.get("created_at")
    started_at = raw.get("run_started_at") or created_at
    return {
        "id": raw.get("id"),
        "workflow": raw.get("name") or "",
        "path": raw.get("path") or "",
        "workflow_id": raw.get("workflow_id"),
        "event": raw.get("event") or "",
        "status": raw.get("status") or "",
        "conclusion": raw.get("conclusion") or "",
        "run_attempt": raw.get("run_attempt") or 1,
        "created_at": created_at,
        "run_started_at": started_at,
        "updated_at": raw.get("updated_at"),
        "head_branch": raw.get("head_branch") or "",
        "head_sha": raw.get("head_sha") or "",
        "actor": (raw.get("actor") or {}).get("login") or "",
        "triggering_actor": (raw.get("triggering_actor") or {}).get("login") or "",
        "html_url": raw.get("html_url") or "",
        "pr_numbers": sorted(set(pull_requests)),
    }


def is_bot_origin(run: dict) -> bool:
    """True when the run was triggered by a bot account (``*[bot]``)."""
    login = run.get("triggering_actor") or run.get("actor") or ""
    return login.endswith(BOT_SUFFIX)


def is_completed(run: dict) -> bool:
    return run.get("status") == "completed" or bool(run.get("conclusion"))


def run_minutes(run: dict) -> float | None:
    """Run duration in minutes (``updated_at - run_started_at``)."""
    if not is_completed(run):
        return None
    start = parse_ts(run.get("run_started_at"))
    end = parse_ts(run.get("updated_at"))
    if start is None or end is None:
        return None
    return max(0.0, (end - start).total_seconds() / 60.0)


def queue_seconds(run: dict) -> float | None:
    created = parse_ts(run.get("created_at"))
    started = parse_ts(run.get("run_started_at"))
    if created is None or started is None:
        return None
    return max(0.0, (started - created).total_seconds())


def percentile(values: list[float], fraction: float) -> float | None:
    """Nearest-rank percentile (no interpolation)."""
    if not values:
        return None
    ordered = sorted(values)
    rank = max(1, math.ceil(fraction * len(ordered)))
    return ordered[min(rank, len(ordered)) - 1]


def _ratio(numerator: int, denominator: int) -> float | None:
    return numerator / denominator if denominator else None


def workflow_summary(runs: list[dict]) -> list[dict]:
    buckets: dict[str, list[dict]] = defaultdict(list)
    for run in runs:
        buckets[run.get("workflow") or run.get("path") or "(unknown)"].append(run)
    rows: list[dict] = []
    for name, items in buckets.items():
        completed = [run for run in items if is_completed(run)]
        durations = [minutes for run in completed if (minutes := run_minutes(run)) is not None]
        success = sum(1 for run in completed if run.get("conclusion") == "success")
        failure = sum(1 for run in completed if run.get("conclusion") in FAILED_CONCLUSIONS)
        cancelled = sum(1 for run in completed if run.get("conclusion") == "cancelled")
        skipped = sum(1 for run in completed if run.get("conclusion") == "skipped")
        other = len(completed) - success - failure - cancelled - skipped
        bot_runs = sum(1 for run in items if is_bot_origin(run))
        pr_runs = sum(1 for run in items if run.get("pr_numbers"))
        path = next((run.get("path") for run in items if run.get("path")), "")
        total_minutes = sum(durations)
        rows.append(
            {
                "workflow": name,
                "path": path,
                "runs": len(items),
                "completed": len(completed),
                "in_progress": len(items) - len(completed),
                "success": success,
                "failure": failure,
                "cancelled": cancelled,
                "skipped": skipped,
                "other": other,
                "success_rate": _ratio(success, len(completed)),
                "cancel_rate": _ratio(cancelled, len(completed)),
                "avg_minutes": _ratio(total_minutes, len(durations)),
                "total_minutes": total_minutes,
                "bot_runs": bot_runs,
                "bot_share": _ratio(bot_runs, len(items)),
                "pr_runs": pr_runs,
            }
        )
    rows.sort(key=lambda row: (-row["total_minutes"], -row["runs"], row["workflow"]))
    return rows


def event_breakdown(runs: list[dict]) -> list[dict]:
    buckets: dict[str, list[dict]] = defaultdict(list)
    for run in runs:
        buckets[run.get("event") or "(unknown)"].append(run)
    rows = []
    for event, items in buckets.items():
        durations = [minutes for run in items if (minutes := run_minutes(run)) is not None]
        rows.append(
            {
                "event": event,
                "runs": len(items),
                "bot_runs": sum(1 for run in items if is_bot_origin(run)),
                "total_minutes": sum(durations),
            }
        )
    rows.sort(key=lambda row: (-row["runs"], row["event"]))
    return rows


def bot_breakdown(runs: list[dict]) -> list[dict]:
    buckets: dict[str, list[dict]] = defaultdict(list)
    for run in runs:
        if is_bot_origin(run):
            login = run.get("triggering_actor") or run.get("actor") or "(unknown)"
            buckets[login].append(run)
    rows = []
    for login, items in buckets.items():
        durations = [minutes for run in items if (minutes := run_minutes(run)) is not None]
        rows.append(
            {
                "actor": login,
                "runs": len(items),
                "total_minutes": sum(durations),
                "workflows": sorted({run.get("workflow") or "" for run in items}),
            }
        )
    rows.sort(key=lambda row: (-row["runs"], row["actor"]))
    return rows


def pr_critical_path(runs: list[dict], top: int = 10, include_skipped: bool = False) -> dict:
    """Measure the span of Actions runs on each PR's last-observed head.

    Runs are grouped by ``(pr, head sha)``; a head's span is the earliest
    ``created_at`` to the latest ``updated_at`` among its observed runs.  The
    head kept for a PR is the one whose span starts latest (the head first
    observed last inside the window).  ``complete`` only means every observed
    run on that head reached a conclusion; it does not mean the PR's current
    head, a required check, or the CI outcome succeeded.

    Skipped workflow runs are excluded by default: label and comment triggers
    create runs that finish without consuming runners and would otherwise
    extend the wall-clock span of a head.  Pass ``include_skipped=True`` to
    reproduce the previous measurement.
    """
    groups: dict[tuple[int, str], list[dict]] = defaultdict(list)
    for run in runs:
        if not include_skipped and run.get("conclusion") == "skipped":
            continue
        sha = run.get("head_sha") or ""
        for number in run.get("pr_numbers") or []:
            groups[(int(number), sha)].append(run)

    per_head: list[dict] = []
    for (number, sha), items in groups.items():
        starts = [stamp for run in items if (stamp := parse_ts(run.get("created_at")))]
        ends = [stamp for run in items if (stamp := parse_ts(run.get("updated_at")))]
        if not starts or not ends:
            continue
        start, end = min(starts), max(ends)
        ci_runs = [run for run in items if run.get("path") == CI_WORKFLOW_PATH]
        per_head.append(
            {
                "pr": number,
                "head_sha": sha,
                "start": iso(start),
                "end": iso(end),
                "minutes": max(0.0, (end - start).total_seconds() / 60.0),
                "run_count": len(items),
                "bot_runs": sum(1 for run in items if is_bot_origin(run)),
                "complete": all(is_completed(run) for run in items),
                "ci_included": bool(ci_runs),
                "urls": sorted(run.get("html_url") or "" for run in items if run.get("html_url"))[:3],
            }
        )

    latest: dict[int, dict] = {}
    for head in per_head:
        current = latest.get(head["pr"])
        if current is None or head["start"] > current["start"]:
            latest[head["pr"]] = head
    final = sorted(
        (head for head in latest.values() if head["complete"]),
        key=lambda head: (-head["minutes"], head["pr"]),
    )
    values = [head["minutes"] for head in final]
    return {
        "prs": len(latest),
        "complete_prs": len(final),
        "incomplete_prs": len(latest) - len(final),
        "median_minutes": percentile(values, 0.5),
        "p90_minutes": percentile(values, 0.9),
        "max_minutes": max(values) if values else None,
        "total_minutes": sum(values),
        "slowest": final[:top],
        "includes_skipped": include_skipped,
    }


def summarize_runs(
    runs: list[dict],
    since: datetime,
    until: datetime,
    top: int = 10,
    include_skipped_in_critical_path: bool = False,
) -> dict:
    workflows = workflow_summary(runs)
    completed = [run for run in runs if is_completed(run)]
    durations = [minutes for run in completed if (minutes := run_minutes(run)) is not None]
    pr_runs = [run for run in runs if run.get("pr_numbers")]
    bot_runs = [run for run in runs if is_bot_origin(run)]
    return {
        "schema_version": SCHEMA_VERSION,
        "window": {"since": iso(since), "until": iso(until)},
        "totals": {
            "runs": len(runs),
            "completed": len(completed),
            "success": sum(1 for run in completed if run.get("conclusion") == "success"),
            "failure": sum(1 for run in completed if run.get("conclusion") in FAILED_CONCLUSIONS),
            "cancelled": sum(1 for run in completed if run.get("conclusion") == "cancelled"),
            "skipped": sum(1 for run in completed if run.get("conclusion") == "skipped"),
            "total_minutes": sum(durations),
            "avg_minutes": _ratio(sum(durations), len(durations)),
            "bot_runs": len(bot_runs),
            "bot_share": _ratio(len(bot_runs), len(runs)),
            "pr_runs": len(pr_runs),
            "pr_share": _ratio(len(pr_runs), len(runs)),
        },
        "workflows": workflows,
        "events": event_breakdown(runs),
        "bots": bot_breakdown(runs),
        "pr_critical_path": pr_critical_path(
            runs, top=top, include_skipped=include_skipped_in_critical_path
        ),
    }


def filter_window(runs: list[dict], since: datetime, until: datetime) -> list[dict]:
    kept = []
    for run in runs:
        created = parse_ts(run.get("created_at"))
        if created is None or created < since or created > until:
            continue
        kept.append(run)
    return kept


def gh_json(*args: str):
    output = subprocess.check_output(["gh", *args], cwd=ROOT)
    return json.loads(output or b"null")


# The Actions runs listing stops paginating after 1000 results. Windows that
# return this many rows are split in halves until every chunk is complete.
RESULT_CAP = 1000
MAX_SPLIT_DEPTH = 6


def _fetch_chunk(since: datetime, until: datetime) -> list[dict]:
    query = (
        "repos/{owner}/{repo}/actions/runs"
        f"?created={iso(since)}..{iso(until)}&per_page=100"
    )
    pages = gh_json("api", "--paginate", "--slurp", query)
    raw_runs = [run for page in (pages or []) for run in (page or {}).get("workflow_runs", [])]
    return [normalize_run(run) for run in raw_runs]


def _fetch_window(since: datetime, until: datetime, depth: int = 0) -> list[dict]:
    items = _fetch_chunk(since, until)
    if len(items) < RESULT_CAP:
        return items
    if depth >= MAX_SPLIT_DEPTH:
        raise RuntimeError(
            f"{iso(since)}..{iso(until)} returned {RESULT_CAP}+ runs even after "
            f"{MAX_SPLIT_DEPTH} halvings; refusing to produce an incomplete report"
        )
    mid = since + (until - since) / 2
    merged: dict[int, dict] = {}
    for run in _fetch_window(since, mid, depth + 1) + _fetch_window(mid, until, depth + 1):
        merged[run.get("id")] = run
    return list(merged.values())


def fetch_runs(since: datetime, until: datetime, chunk_hours: float = 6.0) -> list[dict]:
    """Fetch runs for the window in chunks so the 1000-result cap is not hit."""
    step = timedelta(hours=chunk_hours)
    merged: dict[int, dict] = {}
    cursor = since
    while cursor < until:
        end = min(cursor + step, until)
        for run in _fetch_window(cursor, end):
            merged[run.get("id")] = run
        cursor = end
    return list(merged.values())


def _pct(value: float | None) -> str:
    return "—" if value is None else f"{value * 100:.0f}%"


def _num(value: float | None, digits: int = 1) -> str:
    return "—" if value is None else f"{value:.{digits}f}"


def render_markdown(report: dict, top: int = 10) -> str:
    totals = report["totals"]
    window = report["window"]
    lines: list[str] = []
    lines.append("# CI メトリクス")
    lines.append("")
    lines.append(f"- 収集時刻: {report.get('collected_at', '—')}")
    lines.append(f"- 対象期間 (run created_at, UTC): {window['since']} 〜 {window['until']}")
    lines.append(
        f"- 全 run: {totals['runs']}（完了 {totals['completed']} / 成功 {totals['success']} / "
        f"失敗 {totals['failure']} / キャンセル {totals['cancelled']} / スキップ {totals['skipped']}）"
    )
    lines.append(
        f"- 合計時間: {_num(totals['total_minutes'])} 分 / 平均: {_num(totals['avg_minutes'])} 分"
    )
    lines.append(
        f"- bot 起点 run: {totals['bot_runs']}（{_pct(totals['bot_share'])}） / "
        f"PR 紐付き run: {totals['pr_runs']}（{_pct(totals['pr_share'])}）"
    )
    lines.append("")

    lines.append("## workflow 別")
    lines.append("")
    lines.append(
        "| workflow | run | 完了 | 成功率 | キャンセル率 | 平均分 | 合計分 | 失敗 | "
        "スキップ | bot起点 | bot率 | PR起点 |"
    )
    lines.append("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for row in report["workflows"]:
        lines.append(
            f"| {row['workflow']} | {row['runs']} | {row['completed']} | "
            f"{_pct(row['success_rate'])} | {_pct(row['cancel_rate'])} | "
            f"{_num(row['avg_minutes'])} | {_num(row['total_minutes'])} | {row['failure']} | "
            f"{row['skipped']} | {row['bot_runs']} | {_pct(row['bot_share'])} | {row['pr_runs']} |"
        )
    lines.append("")

    lines.append("## event 別")
    lines.append("")
    lines.append("| event | run | bot起点 | 合計分 |")
    lines.append("| --- | ---: | ---: | ---: |")
    for row in report["events"]:
        lines.append(
            f"| {row['event']} | {row['runs']} | {row['bot_runs']} | {_num(row['total_minutes'])} |"
        )
    lines.append("")

    if report["bots"]:
        lines.append("## bot 起点の内訳")
        lines.append("")
        lines.append("| actor | run | 合計分 | workflow |")
        lines.append("| --- | ---: | ---: | --- |")
        for row in report["bots"]:
            names = ", ".join(row["workflows"][:5])
            if len(row["workflows"]) > 5:
                names += f" ほか{len(row['workflows']) - 5}件"
            lines.append(
                f"| {row['actor']} | {row['runs']} | {_num(row['total_minutes'])} | {names} |"
            )
        lines.append("")

    path = report["pr_critical_path"]
    lines.append("## PR critical path（最後に観測した head の run 群）")
    lines.append("")
    lines.append(
        "PR ごとに、観測した run の中で最も遅く最初の run が作成された head を選び、"
        "その head の全 run の最初の作成から最後の完了までの経過を示す。"
        "PR の現在の head、必要チェックの合格、マージ可否は示さない。"
    )
    lines.append("")
    if not path.get("includes_skipped", False):
        lines.append(
            "`skipped` run は critical path から除外している"
            "（含める版は `--include-skipped-in-critical-path`）。"
        )
        lines.append("")
    lines.append(
        f"- PR 数: {path['prs']}（完了 {path['complete_prs']} / 実行中 {path['incomplete_prs']}）"
    )
    lines.append(
        f"- 中央値: {_num(path['median_minutes'])} 分 / p90: {_num(path['p90_minutes'])} 分 / "
        f"最大: {_num(path['max_minutes'])} 分 / 合計: {_num(path['total_minutes'])} 分"
    )
    lines.append("")
    if path["slowest"]:
        lines.append(f"最も遅い {len(path['slowest'])} 件:")
        lines.append("")
        lines.append("| PR | head | 分 | run数 | bot起点 | ci.yml含む | 開始 (UTC) |")
        lines.append("| ---: | --- | ---: | ---: | ---: | --- | --- |")
        for head in path["slowest"][:top]:
            lines.append(
                f"| #{head['pr']} | {head['head_sha'][:8]} | {_num(head['minutes'])} | "
                f"{head['run_count']} | {head['bot_runs']} | "
                f"{'yes' if head['ci_included'] else 'no'} | {head['start']} |"
            )
        lines.append("")
    return "\n".join(lines) + "\n"


def resolve_window(args: argparse.Namespace) -> tuple[datetime, datetime]:
    if args.since or args.until:
        if not args.since:
            raise SystemExit("--until には --since も指定してください。")
        since = parse_ts(args.since)
        until = parse_ts(args.until) if args.until else datetime.now(timezone.utc)
        return since, until
    until = datetime.now(timezone.utc)
    return until - timedelta(hours=args.hours), until


def load_snapshot(path: Path) -> tuple[list[dict], dict | None]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if isinstance(data, list):
        return data, None
    return data.get("runs") or [], data


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=float, default=24.0, help="look back this many hours (default 24)")
    parser.add_argument("--since", help="window start (ISO-8601 UTC)")
    parser.add_argument("--until", help="window end (ISO-8601 UTC, default now)")
    parser.add_argument("--top", type=int, default=10, help="slowest PR heads to list (default 10)")
    parser.add_argument("--min-runs", type=int, default=1, help="omit workflows with fewer runs")
    parser.add_argument(
        "--chunk-hours",
        type=float,
        default=6.0,
        help="Actions API window size per fetch; the listing stops at 1000 results (default 6)",
    )
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    parser.add_argument("--out", help="write the Markdown report to this file")
    parser.add_argument("--save-input", help="save the normalized runs snapshot to this JSON file")
    parser.add_argument("--input", help="read a saved snapshot instead of calling the Actions API")
    parser.add_argument(
        "--include-skipped-in-critical-path",
        action="store_true",
        help="include skipped workflow runs in the PR critical path span (default: exclude)",
    )
    args = parser.parse_args(argv)

    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    since, until = resolve_window(args)
    if args.input:
        runs, snapshot = load_snapshot(Path(args.input))
        if snapshot:
            snapshot_window = snapshot.get("window")
            if snapshot_window and not (args.since or args.until):
                since = parse_ts(snapshot_window["since"])
                until = parse_ts(snapshot_window["until"])
    else:
        runs = fetch_runs(since, until, chunk_hours=args.chunk_hours)
    runs = filter_window(runs, since, until)

    if args.save_input:
        payload = {
            "schema_version": SCHEMA_VERSION,
            "collected_at": iso(datetime.now(timezone.utc)),
            "window": {"since": iso(since), "until": iso(until)},
            "runs": runs,
        }
        Path(args.save_input).write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")

    report = summarize_runs(
        runs,
        since,
        until,
        top=args.top,
        include_skipped_in_critical_path=args.include_skipped_in_critical_path,
    )
    report["collected_at"] = iso(datetime.now(timezone.utc))
    if args.min_runs > 1:
        report["workflows"] = [row for row in report["workflows"] if row["runs"] >= args.min_runs]

    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        markdown = render_markdown(report, top=args.top)
        if args.out:
            Path(args.out).write_text(markdown, encoding="utf-8")
        else:
            print(markdown, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
