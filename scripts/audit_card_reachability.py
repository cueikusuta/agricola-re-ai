#!/usr/bin/env python3
"""Classify every card id by how far it actually got (C4, Issue #2116).

The existing gate (``scripts/check_bga_card_status_consistency.py``) counts any
``"A123"`` literal in production Rust as “defined”, which is why at the time of the initial survey it reported 537
while the ledger records 292 implemented/tested cards and the source only holds
360 ``CardDefinition`` literals.  This module answers a narrower question per
card id:

``defined``
    an ``id:`` line exists in a registered collector's source file, or in
    a per-card definition reached through the build.rs collector.
``orphan_definition``
    an ``id:`` line exists, but only outside the registry sources (for example
    a test helper such as ``post_play_destination.rs``).
``reference_only``
    the id appears as a string but never as a ``CardDefinition``.

``integration_tested`` is reported separately: at least one ``tests/`` file
mentions the id *and* drives the production surface (``Game::apply``,
``Game::start_round`` or ``Action``).  Unit tests that call ``dispatch_*``
directly do not satisfy it, which is the A157 lesson.

``conflicts`` lists ids with more than one definition location (or one file
defining the same id twice).  ``--check`` fails on conflicts that are not in
``data/card-reachability-known-conflicts.json`` so new duplication is stopped
while the five known ones (#2111, B001) are cleaned up separately.

The classification is static and deliberately conservative: helper constructors
that take the id as an argument (``occupation("A001", ...)``) are counted as
``reference_only`` unless the id also appears in an explicit definition.
Separate functions or files are distinct definition sites; conditional
player-count variants in the same function are grouped as one site.
Compare with the exact runtime ids from the M10 pool report using
``--runtime-report path/to/card-pool-report.json``. A discrepancy is a finding
for review, not an error from ``--check``.
"""
from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from scripts.analyze_card_unlocks import (  # noqa: E402
    find_out_of_line_cfg_test_paths,
    strip_cfg_test_and_comments,
)
from scripts.per_card_audit_sources import (  # noqa: E402
    CARD_ID_EXPRESSION,
    PER_CARD_DEFINITION,
    card_id_constants,
    is_per_card_source,
    registered_per_card_routes,
    rustfmt_public_function_body,
)

CARD_ID = re.compile(r'"([A-E]\d{3})"')
DEFINITION = re.compile(rf"(?:^\s+|\{{\s*)id:\s*{CARD_ID_EXPRESSION}(?=\s*[,}}])", re.M)
FUNCTION = re.compile(r"\bfn (\w+)")
COLLECTOR_CALL = re.compile(r"crate::cards::(verified_\w+)\s*\(")
COLLECTOR_DEF = re.compile(r"\bfn (verified_\w+)\s*\(")
TOP_LEVEL_FN = re.compile(r"^(?:pub )?fn (\w+)\s*\(", re.M)
FN_CALL = re.compile(r"\b([a-z_]\w+)\s*\(")

KNOWN_CONFLICTS = ROOT / "data" / "card-reachability-known-conflicts.json"
LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
PRODUCTION_DRIVERS = ("Game::apply", "start_round", "Action {")


def _production(files: dict[str, str]) -> dict[str, str]:
    test_only = find_out_of_line_cfg_test_paths(files)
    return {
        name: "" if name in test_only else strip_cfg_test_and_comments(text)
        for name, text in files.items()
    }


def _rust_function_body(source: str, name: str) -> str | None:
    """Body of one top-level (pub or private) rustfmt-formatted Rust function."""
    function = re.search(
        rf"^(?:pub )?fn {re.escape(name)}\([^\n]*\)[^\n{{]*\{{(.*?)^\}}",
        source,
        re.MULTILINE | re.DOTALL,
    )
    return function[1] if function else None


def _delegated_builder_bodies(registry: str, builder: str) -> list[str]:
    """Bodies of same-file functions the registry builder delegates to.

    The OnceLock-memoized ``build_default_registry`` checks the cache and
    delegates the collector calls to a private uncached helper; follow that
    indirection so the registered source set stays the same.
    """
    top_level = set(TOP_LEVEL_FN.findall(registry))
    names = {name for name in FN_CALL.findall(builder) if name in top_level}
    names.discard("build_default_registry")
    bodies = []
    for name in sorted(names):
        body = _rust_function_body(registry, name)
        if body is not None:
            bodies.append(body)
    return bodies


