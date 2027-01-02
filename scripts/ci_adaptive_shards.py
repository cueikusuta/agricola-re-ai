#!/usr/bin/env python3
"""Adaptive nextest shard planner and Cargo build-timings summarizer for Rust CI.

Usage:
  python3 scripts/ci_adaptive_shards.py plan-build
  python3 scripts/ci_adaptive_shards.py integration-targets [--shard 1/2] [--with-tested-bins]
  python3 scripts/ci_adaptive_shards.py plan
  python3 scripts/ci_adaptive_shards.py timings [path/to/cargo-timing.html]

Design goals:
  - Split `--lib` (fast-compile `ci-test-unit` profile) from the integration
    tests so PR CI finishes in ~240s instead of ~430-500s.
  - Fan out further to `split3` (2 balanced integration shards plus 2 hashed
    `--lib` shards) only when no jobs are queued and there is comfortable
    runner headroom.
  - `single` is never chosen for load reasons: it compiles `lib (test)`
    at opt-level 1 (~293s) and took 477-658s end to end, so it is used only
    when `CI_ALLOW_SPLIT_BUILD=false`.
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
SPLIT3_MIN_FREE_SLOTS = 12
API_TIMEOUT_SECONDS = 5.0
MAX_RUNS_TO_INSPECT = 25


def choose_build_mode(
    active_in_progress: int,
    queued: int,
    *,
    max_concurrent: int = DEFAULT_MAX_CONCURRENT_JOBS,
    allow_split: bool = True,
    allow_split3: bool = True,
) -> tuple[str, str]:
    """Choose adaptive test topology before Rust compilation starts.

    Measured on GitHub Actions (2026-12-25, rust-ci runs 51856234476,
    51856047014, 51855809491, 51857602011, 51857568161):

      - `single` compiles `lib (test)` at opt-level 1 (~293s) and took
        432-508s end to end.
      - `split` (2 runners: `--lib` on `ci-test-unit` + 1 integration runner)
        took ~240s and uses *less* total runner time than `single`.
      - `split3` (4 runners: 2 `--lib` shards + 2 integration shards) took
        ~208s but costs two extra runner slots.

    Live runner load never selects `single`. On 2026-12-31, 15 of 24 recent
    PR runs fell back to `single` because `free_slots < 2` (active=20,
    free=1/20) and took 477-658s, while `split` runs in the same period took
    226-348s even with queueing. A `single` job still queues when the pool is
    full, then holds one slot for ~10 minutes:

      - `single` (1 test runner): only when `allow_split=False`.
      - `split3` (5 test runners: the shared `--lib` build archive, 2
        `--lib` shards, and 2 balanced integration shards): `queued == 0`,
        `allow_split3`, and `free_slots >= SPLIT3_MIN_FREE_SLOTS` (12).
      - `split` (2 test runners): everything else, including congestion.

    On 2027-01-01, 79 Rust PR runs (2026-12-31T22:59Z-2027-01-01T04:40Z)
    showed that `split3` now buys much less than its extra runner time:
    with `queued == 0`, `split` critical path was 338s (wall 306s, test
    runner minutes 8.3) while `split3` was 279.5s (wall 276s, 12.1 min).
    The +3.8 runner minutes (+46%) come almost entirely from the second
    integration shard (+3.2 min: both shards compile the lib), and after
    the shared unit archive build-once change the extra unit shard adds
    only +0.6 min. Require 12 free slots so the 5 split3 test jobs are
    only used when the pool is quiet (7 slots still spare).
    """
    if not allow_split:
        return "single", "allow_split=false -> single"

    effective_other_active = max(0, active_in_progress - 1)
    free_slots = max(0, max_concurrent - effective_other_active)
    if queued == 0 and allow_split3 and free_slots >= SPLIT3_MIN_FREE_SLOTS:
        mode = "split3"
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
    def fetch_runs(status: str) -> list[int]:
        data = _github_get_json(
            f"{api_base}/repos/{repo}/actions/runs?status={status}&per_page=50",
            token,
        )
        runs = data.get("workflow_runs") if isinstance(data, dict) else None
        if not isinstance(runs, list):
            raise ValueError(f"invalid workflow_runs for {status}")
        ids = []
        for run in runs:
            rid = run.get("id") if isinstance(run, dict) else None
            if type(rid) is not int or rid <= 0:
                raise ValueError(f"invalid workflow run ID for {status}")
            ids.append(rid)
        return ids

    seen: set[int] = set()
    run_ids: list[int] = []
    for rid in fetch_runs("in_progress") + fetch_runs("queued"):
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
        # Keep the request budget fixed. A partial page can hide busy runners.
        jobs = data["jobs"]
        total = data["total_count"]
        if len(jobs) != total:
            raise ValueError(f"run {run_id}: received {len(jobs)} of {total} jobs")
        ip = 0
        q = 0
        for job in jobs:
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


def _positive_limit(name: str, default: int) -> int:
    raw = os.environ.get(name, "").strip()
    if not raw:
        return default
    try:
        value = int(raw)
    except ValueError:
        value = 0
    if value < 1:
        print(f"warning: {name} must be a positive integer, using 1", file=sys.stderr)
        return 1
    return value


def split3_suite_matrix(unit_shard_total: int, integration_shard_total: int) -> list[dict[str, Any]]:
    """Matrix entries for the single `split3` test job (unit and integration shards)."""
    entries: list[dict[str, Any]] = []
    for shard in range(1, unit_shard_total + 1):
        entries.append({"suite": "unit", "shard": shard, "total": unit_shard_total})
    for shard in range(1, integration_shard_total + 1):
        entries.append({"suite": "integration", "shard": shard, "total": integration_shard_total})
    return entries


def cmd_plan_build() -> int:
    repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    token = os.environ.get("GITHUB_TOKEN", "").strip()
    api_base = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")
    max_concurrent = _positive_limit("CI_MAX_CONCURRENT_JOBS", DEFAULT_MAX_CONCURRENT_JOBS)
    allow_split = os.environ.get("CI_ALLOW_SPLIT_BUILD", "true").strip().lower() not in ("0", "false", "no")
    allow_split3 = os.environ.get("CI_ALLOW_SPLIT3_BUILD", "true").strip().lower() not in ("0", "false", "no")

    if not allow_split:
        build_mode, reason = "single", "CI_ALLOW_SPLIT_BUILD=false -> single"
    elif not repo or not token:
        build_mode, reason = "split", "missing GITHUB_REPOSITORY/GITHUB_TOKEN -> split"
    else:
        try:
            active, queued = query_live_job_counts(repo, token, api_base=api_base)
            build_mode, reason = choose_build_mode(
                active,
                queued,
                max_concurrent=max_concurrent,
                allow_split=allow_split,
                allow_split3=allow_split3,
            )
        except (urllib.error.URLError, TimeoutError, KeyError, ValueError, OSError) as exc:
            build_mode = "split"
            reason = f"api_error({type(exc).__name__}: {exc}) -> split"

    shard_total = 2 if build_mode == "split3" else 1
    unit_shard_total = 2 if build_mode == "split3" else 1
    integration_shards = json.dumps(list(range(1, shard_total + 1)))
    unit_shards = json.dumps(list(range(1, unit_shard_total + 1)))
    # `split3` hands both suites to one matrix job so a failing shard cancels
    # the other suite's shards through `fail-fast`; every other mode keeps the
    # separate jobs and gets an empty matrix.
    suite_matrix = json.dumps(split3_suite_matrix(unit_shard_total, shard_total)) if build_mode == "split3" else "[]"
    _write_github_outputs(
        {
            "build_mode": build_mode,
            "integration_shards": integration_shards,
            "integration_shard_total": str(shard_total),
            "unit_shards": unit_shards,
            "unit_shard_total": str(unit_shard_total),
            "suite_matrix": suite_matrix,
            "reason": reason,
        }
    )
    return 0


def cmd_plan() -> int:
    max_concurrent = _positive_limit("CI_MAX_CONCURRENT_JOBS", DEFAULT_MAX_CONCURRENT_JOBS)
    max_shards = _positive_limit("CI_MAX_SHARDS", DEFAULT_MAX_SHARDS)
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



# Pinned 2-shard assignment balancing measured test CPU and bundle compile
# cost. Re-measured on 2026-12-26 (rust-ci runs 51883046151 / 51883060087):
# per-test durations summed to ~104s on shard 1 vs ~153s on shard 2 (bundle 1/3
# are larger than bundle 0/2), so shard 2 finished ~120-200s vs ~110-135s.
# Pairing bundle 0+3 and bundle 1+2 balances both test CPU (~128s vs ~128s)
# and bundle compile (~69s vs ~67s); slowest standalone tests are split across
# shards (m1_final_acceptance/integration_acceptance on 1, eval_harness_smoke/
# card_scenarios on 2).
#
# Re-measured on 2027-01-01 across 6 split3 runs (53118121162 .. 53125521861):
# the split is already balanced in compile work - bundle compile 42-62s on
# shard 1 (bundles 0+3) vs 31-51s on shard 2 (bundles 1+2), plus 38-46s vs
# 33-50s of standalone/bin targets. The 31-52s shard-to-shard spread seen in
# those runs came from the ci-test lib + dependency rebuild (79-126s each)
# being repeated on both shards, not from this assignment; reassigning bundle
# pairs cannot close it. Leave this map as is unless per-target timings change
# the bundle/standalone sums measurably.
_SHARD2_PINNED_SHARD: dict[str, int] = {
    "m1_final_acceptance": 1,
    "tests_bundle_0": 1,
    "tests_bundle_3": 1,
    "integration_acceptance": 1,
    "card_scenarios": 2,
    "eval_harness_smoke": 2,
    "tests_bundle_1": 2,
    "tests_bundle_2": 2,
}


def _bin_target_has_unit_tests(src_path: str) -> bool:
    if not src_path:
        return False
    p = Path(src_path)
    if not p.is_file():
        return False
    try:
        text = p.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return True
    return bool(re.search(r"#\[(?:test|cfg\(\s*test\s*\))\]", text))


def integration_test_flags_from_metadata(
    metadata: dict[str, Any],
    package_name: str = "agricola-re-ai",
    *,
    shard_index: int = 1,
    shard_total: int = 1,
    include_tested_bins: bool = False,
) -> list[str]:
    """Return `--test <name>` (and optionally `--bin <name>` for bins with
    `#[test]`) flags for `package_name`, optionally partitioned into
    `shard_index/shard_total` (1-based).

    Cargo's `--tests` includes `--lib` (which compiles the huge `lib (test)` unit),
    so split-build integration jobs must enumerate explicit `--test <name>` flags
    derived dynamically from `cargo metadata` so newly added `[[test]]` targets
    are never missed. When `shard_total > 1`, every target is assigned to
    exactly one shard (disjoint union == full set).
    """
    if shard_total < 1 or shard_index < 1 or shard_index > shard_total:
        raise ValueError(f"invalid shard {shard_index}/{shard_total}")

    test_names: list[str] = []
    bin_targets: list[tuple[str, str]] = []
    for pkg in metadata.get("packages", []):
        if pkg.get("name") != package_name:
            continue
        for target in pkg.get("targets", []):
            kinds = target.get("kind", [])
            name = str(target.get("name", "")).strip()
            if not name:
                continue
            if "test" in kinds:
                test_names.append(name)
            elif include_tested_bins and "bin" in kinds:
                bin_targets.append((name, str(target.get("src_path", ""))))

    sorted_tests = sorted(set(test_names))
    tested_bins = sorted(
        {
            name
            for name, src_path in bin_targets
            if _bin_target_has_unit_tests(src_path)
        }
    )

    if shard_total == 1:
        selected_tests = sorted_tests
        selected_bins = tested_bins
    else:
        selected_tests = []
        unpinned_idx = 0
        for name in sorted_tests:
            if shard_total == 2 and name in _SHARD2_PINNED_SHARD:
                assigned = _SHARD2_PINNED_SHARD[name]
            else:
                assigned = (unpinned_idx % shard_total) + 1
                unpinned_idx += 1
            if assigned == shard_index:
                selected_tests.append(name)
        selected_bins = [
            name
            for idx, name in enumerate(tested_bins)
            if (idx % shard_total) + 1 == shard_index
        ]

    flags: list[str] = []
    for name in selected_tests:
        flags.extend(["--test", name])
    for name in selected_bins:
        flags.extend(["--bin", name])
    return flags


def _parse_shard_arg(raw: str) -> tuple[int, int]:
    parts = raw.strip().split("/")
    if len(parts) != 2:
        raise ValueError(f"invalid --shard value {raw!r}; expected K/N")
    idx, total = int(parts[0]), int(parts[1])
    if total < 1 or idx < 1 or idx > total:
        raise ValueError(f"invalid --shard range {raw!r}")
    return idx, total


def cmd_integration_targets(extra_args: list[str]) -> int:
    shard_index, shard_total = 1, 1
    include_tested_bins = False
    i = 0
    while i < len(extra_args):
        arg = extra_args[i]
        if arg == "--shard":
            if i + 1 >= len(extra_args):
                print("error: --shard requires K/N", file=sys.stderr)
                return 2
            try:
                shard_index, shard_total = _parse_shard_arg(extra_args[i + 1])
            except ValueError as exc:
                print(f"error: {exc}", file=sys.stderr)
                return 2
            i += 2
        elif arg == "--with-tested-bins":
            include_tested_bins = True
            i += 1
        else:
            print(f"error: unknown argument {arg!r}", file=sys.stderr)
            return 2
    raw = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        text=True,
        encoding="utf-8",
    )
    flags = integration_test_flags_from_metadata(
        json.loads(raw),
        shard_index=shard_index,
        shard_total=shard_total,
        include_tested_bins=include_tested_bins,
    )
    if not flags:
        print("error: no [[test]] targets found in cargo metadata", file=sys.stderr)
        return 1
    print(" ".join(flags))
    return 0


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1] not in ("plan-build", "integration-targets", "plan", "timings"):
        print(
            "usage: ci_adaptive_shards.py {plan-build|integration-targets [--shard K/N] [--with-tested-bins]|plan|timings [cargo-timing.html]}",
            file=sys.stderr,
        )
        return 2
    if argv[1] == "plan-build":
        return cmd_plan_build()
    if argv[1] == "integration-targets":
        return cmd_integration_targets(argv[2:])
    if argv[1] == "plan":
        return cmd_plan()
    return cmd_timings(argv[2] if len(argv) > 2 else None)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
