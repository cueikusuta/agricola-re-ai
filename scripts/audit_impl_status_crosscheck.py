#!/usr/bin/env python3
"""Cross-check ``implementation_status`` between the base ledger and card specs.

Issue-scoped audit (2026-12-02).  For all 840 cards this prints, for every card
whose ``data/bga-card-base-ledger.csv`` ``implementation_status`` differs from
``data/bga-card-specs/<ID>.json`` ``review.implementation_status``:

* both recorded values and the spec's ``review.status``;
* where the card is actually defined in the engine (``src/cards/*.rs``,
  ``pub fn verified_*`` production pools only), as ``file:line``;
* a category label (``ledger_only`` / ``spec_only`` / ``other``).

The script decides nothing: it reports.  Scope exclusions are applied only in
the summary (``--scope``) and mirror the assignment text: cards that are
implemented in code while the ledger says ``not_started``, the six cards with
known record conflicts, and specs whose ``review.status`` is ``in_progress``.

Usage::

    python scripts/audit_impl_status_crosscheck.py
    python scripts/audit_impl_status_crosscheck.py --markdown
"""
from __future__ import annotations

import argparse
import csv
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS = ROOT / "data" / "bga-card-specs"
CARDS = ROOT / "src" / "cards"

# Cards named in the assignment as already under another worker's review.
KNOWN_CONFLICTS = {"A005", "C070", "A091", "B090", "B091", "E019"}
CARD_ID = re.compile(r'"(?P<id>[A-E]\d{3})"')
ID_FIELD = re.compile(r'id:\s*"(?P<id>[A-E]\d{3})"')
NAMED_CONSTRUCTOR = re.compile(r'\w+\(\s*"(?P<id>[A-E]\d{3})"')
# `card(`, `scoring(` and friends start the definition; the id follows on the
# next non-comment line, which the line-wise scan below has to look ahead for.
OPEN_CONSTRUCTOR = re.compile(r"^\s*(?:let\s+(?:mut\s+)?\w+\s*=\s*)?\w+\(\s*$")
ONLY_ID = re.compile(r'^\s*"(?P<id>[A-E]\d{3})"\s*,\s*$')


def production_definitions() -> dict[str, list[str]]:
    """Map card id -> ``file:line`` for definitions in ``pub fn verified_*``."""
    found: dict[str, list[str]] = {}
    for path in sorted(CARDS.glob("*.rs")):
        lines = path.read_text(encoding="utf-8").splitlines()
        i = 0
        while i < len(lines):
            if not re.match(r"pub fn verified_\w+", lines[i]):
                i += 1
                continue
            i += 1
            while i < len(lines) and lines[i] != "}":
                line = lines[i]
                stripped = line.strip()
                if not stripped.startswith("//"):
                    named = NAMED_CONSTRUCTOR.search(line)
                    field = ID_FIELD.search(line)
                    if named:
                        found.setdefault(named.group("id"), []).append(f"{path.name}:{i + 1}")
                    elif field:
                        found.setdefault(field.group("id"), []).append(f"{path.name}:{i + 1}")
                    elif OPEN_CONSTRUCTOR.match(line):
                        for offset in range(1, 4):
                            if i + offset >= len(lines):
                                break
                            following = lines[i + offset]
                            if not following.strip() or following.strip().startswith("//"):
                                continue
                            only_id = ONLY_ID.match(following)
                            if only_id:
                                found.setdefault(only_id.group("id"), []).append(
                                    f"{path.name}:{i + offset + 1}"
                                )
                            break
                i += 1
    return found


def load_ledger() -> dict[str, str]:
    with LEDGER.open(encoding="utf-8-sig", newline="") as handle:
        return {row["card_id"]: row["implementation_status"] for row in csv.DictReader(handle)}


def load_specs() -> dict[str, dict]:
    return {
        path.stem: json.loads(path.read_text(encoding="utf-8"))
        for path in sorted(SPECS.glob("*.json"))
    }


def category(ledger: str, spec: str) -> str:
    if ledger == "implemented":
        return "ledger_only"
    if spec == "implemented":
        return "spec_only"
    return "other"


def excluded(card_id: str, ledger: str, spec_review_status: str, in_code: bool) -> str:
    if card_id in KNOWN_CONFLICTS:
        return "Named conflict under another worker"
    if in_code and ledger == "not_started":
        return "Card id present in code and ledger not_started (other worker)"
    if spec_review_status == "in_progress":
        return "spec review.status in_progress"
    return ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--markdown", action="store_true", help="emit a Markdown table")
    args = parser.parse_args(argv)

    ledger = load_ledger()
    specs = load_specs()
    definitions = production_definitions()

    if set(ledger) != set(specs):
        missing_spec = sorted(set(ledger) - set(specs))
        extra_spec = sorted(set(specs) - set(ledger))
        print(f"ledger/spec id sets differ: missing={missing_spec} extra={extra_spec}")
        return 1

    rows = []
    for card_id in sorted(ledger):
        recorded = ledger[card_id]
        review = specs[card_id]["review"]
        spec_status = review.get("implementation_status", "not_started")
        if recorded == spec_status:
            continue
        sites = definitions.get(card_id, [])
        rows.append(
            {
                "id": card_id,
                "ledger": recorded,
                "spec": spec_status,
                "review": review.get("status", ""),
                "code": ", ".join(sites) if sites else "-",
                "in_code": bool(sites),
                "category": category(recorded, spec_status),
                "excluded": excluded(card_id, recorded, review.get("status", ""), bool(sites)),
            }
        )

    in_scope = [row for row in rows if not row["excluded"]]
    summary = {
        "ledger_rows": len(ledger),
        "specs": len(specs),
        "ledger_implemented": sum(1 for value in ledger.values() if value == "implemented"),
        "spec_implemented": sum(
            1
            for spec in specs.values()
            if spec["review"].get("implementation_status") == "implemented"
        ),
        "spec_review_status_in_progress": sum(
            1 for spec in specs.values() if spec["review"].get("status") == "in_progress"
        ),
        "code_defined_cards": len(definitions),
        "code_defined_and_ledger_not_started": sum(
            1 for card_id in definitions if ledger.get(card_id) == "not_started"
        ),
        "mismatches": len(rows),
        "ledger_only": sum(1 for row in rows if row["category"] == "ledger_only"),
        "spec_only": sum(1 for row in rows if row["category"] == "spec_only"),
        "other": sum(1 for row in rows if row["category"] == "other"),
        "mismatches_without_code_definition": sum(1 for row in rows if not row["in_code"]),
        "excluded": sum(1 for row in rows if row["excluded"]),
        "in_scope": len(in_scope),
    }

    if args.markdown:
        print("| card | ledger | spec | review.status | code definition | category | scope |")
        print("|---|---|---|---|---|---|---|")
        for row in rows:
            scope = row["excluded"] and f"excluded: {row['excluded']}" or "in scope"
            print(
                f"| {row['id']} | {row['ledger']} | {row['spec']} | {row['review']} "
                f"| {row['code']} | {row['category']} | {scope} |"
            )
        print()
    for key, value in summary.items():
        print(f"{key}: {value}")
    if in_scope:
        print("in-scope ids: " + " ".join(row["id"] for row in in_scope))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
