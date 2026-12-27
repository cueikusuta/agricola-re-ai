#!/usr/bin/env python3
"""Audit the single per-variant table for `CardEffect` (issue #2117, C1).

Before #2117 the trigger phase (`card_events::effect_phase`) and the public tag
(`CardEffect::public_tag`) were two ~280-arm matches over the same enum.  They
now both read `card_effect_meta::meta`, and this script keeps that table honest:

* every `CardEffect` variant declared in `src/cards/mod.rs` has exactly one arm
  in `src/card_effect_meta.rs` (no missing variant, no duplicate arm);
* no arm is for a variant that does not exist (renames cannot leave dead rows);
* the tag is the snake_case form of the variant name (except for documented UI keys);
* the phase is a `TriggerPhase` variant;
* the table matches the frozen `data/card-effect-meta.json`, so changing a row
  is an explicit, reviewable diff instead of a silent behaviour change.

Usage:
    python3 scripts/audit_card_effect_meta.py            # check, exit 1 on drift
    python3 scripts/audit_card_effect_meta.py --update   # rewrite the frozen JSON
    python3 scripts/audit_card_effect_meta.py --json     # print the report
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
ENUM_FILE = "src/cards/mod.rs"
TABLE_FILE = "src/card_effect_meta.rs"
FROZEN_JSON = "data/card-effect-meta.json"

# Variants whose phase depends on their payload; they are classified by
# `passive_trigger` / `plow_trigger` and therefore carry no constant phase row.
PAYLOAD_DEPENDENT = {"Passive", "PlowField"}

# Pre-existing tags that do not follow the snake_case(variant) convention.
# Kept as-is because tags are serialized UI keys; exceptions are explicit so a
# new deviation cannot slip in unnoticed.
TAG_EXCEPTIONS = {
    "AfterSowGain": "before_sow_gain",  # A065 resolves before sowing.
    "HarvestFieldGainPointsIfFarmyardFull": "harvest_field_points_if_farmyard_full",
    "WorkPhaseEndOfferSow": "work_phase_end_offer",  # E026 retains its original tag.
}


def snake_case(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


def _strip_comments(source: str) -> str:
    out: list[str] = []
    i, n, in_string = 0, len(source), False
    while i < n:
        c = source[i]
        if in_string:
            out.append(c)
            if c == "\\" and i + 1 < n:
                out.append(source[i + 1])
                i += 2
                continue
            if c == '"':
                in_string = False
            i += 1
            continue
        if c == '"':
            in_string = True
            out.append(c)
            i += 1
            continue
        if source.startswith("//", i):
            j = source.find("\n", i)
            if j < 0:
                break
            i = j
            continue
        if source.startswith("/*", i):
            j = source.find("*/", i + 2)
            i = (j + 2) if j >= 0 else n
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _brace_block(source: str, start: int) -> str:
    """Body of the first `{...}` at or after `start`."""
    i = source.index("{", start)
    depth = 0
    in_string = False
    j = i
    while j < len(source):
        c = source[j]
        if in_string:
            if c == "\\":
                j += 2
                continue
            if c == '"':
                in_string = False
            j += 1
            continue
        if c == '"':
            in_string = True
        elif c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return source[i + 1 : j]
        j += 1
    raise ValueError("unbalanced braces")


def _split_arms(body: str) -> list[str]:
    arms: list[str] = []
    buf: list[str] = []
    depth = 0
    i = 0
    in_string = False
    seen_arrow = False
    while i < len(body):
        c = body[i]
        if in_string:
            buf.append(c)
            if c == "\\" and i + 1 < len(body):
                buf.append(body[i + 1])
                i += 2
                continue
            if c == '"':
                in_string = False
            i += 1
            continue
        if c == '"':
            in_string = True
            buf.append(c)
            i += 1
            continue
        if c in "({[":
            depth += 1
        elif c in ")}]":
            depth -= 1
            buf.append(c)
            i += 1
            if depth == 0 and seen_arrow:
                j = i
                while j < len(body) and body[j] in " \n\t\r":
                    j += 1
                if j < len(body) and body[j] == ",":
                    i = j + 1
                arms.append("".join(buf))
                buf, seen_arrow = [], False
            continue
        if body.startswith("=>", i) and depth == 0 and not seen_arrow:
            seen_arrow = True
            buf.append("=>")
            i += 2
            continue
        if c == "," and depth == 0 and seen_arrow:
            arms.append("".join(buf))
            buf, seen_arrow = [], False
            i += 1
            continue
        buf.append(c)
        i += 1
    rest = "".join(buf).strip()
    if rest:
        arms.append(rest)
    return arms


def card_effect_variants(root: Path) -> list[str]:
    source = _strip_comments((root / ENUM_FILE).read_text(encoding="utf-8"))
    start = source.index("pub enum CardEffect")
    body = _brace_block(source, start)
    variants = re.findall(r"^    ([A-Z]\w*)(?:\(|\s*\{|,)", body, re.MULTILINE)
    return variants


def trigger_phases(root: Path) -> list[str]:
    source = _strip_comments((root / TABLE_FILE).read_text(encoding="utf-8"))
    start = source.index("pub enum TriggerPhase")
    body = _brace_block(source, start)
    return re.findall(r"^    ([A-Z]\w*),", body, re.MULTILINE)


def table_rows(root: Path) -> dict[str, dict[str, str]]:
    source = _strip_comments((root / TABLE_FILE).read_text(encoding="utf-8"))
    start = source.index("pub fn meta(effect: &CardEffect) -> EffectMeta {")
    body = _brace_block(source, start)
    body = body[body.index("{") + 1 : body.rindex("}")]
    rows: dict[str, dict[str, str]] = {}
    for arm in _split_arms(body):
        arm = arm.strip()
        if not arm:
            continue
        lhs, rhs = arm.split("=>", 1)
        lhs = re.sub(r"#\[[^\]]*\]", "", lhs).strip()
        name = re.search(r"CardEffect::(\w+)", lhs).group(1)
        if name in rows:
            raise ValueError(f"duplicate arm for {name}")
        tag = re.search(r'"([^"]*)"', rhs)
        if name in PAYLOAD_DEPENDENT:
            rows[name] = {"variant": name, "phase": "payload", "tag": tag.group(1)}
            continue
        phase = re.search(r"TriggerPhase::(\w+)", rhs)
        if not phase:
            raise ValueError(f"no TriggerPhase in arm for {name}")
        rows[name] = {"variant": name, "phase": phase.group(1).lower(), "tag": tag.group(1)}
    return rows


def build_report(root: Path) -> dict:
    variants = card_effect_variants(root)
    rows = table_rows(root)
    problems: list[str] = []

    missing = sorted(set(variants) - set(rows))
    unknown = sorted(set(rows) - set(variants))
    if missing:
        problems.append(f"variants without a table row: {', '.join(missing)}")
    if unknown:
        problems.append(f"table rows for unknown variants: {', '.join(unknown)}")

    phases = {p.lower() for p in trigger_phases(root)}
    for name in variants:
        row = rows.get(name)
        if row is None:
            continue
        expected_tag = TAG_EXCEPTIONS.get(name, snake_case(name))
        if row["tag"] != expected_tag:
            problems.append(
                f"{name}: tag {row['tag']!r} != snake_case {expected_tag!r}"
            )
        if row["phase"] != "payload" and row["phase"] not in phases:
            problems.append(f"{name}: phase {row['phase']!r} is not a TriggerPhase")

    frozen_path = root / FROZEN_JSON
    frozen = json.loads(frozen_path.read_text(encoding="utf-8")) if frozen_path.exists() else None
    expected = {
        "schema_version": 1,
        "card_effects": [rows[name] for name in sorted(rows)],
    }
    if frozen is None:
        problems.append(f"{FROZEN_JSON} is missing; run with --update")
    elif frozen != expected:
        problems.append(f"{FROZEN_JSON} does not match {TABLE_FILE}; run with --update if intended")

    return {
        "schema_version": 1,
        "variants": len(variants),
        "rows": len(rows),
        "payload_dependent": sorted(PAYLOAD_DEPENDENT),
        "phases": {p: sum(1 for r in rows.values() if r["phase"] == p) for p in sorted(phases | {"payload"})},
        "problems": problems,
        "frozen": expected,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(REPO_ROOT), help="repository root")
    parser.add_argument("--update", action="store_true", help=f"rewrite {FROZEN_JSON}")
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    args = parser.parse_args(argv)

    root = Path(args.root)
    report = build_report(root)

    if args.update:
        (root / FROZEN_JSON).write_text(
            json.dumps(report["frozen"], indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
            newline="\n",
        )
        print(f"wrote {FROZEN_JSON} ({report['rows']} rows)")
        return 0

    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
        return 1 if report["problems"] else 0

    print(
        f"CardEffect variants: {report['variants']}, table rows: {report['rows']}, "
        f"payload-dependent: {', '.join(report['payload_dependent'])}"
    )
    print("phases: " + ", ".join(f"{k}={v}" for k, v in report["phases"].items()))
    if report["problems"]:
        for problem in report["problems"]:
            print(f"ERROR: {problem}", file=sys.stderr)
        return 1
    print(f"table matches {FROZEN_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
