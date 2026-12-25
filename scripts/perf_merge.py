#!/usr/bin/env python3
"""Merge the timing report (plain build) and the allocation report
(instrumented build) into one baseline JSON.

Timing numbers come from the uninstrumented build; allocation counters are
valid only in the `perf-count-alloc` build (review P1). This script keeps the
two apart on purpose: `*_allocations` / `*_allocated_bytes` fields are taken
from the allocation report and everything else from the timing report, and
each scenario is matched by name. A scenario present in one file but missing
in the other is an error: silent defaults would fake a measurement that was
never taken.

The allocation report MUST be run with `--alloc-only` and `--features
perf-count-alloc`. It produces only `scenarios` with allocation fields
(clone, observation, sample_game, sample_game_with_template, indexed_card_set_build)
and omits `fixed_sim_searches` and `ten_second_searches` (empty arrays).
The timing report is the plain build
without `--alloc-only` and contains all timing measurements.
"""
import json
import math
import sys

ALLOC_FIELDS = tuple(
    f"{operation}_{metric}"
    for operation in (
        "clone",
        "observation",
        "sample_game",
        "sample_game_with_template",
        "indexed_card_set_build",
    )
    for metric in ("allocations", "allocated_bytes")
)

REQUIRED_SCENARIO_FIELDS = [
    "players",
    "round",
    "phase",
    "additional_action_space_enabled",
    "uses_cards",
    "card_definitions",
]

REQUIRED_TOP_LEVEL_FIELDS = [
    "harness_version",
    "engine_version",
    "rules_version",
    "log_version",
    "seed",
    "quick_mode",
]


def compare_fields(left, right, fields, context):
    for key in fields:
        a, b = left.get(key), right.get(key)
        if a is None or b is None or a == "" or b == "":
            raise ValueError(f"{context}: missing {key}")
        if type(a) is not type(b) or a != b:
            raise ValueError(f"{context}: {key} mismatch: timing={a} alloc={b}")


def index_scenarios(report, instrumented):
    role = "allocation" if instrumented else "timing"
    for flag in ("alloc_only", "alloc_instrumented"):
        if report.get(flag) is not instrumented:
            raise ValueError(f"{role} report requires {flag}={instrumented}")
    rows = report.get("scenarios")
    if not isinstance(rows, list) or not rows:
        raise ValueError(f"{role} report requires scenarios")
    result = {}
    for row in rows:
        name = row.get("name")
        if not isinstance(name, str) or not name.strip() or name in result:
            raise ValueError(f"{role} report has missing or duplicate scenario name: {name}")
        result[name] = row
    return result


def merge_reports(timing, alloc):
    """Validate both builds before writing anything. Preserve timing order."""
    compare_fields(timing, alloc, REQUIRED_TOP_LEVEL_FIELDS, "report")
    plain = index_scenarios(timing, False)
    counted = index_scenarios(alloc, True)
    if plain.keys() != counted.keys():
        raise ValueError(f"scenario name set mismatch: {sorted(plain.keys() ^ counted.keys())}")

    scenarios = []
    for name, row in plain.items():
        other = counted[name]
        compare_fields(row, other, REQUIRED_SCENARIO_FIELDS, name)
        compare_fields(row["position_identity"], other["position_identity"], ("state_hash",), name)
        state_hash = row["position_identity"]["state_hash"]
        if not isinstance(state_hash, str) or not state_hash.strip():
            raise ValueError(f"{name}: invalid state_hash")
        merged = row.copy()
        for field in ALLOC_FIELDS:
            value = other.get(field)
            if type(value) not in (float, int) or not math.isfinite(value) or value < 0:
                raise ValueError(f"{name}: invalid or missing {field}")
            merged[field] = value
        scenarios.append(merged)
    return {
        **timing,
        "scenarios": scenarios,
        "alloc_report_environment": alloc["environment"],
        "alloc_instrumented_fields_from": {
            "timing_build": "plain (System allocator)",
            "allocation_build": "perf-count-alloc (counting allocator) with --alloc-only",
        },
    }


def main() -> int:
    if len(sys.argv) != 4:
        print(f"usage: {sys.argv[0]} timing.json alloc.json merged.json", file=sys.stderr)
        return 2

    try:
        with open(sys.argv[1], encoding="utf-8") as f:
            timing = json.load(f)
        with open(sys.argv[2], encoding="utf-8") as f:
            alloc = json.load(f)
        merged = merge_reports(timing, alloc)
    except (ValueError, KeyError, AttributeError, TypeError, OverflowError) as error:
        print(f"identity verification failed: {error}", file=sys.stderr)
        return 1

    with open(sys.argv[3], "w") as f:
        json.dump(merged, f, indent=2)
        f.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
