#!/usr/bin/env python3
"""Report cards whose Rust evidence is ahead of the recorded implementation_status.

``check_bga_card_status_consistency.py`` blocks over-claims (a record stronger
than the code). The opposite direction — a card already certified ``tested`` or
``implemented`` by the shared ``SourceIndex`` evidence while the ledger still
says ``not_started`` — is silently accepted, which is how the ledger drifted
100+ rows behind the code without failing CI.

This script reports that direction only, using the same evidence rule, so CI
can raise a non-blocking warning and the number can be tracked over time.

Usage::

    python3 scripts/card_status_drift.py                 # human summary
    python3 scripts/card_status_drift.py --json          # machine report
    python3 scripts/card_status_drift.py --annotate      # GitHub warning annotation
    python3 scripts/card_status_drift.py --summary FILE  # append Markdown to FILE
    python3 scripts/card_status_drift.py --check         # exit 1 when drift exists
"""
from __future__ import annotations

import argparse
from collections import Counter
import json
from pathlib import Path
import sys

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import check_bga_card_status_consistency as checker  # noqa: E402

RANK = checker.RANK
STATUSES = checker.STATUSES
SAMPLE_LIMIT = 10


def drift_report(
    ledger_rows: list[dict],
    specs: dict[str, dict],
    index: checker.SourceIndex,
) -> dict:
    """Cards whose certified code evidence outranks the ledger record."""
    transitions: Counter[str] = Counter()
    cards: list[dict] = []
    for row in ledger_rows:
        card_id = row.get("card_id", "")
        spec = specs.get(card_id)
        recorded = row.get("implementation_status", "")
        if spec is None or recorded not in RANK:
            continue
        certified = checker.evidence(spec, index)["certified"]
        if RANK[certified] > RANK[recorded]:
            transitions[f"{recorded}->{certified}"] += 1
            cards.append(
                {
                    "card_id": card_id,
                    "ledger": recorded,
                    "spec": (spec.get("review") or {}).get("implementation_status", ""),
                    "certified": certified,
                }
            )
    return {
        "total": len(ledger_rows),
        "drifted": len(cards),
        "transitions": dict(sorted(transitions.items())),
        "cards": cards,
    }


def summary_lines(report: dict) -> list[str]:
    lines = [
        f"台帳-コード証拠の乖離（コードが台帳より先行）: {report['drifted']} / {report['total']} 枚",
    ]
    for transition, count in report["transitions"].items():
        lines.append(f"- {transition}: {count}")
    sample = ", ".join(
        f"{card['card_id']}({card['ledger']}→{card['certified']})"
        for card in report["cards"][:SAMPLE_LIMIT]
    )
    if sample:
        rest = report["drifted"] - min(len(report["cards"]), SAMPLE_LIMIT)
        lines.append(f"例: {sample}" + (f" ほか{rest}枚" if rest > 0 else ""))
    return lines


def markdown_lines(report: dict) -> list[str]:
    lines = [
        "### 台帳-コード証拠の乖離（非ブロッキング）",
        "",
        f"コード証拠が台帳より先行: **{report['drifted']} / {report['total']} 枚**",
        "",
    ]
    if report["transitions"]:
        lines.append("| 遷移 | 枚数 |")
        lines.append("|---|---:|")
        for transition, count in report["transitions"].items():
            lines.append(f"| {transition} | {count} |")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Report ledger rows that lag behind the Rust code evidence."
    )
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    parser.add_argument("--annotate", action="store_true", help="print a GitHub warning annotation")
    parser.add_argument("--summary", metavar="FILE", help="append Markdown to FILE")
    parser.add_argument("--check", action="store_true", help="exit 1 when any drift exists")
    args = parser.parse_args(argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")

    try:
        report = drift_report(
            checker.load_ledger(),
            checker.load_specs(),
            checker.SourceIndex(),
        )
    except (OSError, KeyError, ValueError, ImportError) as error:
        print(f"card status drift check failed: {error}", file=sys.stderr)
        return 1

    lines = summary_lines(report)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print("\n".join(lines))
    if args.annotate:
        first = lines[0]
        detail = " / ".join(f"{key}={value}" for key, value in report["transitions"].items())
        print(f"::warning title=台帳-コード証拠の乖離::{first}{' (' + detail + ')' if detail else ''}")
    if args.summary:
        with open(args.summary, "a", encoding="utf-8") as handle:
            handle.write("\n".join(markdown_lines(report)) + "\n")
    return int(args.check and report["drifted"] > 0)


if __name__ == "__main__":
    sys.exit(main())
