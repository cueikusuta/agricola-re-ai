#!/usr/bin/env python3
"""Extract one card's ledger row, BGA spec summary, and field diffs.

Avoids reading the entire ~400 KB `data/bga-card-base-ledger.csv` when checking
or implementing specific cards.

Usage:
    python3 scripts/card_spec_diff.py A001
    python3 scripts/card_spec_diff.py A001 A004 A020
    python3 scripts/card_spec_diff.py A001 --only-diffs
    python3 scripts/card_spec_diff.py A001 --json
    python3 scripts/card_spec_diff.py A001 --check
"""

from __future__ import annotations

import argparse
import csv
import json
import sys
from collections import Counter
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
DEFAULT_SPECS_DIR = ROOT / "data" / "bga-card-specs"

STRICT_STRING_FIELDS: tuple[tuple[str, str, tuple[str, ...]], ...] = (
    ("kind", "kind", ("identity", "kind")),
    ("name_ja", "name_ja", ("identity", "name_ja")),
    ("name_en", "name_en", ("identity", "name_en")),
    ("action", "action", ("play", "action")),
    ("bga_listed", "bga_listed", ("bga", "listed")),
    ("bga_playable", "bga_playable", ("bga", "playable")),
    ("ban", "ban", ("bga", "ban_status")),
    ("base_2016", "base_2016", ("bga", "base_2016")),
    ("eligible_2", "eligible_2", ("bga", "eligibility", "2")),
    ("eligible_3", "eligible_3", ("bga", "eligibility", "3")),
    ("eligible_4", "eligible_4", ("bga", "eligibility", "4")),
    ("review_status", "review_status", ("review", "status")),
    ("implementation_status", "implementation_status", ("review", "implementation_status")),
)


def _get_nested(data: dict[str, Any], path: tuple[str, ...]) -> Any:
    cur: Any = data
    for key in path:
        if not isinstance(cur, dict) or key not in cur:
            return None
        cur = cur[key]
    return cur


def _normalize_ledger_cost(raw: str | None) -> tuple[str, dict[str, int] | None]:
    text = (raw or "").strip()
    if not text or text.lower() == "none":
        return "fixed", {}
    if text.lower() == "unknown":
        return "unknown", None
    counts: Counter[str] = Counter()
    for part in text.split(";"):
        token = part.strip()
        if not token:
            continue
        if ":" not in token:
            return "raw", None
        good, amount_s = token.split(":", 1)
        try:
            amount = int(amount_s.strip())
        except ValueError:
            return "raw", None
        counts[good.strip()] += amount
    return "fixed", dict(sorted(counts.items()))


def _normalize_spec_cost(raw: Any) -> tuple[str, dict[str, int] | None]:
    if raw is None:
        return "unknown", None
    if isinstance(raw, list):
        counts: Counter[str] = Counter()
        for item in raw:
            if not isinstance(item, dict) or "good" not in item or "amount" not in item:
                return "raw", None
            try:
                counts[str(item["good"]).strip()] += int(item["amount"])
            except (TypeError, ValueError):
                return "raw", None
        return "fixed", dict(sorted(counts.items()))
    return "raw", None


def _parse_ledger_points(raw: str | None) -> int | str | None:
    text = (raw or "").strip()
    if text == "" or text.lower() == "unknown":
        return None
    try:
        return int(text)
    except ValueError:
        return text


