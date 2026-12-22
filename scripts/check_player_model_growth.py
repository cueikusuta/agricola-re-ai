#!/usr/bin/env python3
"""Freeze the growth of the card-specific ``Player`` fields (C3a, Issue #2118).

``Player`` in ``src/model.rs`` carried 86 serialized fields when this gate was
added, and 54 of them are named after a single card.  Every new field is a
storage-format, ``state_hash`` and validation decision, so the card refactor
review (``docs/audit/refactor-card-implementation-candidates-2026-12-18.md``,
candidate C3a) decided to stop adding them: card state belongs in the typed
extension slots (``persistent_effects`` / ``card_fields`` /
``card_animal_holdings``) instead.

This module implements the gate:

* the field list of ``pub struct Player`` is compared with
  ``data/player-model-allowlist.json``;
* an added field fails ``--strict`` (CI) unless the allowlist is updated in the
  same change, which forces the author to justify it in review;
* a removed field also fails, so the allowlist cannot silently rot;
* card-shaped names (``has_*``, ``card_*``, ``*_used``, ``*_cards``) that are
  not yet known are reported as warnings, never as failures.

The default mode prints a report and exits 0; ``--strict`` turns added/removed
fields into a non-zero exit.  ``--update`` rewrites the allowlist (maintainers
only, in a change that documents why the field is needed).
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODEL = ROOT / "src" / "model.rs"
ALLOWLIST = ROOT / "data" / "player-model-allowlist.json"

# rustfmt indents named struct fields by four spaces. The visibility of
# a Rust field does not control whether it is part of the serialized state.
FIELD = re.compile(
    r"(?m)^    (?:pub(?:\([^()\r\n]+\))?[ \t]+)?"
    r"(?:r#)?([A-Za-z_][A-Za-z0-9_]*)[ \t]*:"
)
NON_CODE = re.compile(r'/\*[\s\S]*?\*/|//[^\r\n]*|"(?:\\.|[^"\\])*"')
CARD_SHAPED = re.compile(r"^(has_|card_|.*_cards?$|.*_used$)")

DEFAULT_STRUCT = "Player"


def extract_player_fields(source: str, struct: str = DEFAULT_STRUCT) -> list[str]:
    """Return the field names of ``pub struct <struct>`` in declaration order.

    Raises ``ValueError`` when the struct is missing or its braces do not
    balance; a silent empty list would make the gate pass vacuously.
    """
    # Preserve newlines/indentation so comments and attribute strings do not
    # masquerade as field declarations or delimit the struct.
    source = NON_CODE.sub(
        lambda match: re.sub(r"[^\r\n]", " ", match.group()), source
    )
    marker = re.search(rf"(?m)^pub struct {re.escape(struct)}[ \t]*\{{", source)
    if marker is None:
        raise ValueError(f"pub struct {struct} not found")
    start = marker.end() - 1
    depth = 0
    end = start
    for index in range(start, len(source)):
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                end = index
                break
    else:  # pragma: no cover - unbalanced source is a hard error
        raise ValueError(f"unbalanced braces in pub struct {struct}")
    body = source[start:end]
    fields = FIELD.findall(body)
    if not fields:
        raise ValueError(f"no fields found in pub struct {struct}")
    return fields


def load_allowlist(path: Path = ALLOWLIST) -> list[str]:
    data = json.loads(path.read_text(encoding="utf-8"))
    fields = data.get("fields")
    if not isinstance(fields, list) or not all(isinstance(f, str) for f in fields):
        raise ValueError(f"{path} must contain a string list under 'fields'")
    return fields


def compare(fields: list[str], allowlist: list[str]) -> dict[str, list[str]]:
    """Classify the difference between the model and the allowlist."""
    known = set(allowlist)
    present = set(fields)
    added = [f for f in fields if f not in known]
    removed = [f for f in allowlist if f not in present]
    suspicious = [f for f in fields if f not in known and CARD_SHAPED.match(f)]
    return {"added": added, "removed": removed, "suspicious": suspicious}


def render_report(result: dict[str, list[str]], fields: list[str], allowlist: list[str]) -> str:
    lines = [
        f"Player fields: {len(fields)} (allowlist {len(allowlist)})",
    ]
    if not any(result.values()):
        lines.append("allowlist matches src/model.rs")
    for key, title in (
        ("added", "new fields not in the allowlist"),
        ("removed", "allowlisted fields missing from src/model.rs"),
        ("suspicious", "card-shaped new fields (warning only)"),
    ):
        if result[key]:
            lines.append(f"{title}:")
            lines.extend(f"  - {name}" for name in result[key])
    return "\n".join(lines)


def write_allowlist(fields: list[str], path: Path = ALLOWLIST) -> None:
    payload = {
        "version": 1,
        "notes": (
            "C3a / Issue #2118: card-specific persistent state belongs in the "
            "typed extension slots, not in new Player fields. Update this list "
            "only in a change that explains why the extension slots cannot hold it."
        ),
        "fields": fields,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, default=MODEL)
    parser.add_argument("--allowlist", type=Path, default=ALLOWLIST)
    parser.add_argument("--update", action="store_true", help="rewrite the allowlist from the model")
    parser.add_argument("--strict", action="store_true", help="fail on added or removed fields")
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    args = parser.parse_args(argv)

    try:
        fields = extract_player_fields(args.model.read_text(encoding="utf-8"))
        if not args.update:
            allowlist = load_allowlist(args.allowlist)
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2

    if args.update:
        write_allowlist(fields, args.allowlist)
        print(f"wrote {args.allowlist} ({len(fields)} fields)")
        return 0

    result = compare(fields, allowlist)
    if args.json:
        print(json.dumps({"fields": len(fields), **result}, ensure_ascii=False, indent=2))
    else:
        print(render_report(result, fields, allowlist))

    if args.strict and (result["added"] or result["removed"]):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
