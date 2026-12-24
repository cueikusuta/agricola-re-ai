#!/usr/bin/env python3
"""Adaptive nextest shard planner and Cargo build-timings summarizer for Rust CI.

Usage:
  python3 scripts/ci_adaptive_shards.py plan-build
  python3 scripts/ci_adaptive_shards.py integration-targets
  python3 scripts/ci_adaptive_shards.py plan
  python3 scripts/ci_adaptive_shards.py timings [path/to/cargo-timing.html]

Design goals:
  - Keep Speculative CI fast by fanning out test execution across 2-4 shards via
    `cargo nextest archive` / `--archive-file` when Actions runner capacity has
    comfortable headroom.
  - Under congestion (queued jobs > 0 or low free slots), fall back to 1 inline
    shard right on the build runner with ZERO archive overhead and ZERO extra
    runner consumption so PR throughput (PRs/hour) never degrades.
  - Always fail-safe to 1 inline shard on any GitHub API or network error.
"""

from __future__ import annotations

import concurrent.futures
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any


DEFAULT_MAX_CONCURRENT_JOBS = 20
DEFAULT_MAX_SHARDS = 4
API_TIMEOUT_SECONDS = 5.0
MAX_RUNS_TO_INSPECT = 25


def choose_build_mode(
    active_in_progress: int,
    queued: int,
    *,
    max_concurrent: int = DEFAULT_MAX_CONCURRENT_JOBS,
    allow_split: bool = True,
) -> tuple[str, str]:
    """Choose between `split` (2 parallel runners: `--lib` vs `--tests --bins`)
    and `single` (1 combined runner) before Rust compilation starts.

    Splitting `--lib` from `--tests --bins` eliminates 4-vCPU contention
    between `agricola_re_ai "lib"` and `agricola_re_ai "lib" (test)` (the sole
    build critical path in `--timings`) at the cost of +1 runner slot. Under
    congestion (`queued > 0` or `free_slots < 5`), degrade to `single`.
    """
    if not allow_split:
        return "single", "allow_split=false -> single"
    if queued > 0:
        return "single", f"queued={queued}>0 (active={active_in_progress}) -> single"

    effective_other_active = max(0, active_in_progress - 1)
    free_slots = max(0, max_concurrent - effective_other_active)
    if free_slots < 5:
        mode = "single"
    else:
        mode = "split"
    reason = (
        f"active={active_in_progress} other={effective_other_active} "
        f"queued={queued} free={free_slots}/{max_concurrent} -> {mode}"
    )
    return mode, reason


def choose_shard_count(
    active_in_progress: int,
    queued: int,
    *,
    max_concurrent: int = DEFAULT_MAX_CONCURRENT_JOBS,
    max_shards: int = DEFAULT_MAX_SHARDS,
) -> tuple[int, str]:
    """Select an adaptive shard count in [1, max_shards] from live runner load.

    Because the build job finishes immediately before shard jobs start, its own
    1 runner slot is subtracted from `active_in_progress` when computing free
    capacity. Thresholds keep >= 4 slots free for fast PR gates (`changes`,
    `rustfmt & clippy`, `CI required`) and avoid burst oversubscription:

      - queued > 0 or free_slots < 6  -> 1 (inline; zero archive overhead)
      - free_slots in [6, 7]          -> 2 (net +1 slot)
      - free_slots in [8, 10]         -> 3 (net +2 slots)
      - free_slots >= 11              -> 4 (net +3 slots, capped by max_shards)
    """
    max_shards = max(1, int(max_shards))
    if max_shards == 1:
        return 1, "max_shards=1 -> inline"
    if queued > 0:
        return 1, f"queued={queued}>0 (active={active_in_progress}) -> inline"

    effective_other_active = max(0, active_in_progress - 1)
    free_slots = max(0, max_concurrent - effective_other_active)

    if free_slots < 6:
        shards = 1
    elif free_slots < 8:
        shards = min(2, max_shards)
    elif free_slots < 11:
        shards = min(3, max_shards)
    else:
        shards = min(4, max_shards)

    mode = "inline" if shards == 1 else f"sharded({shards})"
    reason = (
        f"active={active_in_progress} other={effective_other_active} "
        f"queued={queued} free={free_slots}/{max_concurrent} -> {mode}"
    )
    return shards, reason


def _github_get_json(url: str, token: str) -> dict[str, Any]:
    req = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "agricola-re-ai-ci-adaptive-shards",
        },
    )
    with urllib.request.urlopen(req, timeout=API_TIMEOUT_SECONDS) as resp:
        return json.loads(resp.read().decode("utf-8"))