def registry_collectors(production: dict[str, str]) -> dict[str, str]:
    """Map each collector called by the registry to the file that defines it."""
    registry = production.get("src/registry.rs")
    if registry is None:
        raise ValueError("src/registry.rs not found")
    builder = rustfmt_public_function_body(registry, "build_default_registry")
    if builder is None:
        raise ValueError("build_default_registry not found in src/registry.rs")
    called = sorted(set(COLLECTOR_CALL.findall(builder)))
    if not called:
        called = sorted(
            {
                name
                for body in _delegated_builder_bodies(registry, builder)
                for name in COLLECTOR_CALL.findall(body)
            }
        )
    if not called:
        raise ValueError("build_default_registry calls no verified_* collector")
    located: dict[str, str] = {}
    for name in called:
        for path, text in production.items():
            if path.startswith("src/") and COLLECTOR_DEF.search(text):
                if re.search(rf"\bfn {re.escape(name)}\s*\(", text):
                    located[name] = path
                    break
    missing = [name for name in called if name not in located]
    if missing:
        raise ValueError(f"collector definitions not found: {missing}")
    return located


def scan(sources: dict[str, str], tests: dict[str, str], ledger: dict[str, str]) -> dict:
    """Classify card ids. ``sources`` are already comment/test stripped."""
    collectors = registry_collectors(sources)
    registry_files = set(collectors.values())
    per_card_routes = registered_per_card_routes(sources, collectors)

    def is_registered(path: str, owner: str, card_id: str) -> bool:
        return path in registry_files or (
            is_per_card_source(path)
            and owner == PER_CARD_DEFINITION
            and any(route.covers(card_id) for route in per_card_routes)
        )

    definition_sites: dict[str, list[tuple[str, str]]] = {}
    for path, text in sources.items():
        constants = card_id_constants(text)
        functions = [(match.start(), match.group(1)) for match in FUNCTION.finditer(text)]
        for match in DEFINITION.finditer(text):
            card_id = match["literal"] or constants.get(match["constant"])
            if card_id is None:
                continue
            owner = ""
            for start, name in functions:
                if start > match.start():
                    break
                owner = name
            definition_sites.setdefault(card_id, []).append((path, owner))
    defined = {
        cid for cid, sites in definition_sites.items()
        if any(is_registered(path, owner, cid) for path, owner in sites)
    }
    orphan = set(definition_sites) - defined
    all_ids = set()
    for text in sources.values():
        all_ids.update(CARD_ID.findall(text))
    all_ids.update(definition_sites)
    all_ids.update(ledger)
    reference_only = all_ids - defined - orphan

    tested = {
        cid
        for cid in all_ids
        if any(cid in text and any(driver in text for driver in PRODUCTION_DRIVERS) for text in tests.values())
    }

    conflicts = {}
    for cid, sites in sorted(definition_sites.items()):
        unique = sorted(set(sites))
        if len(unique) > 1:
            conflicts[cid] = {
                "files": sorted({path for path, _ in unique}),
                "sites": [f"{path}::{name}" for path, name in unique],
                "definitions": len(sites),
            }

    ids = {}
    for cid in sorted(all_ids):
        state = "defined" if cid in defined else "orphan_definition" if cid in orphan else "reference_only"
        ids[cid] = {
            "state": state,
            "integration_tested": cid in tested,
            "defined_in": sorted({
                path for path, owner in definition_sites.get(cid, [])
                if is_registered(path, owner, cid)
            }),
            "orphan_in": sorted({
                path for path, owner in definition_sites.get(cid, [])
                if not is_registered(path, owner, cid)
            }),
        }

    status_counts: dict[str, int] = {}
    for cid in defined:
        status = ledger.get(cid, "missing")
        status_counts[status] = status_counts.get(status, 0) + 1

    return {
        "schema_version": 1,
        "counts": {
            "total_ids": len(ids),
            "defined": len(defined),
            "orphan_definition": len(orphan),
            "reference_only": len(reference_only),
            "integration_tested": len(tested),
        },
        "ledger_of_defined": dict(sorted(status_counts.items())),
        "registry_collectors": collectors,
        "conflicts": conflicts,
        "ids": ids,
    }


def unknown_conflicts(report: dict, known: set[str]) -> dict:
    return {cid: value for cid, value in report["conflicts"].items() if cid not in known}


def compare_runtime(report: dict, runtime_report: object) -> dict:
    """Explain the difference between static definitions and the M10 registry."""
    ids = runtime_report.get("defined_card_ids") if isinstance(runtime_report, dict) else None
    if (
        not isinstance(ids, list)
        or any(not isinstance(cid, str) or not cid for cid in ids)
        or len(ids) != len(set(ids))
    ):
        raise ValueError("defined_card_ids must be a list of distinct non-empty strings")
    runtime = set(ids)
    static = {cid for cid, info in report["ids"].items() if info["state"] == "defined"}
    return {
        "shared": len(runtime & static),
        "static_only": sorted(static - runtime),
        "runtime_only": sorted(runtime - static),
    }


