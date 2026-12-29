#!/usr/bin/env python3
"""Mirror each spec's ``review.status`` into the base ledger's ``review_status``.

The per-card specification JSON (``data/bga-card-specs/<ID>.json``) is the
current record of the BGA reference review: batch work updates
``review.status`` together with ``review.unresolved_fields`` and ``review.notes``.
The ledger's ``review_status`` column predates those per-card updates and was
left at ``inventory_only`` for most rows (2026-12-29 audit).  From 2026-12-29
the spec is authoritative and the ledger column is a derived mirror; this
script performs that copy mechanically and only rewrites rows that differ.

Usage::

    python3 scripts/sync_card_review_status.py            # rewrite ledger rows
    python3 scripts/sync_card_review_status.py --check    # exit 1 on drift
    python3 scripts/sync_card_review_status.py --report   # counts only
"""
from __future__ import annotations

import argparse
import csv
import json
from collections import Counter
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS = ROOT / "data" / "bga-card-specs"


def load_spec_statuses() -> dict[str, str]:
    statuses: dict[str, str] = {}
    for path in sorted(SPECS.glob("*.json")):
        spec = json.loads(path.read_text(encoding="utf-8"))
        statuses[spec["card_id"]] = spec["review"]["status"]
    return statuses


def read_ledger() -> tuple[list[str], list[dict[str, str]], str]:
    text = LEDGER.read_bytes().decode("utf-8-sig")
    reader = csv.DictReader(text.splitlines())
    fieldnames = list(reader.fieldnames or [])
    rows = list(reader)
    return fieldnames, rows, "\n"


def render_ledger(fieldnames: list[str], rows: list[dict[str, str]], newline: str) -> str:
    lines = []

    def quote(value: str) -> str:
        if any(ch in value for ch in (",", '"', "\n", "\r")):
            return '"' + value.replace('"', '""') + '"'
        return value

    lines.append(",".join(fieldnames))
    for row in rows:
        lines.append(",".join(quote(row.get(name, "")) for name in fieldnames))
    return newline.join(lines) + newline


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--report", action="store_true")
    args = parser.parse_args(argv[1:])

    statuses = load_spec_statuses()
    fieldnames, rows, newline = read_ledger()
    changed: Counter[tuple[str, str]] = Counter()
    unknown_specs: list[str] = []
    for row in rows:
        card_id = row["card_id"]
        wanted = statuses.get(card_id)
        if wanted is None:
            unknown_specs.append(card_id)
            continue
        current = row.get("review_status", "")
        if current != wanted:
            changed[(current, wanted)] += 1
            row["review_status"] = wanted
    report = {
        "ledger_rows": len(rows),
        "changed": sum(changed.values()),
        "transitions": [
            {"from": before, "to": after, "count": count}
            for (before, after), count in sorted(changed.items())
        ],
        "spec_after": dict(sorted(Counter(statuses.values()).items())),
        "ledger_after": dict(sorted(Counter(row["review_status"] for row in rows).items())),
        "missing_specs": unknown_specs,
    }
    if args.report or args.check:
        print(json.dumps(report, ensure_ascii=False, indent=2))
        if args.check:
            return int(bool(changed))
        return 0
    if changed:
        LEDGER.write_bytes(render_ledger(fieldnames, rows, newline).encode("utf-8"))
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