def query_live_job_counts(repo: str, token: str, api_base: str = "https://api.github.com") -> tuple[int, int]:
    """Count live in_progress and queued GitHub Actions jobs for `repo`.

    Inspects actual job statuses rather than run statuses alone, because
    workflow runs waiting on concurrency groups or manual approvals can sit in
    `status=queued` with zero queued jobs (`jobs=[]`) even when runners are idle.
    """
    in_prog_runs = _github_get_json(
        f"{api_base}/repos/{repo}/actions/runs?status=in_progress&per_page=50",
        token,
    ).get("workflow_runs", [])
    queued_runs = _github_get_json(
        f"{api_base}/repos/{repo}/actions/runs?status=queued&per_page=50",
        token,
    ).get("workflow_runs", [])

    seen: set[int] = set()
    run_ids: list[int] = []
    for run in in_prog_runs + queued_runs:
        rid = int(run["id"])
        if rid not in seen:
            seen.add(rid)
            run_ids.append(rid)
        if len(run_ids) >= MAX_RUNS_TO_INSPECT:
            break
    if not run_ids:
        return 0, 0

    def fetch_jobs(run_id: int) -> tuple[int, int]:
        data = _github_get_json(
            f"{api_base}/repos/{repo}/actions/runs/{run_id}/jobs?per_page=50",
            token,
        )
        ip = 0
        q = 0
        for job in data.get("jobs", []):
            st = job.get("status")
            if st == "in_progress":
                ip += 1
            elif st == "queued":
                q += 1
        return ip, q

    active_jobs = 0
    queued_jobs = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=min(8, len(run_ids))) as pool:
        for ip, q in pool.map(fetch_jobs, run_ids):
            active_jobs += ip
            queued_jobs += q
    return active_jobs, queued_jobs


def _write_github_outputs(outputs: dict[str, str]) -> None:
    out_path = os.environ.get("GITHUB_OUTPUT")
    if out_path:
        with open(out_path, "a", encoding="utf-8") as fh:
            for k, v in outputs.items():
                fh.write(f"{k}={v}\n")
    for k, v in outputs.items():
        print(f"[adaptive-shards] {k}={v}")


def cmd_plan_build() -> int:
    repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    token = os.environ.get("GITHUB_TOKEN", "").strip()
    api_base = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")
    max_concurrent = int(os.environ.get("CI_MAX_CONCURRENT_JOBS", str(DEFAULT_MAX_CONCURRENT_JOBS)))
    allow_split = os.environ.get("CI_ALLOW_SPLIT_BUILD", "true").strip().lower() not in ("0", "false", "no")

    if not allow_split:
        build_mode, reason = "single", "CI_ALLOW_SPLIT_BUILD=false -> single"
    elif not repo or not token:
        build_mode, reason = "single", "missing GITHUB_REPOSITORY/GITHUB_TOKEN -> single"
    else:
        try:
            active, queued = query_live_job_counts(repo, token, api_base=api_base)
            build_mode, reason = choose_build_mode(
                active,
                queued,
                max_concurrent=max_concurrent,
                allow_split=allow_split,
            )
        except (urllib.error.URLError, TimeoutError, KeyError, ValueError, OSError) as exc:
            build_mode = "single"
            reason = f"api_error({type(exc).__name__}: {exc}) -> single"

    _write_github_outputs(
        {
            "build_mode": build_mode,
            "reason": reason,
        }
    )
    return 0


def cmd_plan() -> int:
    max_concurrent = int(os.environ.get("CI_MAX_CONCURRENT_JOBS") or DEFAULT_MAX_CONCURRENT_JOBS)
    max_shards = int(os.environ.get("CI_MAX_SHARDS") or DEFAULT_MAX_SHARDS)
    forced = (os.environ.get("CI_FORCE_SHARDS") or "").strip()

    if forced:
        try:
            shards = max(1, min(max_shards, int(forced)))
            reason = f"CI_FORCE_SHARDS={forced} -> {shards}"
        except ValueError:
            shards = 1
            reason = f"invalid CI_FORCE_SHARDS={forced!r} -> inline"
    else:
        repo = (os.environ.get("GITHUB_REPOSITORY") or "").strip()
        token = (os.environ.get("GITHUB_TOKEN") or "").strip()
        api_base = (os.environ.get("GITHUB_API_URL") or "https://api.github.com").rstrip("/")
        if not repo or not token:
            shards = 1
            reason = "missing GITHUB_REPOSITORY/GITHUB_TOKEN -> inline"
        else:
            try:
                active, queued = query_live_job_counts(repo, token, api_base=api_base)
                shards, reason = choose_shard_count(
                    active,
                    queued,
                    max_concurrent=max_concurrent,
                    max_shards=max_shards,
                )
            except (urllib.error.URLError, TimeoutError, KeyError, ValueError, OSError) as exc:
                shards = 1
                reason = f"api_error({type(exc).__name__}: {exc}) -> inline"

    mode = "sharded" if shards >= 2 else "inline"
    matrix = json.dumps(list(range(1, shards + 1))) if shards >= 2 else "[]"
    _write_github_outputs(
        {
            "shards": str(shards),
            "mode": mode,
            "matrix": matrix,
            "reason": reason,
        }
    )
    return 0