def load_ledger_rows(ledger_path: Path, wanted_ids: set[str]) -> dict[str, dict[str, str]]:
    found: dict[str, dict[str, str]] = {}
    with ledger_path.open(encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        for row in reader:
            cid = (row.get("card_id") or "").strip().upper()
            if cid in wanted_ids:
                found[cid] = row
                if len(found) == len(wanted_ids):
                    break
    return found


def compare_card(
    card_id: str,
    ledger_row: dict[str, str] | None,
    spec_data: dict[str, Any] | None,
) -> dict[str, Any]:
    diffs: list[dict[str, Any]] = []
    missing: list[str] = []
    if ledger_row is None:
        missing.append("ledger")
    if spec_data is None:
        missing.append("spec")

    result: dict[str, Any] = {
        "card_id": card_id,
        "missing": missing,
        "diffs": diffs,
    }

    if ledger_row is not None:
        result["ledger"] = {
            "kind": ledger_row.get("kind"),
            "name_ja": ledger_row.get("name_ja"),
            "name_en": ledger_row.get("name_en"),
            "action": ledger_row.get("action"),
            "cost": ledger_row.get("cost"),
            "cost_alternative": ledger_row.get("cost_alternative"),
            "prerequisite": ledger_row.get("prerequisite"),
            "printed_points": ledger_row.get("printed_points"),
            "review_status": ledger_row.get("review_status"),
            "implementation_status": ledger_row.get("implementation_status"),
            "eligible": {
                "2": ledger_row.get("eligible_2"),
                "3": ledger_row.get("eligible_3"),
                "4": ledger_row.get("eligible_4"),
            },
            "card_text": ledger_row.get("card_text"),
        }

    if spec_data is not None:
        play = spec_data.get("play") or {}
        review = spec_data.get("review") or {}
        post_play = spec_data.get("post_play") or {}
        result["spec"] = {
            "identity": spec_data.get("identity"),
            "play": {
                "action": play.get("action"),
                "cost": play.get("cost"),
                "cost_expr": play.get("cost_expr"),
                "alternative_cost_notes": play.get("alternative_cost_notes"),
                "prerequisites": play.get("prerequisites"),
                "printed_points": play.get("printed_points"),
            },
            "post_play": post_play.get("destination"),
            "review": {
                "status": review.get("status"),
                "implementation_status": review.get("implementation_status"),
                "unresolved_fields": review.get("unresolved_fields") or [],
                "notes": review.get("notes"),
            },
        }

    if ledger_row is None or spec_data is None:
        return result

    for field, ledger_key, spec_path in STRICT_STRING_FIELDS:
        lv = (ledger_row.get(ledger_key) or "").strip()
        sv_raw = _get_nested(spec_data, spec_path)
        sv = "" if sv_raw is None else str(sv_raw).strip()
        if lv != sv:
            diffs.append({"field": field, "ledger": lv, "spec": sv})

    l_pts = _parse_ledger_points(ledger_row.get("printed_points"))
    s_pts = _get_nested(spec_data, ("play", "printed_points"))
    if l_pts != s_pts:
        diffs.append({"field": "printed_points", "ledger": l_pts, "spec": s_pts})

    l_cost_raw = (ledger_row.get("cost") or "").strip()
    s_cost_raw = _get_nested(spec_data, ("play", "cost"))
    l_kind, l_norm = _normalize_ledger_cost(l_cost_raw)
    s_kind, s_norm = _normalize_spec_cost(s_cost_raw)
    if (l_kind, l_norm) != (s_kind, s_norm):
        diffs.append(
            {
                "field": "cost",
                "ledger": l_cost_raw if l_kind == "raw" else (l_norm if l_kind == "fixed" else l_kind),
                "spec": s_cost_raw if s_kind == "raw" else (s_norm if s_kind == "fixed" else s_kind),
            }
        )

    l_prereq_raw = (ledger_row.get("prerequisite") or "").strip()
    l_has_prereq = l_prereq_raw != "" and l_prereq_raw.lower() != "none"
    s_prereq_raw = _get_nested(spec_data, ("play", "prerequisites"))
    s_has_prereq = bool(s_prereq_raw)
    if l_has_prereq != s_has_prereq:
        diffs.append(
            {
                "field": "prerequisite_presence",
                "ledger": l_prereq_raw or "none",
                "spec": s_prereq_raw,
            }
        )

    return result


def _format_card_text(entry: dict[str, Any], *, only_diffs: bool) -> str:
    cid = entry["card_id"]
    missing = entry["missing"]
    diffs = entry["diffs"]
    lines: list[str] = []

    if missing:
        lines.append(f"=== {cid} [MISSING: {', '.join(missing)}] ===")
        if "ledger" in entry:
            l = entry["ledger"]
            lines.append(f"ledger: {l.get('name_ja')} / {l.get('name_en')} ({l.get('kind')})")
            lines.append(f"card_text: {l.get('card_text') or ''}")
        if "spec" in entry:
            ident = entry["spec"].get("identity") or {}
            lines.append(f"spec: {ident.get('name_ja')} / {ident.get('name_en')} ({ident.get('kind')})")
        return "\n".join(lines)

    status = "OK" if not diffs else f"DIFF({len(diffs)})"
    l = entry["ledger"]
    s = entry["spec"]
    lines.append(f"=== {cid}: {l.get('name_ja')} / {l.get('name_en')} [{status}] ===")

    if not only_diffs:
        play = s["play"]
        rev = s["review"]
        lines.append(
            f"kind={l.get('kind')} action={l.get('action')} pts={l.get('printed_points')} "
            f"eligible=2:{l['eligible']['2']}/3:{l['eligible']['3']}/4:{l['eligible']['4']}"
        )
        lines.append(
            f"status: ledger(review={l.get('review_status')}, impl={l.get('implementation_status')}) "
            f"spec(review={rev.get('status')}, impl={rev.get('implementation_status')})"
        )
        lines.append(
            f"cost: ledger={l.get('cost')} alt={l.get('cost_alternative')} | "
            f"spec={json.dumps(play.get('cost'), ensure_ascii=False)}"
        )
        if play.get("cost_expr") is not None:
            lines.append(f"spec.cost_expr: {json.dumps(play.get('cost_expr'), ensure_ascii=False)}")
        if play.get("alternative_cost_notes"):
            lines.append(f"spec.alternative_cost_notes: {play.get('alternative_cost_notes')}")
        lines.append(
            f"prereq: ledger={l.get('prerequisite')} | "
            f"spec={json.dumps(play.get('prerequisites'), ensure_ascii=False)}"
        )
        lines.append(f"post_play: {s.get('post_play')}")
        if rev.get("unresolved_fields"):
            lines.append(f"unresolved_fields: {json.dumps(rev['unresolved_fields'], ensure_ascii=False)}")
        if rev.get("notes"):
            lines.append(f"spec.review.notes: {rev['notes']}")
        lines.append(f"card_text: {l.get('card_text') or ''}")
    else:
        rev = s["review"]
        if rev.get("unresolved_fields"):
            lines.append(f"unresolved_fields: {json.dumps(rev['unresolved_fields'], ensure_ascii=False)}")
        if l.get("card_text"):
            lines.append(f"card_text: {l['card_text']}")

    if diffs:
        lines.append("diffs:")
        for d in diffs:
            lines.append(
                f"  - {d['field']}: ledger={json.dumps(d['ledger'], ensure_ascii=False)} "
                f"vs spec={json.dumps(d['spec'], ensure_ascii=False)}"
            )
    elif only_diffs:
        lines.append("diffs: none")

    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("card_ids", nargs="+", help="Card ID(s), e.g. A001 A004")
    parser.add_argument("--ledger", type=Path, default=DEFAULT_LEDGER)
    parser.add_argument("--specs-dir", type=Path, default=DEFAULT_SPECS_DIR)
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    parser.add_argument("--only-diffs", action="store_true", help="Show only diffs, unresolved items, and card text")
    parser.add_argument("--check", action="store_true", help="Exit 1 if any diff or missing side is found")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    normalized_ids: list[str] = []
    seen: set[str] = set()
    for raw_id in args.card_ids:
        cid = raw_id.strip().upper()
        if cid and cid not in seen:
            seen.add(cid)
            normalized_ids.append(cid)

    if not normalized_ids:
        print("Error: at least one non-empty card ID is required.", file=sys.stderr)
        return 2

    if not args.ledger.is_file():
        print(f"Error: ledger CSV not found: {args.ledger}", file=sys.stderr)
        return 2

    ledger_rows = load_ledger_rows(args.ledger, set(normalized_ids))
    entries: list[dict[str, Any]] = []
    not_found_both: list[str] = []
    has_issue = False

    for cid in normalized_ids:
        ledger_row = ledger_rows.get(cid)
        spec_path = args.specs_dir / f"{cid}.json"
        spec_data: dict[str, Any] | None = None
        if spec_path.is_file():
            spec_data = json.loads(spec_path.read_text(encoding="utf-8"))
        if ledger_row is None and spec_data is None:
            not_found_both.append(cid)
            continue
        entry = compare_card(cid, ledger_row, spec_data)
        entries.append(entry)
        if entry["missing"] or entry["diffs"]:
            has_issue = True

    if not_found_both:
        print(
            f"Error: card ID(s) not found in ledger or specs: {', '.join(not_found_both)}",
            file=sys.stderr,
        )
        return 2

    if args.json:
        print(json.dumps(entries, ensure_ascii=False, indent=2))
    else:
        print("\n\n".join(_format_card_text(e, only_diffs=args.only_diffs) for e in entries))

    if args.check and has_issue:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