def load_known(path: Path = KNOWN_CONFLICTS) -> set[str]:
    if not path.exists():
        return set()
    data = json.loads(path.read_text(encoding="utf-8"))
    return {entry["id"] for entry in data.get("known", [])}


def load_ledger(path: Path = LEDGER) -> dict[str, str]:
    with path.open(newline="", encoding="utf-8-sig") as handle:
        return {row["card_id"].strip(): row["implementation_status"].strip() for row in csv.DictReader(handle)}


def collect_tree(root: Path) -> tuple[dict[str, str], dict[str, str]]:
    sources = {
        path.relative_to(root).as_posix(): path.read_text(encoding="utf-8")
        for path in (root / "src").rglob("*.rs")
    }
    tests_dir = root / "tests"
    tests = {
        path.relative_to(root).as_posix(): path.read_text(encoding="utf-8")
        for path in tests_dir.rglob("*.rs")
    } if tests_dir.is_dir() else {}
    return sources, tests


def render_markdown(report: dict) -> str:
    counts = report["counts"]
    lines = [
        "# カード実装到達性レポート",
        "",
        "`scripts/audit_card_reachability.py` が生成。状態の定義はスクリプト冒頭を参照。",
        "",
        "| 状態 | 枚数 |",
        "|---|---:|",
        f"| `defined`（registry 由来の定義） | {counts['defined']} |",
        f"| `orphan_definition`（registry 外の定義） | {counts['orphan_definition']} |",
        f"| `reference_only`（参照のみ） | {counts['reference_only']} |",
        f"| 合計 | {counts['total_ids']} |",
        f"| うち `integration_tested` | {counts['integration_tested']} |",
        "",
        "## defined の台帳状態",
        "",
        "| implementation_status | 枚数 |",
        "|---|---:|",
    ]
    for status, count in report["ledger_of_defined"].items():
        lines.append(f"| `{status}` | {count} |")
    lines += ["", "## 二重定義", "", "| ID | 定義箇所 | 定義数 |", "|---|---|---:|"]
    for cid, value in report["conflicts"].items():
        lines.append(f"| {cid} | {', '.join(value['files'])} | {value['definitions']} |")
    if "runtime_comparison" in report:
        comparison = report["runtime_comparison"]
        lines += [
            "",
            "## M10 実行時レジストリとの比較",
            "",
            f"- 静的・実行時の両方: {comparison['shared']} 枚",
            f"- 静的のみ: {', '.join(comparison['static_only']) or 'なし'}",
            f"- 実行時のみ: {', '.join(comparison['runtime_only']) or 'なし'}",
        ]
    lines.append("")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--json", action="store_true", help="print the full report as JSON")
    parser.add_argument("--markdown", type=Path, help="write the summary table here")
    parser.add_argument("--write", type=Path, help="write the full JSON report here")
    parser.add_argument("--runtime-report", type=Path, help="compare against an M10 card-pool-report.json")
    parser.add_argument("--check", action="store_true", help="fail on unknown duplicate definitions")
    args = parser.parse_args(argv)

    sources, tests = collect_tree(args.root)
    report = scan(_production(sources), tests, load_ledger(args.root / "data" / "bga-card-base-ledger.csv"))

    if args.runtime_report:
        try:
            runtime_payload = json.loads(args.runtime_report.read_text(encoding="utf-8"))
            report["runtime_comparison"] = compare_runtime(report, runtime_payload)
        except (OSError, ValueError) as exc:
            parser.error(f"invalid M10 report {args.runtime_report}: {exc}")

    if args.write:
        args.write.parent.mkdir(parents=True, exist_ok=True)
        args.write.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if args.markdown:
        args.markdown.parent.mkdir(parents=True, exist_ok=True)
        args.markdown.write_text(render_markdown(report), encoding="utf-8")
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        counts = report["counts"]
        print(
            "ids={total_ids} defined={defined} orphan={orphan_definition} "
            "reference_only={reference_only} integration_tested={integration_tested} "
            "conflicts={conflicts}".format(conflicts=len(report["conflicts"]), **counts)
        )

        if "runtime_comparison" in report:
            comparison = report["runtime_comparison"]
            print(
                f"M10 runtime shared={comparison['shared']} "
                f"static_only={','.join(comparison['static_only']) or '-'} "
                f"runtime_only={','.join(comparison['runtime_only']) or '-'}"
            )

    if args.check:
        known = load_known(args.root / "data" / "card-reachability-known-conflicts.json")
        unexpected = unknown_conflicts(report, known)
        if unexpected:
            print("unexpected duplicate definitions:", ", ".join(sorted(unexpected)), file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