def parse_cargo_timings_html(html: str) -> list[dict[str, Any]]:
    """Extract Cargo's embedded `UNIT_DATA` JSON array from `cargo-timing.html`."""
    match = re.search(r"const\s+UNIT_DATA\s*=\s*(\[.*?\]);", html, re.S)
    if not match:
        return []
    return json.loads(match.group(1))


def summarize_cargo_timings(units: list[dict[str, Any]], top_n: int = 15) -> str:
    """Format a compact build-timing summary grouped by target category."""
    if not units:
        return "[build-timings] no UNIT_DATA found"

    wall_end = max((float(u.get("start", 0.0)) + float(u.get("duration", 0.0)) for u in units), default=0.0)
    total_cpu = sum(float(u.get("duration", 0.0)) for u in units)

    buckets: dict[str, list[float]] = {}
    for u in units:
        name = str(u.get("name", ""))
        target = str(u.get("target", ""))
        dur = float(u.get("duration", 0.0))
        if name != "agricola-re-ai":
            bucket = "external_deps"
        elif "tests_bundle_" in target:
            bucket = "tests_bundle"
        elif "(test)" in target and "lib" in target.lower():
            bucket = "lib_unit_tests"
        elif "lib" in target.lower() or target.strip() == "":
            bucket = "lib"
        elif "bin" in target.lower():
            bucket = "bins"
        elif "build-script" in target.lower():
            bucket = "build_script"
        else:
            bucket = "standalone_tests"
        entry = buckets.setdefault(bucket, [0.0, 0.0])
        entry[0] += 1.0
        entry[1] += dur

    lines = [
        f"[build-timings] units={len(units)} wall={wall_end:.1f}s sum_unit_time={total_cpu:.1f}s",
        "[build-timings] by category:",
    ]
    for bucket, (cnt, dur) in sorted(buckets.items(), key=lambda kv: -kv[1][1]):
        pct = (dur / total_cpu * 100.0) if total_cpu > 0 else 0.0
        lines.append(f"  {bucket:20s} units={int(cnt):3d}  sum={dur:6.1f}s ({pct:5.1f}%)")

    lines.append(f"[build-timings] top {min(top_n, len(units))} slowest units:")
    for idx, u in enumerate(sorted(units, key=lambda x: -float(x.get("duration", 0.0)))[:top_n], 1):
        name = str(u.get("name", ""))
        target = str(u.get("target", "")).strip()
        mode = str(u.get("mode", ""))
        start = float(u.get("start", 0.0))
        dur = float(u.get("duration", 0.0))
        rmeta = u.get("rmeta_time")
        rmeta_s = f" rmeta={float(rmeta):.1f}s" if rmeta is not None else ""
        lines.append(
            f"  {idx:2d}. {dur:6.1f}s [{start:5.1f}..{start + dur:5.1f}s]{rmeta_s}  {name} {target} ({mode})"
        )
    return "\n".join(lines)


def cmd_timings(path_arg: str | None) -> int:
    path = Path(path_arg) if path_arg else Path("target/cargo-timings/cargo-timing.html")
    if not path.is_file():
        print(f"[build-timings] report not found: {path}")
        return 0
    try:
        units = parse_cargo_timings_html(path.read_text(encoding="utf-8", errors="replace"))
        print(summarize_cargo_timings(units))
    except (ValueError, OSError) as exc:
        print(f"[build-timings] failed to parse {path}: {exc}")
    return 0



def integration_test_flags_from_metadata(metadata: dict[str, Any], package_name: str = "agricola-re-ai") -> list[str]:
    """Return `--test <name>` flags for every integration test target in `package_name`.

    Cargo's `--tests` includes `--lib` (which compiles the huge `lib (test)` unit),
    so split-build integration jobs must enumerate explicit `--test <name>` flags
    derived dynamically from `cargo metadata` so newly added `[[test]]` targets
    are never missed.
    """
    names: list[str] = []
    for pkg in metadata.get("packages", []):
        if pkg.get("name") != package_name:
            continue
        for target in pkg.get("targets", []):
            kinds = target.get("kind", [])
            if "test" in kinds:
                name = str(target.get("name", "")).strip()
                if name:
                    names.append(name)
    flags: list[str] = []
    for name in sorted(set(names)):
        flags.extend(["--test", name])
    return flags


def cmd_integration_targets() -> int:
    raw = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        text=True,
        encoding="utf-8",
    )
    flags = integration_test_flags_from_metadata(json.loads(raw))
    if not flags:
        print("error: no [[test]] targets found in cargo metadata", file=sys.stderr)
        return 1
    print(" ".join(flags))
    return 0


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1] not in ("plan-build", "integration-targets", "plan", "timings"):
        print(
            "usage: ci_adaptive_shards.py {plan-build|integration-targets|plan|timings [cargo-timing.html]}",
            file=sys.stderr,
        )
        return 2
    if argv[1] == "plan-build":
        return cmd_plan_build()
    if argv[1] == "integration-targets":
        return cmd_integration_targets()
    if argv[1] == "plan":
        return cmd_plan()
    return cmd_timings(argv[2] if len(argv) > 2 else None)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
